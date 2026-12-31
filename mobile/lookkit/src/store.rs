//! The two files of the stock ("spools.json", "prints.json") on a device with folders: read once, held in memory, and written
//! after each change. Everything that changes them goes through [`ask`], also what a printer or Spoolman says: there is one
//! owner, so no two parts of the program write over each other.
//!
//! **Written safely:** first a new file ("NAME.new"), pressed onto the disk; then the old one becomes "NAME.bak" and the new one
//! takes its name. Wherever the power goes off, one whole file is there, and [`load`] finds it.
use crate::{prints::History, spools::Stock, stock::Shelf};
use serde_json::{Value, json};
use std::{fs::{self, File}, io::Write, path::{Path, PathBuf}, sync::Mutex};

pub struct Open { shelf: Shelf, folder: PathBuf, /// said once: what was wrong with the files
    note: String }
static OPEN: Mutex<Option<Open>> = Mutex::new(None);

fn with(p: &Path, end: &str) -> PathBuf { let mut n = p.as_os_str().to_owned(); n.push(end); n.into() }

/// The newest whole one of the three. A file that cannot be read is put aside, never written over.
fn load<T: Default>(p: &Path, read: impl Fn(&str) -> Result<T, String>, note: &mut String) -> Result<T, String> {
    let mut broken = false;
    // a ".new" beside a good file was not finished or not needed any more; without the file it is the newest
    for f in [p.to_path_buf(), with(p, ".new"), with(p, ".bak")] {
        let bytes = match fs::read(&f) { Ok(b) => b, Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue, Err(e) => return Err(format!("{} cannot be read ({e}).", f.display())) };
        match String::from_utf8(bytes).map_err(|e| e.to_string()).and_then(|t| read(&t)) {
            Ok(v) => { if broken { *note = format!("{} was damaged. The copy from the change before is used; the damaged file is kept beside it.", name(p)) } return Ok(v) }
            Err(_) => if f == p { broken = true; let to = (1..1000).map(|n| with(p, &format!(".damaged-{n}"))).find(|t| !t.exists()).ok_or("Too many damaged files.")?; fs::rename(&f, to).map_err(|e| e.to_string())? }
        }
    }
    if broken { *note = format!("{} was damaged and there is no copy. The damaged file is kept; the list begins again.", name(p)) }
    Ok(T::default())
}
fn name(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }

fn save(p: &Path, text: &str) -> std::io::Result<()> {
    let new = with(p, ".new"); let mut f = File::create(&new)?; f.write_all(text.as_bytes())?; f.sync_all()?; drop(f);
    match fs::rename(p, with(p, ".bak")) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e), _ => {} }
    fs::rename(&new, p)?; if let Some(d) = p.parent() && let Ok(d) = File::open(d) { d.sync_all().ok(); } Ok(())
}

impl Open {
    pub fn at(folder: &Path, seed: u32) -> Result<Open, String> {
        fs::create_dir_all(folder).map_err(|e| format!("{} cannot be made ({e}).", folder.display()))?; let mut note = String::new();
        let stock = load(&folder.join("spools.json"), Stock::read, &mut note)?; let history = load(&folder.join("prints.json"), History::read, &mut note)?;
        Ok(Open { shelf: Shelf::new(stock, history, seed), folder: folder.into(), note })
    }
    /// The answer comes at once; `"save": true` in it asks for the question "save", which may wait for the disk.
    pub fn ask(&mut self, q: &Value) -> Value {
        let mut r = self.shelf.ask(q); if self.shelf.dirty.0 || self.shelf.dirty.1 { r["save"] = json!(true) }
        if !self.note.is_empty() && matches!(q["do"].as_str(), Some("spools" | "prints")) { r["note"] = json!(std::mem::take(&mut self.note)) } r
    }
    /// what has to be written; it counts as written until somebody says that it went wrong
    fn take(&mut self) -> (PathBuf, [Option<String>; 2]) {
        let (s, p) = std::mem::take(&mut self.shelf.dirty); (self.folder.clone(), [s.then(|| self.shelf.stock.write()), p.then(|| self.shelf.history.write())])
    }
}
fn put(folder: &Path, texts: &[Option<String>; 2]) -> [std::io::Result<()>; 2] { let one = |n: &str, t: &Option<String>| t.as_ref().map_or(Ok(()), |t| save(&folder.join(n), t)); [one("spools.json", &texts[0]), one("prints.json", &texts[1])] }

/// Writes what was changed. The list can be asked meanwhile; two writers wait for each other.
fn write() -> Value {
    static ONE: Mutex<()> = Mutex::new(()); let _one = ONE.lock().unwrap_or_else(|e| e.into_inner()); let open = || OPEN.lock().unwrap_or_else(|e| e.into_inner());
    let Some((folder, texts)) = open().as_mut().map(Open::take) else { return json!({"ok": true}) }; let r = put(&folder, &texts); let Some(e) = r.iter().find_map(|r| r.as_ref().err()) else { return json!({"ok": true}) };
    if let Some(o) = open().as_mut() { o.shelf.dirty.0 |= r[0].is_err(); o.shelf.dirty.1 |= r[1].is_err() }
    json!({"error": format!("This could not be written down: {e}. It is tried again with the next change.")})
}

/// `{"do": "open", "folder": ..., "seed": ...}` first; after it every question of stock.rs, and "save" when an answer asks for it.
pub fn ask(question: &str) -> String {
    let q: Value = match serde_json::from_str(question) { Ok(q) => q, Err(e) => return json!({"error": e.to_string()}).to_string() };
    if q["do"] == "save" { return write().to_string() }
    let mut o = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    if q["do"] == "open" {
        let folder = PathBuf::from(q["folder"].as_str().unwrap_or("")); if o.as_ref().is_some_and(|o| o.folder == folder) { return json!({"ok": true}).to_string() }
        return match Open::at(&folder, q["seed"].as_u64().unwrap_or(0) as u32) { Ok(n) => { *o = Some(n); json!({"ok": true}).to_string() } Err(e) => json!({"error": e}).to_string() }
    }
    match o.as_mut() { Some(o) => o.ask(&q).to_string(), None => json!({"error": "The list is not open."}).to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Tmp(PathBuf);
    impl Tmp { fn new(n: &str) -> Tmp { let p = std::env::temp_dir().join(format!("lookkit-store-{n}-{}", std::process::id())); fs::remove_dir_all(&p).ok(); fs::create_dir_all(&p).unwrap(); Tmp(p) } }
    impl Drop for Tmp { fn drop(&mut self) { fs::remove_dir_all(&self.0).ok(); } }
    fn add(name: &str, now: i64) -> Value { json!({"do": "add", "now": now, "tag": "en-US", "filament": {"preset": name, "brand": "Inland", "type": "PLA", "color": "#112233"}}) }
    fn go(o: &mut Open, q: &Value) -> Value { let mut r = o.ask(q); let (f, t) = o.take(); let w = put(&f, &t); o.shelf.dirty = (w[0].is_err(), w[1].is_err()); if w.iter().any(|w| w.is_err()) { r["unsaved"] = json!(true) } r }
    fn count(o: &mut Open) -> usize { o.ask(&json!({"do": "spools"}))["total"].as_u64().unwrap() as usize }

    #[test]
    fn wherever_it_is_interrupted_one_whole_list_is_there() {
        let t = Tmp::new("cut"); let mut o = Open::at(&t.0, 1).unwrap(); go(&mut o, &add("one", 1)); let one = fs::read(t.0.join("spools.json")).unwrap(); go(&mut o, &add("two", 2)); let two = fs::read(t.0.join("spools.json")).unwrap();
        assert_eq!(fs::read(t.0.join("spools.json.bak")).unwrap(), one); assert!(!t.0.join("spools.json.new").exists());
        let put = |main: Option<&[u8]>, new: Option<&[u8]>, bak: Option<&[u8]>| { for (e, b) in [("", main), (".new", new), (".bak", bak)] { let f = t.0.join(format!("spools.json{e}")); fs::remove_file(&f).ok(); if let Some(b) = b { fs::write(f, b).unwrap() } } let mut o = Open::at(&t.0, 1).unwrap(); let r = o.ask(&json!({"do": "spools"})); (r["total"].as_u64().unwrap(), r["note"].is_string()) };
        // while the new file is written; before the first rename; between the two; after them
        for cut in [0, 1, two.len() / 2, two.len() - 1] { assert_eq!(put(Some(&one), Some(&two[..cut]), None), (1, false), "{cut}") }
        assert_eq!(put(Some(&one), Some(&two), None), (1, false)); assert_eq!(put(None, Some(&two), Some(&one)), (2, false)); assert_eq!(put(Some(&two), None, Some(&one)), (2, false));
        // the file itself is damaged: the copy is used, that is said, and the damaged one is still there
        assert_eq!(put(Some(b"{\"version\": 1, \"spo"), None, Some(&one)), (1, true)); assert!(t.0.join("spools.json.damaged-1").exists());
        assert_eq!(put(Some(&[0xff, 0xfe, 0]), None, None), (0, true)); assert_eq!(fs::read(t.0.join("spools.json.damaged-2")).unwrap(), [0xff, 0xfe, 0]);
    }
    #[test]
    fn it_is_there_again_after_a_restart_and_a_full_disk_is_said() {
        let t = Tmp::new("again"); let mut o = Open::at(&t.0, 1).unwrap(); assert_eq!(count(&mut o), 0); let id = go(&mut o, &add("one", 1))["ids"][0].as_str().unwrap().to_string();
        let p = go(&mut o, &json!({"do": "start", "now": 5_000_000, "print": {"name": "Benchy", "printer": "P", "state": "good", "used": [{"slot": 1, "grams": 30.0, "spool": id}]}}))["id"].as_str().unwrap().to_string();
        let mut o = Open::at(&t.0, 2).unwrap(); assert_eq!(count(&mut o), 1); assert_eq!(o.shelf.stock.get(&id).unwrap().left, 970.0); assert_eq!(o.shelf.history.get(&p).unwrap().name, "Benchy");
        // the folder is gone: the change stays in memory, is told, and is written as soon as it can be
        fs::remove_dir_all(&t.0).unwrap(); let r = go(&mut o, &add("two", 9)); assert_eq!(r["unsaved"], true); assert_eq!(count(&mut o), 2);
        fs::create_dir_all(&t.0).unwrap(); assert!(go(&mut o, &add("three", 10))["unsaved"].is_null()); assert_eq!(count(&mut Open::at(&t.0, 3).unwrap()), 3);
        assert!(Open::at(Path::new("/proc/nowhere"), 1).is_err());
        // the way the app asks: open, change, save
        let say = |q: Value| serde_json::from_str::<Value>(&ask(&q.to_string())).unwrap(); assert!(say(json!({"do": "spools"}))["error"].is_string()); assert_eq!(say(json!({"do": "open", "folder": t.0, "seed": 4}))["ok"], true);
        assert_eq!(say(json!({"do": "spools"}))["save"], Value::Null); assert_eq!(say(add("four", 11))["save"], true); assert_eq!(count(&mut Open::at(&t.0, 3).unwrap()), 3); assert_eq!(say(json!({"do": "save"}))["ok"], true); assert_eq!(count(&mut Open::at(&t.0, 3).unwrap()), 4);
        fs::remove_dir_all(&t.0).unwrap(); say(add("five", 12)); assert!(say(json!({"do": "save"}))["error"].as_str().unwrap().contains("could not be written")); fs::create_dir_all(&t.0).unwrap(); assert_eq!(say(json!({"do": "save"}))["ok"], true); assert_eq!(count(&mut Open::at(&t.0, 3).unwrap()), 5);
        assert!(serde_json::from_str::<Value>(&ask("{")).unwrap()["error"].is_string());
    }
}
