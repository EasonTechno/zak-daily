//! Exercise the public transaction API against three independently edited replicas.
use serde_json::{json, Value};
use zak_core::{empty, run, sync};

fn edit(base: &Value, device: &str, start: usize) -> Value {
    let updates: Vec<Value> = (start..start + 200)
        .map(|i| json!({"id":format!("item-{i}"),"done":true}))
        .collect();
    let mut branch = run(
        base,
        &json!({
            "op":"apply","device":device,"updates":updates,
            "create":[{"title":format!("从 {device} 新增"),"date":"2026-12-15"}]
        }),
    )
    .unwrap()["state"]
        .take();
    if start < 400 {
        branch = run(
            &branch,
            &json!({"op":"save","device":device,"task":{
                "id":"item-2600","title":format!("并发编辑 {device}")
            }}),
        )
        .unwrap()["state"]
            .take();
    }
    branch
}

#[test]
fn three_devices_preserve_work_in_every_merge_order() {
    let mut data = empty();
    data["tasks"]=Value::Array((0..3000).map(|i|json!({
        "id":format!("item-{i}"),"title":format!("日程 {i}"),"date":"2026-12-15",
        "time":"","cat":"c0","done":false,"important":false,"notes":"阅读 📖","duration":30
    })).collect());
    let base = run(
        &empty(),
        &json!({"op":"import","device":"first","next":data}),
    )
    .unwrap()["state"]
        .take();
    let copies = [
        edit(&base, "phone", 0),
        edit(&base, "windows", 200),
        edit(&base, "mac", 400),
    ];
    let mut reference = None;
    for [a, b, c] in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let pair = sync::merge(&copies[a], &copies[b]).unwrap();
        let merged = sync::merge(&pair, &copies[c]).unwrap();
        let rows = merged["tasks"].as_array().unwrap();
        assert_eq!(rows.len(), 3004);
        assert_eq!(rows.iter().filter(|t| t["done"] == true).count(), 600);
        for name in ["phone", "windows", "mac"] {
            assert!(rows.iter().any(|t| t["title"] == format!("从 {name} 新增")));
        }
        for name in ["phone", "windows"] {
            assert!(rows.iter().any(|t| t["title"]
                .as_str()
                .unwrap()
                .contains(&format!("并发编辑 {name}"))));
        }
        if let Some(first) = &reference {
            assert!(first == &merged, "diverged in order {a}, {b}, {c}");
        } else {
            reference = Some(merged);
        }
    }
    let merged = reference.unwrap();
    let password = "synthetic-test-data-only";
    let envelope = sync::seal(&merged, password).unwrap();
    assert!(!envelope.to_string().contains("阅读"));
    let unlocked = sync::open(&envelope, password).unwrap();
    assert!(merged == unlocked);
    assert!(sync::merge(&unlocked, &copies[0]).unwrap() == merged);
}
