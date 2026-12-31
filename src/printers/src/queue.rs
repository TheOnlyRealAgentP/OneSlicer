//! Print files that wait for a printer. Each has a copy of its own in our folder, so the plate may change meanwhile.
//!
//! Nothing here starts by itself, with one exception a person has to switch on first: a start at a set time. That one is only
//! done while the program has been running and the printer connected all the time, and when the printer is just as it was when
//! the person said that the plate is empty.

use crate::error::{Error, Kind, Result};
use crate::facts::{self, Facts};
use crate::journal::write;
use crate::json::{self, Look};
use crate::model::{Filled, Options, State, Status};
use serde_json::{Value, json};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MOST: usize = 100;
/// Bytes of all files together.
const LARGEST: u64 = 4 << 30;
/// So many seconds after its time a print is not started any more.
pub const LATE: i64 = 15 * 60;
/// Nobody prints something and takes it off again in a shorter time than this.
const GAP: Duration = Duration::from_secs(600);

/// How the printer was when the person said that the plate is empty.
#[derive(Clone, Debug, PartialEq)]
struct Watch {
    job: String,
    /// Material and color of each slot that is needed.
    slots: Vec<(String, String, String)>,
    /// Since when the printer is not to be heard.
    gone: Option<Instant>,
}

#[derive(Clone, Debug)]
pub struct Waiting {
    pub id: String,
    pub name: String,
    /// For which printer; none: whoever is free and takes such a file.
    pub printer: Option<String>,
    pub added: i64,
    pub size: u64,
    pub options: Value,
    pub facts: Value,
    /// For the history of prints, passed on as it is.
    pub about: Value,
    /// Which web page it came from; empty for the app itself.
    pub from: String,
    /// When it starts, in seconds since 1970.
    pub at: Option<i64>,
    watch: Option<Watch>,
    /// Why it did not start.
    pub trouble: Value,
    /// It is on its way to the printer: number of the job.
    pub job: Option<u64>,
}

impl Waiting {
    pub fn project(&self) -> bool {
        self.facts.flag("project") == Some(true)
    }

    fn file_name(&self) -> String {
        format!("{}{}", self.id, if self.project() { ".gcode.3mf" } else { ".gcode" })
    }

    pub fn json(&self) -> Value {
        json!({
            "id": self.id, "name": self.name, "printer": self.printer, "added": self.added, "size": self.size, "options": self.options, "facts": self.facts,
            "from": self.from, "at": self.at, "trouble": self.trouble, "job": self.job,
        })
    }

    fn kept(&self) -> Value {
        let mut out = self.json();
        out["about"] = self.about.clone();
        out["job"] = Value::Null;
        out
    }

    fn read(v: &Value) -> Option<Self> {
        let hex = |id: &&str| id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit());
        let mut out = Self {
            id: v.raw("id").filter(hex)?.to_owned(),
            name: v.text("name")?,
            printer: v.raw("printer").map(str::to_owned),
            added: v.int("added").unwrap_or(0),
            size: v.at("size").as_u64().unwrap_or(0),
            options: v.at("options").clone(),
            facts: v.at("facts").clone(),
            about: v.at("about").clone(),
            from: v.text("from").unwrap_or_default(),
            at: None,
            watch: None,
            trouble: v.at("trouble").clone(),
            job: None,
        };
        if v.has("at") {
            // nobody watched the printer while the program was closed
            out.trouble = Error::new(Kind::Canceled)
                .say("It was not started: the program was closed meanwhile.")
                .hint("Look at the plate, then start it or set a new time.")
                .json();
        }
        Some(out)
    }
}

#[derive(Default)]
pub struct Queue {
    folder: Option<PathBuf>,
    list: Vec<Waiting>,
    /// The person allows starts at a set time.
    pub timed: bool,
}

fn missing() -> Error {
    Error::new(Kind::NotFound).say("This print is no longer in the queue.").hint("")
}

fn disk(e: std::io::Error) -> Error {
    match e.kind() {
        std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => {
            Error::new(Kind::Full).say("There is no room on this device for another file.").hint("Remove something from the queue.")
        }
        _ => crate::net::http::unreadable(e),
    }
}

impl Queue {
    /// `folder` is ours alone: files in it that belong to nothing are removed.
    pub fn load(folder: Option<PathBuf>) -> Self {
        let Some(folder) = folder else { return Self::default() };
        let kept = std::fs::read(folder.join("queue.json")).ok().and_then(|text| json::parse(&text).ok()).unwrap_or(Value::Null);
        let mut out = Self {
            list: kept.list("waiting").iter().take(MOST).filter_map(Waiting::read).collect(),
            timed: kept.flag("timed") == Some(true),
            folder: Some(folder.clone()),
        };
        out.list.retain(|w| folder.join(w.file_name()).is_file());
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name != "queue.json" && !out.list.iter().any(|w| w.file_name() == name) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
        out
    }

    fn save(&self) {
        if let Some(folder) = &self.folder {
            let list: Vec<Value> = self.list.iter().map(Waiting::kept).collect();
            let _ = write(&folder.join("queue.json"), &json!({"version": 1, "timed": self.timed, "waiting": list}).to_string());
        }
    }

    pub fn json(&self) -> Value {
        json!({"kept": self.folder.is_some(), "timed": self.timed, "waiting": self.list.iter().map(Waiting::json).collect::<Vec<_>>()})
    }

    pub fn get(&self, id: &str) -> Result<&Waiting> {
        self.list.iter().find(|w| w.id == id).ok_or_else(missing)
    }

    fn at(&mut self, id: &str) -> Result<&mut Waiting> {
        self.list.iter_mut().find(|w| w.id == id).ok_or_else(missing)
    }

    /// One that is not on its way right now.
    fn resting(&mut self, id: &str) -> Result<&mut Waiting> {
        let waiting = self.at(id)?;
        if waiting.job.is_some() {
            return Err(Error::new(Kind::Busy).say("This print is on its way to the printer.").hint(""));
        }
        Ok(waiting)
    }

    pub fn path(&self, id: &str) -> Result<PathBuf> {
        let waiting = self.get(id)?;
        Ok(self.folder.as_ref().ok_or_else(missing)?.join(waiting.file_name()))
    }

    /// Takes a copy of a print file. One entry for each of `printers`, or one for whoever is free.
    pub fn add(&mut self, file: &Path, name: &str, printers: &[String], args: &Value) -> Result<Vec<String>> {
        let folder = self.folder.clone().ok_or_else(|| Error::new(Kind::Unsupported).say("This program keeps no queue."))?;
        let mut source = File::open(file).map_err(crate::net::http::unreadable)?;
        let size = source.metadata().map_err(crate::net::http::unreadable)?.len();
        let options = args.at("options").clone();
        let facts: Facts = facts::read(&mut source, options.int("plate").and_then(|p| u32::try_from(p).ok()))?;
        let count = printers.len().max(1);
        if self.list.len() + count > MOST || self.list.iter().map(|w| w.size).sum::<u64>() + size * count as u64 > LARGEST {
            return Err(Error::new(Kind::Full).say("The queue is full.").hint("Remove something from it first."));
        }
        std::fs::create_dir_all(&folder).map_err(disk)?;
        let mut out = Vec::new();
        for printer in printers.iter().map(Some).chain((printers.is_empty()).then_some(None)) {
            let waiting = Waiting {
                id: crate::net::hex_id::<8>(),
                name: json::clean(name),
                printer: printer.cloned(),
                added: crate::journal::now(),
                size,
                options: options.clone(),
                facts: facts.json(),
                about: args.at("about").clone(),
                from: args.text("from").unwrap_or_default(),
                at: None,
                watch: None,
                trouble: Value::Null,
                job: None,
            };
            let path = folder.join(waiting.file_name());
            if let Err(e) = std::fs::copy(file, &path) {
                let _ = std::fs::remove_file(&path);
                self.save();
                return Err(disk(e));
            }
            out.push(waiting.id.clone());
            self.list.push(waiting);
        }
        self.save();
        Ok(out)
    }

    /// `to` counts from 0 in the whole list.
    pub fn move_to(&mut self, id: &str, to: usize) -> Result<()> {
        let from = self.list.iter().position(|w| w.id == id).ok_or_else(missing)?;
        let waiting = self.list.remove(from);
        self.list.insert(to.min(self.list.len()), waiting);
        self.save();
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> Result<()> {
        self.resting(id)?;
        self.drop_file(id);
        Ok(())
    }

    fn drop_file(&mut self, id: &str) {
        if let Ok(path) = self.path(id) {
            let _ = std::fs::remove_file(path);
        }
        self.list.retain(|w| w.id != id);
        self.save();
    }

    /// Another printer, other slots. A set time is taken back with it: it was meant for the choice before.
    pub fn change(&mut self, id: &str, printer: Option<&str>, options: Option<&Value>) -> Result<()> {
        let waiting = self.resting(id)?;
        if let Some(printer) = printer {
            waiting.printer = (!printer.is_empty()).then(|| printer.to_owned());
        }
        if let Some(options) = options {
            waiting.options = options.clone();
        }
        (waiting.at, waiting.watch, waiting.trouble) = (None, None, Value::Null);
        self.save();
        Ok(())
    }

    /// The person has taken this printer away: its prints wait for another one.
    pub fn without(&mut self, printer: &str) -> bool {
        let mut changed = false;
        for waiting in self.list.iter_mut().filter(|w| w.job.is_none() && w.printer.as_deref() == Some(printer)) {
            (waiting.printer, waiting.at, waiting.watch) = (None, None, None);
            changed = true;
        }
        if changed {
            self.save();
        }
        changed
    }

    /// Off: all times are taken back.
    pub fn allow_times(&mut self, yes: bool) {
        self.timed = yes;
        if !yes {
            self.list.iter_mut().for_each(|w| (w.at, w.watch) = (None, None));
        }
        self.save();
    }

    /// `None` takes the time back. The person has said that the plate of this printer is empty and stays so.
    pub fn set_time(&mut self, id: &str, at: Option<i64>, now: i64, status: Option<&Status>) -> Result<()> {
        let allowed = self.timed;
        let printer = self.resting(id)?.printer.clone();
        let Some(at) = at else {
            let waiting = self.resting(id)?;
            (waiting.at, waiting.watch, waiting.trouble) = (None, None, Value::Null);
            self.save();
            return Ok(());
        };
        if !allowed {
            return Err(Error::new(Kind::Unsupported)
                .say("Starts at a set time are switched off.")
                .hint("Switch them on in the queue first."));
        }
        if at <= now || at > now + 7 * 86_400 {
            return Err(Error::new(Kind::Argument).say("This time does not work.").hint("Choose one within the next seven days."));
        }
        let Some(printer) = printer else {
            return Err(Error::new(Kind::Argument).say("Choose a printer for this print first.").hint(""));
        };
        if self.list.iter().any(|w| w.id != id && w.at.is_some() && w.printer.as_ref() == Some(&printer)) {
            return Err(Error::new(Kind::Busy)
                .say("Another print starts on this printer at a set time already.")
                .hint("The plate has to be emptied between two prints, so there can only be one."));
        }
        let status = status.ok_or_else(|| Error::new(Kind::Unreachable))?;
        if !status.state.is_free() || status.state == State::Unknown {
            return Err(Error::new(Kind::Busy)
                .say("The printer is not free right now.")
                .hint("Its plate has to be empty when you set the time."));
        }
        let waiting = self.resting(id)?;
        waiting.watch = Some(Watch { job: job_of(status), slots: slots_of(&waiting.options, status), gone: None });
        (waiting.at, waiting.trouble) = (Some(at), Value::Null);
        self.save();
        Ok(())
    }

    /// Follows what the printers do between the promise and the time. True if something has changed.
    pub fn follow(&mut self, printer: &str, status: Option<&Status>, clock: Instant) -> bool {
        let mut changed = false;
        for waiting in self.list.iter_mut().filter(|w| w.at.is_some() && w.job.is_none() && w.printer.as_deref() == Some(printer)) {
            let Some(watch) = &mut waiting.watch else { continue };
            let why = match status {
                None => {
                    watch.gone.get_or_insert(clock);
                    None
                }
                Some(status) => {
                    let away = watch.gone.take().is_some_and(|since| clock.duration_since(since) > GAP);
                    changed_since(watch, &waiting.options, status, away)
                }
            };
            if let Some(why) = why {
                (waiting.at, waiting.watch, waiting.trouble) = (None, None, why.json());
                changed = true;
            }
        }
        if changed {
            self.save();
        }
        changed
    }

    /// The prints whose time has come, and what became too late (true: something changed there).
    pub fn due(&mut self, now: i64) -> (Vec<String>, bool) {
        let mut late = false;
        for waiting in self.list.iter_mut().filter(|w| w.job.is_none() && w.at.is_some_and(|at| now > at + LATE)) {
            (waiting.at, waiting.watch) = (None, None);
            waiting.trouble = Error::new(Kind::Unreachable)
                .say("It was not started: the printer could not be reached at the set time.")
                .hint("Look at the plate, then start it or set a new time.")
                .json();
            late = true;
        }
        if late {
            self.save();
        }
        (self.list.iter().filter(|w| w.job.is_none() && w.at.is_some_and(|at| at <= now)).map(|w| w.id.clone()).collect(), late)
    }

    /// The next time something has to be started.
    pub fn next_time(&self) -> Option<i64> {
        self.list.iter().filter(|w| w.job.is_none()).filter_map(|w| w.at).min()
    }

    pub fn sending(&mut self, id: &str, job: u64) -> Result<()> {
        let waiting = self.resting(id)?;
        (waiting.job, waiting.trouble) = (Some(job), Value::Null);
        Ok(())
    }

    /// What became of a start: gone when it prints, else it waits on, with the reason.
    pub fn ended(&mut self, id: &str, trouble: Option<Value>) {
        match trouble {
            None => self.drop_file(id),
            Some(trouble) => {
                if let Ok(waiting) = self.at(id) {
                    (waiting.job, waiting.at, waiting.watch, waiting.trouble) = (None, None, None, trouble);
                }
                self.save();
            }
        }
    }

    /// What this printer could print next.
    pub fn next_for(&self, printer: &str, project: bool) -> Option<&Waiting> {
        self.list
            .iter()
            .find(|w| w.job.is_none() && w.at.is_none() && w.project() == project && w.printer.as_deref().is_none_or(|p| p == printer))
    }
}

fn job_of(status: &Status) -> String {
    status.job.as_ref().map(|job| job.file.clone()).unwrap_or_default()
}

/// What is in the slots the print needs.
fn slots_of(options: &Value, status: &Status) -> Vec<(String, String, String)> {
    let wanted = Options::read(options).filaments.into_iter().filter_map(|f| f.slot);
    wanted
        .map(|id| {
            let slot = status.slots.iter().find(|s| s.id == id && s.filled != Filled::Empty);
            (id, slot.map(|s| s.material.clone()).unwrap_or_default(), slot.and_then(|s| s.colors.first().cloned()).unwrap_or_default())
        })
        .collect()
}

/// Why the promise "the plate is empty" does not hold any more.
fn changed_since(watch: &Watch, options: &Value, status: &Status, away: bool) -> Option<Error> {
    let error = |text: &'static str| Some(Error::new(Kind::Canceled).say(text).hint("Look at the plate, then start it or set a new time."));
    let job = job_of(status);
    if status.state.has_job() || (!job.is_empty() && job != watch.job) {
        return error("It will not start by itself: something else was printed meanwhile.");
    }
    if away {
        return error("It will not start by itself: the printer was away for a while, so something may have been printed.");
    }
    // a printer that has just come back may not know its slots yet
    if !status.slots.is_empty() && slots_of(options, status) != watch.slots {
        return error("It will not start by itself: the filament in the printer has changed.");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Job, Slot};

    struct Folder(PathBuf);
    impl Folder {
        fn new() -> Self {
            let folder = std::env::temp_dir().join(format!("queue-{}", crate::net::hex_id::<4>()));
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("made.gcode"), "; printer_model = X\nG28\n").unwrap();
            Self(folder)
        }
        fn queue(&self) -> Queue {
            Queue::load(Some(self.0.join("own")))
        }
        fn files(&self) -> usize {
            std::fs::read_dir(self.0.join("own")).map_or(0, |d| d.flatten().filter(|e| e.file_name() != "queue.json").count())
        }
        fn add(&self, queue: &mut Queue, name: &str, printers: &[&str]) -> Vec<String> {
            let printers: Vec<String> = printers.iter().map(|p| (*p).to_owned()).collect();
            let args = json!({"options": {"filaments": [{"material": "PLA", "slot": "1-0"}]}, "about": {"cost": 1.5}});
            queue.add(&self.0.join("made.gcode"), name, &printers, &args).unwrap()
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn names(queue: &Queue) -> Vec<String> {
        queue.list.iter().map(|w| w.name.clone()).collect()
    }

    fn idle(material: &str) -> Status {
        let slot =
            Slot { id: "1-0".into(), filled: Filled::Loaded, material: material.into(), colors: vec!["#FF0000".into()], ..Slot::default() };
        Status { state: State::Finished, job: Some(Job::of("old.gcode")), slots: vec![slot], ..Status::default() }
    }

    #[test]
    fn an_order_that_can_be_changed_and_stays() {
        let folder = Folder::new();
        let mut queue = folder.queue();
        for name in ["one", "two", "three"] {
            folder.add(&mut queue, name, &[]);
        }
        let two = folder.add(&mut queue, "both", &["a", "b"]);
        assert_eq!((queue.list.len(), folder.files(), two.len()), (5, 5, 2));
        let three = queue.list[2].id.clone();
        queue.move_to(&three, 0).unwrap();
        queue.move_to(&two[1], 99).unwrap();
        assert_eq!(names(&queue), ["three", "one", "two", "both", "both"]);
        // the plate it was made from is gone; a new start of the program finds everything
        std::fs::remove_file(folder.0.join("made.gcode")).unwrap();
        std::fs::write(folder.0.join("own/left.gcode"), "x").unwrap();
        let mut queue = folder.queue();
        assert_eq!((names(&queue), folder.files()), (vec!["three".into(), "one".into(), "two".into(), "both".into(), "both".into()], 5));
        assert_eq!((queue.list[0].about.num("cost"), queue.list[0].facts.raw("model")), (Some(1.5), Some("X")));
        assert_eq!(queue.next_for("a", false).unwrap().name, "three");
        assert!(queue.next_for("a", true).is_none(), "another sort of file");
        queue.remove(&three).unwrap();
        assert_eq!((queue.remove(&three).unwrap_err().kind, folder.files()), (Kind::NotFound, 4));
        queue.change(&queue.list[0].id.clone(), Some("b"), None).unwrap();
        assert_eq!((queue.next_for("a", false).unwrap().name.as_str(), queue.next_for("b", false).unwrap().name.as_str()), ("two", "one"));
        // on its way: it can't be taken away, and nobody else gets it
        let one = queue.list[0].id.clone();
        queue.sending(&one, 7).unwrap();
        assert_eq!((queue.remove(&one).unwrap_err().kind, queue.sending(&one, 8).unwrap_err().kind), (Kind::Busy, Kind::Busy));
        assert_eq!(queue.next_for("b", false).unwrap().name, "two");
        queue.ended(&one, Some(json!({"text": "no"})));
        assert_eq!(queue.next_for("b", false).unwrap().trouble["text"], "no");
        queue.sending(&one, 9).unwrap();
        queue.ended(&one, None);
        assert_eq!((names(&queue), folder.files()), (vec!["two".to_owned(), "both".into(), "both".into()], 3));
    }

    #[test]
    fn a_time_only_with_everything_as_it_was() {
        let folder = Folder::new();
        let mut queue = folder.queue();
        let (now, clock) = (1_000_000, Instant::now());
        let one = folder.add(&mut queue, "one", &["a"])[0].clone();
        let kind = |r: Result<()>| r.unwrap_err().kind;
        assert_eq!(
            kind(queue.set_time(&one, Some(now + 60), now, Some(&idle("PLA")))),
            Kind::Unsupported,
            "off until somebody switches it on"
        );
        queue.allow_times(true);
        assert_eq!(kind(queue.set_time(&one, Some(now - 1), now, Some(&idle("PLA")))), Kind::Argument);
        assert_eq!(kind(queue.set_time(&one, Some(now + 60), now, None)), Kind::Unreachable);
        assert_eq!(kind(queue.set_time(&one, Some(now + 60), now, Some(&Status { state: State::Printing, ..idle("PLA") }))), Kind::Busy);
        let free = folder.add(&mut queue, "free", &[])[0].clone();
        assert_eq!(kind(queue.set_time(&free, Some(now + 60), now, Some(&idle("PLA")))), Kind::Argument, "which printer?");
        let set = |queue: &mut Queue| queue.set_time(&one, Some(now + 60), now, Some(&idle("PLA"))).unwrap();
        set(&mut queue);
        let two = folder.add(&mut queue, "two", &["a"])[0].clone();
        assert_eq!(kind(queue.set_time(&two, Some(now + 9000), now, Some(&idle("PLA")))), Kind::Busy, "one plate, one print");
        assert_eq!(
            (queue.next_time(), queue.due(now), queue.next_for("a", false).unwrap().name.as_str()),
            (Some(now + 60), (vec![], false), "free")
        );
        // nothing happens on the printer, also when it is away for a moment
        assert!(!queue.follow("a", Some(&idle("PLA")), clock) && !queue.follow("a", None, clock));
        assert!(!queue.follow("a", Some(&idle("PLA")), clock + Duration::from_secs(60)));
        assert!(!queue.follow("a", Some(&Status { state: State::Idle, job: None, ..idle("PLA") }), clock), "it forgot the old print");
        assert_eq!(queue.due(now + 61), (vec![one.clone()], false));
        // everything that could mean that the plate is not empty takes the time back
        let printing = Status { state: State::Printing, ..idle("PLA") };
        let other = Status { job: Some(Job::of("new.gcode")), ..idle("PLA") };
        for (status, word) in [(printing, "something else"), (other, "something else"), (idle("PETG"), "filament")] {
            set(&mut queue);
            assert!(queue.follow("a", Some(&status), clock));
            assert!(queue.get(&one).unwrap().trouble.raw("text").unwrap().contains(word) && queue.next_time().is_none());
        }
        set(&mut queue);
        queue.follow("a", None, clock);
        queue.follow("a", None, clock + Duration::from_secs(300));
        assert!(queue.follow("a", Some(&idle("PLA")), clock + Duration::from_secs(700)), "away for too long");
        // too late, and a new start of the program
        set(&mut queue);
        assert_eq!(queue.due(now + 60 + LATE + 1), (vec![], true));
        set(&mut queue);
        let mut queue = folder.queue();
        assert!(queue.timed && queue.next_time().is_none() && queue.get(&one).unwrap().trouble.raw("text").unwrap().contains("closed"));
        queue.set_time(&one, Some(now + 60), now, Some(&idle("PLA"))).unwrap();
        queue.allow_times(false);
        assert!(queue.next_time().is_none());
    }
}
