//! Every print that starts from here is written down first of all, whoever sent it and whether anybody looks: the app takes it
//! from this list into its history, and says when it has it.
//!
//! Small and short-lived: an entry goes as soon as the print is over and the app has it, at the latest after [`KEEP`], and
//! there are never more than [`MOST`]. No address, no code and no key is in it.

use crate::json::{self, Look};
use crate::model::{State, Status, short_name};
use serde_json::{Value, json};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Seconds: a month.
const KEEP: i64 = 31 * 86_400;
const MOST: usize = 200;
/// A printer that still tells of the print before this one is believed after so many seconds.
const DOUBT: i64 = 45;

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| i64::try_from(t.as_secs()).unwrap_or(0))
}

/// Writes a small file so that either the old or the new one is there, wherever the power goes.
pub fn write(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".new");
    let fresh = path.with_file_name(name);
    let mut file = File::create(&fresh)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&fresh, path)
}

/// Is the printer printing the file it got from here?
pub fn same_file(ours: &str, file: &str, name: &str) -> bool {
    let ours = short_name(ours).to_lowercase();
    !ours.is_empty() && [file, name].iter().any(|theirs| short_name(theirs).to_lowercase() == ours)
}

/// One print.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// 32 random hex digits: the same print everywhere.
    pub mark: String,
    /// Seconds since 1970.
    pub at: i64,
    /// The app's name for the printer, and what the printer calls itself.
    pub printer: String,
    pub model: String,
    /// As the person knows it, and as the printer does.
    pub name: String,
    pub file: String,
    /// `sent`, `queue`, `station`
    pub how: String,
    /// Who wanted it, in the words of the station; empty: this app.
    pub from: String,
    pub facts: Value,
    /// Whatever the sender wants to have written down with it.
    pub about: Value,
    /// `moonraker` when the printer reports by itself what it used to a Spoolman; then nobody else may.
    pub reported_by: Option<String>,
    /// `printing`, then `good`, `failed`, `stopped`, `unknown`
    pub state: String,
    /// How far it was, 0 to 1.
    pub part: Option<f64>,
    /// Parts that were left out: name, when, how far the print was.
    pub skipped: Vec<(String, i64, Option<f64>)>,
    /// The printer was seen printing it.
    seen: bool,
    /// Counts the changes, and the last one the app has.
    pub change: u64,
    told: u64,
}

impl Entry {
    pub fn new(printer: &str, model: &str, name: &str, file: &str, how: &str, facts: Value, about: Value) -> Self {
        Self {
            mark: crate::net::hex_id::<16>(),
            at: now(),
            printer: printer.to_owned(),
            model: model.to_owned(),
            name: name.to_owned(),
            file: file.to_owned(),
            how: how.to_owned(),
            from: String::new(),
            facts,
            about,
            reported_by: None,
            state: "printing".into(),
            part: None,
            skipped: Vec::new(),
            seen: false,
            change: 1,
            told: 0,
        }
    }

    fn over(&self) -> bool {
        self.state != "printing"
    }

    /// For the app: everything it needs to write the print down, or to change what it has.
    pub fn json(&self) -> Value {
        let skipped: Vec<Value> = self.skipped.iter().map(|(name, at, part)| json!({"name": name, "at": at, "part": part})).collect();
        json!({
            "mark": self.mark, "at": self.at, "printer": self.printer, "model": self.model, "name": self.name, "file": self.file, "how": self.how, "from": self.from,
            "facts": self.facts, "about": self.about, "reported_by": self.reported_by, "state": self.state, "part": self.part, "skipped": skipped, "change": self.change,
        })
    }

    fn kept(&self) -> Value {
        let mut out = self.json();
        (out["seen"], out["told"]) = (json!(self.seen), json!(self.told));
        out
    }

    fn read(v: &Value) -> Option<Self> {
        let text = |key: &str| v.raw(key).unwrap_or_default().to_owned();
        let skipped = v.list("skipped").iter().map(|s| (s.text("name").unwrap_or_default(), s.int("at").unwrap_or(0), s.num("part")));
        Some(Self {
            mark: Some(text("mark")).filter(|m| m.len() == 32)?,
            at: v.int("at")?,
            printer: text("printer"),
            model: text("model"),
            name: text("name"),
            file: text("file"),
            how: text("how"),
            from: text("from"),
            facts: v.at("facts").clone(),
            about: v.at("about").clone(),
            reported_by: v.text("reported_by"),
            state: text("state"),
            part: v.num("part"),
            skipped: skipped.collect(),
            seen: v.flag("seen") == Some(true),
            change: v.at("change").as_u64().unwrap_or(1),
            told: v.at("told").as_u64().unwrap_or(0),
        })
    }
}

/// All prints the app has not taken over yet, and those that are still running.
#[derive(Default)]
pub struct Journal {
    path: Option<PathBuf>,
    entries: Vec<Entry>,
}

impl Journal {
    pub fn load(path: Option<PathBuf>) -> Self {
        let text = path.as_ref().and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
        let kept = json::parse(&text).unwrap_or(Value::Null);
        let mut out = Self { path, entries: kept.list("prints").iter().filter_map(Entry::read).collect() };
        out.tidy();
        out
    }

    fn tidy(&mut self) {
        let oldest = now() - KEEP;
        self.entries.retain(|e| e.at > oldest && !(e.over() && e.told >= e.change));
        let surplus = self.entries.len().saturating_sub(MOST);
        self.entries.drain(..surplus);
    }

    fn save(&mut self) {
        self.tidy();
        if let Some(path) = &self.path {
            let list: Vec<Value> = self.entries.iter().map(Entry::kept).collect();
            // a full disk must not stop a print; the entry is still told to the app
            let _ = write(path, &json!({"version": 1, "prints": list}).to_string());
        }
    }

    pub fn start(&mut self, entry: Entry) -> Value {
        // what ran before on this printer is over, whatever became of it
        for old in self.entries.iter_mut().filter(|e| e.printer == entry.printer && !e.over()) {
            old.state = "unknown".into();
            old.change += 1;
        }
        let out = entry.json();
        self.entries.push(entry);
        self.save();
        out
    }

    /// Everything the app does not have yet.
    pub fn news(&self) -> Value {
        self.entries.iter().filter(|e| e.told < e.change).map(Entry::json).collect()
    }

    /// The app has written it down as it was after `change`.
    pub fn told(&mut self, mark: &str, change: u64) -> bool {
        let Some(entry) = self.entries.iter_mut().find(|e| e.mark == mark) else { return false };
        entry.told = entry.told.max(change.min(entry.change));
        self.save();
        true
    }

    pub fn skipped(&mut self, printer: &str, names: &[String]) -> Option<Value> {
        let entry = self.entries.iter_mut().rev().find(|e| e.printer == printer && !e.over())?;
        for name in names {
            if !entry.skipped.iter().any(|(known, ..)| known == name) {
                entry.skipped.push((name.clone(), now(), entry.part));
            }
        }
        entry.change += 1;
        let out = entry.json();
        self.save();
        Some(out)
    }

    /// Follows what a printer reports. Something to tell comes back when a print has ended.
    pub fn follow(&mut self, printer: &str, status: &Status) -> Option<Value> {
        self.follow_at(printer, status, now())
    }

    fn follow_at(&mut self, printer: &str, status: &Status, now: i64) -> Option<Value> {
        let entry = self.entries.iter_mut().rev().find(|e| e.printer == printer && !e.over())?;
        let ours =
            status.job.as_ref().map(|job| same_file(&entry.file, &job.file, &job.name) || same_file(&entry.name, &job.file, &job.name));
        let part = status.job.as_ref().and_then(|job| job.percent).map(|p| (p / 100.0).clamp(0.0, 1.0));
        // right after the start a printer may still tell of the print before
        let sure = entry.seen || now - entry.at > DOUBT;
        // a printer that forgets at once what it has just finished was at the end when it was last heard of
        let last = if entry.part.is_some_and(|p| p >= 0.985) { "good" } else { "unknown" };
        let end = match status.state {
            state if state.has_job() => match ours {
                Some(true) => {
                    let first = !entry.seen;
                    entry.seen = true;
                    // written now and then only: after a loss of power it is about right
                    let moved = part.unwrap_or(0.0) - entry.part.unwrap_or(0.0);
                    entry.part = part.or(entry.part);
                    if first || moved.abs() >= 0.05 {
                        self.save();
                    }
                    return None;
                }
                // somebody started something else
                Some(false) if sure => last,
                _ => return None,
            },
            State::Finished if ours != Some(false) && sure => "good",
            State::Stopped if ours != Some(false) && sure => "stopped",
            State::Failed if ours != Some(false) && sure => "failed",
            State::Finished | State::Stopped | State::Failed | State::Idle if sure => last,
            _ => return None,
        };
        entry.state = end.into();
        if end == "good" {
            entry.part = None;
        }
        entry.change += 1;
        let out = entry.json();
        self.save();
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Job;

    fn entry(name: &str) -> Entry {
        Entry::new("p1", "K2 Plus", name, &format!("{name}.gcode"), "sent", json!({"seconds": 60}), Value::Null)
    }

    fn status(state: State, file: &str, percent: f64) -> Status {
        let job = (!file.is_empty()).then(|| Job { percent: Some(percent), ..Job::of(file) });
        Status { state, job, ..Status::default() }
    }

    fn ends(steps: &[(State, &str, f64)], age: i64) -> (String, Option<f64>) {
        let mut journal = Journal::default();
        let start = entry("Hook");
        let at = start.at;
        journal.start(start);
        for (state, file, percent) in steps {
            journal.follow_at("p1", &status(*state, file, *percent), at + age);
            journal.follow_at("p2", &status(State::Failed, file, 0.0), at + age);
        }
        (journal.entries[0].state.clone(), journal.entries[0].part)
    }

    #[test]
    fn how_a_print_ends() {
        use State::*;
        let run = ("/a/Hook.gcode", 40.0);
        assert_eq!(ends(&[(Printing, run.0, 40.0)], 1), ("printing".into(), Some(0.4)));
        assert_eq!(ends(&[(Printing, run.0, 40.0), (Finished, run.0, 100.0)], 1), ("good".into(), None));
        assert_eq!(ends(&[(Printing, run.0, 40.0), (Stopping, run.0, 41.0), (Stopped, run.0, 0.0)], 1), ("stopped".into(), Some(0.41)));
        assert_eq!(ends(&[(Printing, run.0, 40.0), (Failed, "", 0.0)], 1), ("failed".into(), Some(0.4)));
        // the printer forgets it at once: near the end it was finished, in the middle nobody knows
        assert_eq!(ends(&[(Printing, run.0, 99.0), (Idle, "", 0.0)], 1).0, "good");
        assert_eq!(ends(&[(Printing, run.0, 50.0), (Idle, "", 0.0)], 1), ("unknown".into(), Some(0.5)));
        // right after the start the last print is still shown
        assert_eq!(ends(&[(Finished, "old.gcode", 100.0), (Finished, run.0, 100.0), (Idle, "", 0.0)], 1).0, "printing");
        // nobody was connected while it printed; now it is there as finished, or something else is
        assert_eq!(ends(&[(Finished, run.0, 100.0)], 4000).0, "good");
        assert_eq!(ends(&[(Printing, "other.gcode", 5.0)], 4000).0, "unknown");
        assert_eq!(ends(&[(Offline, "", 0.0), (Busy, "", 0.0), (Unknown, "", 0.0)], 4000).0, "printing");
    }

    #[test]
    fn kept_until_the_app_has_it() {
        let folder = std::env::temp_dir().join(format!("journal-{}", crate::net::hex_id::<4>()));
        let path = folder.join("journal.json");
        let mut journal = Journal::load(Some(path.clone()));
        let told = journal.start(entry("Hook"));
        let (mark, change) = (told.raw("mark").unwrap().to_owned(), told.at("change").as_u64().unwrap());
        assert_eq!(mark.len(), 32);
        // the app is ended before it could write it down
        let mut journal = Journal::load(Some(path.clone()));
        assert_eq!(journal.news()[0], told);
        assert!(journal.told(&mark, change) && !journal.told("x", 1));
        assert_eq!(journal.news(), json!([]));
        journal.follow("p1", &status(State::Printing, "Hook.gcode", 30.0));
        let after = journal.skipped("p1", &["Clip (2)".into(), "Clip (2)".into()]).unwrap();
        assert_eq!(
            (&after["skipped"][0]["name"], &after["skipped"][0]["part"], after["skipped"].as_array().unwrap().len()),
            (&json!("Clip (2)"), &json!(0.3), 1)
        );
        // an old answer does not hide what happened since
        assert!(journal.told(&mark, change));
        assert_eq!(journal.news().as_array().unwrap().len(), 1);
        let end = journal.follow("p1", &status(State::Finished, "Hook.gcode", 100.0)).unwrap();
        assert_eq!((end["state"].as_str(), &end["mark"]), (Some("good"), &json!(mark)));
        let mut journal = Journal::load(Some(path.clone()));
        assert_eq!(journal.news()[0]["skipped"][0]["name"], "Clip (2)");
        journal.told(&mark, end.at("change").as_u64().unwrap());
        assert!(Journal::load(Some(path.clone())).entries.is_empty(), "over and written down: gone");
        // never more than so many, and none for ever
        let mut many = Journal::load(Some(path.clone()));
        for i in 0..MOST + 5 {
            many.start(Entry { printer: format!("p{i}"), ..entry("x") });
        }
        many.entries[7].at = now() - KEEP - 1;
        many.save();
        assert_eq!(many.entries.len(), MOST - 1);
        std::fs::write(&path, "{ broken").unwrap();
        assert!(Journal::load(Some(path)).entries.is_empty());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn names_of_files() {
        assert!(same_file("My_box.gcode", "/mnt/x/my_box.gcode", ""));
        assert!(same_file("box.gcode.3mf", "plate_1.gcode", "box"));
        assert!(!same_file("box.gcode", "box2.gcode", "") && !same_file("", "", ""));
    }
}
