//! Atomic local JSON snapshots. The synchronization password is never serialized.
use serde_json::Value;
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};
type R<T> = Result<T, String>;
pub struct Store {
    pub dir: PathBuf,
    pub device: String,
    pub read_only: bool,
}
impl Store {
    pub fn load() -> Result<(Self, Value), String> {
        let dir = if cfg!(target_os = "windows") {
            std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        } else {
            std::env::var_os("HOME").map(|s| {
                PathBuf::from(s).join(if cfg!(target_os = "macos") {
                    "Library/Application Support"
                } else {
                    ".local/share"
                })
            })
        }
        .ok_or("找不到用户资料目录")?
        .join("Zak Daily Native");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let key = dir.join("device");
        let device = if key.exists() {
            fs::read_to_string(key).map_err(|e| e.to_string())?
        } else {
            let id = zak_core::id();
            atomic(&key, id.as_bytes())?;
            id
        };
        let path = dir.join("daily.json");
        let (data, read_only) = if !path.exists() {
            (zak_core::empty(), false)
        } else {
            match read(&path) {
                Ok(v) => (v, false),
                Err(_) => (zak_core::empty(), true),
            }
        };
        Ok((
            Self {
                dir,
                device,
                read_only,
            },
            data,
        ))
    }
    pub fn save(&self, before: &Value, next: &Value) -> R<()> {
        if self.read_only {
            return Err("检测到损坏的文件。原件已保留，请先恢复备份。".into());
        }
        zak_core::validate(next)?;
        let path = self.dir.join("daily.json");
        if path.exists() {
            let latest = read(&path)?;
            if &latest != before {
                return Err("另一窗口改变了数据，请重新打开应用后再编辑。".into());
            }
            atomic(
                &self.dir.join("previous.json"),
                &serde_json::to_vec(before).unwrap(),
            )?;
        }
        let bytes = serde_json::to_vec(next).unwrap();
        if bytes.len() > 32 * 1024 * 1024 {
            return Err("数据超过 32 MB，未保存".into());
        }
        atomic(&path, &bytes)
    }
    pub fn encrypted(&self, envelope: &Value) -> R<PathBuf> {
        let file = self
            .dir
            .join(format!("zak-daily-encrypted-{}.json", zak_core::epoch()));
        atomic(&file, &serde_json::to_vec(envelope).unwrap())?;
        Ok(file)
    }
    pub fn backup(&self, s: &Value) -> R<PathBuf> {
        let file = self.dir.join(format!("backup-{}.json", zak_core::epoch()));
        atomic(&file, &serde_json::to_vec_pretty(s).unwrap())?;
        Ok(file)
    }
}
pub fn read_envelope(p: &Path) -> R<Value> {
    if p.metadata().map_err(|e| e.to_string())?.len() > 6 * 1024 * 1024 {
        return Err("文件过大".into());
    }
    let envelope: Value = serde_json::from_slice(&fs::read(p).map_err(|e| e.to_string())?)
        .map_err(|_| "无法读取 JSON 备份")?;
    if envelope["format"] != "zak-daily-sync" {
        return Err("不是加密备份".into());
    }
    Ok(envelope)
}
pub fn read(p: &Path) -> R<Value> {
    if p.metadata().map_err(|e| e.to_string())?.len() > 32 * 1024 * 1024 {
        return Err("文件超过 32 MB".into());
    }
    let v: Value = serde_json::from_slice(&fs::read(p).map_err(|e| e.to_string())?)
        .map_err(|_| "无法读取 JSON 备份")?;
    zak_core::validate(&v)?;
    Ok(v)
}
fn atomic(p: &Path, b: &[u8]) -> R<()> {
    let tmp = p.with_extension(format!("{}.tmp", zak_core::id()));
    let result = (|| -> std::io::Result<()> {
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f: File = opts.open(&tmp)?;
        f.write_all(b)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, p)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result.map_err(|e| format!("文件未保存，{e}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshots() {
        let dir = std::env::temp_dir().join(zak_core::id());
        fs::create_dir_all(&dir).unwrap();
        let store = Store {
            dir: dir.clone(),
            device: "local".into(),
            read_only: false,
        };
        let s = zak_core::empty();
        let mut changed = s.clone();
        changed["categories"][0]["name"] = serde_json::json!("演示");
        store.save(&s, &s).unwrap();
        store.save(&s, &changed).unwrap();
        assert!(store.save(&s, &s).is_err());
        assert_eq!(read(&dir.join("previous.json")).unwrap(), s);
        assert_eq!(read(&dir.join("daily.json")).unwrap(), changed);
        fs::remove_dir_all(dir).unwrap();
    }
}
