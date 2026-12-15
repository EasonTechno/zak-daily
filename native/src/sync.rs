//! Native synchronization protocol, version 1.
//!
//! The outer JSON is the six-field envelope accepted by SyncEnvelope.java.
//! The authenticated domain and plaintext differ from the historical web
//! preview. Never let an older client silently strip per-record clocks.
//!
//! Only the synchronized collections and deletion metadata go on the wire.
//! An item's vector clock records causal order. Wall-clock times are for the
//! user and for deterministic ordering, never proof that an edit is newer.

use aes_gcm::{
    aead::{Aead, Payload},
    Aes256Gcm, KeyInit, Nonce,
};
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine,
};
use pbkdf2::pbkdf2_hmac;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const FORMAT: &str = "zak-daily-sync";
const AAD: &[u8] = b"zak-daily-sync/native/1";
const ROUNDS: u32 = 600_000;
const LIMIT: usize = 6 * 1024 * 1024;
const LARGE: &str = "加密同步文件超过 6 MiB，请先备份并整理数据。";
const INVALID: &str = "同步文件格式无效或版本不兼容。";
const BAD_CLOCK: &str = "同步记录不完整，请检查备份，避免覆盖其他设备的修改。";
const DECRYPT: &str = "无法解密，请检查口令、原生版文件格式和文件完整性。";
const KINDS: [&str; 4] = ["categories", "tasks", "habits", "templates"];

type Clock = BTreeMap<String, u64>;
type Rows = BTreeMap<String, Record>;
type Result<T, E = String> = std::result::Result<T, E>;

fn passphrase(pass: &str) -> Result<()> {
    let text = pass.trim();
    if pass.len() > 2048
        || text.chars().count() < 14
        || text.chars().collect::<BTreeSet<_>>().len() < 6
    {
        return Err("请使用至少 14 个字符的独立长口令，并避免大量重复字符。".into());
    }
    Ok(())
}

fn cipher(pass: &str, salt: &[u8]) -> Aes256Gcm {
    let mut key = [0u8; 32];
    pbkdf2_hmac::<Sha256>(pass.as_bytes(), salt, ROUNDS, &mut key);
    let aes = Aes256Gcm::new((&key).into());
    key.fill(0);
    aes
}

fn project(state: &Value) -> Result<Value> {
    crate::validate(state)?;
    let mut out = Map::new();
    for key in [
        "version",
        "tasks",
        "categories",
        "trash",
        "habits",
        "templates",
        "deleted",
        "sync",
    ] {
        if let Some(v) = state.get(key) {
            out.insert(key.into(), v.clone());
        }
    }
    let result = Value::Object(out);
    check_metadata(&result)?;
    Ok(result)
}

pub fn seal(state: &Value, pass: &str) -> Result<Value, String> {
    passphrase(pass)?;
    let plain = serde_json::to_vec(&project(state)?).map_err(|_| INVALID)?;
    if plain.len() > LIMIT * 3 / 4 {
        return Err(LARGE.into());
    }
    let mut random = [0; 28];
    getrandom::getrandom(&mut random).map_err(|_| "无法生成安全的随机数。")?;
    let (salt, iv) = random.split_at(16);
    let bytes = cipher(pass, salt)
        .encrypt(
            Nonce::from_slice(iv),
            Payload {
                msg: &plain,
                aad: AAD,
            },
        )
        .map_err(|_| "文件加密失败。")?;
    let doc = json!({
        "format": FORMAT, "version": 1, "iterations": ROUNDS,
        "salt": STANDARD.encode(salt), "iv": STANDARD.encode(iv),
        "ciphertext": STANDARD.encode(bytes)
    });
    if doc.to_string().len() > LIMIT {
        return Err(LARGE.into());
    }
    Ok(doc)
}

pub fn open(envelope: &Value, pass: &str) -> Result<Value, String> {
    passphrase(pass)?;
    if envelope.as_object().map(Map::len) != Some(6)
        || envelope["format"] != FORMAT
        || envelope["version"] != 1
        || envelope["iterations"] != ROUNDS
    {
        return Err(INVALID.into());
    }
    let decode = |field: &str| -> Result<Vec<u8>> {
        let s = envelope[field].as_str().ok_or(INVALID)?;
        if s.len() > LIMIT {
            return Err(LARGE.into());
        }
        STANDARD.decode(s).map_err(|_| INVALID.to_string())
    };
    let salt = decode("salt")?;
    let iv = decode("iv")?;
    let bytes = decode("ciphertext")?;
    if salt.len() != 16 || iv.len() != 12 || bytes.len() < 16 {
        return Err(INVALID.into());
    }
    if envelope.to_string().len() > LIMIT {
        return Err(LARGE.into());
    }
    let plain = cipher(pass, &salt)
        .decrypt(
            Nonce::from_slice(&iv),
            Payload {
                msg: &bytes,
                aad: AAD,
            },
        )
        .map_err(|_| DECRYPT)?;
    let state: Value = serde_json::from_slice(&plain).map_err(|_| INVALID)?;
    project(&state)
}

// Android and desktop can serialize the same object with different key order.
fn canonical(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<_> = map.keys().collect();
            keys.sort_unstable();
            Value::Object(
                keys.into_iter()
                    .map(|k| (k.clone(), canonical(&map[k])))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.iter().map(canonical).collect()),
        other => other.clone(),
    }
}

fn fingerprint(value: &Value) -> String {
    let hash = Sha256::digest(canonical(value).to_string().as_bytes());
    URL_SAFE_NO_PAD.encode(&hash[..16])
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-' || c == b'.')
}

fn timestamp(value: &Value) -> Result<u64> {
    value
        .as_u64()
        .filter(|n| (1..=8_640_000_000_000_000).contains(n))
        .ok_or_else(|| BAD_CLOCK.into())
}

fn array<'a>(state: &'a Value, key: &str) -> Result<&'a [Value]> {
    match state.get(key) {
        Some(Value::Array(items)) => Ok(items),
        None => Ok(&[]),
        _ => Err(INVALID.into()),
    }
}

fn object<'a>(state: &'a Value, key: &str) -> Result<Option<&'a Map<String, Value>>> {
    state
        .get(key)
        .map(|v| v.as_object().ok_or_else(|| BAD_CLOCK.into()))
        .transpose()
}

fn check_metadata(state: &Value) -> Result<()> {
    if let Some(meta) = object(state, "sync")? {
        if meta.get("v") != Some(&json!(1))
            || meta
                .keys()
                .any(|k| k != "v" && !KINDS.contains(&k.as_str()))
        {
            return Err(BAD_CLOCK.into());
        }
    }
    for kind in KINDS {
        rows(state, kind, true)?;
    }
    Ok(())
}

#[derive(Clone)]
struct Record {
    // Exactly one active item or a tombstone. A soft-deleted task can also
    // retain its recovery payload until the user empties the trash.
    item: Option<Value>,
    removed: u64,
    trash: Option<Value>,
    clock: Clock,
}

impl Record {
    fn deleted(at: u64) -> Self {
        Self {
            item: None,
            removed: at,
            trash: None,
            clock: Clock::new(),
        }
    }

    fn active(item: &Value) -> Self {
        Self {
            item: Some(item.clone()),
            ..Self::deleted(0)
        }
    }

    fn semantic(&self) -> Value {
        if let Some(mut item) = self.item.clone() {
            if let Some(map) = item.as_object_mut() {
                map.remove("updated");
            }
            return item;
        }
        json!({"deleted": true, "trash": self.trash})
    }

    fn updated(&self) -> u64 {
        self.item
            .as_ref()
            .and_then(|v| v["updated"].as_u64())
            .unwrap_or(self.removed)
    }

    fn rank(&self) -> (bool, bool, u64, String) {
        // A concurrent deletion keeps the original ID. The edit survives as
        // a visible copy. A permanent purge beats a concurrent soft delete.
        let tie = self
            .item
            .as_ref()
            .map(fingerprint)
            .unwrap_or_else(|| fingerprint(&self.semantic()));
        (
            self.item.is_none(),
            self.trash.is_none(),
            self.updated(),
            tie,
        )
    }
}

fn item_id(item: &Value) -> Result<&str> {
    item["id"]
        .as_str()
        .filter(|s| valid_id(s))
        .ok_or_else(|| INVALID.into())
}

fn rows(state: &Value, kind: &str, with_clock: bool) -> Result<Rows> {
    let mut result = Rows::new();
    for item in array(state, kind)? {
        let id = item_id(item)?;
        if result.insert(id.into(), Record::active(item)).is_some() {
            return Err("同一集合中存在重复编号，请先检查数据。".into());
        }
    }
    if kind == "tasks" {
        for entry in array(state, "trash")? {
            let id = item_id(&entry["task"])?;
            let mut row = Record::deleted(timestamp(&entry["deletedAt"])?);
            row.trash = Some(entry.clone());
            if let Some(other) = result.get(id) {
                if with_clock || other.item.is_none() {
                    return Err(INVALID.into());
                }
                // A restored task in a local draft supersedes its stale trash row.
                continue;
            }
            result.insert(id.into(), row);
        }
        if let Some(deleted) = object(state, "deleted")? {
            for (id, value) in deleted {
                if !valid_id(id) {
                    return Err(BAD_CLOCK.into());
                }
                let at = timestamp(value)?;
                let row = result
                    .entry(id.clone())
                    .or_insert_with(|| Record::deleted(at));
                if row.item.is_some() {
                    if with_clock {
                        return Err(BAD_CLOCK.into());
                    }
                } else {
                    row.removed = row.removed.max(at);
                }
            }
        }
    }
    if with_clock {
        if let Some(table) = object(&state["sync"], kind)? {
            for (id, counters) in table {
                let values = counters.as_object().ok_or(BAD_CLOCK)?;
                if !valid_id(id) || values.is_empty() || values.len() > 512 {
                    return Err(BAD_CLOCK.into());
                }
                // A missing optional collection on an old client is handled by
                // stamp(). A clock with no visible item is the deletion marker.
                let row = result
                    .entry(id.clone())
                    .or_insert_with(|| Record::deleted(1));
                for (device, count) in values {
                    if !valid_id(device) {
                        return Err(BAD_CLOCK.into());
                    }
                    row.clock.insert(device.clone(), timestamp(count)?);
                }
            }
        }
        for row in result.values_mut() {
            if row.clock.is_empty() {
                // Different legacy snapshots are independent, even if their
                // wall-clock times happen to match.
                row.clock
                    .insert(format!("b{}", fingerprint(&row.semantic())), 1);
            }
        }
    }
    Ok(result)
}

fn write_rows(out: &mut Value, kind: &str, rows: Rows, original: &[Value]) {
    let mut order = BTreeMap::new();
    for (i, item) in original.iter().enumerate() {
        if let Ok(id) = item_id(item) {
            order.insert(id, i);
        }
    }
    let mut items = Vec::new();
    let mut deleted = Map::new();
    let mut trash = Vec::new();
    let mut clocks = Map::new();
    for (id, row) in rows {
        clocks.insert(id.clone(), json!(row.clock));
        if let Some(item) = row.item {
            items.push(item);
        } else if kind == "tasks" {
            deleted.insert(id, json!(row.removed));
            if let Some(entry) = row.trash {
                trash.push(entry);
            }
        }
    }
    // Preserve the user's local order on an ordinary save. During convergence
    // both devices write the same deterministic order, independent of direction.
    if !original.is_empty() {
        items.sort_by_key(|v| {
            order
                .get(v["id"].as_str().unwrap_or(""))
                .copied()
                .unwrap_or(usize::MAX)
        });
    } else if kind == "tasks" {
        items.sort_by_key(|v| std::cmp::Reverse(v["updated"].as_u64().unwrap_or_default()));
    }
    out[kind] = Value::Array(items);
    out["sync"][kind] = Value::Object(clocks);
    if kind == "tasks" {
        trash.sort_by_key(|v| std::cmp::Reverse(v["deletedAt"].as_u64().unwrap_or_default()));
        out["trash"] = Value::Array(trash);
        out["deleted"] = Value::Object(deleted);
    }
}

/// Stamp only a local transaction. A merged result already carries its clocks.
/// The previous persisted state, rather than metadata submitted by the UI, is
/// the authority for causal history and outstanding deletion records.
pub fn stamp(previous: &Value, next: &mut Value, now: u64, device: &str) {
    if !next.is_object() {
        return;
    }
    let now = now.clamp(1, 8_640_000_000_000_000);
    let actor = if device.trim().is_empty() {
        // Legacy callers may not yet have a persistent client ID. Independent
        // branches must not share the same fallback counter.
        format!("d{}", fingerprint(&json!([now, next])))
    } else {
        format!("d{}", fingerprint(&json!(device)))
    };
    let mut out = next.clone();
    out["sync"] = json!({"v":1});
    for kind in KINDS {
        let Ok(old) = rows(previous, kind, true) else {
            return;
        };
        let Ok(mut current) = rows(next, kind, false) else {
            return;
        };
        // Version-1 snapshots from earlier clients can omit optional arrays.
        // Missing is different from explicitly clearing a list.
        if next.get(kind).is_none() {
            current = old.clone();
        }
        for (id, prior) in &old {
            current.entry(id.clone()).or_insert_with(|| {
                if prior.item.is_none() && (prior.trash.is_none() || next.get("trash").is_none()) {
                    prior.clone()
                } else {
                    Record::deleted(if kind == "tasks" { now } else { 1 })
                }
            });
        }
        for (id, row) in current.iter_mut() {
            if let Some(prior) = old.get(id) {
                if (kind == "tasks"
                    && prior.item.is_none()
                    && row.item.is_none()
                    && next.get("trash").is_none())
                    || row.semantic() == prior.semantic()
                {
                    *row = prior.clone();
                    continue;
                }
                row.clock = prior.clock.clone();
            }
            let n = row.clock.entry(actor.clone()).or_default();
            *n = n.saturating_add(1);
            if kind == "tasks" {
                if let Some(task) = row.item.as_mut() {
                    task["updated"] = json!(now);
                } else {
                    row.removed = now;
                }
            }
        }
        write_rows(
            &mut out,
            kind,
            current,
            array(next, kind).unwrap_or_default(),
        );
    }
    *next = out;
}

fn covers(a: &Clock, b: &Clock) -> bool {
    b.iter()
        .all(|(k, value)| a.get(k).copied().unwrap_or_default() >= *value)
}

fn join(a: &Clock, b: &Clock) -> Clock {
    let mut clock = a.clone();
    for (key, n) in b {
        let counter = clock.entry(key.clone()).or_default();
        *counter = (*counter).max(*n);
    }
    clock
}

fn conflict_copy(kind: &str, source: &Record) -> Option<(String, Record)> {
    let mut copy = source.clone();
    let item = copy.item.as_mut()?;
    // Derived from content, not the receiving device, a random ID, or local
    // time. Both sides produce one identical copy even before a second sync.
    let key = fingerprint(&json!([kind, source.semantic()]));
    let id = format!("conflict-{key}");
    let (field, max) = match kind {
        "tasks" => ("title", 180),
        _ => ("name", 160),
    };
    let title = item[field].as_str().unwrap_or_default();
    let mut label = String::from("【冲突副本】");
    let available = max - label.chars().count();
    label.extend(title.chars().take(available));
    if title.chars().count() > available {
        // Retain even the tail of a legacy maximum-length name in the backup.
        item["syncOriginalLabel"] = json!(title);
    }
    item[field] = json!(label);
    item["id"] = json!(id);
    if kind == "tasks" {
        if let Some(map) = item.as_object_mut() {
            map.remove("nextId");
            map.remove("sourceUid");
        }
    }
    // The duplicate has its own identity. Its starting clock must also be
    // independent of the order in which three or more devices first met.
    copy.clock = Clock::from([(format!("c{key}"), 1)]);
    Some((id, copy))
}

fn reconcile(kind: &str, a: Record, b: Record) -> (Record, Option<(String, Record)>) {
    let left = covers(&a.clock, &b.clock);
    let right = covers(&b.clock, &a.clock);
    if left && !right {
        return (a, None);
    }
    if right && !left {
        return (b, None);
    }

    let same = a.semantic() == b.semantic();
    let (mut winner, other) = if a.rank() >= b.rank() { (a, b) } else { (b, a) };
    let mut clock = join(&winner.clock, &other.clock);
    let copy = if same {
        None
    } else {
        conflict_copy(kind, &other)
    };
    if !same && left && right {
        // Restored devices can accidentally reuse an actor and counter. Mark
        // this resolution so neither branch can re-open the same conflict.
        let key = fingerprint(&json!([kind, winner.semantic(), other.semantic()]));
        clock.insert(format!("j{key}"), 1);
    }
    winner.clock = clock;
    (winner, copy)
}

fn detach_missing_list(row: &mut Record, categories: &BTreeSet<String>) {
    let task = if let Some(item) = row.item.as_mut() {
        item
    } else if let Some(entry) = row.trash.as_mut() {
        &mut entry["task"]
    } else {
        return;
    };
    if let Some(cat) = task["cat"]
        .as_str()
        .filter(|v| !v.is_empty() && !categories.contains(*v))
    {
        let marker = fingerprint(&json!([task["id"], cat, row.clock]));
        row.clock.insert(format!("r{marker}"), 1);
        task["cat"] = json!("");
    }
}

/// Resolve independent records using vector dominance. Conflicting edits are
/// made visible as distinct records. Tombstones participate even after purge.
pub fn merge(local: &Value, remote: &Value) -> Result<Value, String> {
    let a = project(local)?;
    let b = project(remote)?;
    // Preserve local-only preferences. Never accept them from another device.
    let mut out = local.clone();
    out["sync"] = json!({"v":1});
    let mut categories = BTreeSet::new();
    for kind in KINDS {
        let mut combined = rows(&a, kind, true)?;
        let mut copies = Vec::new();
        for (id, right) in rows(&b, kind, true)? {
            if let Some(left) = combined.remove(&id) {
                let (record, copy) = reconcile(kind, left, right);
                combined.insert(id, record);
                if let Some(copy) = copy {
                    copies.push(copy);
                }
            } else {
                combined.insert(id, right);
            }
        }
        for (id, copy) in copies {
            // An already resolved copy may itself have been renamed or deleted.
            combined.entry(id).or_insert(copy);
        }
        if kind == "categories" {
            categories.extend(
                combined
                    .iter()
                    .filter(|(_, row)| row.item.is_some())
                    .map(|(id, _)| id.clone()),
            );
        } else if kind == "tasks" {
            for row in combined.values_mut() {
                detach_missing_list(row, &categories);
            }
        }
        write_rows(&mut out, kind, combined, &[]);
    }
    if array(&out, "trash")?.len() > 500 {
        return Err("合并后回收站超过 500 项。请先备份并整理，未丢弃任何记录。".into());
    }
    crate::validate(&out)?;
    check_metadata(&out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000_000;

    fn task(id: &str) -> Value {
        json!({"id":id,"title":format!("待办 {id}"),"date":"2027-01-15","time":"10:00",
            "cat":"c0","done":false,"important":false,"notes":"","duration":30})
    }

    fn data() -> Value {
        json!({"version":1,"tasks":[task("a"),task("b")],
            "categories":[{"id":"c0","name":"工作","color":0}],
            "trash":[],"habits":[],"templates":[]})
    }

    fn edit(base: &Value, device: &str, delta: u64, f: impl FnOnce(&mut Value)) -> Value {
        let mut edited = base.clone();
        f(&mut edited);
        stamp(base, &mut edited, NOW + delta, device);
        edited
    }

    fn get<'a>(state: &'a Value, id: &str) -> &'a Value {
        state["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["id"] == id)
            .unwrap()
    }

    fn check_convergence(a: &Value, b: &Value) -> Value {
        let m = merge(a, b).unwrap();
        assert_eq!(m, merge(b, a).unwrap(), "direction matters");
        assert_eq!(m, merge(&m, &m).unwrap());
        assert_eq!(m, merge(&m, a).unwrap());
        assert_eq!(m, merge(b, &m).unwrap());
        m
    }

    #[test]
    fn wire_format_and_authentication() {
        let pass = "测试加密口令 for offline unit tests";
        let mut s = data();
        s["focus"] = json!({"private":"history"});
        s["apiKey"] = json!("not-for-sync");
        assert!(seal(&s, "weak").is_err());
        let doc = seal(&s, pass).unwrap();
        let raw = doc.to_string();
        assert!(raw
            .starts_with(r#"{"format":"zak-daily-sync","version":1,"iterations":600000,"salt":""#));
        assert!(!raw.contains("待办"));
        assert_eq!(doc["salt"].as_str().unwrap().len(), 24);
        assert_eq!(doc["iv"].as_str().unwrap().len(), 16);
        assert_eq!(open(&doc, pass).unwrap(), data());
        let mut altered = doc.clone();
        altered["iterations"] = json!(1);
        assert!(open(&altered, pass).is_err());
        altered = doc.clone();
        let mut bytes = STANDARD
            .decode(doc["ciphertext"].as_str().unwrap())
            .unwrap();
        bytes[0] ^= 1;
        altered["ciphertext"] = json!(STANDARD.encode(bytes));
        assert!(open(&altered, pass).is_err());
    }

    #[test]
    fn independent_edits_and_causality_despite_clock_skew() {
        let base = data();
        let a = edit(&base, "desktop", 100, |s| {
            s["tasks"][0]["done"] = json!(true)
        });
        let b = edit(&base, "phone", 120, |s| {
            s["tasks"][1]["title"] = json!("打电话")
        });
        let m = check_convergence(&a, &b);
        assert_eq!(get(&m, "a")["done"], true);
        assert_eq!(get(&m, "b")["title"], "打电话");
        assert_eq!(get(&m, "a")["updated"], NOW + 100);
        let next = edit(&m, "phone", 1, |s| {
            let tasks = s["tasks"].as_array_mut().unwrap();
            tasks.iter_mut().find(|t| t["id"] == "a").unwrap()["done"] = json!(false);
        });
        let result = check_convergence(&next, &a);
        assert_eq!(get(&result, "a")["done"], false);
        assert_eq!(result["tasks"].as_array().unwrap().len(), 2);
        let unchanged = edit(&result, "phone", 500, |_| {});
        assert_eq!(result, unchanged);
    }

    #[test]
    fn concurrent_edits_create_one_stable_copy_and_respect_its_removal() {
        let base = data();
        let a = edit(&base, "desktop", 3, |s| {
            s["tasks"][0]["title"] = json!("A 设备")
        });
        let b = edit(&base, "phone", 5, |s| {
            s["tasks"][0]["title"] = json!("B 设备")
        });
        let m = check_convergence(&a, &b);
        assert_eq!(m["tasks"].as_array().unwrap().len(), 3);
        let copy = m["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"].as_str().unwrap().starts_with("conflict-"))
            .unwrap();
        assert_eq!(copy["title"], "【冲突副本】A 设备");
        assert_eq!(get(&m, "a")["title"], "B 设备");
        let done = edit(&m, "phone", 9, |s| {
            s["tasks"]
                .as_array_mut()
                .unwrap()
                .retain(|t| t["id"] != copy["id"]);
        });
        let merged = check_convergence(&done, &a);
        assert_eq!(merged["tasks"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn trash_purge_restore_and_concurrent_edit_preserve_work() {
        let base = data();
        let removed = edit(&base, "desktop", 2, |s| {
            let task = s["tasks"].as_array_mut().unwrap().remove(0);
            s["trash"] = json!([{"task":task,"deletedAt":NOW + 2}]);
        });
        let gone = check_convergence(&removed, &base);
        assert_eq!(gone["deleted"]["a"], NOW + 2);
        assert_eq!(gone["tasks"].as_array().unwrap().len(), 1);
        let purged = edit(&removed, "phone", 4, |s| s["trash"] = json!([]));
        let resolved = check_convergence(&purged, &removed);
        assert_eq!(resolved["trash"], json!([]));
        assert_eq!(resolved["deleted"]["a"], NOW + 4);
        assert_eq!(merge(&resolved, &base).unwrap(), resolved);
        let restored = edit(&removed, "phone", 7, |s| {
            s["tasks"].as_array_mut().unwrap().push(task("a"));
            s["trash"] = json!([]);
        });
        let live = check_convergence(&restored, &removed);
        assert_eq!(live["deleted"], json!({}));
        assert_eq!(get(&live, "a")["title"], "待办 a");
        let other = edit(&base, "tablet", 2, |s| {
            s["tasks"][0]["notes"] = json!("刚刚更新")
        });
        let merged = check_convergence(&purged, &other);
        assert!(merged["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["notes"] == "刚刚更新"));
        assert_eq!(merged["deleted"]["a"], NOW + 4);
    }

    #[test]
    fn lists_and_templates_have_independent_clocks() {
        let mut initial = data();
        initial["templates"] = json!([{"id":"t","name":"周报","items":[{"offset":0,"title":"整理数据",
            "time":"09:00","duration":30,"important":false,"notes":"","category":"工作","subtasks":[]}]}]);
        let a = edit(&initial, "pc", 4, |s| {
            s["categories"] = json!([]);
            for task in s["tasks"].as_array_mut().unwrap() {
                task["cat"] = json!("");
            }
        });
        let b = edit(&initial, "phone", 2, |s| {
            s["tasks"].as_array_mut().unwrap().push(task("c"));
            s["templates"][0]["name"] = json!("月报");
        });
        let m = check_convergence(&a, &b);
        assert_eq!(m["categories"], json!([]));
        assert_eq!(get(&m, "c")["cat"], "");
        assert_eq!(m["templates"][0]["name"], "月报");
        let old = edit(&m, "tablet", 20, |s| {
            s.as_object_mut().unwrap().remove("templates");
        });
        assert_eq!(old["templates"], m["templates"]);
    }

    #[test]
    fn three_offline_branches_converge_in_any_order() {
        let base = data();
        let branch =
            |id: &str, delta| edit(&base, id, delta, |s| s["tasks"][0]["title"] = json!(id));
        let a = branch("laptop", 2);
        let b = branch("phone", 3);
        let c = branch("tablet", 4);
        let ab = merge(&a, &b).unwrap();
        let bc = merge(&b, &c).unwrap();
        let ac = merge(&a, &c).unwrap();
        let all = check_convergence(&ab, &c);
        assert_eq!(all["tasks"].as_array().unwrap().len(), 4);
        assert_eq!(all, merge(&bc, &a).unwrap());
        assert_eq!(all, merge(&ac, &b).unwrap());
        assert_eq!(all, merge(&ab, &bc).unwrap());
    }

    #[test]
    fn identical_or_reused_actor_counters_do_not_lose_edits() {
        let base = data();
        let a = edit(&base, "same-device", 1, |s| {
            s["tasks"][0]["notes"] = json!("A")
        });
        let b = edit(&base, "same-device", 1, |s| {
            s["tasks"][0]["notes"] = json!("B")
        });
        let merged = check_convergence(&a, &b);
        assert_eq!(merged["tasks"].as_array().unwrap().len(), 3);
        let same = edit(&base, "other", 3, |s| s["tasks"][0]["notes"] = json!("A"));
        let joined = check_convergence(&a, &same);
        assert_eq!(joined["tasks"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn invalid_metadata_never_overwrites_local_records() {
        let local = data();
        let mut other = data();
        other["deleted"] = json!({"a": NOW});
        assert!(merge(&local, &other).is_err());
        other["deleted"] = json!({});
        other["sync"] = json!({"v":1,"tasks":{"a":{"phone":-1}}});
        assert!(merge(&local, &other).is_err());
    }
}
