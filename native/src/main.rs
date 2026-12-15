#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod chat;
mod dialogs;
mod hotkeys;
mod insights;
#[cfg(test)]
mod screenshot;
mod store;
mod transport;
mod views;
use chrono::{Datelike, Duration, Local, Months, NaiveDate};
use eframe::egui::*;
use serde_json::{json, Value as V};
use std::{collections::HashSet, path::PathBuf, sync::mpsc, time::Instant};
use zak_core::{epoch, run, sync};
type Result<T, E = String> = std::result::Result<T, E>;
const GREEN: Color32 = Color32::from_rgb(17, 120, 90);
const INK: Color32 = Color32::from_rgb(28, 54, 47);
const MUTED: Color32 = Color32::from_rgb(93, 119, 111);
const BG: Color32 = Color32::from_rgb(244, 248, 246);
const PALE: Color32 = Color32::from_rgb(222, 244, 234);
const LINE: Color32 = Color32::from_rgb(221, 233, 227);
const RED: Color32 = Color32::from_rgb(183, 74, 45);
const WHITE: Color32 = Color32::WHITE;
const COLORS: [Color32; 8] = [
    Color32::from_rgb(52, 126, 207),
    Color32::from_rgb(218, 134, 54),
    Color32::from_rgb(135, 100, 204),
    GREEN,
    Color32::from_rgb(208, 85, 125),
    MUTED,
    Color32::from_rgb(185, 133, 30),
    RED,
];
fn text(v: &V) -> &str {
    v.as_str().unwrap_or("")
}
fn items(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn rows(v: &V) -> &[V] {
    items(&v["tasks"])
}
fn total(t: &V) -> u64 {
    t["duration"].as_u64().unwrap_or(30).clamp(1, 1440)
}
fn rgb(v: &V) -> Color32 {
    COLORS[v["color"].as_u64().unwrap_or(0) as usize % 8]
}
fn weekday(d: NaiveDate) -> &'static str {
    ["一", "二", "三", "四", "五", "六", "日"][d.weekday().num_days_from_monday() as usize]
}
fn today() -> NaiveDate {
    Local::now().date_naive()
}
fn skin(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    for (path, index) in [
        ("C:/Windows/Fonts/msyh.ttc", 0),
        ("C:/Windows/Fonts/msyh.ttf", 0),
        ("C:/Windows/Fonts/simhei.ttf", 0),
        ("/System/Library/Fonts/PingFang.ttc", 2),
        ("/System/Library/Fonts/STHeiti Light.ttc", 0),
        ("/System/Library/Fonts/Supplemental/Songti.ttc", 0),
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            let mut font = FontData::from_owned(bytes);
            font.index = index;
            fonts.font_data.insert("chinese".into(), font.into());
            for family in [FontFamily::Proportional, FontFamily::Monospace] {
                fonts
                    .families
                    .get_mut(&family)
                    .unwrap()
                    .push("chinese".into());
            }
            break;
        }
    }
    ctx.set_fonts(fonts);
    ctx.set_visuals(Visuals::light());
    ctx.style_mut(|s| {
        for (style, sz) in [
            (TextStyle::Heading, 22.),
            (TextStyle::Body, 15.),
            (TextStyle::Button, 14.),
            (TextStyle::Small, 12.),
        ] {
            s.text_styles.insert(style, FontId::proportional(sz));
        }
        s.spacing.item_spacing = vec2(9., 9.);
        s.spacing.button_padding = vec2(11., 7.);
        s.spacing.interact_size.y = 28.;
        s.visuals.panel_fill = BG;
        s.visuals.window_fill = WHITE;
        s.visuals.window_corner_radius = 14.into();
        s.visuals.window_stroke = Stroke::new(1., LINE);
        s.spacing.window_margin = 18.into();
        s.visuals.widgets.noninteractive.fg_stroke.color = INK;
        s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1., LINE);
        s.visuals.selection.bg_fill = Color32::from_rgb(171, 223, 199);
        s.visuals.selection.stroke = Stroke::new(1., GREEN);
        s.visuals.widgets.inactive.weak_bg_fill = BG;
        s.visuals.widgets.hovered.weak_bg_fill = PALE;
        s.visuals.widgets.inactive.bg_stroke = Stroke::new(1., LINE);
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1., GREEN);
        s.visuals.widgets.active.bg_stroke = Stroke::new(1., GREEN);
        s.visuals.extreme_bg_color = BG;
        s.visuals.hyperlink_color = GREEN;
    });
}
fn button(ui: &mut Ui, s: impl Into<String>, on: bool) -> bool {
    ui.add(
        Button::new(
            RichText::new(s)
                .size(14.)
                .color(if on { GREEN } else { MUTED }),
        )
        .fill(if on { PALE } else { Color32::TRANSPARENT })
        .stroke(Stroke::NONE)
        .corner_radius(8),
    )
    .clicked()
}
fn primary(ui: &mut Ui, s: impl Into<String>) -> bool {
    ui.add(
        Button::new(RichText::new(s).color(WHITE).strong())
            .fill(GREEN)
            .min_size(vec2(78., 34.))
            .corner_radius(9),
    )
    .clicked()
}
fn small(ui: &mut Ui, s: impl Into<String>) {
    ui.label(RichText::new(s).size(13.).color(MUTED));
}
fn panel() -> Frame {
    Frame::new()
        .fill(WHITE)
        .stroke(Stroke::new(1., LINE))
        .corner_radius(15)
        .inner_margin(18)
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Day,
    Library,
    Week,
    Habits,
    Stats,
}
#[derive(Default, Clone)]
struct Network {
    url: String,
    user: String,
    password: String,
    pass: String,
    again: String,
    api: String,
    model: String,
    token: String,
    include: bool,
    auto: bool,
}
#[derive(Default)]
struct Draft {
    id: String,
    title: String,
    date: String,
    time: String,
    deadline: String,
    duration: u32,
    cat: String,
    notes: String,
    tags: String,
    steps: String,
    repeat: String,
    lead: i32,
    important: bool,
    inbox: bool,
    focus: bool,
}
#[derive(PartialEq, Eq, Clone, Copy)]
enum Dialog {
    Off,
    Edit,
    Chat,
    Connect,
    Import,
    Encrypted,
    Trash,
    Category,
}
enum Event {
    Shortcut(hotkeys::Action),
    Synced(Result<V>),
    Answered(Result<V>),
}
struct Daily {
    state: V,
    store: store::Store,
    undo: Option<V>,
    selected: NaiveDate,
    month: NaiveDate,
    page: Page,
    dialog: Dialog,
    tab: usize,
    category: String,
    query: String,
    cat_name: String,
    limit: usize,
    period: usize,
    draft: Draft,
    habit: insights::Editor,
    network: Network,
    prompt: String,
    answer: V,
    answer_state: V,
    pending: V,
    queued: Option<V>,
    path: String,
    status: String,
    bad: bool,
    hide: bool,
    ball: bool,
    quit: bool,
    tx: mpsc::Sender<Event>,
    rx: mpsc::Receiver<Event>,
    busy: bool,
    last_sync: Instant,
    dirty: bool,
    focus_end: Option<u64>,
    focus_title: String,
    alerts: HashSet<String>,
    last_day: NaiveDate,
    logo: Option<TextureHandle>,
    capture: bool,
    first: bool,
    shortcut_ok: bool,
}
impl Daily {
    fn init(store: store::Store, state: V) -> Self {
        let (tx, rx) = mpsc::channel();
        let ro = store.read_only;
        Self {
            store,
            state,
            tx,
            rx,
            selected: today(),
            month: today().with_day(1).unwrap(),
            last_day: today(),
            undo: None,
            category: String::new(),
            query: String::new(),
            cat_name: String::new(),
            period: 7,
            limit: 100,
            tab: 0,
            page: Page::Day,
            dialog: Dialog::Off,
            draft: Draft::default(),
            habit: Default::default(),
            network: Network::default(),
            answer: V::Null,
            answer_state: V::Null,
            prompt: String::new(),
            pending: V::Null,
            queued: None,
            path: String::new(),
            status: if ro {
                "原数据异常，已进入只读保护。请从备份恢复。".into()
            } else {
                "本机保存".into()
            },
            bad: ro,
            hide: false,
            ball: true,
            quit: false,
            busy: false,
            dirty: false,
            last_sync: Instant::now(),
            focus_end: None,
            focus_title: String::new(),
            alerts: HashSet::new(),
            logo: None,
            capture: false,
            first: true,
            shortcut_ok: true,
        }
    }
    fn message(&mut self, m: impl Into<String>) {
        self.status = m.into();
        self.bad = false;
    }
    fn error(&mut self, m: impl Into<String>) {
        self.status = m.into();
        self.bad = true;
    }
    fn apply(&mut self, mut r: V, desc: &str) -> bool {
        r["device"] = json!(self.store.device);
        let result = run(&self.state, &r).and_then(|mut res| {
            let v = res["state"].take();
            self.store.save(&self.state, &v)?;
            Ok(v)
        });
        match result {
            Ok(v) => {
                self.undo = Some(std::mem::replace(&mut self.state, v));
                self.dirty = true;
                self.last_sync = Instant::now();
                self.message(desc);
                true
            }
            Err(e) => {
                self.error(e);
                false
            }
        }
    }
    fn undo(&mut self) {
        if let Some(s) = self.undo.clone() {
            if self.apply(json!({"op":"replace","next":s}), "已撤销") {
                self.undo = None;
            }
        }
    }
    fn go(&mut self, d: NaiveDate) {
        if (1000..=9999).contains(&d.year()) {
            self.selected = d;
            self.month = d.with_day(1).unwrap();
            self.page = Page::Day;
            self.tab = 0;
            self.query.clear();
            self.category.clear();
        }
    }
    fn choose(&mut self, p: Page) {
        self.page = p;
        self.tab = 0;
        self.limit = 100;
        self.query.clear();
        self.category.clear();
    }
    fn begin(&mut self, t: &V) {
        self.draft = Draft {
            id: text(&t["id"]).into(),
            title: text(&t["title"]).into(),
            time: text(&t["time"]).into(),
            date: if text(&t["date"]).is_empty() {
                self.selected.to_string()
            } else {
                text(&t["date"]).into()
            },
            deadline: text(&t["deadline"]).into(),
            duration: total(t) as u32,
            cat: if t.is_null() {
                self.category.clone()
            } else {
                text(&t["cat"]).into()
            },
            notes: text(&t["notes"]).into(),
            tags: items(&t["tags"])
                .iter()
                .filter_map(V::as_str)
                .collect::<Vec<_>>()
                .join(", "),
            steps: items(&t["subtasks"])
                .iter()
                .map(|v| {
                    if v["done"] == true {
                        format!("[x] {}", text(&v["title"]))
                    } else {
                        text(&v["title"]).into()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n"),
            repeat: t["repeat"].as_str().unwrap_or("none").into(),
            lead: if t["remind"] == true {
                t["lead"].as_i64().unwrap_or(0) as i32
            } else {
                -1
            },
            important: t["important"] == true,
            inbox: t["inbox"] == true || t.is_null() && self.page == Page::Library && self.tab == 1,
            focus: true,
        };
        self.bad = false;
        self.dialog = Dialog::Edit;
    }

    fn start_sync(&mut self, ctx: &Context) {
        if self.busy || self.store.read_only {
            return;
        }
        let (tx, ctx, cfg, local) = (
            self.tx.clone(),
            ctx.clone(),
            self.network.clone(),
            self.state.clone(),
        );
        self.busy = true;
        self.message("正在比对加密日程…");
        std::thread::spawn(move || {
            let result = sync_round(&cfg, &local);
            let _ = tx.send(Event::Synced(result));
            ctx.request_repaint();
        });
    }
    fn sync_result(&mut self, s: V) -> Result<()> {
        let next = sync::merge(&self.state, &s)?;
        self.dirty = next != s;
        if self.state != next {
            self.store.save(&self.state, &next)?;
            self.state = next;
            self.undo = None;
        }
        self.message(format!(
            "{} 已同步  ·  {} 项待办",
            Local::now().format("%H:%M"),
            rows(&self.state).len()
        ));
        Ok(())
    }
    fn tick(&mut self, ctx: &Context) {
        let now = epoch();
        if self.dialog == Dialog::Off {
            if let Some(v) = self.queued.take() {
                if let Err(e) = self.sync_result(v) {
                    self.network.auto = false;
                    self.error(e);
                }
            }
        }
        if self.last_day != today() {
            if self.selected == self.last_day && self.dialog == Dialog::Off {
                self.go(today());
            }
            self.last_day = today();
        }
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Shortcut(action) => match action {
                    hotkeys::Action::Toggle => {
                        self.visible(ctx, self.hide || !ctx.input(|i| i.focused))
                    }
                    hotkeys::Action::Capture => {
                        self.visible(ctx, true);
                        if self.dialog == Dialog::Off {
                            self.go(today());
                            self.begin(&V::Null);
                        }
                    }
                    hotkeys::Action::Unavailable => {
                        self.shortcut_ok = false;
                        self.error("快捷键不可用，请使用悬浮球");
                    }
                },
                Event::Synced(r) => {
                    self.busy = false;
                    self.last_sync = Instant::now();
                    if let Err(e) = r.and_then(|s| {
                        if matches!(self.dialog, Dialog::Off | Dialog::Connect) {
                            self.sync_result(s)
                        } else {
                            self.queued = Some(s);
                            Ok(())
                        }
                    }) {
                        self.network.auto = false;
                        self.error(e);
                    }
                }
                Event::Answered(r) => {
                    self.busy = false;
                    match r {
                        Ok(a) => {
                            self.answer = a;
                            self.message("建议已生成，请核对后应用");
                        }
                        Err(e) => self.error(e),
                    }
                }
            }
        }
        if self.network.auto
            && !self.busy
            && self.dialog == Dialog::Off
            && self.last_sync.elapsed().as_secs() >= if self.dirty { 6 } else { 60 }
        {
            self.start_sync(ctx);
        }
        if self.focus_end.is_some_and(|end| end <= now) {
            self.focus_end = None;
            hotkeys::notify("专注时间到", &self.focus_title);
            self.message("本轮专注已结束，休息一下");
        }
        for t in rows(&self.state)
            .iter()
            .filter(|t| t["remind"] == true && t["done"] != true)
        {
            if let Ok(d) = chrono::NaiveDateTime::parse_from_str(
                &format!("{} {}", text(&t["date"]), text(&t["time"])),
                "%Y-%m-%d %H:%M",
            ) {
                if let Some(dt) = d.and_local_timezone(Local).earliest() {
                    let at = dt.timestamp_millis() - t["lead"].as_i64().unwrap_or(0) * 60000;
                    if (0..60000).contains(&(now as i64 - at))
                        && self.alerts.insert(format!("{}-{at}", text(&t["id"])))
                    {
                        hotkeys::notify("日程提醒", text(&t["title"]));
                    }
                }
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(
            if self.focus_end.is_some() { 1 } else { 3 },
        ));
    }
    fn visible(&mut self, ctx: &Context, on: bool) {
        self.hide = !on;
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(on));
        if on {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
        }
    }
}
fn sync_round(cfg: &Network, local: &V) -> Result<V> {
    if cfg.pass != cfg.again || cfg.pass.is_empty() || cfg.pass == cfg.password {
        return Err("请两次输入相同的独立加密口令，勿复用应用密码".into());
    }
    let remote = transport::get(&cfg.url, &cfg.user, &cfg.password)?;
    let (merged, etag) = match remote {
        Some((envelope, tag)) => {
            let other = sync::open(&envelope, &cfg.pass)?;
            let merged = sync::merge(local, &other)?;
            if merged == other {
                return Ok(merged);
            }
            (merged, Some(tag))
        }
        None => (local.clone(), None),
    };
    let envelope = sync::seal(&merged, &cfg.pass)?;
    transport::put(
        &cfg.url,
        &cfg.user,
        &cfg.password,
        etag.as_deref(),
        &envelope,
    )?;
    let (verified, _) =
        transport::get(&cfg.url, &cfg.user, &cfg.password)?.ok_or("无法确认写入，请重新同步")?;
    if verified != envelope {
        return Err("远端文件刚刚改变，请重新同步".into());
    }
    Ok(merged)
}

mod week;
impl Daily {
    fn shell(&mut self, ctx: &Context) {
        if self.first {
            skin(ctx);
            self.first = false;
            let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-192.png"))
                .unwrap();
            let image = ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            );
            self.logo = Some(ctx.load_texture("zak", image, TextureOptions::LINEAR));
        }
        if !ctx.wants_keyboard_input() && self.dialog == Dialog::Off {
            if ctx.input(|i| i.key_pressed(Key::N)) {
                self.begin(&V::Null);
            }
            if ctx.input(|i| i.key_pressed(Key::T)) {
                self.go(today());
            }
            if ctx.input(|i| i.key_pressed(Key::A)) {
                self.chat("");
            }
            if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) {
                self.go(self.selected - Duration::days(1));
            }
            if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
                self.go(self.selected + Duration::days(1));
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
                self.undo();
            }
        }
        if self.dialog == Dialog::Off
            && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K))
        {
            self.choose(Page::Library);
            self.capture = true;
        }
        if let Some(p) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
            self.path = p.to_string_lossy().into();
            self.load_preview();
        }
        TopBottomPanel::top("nav")
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(22, 13)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.set_height(36.);
                    if let Some(t) = &self.logo {
                        ui.image((t.id(), vec2(34., 34.)));
                    }
                    ui.label(RichText::new("Zak Daily").color(INK).size(22.).strong());
                    ui.add_space(if ui.available_width() > 850. { 36. } else { 2. });
                    let compact = ui.available_width() < 850.;
                    ui.spacing_mut().item_spacing.x = if compact { 3. } else { 9. };
                    for (p, name) in [
                        (Page::Day, "日程"),
                        (Page::Library, "待办库"),
                        (Page::Week, "周历"),
                        (Page::Habits, "习惯"),
                        (Page::Stats, "洞察"),
                    ] {
                        if button(ui, name, self.page == p) {
                            self.choose(p);
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, if compact { "设置" } else { "同步与设置" }, false) {
                            self.dialog = Dialog::Connect;
                        }
                        if primary(ui, "AI 助手") {
                            self.chat("");
                        }
                        if !compact && button(ui, "搜索   ⌘ / Ctrl K", false) {
                            self.choose(Page::Library);
                            self.capture = true;
                        }
                    });
                });
            });
        TopBottomPanel::bottom("status")
            .frame(
                Frame::new()
                    .fill(WHITE)
                    .inner_margin(Margin::symmetric(18, 5)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.undo.is_some() && button(ui, "撤销", true) {
                        self.undo();
                    }
                    let w = ui.available_width();
                    ui.allocate_ui_with_layout(
                        vec2(w - 300., 28.),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.add(
                                Label::new(
                                    RichText::new(&self.status)
                                        .color(if self.bad { RED } else { MUTED })
                                        .size(13.),
                                )
                                .truncate(),
                            )
                            .on_hover_text(&self.status);
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, "退出", false) {
                            self.quit = true;
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                        if button(ui, "最近删除", false) {
                            self.dialog = Dialog::Trash;
                        }
                        if let Some(end) = self.focus_end {
                            let secs = end.saturating_sub(epoch()) / 1000;
                            if button(ui, format!("专注 {:02}:{:02}", secs / 60, secs % 60), true)
                            {
                                self.focus_end = None;
                            }
                        } else if button(ui, "专注 25 分", false) {
                            self.focus_title = "休息一下".into();
                            self.focus_end = Some(epoch() + 1500000);
                        }
                    });
                });
            });
        CentralPanel::default().frame(Frame::new().fill(BG).inner_margin(Margin::symmetric(20,16))).show(ctx,|ui|{
            match self.page{
                Page::Day|Page::Library=>self.agenda(ui),
                Page::Week=>if let Some(action)=week::week(ui,&self.state,self.selected){
                    use week::Action::*;
                    match action{
                        Day(d)=>self.go(d),
                        Select(d)=>{self.selected=d;self.month=d.with_day(1).unwrap();}
                        Edit(task)=>self.begin(&task),
                        New(d)=>{self.begin(&V::Null);self.draft.date=d.to_string();}
                        Move(id,d)=>{
                            if let Some(mut t)=rows(&self.state).iter().find(|t|t["id"]==id).cloned(){
                                t["date"]=json!(d.to_string());
                                if zak_core::overlap(&t,rows(&self.state)){self.begin(&t);self.error("新时段有冲突，请调整或确认保存");}
                                else{self.apply(json!({"op":"save","task":{"id":id,"date":d.to_string()}}),"已移动日程");}
                            }
                        }
                    }
                },
                Page::Habits=>if let Some(next)=insights::habits(ui,&self.state,self.selected,today(),&mut self.habit){
                    self.apply(json!({"op":"replace","next":next}),"习惯已更新");
                },
                Page::Stats=>if let Some(d)=insights::insights(ui,&self.state,today(),&mut self.period){self.go(d)}
            }
        });
        self.dialogs(ctx);
    }
    fn floating(&self, ctx: &Context) {
        if !self.ball || ctx.embed_viewports() {
            return;
        }
        let tx = self.tx.clone();
        let n = rows(&self.state)
            .iter()
            .filter(|t| t["date"] == today().to_string() && t["done"] != true)
            .count();
        let id = ViewportId::from_hash_of("zak-orb");
        let options = ViewportBuilder::default()
            .with_title("Zak 快览")
            .with_inner_size([68., 68.])
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top()
            .with_transparent(true)
            .with_active(false)
            .with_taskbar(false)
            .with_position([48., 140.]);
        ctx.show_viewport_deferred(id, options, move |child, _| {
            CentralPanel::default()
                .frame(Frame::NONE)
                .show(child, |ui| {
                    let (area, response) =
                        ui.allocate_exact_size(vec2(68., 68.), Sense::click_and_drag());
                    let pos = area.center();
                    ui.painter().circle_filled(pos, 31., GREEN);
                    ui.painter().circle_stroke(
                        pos,
                        29.,
                        Stroke::new(1., Color32::from_rgb(120, 200, 174)),
                    );
                    ui.painter().text(
                        pos - vec2(0., 6.),
                        Align2::CENTER_CENTER,
                        format!("{n}"),
                        FontId::proportional(21.),
                        WHITE,
                    );
                    ui.painter().text(
                        pos + vec2(0., 12.),
                        Align2::CENTER_CENTER,
                        "待办",
                        FontId::proportional(11.),
                        WHITE,
                    );
                    if response.drag_started() {
                        child.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    if response.clicked()
                        || response.secondary_clicked()
                        || child.input(|i| i.viewport().close_requested())
                    {
                        let action = if response.secondary_clicked() {
                            hotkeys::Action::Capture
                        } else {
                            hotkeys::Action::Toggle
                        };
                        let _ = tx.send(Event::Shortcut(action));
                        child
                            .send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(true));
                        child.request_repaint_of(ViewportId::ROOT);
                    }
                });
        });
    }
}
impl eframe::App for Daily {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.tick(ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.quit && self.ball {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.visible(ctx, false);
        }
        self.shell(ctx);
        self.floating(ctx);
    }
}
fn main() -> eframe::Result<()> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-192.png")).unwrap();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Zak Daily")
            .with_inner_size([1270., 850.])
            .with_min_inner_size([880., 600.])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "Zak Daily",
        options,
        Box::new(|cc| {
            let (store, state) = store::Store::load()?;
            let app = Daily::init(store, state);
            let (tx, ctx) = (app.tx.clone(), cc.egui_ctx.clone());
            hotkeys::install(move |a| {
                let _ = tx.send(Event::Shortcut(a));
                ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(true));
                ctx.request_repaint_of(ViewportId::ROOT);
            });
            Ok(Box::new(app))
        }),
    )
}
#[cfg(test)]
mod desktop_tests;
#[cfg(test)]
mod gallery;
