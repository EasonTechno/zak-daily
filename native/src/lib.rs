//! Shared native transaction engine. Both desktop and Android call the same functions.
//! The caller owns storage and transport. All input is untrusted, including backups.
pub mod assistant;
pub mod sync;
use chrono::{Datelike, Duration, Months, NaiveDate, NaiveTime};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    time::{SystemTime, UNIX_EPOCH},
};

type R<T> = Result<T, String>;
pub fn empty() -> Value {
    json!({"version":1,"tasks":[],"categories":[{"id":"c0","name":"工作","color":0},{"id":"c1","name":"生活","color":1},{"id":"c2","name":"学习","color":2},{"id":"c3","name":"健康","color":3}],"habits":[],"templates":[],"trash":[]})
}
pub fn id() -> String {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).expect("system randomness");
    bytes.iter().map(|x| format!("{x:02x}")).collect()
}
pub fn epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn strval(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn valid_id(v: &Value) -> bool {
    let s = strval(v);
    !s.is_empty()
        && s.len() <= 100
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
}
fn date(v: &Value) -> Option<NaiveDate> {
    let s = strval(v);
    if s.len() != 10 {
        return None;
    }
    s.parse::<NaiveDate>()
        .ok()
        .filter(|d| d.year() >= 1000 && d.year() <= 9999 && d.to_string() == s)
}
fn label(v: &Value, max: usize) -> bool {
    let s = strval(v);
    !s.trim().is_empty() && s.chars().count() <= max && !s.contains('\0')
}
fn ensure(cond: bool, why: &str) -> R<()> {
    if cond {
        Ok(())
    } else {
        Err(why.into())
    }
}
fn check_task(t: &Value) -> R<()> {
    ensure(
        valid_id(&t["id"]) && label(&t["title"], 180),
        "待办编号或标题无效",
    )?;
    let time = strval(&t["time"]);
    let inbox = t["inbox"] == true;
    ensure(
        t["time"].is_string()
            && t["date"].is_string()
            && if inbox {
                t["date"] == ""
                    && time.is_empty()
                    && t["remind"] != true
                    && matches!(strval(&t["repeat"]), "" | "none")
            } else {
                date(&t["date"]).is_some()
            },
        "计划日期无效，收集箱不能设置时间或重复",
    )?;
    ensure(
        time.is_empty() || time.len() == 5 && NaiveTime::parse_from_str(time, "%H:%M").is_ok(),
        "时间格式应为 09:30",
    )?;
    ensure(t["remind"] != true || !time.is_empty(), "请为提醒设置时间")?;
    ensure(
        t["notes"].is_string()
            && strval(&t["notes"]).chars().count() <= 2000
            && t["cat"].is_string()
            && t["done"].is_boolean()
            && t["important"].is_boolean(),
        "待办属性无效",
    )?;
    ensure(
        t["duration"].is_null() || matches!(t["duration"].as_u64(), Some(1..=1440)),
        "时长应为 1 到 1440 分钟",
    )?;
    ensure(
        t["lead"].is_null() || matches!(t["lead"].as_u64(), Some(0..=10080)),
        "提醒提前量无效",
    )?;
    ensure(
        t["deadline"].is_null() || t["deadline"] == "" || date(&t["deadline"]).is_some(),
        "截止日期格式无效",
    )?;
    ensure(
        matches!(
            strval(&t["repeat"]),
            "" | "none" | "daily" | "workdays" | "weekly" | "monthly"
        ),
        "不支持此重复规则",
    )?;
    ensure(
        t["tags"].is_null()
            || t["tags"].is_array()
                && arr(&t["tags"]).len() <= 12
                && arr(&t["tags"]).iter().all(|v| label(v, 24)),
        "最多 12 个标签，每个最多 24 字",
    )?;
    ensure(
        t["subtasks"].is_null()
            || t["subtasks"].is_array()
                && arr(&t["subtasks"]).len() <= 100
                && arr(&t["subtasks"])
                    .iter()
                    .all(|v| label(&v["title"], 150) && v["done"].is_boolean()),
        "子任务格式无效",
    )
}
pub fn validate(s: &Value) -> R<()> {
    ensure(
        s["version"] == 1 && s["tasks"].is_array() && s["categories"].is_array(),
        "请选用 Zak Daily 日程备份",
    )?;
    for key in ["tasks", "categories", "habits", "templates", "trash"] {
        if s[key].is_null() {
            continue;
        }
        let list = s[key].as_array().ok_or("记录格式无效")?;
        ensure(list.len() <= 50000, "数据集过大")?;
        let mut seen = HashSet::new();
        for row in list {
            if key == "trash" {
                check_task(&row["task"])?;
                continue;
            }
            ensure(
                valid_id(&row["id"]) && seen.insert(strval(&row["id"])),
                "编号无效或重复",
            )?;
            if key == "tasks" {
                check_task(row)?;
            } else {
                ensure(label(&row["name"], 160), "名称为空或过长")?;
            }
            if key == "habits" {
                ensure(
                    row["logs"].is_object() && matches!(row["goal"].as_u64(), Some(1..=99999)),
                    "打卡记录无效",
                )?;
            }
        }
    }
    Ok(())
}
fn defaults(mut s: Value) -> R<Value> {
    validate(&s)?;
    for k in ["habits", "templates", "trash"] {
        if s[k].is_null() {
            s[k] = json!([])
        }
    }
    Ok(s)
}
fn patch(task: &mut Value, fields: &Value) -> R<()> {
    ensure(fields.is_object(), "缺少待办")?;
    for key in [
        "title",
        "date",
        "time",
        "notes",
        "cat",
        "done",
        "important",
        "duration",
        "repeat",
        "remind",
        "lead",
        "tags",
        "subtasks",
        "deadline",
        "inbox",
        "anchor",
        "sourceUid",
    ] {
        if let Some(v) = fields.get(key) {
            task[key] = v.clone();
        }
    }
    let title = strval(&task["title"]).trim().to_owned();
    task["title"] = json!(title);
    ensure(label(&task["title"], 150), "待办标题应为 1 至 150 字")?;
    if task["date"] == "" {
        task["inbox"] = json!(true);
    } else {
        task.as_object_mut().unwrap().remove("inbox");
    }
    if task["deadline"] == "" {
        task.as_object_mut().unwrap().remove("deadline");
    }
    check_task(task)
}
fn save(tasks: &mut Vec<Value>, v: &Value) -> R<()> {
    let key = strval(&v["id"]);
    if key.is_empty() {
        let mut t = json!({"id":id(),"title":"","date":"","time":"","duration":30,"important":false,"cat":"","notes":"","done":false});
        patch(&mut t, v)?;
        tasks.insert(0, t);
    } else {
        let t = tasks
            .iter_mut()
            .find(|x| x["id"] == key)
            .ok_or("找不到待办")?;
        if v.get("date").is_some() && v["date"] != t["date"] {
            t.as_object_mut().unwrap().remove("anchor");
        }
        patch(t, v)?;
    }
    Ok(())
}
fn toggle(tasks: &mut Vec<Value>, key: &str, now: u64) -> R<()> {
    let t = tasks
        .iter_mut()
        .find(|x| x["id"] == key)
        .ok_or("找不到待办")?;
    if t["done"] == true {
        t["done"] = json!(false);
        t.as_object_mut().unwrap().remove("completedAt");
        return Ok(());
    }
    t["done"] = json!(true);
    t["completedAt"] = json!(now);
    if !t["nextId"].is_null() {
        return Ok(());
    }
    let Some(start) = date(&t["date"]) else {
        return Ok(());
    };
    let anchor = t["anchor"]
        .as_u64()
        .unwrap_or(start.day() as u64)
        .clamp(1, 31) as u32;
    let next = match strval(&t["repeat"]) {
        "daily" => start + Duration::days(1),
        "workdays" => {
            start
                + Duration::days(match start.weekday().number_from_monday() {
                    5 => 3,
                    6 => 2,
                    _ => 1,
                })
        }
        "weekly" => start + Duration::days(7),
        "monthly" => {
            let first = start.with_day(1).unwrap() + Months::new(1);
            (first + Duration::days(i64::from(anchor) - 1))
                .min(first + Months::new(1) - Duration::days(1))
        }
        _ => return Ok(()),
    };
    if next.year() > 9999 {
        return Ok(());
    }
    let mut child = t.clone();
    child["id"] = json!(id());
    t["nextId"] = child["id"].clone();
    child["date"] = json!(next.to_string());
    child["anchor"] = json!(anchor);
    child["done"] = json!(false);
    for k in ["completedAt", "sourceUid", "updated", "sample"] {
        child.as_object_mut().unwrap().remove(k);
    }
    if let Some(end) = date(&t["deadline"]) {
        let target = end + (next - start);
        if target.year() <= 9999 {
            child["deadline"] = json!(target.to_string())
        } else {
            child.as_object_mut().unwrap().remove("deadline");
        }
    }
    if let Some(steps) = child["subtasks"].as_array_mut() {
        for step in steps {
            step["done"] = json!(false);
        }
    }
    tasks.insert(0, child);
    Ok(())
}
pub fn overlap(task: &Value, tasks: &[Value]) -> bool {
    fn range(t: &Value) -> Option<(i64, i64)> {
        if t["done"] == true {
            return None;
        }
        let time = NaiveTime::parse_from_str(strval(&t["time"]), "%H:%M").ok()?;
        let start = date(&t["date"])?.and_time(time).and_utc().timestamp() / 60;
        Some((
            start,
            start + t["duration"].as_i64().unwrap_or(30).clamp(1, 1440),
        ))
    }
    if let Some((a, b)) = range(task) {
        return tasks
            .iter()
            .any(|t| t["id"] != task["id"] && range(t).is_some_and(|(x, y)| a < y && x < b));
    }
    false
}

pub fn run(s: &Value, r: &Value) -> R<Value> {
    let op = strval(&r["op"]);
    match op {
        "new" => return Ok(json!({"state":empty()})),
        "open" => return Ok(json!({"state":sync::open(&r["envelope"],strval(&r["pass"]))?})),
        "read" => return Ok(json!({"state":defaults(s.clone())?})),
        _ => (),
    }
    let mut next = defaults(s.clone())?;
    let now = epoch();
    let key = strval(&r["id"]);
    let tasks = next["tasks"].as_array_mut().unwrap();
    match op {
        "ask" | "prompt" | "decode" => return assistant::ask(s, r),
        "seal" => return Ok(json!({"envelope":sync::seal(s,strval(&r["pass"]))?})),
        "merge" => return Ok(json!({"state":sync::merge(s,&r["remote"])?})),
        "import" | "replace" => next = defaults(r["next"].clone())?,
        "save" => save(tasks, &r["task"])?,
        "toggle" => toggle(tasks, key, now)?,
        "remove" => {
            let at = tasks
                .iter()
                .position(|t| t["id"] == key)
                .ok_or("任务已不存在")?;
            let task = tasks.remove(at);
            let bin = next["trash"].as_array_mut().unwrap();
            bin.retain(|r| r["task"]["id"] != key);
            bin.insert(0, json!({"task":task,"deletedAt":now}));
            bin.truncate(500);
        }
        "restore" => {
            let trash = next["trash"].as_array_mut().unwrap();
            let at = trash
                .iter()
                .position(|r| r["task"]["id"] == key)
                .ok_or("未找到已删除的待办")?;
            let mut t = trash.remove(at)["task"].take();
            if !arr(&next["categories"]).iter().any(|c| c["id"] == t["cat"]) {
                t["cat"] = json!("");
            }
            next["tasks"].as_array_mut().unwrap().insert(0, t);
        }
        "apply" => {
            let create = arr(&r["create"]);
            let updates = arr(&r["updates"]);
            ensure(
                (1..=2000).contains(&(create.len() + updates.len())),
                "请先选择待办，每次最多 2000 条",
            )?;
            let mut seen = HashSet::new();
            for u in updates {
                let id = strval(&u["id"]);
                ensure(
                    !id.is_empty() && seen.insert(id),
                    "请重新预览，部分待办重复或已变更",
                )?;
                ensure(
                    u.as_object().is_some_and(|o| {
                        o.keys().all(|k| {
                            matches!(
                                k.as_str(),
                                "id" | "time"
                                    | "date"
                                    | "duration"
                                    | "done"
                                    | "important"
                                    | "subtasks"
                                    | "cat"
                                    | "deadline"
                                    | "tags"
                                    | "inbox"
                            )
                        })
                    }),
                    "包含未知操作",
                )?;
                let before = tasks.iter().find(|t| t["id"] == id).ok_or("待办已变化")?;
                let was = before["done"].clone();
                let mut p = u.clone();
                p.as_object_mut().unwrap().remove("done");
                save(tasks, &p)?;
                if u["done"].is_boolean() && u["done"] != was {
                    toggle(tasks, id, now)?;
                }
            }
            for t in create.iter().rev() {
                ensure(t["id"].is_null() || t["id"] == "", "新待办不应指定编号")?;
                save(tasks, t)?;
            }
            if r["allowConflict"] != true {
                for t in tasks.iter() {
                    let id = strval(&t["id"]);
                    if !t["time"].is_null()
                        && t["time"] != ""
                        && (updates.iter().any(|p| {
                            p["id"] == id
                                && ["date", "time", "duration"]
                                    .iter()
                                    .any(|k| p.get(k).is_some())
                        }) || !arr(&s["tasks"]).iter().any(|p| p["id"] == id))
                    {
                        ensure(!overlap(t, tasks), "与已有安排冲突，请调整时间后再试")?;
                    }
                }
            }
        }
        _ => return Err("未知操作".into()),
    }
    validate(&next)?;
    sync::stamp(s, &mut next, now, strval(&r["device"]));
    validate(&next)?;
    Ok(json!({"state":next}))
}
pub fn process(input: &[u8]) -> Vec<u8> {
    let result = std::panic::catch_unwind(|| -> R<Value> {
        ensure(input.len() <= 32 * 1024 * 1024, "请求过大")?;
        let r: Value = serde_json::from_slice(input).map_err(|_| "数据格式错误")?;
        let mut out = run(&r["state"], &r)?;
        out["ok"] = json!(true);
        Ok(out)
    })
    .unwrap_or_else(|_| Err("无法处理该记录，请保留原始备份".into()));
    serde_json::to_vec(&result.unwrap_or_else(|error| json!({"ok":false,"error":error}))).unwrap()
}
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_zakdaily_app_MainActivity_call(
    env: jni::JNIEnv,
    _class: jni::objects::JClass,
    input: jni::objects::JByteArray,
) -> jni::sys::jbyteArray {
    match env
        .convert_byte_array(input)
        .and_then(|b| env.byte_array_from_slice(&process(&b)))
    {
        Ok(v) => v.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn exec(s: &Value, mut r: Value) -> Value {
        r["device"] = json!("host");
        r["state"] = s.clone();
        let v: Value = serde_json::from_slice(&process(&serde_json::to_vec(&r).unwrap())).unwrap();
        assert_eq!(v["ok"], true, "{}", v["error"]);
        v["state"].clone()
    }
    #[test]
    fn roundtrip() {
        let s = exec(
            &empty(),
            json!({"op":"save","task":{"title":"写计划","date":"2028-01-31","repeat":"monthly","deadline":"2028-02-02","tags":["出行"]}}),
        );
        let t = &s["tasks"][0];
        let s1 = exec(&s, json!({"op":"toggle","id":t["id"]}));
        assert_eq!(s1["tasks"][0]["date"], "2028-02-29");
        assert_eq!(s1["tasks"][0]["deadline"], "2028-03-02");
        let s2 = exec(&s1, json!({"op":"toggle","id":s1["tasks"][0]["id"]}));
        assert_eq!(s2["tasks"][0]["date"], "2028-03-31");
        let s3 = exec(&s2, json!({"op":"remove","id":t["id"]}));
        assert_eq!(s3["trash"][0]["task"]["title"], "写计划");
        let s4 = exec(&s3, json!({"op":"restore","id":t["id"]}));
        assert_eq!(s4["tasks"][0]["tags"][0], "出行");
    }
    #[test]
    fn no_partial_writes() {
        let s = exec(
            &empty(),
            json!({"op":"save","task":{"title":"夜班","date":"2028-01-31","time":"23:30","duration":120}}),
        );
        let invalid = run(
            &s,
            &json!({"op":"apply","create":[{"title":"可行","date":"2028-01-31"},{"title":"冲突","date":"2028-02-01","time":"00:30"}]}),
        );
        assert!(invalid.is_err());
        assert_eq!(arr(&s["tasks"]).len(), 1);
    }
    #[test]
    fn inbox() {
        let s = exec(&empty(), json!({"op":"save","task":{"title":"看书"}}));
        assert_eq!(s["tasks"][0]["inbox"], true);
        let scheduled = exec(
            &s,
            json!({"op":"save","task":{"id":s["tasks"][0]["id"],"date":"2027-02-28"}}),
        );
        assert!(scheduled["tasks"][0]["inbox"].is_null());
    }
}
