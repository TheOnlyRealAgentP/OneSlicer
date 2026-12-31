//! Small helpers for files that must never be half written.

use serde_json::Value;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Writes next to the file and then puts it in its place: after a crash there is the old one or the new one.
pub fn write(path: &Path, data: &[u8]) -> Result<(), String> {
    let say = |e: std::io::Error| match e.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "There is no room left on this device.".to_string(),
        _ => format!("The file could not be written ({e})."),
    };
    if let Some(d) = path.parent() {
        fs::create_dir_all(d).map_err(say)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".new");
    let new = path.with_file_name(name);
    let r = (|| {
        let mut f = File::create(&new)?;
        f.write_all(data)?;
        f.sync_all()?;
        fs::rename(&new, path)
    })();
    if r.is_err() {
        let _ = fs::remove_file(&new);
    }
    r.map_err(say)
}

pub fn write_json(path: &Path, v: &Value) -> Result<(), String> {
    write(path, serde_json::to_string_pretty(v).unwrap_or_default().as_bytes())
}

/// A JSON file; damaged or missing ones count as empty.
pub fn read_json(path: &Path) -> Value {
    fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null)
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

pub fn sha256(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// The slicer's way to turn a file name into the key of a plugin (PluginDescriptor.hpp, filesystem_safe_escape).
pub fn plugin_key(stem: &str) -> String {
    let mut out = String::new();
    for b in stem.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.') {
            out.push(b as char);
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    if out.is_empty() { "path".into() } else { out }
}

/// An installed plugin on disk: its key, folder and file.
pub struct Installed {
    pub key: String,
    pub folder: PathBuf,
    pub file: PathBuf,
}

/// All installed plugins below `orca_plugins`, found the way the slicer finds them.
pub fn installed(plugins: &Path) -> Vec<Installed> {
    let mut out = Vec::new();
    let mut look = |dir: &Path, cloud: bool| {
        for d in fs::read_dir(dir).into_iter().flatten().flatten() {
            let folder = d.path();
            let name = d.file_name().to_string_lossy().into_owned();
            if !folder.is_dir() || name.starts_with(['.', '_']) || name == "plugin_data" {
                continue;
            }
            let file = fs::read_dir(&folder).into_iter().flatten().flatten().map(|f| f.path())
                .find(|p| p.is_file() && p.extension().is_some_and(|e| e == "py" || e == "whl") && !p.file_name().unwrap_or_default().to_string_lossy().starts_with(['.', '_']));
            if let Some(file) = file {
                let stem = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                out.push(Installed { key: if cloud { name } else { plugin_key(&stem) }, folder, file });
            }
        }
    };
    look(plugins, false);
    for user in fs::read_dir(plugins.join("_subscribed")).into_iter().flatten().flatten() {
        look(&user.path(), true);
    }
    out
}

#[cfg(test)]
pub fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pluginkit-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_folders() {
        assert_eq!([plugin_key("My Plugin (1)"), plugin_key("a-b.c_d"), plugin_key(""), plugin_key("\u{e4}\u{e4}x")], ["My_Plugin_1_", "a-b.c_d", "path", "_x"]);
        let d = temp("installed");
        for (f, x) in [("A.py/A.py", ""), ("A.py/.install_state.json", "{}"), ("empty/readme.txt", ""), (".hidden/B.py", ""), ("plugin_data/C.py", ""), ("w-1-py3-none-any.whl/w-1-py3-none-any.whl", ""), ("_subscribed/user/uuid-1/Cloud.py", "")] {
            write(&d.join(f), x.as_bytes()).unwrap();
        }
        let mut k: Vec<String> = installed(&d).into_iter().map(|i| i.key).collect();
        k.sort();
        assert_eq!(k, ["A", "uuid-1", "w-1-py3-none-any"]);
        assert!(installed(&d.join("nothing")).is_empty());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_failed_write_keeps_the_old_file() {
        let d = temp("write");
        let f = d.join("x");
        write(&f, b"old").unwrap();
        fs::create_dir(d.join("x.new")).unwrap(); // the new file cannot be made
        assert!(write(&f, b"new").is_err());
        assert_eq!(fs::read(&f).unwrap(), b"old");
        assert_eq!(read_json(&f), Value::Null);
        fs::remove_dir_all(d).unwrap();
    }
}
