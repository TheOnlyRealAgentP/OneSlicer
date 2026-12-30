//! The plugins somebody makes: every one in a folder of its own with all its earlier versions, so that a bad change can
//! always be taken back. Below `<data>/plugin_maker`:
//!
//! ```text
//! mine/Pause_at_a_height/plugin.py       the text as it was saved last
//!                        draft.py        typed since then (after a crash it is still there)
//!                        info.json       names, times, the list of versions
//!                        versions/7.py
//! trash/…                                deleted ones, for a month
//! trust.json                             which plugins somebody said yes to, and to exactly which file
//! notes.json                             what has to be told, like "was turned off because the app crashed"
//! ```

use crate::files::{now_ms, read_json, sha256, write, write_json};
use crate::{header, package};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::{Path, PathBuf};

const MOST_VERSIONS: usize = 60;
const TRASH_DAYS: u64 = 30;
/// A plugin that had the word for less than this when somebody closed the app is not to blame.
const QUICK_MS: u64 = 8000;

pub struct Store {
    root: PathBuf,
    plugins: PathBuf,
}

/// A folder name from outside must be one plain name.
fn plain(id: &str) -> Result<&str, String> {
    let ok = !id.is_empty() && id.len() <= 120 && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-')) ;
    if ok { Ok(id) } else { Err("This plugin does not exist.".into()) }
}

impl Store {
    /// `data`: the app's data folder
    pub fn new(data: &Path) -> Store {
        Store { root: data.join("plugin_maker"), plugins: data.join("orca_plugins") }
    }

    fn dir(&self, id: &str) -> Result<PathBuf, String> {
        let d = self.root.join("mine").join(plain(id)?);
        if d.join("plugin.py").is_file() { Ok(d) } else { Err("This plugin does not exist any more.".into()) }
    }

    pub fn text(&self, id: &str) -> Result<String, String> {
        let b = fs::read(self.dir(id)?.join("plugin.py")).map_err(|e| format!("The plugin cannot be read ({e})."))?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    }

    fn info(&self, id: &str) -> Result<Map<String, Value>, String> {
        let d = self.dir(id)?;
        let mut m = match read_json(&d.join("info.json")) { Value::Object(m) => m, _ => Map::new() };
        // a lost or damaged list is made again from the files that are there
        let good = m.get("versions").and_then(Value::as_array).is_some_and(|v| !v.is_empty() && v.iter().all(|x| x["n"].is_u64()));
        if !good {
            let mut v: Vec<(u64, u64, u64)> = fs::read_dir(d.join("versions")).into_iter().flatten().flatten().filter_map(|f| {
                let n = f.path().file_stem()?.to_str()?.parse().ok()?;
                let meta = f.metadata().ok()?;
                let ms = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
                Some((n, ms, meta.len()))
            }).collect();
            v.sort_unstable();
            m.insert("versions".into(), v.iter().map(|(n, ms, size)| json!({"n": n, "ms": ms, "size": size, "note": "", "keep": false})).collect());
        }
        Ok(m)
    }

    fn save_info(&self, id: &str, m: Map<String, Value>) -> Result<(), String> {
        write_json(&self.dir(id)?.join("info.json"), &Value::Object(m))
    }

    /// A free folder name for this plugin name. It is also the name of the plugin's file and stays when the title changes.
    fn free_id(&self, name: &str) -> String {
        let stem = package::file_stem(name);
        let taken = |s: &str| self.root.join("mine").join(s).exists() || self.plugins.join(format!("{s}.py")).exists();
        if !taken(&stem) {
            return stem;
        }
        (2..).map(|n| format!("{stem}_{n}")).find(|s| !taken(s)).unwrap_or(stem)
    }

    /// Puts a new plugin into the shelf. `from`: "template:pause", "file:Twist.py", "copy:Twist", "empty"
    pub fn create(&self, text: &str, from: &str) -> Result<String, String> {
        if text.len() > package::MOST_TEXT {
            return Err("The text is too long for a plugin.".into());
        }
        let h = header::read(text);
        let id = self.free_id(if h.name.is_empty() { "plugin" } else { &h.name });
        let d = self.root.join("mine").join(&id);
        write(&d.join("plugin.py"), text.as_bytes())?;
        let now = now_ms();
        let mut m = Map::new();
        m.insert("made".into(), now.into());
        m.insert("from".into(), from.into());
        m.insert("versions".into(), json!([]));
        self.save_info(&id, m)?;
        self.add_version(&id, text, "The beginning", true)?;
        Ok(id)
    }

    fn add_version(&self, id: &str, text: &str, note: &str, keep: bool) -> Result<u64, String> {
        let d = self.dir(id)?;
        let mut m = self.info(id)?;
        let mut v = m.get("versions").and_then(Value::as_array).cloned().unwrap_or_default();
        let n = v.iter().filter_map(|x| x["n"].as_u64()).max().unwrap_or(0) + 1;
        write(&d.join(format!("versions/{n}.py")), text.as_bytes())?;
        v.push(json!({"n": n, "ms": now_ms(), "size": text.len(), "note": note, "keep": keep}));
        // the oldest go, but never the first one and those somebody marked
        while v.len() > MOST_VERSIONS {
            let Some(i) = v.iter().take(v.len() - 1).position(|x| x["keep"] != true) else { break };
            let old = v.remove(i);
            let _ = fs::remove_file(d.join(format!("versions/{}.py", old["n"])));
        }
        m.insert("versions".into(), v.into());
        m.insert("changed".into(), now_ms().into());
        self.save_info(id, m)?;
        Ok(n)
    }

    /// Saves the text; a new version only when something changed. Gives the number of the version.
    pub fn save(&self, id: &str, text: &str, note: &str) -> Result<u64, String> {
        if text.len() > package::MOST_TEXT {
            return Err("The text is too long for a plugin.".into());
        }
        let d = self.dir(id)?;
        let last = self.info(id)?.get("versions").and_then(Value::as_array).and_then(|v| v.last().and_then(|x| x["n"].as_u64())).unwrap_or(0);
        let same = self.text(id)? == text && fs::read(d.join(format!("versions/{last}.py"))).is_ok_and(|b| b == text.as_bytes());
        let n = if same { last } else {
            // the version first: if the device is full now, the saved text is still the old one
            let n = self.add_version(id, text, note, false)?;
            write(&d.join("plugin.py"), text.as_bytes())?;
            n
        };
        let _ = fs::remove_file(d.join("draft.py"));
        Ok(n)
    }

    /// Keeps what was typed but not saved.
    pub fn draft(&self, id: &str, text: &str) -> Result<(), String> {
        let d = self.dir(id)?;
        if text.len() > package::MOST_TEXT || self.text(id)? == text {
            let _ = fs::remove_file(d.join("draft.py"));
            return Ok(());
        }
        write(&d.join("draft.py"), text.as_bytes())
    }

    pub fn open(&self, id: &str) -> Result<Value, String> {
        let d = self.dir(id)?;
        let text = self.text(id)?;
        let draft = fs::read(d.join("draft.py")).ok().and_then(|b| String::from_utf8(b).ok()).filter(|t| *t != text);
        Ok(json!({"id": id, "text": text, "draft": draft, "info": self.info(id)?, "file": format!("{id}.py")}))
    }

    pub fn versions(&self, id: &str) -> Result<Value, String> {
        let mut v = self.info(id)?.remove("versions").unwrap_or_default();
        if let Some(a) = v.as_array_mut() {
            a.reverse(); // newest first
        }
        Ok(v)
    }

    pub fn version_text(&self, id: &str, n: u64) -> Result<String, String> {
        let b = fs::read(self.dir(id)?.join(format!("versions/{n}.py"))).map_err(|_| "This version is not there any more.".to_string())?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    }

    /// Goes back to an earlier version. What is there now stays as a version too.
    pub fn restore(&self, id: &str, n: u64, unsaved: Option<&str>) -> Result<String, String> {
        let old = self.version_text(id, n)?;
        if let Some(t) = unsaved {
            self.save(id, t, "Before going back")?;
        }
        self.save(id, &old, &format!("Back to version {n}"))?;
        Ok(old)
    }

    /// A name for a version, or a mark to keep it.
    pub fn mark(&self, id: &str, n: u64, note: Option<&str>, keep: Option<bool>) -> Result<(), String> {
        let mut m = self.info(id)?;
        let v = m.get_mut("versions").and_then(Value::as_array_mut).ok_or("This version is not there any more.")?;
        let x = v.iter_mut().find(|x| x["n"] == n).ok_or("This version is not there any more.")?;
        if let Some(t) = note {
            x["note"] = t.chars().filter(|c| !c.is_control()).take(120).collect::<String>().into();
        }
        if let Some(k) = keep {
            x["keep"] = k.into();
        }
        self.save_info(id, m)
    }

    pub fn copy(&self, id: &str) -> Result<String, String> {
        let t = self.text(id)?;
        let name = header::read(&t).name;
        self.create(&header::set(&t, "name", &format!("{} (copy)", if name.is_empty() { id } else { &name })), &format!("copy:{id}"))
    }

    /// Into the trash, from where it can come back for a month.
    pub fn delete(&self, id: &str) -> Result<String, String> {
        let d = self.dir(id)?;
        let t = self.root.join("trash");
        fs::create_dir_all(&t).map_err(|e| format!("The plugin could not be deleted ({e})."))?;
        let name = format!("{}-{id}", now_ms());
        fs::rename(d, t.join(&name)).map_err(|e| format!("The plugin could not be deleted ({e})."))?;
        Ok(name)
    }

    pub fn undelete(&self, name: &str) -> Result<String, String> {
        let (_, id) = name.split_once('-').ok_or("This plugin does not exist any more.")?;
        let from = self.root.join("trash").join(plain(name)?);
        plain(id)?;
        if !from.join("plugin.py").is_file() {
            return Err("This plugin does not exist any more.".into());
        }
        let mine = self.root.join("mine");
        let id = if mine.join(id).exists() { (2..).map(|n| format!("{id}_{n}")).find(|s| !mine.join(s).exists()).unwrap_or_default() } else { id.to_string() };
        fs::create_dir_all(&mine).map_err(|e| e.to_string())?;
        fs::rename(from, mine.join(&id)).map_err(|e| format!("The plugin could not be brought back ({e})."))?;
        Ok(id)
    }

    fn empty_trash(&self) {
        for d in fs::read_dir(self.root.join("trash")).into_iter().flatten().flatten() {
            let old = d.file_name().to_str().and_then(|n| n.split_once('-')).and_then(|n| n.0.parse::<u64>().ok()).is_none_or(|ms| now_ms().saturating_sub(ms) > TRASH_DAYS * 86_400_000);
            if old {
                let _ = fs::remove_dir_all(d.path());
            }
        }
    }

    /// All own plugins, the last changed one first.
    pub fn list(&self) -> Value {
        self.empty_trash();
        let mut out: Vec<Value> = Vec::new();
        for d in fs::read_dir(self.root.join("mine")).into_iter().flatten().flatten() {
            let id = d.file_name().to_string_lossy().into_owned();
            let (Ok(text), Ok(info)) = (self.text(&id), self.info(&id)) else { continue };
            let h = header::read(&text);
            let changed = info.get("changed").and_then(Value::as_u64).or_else(|| info.get("made").and_then(Value::as_u64)).unwrap_or(0);
            out.push(json!({"id": id, "key": crate::files::plugin_key(&id), "name": if h.name.is_empty() { id.clone() } else { h.name }, "author": h.author, "version": h.version,
                            "description": h.description, "icon": h.icon, "kind": h.kind, "changed": changed, "from": info.get("from"),
                            "versions": info.get("versions").and_then(Value::as_array).map_or(0, Vec::len), "draft": self.root.join("mine").join(&id).join("draft.py").is_file()}));
        }
        out.sort_by_key(|p| std::cmp::Reverse(p["changed"].as_u64()));
        Value::Array(out)
    }

    /// This name, or the same with a number when an own or an installed plugin is called like that: two with the same
    /// name cannot be on at the same time.
    pub fn free_name(&self, wanted: &str) -> String {
        let mut taken: Vec<String> = self.list().as_array().into_iter().flatten().filter_map(|p| p["name"].as_str().map(str::to_lowercase)).collect();
        taken.extend(self.installed().iter().filter(|i| i.file.extension().is_some_and(|e| e == "py")).filter_map(|i| fs::read(&i.file).ok()).map(|b| header::read(&String::from_utf8_lossy(&b)).name.to_lowercase()));
        let free = |n: &String| !taken.contains(&n.to_lowercase());
        std::iter::once(wanted.to_string()).chain((2..).map(|n| format!("{wanted} {n}"))).find(free).unwrap_or_default()
    }

    pub fn has(&self, key: &str) -> bool {
        self.dir(key).is_ok()
    }

    /// The name under which somebody else's plugin is installed: never the one of an own plugin.
    pub fn stem_for_others(&self, stem: &str) -> String {
        if !self.has(stem) { stem.into() } else { (2..).map(|n| format!("{stem}_{n}")).find(|s| !self.has(s)).unwrap_or_default() }
    }

    /// The file the slicer installs: `<id>.py` in a folder for that, because the slicer names a plugin after its file.
    pub fn file_to_install(&self, id: &str) -> Result<PathBuf, String> {
        let t = self.text(id)?;
        let f = self.root.join("install").join(format!("{}.py", plain(id)?));
        write(&f, t.as_bytes())?;
        Ok(f)
    }

    // ---- who may run

    /// All installed plugins below the app's data folder.
    pub fn installed(&self) -> Vec<crate::files::Installed> {
        crate::files::installed(&self.plugins)
    }

    /// The sum of an installed plugin's file.
    fn sum(&self, key: &str) -> Option<String> {
        let i = crate::files::installed(&self.plugins).into_iter().find(|i| i.key == key)?;
        fs::read(i.file).ok().map(|b| sha256(&b))
    }

    /// "yes": somebody agreed to exactly this file; "changed": to an earlier one; "no": never asked
    pub fn trusted(&self, key: &str) -> &'static str {
        self.trusts(key, self.sum(key).as_deref())
    }

    /// The same for a file whose sum is known already.
    pub fn trusts(&self, key: &str, sum: Option<&str>) -> &'static str {
        let t = read_json(&self.root.join("trust.json"));
        match (t[key]["sum"].as_str(), sum) {
            (Some(a), Some(b)) if a == b => "yes",
            (Some(_), _) => "changed",
            _ => "no",
        }
    }

    pub fn trust(&self, key: &str, own: bool) -> Result<(), String> {
        let sum = self.sum(key).ok_or("This plugin is not installed.")?;
        let f = self.root.join("trust.json");
        let mut t = match read_json(&f) { Value::Object(m) => m, _ => Map::new() };
        // those that are gone need no yes any more
        let there: Vec<String> = crate::files::installed(&self.plugins).into_iter().map(|i| i.key).collect();
        t.retain(|k, _| there.contains(k));
        t.insert(key.into(), json!({"sum": sum, "ms": now_ms(), "own": own}));
        write_json(&f, &Value::Object(t))
    }

    /// Where the yes to post-processing scripts is kept.
    pub fn scripts(&self) -> PathBuf {
        self.root.join("scripts.json")
    }

    // ---- what has to be told

    pub fn notes(&self) -> Value {
        match read_json(&self.root.join("notes.json")) { Value::Array(a) => Value::Array(a), _ => json!([]) }
    }

    pub fn add_note(&self, kind: &str, plugin: &str, title: &str, text: &str) {
        let Value::Array(mut a) = self.notes() else { return };
        // one note for each plugin and reason is enough
        a.retain(|n| !(n["plugin"] == plugin && n["kind"] == kind));
        a.push(json!({"id": now_ms() * 100 + a.len() as u64, "kind": kind, "plugin": plugin, "title": title, "text": text, "ms": now_ms()}));
        if a.len() > 20 {
            a.remove(0);
        }
        let _ = write_json(&self.root.join("notes.json"), &Value::Array(a));
    }

    pub fn drop_note(&self, id: u64) {
        let Value::Array(mut a) = self.notes() else { return };
        a.retain(|n| n["id"] != id);
        let _ = write_json(&self.root.join("notes.json"), &Value::Array(a));
    }

    /// Turns a plugin off in the slicer's own note about it, without the slicer.
    fn turn_off(&self, key: &str) -> Option<String> {
        let i = crate::files::installed(&self.plugins).into_iter().find(|i| i.key == key)?;
        let f = i.folder.join(".install_state.json");
        let mut m = match read_json(&f) { Value::Object(m) => m, _ => Map::new() };
        let name = m.get("plugin_name").and_then(Value::as_str).filter(|n| !n.is_empty()).unwrap_or(key).to_string();
        m.insert("enabled".into(), false.into());
        write_json(&f, &Value::Object(m)).ok()?;
        Some(name)
    }

    /// Is it turned on in the slicer's note?
    fn is_on(&self, folder: &Path) -> bool {
        read_json(&folder.join(".install_state.json"))["enabled"] == true
    }

    /// Before the slicer looks for plugins: whoever had the word when the app ended is off now, and so is a plugin whose
    /// file is not the one somebody agreed to. `why`: what the system says about the last end ("crash", "hang", "memory",
    /// "user", "update", "self" or nothing), `ended`: when that was (0: unknown).
    pub fn before_start(&self, why: &str, ended: u64) -> Vec<String> {
        let mut off = Vec::new();
        for l in crate::guard::left_over(&self.root.join("running")) {
            // closed by a person in the middle of a slicing: that says nothing against the plugin, unless it ran long
            let ran = ended.checked_sub(l.ms);
            if matches!(why, "user" | "update" | "self") && ran.is_some_and(|ms| ms < QUICK_MS) {
                continue;
            }
            // it may have been turned on again by hand since: then there is no mark, so this is always about the last run
            let Some(name) = self.turn_off(&l.plugin) else { continue };
            let when = match l.lane.as_str() { "slicing" => "it was working on a slicing", "loading" => "it was being turned on", _ => "it was running" };
            let text = match why {
                "memory" => format!("The app needed more memory than this device has and was closed by the system while {when}."),
                "hang" => format!("The app did not answer any more and was closed while {when}."),
                "user" | "update" | "self" => format!("The app was closed while {when}, and that took long."),
                "crash" => format!("The app crashed while {when}."),
                _ => format!("The app ended while {when}."),
            };
            self.add_note("ended", &l.plugin, &format!("“{name}” was turned off"), &format!("{text} It stays off until you turn it on again."));
            off.push(l.plugin);
        }
        for i in crate::files::installed(&self.plugins) {
            if off.contains(&i.key) || !self.is_on(&i.folder) {
                continue;
            }
            let t = self.trusted(&i.key);
            if t != "yes" && let Some(name) = self.turn_off(&i.key) {
                let text = if t == "changed" { "Its file is not the same any more as when you turned it on. Turn it on again only if you know why." } else { "It was put into the plugin folder without being turned on here. Look at it before you turn it on." };
                self.add_note("changed", &i.key, &format!("“{name}” was turned off"), text);
                off.push(i.key);
            }
        }
        off
    }

    pub fn marks(&self) -> PathBuf {
        let _ = fs::create_dir_all(&self.root);
        self.root.join("running")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = "# /// script\n# [tool.orcaslicer.plugin]\n# name = \"Pause at a height\"\n# author = \"Kim\"\n# ///\nimport orca\n";

    fn store(n: &str) -> (Store, PathBuf) {
        let d = crate::files::temp(n);
        (Store::new(&d), d)
    }

    #[test]
    fn a_life() {
        let (s, d) = store("life");
        assert_eq!(s.list(), json!([]));
        let id = s.create(T, "template:pause").unwrap();
        assert_eq!(id, "Pause_at_a_height");
        assert_eq!(s.create(T, "x").unwrap(), "Pause_at_a_height_2");
        assert_eq!(s.save(&id, T, "").unwrap(), 1, "nothing changed");
        assert_eq!(s.save(&id, &format!("{T}a = 1\n"), "").unwrap(), 2);
        assert_eq!(s.save(&id, &format!("{T}a = 2\n"), "good").unwrap(), 3);
        let v = s.versions(&id).unwrap();
        assert_eq!((v.as_array().unwrap().len(), v[0]["n"].as_u64(), v[0]["note"].as_str()), (3, Some(3), Some("good")));
        // back to the first; what was typed and not saved is not lost
        assert_eq!(s.restore(&id, 1, Some(&format!("{T}typed\n"))).unwrap(), T);
        assert_eq!(s.text(&id).unwrap(), T);
        assert!(s.version_text(&id, 4).unwrap().ends_with("typed\n"));
        s.draft(&id, "draft").unwrap();
        assert_eq!(s.open(&id).unwrap()["draft"], "draft");
        s.draft(&id, T).unwrap();
        assert_eq!(s.open(&id).unwrap()["draft"], Value::Null);
        assert_eq!(s.copy(&id).unwrap(), "Pause_at_a_height_copy");
        let l = s.list();
        assert_eq!((l.as_array().unwrap().len(), l[0]["name"].as_str()), (3, Some("Pause at a height (copy)")));
        let gone = s.delete(&id).unwrap();
        assert!(s.open(&id).is_err() && s.save(&id, "x", "").is_err());
        assert_eq!(s.undelete(&gone).unwrap(), id);
        assert_eq!(s.versions(&id).unwrap().as_array().unwrap().len(), 5);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn many_versions_and_damage() {
        let (s, d) = store("versions");
        let id = s.create(T, "").unwrap();
        for i in 0..100 {
            s.save(&id, &format!("{T}a = {i}\n"), "").unwrap();
            if i == 5 {
                s.mark(&id, 7, Some("the good\none"), Some(true)).unwrap();
            }
        }
        let v = s.versions(&id).unwrap();
        let n: Vec<u64> = v.as_array().unwrap().iter().map(|x| x["n"].as_u64().unwrap()).collect();
        assert_eq!((n.len(), n[0], n[58], n[59]), (MOST_VERSIONS, 101, 7, 1));
        assert_eq!(v[58]["note"], "the goodone");
        assert_eq!(fs::read_dir(d.join("plugin_maker/mine").join(&id).join("versions")).unwrap().count(), MOST_VERSIONS);
        assert!(s.mark(&id, 3, None, Some(true)).is_err() && s.restore(&id, 3, None).is_err());
        // the list is damaged: it is made again
        fs::write(d.join("plugin_maker/mine").join(&id).join("info.json"), "{{{").unwrap();
        assert_eq!(s.versions(&id).unwrap().as_array().unwrap().len(), MOST_VERSIONS);
        assert_eq!(s.save(&id, "new", "").unwrap(), 102);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn names_from_outside() {
        let (s, d) = store("outside");
        fs::create_dir_all(d.join("plugin_maker/mine")).unwrap();
        fs::write(d.join("plugin.py"), "secret").unwrap();
        for id in ["..", "../..", "", ".", "/", "a/b", "../../", "x\0", &"a".repeat(500)] {
            assert!(s.text(id).is_err() && s.save(id, "x", "").is_err() && s.delete(id).is_err() && s.undelete(id).is_err() && s.versions(id).is_err() && s.file_to_install(id).is_err(), "{id:?}");
        }
        assert!(s.create(&"x".repeat(package::MOST_TEXT + 1), "").is_err());
        assert_eq!(s.create("", "").unwrap(), "plugin_plugin".trim_start_matches("plugin_"));
        fs::remove_dir_all(d).unwrap();
    }

    fn install(d: &Path, key: &str, text: &str, on: bool) {
        write(&d.join(format!("orca_plugins/{key}.py/{key}.py")), text.as_bytes()).unwrap();
        write(&d.join(format!("orca_plugins/{key}.py/.install_state.json")), json!({"plugin_name": format!("The {key}"), "enabled": on, "permissions": {"process": ["x"]}}).to_string().as_bytes()).unwrap();
    }

    fn is_on(d: &Path, key: &str) -> bool {
        read_json(&d.join(format!("orca_plugins/{key}.py/.install_state.json")))["enabled"] == true
    }

    #[test]
    fn after_a_crash_the_plugin_is_off() {
        struct No;
        impl crate::guard::Hands for No {
            fn interrupt(&self, _: u64) {}
            fn tell(&self, _: Value) {}
        }
        let (s, d) = store("crash");
        for k in ["A", "B", "C"] {
            install(&d, k, T, true);
            s.trust(k, false).unwrap();
        }
        assert!(s.before_start("", 0).is_empty() && s.notes() == json!([]));
        let g = crate::guard::Guard::new(Box::new(No), crate::guard::Limits::default());
        g.keep_marks(&s.marks()).unwrap();
        g.begin("B", "execute", crate::guard::Lane::Slicing, 1);
        g.begin("gone", "execute", crate::guard::Lane::Slicing, 2);
        // ... and the app is gone
        assert_eq!(s.before_start("crash", 0), ["B"]);
        assert!(is_on(&d, "A") && !is_on(&d, "B") && is_on(&d, "C"));
        let n = s.notes();
        assert_eq!((n.as_array().unwrap().len(), n[0]["plugin"].as_str()), (1, Some("B")));
        assert!(n[0]["title"].as_str().unwrap().contains("The B") && n[0]["text"].as_str().unwrap().contains("crashed while it was working on a slicing"));
        // the rest of what the slicer wrote down stays
        assert_eq!(read_json(&d.join("orca_plugins/B.py/.install_state.json"))["permissions"]["process"][0], "x");
        assert!(s.before_start("crash", 0).is_empty(), "only once");
        s.drop_note(n[0]["id"].as_u64().unwrap());
        assert_eq!(s.notes(), json!([]));
        // closed by hand: only somebody who had the word for long is suspicious
        for (why, later, off) in [("user", 1000, false), ("update", 5000, false), ("user", 60_000, true), ("crash", 1000, true), ("hang", 1000, true)] {
            install(&d, "A", T, true);
            let g = crate::guard::Guard::new(Box::new(No), crate::guard::Limits::default());
            g.keep_marks(&s.marks()).unwrap();
            g.begin("A", "execute", crate::guard::Lane::Engine, 1);
            assert_eq!(s.before_start(why, now_ms() + later) == ["A"], off, "{why} {later}");
            assert_eq!(is_on(&d, "A"), !off);
        }
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_changed_file_needs_a_new_yes() {
        let (s, d) = store("trust");
        install(&d, "A", T, true);
        install(&d, "B", T, true);
        install(&d, "Off", T, false);
        s.trust("A", false).unwrap();
        assert_eq!([s.trusted("A"), s.trusted("B"), s.trusted("nobody")], ["yes", "no", "no"]);
        assert_eq!(s.before_start("", 0), ["B"]);
        fs::write(d.join("orca_plugins/A.py/A.py"), format!("{T}evil = 1\n")).unwrap();
        assert_eq!(s.trusted("A"), "changed");
        assert_eq!(s.before_start("", 0), ["A"]);
        assert_eq!(s.notes().as_array().unwrap().len(), 2);
        s.trust("A", true).unwrap();
        assert_eq!(s.trusted("A"), "yes");
        assert!(s.trust("nobody", false).is_err());
        // a damaged list: nobody is trusted, nothing breaks
        fs::write(d.join("plugin_maker/trust.json"), "oops").unwrap();
        assert_eq!(s.trusted("A"), "no");
        fs::write(d.join("plugin_maker/notes.json"), "oops").unwrap();
        assert_eq!(s.notes(), json!([]));
        fs::remove_dir_all(d).unwrap();
    }
}
