//! Opt-in gallery of the desktop UI. Never open the device's live store.
use super::*;

fn sample_habits(day: NaiveDate) -> V {
    let mut habits = Vec::new();
    for (icon, name, goal, unit, current, skip) in [
        (1, "每天喝水", 8, "杯", 6, 5),
        (2, "晨间阅读", 30, "分钟", 30, 11),
        (0, "户外步行", 40, "分钟", 25, 4),
        (3, "睡前拉伸", 1, "次", 0, 7),
    ] {
        let mut logs = json!({});
        for back in 0..28 {
            let amount = if back == 0 {
                current
            } else if back % skip == 0 {
                goal / 2
            } else {
                goal
            };
            if amount > 0 {
                logs[(day - Duration::days(back)).to_string()] = json!(amount);
            }
        }
        habits.push(json!({
            "id": format!("habit-{icon}"), "name": name, "icon": icon,
            "unit": unit, "goal": goal, "start": (day - Duration::days(27)).to_string(),
            "days": [1, 2, 3, 4, 5, 6, 7], "archived": false, "logs": logs
        }));
    }
    V::Array(habits)
}

fn sample_data(day: NaiveDate) -> V {
    let mut state = zak_core::empty();
    state["habits"] = sample_habits(day);
    let mut tasks = views::examples(day);
    let date = |offset| (day + Duration::days(offset)).to_string();
    // Keep the app's example day intact. Fill the rest of the week even if
    // the gallery is generated on Monday, and give the planner two drafts.
    tasks.extend([
        json!({"title":"整理用户访谈提纲","date":date(1),"duration":45,"cat":"c0",
               "important":true,"deadline":date(1),"tags":["调研"]}),
        json!({"title":"预约周末的羽毛球场","date":date(1),"duration":15,"cat":"c3"}),
        json!({"title":"与同事确认样稿","date":date(2),"time":"14:30","duration":45,"cat":"c0","tags":["设计"]}),
        json!({"title":"复习摄影课笔记","date":date(2),"time":"19:00","duration":30,"cat":"c2"}),
        json!({"title":"月度项目复盘","date":date(3),"time":"15:00","duration":60,"cat":"c0","important":true}),
        json!({"title":"游泳训练","date":date(3),"time":"18:30","duration":45,"cat":"c3"}),
        json!({"title":"去图书馆还书","date":date(4),"time":"10:00","duration":30,"cat":"c2"}),
        json!({"title":"逛市集，买鲜花","date":date(4),"time":"14:00","duration":60,"cat":"c1"}),
        json!({"title":"沿河骑行","date":date(5),"time":"08:30","duration":60,"cat":"c3"}),
        json!({"title":"和家人吃晚饭","date":date(5),"time":"18:00","duration":90,"cat":"c1"}),
        json!({"title":"选出本月的相册照片","date":date(6),"time":"13:00","duration":45,"cat":"c1"}),
        json!({"title":"准备下周例会","date":date(6),"time":"16:00","duration":30,"cat":"c0"}),
        json!({"title":"列一份旅行清单","date":"","inbox":true,"cat":"c1"}),
        json!({"title":"收集下期读书会选题","date":"","inbox":true,"cat":"c2"}),
    ]);
    run(
        &state,
        &json!({"op":"apply","create":tasks,"device":"preview"}),
    )
    .expect("Gallery fixtures must pass the normal transaction checks")["state"]
        .take()
}

#[test]
#[ignore = "Writes the native documentation gallery from local demo data"]
fn gallery() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("docs/native");
    std::fs::create_dir_all(&dir).unwrap();
    let data = sample_data(today());
    for (file, page) in [
        ("main.png", Page::Day),
        ("week.png", Page::Week),
        ("stats.png", Page::Stats),
        ("habits.png", Page::Habits),
        ("assistant.png", Page::Day),
        ("library.png", Page::Library),
    ] {
        // Each screenshot has its own egui context, including its font and
        // image atlas. Do not reuse the previous context's texture handles.
        let store = store::Store {
            dir: std::env::temp_dir().join(format!("zak-preview-{}", zak_core::id())),
            device: "preview".into(),
            read_only: false,
        };
        let mut app = Daily::init(store, data.clone());
        app.choose(page);
        if page == Page::Library {
            app.tab = 5; // 未来七天
        }
        if file == "assistant.png" {
            // Tomorrow always has room, even if the test runs late at night.
            app.chat("帮我安排一下明天的未定时待办");
            assert_eq!(items(&app.answer["updates"]).len(), 2);
        }
        screenshot::shot(dir.join(file).to_str().unwrap(), 1340, 890, |ctx| {
            app.shell(ctx)
        });
        assert_eq!(app.state, data, "Rendering {file} modified the preview");
    }
}
