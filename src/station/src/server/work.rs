//! A file on its way: from the page into a folder of our own, looked at, perhaps asked about, sent to the printer, gone.

use super::{Ask, Inner, MOST_GREETING, MOST_JOBS, REMEMBER, check, lock, trouble, wrong};
use crate::crypt::{Id, hex, random};
use crate::wire::*;
use serde_json::{Value, json};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// How long somebody has for the tap on the station.
const TAP: Duration = Duration::from_secs(300);
const LOOK: Duration = Duration::from_millis(300);
/// The page hears of its file this often.
const TOLD: u64 = 512 << 10;
const ENDING: &str = "part";
const MOST_ASKED: usize = 100;

pub struct Work {
    pub job: Job,
    pub who: Id,
    pub printer_name: String,
    order: Order,
    stop: Arc<AtomicBool>,
    line: Sender<Heard>,
    ended: Option<Instant>,
}

/// What the thread of a job waits for.
enum Heard {
    /// somebody tapped on the station
    Tap(bool),
    /// the hub says something about a file on its way to this printer
    Hub(Value),
}

impl Work {
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
    fn open(&self) -> bool {
        self.ended.is_none()
    }
}

/// A file that disappears together with its owner.
struct Passing(PathBuf);
impl Drop for Passing {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub struct Upload {
    pub job: u64,
    path: Passing,
    file: File,
    size: u64,
    got: u64,
    told: u64,
    line: Receiver<Heard>,
    stop: Arc<AtomicBool>,
}

impl Upload {
    pub fn is_whole(&self) -> bool {
        self.got == self.size
    }
}

/// How to print, in the words of the hub.
fn options(order: &Order) -> Value {
    let mut out = json!({"filaments": order.filaments});
    for (key, value) in [("level_bed", json!(order.level_bed)), ("timelapse", json!(order.timelapse)), ("plate", json!(order.plate))] {
        if !value.is_null() {
            out[key] = value;
        }
    }
    if let Some(spool) = order.spool {
        // null counts: from no spool of Spoolman
        out["spool"] = json!(spool.number);
    }
    out
}

/// Files of an earlier run that ended in the middle.
pub fn empty(folder: &Path) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == ENDING) && path.is_file() {
            let _ = fs::remove_file(path);
        }
    }
}

fn new_file(folder: &Path) -> std::io::Result<(Passing, File)> {
    fs::create_dir_all(folder)?;
    let path = folder.join(format!("{}.{ENDING}", hex(&random::<16>())));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let file = options.open(&path)?;
    Ok((Passing(path), file))
}

/// `file` is what the printer called the file when it got it, `job` what it prints now.
pub fn same_file(file: &str, job: &Value) -> bool {
    let last = |text: &str| text.rsplit('/').next().unwrap_or_default().to_owned();
    let stem = |text: &str| {
        let name = last(text).to_lowercase();
        [".gcode.3mf", ".gcode", ".3mf"].iter().find_map(|e| name.strip_suffix(e)).unwrap_or(&name).to_owned()
    };
    let ours = stem(file);
    !ours.is_empty() && ["file", "name"].iter().filter_map(|k| job[*k].as_str()).any(|t| stem(t) == ours)
}

fn no_room(e: &std::io::Error) -> Trouble {
    match e.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded | ErrorKind::FileTooLarge => {
            Trouble::new("full", "The station has no room for this file.", "Delete something on that device, then try again.")
        }
        kind => Trouble::new("internal", "The station could not keep the file.", kind.to_string()),
    }
}

impl Inner {
    pub fn take_order(&self, who: Id, order: Order) -> Result<(Upload, Job), Trouble> {
        let printer = self.list(who).into_iter().find(|p| p.id == order.printer);
        let printer =
            printer.ok_or_else(|| Trouble::new("not_found", "The station does not know this printer.", "Load the page again."))?;
        // one that waits may be for a printer that is busy or off right now
        if !order.later {
            ready(&printer, order.start)?;
        }
        if order.size == 0 {
            return Err(Trouble::new("file", "The print file is empty.", "Slice the plate again."));
        }
        if order.size > self.config.largest {
            return Err(Trouble::new(
                "too_large",
                "The print file is too large for the station.",
                format!("It takes up to {} MB.", self.config.largest >> 20),
            ));
        }
        let ending = if printer.takes == Takes::Project { ".gcode.3mf" } else { ".gcode" };
        let name = tidy(&order.name.replace(['/', '\\'], "_"), 120);
        let name =
            [".gcode.3mf", ".gcode", ".3mf"].iter().find_map(|e| name.strip_suffix(e)).unwrap_or(&name).trim_matches(['.', ' ']).to_owned();
        let name = format!("{}{ending}", if name.is_empty() { "print" } else { &name });
        let (path, file) = new_file(&self.config.folder).map_err(|e| no_room(&e))?;
        let (line, ear) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let mut state = lock(&self.state);
        state.jobs.retain(|_, w| w.ended.is_none_or(|t| t.elapsed() < REMEMBER));
        let open = state.jobs.values().filter(|w| w.open());
        if !order.later && open.clone().any(|w| w.job.printer == printer.id && !w.order.later) {
            return Err(Trouble::new("busy", "Another file is on its way to this printer.", "Wait until it is there."));
        }
        if open.count() >= MOST_JOBS {
            return Err(Trouble::new("busy", "The station has enough to do.", "Try again in a minute."));
        }
        let number = state.next_job;
        state.next_job += 1;
        let job = Job { job: number, printer: printer.id, name, stage: Stage::Taking, percent: None, trouble: None };
        let size = order.size;
        state.jobs.insert(number, Work { job: job.clone(), who, printer_name: printer.name, order, stop: stop.clone(), line, ended: None });
        drop(state);
        self.changed();
        Ok((Upload { job: number, path, file, size, got: 0, told: 0, line: ear, stop }, job))
    }

    /// `Some(n)`: tell the page that so much has arrived.
    pub fn piece(&self, upload: &mut Upload, bytes: &[u8]) -> Option<u64> {
        if upload.stop.load(Ordering::Relaxed) {
            self.finish(upload.job, Stage::Canceled, None);
            return None;
        }
        if upload.got + bytes.len() as u64 > upload.size {
            self.finish(
                upload.job,
                Stage::Failed,
                Some(Trouble::new("file", "The file is longer than announced.", "Slice again, then print.")),
            );
            return None;
        }
        if let Err(e) = upload.file.write_all(bytes) {
            self.finish(upload.job, Stage::Failed, Some(no_room(&e)));
            return None;
        }
        upload.got += bytes.len() as u64;
        let tell = upload.is_whole() || upload.got - upload.told >= TOLD;
        tell.then(|| {
            upload.told = upload.got;
            upload.got
        })
    }

    /// The whole file is here: the rest happens without the page.
    pub fn work(self: &Arc<Self>, upload: Upload) {
        let (inner, job) = (self.clone(), upload.job);
        let started = std::thread::Builder::new().name("station-job".into()).spawn(move || {
            let Upload { path, file, line, stop, .. } = upload;
            drop(file);
            let end = inner.carry(job, &path.0, &line, &stop);
            // gone before anybody hears that it is done
            drop(path);
            match end {
                Ok(stage) => inner.finish(job, stage, None),
                Err(trouble) => inner.finish(job, Stage::Failed, Some(trouble)),
            }
        });
        if started.is_err() {
            self.finish(job, Stage::Failed, Some(Trouble::new("internal", "The station has too much to do.", "Try again in a minute.")));
        }
    }

    fn carry(&self, job: u64, path: &Path, line: &Receiver<Heard>, stop: &AtomicBool) -> Result<Stage, Trouble> {
        let Some((order, who, name)) = lock(&self.state).jobs.get(&job).map(|w| (w.order.clone(), w.who, w.job.name.clone())) else {
            return Ok(Stage::Canceled);
        };
        let printer = || {
            self.list(who)
                .into_iter()
                .find(|p| p.id == order.printer)
                .ok_or_else(|| Trouble::new("not_found", "The printer is no longer set up on the station.", ""))
        };
        self.step(job, Stage::Checking, None);
        let p = printer()?;
        check::look(path, p.takes, &p.model, order.other_model)?;
        if order.later {
            return self.put_in_queue(who, path, &name, &order);
        }
        if order.start && self.wants_tap(who) {
            self.step(job, Stage::Asking, None);
            match self.tap(line, stop) {
                Some(true) => {}
                Some(false) => return Err(Trouble::new("refused", "Somebody said no on the station.", "")),
                None if stop.load(Ordering::Relaxed) => return Ok(Stage::Canceled),
                None => return Err(Trouble::new("timeout", "Nobody tapped \"Print\" on the station.", "Try again, and tap it there.")),
            }
        }
        if stop.load(Ordering::Relaxed) {
            return Ok(Stage::Canceled);
        }
        // time has passed: somebody may have started something else
        ready(&printer()?, order.start)?;
        self.step(job, Stage::Sending, Some(0.0));
        let options = options(&order);
        // what was heard about an earlier file does not count
        while line.try_recv().is_ok() {}
        let from = self.from(who);
        let wish = json!({"id": order.printer, "file": path.to_string_lossy(), "name": name, "start": order.start, "options": options, "how": "station", "from": from});
        let number = self.printers.call("printers.send", &wish).map_err(|e| trouble(&e))?["job"].clone();
        self.watch(job, who, &order.printer, &name, &number, line, stop)
    }

    /// Follows a file on its way from here to the printer, to the end.
    #[allow(clippy::too_many_arguments)]
    fn watch(
        &self,
        job: u64,
        who: Id,
        printer: &str,
        name: &str,
        number: &Value,
        line: &Receiver<Heard>,
        stop: &AtomicBool,
    ) -> Result<Stage, Trouble> {
        let mut asked_to_stop = false;
        loop {
            if stop.load(Ordering::Relaxed) && !asked_to_stop {
                asked_to_stop = true;
                let _ = self.printers.call("printers.cancel", &json!({"job": number}));
            }
            let data = match line.recv_timeout(LOOK) {
                Ok(Heard::Hub(data)) if data["job"] == *number => data,
                Ok(_) | Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Ok(Stage::Canceled),
            };
            match data["state"].as_str().unwrap_or_default() {
                "sending" => self.step(job, Stage::Sending, data["percent"].as_f64()),
                "starting" => self.step(job, Stage::Starting, None),
                "canceled" => return Ok(Stage::Canceled),
                "error" => return Err(trouble(&data["error"])),
                "done" if data["started"] == json!(true) => {
                    self.has_started(who, printer, data["file"].as_str().unwrap_or(name));
                    return Ok(Stage::Started);
                }
                "done" => return Ok(Stage::Stored),
                _ => {}
            }
        }
    }

    /// Whose print it is: the browser's number and, for people, its name.
    fn from(&self, who: Id) -> String {
        let label = lock(&self.state).browsers.iter().find(|b| b.id == who).map(|b| b.label.clone()).unwrap_or_default();
        format!("{} {label}", hex(&who.0))
    }

    fn put_in_queue(&self, who: Id, path: &Path, name: &str, order: &Order) -> Result<Stage, Trouble> {
        let options = options(&order);
        let wish =
            json!({"file": path.to_string_lossy(), "name": name, "printers": [order.printer], "options": options, "from": self.from(who)});
        self.printers.call("printers.queue_add", &wish).map(|_| Stage::Queued).map_err(|e| trouble(&e))
    }

    /// One of this browser's own prints in the queue.
    fn own(&self, who: Id, id: &str) -> Result<Waiting, Trouble> {
        let one = self.queue(who).waiting.into_iter().find(|w| w.id == id);
        let one = one.ok_or_else(|| Trouble::new("not_found", "This print is no longer in the queue.", ""))?;
        if one.mine {
            return Ok(one);
        }
        Err(Trouble::new("refused", "This web page did not put that print into the queue.", "Change it on the station."))
    }

    /// Moves, removes, sets a time: only what this browser has put there.
    pub fn change_queue(&self, who: Id, id: &str, command: &str, mut args: Value) -> Result<(), Trouble> {
        self.own(who, id)?;
        args["id"] = json!(id);
        self.printers.call(command, &args).map(drop).map_err(|e| trouble(&e))
    }

    pub fn set_time(&self, who: Id, id: &str, at: Option<i64>, with: Option<Start>) -> Result<(), Trouble> {
        if at.is_some() && self.wants_tap(who) {
            return Err(Trouble::new(
                "refused",
                "The station still asks before a print of this web page.",
                "Set the time on the station, or start this print yourself.",
            ));
        }
        if let Some(with) = with.filter(|_| at.is_some()) {
            self.change_queue(who, id, "printers.queue_change", json!({"printer": with.printer, "options": self.options_with(&with, id)}))?;
        }
        self.change_queue(who, id, "printers.queue_time", json!({"at": at, "empty": true}))
    }

    /// What the page does not say stays as it was when the print was put there.
    fn options_with(&self, start: &Start, id: &str) -> Value {
        let all = self.printers.call("printers.queue", &json!({})).unwrap_or_default();
        let kept = all["waiting"].as_array().into_iter().flatten().find(|w| w["id"] == json!(id));
        let mut options = kept.map(|w| w["options"].clone()).filter(Value::is_object).unwrap_or_else(|| json!({}));
        options["filaments"] = json!(start.filaments);
        for (key, value) in [("level_bed", start.level_bed), ("timelapse", start.timelapse)] {
            if let Some(value) = value {
                options[key] = json!(value);
            }
        }
        if let Some(spool) = start.spool {
            options["spool"] = json!(spool.number);
        }
        options
    }

    /// Starts a print out of the queue; what happens is told like for a file that comes from the page.
    pub fn start_waiting(self: &Arc<Self>, who: Id, start: Start) -> Result<Job, Trouble> {
        let one = self.own(who, &start.id)?;
        let printer = self.list(who).into_iter().find(|p| p.id == start.printer);
        let printer =
            printer.ok_or_else(|| Trouble::new("not_found", "The station does not know this printer.", "Load the page again."))?;
        ready(&printer, true)?;
        let (line, ear) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let order = Order {
            printer: printer.id.clone(),
            name: one.name.clone(),
            size: 0,
            start: true,
            level_bed: start.level_bed,
            timelapse: start.timelapse,
            plate: None,
            filaments: start.filaments.clone(),
            other_model: true,
            later: false,
            spool: start.spool,
        };
        let mut state = lock(&self.state);
        if state.jobs.values().any(|w| w.open() && w.job.printer == printer.id && !w.order.later) {
            return Err(Trouble::new("busy", "Another file is on its way to this printer.", "Wait until it is there."));
        }
        let number = state.next_job;
        state.next_job += 1;
        let job = Job { job: number, printer: printer.id, name: one.name, stage: Stage::Checking, percent: None, trouble: None };
        state.jobs.insert(number, Work { job: job.clone(), who, printer_name: printer.name, order, stop: stop.clone(), line, ended: None });
        drop(state);
        self.changed();
        let inner = self.clone();
        let started = std::thread::Builder::new().name("station-job".into()).spawn(move || {
            let end = inner.carry_waiting(number, who, &start, &ear, &stop);
            match end {
                Ok(stage) => inner.finish(number, stage, None),
                Err(trouble) => inner.finish(number, Stage::Failed, Some(trouble)),
            }
        });
        if started.is_err() {
            self.finish(number, Stage::Failed, Some(Trouble::new("internal", "The station has too much to do.", "Try again in a minute.")));
        }
        Ok(job)
    }

    fn carry_waiting(&self, job: u64, who: Id, start: &Start, line: &Receiver<Heard>, stop: &AtomicBool) -> Result<Stage, Trouble> {
        if self.wants_tap(who) {
            self.step(job, Stage::Asking, None);
            match self.tap(line, stop) {
                Some(true) => {}
                Some(false) => return Err(Trouble::new("refused", "Somebody said no on the station.", "")),
                None if stop.load(Ordering::Relaxed) => return Ok(Stage::Canceled),
                None => return Err(Trouble::new("timeout", "Nobody tapped \"Print\" on the station.", "Try again, and tap it there.")),
            }
        }
        let options = self.options_with(start, &start.id);
        self.step(job, Stage::Sending, Some(0.0));
        while line.try_recv().is_ok() {}
        let wish = json!({"id": start.id, "printer": start.printer, "options": options, "empty": true});
        let number = self.printers.call("printers.queue_start", &wish).map_err(|e| trouble(&e))?["job"].clone();
        let name = lock(&self.state).jobs.get(&job).map(|w| w.job.name.clone()).unwrap_or_default();
        self.watch(job, who, &start.printer, &name, &number, line, stop)
    }

    fn wants_tap(&self, who: Id) -> bool {
        let state = lock(&self.state);
        match state.ask {
            Ask::Always => true,
            Ask::Never => false,
            Ask::First => state.browsers.iter().find(|b| b.id == who).is_none_or(|b| b.prints == 0),
        }
    }

    fn tap(&self, line: &Receiver<Heard>, stop: &AtomicBool) -> Option<bool> {
        let until = Instant::now() + TAP;
        while !stop.load(Ordering::Relaxed) && Instant::now() < until {
            if let Ok(Heard::Tap(yes)) = line.recv_timeout(LOOK) {
                return Some(yes);
            }
        }
        None
    }

    fn has_started(&self, who: Id, printer: &str, file: &str) {
        {
            let mut state = lock(&self.state);
            state.started.insert(printer.to_owned(), (who, file.to_owned()));
            if let Some(b) = state.browsers.iter_mut().find(|b| b.id == who) {
                b.prints = b.prints.saturating_add(1);
            }
        }
        self.keep();
    }

    /// The tap on the station.
    pub fn answer(&self, job: u64, yes: bool) {
        if let Some(w) = lock(&self.state).jobs.get(&job).filter(|w| w.job.stage == Stage::Asking) {
            let _ = w.line.send(Heard::Tap(yes));
        }
    }

    /// The hub says something about a file.
    pub fn sent(&self, data: &Value) {
        let printer = data["id"].as_str().unwrap_or_default();
        for w in lock(&self.state)
            .jobs
            .values()
            .filter(|w| w.open() && w.job.printer == printer && matches!(w.job.stage, Stage::Sending | Stage::Starting))
        {
            let _ = w.line.send(Heard::Hub(data.clone()));
        }
    }

    fn step(&self, job: u64, stage: Stage, percent: Option<f64>) {
        self.change(job, stage, percent, None);
    }

    /// The end of a job. A second end changes nothing.
    pub fn finish(&self, job: u64, stage: Stage, trouble: Option<Trouble>) {
        self.change(job, stage, None, trouble);
    }

    fn change(&self, job: u64, stage: Stage, percent: Option<f64>, trouble: Option<Trouble>) {
        let worth_it = {
            let mut state = lock(&self.state);
            let Some(w) = state.jobs.get_mut(&job).filter(|w| w.open()) else { return };
            let worth_it = w.job.stage != stage;
            w.job.stage = stage;
            w.job.percent = percent;
            w.job.trouble = trouble;
            w.ended = stage.is_end().then(Instant::now);
            let (who, news) = (w.who, w.job.clone());
            for guest in state.guests.iter().filter(|g| *lock(&g.who) == Some(who)) {
                let mut queue = lock(&guest.news);
                // the newest percent is enough
                if let Some(News::Job(last)) = queue.back_mut()
                    && last.job == job
                    && last.stage == stage
                {
                    *last = news.clone();
                } else {
                    queue.push_back(News::Job(news.clone()));
                }
            }
            worth_it
        };
        if worth_it {
            self.changed();
        }
    }

    pub fn jobs_of(&self, who: Id) -> (String, Vec<Job>) {
        let state = lock(&self.state);
        (state.name.clone(), state.jobs.values().filter(|w| w.who == who).map(|w| w.job.clone()).collect())
    }

    pub fn cancel(&self, who: Id, job: u64) -> Result<(), Trouble> {
        let mut state = lock(&self.state);
        let w = state.jobs.get_mut(&job).filter(|w| w.who == who && w.open());
        let w = w.ok_or_else(|| Trouble::new("not_found", "This file is no longer on its way.", ""))?;
        w.stop();
        let taking = w.job.stage == Stage::Taking;
        drop(state);
        if taking {
            self.finish(job, Stage::Canceled, None);
        }
        Ok(())
    }

    /// Pause, resume, stop: only for the one who started it from here.
    pub fn act(&self, who: Id, printer: &str, action: &str) -> Result<(), Trouble> {
        let p = self.list(who).into_iter().find(|p| p.id == printer);
        let p = p.ok_or_else(|| Trouble::new("not_found", "The station does not know this printer.", ""))?;
        if !p.mine {
            return Err(Trouble::new("refused", "This web page did not start that print.", "Use the station or the printer's screen."));
        }
        self.printers.call("printers.act", &json!({"id": printer, "action": action})).map(drop).map_err(|e| trouble(&e))
    }

    /// The parts of the print that this browser started, or leaving some of them out. The answer comes later.
    pub fn parts(&self, who: Id, printer: &str, skip: Option<Vec<String>>) -> Result<(), Trouble> {
        let p = self.list(who).into_iter().find(|p| p.id == printer);
        let p = p.ok_or_else(|| Trouble::new("not_found", "The station does not know this printer.", ""))?;
        if !p.mine {
            return Err(Trouble::new("refused", "This web page did not start that print.", "Use the station or the printer's screen."));
        }
        let (command, args) = match skip {
            None => ("printers.parts", json!({"id": printer})),
            Some(parts) => ("printers.act", json!({"id": printer, "action": "skip", "parts": parts})),
        };
        self.ask_for(who, printer, command, &args)
    }

    /// How high the plate is. Nothing is changed by that, so every paired browser may ask.
    pub fn mesh(&self, who: Id, printer: &str, name: Option<String>) -> Result<(), Trouble> {
        if !self.list(who).iter().any(|p| p.id == printer) {
            return Err(Trouble::new("not_found", "The station does not know this printer.", ""));
        }
        self.ask_for(who, printer, "printers.mesh", &json!({"id": printer, "name": name}))
    }

    pub fn records(&self, who: Id, printer: &str) -> Result<(), Trouble> {
        self.controls(who, printer)?;
        self.ask_for(who, printer, "printers.records", &json!({"id": printer}))
    }

    /// The printer, if web pages may do something with it by hand.
    fn controls(&self, who: Id, printer: &str) -> Result<crate::wire::Printer, Trouble> {
        let Some(known) = self.list(who).into_iter().find(|p| p.id == printer) else {
            return Err(Trouble::new("not_found", "The station does not know this printer.", ""));
        };
        if !lock(&self.state).hands {
            return Err(Trouble::new(
                "hands_off",
                "The print station does not let web pages control the printer.",
                "Switch on \"Control the printer\" there, under \"Print from the web page\".",
            ));
        }
        Ok(known)
    }

    /// The camera of a printer stands in somebody's home: it is only shown when that was switched on here.
    fn shows(&self, who: Id, printer: &str) -> Result<(), Trouble> {
        if !self.list(who).iter().any(|p| p.id == printer) {
            return Err(Trouble::new("not_found", "The station does not know this printer.", ""));
        }
        if !lock(&self.state).camera {
            return Err(Trouble::new(
                "camera_off",
                "The print station does not show the camera.",
                "Switch on \"Show the camera\" there, under \"Print from the web page\".",
            ));
        }
        Ok(())
    }

    /// Passes the greeting of a player on. The pictures do not come through here.
    pub fn camera(&self, who: Id, printer: &str, sdp: &str) -> Result<(), Trouble> {
        self.shows(who, printer)?;
        if !sdp.starts_with("v=0") || sdp.len() > MOST_GREETING {
            return Err(wrong("sdp"));
        }
        self.ask_for(who, printer, "printers.camera_greet", &json!({"id": printer, "sdp": sdp}))
    }

    pub fn light(&self, who: Id, printer: &str, on: bool) -> Result<(), Trouble> {
        self.shows(who, printer)?;
        self.printers.call("printers.act", &json!({"id": printer, "action": "light", "on": on})).map(drop).map_err(|e| trouble(&e))
    }

    /// Something a person does to a printer by hand, from the web page; whether it came in time was looked at before (`Mail::on_time`). Only what is on this list, and only when that was allowed here. While it prints
    /// only the browser that started the print may do it; stopping everything at once is for everybody who sees it.
    pub fn hand(&self, who: Id, printer: &str, order: Value) -> Result<(), Trouble> {
        const ORDERS: [&str; 18] = [
            "nozzle", "bed", "chamber", "fan", "light", "move", "home", "speed", "flow", "offset", "advance", "limits", "emergency", "clear_problem",
            "load", "unload", "reread", "dry",
        ];
        let known = self.controls(who, printer)?;
        let action = order["action"].as_str().unwrap_or_default().to_owned();
        let (command, mut args) = match action.as_str() {
            "cool" => ("printers.cool", json!({"nothing_prints": order["nothing_prints"] == true})),
            // only tells how late it is there
            "clock" => return Ok(()),
            "touch" => ("printers.touch", json!({})),
            one if ORDERS.contains(&one) => ("printers.act", order),
            _ => return Err(wrong("order")),
        };
        let prints = matches!(known.state.as_str(), "preparing" | "printing" | "pausing" | "paused" | "resuming" | "stopping");
        if prints && !known.mine && !matches!(action.as_str(), "emergency" | "touch" | "light") {
            return Err(Trouble::new("refused", "This web page did not start that print.", "Use the station or the printer's screen."));
        }
        // whatever the page calls the printer, here it is this one
        args["id"] = json!(printer);
        if action == "touch" {
            return self.printers.call(command, &args).map(drop).map_err(|e| trouble(&e));
        }
        self.ask_for(who, printer, command, &args)
    }

    /// Tells a printer which spool hangs in one of its slots. The printer's part refuses it while something is printed.
    pub fn fill(&self, who: Id, printer: &str, slot: &str, what: Fill) -> Result<(), Trouble> {
        let Some(known) = self.list(who).into_iter().find(|p| p.id == printer) else {
            return Err(Trouble::new("not_found", "The station does not know this printer.", ""));
        };
        ready(&known, false)?;
        let mut args = json!({"id": printer, "slot": slot});
        let command = match what {
            Fill::Put { spool, yes } => {
                args["spool"] = json!(spool);
                if let Some(yes) = yes {
                    args["yes"] = json!(yes);
                }
                "printers.fill"
            }
            Fill::Back => "printers.fill_back",
            Fill::Again => "printers.fill_again",
            Fill::Leave => return self.printers.call("printers.fill_forget", &args).map(drop).map_err(|e| trouble(&e)),
        };
        self.ask_for(who, printer, command, &args)
    }

    /// Asks the hub something whose answer goes to this browser.
    fn ask_for(&self, who: Id, printer: &str, command: &str, args: &Value) -> Result<(), Trouble> {
        // the answer may be there before its number is written down, so both happen under the lock
        let mut state = lock(&self.state);
        if state.asked.len() >= MOST_ASKED {
            state.asked.remove(0);
        }
        let job = self.printers.call(command, args).map_err(|e| trouble(&e))?["job"].as_u64();
        state.asked.extend(job.map(|job| (job, who, printer.to_owned())));
        Ok(())
    }
}

fn ready(p: &Printer, start: bool) -> Result<(), Trouble> {
    if !p.online {
        return Err(Trouble::new("offline", format!("The station does not reach {}.", p.name), "Check that the printer is switched on."));
    }
    if !start {
        return Ok(());
    }
    if !p.is_free() {
        return Err(Trouble::new("busy", format!("{} is still busy.", p.name), "Wait until its print is done and the plate is empty."));
    }
    if !p.can.iter().any(|c| c == "start") {
        return Err(Trouble::new(
            "unsupported",
            format!("{} can't be started from here right now.", p.name),
            "For Bambu Lab: LAN Only Mode and Developer Mode have to be on.",
        ));
    }
    Ok(())
}

/// Milliseconds that only go on.
pub fn clock() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64() * 1000.0
}

/// So much later than usual an order may come. Whoever has pressed it is still looking at the printer then.
const LATE: f64 = 3_000.0;

impl super::Mail {
    /// Refuses what moves, heats or feeds when it was on its way for too long: a Wi-Fi that stands still for a while delivers everything afterwards.
    /// The page has two clocks, because one of them stands still while the device sleeps, and the other one can be set.
    pub fn on_time(&self, order: &Value, at: Option<[f64; 2]>, now: f64) -> Result<(), Trouble> {
        let action = order["action"].as_str().unwrap_or_default();
        let behind = at.filter(|at| at.iter().all(|t| t.is_finite())).map(|at| at.map(|t| now - t));
        let mut least = lock(&self.clock);
        let late = behind.zip(*least).map(|(new, old)| (new[0] - old[0]).min(new[1] - old[1]));
        if let Some(new) = behind {
            *least = Some(least.map_or(new, |old| [new[0].min(old[0]), new[1].min(old[1])]));
        }
        drop(least);
        if matches!(action, "clock" | "emergency" | "cool" | "touch" | "light" | "fan") || late.is_some_and(|late| late < LATE) {
            return Ok(());
        }
        Err(Trouble::new("late", "This order was on its way for too long, so it was left out.", "Look at the printer, then touch it again."))
    }
}
