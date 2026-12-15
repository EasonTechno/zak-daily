//! Desktop shortcuts and best-effort OS reminders. The UI owns the process
//! lifetime. Install once on its main thread and wake it from the callback.

use std::sync::{mpsc, OnceLock};
use std::thread;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Toggle,
    Capture,
    Unavailable,
}

type Handler = Box<dyn Fn(Action) + Send + Sync + 'static>;
static HANDLER: OnceLock<Handler> = OnceLock::new();

fn dispatch(action: Action) {
    if let Some(send) = HANDLER.get() {
        // In particular, Rust panics must never unwind into the Carbon callback.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| send(action)));
    }
}

pub fn install(send: impl Fn(Action) + Send + Sync + 'static) {
    if HANDLER.set(Box::new(send)).is_err() {
        return;
    }
    #[cfg(target_os = "windows")]
    if thread::Builder::new()
        .name("zak-hotkeys".into())
        .spawn(windows::listen)
        .is_err()
    {
        dispatch(Action::Unavailable);
    }

    #[cfg(target_os = "macos")]
    mac::install();

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    dispatch(Action::Unavailable);
}

#[cfg(any(target_os = "windows", target_os = "macos", test))]
fn shortcut(id: usize) -> Option<Action> {
    match id {
        1 => Some(Action::Toggle),
        2 => Some(Action::Capture),
        _ => None,
    }
}

fn plain_text(value: &str, limit: usize) -> String {
    value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(limit)
        .collect()
}

/// A shell notification may wait for dismissal. A single worker keeps blocking
/// calls off the UI thread and serializes simultaneous reminders.
pub fn notify(title: &str, body: &str) {
    type Message = (String, String);
    static QUEUE: OnceLock<Option<mpsc::Sender<Message>>> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Message>();
        thread::Builder::new()
            .name("zak-notifications".into())
            .spawn(move || {
                for (title, body) in rx {
                    show_notification(&title, &body);
                }
            })
            .ok()
            .map(|_| tx)
    });
    if let Some(tx) = queue {
        let _ = tx.send((plain_text(title, 128), plain_text(body, 1024)));
    }
}

#[cfg(target_os = "windows")]
use windows::show_notification;

// Leave space for the terminator and never split a UTF-16 surrogate pair.
#[cfg(any(target_os = "windows", test))]
fn wide<const N: usize>(value: &str) -> [u16; N] {
    let mut buf = [0; N];
    let mut pos = 0;
    for c in value.chars() {
        if pos + c.len_utf16() >= N {
            break;
        }
        pos += c.encode_utf16(&mut buf[pos..]).len();
    }
    buf
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn notification_command(title: &str, body: &str) -> std::process::Command {
    use std::process::Command;
    #[cfg(target_os = "macos")]
    {
        // Constant program. User text is passed only as positional arguments,
        // after the option terminator, including quotes and leading hyphens.
        const SCRIPT: &str = "on run argv\n\
            display notification (item 2 of argv) with title (item 1 of argv)\n\
            end run";
        let mut cmd = Command::new("/usr/bin/osascript");
        cmd.args(["-e", SCRIPT, "--", title, body]);
        cmd
    }
    #[cfg(target_os = "linux")]
    {
        // Notification daemons can interpret the body as Pango markup.
        let escaped = body
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let mut cmd = Command::new("/usr/bin/notify-send");
        cmd.args(["--app-name=Zak Daily", "--", title, &escaped]);
        cmd
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn show_notification(title: &str, body: &str) {
    use std::process::Stdio;
    let _ = notification_command(title, body)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn show_notification(_: &str, _: &str) {}

#[cfg(target_os = "windows")]
mod windows {
    use super::{dispatch, shortcut, wide, Action};
    use std::ffi::c_void;
    use std::ptr::null_mut;

    type Handle = *mut c_void;

    #[repr(C)]
    #[derive(Default)]
    struct Message {
        hwnd: Handle,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        point: [i32; 2],
        private: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterHotKey(hwnd: Handle, id: i32, modifiers: u32, key: u32) -> i32;
        fn UnregisterHotKey(hwnd: Handle, id: i32) -> i32;
        fn GetMessageW(message: *mut Message, hwnd: Handle, min: u32, max: u32) -> i32;
        fn LoadIconW(instance: Handle, resource: *const u16) -> Handle;
    }

    pub(super) fn listen() {
        const CONTROL_SHIFT_NOREPEAT: u32 = 0x0002 | 0x0004 | 0x4000;
        const WM_HOTKEY: u32 = 0x0312;
        let mut registered = [false; 2];
        // A null HWND routes WM_HOTKEY to this thread's queue. Do not consume
        // messages belonging to the native window or eframe's event loop.
        for (index, vk) in [0x20, 0x41].into_iter().enumerate() {
            registered[index] = unsafe {
                RegisterHotKey(null_mut(), index as i32 + 1, CONTROL_SHIFT_NOREPEAT, vk) != 0
            };
        }
        if !registered.iter().all(|&ok| ok) {
            dispatch(Action::Unavailable);
        }
        if !registered.iter().any(|&ok| ok) {
            return;
        }
        let mut msg = Message::default();
        loop {
            // SAFETY: msg has the Win32 MSG layout and outlives this call.
            let status = unsafe { GetMessageW(&mut msg, null_mut(), WM_HOTKEY, WM_HOTKEY) };
            if status <= 0 {
                if status < 0 {
                    dispatch(Action::Unavailable);
                }
                break;
            }
            if msg.message == WM_HOTKEY {
                if let Some(action) = shortcut(msg.w_param) {
                    dispatch(action);
                }
            }
        }
        for (index, ok) in registered.into_iter().enumerate() {
            if ok {
                unsafe { UnregisterHotKey(null_mut(), index as i32 + 1) };
            }
        }
    }

    // Native shell IUserNotification, available to portable executables as
    // well as installed apps. These are the GUIDs and vtable in shobjidl.h.
    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);
    const CLSID_USER_NOTIFICATION: Guid = Guid(
        0x0010890e,
        0x8789,
        0x413c,
        [0xad, 0xbc, 0x48, 0xf5, 0xb5, 0x11, 0xb3, 0xaf],
    );
    const IID_USER_NOTIFICATION: Guid = Guid(
        0xba9711ba,
        0x5893,
        0x4787,
        [0xa7, 0xe1, 0x41, 0x27, 0x71, 0x51, 0x55, 0x0b],
    );

    #[repr(C)]
    struct NotificationMethods {
        query_interface: unsafe extern "system" fn(Handle, *const Guid, *mut Handle) -> i32,
        add_ref: unsafe extern "system" fn(Handle) -> u32,
        release: unsafe extern "system" fn(Handle) -> u32,
        set_info: unsafe extern "system" fn(Handle, *const u16, *const u16, u32) -> i32,
        set_retry: unsafe extern "system" fn(Handle, u32, u32, u32) -> i32,
        set_icon: unsafe extern "system" fn(Handle, Handle, *const u16) -> i32,
        show: unsafe extern "system" fn(Handle, Handle, u32) -> i32,
        play_sound: unsafe extern "system" fn(Handle, *const u16) -> i32,
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: Handle, flags: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            class: *const Guid,
            outer: Handle,
            context: u32,
            interface: *const Guid,
            out: *mut Handle,
        ) -> i32;
    }

    pub(super) fn show_notification(title: &str, body: &str) {
        const COINIT_APARTMENTTHREADED: u32 = 2;
        const CLSCTX_INPROC_SERVER: u32 = 1;
        const NIIF_INFO: u32 = 1;
        const IDI_INFORMATION: usize = 32516;
        let title = wide::<64>(title);
        let text = wide::<256>(body);
        let tooltip = wide::<64>("Zak Daily");
        // SAFETY: the COM apartment, interface calls and matching releases
        // stay on this worker. The IID identifies exactly the vtable above,
        // and the UTF-16 arrays remain live through Show.
        unsafe {
            if CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED) < 0 {
                return;
            }
            let mut object: Handle = null_mut();
            let hr = CoCreateInstance(
                &CLSID_USER_NOTIFICATION,
                null_mut(),
                CLSCTX_INPROC_SERVER,
                &IID_USER_NOTIFICATION,
                &mut object,
            );
            if hr >= 0 && !object.is_null() {
                let methods = &**object.cast::<*const NotificationMethods>();
                let icon = LoadIconW(null_mut(), IDI_INFORMATION as *const u16);
                if !icon.is_null() {
                    (methods.set_icon)(object, icon, tooltip.as_ptr());
                }
                if (methods.set_info)(object, title.as_ptr(), text.as_ptr(), NIIF_INFO) >= 0 {
                    (methods.set_retry)(object, 10_000, 1_000, 1);
                    (methods.show)(object, null_mut(), 10_000);
                }
                (methods.release)(object);
            }
            CoUninitialize();
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::{dispatch, shortcut, Action};
    use std::ffi::c_void;
    use std::ptr::null_mut;
    use std::sync::atomic::{AtomicU8, Ordering};

    type Handle = *mut c_void;
    const SIGNATURE: u32 = u32::from_be_bytes(*b"ZkDy");
    const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
    const PRESSED: u32 = 5;
    const RELEASED: u32 = 6;
    const NOT_HANDLED: i32 = -9874;

    #[repr(C)]
    struct EventType {
        class: u32,
        kind: u32,
    }
    #[repr(C)]
    #[derive(Default)]
    struct HotKeyId {
        signature: u32,
        id: u32,
    }

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn GetApplicationEventTarget() -> Handle;
        fn InstallEventHandler(
            target: Handle,
            callback: unsafe extern "C" fn(Handle, Handle, Handle) -> i32,
            count: usize,
            types: *const EventType,
            context: Handle,
            out: *mut Handle,
        ) -> i32;
        fn RegisterEventHotKey(
            key: u32,
            modifiers: u32,
            id: HotKeyId,
            target: Handle,
            flags: u32,
            out: *mut Handle,
        ) -> i32;
        fn GetEventKind(event: Handle) -> u32;
        fn GetEventParameter(
            event: Handle,
            name: u32,
            expected_type: u32,
            actual_type: *mut u32,
            buffer_size: usize,
            actual_size: *mut usize,
            data: Handle,
        ) -> i32;
    }

    unsafe extern "C" {
        fn pthread_main_np() -> i32;
    }

    unsafe extern "C" fn on_event(_: Handle, event: Handle, _: Handle) -> i32 {
        const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
        const HOTKEY_ID: u32 = u32::from_be_bytes(*b"hkid");
        static DOWN: AtomicU8 = AtomicU8::new(0);
        let mut id = HotKeyId::default();
        // SAFETY: Carbon supplies the event, with lifetime through this call.
        // The fixed-size output points to a valid EventHotKeyID.
        let status = unsafe {
            GetEventParameter(
                event,
                DIRECT_OBJECT,
                HOTKEY_ID,
                null_mut(),
                std::mem::size_of::<HotKeyId>(),
                null_mut(),
                (&mut id as *mut HotKeyId).cast(),
            )
        };
        if status != 0 || id.signature != SIGNATURE {
            return NOT_HANDLED;
        }
        let Some(action) = shortcut(id.id as usize) else {
            return NOT_HANDLED;
        };
        let mask = 1u8 << id.id;
        match unsafe { GetEventKind(event) } {
            PRESSED => {
                if DOWN.fetch_or(mask, Ordering::Relaxed) & mask == 0 {
                    dispatch(action);
                }
            }
            RELEASED => {
                DOWN.fetch_and(!mask, Ordering::Relaxed);
            }
            _ => return NOT_HANDLED,
        }
        0
    }

    pub(super) fn install() {
        const COMMAND_SHIFT: u32 = (1 << 8) | (1 << 9);
        const KEY_SPACE: u32 = 0x31;
        const KEY_ANSI_A: u32 = 0x00;
        let kinds = [PRESSED, RELEASED].map(|kind| EventType {
            class: KEYBOARD,
            kind,
        });
        // Use AppKit's existing main event loop. No input monitoring, hooks,
        // auxiliary run loop, or pointers to Rust state are needed.
        let ok = unsafe {
            if pthread_main_np() == 0 {
                false
            } else {
                let target = GetApplicationEventTarget();
                let mut handler = null_mut();
                if target.is_null()
                    || InstallEventHandler(
                        target,
                        on_event,
                        kinds.len(),
                        kinds.as_ptr(),
                        null_mut(),
                        &mut handler,
                    ) != 0
                {
                    false
                } else {
                    let mut all_registered = true;
                    for (index, key) in [KEY_SPACE, KEY_ANSI_A].into_iter().enumerate() {
                        let id = HotKeyId {
                            signature: SIGNATURE,
                            id: index as u32 + 1,
                        };
                        let mut binding = null_mut();
                        if RegisterEventHotKey(key, COMMAND_SHIFT, id, target, 0, &mut binding) != 0
                        {
                            all_registered = false;
                        }
                    }
                    all_registered
                }
            }
        };
        if !ok {
            dispatch(Action::Unavailable);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_only_our_two_identifiers() {
        assert_eq!(shortcut(1), Some(Action::Toggle));
        assert_eq!(shortcut(2), Some(Action::Capture));
        assert_eq!(shortcut(0), None);
        assert_eq!(shortcut(usize::MAX), None);
    }

    #[test]
    fn reminder_text_preserves_unicode_and_removes_nul() {
        assert_eq!(plain_text("安排\0阅读\n🗓️", 6), "安排 阅读 ");
        assert_eq!(plain_text("🚲 计划", 1), "🚲");
        assert_eq!(plain_text("-e \"text\" $x", 40), "-e \"text\" $x");
    }

    #[test]
    fn windows_text_stays_terminated_without_broken_surrogates() {
        assert_eq!(wide::<1>("A"), [0]);
        assert_eq!(wide::<3>("A🗓"), [65, 0, 0]);
        let buffer = wide::<4>("A🗓Z");
        assert_eq!(String::from_utf16(&buffer[..3]).unwrap(), "A🗓");
        assert_eq!(buffer[3], 0);
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn user_content_is_data_after_the_option_terminator() {
        let command = notification_command("-e", "<b>中文</b> \"value\"");
        let argv = command
            .get_args()
            .map(|s| s.to_str().unwrap())
            .collect::<Vec<_>>();
        let tail = &argv[argv.len() - 3..];
        assert_eq!(tail[0..2], ["--", "-e"]);
        #[cfg(target_os = "linux")]
        assert_eq!(tail[2], "&lt;b&gt;中文&lt;/b&gt; \"value\"");
        #[cfg(target_os = "macos")]
        assert_eq!(tail[2], "<b>中文</b> \"value\"");
    }
}
