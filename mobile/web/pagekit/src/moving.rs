//! "Take your things along" (page/move.html). The page stands at two addresses, and what a browser keeps belongs to one of them. A small page at the
//! old address opens the same page at the new one; the new one asks for one thing after the other and puts it into its own storage. Where a window
//! cannot be opened, or as a copy to keep, the same goes into a file and out of it again.
//!
//! Nothing is deleted at the old address and nothing is written over at the new one. Two things of one name are both kept, if they differ: what came
//! gets a name of its own. The connection to a printer has a key in it, so it only comes along when the person ticks it.
//!
//! What is kept: lines of the local storage, and files in boxes of the browser's cache storage. Both have a path here: "lines/oneslicer-web.choice",
//! "oneslicer-plates/plates/My%20plate.png". Only what is named in this file is taken, whatever the other side or a file says.
use crate::{
    draw::icon,
    models::{RECENT, RECENT_FILE, Recent},
    place::Place,
    words::{escape as esc, megabytes},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

const CHOICE: &str = "oneslicer-web.choice";
const PRESETS: &str = "oneslicer-web.presets";
const RECENTS: &str = "oneslicer-web.recent";
const KEPT: &str = "oneslicer-web.kept";
const PRICES: &str = "oneslicer-web.prices";
const PRINTS: &str = "oneslicer-web.prints";
const PREPARE: &str = "oneslicer-web.design-prepare";
/// the key of a print station or printer
const NETWORK: &str = "oneslicer-web.network";
/// The lines that can be taken along. Not among them is what only counts for this moment: a guided example that is under way, a design that was open
/// when the engine stopped, reports to Spoolman that still wait (they would be told twice).
const LINES: [&str; 8] = [CHOICE, PRESETS, RECENTS, KEPT, PRICES, PRINTS, PREPARE, NETWORK];
/// the lists of spools and prints: joined, as with a copy that is taken in again
pub const STOCK: [&str; 2] = ["oneslicer-stock/stock/spools.json", "oneslicer-stock/stock/prints.json"];
/// the plate of a phone, as it was left
const PLATE: &str = "oneslicer-recent/recent/kept";
/// The boxes with files, and what the files in each begin with.
pub const BOXES: [(&str, &str); 5] = [("oneslicer-recent", "recent/"), ("oneslicer-plates", "plates/"), ("oneslicer-design", "design/"), ("oneslicer-stock", "stock/pictures/"), ("oneslicer-stock", "stock/")];
/// where the engine sees the plates of the person's own; presets name them with it
const PLATES: &str = crate::own_plate::FOLDER;

/// All that one side has.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Things {
    pub lines: BTreeMap<String, String>,
    /// path and size of each file
    pub files: BTreeMap<String, f64>,
    /// a printer was connected there, and its key did not come along
    #[serde(default)]
    pub unplugged: bool,
}

/// May this be written? A path from another window or out of a file is not taken for sound.
pub fn allowed(path: &str) -> bool {
    let part = |p: &str| !p.is_empty() && !p.contains(['/', '\\', '?', '#']) && p != "." && p != "..";
    BOXES.iter().any(|(b, begin)| path.strip_prefix(b).and_then(|p| p.strip_prefix('/')).and_then(|p| p.strip_prefix(begin)).is_some_and(part)) && (!path.starts_with("oneslicer-stock/stock/") || path.contains("/pictures/") || STOCK.contains(&path))
}
fn object(t: Option<&String>) -> Map<String, Value> {
    match t.and_then(|t| serde_json::from_str(t).ok()) { Some(Value::Object(m)) => m, _ => Map::new() }
}
fn list(t: Option<&String>) -> Vec<Value> {
    match t.and_then(|t| serde_json::from_str(t).ok()) { Some(Value::Array(l)) => l, _ => vec![] }
}
fn recents(t: Option<&String>) -> Vec<Recent> {
    t.and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default()
}

impl Things {
    /// Only what is named above, and only files that something still needs.
    pub fn tidy(mut self) -> Things {
        self.lines.retain(|k, _| LINES.contains(&k.as_str()));
        let known: BTreeSet<String> = recents(self.lines.get(RECENTS)).iter().map(|r| format!("oneslicer-recent/recent/{}", r.id)).collect();
        let (kept, choice) = (self.lines.contains_key(KEPT), object(self.lines.get(CHOICE)));
        self.files.retain(|p, size| allowed(p) && *size <= RECENT_FILE * 2. && (!p.starts_with("oneslicer-recent/") || known.contains(p) || p == PLATE && kept));
        // a page that was only looked at has made no choice yet
        if choice.get("brand").and_then(Value::as_str).unwrap_or("").is_empty() { self.lines.remove(CHOICE); }
        self
    }
    /// Without the keys: neither the connection, nor what a printer preset of the program for tablets and computers may have in it.
    pub fn without_keys(mut self) -> Things {
        self.unplugged = self.lines.remove(NETWORK).is_some();
        let mut presets = object(self.lines.get(PRESETS));
        for (_, t) in presets.iter_mut().filter(|(p, _)| p.starts_with("machine/") && p.ends_with(".json")) {
            let Some(mut j) = t.as_str().and_then(|t| serde_json::from_str::<Value>(t).ok()) else { continue };
            let mut found = false;
            for key in ["printhost_apikey", "printhost_password", "printhost_user"] {
                if let Some(v) = j.get_mut(key) && v != "" { *v = json!(""); found = true; }
            }
            if found { *t = json!(serde_json::to_string_pretty(&j).unwrap_or_default()); }
        }
        if !presets.is_empty() { self.lines.insert(PRESETS.into(), Value::Object(presets).to_string()); }
        self
    }
    pub fn keys(&self) -> bool {
        self.lines.contains_key(NETWORK)
    }
    /// How many of each kind there are. `stock`: the two lists of spools and prints.
    pub fn counted(&self, stock: [usize; 2]) -> Vec<Counted> {
        let begin = |b: &str| self.files.keys().filter(|p| p.starts_with(b)).count();
        let presets = object(self.lines.get(PRESETS)).keys().filter(|k| k.ends_with(".json")).count();
        let settings = usize::from(self.lines.contains_key(CHOICE)) + usize::from(self.lines.contains_key(PRICES)) + usize::from(self.lines.contains_key(PREPARE));
        [
            Counted { icon: "printer", n: settings, one: "Printer, material and settings", many: "" },
            Counted { icon: "star", n: presets, one: "1 preset of your own", many: "presets of your own" },
            Counted { icon: "spool", n: stock[0], one: "1 spool", many: "spools" },
            Counted { icon: "history", n: stock[1], one: "1 print in the list of prints", many: "prints in the list of prints" },
            Counted { icon: "folder", n: begin("oneslicer-recent/"), one: "1 model you opened before", many: "models you opened before" },
            Counted { icon: "bed", n: begin("oneslicer-plates/"), one: "1 picture or model of your build plate", many: "pictures and models of your build plates" },
            Counted { icon: "drawing", n: usize::from(self.files.contains_key("oneslicer-design/design/design.json")), one: "Your last design", many: "" },
        ].into_iter().filter(|c| c.n > 0).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Counted { pub icon: &'static str, pub n: usize, pub one: &'static str, pub many: &'static str }
impl Counted {
    fn says(&self) -> String {
        if self.n == 1 || self.many.is_empty() { self.one.into() } else { format!("{} {}", self.n, self.many) }
    }
}

/// What the new side does with what the old one has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// files to ask for, and the path each one gets here
    pub files: Vec<(String, String)>,
    /// the two lists of spools and prints, to join
    pub stock: Vec<String>,
    /// plates whose name is taken here: the same file, or another one?
    pub look: Vec<String>,
}
pub fn plan(here: &Things, came: &Things) -> Plan {
    let mut p = Plan::default();
    let design = |t: &Things| t.files.contains_key("oneslicer-design/design/design.json");
    let (mine, free) = (recents(here.lines.get(RECENTS)), !here.lines.contains_key(KEPT) && came.lines.contains_key(KEPT));
    let take: BTreeSet<String> = joined_recents(&mine, &recents(came.lines.get(RECENTS))).iter().filter(|r| !mine.iter().any(|m| m.id == r.id)).map(|r| format!("oneslicer-recent/recent/{}", r.id)).collect();
    for f in came.files.keys() {
        if STOCK.contains(&f.as_str()) { p.stock.push(f.clone()); continue }
        let there = here.files.contains_key(f);
        let wanted = match f.split('/').next().unwrap_or("") {
            "oneslicer-recent" => if f == PLATE { free } else { take.contains(f) },
            // one design is kept, with its models: it comes along when there is none here
            "oneslicer-design" => !design(here) && !there,
            "oneslicer-plates" => { if there { p.look.push(f.clone()); } !there }
            _ => !there,
        };
        if wanted { p.files.push((f.clone(), f.clone())); }
    }
    p
}
/// What is here stays; of what came, the newest, as many as the list takes.
fn joined_recents(here: &[Recent], came: &[Recent]) -> Vec<Recent> {
    let mut l = here.to_vec();
    let mut more: Vec<&Recent> = came.iter().filter(|c| !here.iter().any(|h| h.id == c.id || h.name == c.name && h.size == c.size)).collect();
    more.sort_by(|a, b| b.when.total_cmp(&a.when));
    let mut bytes: f64 = l.iter().map(|r| r.size).sum();
    for r in more {
        if l.len() >= RECENT.0 || bytes + r.size > RECENT.1 { break }
        bytes += r.size;
        l.push(r.clone());
    }
    l.sort_by(|a, b| b.when.total_cmp(&a.when));
    l
}

/// "plates/My%20plate.png" with a name of its own: "plates/My%20plate%20(old%20address).png"
pub fn another(path: &str, taken: impl Fn(&str) -> bool) -> String {
    let (stem, end) = path.rsplit_once('.').map_or((path, String::new()), |(s, e)| (s, format!(".{e}")));
    (1..).map(|n| format!("{stem}%20(old%20address{}){end}", if n > 1 { format!("%20{n}") } else { String::new() })).find(|p| !taken(p)).unwrap()
}
fn plain(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path).as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < name.len() {
        match name.get(i + 1..i + 3).filter(|_| name[i] == b'%').and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()) { Some(b) => { out.push(b); i += 3 } None => { out.push(name[i]); i += 1 } }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What became of it all, to say it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    /// (kind, name, the name it has now)
    pub renamed: Vec<(String, String)>,
    /// sentences about what was left
    pub stays: Vec<String>,
}

/// The lines as they are to be written here, after the files. `plates`: those that got another name, old path and new one. `got`: the files that are
/// here now.
pub fn lines(here: &Things, came: &Things, plates: &BTreeMap<String, String>, got: &BTreeSet<String>) -> (BTreeMap<String, String>, Told) {
    let (mut out, mut told) = (BTreeMap::new(), Told::default());
    for (old, new) in plates { told.renamed.push((plain(old), plain(new))); }
    // ---- presets
    let (mine, mut theirs) = (object(here.lines.get(PRESETS)), object(came.lines.get(PRESETS)));
    for t in theirs.values_mut() {
        for (old, new) in plates {
            if let Some(s) = t.as_str().filter(|s| s.contains(&format!("{PLATES}{}", plain(old)))) { *t = json!(s.replace(&format!("{PLATES}{}", plain(old)), &format!("{PLATES}{}", plain(new)))); }
        }
    }
    let names = other_names(&mine, &theirs);
    let mut all = mine.clone();
    for (path, t) in &theirs {
        let Some(text) = t.as_str() else { continue };
        let Some((kind, file)) = path.split_once('/').filter(|(k, f)| ["process", "filament", "machine"].contains(k) && !f.is_empty() && !f.split('/').any(|p| p.is_empty() || p == "." || p == "..") && (f.ends_with(".json") || f.ends_with(".info"))) else { continue };
        let (folder, stem) = file.rsplit_once('/').map_or(("", file), |(a, b)| (a, b));
        let (stem, end) = stem.rsplit_once('.').unwrap_or((stem, ""));
        let new = names.get(&(kind.to_string(), stem.to_string()));
        let to = new.map_or(path.clone(), |n| if folder.is_empty() { format!("{kind}/{n}.{end}") } else { format!("{kind}/{folder}/{n}.{end}") });
        let text = if end == "json" { with_names(kind, text, &names) } else { text.to_string() };
        if end == "json" && let Some(n) = new && all.get(&to) != Some(&json!(text)) { told.renamed.push((stem.to_string(), n.clone())); }
        all.entry(to).or_insert(json!(text));
    }
    if all != mine { out.insert(PRESETS.into(), Value::Object(all).to_string()); }
    // ---- the choice of printer and materials: one, so the one that is here stays
    if !here.lines.contains_key(CHOICE) && let Some(t) = came.lines.get(CHOICE) {
        let mut c = Value::Object(object(Some(t)));
        for (key, kind) in [("preset", "process"), ("own_printer", "machine")] {
            if let Some(n) = c.get(key).and_then(Value::as_str).and_then(|n| names.get(&(kind.to_string(), n.to_string()))).cloned() { c[key] = json!(n); }
        }
        for s in c.get_mut("slots").and_then(Value::as_array_mut).into_iter().flatten() {
            if let Some(n) = s["preset"].as_str().and_then(|n| names.get(&("filament".to_string(), n.to_string()))).cloned() { s["preset"] = json!(n); }
        }
        out.insert(CHOICE.into(), c.to_string());
    } else if came.lines.contains_key(CHOICE) {
        told.stays.push("The printer and the settings you chose here stay chosen.".into());
    }
    // ---- models that were opened before
    let (mine, theirs) = (recents(here.lines.get(RECENTS)), recents(came.lines.get(RECENTS)));
    let all: Vec<Recent> = joined_recents(&mine, &theirs).into_iter().filter(|r| mine.iter().any(|m| m.id == r.id) || got.contains(&format!("oneslicer-recent/recent/{}", r.id))).collect();
    if all.len() > mine.len() { out.insert(RECENTS.into(), serde_json::to_string(&all).unwrap_or_default()); }
    if got.contains(PLATE) && let Some(t) = came.lines.get(KEPT) { out.insert(KEPT.into(), t.clone()); }
    // ---- prices: those from here count, the others are added
    let (mine, theirs) = (object(here.lines.get(PRICES)), object(came.lines.get(PRICES)));
    let all = both(&mine, &theirs);
    if all != mine { out.insert(PRICES.into(), Value::Object(all).to_string()); }
    // prints of a station that are written down already
    let mut marks = list(here.lines.get(PRINTS));
    let n = marks.len();
    for m in list(came.lines.get(PRINTS)) { if !marks.contains(&m) { marks.push(m); } }
    if marks.len() > n { out.insert(PRINTS.into(), Value::Array(marks).to_string()); }
    for key in [PREPARE, NETWORK] {
        match (here.lines.get(key), came.lines.get(key)) {
            (None, Some(t)) => { out.insert(key.into(), t.clone()); }
            (Some(a), Some(b)) if key == NETWORK && a != b => told.stays.push("The printer that is connected here stays connected.".into()),
            _ => {}
        }
    }
    let design = |t: &Things| t.files.contains_key("oneslicer-design/design/design.json");
    if design(here) && design(came) { told.stays.push("A design is open here already. Yours from the old address stays there: save it there as a file and open it here.".into()); }
    (out, told)
}
fn both(here: &Map<String, Value>, came: &Map<String, Value>) -> Map<String, Value> {
    let mut all = here.clone();
    for (k, v) in came {
        match (all.get_mut(k), v) {
            (None | Some(Value::Null), _) => { all.insert(k.clone(), v.clone()); }
            (Some(Value::Object(a)), Value::Object(b)) => *a = both(a, b),
            _ => {}
        }
    }
    all
}
/// (kind, name) of the presets that are called like another one here, and the name each one gets.
fn other_names(here: &Map<String, Value>, came: &Map<String, Value>) -> BTreeMap<(String, String), String> {
    let key = |path: &str| path.strip_suffix(".json").and_then(|p| Some((p.split_once('/')?.0.to_string(), p.rsplit('/').next()?.to_string())));
    let read = |t: &Value| t.as_str().and_then(|t| serde_json::from_str::<Value>(t).ok());
    let (mine, theirs): (BTreeMap<(String, String), &Value>, BTreeMap<(String, String), &Value>) = (here.iter().filter_map(|(p, t)| Some((key(p)?, t))).collect(), came.iter().filter_map(|(p, t)| Some((key(p)?, t))).collect());
    let free = |k: &(String, String)| (1..).map(|i| if i == 1 { format!("{} (old address)", k.1) } else { format!("{} (old address {i})", k.1) }).find(|n| { let x = (k.0.clone(), n.clone()); !mine.contains_key(&x) && !theirs.contains_key(&x) }).unwrap();
    let mut out: BTreeMap<(String, String), String> = theirs.keys().filter(|k| mine.contains_key(k)).map(|k| (k.clone(), free(k))).collect();
    // A preset may be made from another one that gets a new name, so a text only counts as the same with all new names in it. One after the other
    // turns out to be the same as the one here, or as one that came before under its new name.
    loop {
        let before = out.clone();
        for k in before.keys() {
            let is = |names: &BTreeMap<(String, String), String>, there: &Value| read(&json!(with_names(&k.0, theirs[k].as_str().unwrap_or(""), names))) == read(there);
            let mut names = out.clone();
            names.remove(k);
            if is(&names, mine[k]) { out = names; continue }
            let first = format!("{} (old address)", k.1);
            names.insert(k.clone(), first.clone());
            if mine.get(&(k.0.clone(), first)).is_some_and(|there| is(&names, there)) { out = names; }
        }
        if out == before { return out }
    }
}
/// A preset's text with the new names in it: its own, the one it is made from, and the printers and prints it is for.
fn with_names(kind: &str, text: &str, names: &BTreeMap<(String, String), String>) -> String {
    if names.is_empty() { return text.into() }
    let Ok(mut j) = serde_json::from_str::<Value>(text) else { return text.into() };
    let mut found = false;
    let mut change = |v: &mut Value, kind: &str| if let Some(n) = v.as_str().and_then(|n| names.get(&(kind.to_string(), n.to_string()))) { *v = json!(n); found = true; };
    for (key, of) in [("name", kind), ("inherits", kind), ("print_settings_id", "process"), ("printer_settings_id", "machine"), ("filament_settings_id", "filament"), ("compatible_printers", "machine"), ("compatible_prints", "process")] {
        match j.get_mut(key) { Some(Value::Array(l)) => l.iter_mut().for_each(|v| change(v, of)), Some(v) => change(v, of), None => {} }
    }
    if found { serde_json::to_string_pretty(&j).unwrap_or_else(|_| text.into()) } else { text.into() }
}

// ---- the file ---------------------------------------------------------------------------------------------------------------------------------

pub const FILE: &str = "OneSlicer-things.zip";
/// in the file: which lines there are, and that it is one of ours
pub const FIRST: &str = "oneslicer.json";

/// The list of a ZIP that only stores (export.rs): name, where its bytes begin, how many. `end`: the last bytes of the file, which is `size` long.
/// `None`: another kind of file, or one that was packed anew.
pub fn contents(end: &[u8], size: u64) -> Option<Vec<(String, u64, u64)>> {
    let n = |at: usize, len: usize| Some(end.get(at..at + len)?.iter().rev().fold(0u64, |v, b| v << 8 | u64::from(*b)));
    let last = end.len().checked_sub(22)?;
    if !end[last..].starts_with(b"PK\x05\x06") { return None }
    let (count, start) = (n(last + 10, 2)?, n(last + 16, 4)?);
    let mut at = usize::try_from(start.checked_sub(size.checked_sub(end.len() as u64)?)?).ok()?;
    let mut out = vec![];
    for _ in 0..count {
        if !end.get(at..)?.starts_with(b"PK\x01\x02") || n(at + 10, 2)? != 0 { return None }
        let (bytes, name, more, from) = (n(at + 24, 4)?, n(at + 28, 2)? as usize, n(at + 30, 2)? + n(at + 32, 2)?, n(at + 42, 4)?);
        let begin = from + 30 + name as u64;
        if begin + bytes > start { return None }
        out.push((String::from_utf8(end.get(at + 46..at + 46 + name)?.to_vec()).ok()?, begin, bytes));
        at += 46 + name + more as usize;
    }
    Some(out)
}

// ---- what is shown ----------------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Step {
    /// at the old address, or somebody's own copy: what there is, and the ways
    #[default]
    Offer,
    /// the browser did not open the window
    Blocked,
    /// the window is open and has not answered yet
    Calls,
    /// so many of so many
    Moves(usize, usize),
    Saves(usize, usize),
    Saved,
    /// at the new address: waits for the other side
    Waits,
    /// a file is wanted
    File,
    Done,
    Failed(String),
}

#[derive(Clone, Debug, Default)]
pub struct Moving {
    pub place: Place,
    pub step: Step,
    /// what is here, for the offer; what came, at the end
    pub counted: Vec<Counted>,
    /// all files together, bytes
    pub bytes: f64,
    /// there is a connection with a key, and it is to come along
    pub keys: bool,
    pub along: bool,
    pub told: Told,
    /// this is the side things go to
    pub takes: bool,
}

fn rows(l: &[Counted]) -> String {
    format!("<ul>{}</ul>", l.iter().map(|c| format!("<li>{}<span>{}</span></li>", icon(c.icon), c.says())).collect::<String>())
}
pub fn view(m: &Moving) -> String {
    let (new, app) = (crate::place::NEW.trim_start_matches("https://").trim_end_matches("/app/"), crate::LITE);
    let main = |id: &str, says: &str| format!(r#"<button class="main" id="{id}" data-do="{id}">{says}</button>"#);
    let wide = |id: &str, ic: &str, says: &str| format!(r#"<button class="wide" id="{id}" data-do="{id}">{}<span>{says}</span></button>"#, icon(ic));
    let bar = |n: usize, of: usize, says: &str| format!(r#"<p>{says}: {n} of {of}</p><progress max="{of}" value="{n}" aria-label="{says}"></progress>"#);
    let page = r#"<p><a href="./">Back to the slicer</a></p>"#;
    let mut o = String::new();
    let title = match (&m.step, m.takes) {
        (Step::Done | Step::Saved, _) => "That is done",
        (Step::Failed(_), _) => "That did not work",
        (_, true) => "Bring your things here",
        _ => "Take your things along",
    };
    let _ = write!(o, r#"<h1 tabindex="-1">{title}</h1>"#);
    match &m.step {
        Step::Offer | Step::Blocked => {
            if m.counted.is_empty() && !m.keys {
                o += "<p>Nothing is saved in this browser yet, so there is nothing to take along.</p>";
                if m.place == Place::Old { let _ = write!(o, r#"<p><a class="wide" href="{}">Open {new}</a></p>"#, crate::place::NEW); }
                else { o += &wide("m-open", "folder", "Open a file with saved things"); }
                return o + page;
            }
            if m.place == Place::Old { let _ = write!(o, "<p>{app} has a new address: <b>{new}</b>. This one keeps working. A browser keeps what you save for each address on its own, so here is a way to take it along.</p>"); }
            else { let _ = write!(o, "<p>What this browser keeps of {app}, as a file: a copy for another browser or another device.</p>"); }
            o += &rows(&m.counted);
            if m.keys { let _ = write!(o, r#"<label class="check"><span>The connection to your printer, too<small>There is a key in it: whoever has that can print there.</small></span><input type="checkbox" id="m-keys" data-do="m-keys"{}></label>"#, if m.along { " checked" } else { "" }); }
            if m.step == Step::Blocked { let _ = write!(o, r#"<div class="say warn" role="alert"><p>This browser did not open the window. Save your things as a file. Then open <b>{new}/app/move.html</b> and choose the file there.</p></div>"#); }
            if m.place == Place::Old {
                if m.step == Step::Offer { o += &main("m-go", &format!("Open {new} and move them")); }
                o += &wide("m-save", "download", "Save them as a file");
            } else {
                o += &main("m-save", "Save them as a file");
                o += &wide("m-open", "folder", "Open such a file");
            }
            let _ = write!(o, r#"<p class="q">Nothing is deleted here{}. {}</p>"#, if m.place == Place::Old { ", and nothing is written over there" } else { "" }, if m.bytes > 1e6 { format!("About {} together.", megabytes(m.bytes)) } else { String::new() });
        }
        Step::Calls => { let _ = write!(o, r#"<p role="status">Waiting for {new}. Leave both windows open.</p>"#); }
        Step::Moves(n, of) => o += &format!(r#"<div role="status">{}</div><p class="q">Leave both windows open until it is done.</p>"#, bar(*n, *of, "Moved")),
        Step::Saves(n, of) => o += &format!(r#"<div role="status">{}</div>"#, bar(*n, *of, "Packed")),
        Step::Saved => {
            let _ = write!(o, "<p>Your things are in the file <b>{FILE}</b>, where this browser puts downloads.</p>");
            if m.place == Place::Old { let _ = write!(o, r#"<p>Now open <a href="{}move.html">{new}/app/move.html</a> and choose the file there.</p>"#, crate::place::NEW); }
            if m.along && m.keys { o += "<p>The key of your printer is in it. Delete the file when you don't need it any more.</p>"; }
        }
        Step::Waits => o += r#"<p role="status">Waiting for the old address. Leave both windows open.</p>"#,
        Step::File => {
            let _ = write!(o, "<p>Choose the file you saved: <b>{FILE}</b>. What is here already stays as it is.</p>");
            o += &main("m-open", "Choose the file");
        }
        Step::Done if m.takes => {
            if m.counted.is_empty() { o += "<p>All of it was here already.</p>"; } else { o += "<p>These are here now:</p>"; o += &rows(&m.counted); }
            for (old, new) in &m.told.renamed { let _ = write!(o, "<p>Another “{}” was here already. The one that came is called “{}”.</p>", esc(old), esc(new)); }
            for t in &m.told.stays { let _ = write!(o, "<p>{}</p>", esc(t)); }
            if m.keys && !m.along { o += "<p>Connect your printer once more here: “Print”, then the station's code or the printer's address.</p>"; }
            let _ = write!(o, r#"<p><a class="main" id="m-start" href="./">Open {app}</a></p>"#);
            return o;
        }
        Step::Done => {
            let _ = write!(o, r#"<p>Your things are at the new address now. Nothing was deleted here.</p><p><a class="main" id="m-start" href="{}">Open {new}</a></p>"#, crate::place::NEW);
            return o;
        }
        Step::Failed(t) => {
            let _ = write!(o, r#"<div class="say bad" role="alert"><p>{}</p></div>"#, esc(t));
            if m.takes { o += &main("m-open", "Choose a file"); } else { o += &wide("m-save", "download", "Save them as a file"); }
        }
    }
    o + page
}

/// The quiet line at the old address.
pub fn line() -> String {
    let new = crate::place::NEW.trim_start_matches("https://").trim_end_matches("/app/");
    format!(r#"<section class="address"><p>{} has a new address: <b>{new}</b>. This one keeps working.</p><div class="row2"><button class="quiet" id="address-take" data-do="address:take">Take my things along</button><button class="quiet" id="address-hide" data-do="address:hide">Don't show this again</button></div></section>"#, crate::LITE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::sound;

    fn things(lines: &[(&str, Value)], files: &[&str]) -> Things {
        Things { unplugged: false, lines: lines.iter().map(|(k, v)| (k.to_string(), v.as_str().map_or(v.to_string(), str::to_string))).collect(), files: files.iter().map(|f| (f.to_string(), 10.)).collect() }
    }
    fn preset(name: &str, more: Value) -> Value {
        let mut j = json!({"name": name, "from": "User"});
        for (k, v) in more.as_object().unwrap() { j[k] = v.clone(); }
        json!(j.to_string())
    }
    fn recent(id: u64, name: &str, when: f64, size: f64) -> Value { json!({"id": id, "name": name, "when": when, "size": size}) }

    #[test]
    fn only_what_belongs_to_it() {
        for p in ["oneslicer-recent/recent/17", "oneslicer-plates/plates/My%20plate.png", "oneslicer-design/design/design.json", "oneslicer-stock/stock/spools.json", "oneslicer-stock/stock/pictures/a1.png"] { assert!(allowed(p), "{p}"); }
        for p in ["", "oneslicer-web-1.0/index.html", "oneslicer-recent/recent/", "oneslicer-recent/recent/a/b", "oneslicer-recent/recent/..", "oneslicer-recent/v-1/page.js", "oneslicer-plates/plates/x?y", "oneslicer-stock/stock/spools.json.damaged-1", "oneslicer-stock/stock/pictures/../spools.json", "other/plates/x"] { assert!(!allowed(p), "{p}"); }
        let t = Things { lines: [("oneslicer-web.choice", r#"{"brand":""}"#), ("oneslicer-web.doing", "slice"), ("somebody.else", "1"), ("oneslicer-web.recent", r#"[{"id":1}]"#)].map(|(a, b)| (a.into(), b.into())).into(), ..things(&[], &["oneslicer-recent/recent/1", "oneslicer-recent/recent/2", PLATE]) }.tidy();
        // an address where the page was never open has no line at all
        assert_eq!(Things::default().tidy().without_keys(), Things::default());
        assert_eq!((t.lines.keys().map(String::as_str).collect::<Vec<_>>(), t.files.keys().map(String::as_str).collect::<Vec<_>>()), (vec!["oneslicer-web.recent"], vec!["oneslicer-recent/recent/1"]), "no choice was made, and nobody asks for the second file");
    }

    #[test]
    fn keys_only_when_they_are_wanted() {
        let t = things(&[(NETWORK, json!({"secret": "abc"})), (PRESETS, json!({"machine/Mine.json": preset("Mine", json!({"printhost_apikey": "k-e-y", "print_host": "192.168.1.30"})), "machine/Mine.info": "user_id =", "process/A.json": preset("A", json!({}))}))], &[]);
        assert!(t.keys());
        let bare = t.clone().without_keys();
        assert!(bare.unplugged && !Things::default().without_keys().unplugged);
        assert!(!bare.keys() && !format!("{bare:?}").contains("k-e-y") && format!("{bare:?}").contains("192.168.1.30"), "{bare:?}");
        assert_eq!(object(bare.lines.get(PRESETS))["process/A.json"], object(t.lines.get(PRESETS))["process/A.json"], "what has none stays letter for letter");
    }

    #[test]
    fn into_an_empty_browser_all_comes_as_it_was() {
        let came = things(&[(CHOICE, json!({"brand": "BBL", "model": "Bambu Lab A1"})), (PRESETS, json!({"process/A.json": preset("A", json!({}))})), (RECENTS, json!([recent(5, "a.stl", 2., 9.)])), (KEPT, json!({"when": 1})), (PRICES, json!({"power": 0.3})), (PRINTS, json!(["m1"])), (PREPARE, json!({"x": 1}))],
            &["oneslicer-recent/recent/5", PLATE, "oneslicer-plates/plates/p.png", "oneslicer-design/design/design.json", "oneslicer-design/design/m1.bin", STOCK[0], STOCK[1], "oneslicer-stock/stock/pictures/x.png"]);
        let (here, p) = (Things::default(), plan(&Things::default(), &came));
        assert_eq!((p.files.len(), p.stock.len(), p.look.len()), (6, 2, 0));
        assert!(p.files.iter().all(|(a, b)| a == b));
        let (l, told) = lines(&here, &came, &BTreeMap::new(), &p.files.iter().map(|f| f.1.clone()).collect());
        assert_eq!(told, Told::default());
        for (k, v) in &came.lines { if k == RECENTS { assert_eq!(recents(l.get(k)), recents(Some(v))) } else { assert_eq!(serde_json::from_str::<Value>(&l[k]).unwrap(), serde_json::from_str::<Value>(v).unwrap(), "{k}"); } }
    }

    #[test]
    fn nothing_here_is_written_over() {
        let here = things(&[(CHOICE, json!({"brand": "Prusa"})), (RECENTS, json!([recent(1, "mine.stl", 3., 9.)])), (KEPT, json!({"when": 5})), (PRICES, json!({"power": 0.25, "kinds": {"PLA": 20}})), (NETWORK, json!({"secret": "here"})), (PRINTS, json!(["m1"]))], &["oneslicer-recent/recent/1", PLATE, "oneslicer-design/design/design.json", "oneslicer-plates/plates/p.png"]);
        let came = things(&[(CHOICE, json!({"brand": "BBL"})), (RECENTS, json!([recent(1, "other.stl", 1., 8.), recent(2, "mine.stl", 1., 9.), recent(3, "new.stl", 9., 9.)])), (KEPT, json!({"when": 1})), (PRICES, json!({"power": 0.4, "wear": 1, "kinds": {"PLA": 30, "ABS": 25}})), (NETWORK, json!({"secret": "old"})), (PRINTS, json!(["m1", "m2"]))],
            &["oneslicer-recent/recent/1", "oneslicer-recent/recent/2", "oneslicer-recent/recent/3", PLATE, "oneslicer-design/design/design.json", "oneslicer-plates/plates/p.png"]);
        let p = plan(&here, &came);
        assert_eq!((p.files.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), p.look), (vec!["oneslicer-recent/recent/3"], vec!["oneslicer-plates/plates/p.png".to_string()]));
        let plates = [("oneslicer-plates/plates/p.png".to_string(), "oneslicer-plates/plates/p%20(old%20address).png".to_string())].into();
        let (l, told) = lines(&here, &came, &plates, &["oneslicer-recent/recent/3".to_string()].into());
        assert_eq!(l.keys().map(String::as_str).collect::<Vec<_>>(), [PRICES, PRINTS, RECENTS]);
        assert_eq!(serde_json::from_str::<Value>(&l[PRICES]).unwrap(), json!({"power": 0.25, "wear": 1, "kinds": {"PLA": 20, "ABS": 25}}));
        assert_eq!((recents(l.get(RECENTS)).iter().map(|r| r.name.clone()).collect::<Vec<_>>(), l[PRINTS].as_str()), (vec!["new.stl".to_string(), "mine.stl".into()], r#"["m1","m2"]"#));
        assert_eq!(told.renamed, [("p.png".to_string(), "p (old address).png".to_string())]);
        assert_eq!(told.stays.len(), 3, "{told:?}");
    }

    #[test]
    fn two_presets_of_one_name_are_both_kept() {
        let same = preset("Same", json!({"x": "1"}));
        let here = things(&[(PRESETS, json!({"process/A.json": preset("A", json!({"wall_loops": "2"})), "process/Same.json": same, "filament/A.json": preset("A", json!({}))}))], &[]);
        let came = things(&[(CHOICE, json!({"brand": "BBL", "preset": "A", "own_printer": "P", "slots": [{"preset": "A"}, {"preset": "F"}]})), (PRESETS, json!({
            "process/A.json": preset("A", json!({"wall_loops": "4", "print_settings_id": "A"})), "process/A.info": "sync_info =", "process/B.json": preset("B", json!({"inherits": "A", "bed": "/data/plates/p.png", "compatible_printers": ["P", "Bambu Lab A1 0.4 nozzle"]})),
            "process/Same.json": same, "filament/A.json": preset("A", json!({})), "filament/F.json": preset("F", json!({})), "machine/P.json": preset("P", json!({"bed_custom_texture": "/data/plates/p.png"})), "../x.json": "{}", "machine/../../y.json": "{}"})) ], &[]);
        let plates: BTreeMap<String, String> = [("oneslicer-plates/plates/p.png".to_string(), "oneslicer-plates/plates/p%20(old%20address).png".to_string())].into();
        let (l, told) = lines(&here, &came, &plates, &BTreeSet::new());
        let all = object(l.get(PRESETS));
        assert_eq!(all.keys().map(String::as_str).collect::<Vec<_>>(), ["filament/A.json", "filament/F.json", "machine/P.json", "process/A (old address).info", "process/A (old address).json", "process/A.json", "process/B.json", "process/Same.json"]);
        let of = |p: &str| serde_json::from_str::<Value>(all[p].as_str().unwrap()).unwrap();
        assert_eq!((of("process/A.json")["wall_loops"].as_str(), of("process/A (old address).json")["wall_loops"].as_str()), (Some("2"), Some("4")));
        assert_eq!((of("process/A (old address).json")["name"].as_str(), of("process/A (old address).json")["print_settings_id"].as_str(), of("process/B.json")["inherits"].as_str()), (Some("A (old address)"), Some("A (old address)"), Some("A (old address)")));
        assert_eq!((of("machine/P.json")["bed_custom_texture"].as_str(), of("process/B.json")["compatible_printers"][0].as_str()), (Some("/data/plates/p (old address).png"), Some("P")));
        let c = object(l.get(CHOICE));
        assert_eq!((c["preset"].as_str(), c["slots"][0]["preset"].as_str(), c["own_printer"].as_str()), (Some("A (old address)"), Some("A"), Some("P")), "the filament of that name is the same one");
        assert_eq!(told.renamed.len(), 2, "{told:?}");
        // once more: nothing comes twice
        let mut now = here.clone();
        now.lines.extend(l);
        let (again, told) = lines(&now, &came, &plates, &BTreeSet::new());
        assert!(!again.contains_key(PRESETS), "{again:?}");
        assert_eq!(told.renamed.len(), 1, "only the plate, which the browser's part looks at: {told:?}");
    }

    #[test]
    fn a_preset_made_from_another_one_follows_it() {
        // letter for letter the same B, but the A it is made from is another one
        let b = preset("B", json!({"inherits": "A"}));
        let side = |loops: &str| things(&[(PRESETS, json!({"process/A.json": preset("A", json!({"wall_loops": loops})), "process/B.json": b}))], &[]);
        let all = object(lines(&side("2"), &side("4"), &BTreeMap::new(), &BTreeSet::new()).0.get(PRESETS));
        assert!(all["process/B (old address).json"].as_str().unwrap().contains(r#""inherits": "A (old address)""#), "{all:?}");
        assert_eq!(all.len(), 4);
        assert!(lines(&side("2"), &side("2"), &BTreeMap::new(), &BTreeSet::new()).0.is_empty());
    }

    #[test]
    fn names_of_plates() {
        let taken = ["b/plates/a%20(old%20address).png"];
        assert_eq!((another("b/plates/a.png", |p| taken.contains(&p)), another("b/plates/x", |_| false), plain("b/plates/%C3%A4%20x.png")), ("b/plates/a%20(old%20address%202).png".into(), "b/plates/x%20(old%20address)".into(), "ä x.png".into()));
    }

    #[test]
    fn a_file_and_back() {
        let files = [(FIRST.to_string(), b"{}".to_vec()), ("oneslicer-plates/plates/My%20plate.png".to_string(), vec![7; 3000]), ("x".to_string(), vec![])];
        let z = crate::export::zip(&files);
        for cut in [0, 100, z.len() - 400] {   // only the end of a large file is read for the list
            let l = contents(&z[cut..], z.len() as u64).unwrap();
            assert_eq!(l.len(), 3);
            for ((name, data), (n, at, len)) in files.iter().zip(&l) { assert_eq!((name, &data[..]), (n, &z[*at as usize..(*at + *len) as usize])); }
        }
        for bad in [&b""[..], b"PK", &z[..z.len() - 1], &[0; 100]] { assert_eq!(contents(bad, bad.len() as u64), None); }
        let mut packed = z.clone();
        let list = z.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        packed[list + 10] = 8;
        assert_eq!(contents(&packed, packed.len() as u64), None, "somebody packed it anew");
    }

    #[test]
    fn every_screen_is_sound() {
        let counted = things(&[(CHOICE, json!({"brand": "x"})), (PRESETS, json!({"process/A.json": "", "process/B.json": ""}))], &["oneslicer-recent/recent/1", "oneslicer-plates/plates/a", "oneslicer-plates/plates/b", "oneslicer-design/design/design.json"]).counted([1, 12]);
        assert_eq!(counted.iter().map(Counted::says).collect::<Vec<_>>(), ["Printer, material and settings", "2 presets of your own", "1 spool", "12 prints in the list of prints", "1 model you opened before", "2 pictures and models of your build plates", "Your last design"]);
        for place in [Place::New, Place::Old, Place::Other] { for takes in [false, true] { for some in [false, true] {
            for step in [Step::Offer, Step::Blocked, Step::Calls, Step::Moves(3, 9), Step::Saves(0, 0), Step::Saved, Step::Waits, Step::File, Step::Done, Step::Failed("<b>".into())] {
                let m = Moving { place, step, takes, keys: some, along: some, bytes: 5e6, counted: if some { counted.clone() } else { vec![] }, told: Told { renamed: vec![("a<b".into(), "c".into())], stays: vec!["d".into()] } };
                let h = view(&m);
                sound(&h);
                assert!(h.starts_with("<h1") && !h.contains("<b></b>") && !h.contains("a<b"), "{h}");
            }
        } } }
        let old = view(&Moving { place: Place::Old, counted, keys: true, ..Default::default() });
        assert!(old.contains("oneslicer3d.com") && old.contains(r#"id="m-go""#) && old.contains(r#"id="m-save""#) && !old.contains("checked") && old.contains("Nothing is deleted here, and nothing is written over there."), "{old}");
        sound(&line());
    }
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{
        join,
        page::{box_of, download_blob, el, get, js, later, paint, sleep, window},
        place,
        prints::History,
        spools::Stock,
        stock_box::STAMP,
    };
    use js_sys::{Array, Object, Promise, Reflect, Uint8Array};
    use std::{cell::RefCell, collections::HashMap};
    use wasm_bindgen::{JsCast, JsValue, closure::Closure, prelude::wasm_bindgen};
    use wasm_bindgen_futures::{JsFuture, spawn_local};
    use web_sys::{Blob, MessageEvent, Window};

    /// where a page at the new address, open in another window, hears that something came
    pub const CAME: &str = "oneslicer-web.moved";
    /// how long one side waits for a word of the other, ms
    const PATIENCE: i32 = 60_000;

    #[derive(Default)]
    struct Now {
        m: Moving,
        /// at the old address: what was offered to the other window, and nothing else is given
        offered: Things,
        given: usize,
        other: Option<Window>,
        /// at the new address: who waits for which file
        asked: HashMap<String, js_sys::Function>,
        offer: Option<js_sys::Function>,
        busy: bool,
    }
    thread_local! { static NOW: RefCell<Now> = RefCell::default(); }
    fn now<R>(f: impl FnOnce(&mut Now) -> R) -> R { NOW.with_borrow_mut(f) }
    fn show(step: Step) {
        let new = now(|n| { let new = std::mem::discriminant(&n.m.step) != std::mem::discriminant(&step); n.m.step = step; new });
        draw(new);
    }
    fn draw(anew: bool) {
        let Some(e) = el("moving") else { return };
        e.set_inner_html(&now(|n| view(&n.m)));
        // a new screen is read out from its title
        if anew && let Ok(Some(h)) = e.query_selector("h1") { let _ = h.unchecked_into::<web_sys::HtmlElement>().focus(); }
    }
    fn storage() -> Option<web_sys::Storage> { window().local_storage().ok().flatten() }
    fn line_of(key: &str) -> Option<String> { storage()?.get_item(key).ok().flatten() }

    // ---- the storage of this address

    /// "./recent/17" of "oneslicer-recent/recent/17"
    fn at(path: &str) -> Option<(&str, String)> { path.split_once('/').map(|(b, p)| (b, format!("./{p}"))) }
    async fn there(name: &str) -> Option<JsValue> {
        // asking for a box makes one: who has none gets none
        if later(&get(&window(), "caches"), "has", &Array::of1(&name.into())).await? != true { return None }
        box_of(name).await
    }
    async fn read(path: &str) -> Option<Blob> {
        let (name, p) = at(path)?;
        let r: web_sys::Response = later(&there(name).await?, "match", &Array::of1(&p.into())).await?.dyn_into().ok()?;
        JsFuture::from(r.blob().ok()?).await.ok()?.dyn_into().ok()
    }
    async fn text_of(b: &Blob) -> Option<String> { JsFuture::from(b.text()).await.ok()?.as_string() }
    async fn bytes(b: &Blob, from: f64, to: f64) -> Option<Vec<u8>> {
        let part = b.slice_with_f64_and_f64(from, to).ok()?;
        Some(Uint8Array::new(&JsFuture::from(part.array_buffer()).await.ok()?).to_vec())
    }
    async fn same(a: &Blob, b: &Blob) -> bool {
        const PIECE: f64 = 4e6;
        if a.size() != b.size() { return false }
        let mut at = 0.;
        while at < a.size() {
            let (x, y) = (bytes(a, at, at + PIECE).await, bytes(b, at, at + PIECE).await);
            if x.is_none() || x != y { return false }
            at += PIECE;
        }
        true
    }
    const NO_ROOM: &str = "This browser has no room for all of it. What came until now is here. Make room and do it once more: nothing comes twice.";
    /// Written, and read once more to see that it is there.
    async fn write(path: &str, b: &Blob) -> Result<(), String> {
        let done = async {
            let (name, p) = at(path)?;
            let to = Array::of1(&p.into());
            to.push(&web_sys::Response::new_with_opt_blob(Some(b)).ok()?.into());
            later(&box_of(name).await?, "put", &to).await
        }.await;
        if done.is_none() { return Err(NO_ROOM.into()) }
        match read(path).await { Some(r) if same(&r, b).await => Ok(()), _ => Err("This browser did not keep what came. In a private window it keeps nothing.".into()) }
    }
    fn write_line(key: &str, t: &str) -> Result<(), String> {
        if storage().is_some_and(|s| s.set_item(key, t).is_ok()) && line_of(key).as_deref() == Some(t) { Ok(()) } else { Err(NO_ROOM.into()) }
    }
    /// All that this address has, and how many spools and prints.
    async fn mine() -> (Things, [usize; 2]) {
        let mut t = Things::default();
        for k in LINES { if let Some(v) = line_of(k) { t.lines.insert(k.into(), v); } }
        let base = window().document().and_then(|d| d.base_uri().ok().flatten()).unwrap_or_default();
        let base = base.split(['?', '#']).next().unwrap_or("").rsplit_once('/').map_or("", |x| x.0).to_string() + "/";
        for name in BOXES.iter().map(|b| b.0).collect::<BTreeSet<_>>() {
            let Some(b) = there(name).await else { continue };
            for k in later(&b, "keys", &Array::new()).await.and_then(|l| l.dyn_into::<Array>().ok()).into_iter().flat_map(|l| l.iter().collect::<Vec<_>>()) {
                let Some(path) = get(&k, "url").as_string().and_then(|u| Some(format!("{name}/{}", u.strip_prefix(&base)?))) else { continue };
                if let Some(b) = read(&path).await { t.files.insert(path, b.size()); }
            }
        }
        let t = t.tidy();
        let (s, h) = lists(async |p: &str| if t.files.contains_key(p) { read(p).await } else { None }).await;
        (t, [s.map_or(0, |s| s.spools.len()), h.map_or(0, |h| h.prints.len())])
    }
    async fn lists(give: impl AsyncFn(&str) -> Option<Blob>) -> (Option<Stock>, Option<History>) {
        let t = async |p: &str| text_of(&give(p).await?).await;
        (t(STOCK[0]).await.and_then(|t| Stock::read(&t).ok()), t(STOCK[1]).await.and_then(|t| History::read(&t).ok()))
    }

    // ---- where things come from

    enum From { Window, File(Blob, HashMap<String, (f64, f64)>) }
    impl From {
        async fn give(&self, path: &str) -> Option<Blob> {
            match self {
                From::File(f, l) => { let (at, n) = l.get(path)?; f.slice_with_f64_and_f64(*at, at + n).ok() }
                From::Window => {
                    let p = Promise::new(&mut |ok, _| { now(|n| n.asked.insert(path.into(), ok.clone())); let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&ok, PATIENCE); });
                    send(&json!({"oneslicer": "give", "path": path}).to_string(), None);
                    let r = JsFuture::from(p).await.ok()?;
                    now(|n| n.asked.remove(path));
                    r.dyn_into().ok()
                }
            }
        }
    }
    /// To the other window, which has to be a page of the other address: the browser sees to that.
    fn send(text: &str, file: Option<&Blob>) {
        let o = Object::new();
        let _ = Reflect::set(&o, &"text".into(), &text.into());
        if let Some(f) = file { let _ = Reflect::set(&o, &"file".into(), f); }
        let to = station::wire::origin(&place::other()).unwrap_or_default();
        if let Some(w) = now(|n| n.other.clone()) { let _ = w.post_message(&o, &to); }
    }

    /// Takes everything in. It can be done again: what is here already stays.
    async fn take(from: From, came: Things) -> Result<(), String> {
        let here = mine().await.0;
        let p = plan(&here, &came);
        let all = p.files.len() + p.look.len() + p.stock.len() + came.lines.len();
        let (mut n, mut plates, mut got) = (0, BTreeMap::new(), BTreeSet::new());
        let gone = |path: &str| format!("One thing did not come: {}. Do it once more: nothing comes twice.", plain(path));
        show(Step::Moves(0, all));
        for f in &p.look {
            let (new, old) = (from.give(f).await.ok_or_else(|| gone(f))?, read(f).await);
            if !matches!(old, Some(o) if same(&o, &new).await) {
                // the same file may have come before under its other name
                let mut to = another(f, |x| here.files.contains_key(x) || came.files.contains_key(x));
                let first = another(f, |_| false);
                if here.files.contains_key(&first) && matches!(read(&first).await, Some(o) if same(&o, &new).await) { to = first } else { write(&to, &new).await? }
                plates.insert(f.clone(), to);
            }
            n += 1;
            show(Step::Moves(n, all));
        }
        for (f, to) in &p.files {
            write(to, &from.give(f).await.ok_or_else(|| gone(f))?).await?;
            got.insert(to.clone());
            n += 1;
            show(Step::Moves(n, all));
        }
        let mut count = [0; 2];
        if !p.stock.is_empty() {
            let mut texts = vec![];
            for f in &STOCK { texts.push(match (p.stock.iter().any(|x| x == f), read(f).await) { (true, h) => (from.give(f).await, h), (_, h) => (None, h) }); }
            let mut files = texts.into_iter();
            let (spools, prints) = (files.next().unwrap(), files.next().unwrap());
            let t = async |b: Option<Blob>| match b { Some(b) => text_of(&b).await, None => None };
            let read_both = |s: Option<String>, h: Option<String>| -> Result<(Stock, History), String> { Ok((s.map_or(Ok(Stock::default()), |t| Stock::read(&t))?, h.map_or(Ok(History::default()), |t| History::read(&t))?)) };
            let theirs = read_both(t(spools.0).await, t(prints.0).await);
            let ours = read_both(t(spools.1).await, t(prints.1).await);
            match (theirs, ours) {
                (Ok((os, oh)), Ok((mut s, mut h))) if !(os.newer() || oh.newer() || s.newer() || h.newer()) => {
                    count = [os.spools.len(), oh.prints.len()];
                    join::join(&mut s, &mut h, &os, &oh);
                    for (f, t) in STOCK.iter().zip([s.write(), h.write()]) { write(f, &Blob::new_with_str_sequence(&Array::of1(&t.into())).map_err(|_| NO_ROOM)?).await?; }
                    write_line(STAMP, &format!("{}-moved", js_sys::Date::now() as u64))?;
                }
                _ => now(|n| n.m.told.stays.push("The lists of spools and prints could not be read. They stay as they are at both addresses.".into())),
            }
            n += p.stock.len();
            show(Step::Moves(n, all));
        }
        let (lines, told) = lines(&here, &came, &plates, &got);
        for (k, t) in &lines { write_line(k, t)?; }
        let _ = storage().map(|s| s.set_item(CAME, &js_sys::Date::now().to_string()));
        now(|n| { n.m.told.renamed = told.renamed; n.m.told.stays.extend(told.stays); n.m.counted = came.counted(count); n.m.along = came.keys(); n.m.keys = came.keys() || came.unplugged; });
        Ok(())
    }

    // ---- the two sides

    /// At the old address: the new one is opened in a window of its own, and what it asks for is given.
    fn go() {
        let m = now(|n| n.m.along);
        let Ok(w) = window().open_with_url_and_target(&format!("{}move.html{}#from", place::other(), place::other_query()), "_blank") else { return show(Step::Blocked) };
        let Some(w) = w else { return show(Step::Blocked) };
        now(|n| { n.other = Some(w.clone()); n.given = 0; if !m { n.offered = n.offered.clone().without_keys(); } });
        show(Step::Calls);
        spawn_local(async move {
            for s in 0.. {
                sleep(500).await;
                let step = now(|n| n.m.step.clone());
                match step {
                    Step::Calls if s > 60 => return show(Step::Failed("The new address did not answer. This network may block it. This address keeps working, and your things are still here.".into())),
                    Step::Calls | Step::Moves(..) => if w.closed().unwrap_or(true) { return show(Step::Failed("The other window was closed before it was done. Your things are still here. You can do it once more: nothing comes twice.".into())) },
                    _ => return,
                }
            }
        });
    }
    fn heard(e: MessageEvent) {
        // only the page at the other address, and only the window we know
        let from = station::wire::origin(&place::other());
        let known = now(|n| n.other.clone()).is_some_and(|w| e.source().is_some_and(|s| Object::is(&s, &w)));
        if from.is_none() || Some(e.origin()) != from || !known { return }
        let (d, text) = (e.data(), get(&e.data(), "text").as_string().unwrap_or_default());
        let q: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let takes = now(|n| n.m.takes);
        match (q["oneslicer"].as_str().unwrap_or(""), takes) {
            ("ready", false) => { let o = now(|n| n.offered.clone()); send(&json!({"oneslicer": "offer", "things": o}).to_string(), None); }
            ("give", false) => {
                let path = q["path"].as_str().unwrap_or("").to_string();
                let (ours, n, all) = now(|n| { n.given += 1; (n.offered.files.contains_key(&path), n.given, n.offered.files.len()) });
                if !ours { return }
                show(Step::Moves(n.min(all), all));
                spawn_local(async move { let f = read(&path).await; send(&json!({"oneslicer": "file", "path": path}).to_string(), f.as_ref()); });
            }
            ("done", false) => show(Step::Done),
            ("failed", false) => show(Step::Failed("The other window says that it did not work. Your things are still here.".into())),
            ("offer", true) => if let Some(f) = now(|n| n.offer.take()) { let _ = f.call1(&JsValue::NULL, &text.into()); },
            ("file", true) => if let Some(f) = now(|n| n.asked.remove(q["path"].as_str().unwrap_or(""))) { let _ = f.call1(&JsValue::NULL, &get(&d, "file")); },
            _ => {}
        }
    }
    /// At the new address, opened from the old one.
    async fn wait(other: Window) {
        now(|n| { n.other = Some(other); n.m.takes = true; });
        show(Step::Waits);
        let p = Promise::new(&mut |ok, _| { now(|n| n.offer = Some(ok.clone())); let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&ok, 20_000); });
        // the other side may still be busy with opening this window
        spawn_local(async { while now(|n| n.offer.is_some()) { send(&json!({"oneslicer": "ready"}).to_string(), None); sleep(400).await } });
        let text = JsFuture::from(p).await.ok().and_then(|t| t.as_string());
        now(|n| n.offer = None);
        let Some(came) = text.and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| serde_json::from_value::<Things>(v["things"].clone()).ok()) else { return show(Step::File) };
        end(take(From::Window, came.tidy()).await)
    }
    fn end(r: Result<(), String>) {
        let ok = r.is_ok();
        send(&json!({"oneslicer": if ok { "done" } else { "failed" }}).to_string(), None);
        now(|n| n.busy = false);
        show(match r { Ok(()) => Step::Done, Err(t) => Step::Failed(t) });
    }

    async fn save() -> Result<(), String> {
        let mut t = now(|n| n.offered.clone());
        if !now(|n| n.m.along) { t = t.without_keys(); }
        let (all, mut zip, parts) = (t.files.len(), crate::export::Zip::default(), Array::new());
        let mut add = |name: &str, data: &[u8]| { parts.push(&Uint8Array::from(&zip.head(name, data)[..])); parts.push(&Uint8Array::from(data)); };
        add(FIRST, &serde_json::to_vec(&t).unwrap_or_default());
        for (i, f) in t.files.keys().enumerate() {
            show(Step::Saves(i, all));
            let b = read(f).await.ok_or("One of the files could not be read.")?;
            add(f, &bytes(&b, 0., b.size()).await.ok_or("One of the files could not be read.")?);
        }
        parts.push(&Uint8Array::from(&zip.end()[..]));
        download_blob(&Blob::new_with_u8_array_sequence(&parts).map_err(|_| "This device has no room for the file.")?, FILE)
    }
    async fn open(f: web_sys::File) -> Result<(), String> {
        const OTHER: &str = "This is not a file with saved things of OneSlicer, or it was changed. Choose “OneSlicer-things.zip” as it was saved.";
        let b: Blob = f.unchecked_into();
        let end = bytes(&b, (b.size() - 2e6).max(0.), b.size()).await.ok_or(OTHER)?;
        let l: HashMap<String, (f64, f64)> = contents(&end, b.size() as u64).ok_or(OTHER)?.into_iter().map(|(n, at, len)| (n, (at as f64, len as f64))).collect();
        let from = From::File(b, l);
        let t = text_of(&from.give(FIRST).await.ok_or(OTHER)?).await.and_then(|t| serde_json::from_str::<Things>(&t).ok()).ok_or(OTHER)?;
        take(from, t.tidy()).await
    }

    fn act(what: &str) {
        match what {
            "m-go" => go(),
            "m-save" => if !now(|n| std::mem::replace(&mut n.busy, true)) { spawn_local(async { let r = save().await; now(|n| n.busy = false); show(match r { Ok(()) => Step::Saved, Err(t) => Step::Failed(t) }) }) },
            "m-open" => if let Some(f) = el("m-file") { f.unchecked_into::<web_sys::HtmlElement>().click() },
            "m-keys" => { let on = el("m-keys").is_some_and(|e| e.unchecked_into::<web_sys::HtmlInputElement>().checked()); now(|n| n.m.along = on) }
            _ => {}
        }
    }
    fn on(target: &web_sys::EventTarget, kind: &str, f: impl FnMut(JsValue) + 'static) {
        let c = Closure::wrap(Box::new(f) as Box<dyn FnMut(JsValue)>);
        let _ = target.add_event_listener_with_callback(kind, c.as_ref().unchecked_ref());
        c.forget();
    }

    /// The page move.html.
    #[wasm_bindgen]
    pub fn moving() {
        console_error_panic_hook::set_once();
        paint();
        let d = window().document().unwrap();
        on(&d, "click", |e| if let Some(b) = e.unchecked_ref::<web_sys::Event>().target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()).and_then(|t| t.closest("button[data-do]").ok().flatten()) { act(&b.get_attribute("data-do").unwrap_or_default()) });
        on(&d, "change", |e| {
            let Some(i) = e.unchecked_ref::<web_sys::Event>().target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) else { return };
            if i.id() != "m-file" { return act(&i.id()) }
            let f = i.files().and_then(|l| l.get(0));
            i.set_value("");
            if let Some(f) = f && !now(|n| std::mem::replace(&mut n.busy, true)) { now(|n| { n.m.takes = true; n.m.told = Told::default(); n.other = None; }); spawn_local(async { end(open(f).await) }) }
        });
        on(&window(), "message", |e| heard(e.unchecked_into()));
        now(|n| n.m.place = place::here());
        // a window of another address is none that this one's own class would know
        let (opener, from) = (Some(get(&window(), "opener")).filter(|o| o.is_object()).map(|o| o.unchecked_into::<Window>()), window().location().hash().is_ok_and(|h| h == "#from"));
        spawn_local(async move {
            if from && let Some(w) = opener && place::here() == Place::New { return wait(w).await }
            let (t, stock) = mine().await;
            now(|n| { n.m.counted = t.counted(stock); n.m.keys = t.keys(); n.m.bytes = t.files.values().sum(); n.offered = t; });
            draw(true);
        });
        let _ = js;
    }
}
#[cfg(target_arch = "wasm32")]
pub use on_page::CAME;
