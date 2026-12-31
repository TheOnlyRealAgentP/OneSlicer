//! "Prints": what was printed, with what, for how much, and how it went. This is the data and everything that changes it.
//!
//! **What must stay true, also in later versions:** as in spools.rs: `version` 1, unknown fields are kept, a higher number means
//! hands off. A print is known by its `id`. It is written down when it starts or when its file is saved, never by slicing.
//!
//! **Filament** is taken off a spool only through [`History::set_state`]: each filament remembers how many grams were taken
//! (`taken`), so every change of mind, and every message of a printer that comes twice, ends with the right number on the spool.
use crate::{days, spools::{Stock, new_id, sane}};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const VERSION: u32 = 1;

/// How it went.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Printing,
    Good,
    Failed,
    /// ended by the person or at the printer, before it was done
    Stopped,
    /// nobody said it: a file was saved, or the printer does not tell
    #[default]
    #[serde(other)]
    Unknown,
}
impl State { pub fn id(self) -> &'static str { match self { State::Unknown => "unknown", State::Printing => "printing", State::Good => "good", State::Failed => "failed", State::Stopped => "stopped" } } }

/// Why it failed: what is written in the file, and what is said.
pub const REASONS: &[(&str, &str)] = &[("loose", "Came off the plate"), ("clog", "Nothing came out"), ("strings", "Stringing or blobs"), ("layers", "Layers shifted or split"), ("supports", "Trouble with supports"), ("empty", "Filament ran out"), ("power", "Power or printer fault"), ("other", "Something else")];

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Used {
    /// the filament slot, counted from 1
    pub slot: u32,
    pub preset: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub brand: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kind: String,
    pub color: String,
    /// for the whole print, as it was sliced
    pub grams: f64,
    /// the spool it came from (spools.rs), and what was taken off it until now
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spool: Option<String>,
    #[serde(skip_serializing_if = "is_zero")]
    pub taken: f64,
    /// milliseconds since 1970: when that was
    #[serde(skip_serializing_if = "never")]
    pub at: i64,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}
/// A part that was given up while the rest went on.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Skipped {
    /// as people see it: "Benchy (2)"
    pub name: String,
    /// seconds since 1970
    pub at: i64,
    /// how far the whole print was then, 0 to 1, when the printer tells it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<f64>,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}
fn is_zero(v: &f64) -> bool { *v == 0.0 }
fn none(n: &u32) -> bool { *n == 0 }
fn never(n: &i64) -> bool { *n == 0 }
fn no(b: &bool) -> bool { !b }

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Print {
    pub id: String,
    /// seconds since 1970 when it started or was saved, and the minutes the clock was away from Greenwich then
    pub at: i64,
    pub tz: i32,
    pub name: String,
    /// where the project is, to open it again: a path or an address of the system
    #[serde(skip_serializing_if = "String::is_empty")]
    pub project: String,
    /// counted from 1
    pub plate: u32,
    /// the model ("Creality K1C"), and the person's own name for this one, when there is one
    pub printer: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub own_printer: String,
    pub nozzle: String,
    /// "sent" to a printer, "station", saved as a "file" or to a "card", "queue"
    pub how: String,
    /// The printer's or the queue's own mark for this job. A mark of 32 hex digits is random: the same one is the same print,
    /// also when two devices wrote it down.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub job: String,
    /// seconds, as it was sliced
    pub time: f64,
    pub used: Vec<Used>,
    /// as it was worked out then; not complete when a price was missing
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub currency: String,
    #[serde(skip_serializing_if = "no")]
    pub cost_open: bool,
    pub state: State,
    /// who said how it went: "printer" or "person"; the person's word stands above the printer's
    #[serde(skip_serializing_if = "String::is_empty")]
    pub said: String,
    /// Somebody else tells Spoolman what this print took ("moonraker": the printer does it; "station": another device of ours):
    /// nothing is owed for it here.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub reported_by: String,
    /// one of REASONS
    #[serde(skip_serializing_if = "String::is_empty")]
    pub reason: String,
    /// how much of it was printed when it ended early, 0 to 1
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// how many parts were on the plate, every copy counted; 0: not known
    #[serde(skip_serializing_if = "none")]
    pub parts: u32,
    /// The parts that were given up on the way. The grams above stay as they were sliced: no printer says how much was saved, so
    /// nothing less is taken off a spool because of them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<Skipped>,
    /// there is a picture of it: "ID.png" beside the file
    #[serde(skip_serializing_if = "no")]
    pub picture: bool,
    /// where on the plate it stood: x, y, width, depth in mm from the front left corner
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub spots: Vec<[f32; 4]>,
    pub changed: i64,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}
impl Print {
    pub fn grams(&self) -> f64 { self.used.iter().map(|u| u.grams).sum() }
    /// how much of it was made: what is not said counts only when it went to a printer
    pub fn done(&self) -> f64 {
        match self.state { State::Good => 1.0, State::Failed | State::Stopped => self.part.unwrap_or(0.5), State::Printing => 0.0, State::Unknown => if matches!(self.how.as_str(), "sent" | "station" | "queue") { 1.0 } else { 0.0 } }
    }
    pub fn hours(&self) -> f64 { self.time / 3600.0 * self.done() }
    /// The parts that were not given up, and how many there were; nothing when that is not known or none was given up.
    pub fn pieces(&self) -> Option<(u32, u32)> { let n = self.skipped.len() as u32; (n > 0 && self.parts >= n).then(|| (self.parts - n, self.parts)) }
    /// what tells it apart from every other print, on whatever device it was written down: a random mark alone, any other with its printer
    pub fn mark(&self) -> Option<String> { (!self.job.is_empty()).then(|| if self.job.len() == 32 && self.job.bytes().all(|b| b.is_ascii_hexdigit()) { format!("job:{}", self.job) } else { format!("job:{}:{}", self.printer, self.job) }) }
    pub fn tidy(&mut self) {
        self.time = sane(self.time, 1e8); self.part = self.part.filter(|p| p.is_finite()).map(|p| p.clamp(0.0, 1.0)); self.cost = self.cost.filter(|c| c.is_finite() && *c >= 0.0);
        for u in &mut self.used { u.grams = sane(u.grams, 1e6); u.taken = sane(u.taken, 1e6) }
        for s in &mut self.skipped { s.part = s.part.filter(|p| p.is_finite()).map(|p| p.clamp(0.0, 1.0)) } self.skipped.truncate(1000);
        self.spots.retain(|s| s.iter().all(|v| v.is_finite())); self.spots.truncate(400); self.tz = self.tz.clamp(-1000, 1000);
        for t in [&mut self.name, &mut self.note] { if t.chars().count() > 500 { *t = t.chars().take(500).collect() } }
    }
}

/// "Clean the nozzle every 200 h": counts the hours of a printer's prints since it was done last.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Reminder {
    pub id: String,
    pub printer: String,
    pub text: String,
    pub hours: f64,
    /// seconds since 1970 when it was done last
    pub done: i64,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

/// The file "prints.json"; the newest print is the last one.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct History {
    pub version: u32,
    pub prints: Vec<Print>,
    pub reminders: Vec<Reminder>,
    /// since when the nozzle is in, for each printer and nozzle ("Creality K1C|0.4"), seconds since 1970
    pub nozzles: BTreeMap<String, i64>,
    pub deleted: BTreeMap<String, i64>,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}
impl Default for History { fn default() -> History { History { version: VERSION, prints: Vec::new(), reminders: Vec::new(), nozzles: BTreeMap::new(), deleted: BTreeMap::new(), more: Map::new() } } }

/// Sums of a month, a printer or a material.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Sum { pub name: String, pub prints: u32, pub good: u32, pub failed: u32, pub hours: f64, pub grams: f64, pub cost: f64 }

impl History {
    pub fn read(text: &str) -> Result<History, String> {
        let mut h: History = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        let mut seen = std::collections::HashSet::new();
        h.prints.retain_mut(|p| { p.tidy(); !p.id.is_empty() && seen.insert(p.id.clone()) }); h.prints.sort_by_key(|p| p.at); Ok(h)
    }
    pub fn write(&self) -> String { serde_json::to_string(self).unwrap_or_default() }
    pub fn newer(&self) -> bool { self.version > VERSION }
    pub fn get(&self, id: &str) -> Option<&Print> { self.prints.iter().rev().find(|p| p.id == id) }
    fn at(&mut self, id: &str) -> Option<&mut Print> { self.prints.iter_mut().rev().find(|p| p.id == id) }

    /// Writes a print down. When `job` is one that is there already, it is the same print: its id comes back and nothing is added.
    pub fn start(&mut self, mut p: Print, now: i64, seed: u32, stock: &mut Stock) -> String {
        if !p.job.is_empty() && let Some(o) = self.prints.iter().rev().take(200).find(|o| o.mark() == p.mark()) { return o.id.clone() }
        let state = p.state; p.state = State::Unknown; p.id = new_id(now, seed, self.prints.len() as u32); if p.at == 0 { p.at = now / 1000 }
        for u in &mut p.used { u.taken = 0.0; u.at = 0 }
        p.tidy(); p.changed = now; let id = p.id.clone();
        // nearly always the newest
        let i = self.prints.iter().rposition(|o| o.at <= p.at).map_or(0, |i| i + 1); self.prints.insert(i, p);
        self.set_state(&id, state, None, now, stock); id
    }
    /// How it went, as often as one likes: what each spool lost follows it, both ways. `part`: how much was printed, 0 to 1.
    pub fn set_state(&mut self, id: &str, state: State, part: Option<f64>, now: i64, stock: &mut Stock) -> bool {
        let Some(p) = self.at(id) else { return false };
        p.state = state; p.changed = now.max(p.changed + 1);
        match state { State::Failed | State::Stopped => p.part = Some(part.or(p.part).unwrap_or(0.5).clamp(0.0, 1.0)), State::Printing => p.part = part.map(|x| x.clamp(0.0, 1.0)), _ => p.part = None }
        if state != State::Failed { p.reason.clear() }
        let share = match state { State::Good => 1.0, State::Failed | State::Stopped => p.part.unwrap_or(0.5), State::Unknown | State::Printing => 0.0 };
        let owe = p.reported_by.is_empty();
        for u in &mut p.used { if let Some(s) = &u.spool { let d = stock.take(s, u.grams * share - u.taken, owe); if d != 0.0 { u.taken += d; u.at = stock.after(s, now) } if u.taken.abs() < 1e-9 { u.taken = 0.0; u.at = 0 } } }
        true
    }
    /// Parts that were given up while it printed; each name counts once, however often the printer says it. False: no such print.
    pub fn skip(&mut self, id: &str, names: &[&str], at: i64, part: Option<f64>, now: i64) -> bool {
        let Some(p) = self.at(id) else { return false };
        for n in names { if !n.is_empty() && !p.skipped.iter().any(|s| s.name == *n) { p.skipped.push(Skipped { name: n.to_string(), at, part, ..Skipped::default() }); p.changed = now } }
        p.tidy(); true
    }
    /// It came from another spool than was thought: what was taken goes back there, and is taken here.
    pub fn set_spool(&mut self, id: &str, slot: u32, spool: Option<&str>, now: i64, stock: &mut Stock) -> bool {
        let Some(p) = self.at(id) else { return false }; let Some(u) = p.used.iter_mut().find(|u| u.slot == slot) else { return false };
        if let Some(old) = &u.spool { stock.take(old, -u.taken, p.reported_by.is_empty()); } u.taken = 0.0; u.at = 0; u.spool = spool.map(str::to_string); p.changed = now;
        let (state, part) = (p.state, p.part); self.set_state(id, state, part, now, stock)
    }
    pub fn change(&mut self, id: &str, now: i64, f: impl FnOnce(&mut Print)) -> bool { let Some(p) = self.at(id) else { return false }; let now = now.max(p.changed + 1); f(p); p.tidy(); p.changed = now; true }
    /// Takes it out of the list. What it took off the spools stays off: it was printed.
    pub fn delete(&mut self, id: &str, now: i64) -> bool { let Some(i) = self.prints.iter().position(|p| p.id == id) else { return false }; let p = self.prints.remove(i); self.gone(p, now); true }
    pub fn delete_all(&mut self, now: i64) { for p in std::mem::take(&mut self.prints) { self.gone(p, now) } }
    fn gone(&mut self, p: Print, now: i64) { let now = now.max(p.changed); if let Some(j) = p.mark() { self.deleted.insert(j, now); } self.deleted.insert(p.id, now); }

    /// Sums by "month" ("2026-12"), "printer" or "material", the newest month or the most hours first. Money only of one currency.
    pub fn sums(&self, by: &str, currency: &str) -> Vec<Sum> {
        let mut m: BTreeMap<String, Sum> = BTreeMap::new();
        let mut add = |name: String, p: &Print, grams: f64, whole: bool, cost: f64| {
            let s = m.entry(name.clone()).or_insert_with(|| Sum { name, ..Sum::default() });
            if whole { s.prints += 1; match p.state { State::Good => s.good += 1, State::Failed | State::Stopped => s.failed += 1, _ => {} } s.hours += p.hours() }
            s.grams += grams * p.done(); s.cost += cost * p.done()
        };
        for p in &self.prints {
            let cost = if p.currency == currency { p.cost.unwrap_or(0.0) } else { 0.0 };
            match by {
                "material" => { let all = p.grams().max(1e-9); let mut seen: Vec<&str> = Vec::new(); for u in &p.used { let k = if u.kind.is_empty() { "?" } else { u.kind.as_str() }; let first = !seen.contains(&k); seen.push(k); add(k.into(), p, u.grams, first, cost * u.grams / all) } }
                "printer" => add(if p.printer.is_empty() { "?".into() } else { p.printer.clone() }, p, p.grams(), true, cost),
                _ => { let (y, mo, _) = days::civil(days::day_of(p.at, p.tz)); add(format!("{y:04}-{mo:02}"), p, p.grams(), true, cost) }
            }
        }
        let mut l: Vec<Sum> = m.into_values().collect();
        if matches!(by, "printer" | "material") { l.sort_by(|a, b| b.hours.total_cmp(&a.hours).then(a.name.cmp(&b.name))) } else { l.reverse() } l
    }
    /// hours a printer has printed since a moment; with a nozzle only those with this one
    pub fn hours(&self, printer: &str, nozzle: Option<&str>, since: i64) -> f64 { self.prints.iter().filter(|p| p.printer == printer && p.at >= since && nozzle.is_none_or(|n| p.nozzle == n)).map(Print::hours).sum() }
    /// the reminders whose hours are over, and by how much
    pub fn due(&self) -> Vec<(&Reminder, f64)> { self.reminders.iter().filter(|r| r.hours > 0.0).map(|r| (r, self.hours(&r.printer, None, r.done))).filter(|(r, h)| *h >= r.hours).collect() }

    /// How often each place of the plate was printed on, in squares of 10 mm, the newest prints counting most (less wear of the plate).
    pub fn wear(&self, printer: &str, size: [f32; 2]) -> (usize, usize, Vec<f32>) {
        let (w, h) = ((size[0] / 10.0).ceil().clamp(1.0, 200.0) as usize, (size[1] / 10.0).ceil().clamp(1.0, 200.0) as usize); let mut m = vec![0f32; w * h];
        // a file that was saved was probably printed, also when nobody says so
        let used = |p: &Print| if p.state == State::Unknown { p.done().max(0.5) } else { p.done() };
        for (age, p) in self.prints.iter().rev().filter(|p| p.printer == printer && !p.spots.is_empty() && used(p) > 0.0).take(300).enumerate() {
            let k = 0.98f32.powi(age as i32) * if p.state == State::Unknown { used(p) as f32 } else { 1.0 };
            for [x, y, sx, sy] in &p.spots { let r = |a: f32, b: f32, n: usize| ((a / 10.0).floor().max(0.0) as usize).min(n)..((b / 10.0).ceil().max(0.0) as usize).min(n); for j in r(*y, y + sy, h) { for i in r(*x, x + sx, w) { m[j * w + i] += k } } }
        }
        (w, h, m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spools::Spool;
    const T: i64 = 1_798_700_000;
    fn one(name: &str, grams: f64, spool: Option<&str>) -> Print { Print { name: name.into(), printer: "Creality K1C".into(), nozzle: "0.4".into(), how: "sent".into(), time: 7200.0, cost: Some(1.5), currency: "USD".into(), used: vec![Used { slot: 1, kind: "PLA".into(), color: "#112233".into(), grams, spool: spool.map(Into::into), ..Used::default() }], ..Print::default() } }
    fn stock() -> (Stock, String) { let mut s = Stock::default(); let id = s.add(Spool { brand: "Inland".into(), kind: "PLA".into(), full: 1000.0, left: 1000.0, ..Spool::default() }, 1, 1, 1)[0].clone(); (s, id) }

    #[test]
    fn filament_follows_what_is_said_and_never_twice() {
        let (mut s, spool) = stock(); let mut h = History::default(); let left = |s: &Stock| s.get(&spool).unwrap().left;
        let id = h.start(one("Benchy", 100.0, Some(&spool)), T * 1000, 5, &mut s); assert_eq!(left(&s), 1000.0, "a print that began took nothing yet");
        for (state, part, want) in [(State::Printing, Some(0.3), 1000.0), (State::Good, None, 900.0), (State::Good, None, 900.0), (State::Failed, Some(0.25), 975.0), (State::Stopped, None, 975.0), (State::Unknown, None, 1000.0), (State::Good, None, 900.0)] { h.set_state(&id, state, part, 2, &mut s); assert!((left(&s) - want).abs() < 1e-9, "{state:?}: {}", left(&s)) }
        // it was another spool
        let two = s.copies(&spool, 1, 3, 1)[0].clone(); h.set_spool(&id, 1, Some(&two), 4, &mut s); assert_eq!((left(&s), s.get(&two).unwrap().left), (1000.0, 900.0)); h.set_spool(&id, 1, None, 5, &mut s); assert_eq!(s.get(&two).unwrap().left, 1000.0);
        // more than there was: only what was there goes back
        s.change(&spool, 6, |x| x.left = 40.0); h.set_spool(&id, 1, Some(&spool), 7, &mut s); assert_eq!(left(&s), 0.0); h.set_state(&id, State::Unknown, None, 8, &mut s); assert_eq!(left(&s), 40.0);
        // the spool is gone: nothing happens
        s.delete(&spool, 9); assert!(h.set_state(&id, State::Good, None, 10, &mut s)); assert!(!h.set_state("nobody", State::Good, None, 11, &mut s));
    }
    #[test]
    fn a_part_is_given_up_once_and_takes_nothing_less_off_the_spool() {
        let (mut s, spool) = stock(); let mut h = History::default(); let id = h.start(Print { parts: 8, ..one("Benchy", 80.0, Some(&spool)) }, T * 1000, 5, &mut s); assert_eq!(h.get(&id).unwrap().pieces(), None); assert!(!h.write().contains("skipped"));
        assert!(h.skip(&id, &["Benchy (2)", "Benchy (2)", ""], T + 60, Some(1.7), T * 1000 + 1)); assert!(h.skip(&id, &["Benchy (2)", "Lid"], T + 90, None, T * 1000 + 2)); assert!(!h.skip("nobody", &["x"], T, None, 1));
        let p = h.get(&id).unwrap(); assert_eq!(p.skipped, [Skipped { name: "Benchy (2)".into(), at: T + 60, part: Some(1.0), ..Skipped::default() }, Skipped { name: "Lid".into(), at: T + 90, ..Skipped::default() }]); assert_eq!(p.pieces(), Some((6, 8)));
        h.set_state(&id, State::Good, None, 3, &mut s); assert_eq!(s.get(&spool).unwrap().left, 920.0); assert_eq!(History::read(&h.write()).unwrap(), h);
        // how many there were is not known: then nothing is claimed
        let id = h.start(one("x", 1.0, None), T * 1000 + 5, 5, &mut s); h.skip(&id, &["a"], T, None, 1); assert_eq!(h.get(&id).unwrap().pieces(), None);
    }
    #[test]
    fn a_printer_that_tells_it_twice_makes_one_print() {
        let (mut s, spool) = stock(); let mut h = History::default(); let p = Print { job: "42".into(), state: State::Printing, ..one("a", 10.0, Some(&spool)) }; let a = h.start(p.clone(), T * 1000, 1, &mut s); assert_eq!(h.start(p, T * 1000 + 5, 1, &mut s), a); assert_eq!(h.prints.len(), 1);
    }
    #[test]
    fn what_is_written_is_read_again_also_by_other_versions() {
        let (mut s, spool) = stock(); let mut h = History::default(); let id = h.start(one("Benchy", 100.0, Some(&spool)), T * 1000, 5, &mut s); h.set_state(&id, State::Failed, Some(0.4), 2, &mut s); h.change(&id, 3, |p| { p.reason = "loose".into(); p.spots = vec![[10.0, 20.0, 30.5, 40.0]] });
        h.reminders.push(Reminder { id: "r".into(), printer: "Creality K1C".into(), text: "Clean".into(), hours: 200.0, ..Reminder::default() }); assert_eq!(History::read(&h.write()).unwrap(), h);
        let mut v: Value = serde_json::from_str(&h.write()).unwrap(); v["prints"][0]["mood"] = 1.into(); v["prints"][0]["used"][0]["lot"] = "x".into(); v["prints"][0]["state"] = "paused".into(); let r = History::read(&v.to_string()).unwrap(); assert_eq!(r.prints[0].state, State::Unknown); let w: Value = serde_json::from_str(&r.write()).unwrap(); assert_eq!((&w["prints"][0]["mood"], &w["prints"][0]["used"][0]["lot"]), (&1.into(), &"x".into()));
        let old = r##"{"version":1,"prints":[{"id":"p1","at":1798700000,"tz":-420,"name":"Benchy","plate":1,"printer":"Creality K1C","nozzle":"0.4","how":"file","time":2910,"used":[{"slot":1,"preset":"Generic PLA","kind":"PLA","color":"#26A69A","grams":11.3,"spool":"a1","taken":11.3}],"cost":0.24,"currency":"USD","state":"good","changed":7}],"reminders":[],"nozzles":{"Creality K1C|0.4":5},"deleted":{}}"##;
        let r = History::read(old).unwrap(); assert_eq!((r.prints[0].state, r.prints[0].used[0].taken, r.prints[0].cost), (State::Good, 11.3, Some(0.24))); assert!(History::read("nonsense").is_err());
    }
    #[test]
    fn sums_worked_out_by_hand() {
        let (mut s, _) = stock(); let mut h = History::default();
        // two in December, one of them failed at half; one in November, only saved as a file
        for (at, state, part, how) in [(T, State::Good, None, "sent"), (T - 86_400, State::Failed, Some(0.5), "sent"), (T - 40 * 86_400, State::Unknown, None, "file")] { h.start(Print { at, tz: -420, how: how.into(), ..one("x", 100.0, None) }, T * 1000, 1, &mut s); let id = h.prints.iter().find(|p| p.at == at).unwrap().id.clone(); h.set_state(&id, state, part, 1, &mut s); }
        assert_eq!(h.prints.iter().map(|p| p.at).collect::<Vec<_>>(), [T - 40 * 86_400, T - 86_400, T]);
        assert_eq!(h.sums("month", "USD"), [Sum { name: "2026-12".into(), prints: 2, good: 1, failed: 1, hours: 3.0, grams: 150.0, cost: 2.25 }, Sum { name: "2026-11".into(), prints: 1, ..Sum::default() }]);
        assert_eq!(h.sums("printer", "EUR")[0].cost, 0.0); assert_eq!((h.sums("material", "USD")[0].name.as_str(), h.sums("material", "USD")[0].prints), ("PLA", 3));
        assert_eq!((h.hours("Creality K1C", None, 0), h.hours("Creality K1C", Some("0.6"), 0), h.hours("Creality K1C", Some("0.4"), T)), (3.0, 0.0, 2.0));
        h.reminders.push(Reminder { id: "r".into(), printer: "Creality K1C".into(), text: "Clean".into(), hours: 2.5, ..Reminder::default() }); assert_eq!(h.due().len(), 1); h.reminders[0].done = T - 5; assert_eq!(h.due().len(), 0);
    }
    #[test]
    fn the_worn_places_are_known() {
        let (mut s, _) = stock(); let mut h = History::default(); h.start(Print { spots: vec![[100.0, 100.0, 20.0, 10.0]], ..one("x", 1.0, None) }, T * 1000, 1, &mut s);
        let (w, d, m) = h.wear("Creality K1C", [220.0, 215.0]); assert_eq!((w, d), (22, 22)); assert_eq!(m.iter().filter(|v| **v > 0.0).count(), 2); assert!(m[10 * 22 + 10] > 0.4 && m[10 * 22 + 11] > 0.4); let id = h.prints[0].id.clone(); h.set_state(&id, State::Good, None, 2, &mut s); assert!(h.wear("Creality K1C", [220.0, 215.0]).2[10 * 22 + 10] > 0.9);
        h.start(Print { spots: vec![[-50.0, -50.0, 1e9, 1e9], [f32::NAN, 0.0, 1.0, 1.0]], ..one("y", 1.0, None) }, T * 1000 + 1, 1, &mut s); assert!(h.wear("Creality K1C", [220.0, 215.0]).2.iter().all(|v| *v > 0.0)); assert!(h.wear("other", [0.0, -5.0]).2.iter().all(|v| *v == 0.0));
    }
    #[test]
    fn ten_thousand_prints_stay_quick() {
        let (mut s, spool) = stock(); let mut h = History::default(); let t = std::time::Instant::now();
        for i in 0..10_000i64 { h.start(Print { at: T - (10_000 - i) * 3600, spots: vec![[i as f32 % 200.0, 20.0, 30.0, 30.0]], ..one("Bearing bracket with a longer name", 25.0, Some(&spool)) }, T * 1000 + i, 1, &mut s); } let made = t.elapsed();
        // the best of five: what else the machine does right now is not the matter here
        fn best<T>(mut f: impl FnMut() -> T) -> (T, std::time::Duration) { (0..5).map(|_| { let t = std::time::Instant::now(); let r = f(); (r, t.elapsed()) }).min_by_key(|r| r.1).unwrap() }
        let (text, wrote) = best(|| h.write()); let (r, read) = best(|| History::read(&text).unwrap()); assert_eq!(r.prints.len(), 10_000);
        let ((), sums) = best(|| { for by in ["month", "printer", "material"] { r.sums(by, "USD"); } r.wear("Creality K1C", [350.0, 350.0]); });
        println!("made {made:?}, {} MB written {wrote:?}, read {read:?}, sums {sums:?}", text.len() / 1_000_000); assert!(wrote.as_millis() < 500 && read.as_millis() < 1500 && sums.as_millis() < 300);
    }
}
