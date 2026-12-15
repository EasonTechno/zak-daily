use super::*;
fn instance() -> Daily {
    let dir = std::env::temp_dir().join(zak_core::id());
    std::fs::create_dir_all(&dir).unwrap();
    Daily::init(
        store::Store {
            dir,
            device: zak_core::id(),
            read_only: false,
        },
        zak_core::empty(),
    )
}
fn android(mut req: V, s: &V) -> V {
    req["state"] = s.clone();
    req["device"] = json!("android-test-device");
    let data = zak_core::process(&serde_json::to_vec(&req).unwrap());
    let mut reply: V = serde_json::from_slice(&data).unwrap();
    assert_eq!(reply["ok"], true, "{}", reply["error"]);
    reply["state"].take()
}
#[test]
fn native_file_handoff_and_concurrent_edits() {
    let mut app = instance();
    app.network.password = "test-password-never-persist".into();
    let pass = "offline test phrase for roundtrip only";
    assert!(app.apply(
        json!({"op":"save","task":{"date":"2027-03-10","time":"13:00","title":"整理项目笔记"}}),
        "保存"
    ));
    let path = app
        .store
        .encrypted(&sync::seal(&app.state, pass).unwrap())
        .unwrap();
    let body = std::fs::read_to_string(&path).unwrap();
    assert!(!body.contains("整理项目笔记") && !body.contains(pass));
    let opened = android(
        json!({"op":"open","pass":pass,"envelope":store::read_envelope(&path).unwrap()}),
        &zak_core::empty(),
    );
    let id = opened["tasks"][0]["id"].clone();
    let moved = android(
        json!({"op":"save","task":{"id":id,"time":"15:00"}}),
        &opened,
    );
    assert!(app.apply(json!({"op":"save","task":{"id":id,"time":"16:00"}}), "移动"));
    app.sync_result(moved.clone()).unwrap();
    assert_eq!(rows(&app.state).len(), 2);
    assert!(rows(&app.state)
        .iter()
        .any(|t| text(&t["title"]).contains("冲突副本")));
    let result = android(json!({"op":"merge","remote":app.state}), &moved);
    assert_eq!(rows(&result), rows(&app.state));
    let saved = std::fs::read_to_string(app.store.dir.join("daily.json")).unwrap();
    assert!(!saved.contains(&app.network.password));
    std::fs::remove_dir_all(app.store.dir).unwrap();
}
#[test]
fn old_json_recovery_then_undo_is_durable() {
    let mut app = instance();
    let input = json!({"version":1,"tasks":[{"id":"a","title":"复习","date":"2028-02-29","time":"","notes":"第一章","cat":"","done":false,"important":false}],"categories":[]});
    let path = app.store.backup(&input).unwrap();
    app.path = path.display().to_string();
    app.load_preview();
    assert!(app.dialog == Dialog::Import);
    assert!(app.apply(json!({"op":"import","next":app.pending}), "导入"));
    assert!(app.apply(json!({"op":"remove","id":"a"}), "删除"));
    app.undo();
    let recovered = store::read(&app.store.dir.join("daily.json")).unwrap();
    assert_eq!(recovered["tasks"][0]["notes"], "第一章");
    std::fs::remove_dir_all(app.store.dir).unwrap();
}
#[test]
fn native_ui_creates_and_completes_tasks() {
    let mut app = instance();
    let ctx = Context::default();
    let frame = |app: &mut Daily, events: Vec<EventInput>| {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1340., 890.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| app.shell(ctx));
    };
    for _ in 0..3 {
        frame(&mut app, vec![]);
    }
    let tap = |p: Pos2, app: &mut Daily| {
        for pressed in [true, false] {
            frame(
                app,
                vec![
                    EventInput::PointerMoved(p),
                    EventInput::PointerButton {
                        pos: p,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
    };
    tap(pos2(960., 246.), &mut app);
    assert!(app.dialog == Dialog::Edit);
    app.dialog = Dialog::Off;
    assert!(app.apply(
        json!({"op":"save","task":{"title":"核对日程","date":today().to_string()}}),
        "保存"
    ));
    for _ in 0..3 {
        frame(&mut app, vec![]);
    }
    tap(pos2(360., 379.), &mut app);
    assert_eq!(app.state["tasks"][0]["done"], true);
    std::fs::remove_dir_all(app.store.dir).unwrap();
}
use eframe::egui::Event as EventInput;
