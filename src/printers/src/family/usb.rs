//! A printer with Marlin on a USB cable. The conversation is in [`crate::marlin`], the cable in [`crate::cable`]; here is the
//! file that is printed from this device, line by line, and what that looks like from outside.

use super::{Layout, Link, LocalFile, Sent, Stopper, Uploader, plain_letter, safe_name};
use crate::cable::{Cable, SPEEDS};
use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::hands::{Axes, Fan, Tune};
use crate::facts::{self, Facts};
use crate::marlin::{self, Card, Hand, Marlin};
use crate::model::{Action, Can, Heat, Info, Job, Options, Problem, State, Status, Target};
use crate::net::Net;
use crate::net::http::unreadable;
use serde_json::json;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// A board that restarts because somebody plugged in needs so long until it listens.
const FIRST: Duration = Duration::from_secs(8);
const NEXT: Duration = Duration::from_secs(4);
/// So long an order waits for the word that nothing is printed from the card; the conversation itself gives up a little earlier.
const WORD: Duration = Duration::from_secs(6);
const WORD_PRINT: Duration = Duration::from_secs(31);
/// The step after which others get a turn.
const TURN: Duration = Duration::from_millis(150);
/// Longer lines are pictures of a slicer that nobody has to read.
const LINE_MAX: u64 = 64 * 1024;

/// Speeds that worked, by address: next time it goes faster.
static KNOWN: Mutex<Option<HashMap<String, u32>>> = Mutex::new(None);
/// USB devices the app has opened and handed over, until they are connected.
static GIVEN: Mutex<Option<HashMap<String, OwnedFd>>> = Mutex::new(None);

fn with<K, V, R>(list: &Mutex<Option<HashMap<K, V>>>, work: impl FnOnce(&mut HashMap<K, V>) -> R) -> R {
    work(list.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_default())
}

/// The app has the person's permission for this device and has opened it.
pub fn give(address: &str, fd: OwnedFd) {
    with(&GIVEN, |all| all.insert(address.to_owned(), fd));
}

struct Print {
    lines: BufReader<File>,
    size: u64,
    read: u64,
    facts: Facts,
    file: String,
    path: PathBuf,
    begun: Instant,
}

pub struct Usb {
    cable: Box<dyn Cable>,
    talk: Marlin,
    born: Instant,
    info: Info,
    status: Status,
    print: Option<Print>,
    folder: PathBuf,
    /// the cable is gone; said once more as an error after everybody has heard how the print ended
    lost: bool,
    halter: Halter,
}

/// The emergency stop: whoever speaks over the cable looks here before every word.
#[derive(Clone, Default)]
struct Halter {
    wanted: Arc<AtomicBool>,
    /// the board has said that it has stopped
    heard: Arc<AtomicBool>,
}

impl Stopper for Halter {
    fn stop(&self) -> Result<bool> {
        self.heard.store(false, Ordering::SeqCst);
        self.wanted.store(true, Ordering::SeqCst);
        let end = Instant::now() + Duration::from_millis(1500);
        while Instant::now() < end && !self.heard.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(self.heard.load(Ordering::SeqCst))
    }
}

fn open_cable(address: &str) -> Result<Box<dyn Cable>> {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        use crate::cable::{tty::Tty, usb};
        if address.starts_with('/') {
            return Ok(Box::new(Tty::open(address)?));
        }
        let Some(fd) = with(&GIVEN, |all| all.remove(address)) else {
            return Err(Error::new(Kind::Unreachable)
                .say("The printer is not plugged in.")
                .hint("Check the cable and whether the printer is on."));
        };
        Ok(Box::new(usb::Usb::open(fd)?))
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    {
        let _ = address;
        Err(super::unsupported())
    }
}

/// Where the copies of print files lie while they are printed.
fn folder(net: &Net) -> PathBuf {
    net.folder.clone().unwrap_or_else(std::env::temp_dir).join("usb")
}

impl Usb {
    pub fn open(target: &Target, net: &Net) -> Result<Self> {
        let address = &target.unit;
        let mut out = Self {
            cable: open_cable(address)?,
            talk: Marlin::new(0),
            born: Instant::now(),
            info: Info::default(),
            status: Status::default(),
            print: None,
            folder: folder(net),
            lost: false,
            halter: Halter::default(),
        };
        let known = with(&KNOWN, |all| all.get(address).copied());
        let mut speeds: Vec<u32> = known.into_iter().chain(SPEEDS).collect();
        speeds.dedup();
        if out.cable.any_speed() {
            speeds.truncate(1);
        }
        for (i, speed) in speeds.into_iter().enumerate() {
            out.cable.speed(speed).map_err(|e| pulled().detail(e.to_string()))?;
            out.talk = Marlin::new(out.now());
            let end = Instant::now() + if i == 0 { FIRST } else { NEXT };
            while Instant::now() < end && !(out.talk.is_open() && !out.talk.board.firmware.is_empty()) {
                net.stop.check()?;
                out.turn(Duration::from_millis(50));
                if out.lost {
                    return Err(pulled());
                }
                if out.talk.trouble.is_some() {
                    break;
                }
            }
            if out.talk.is_open() {
                with(&KNOWN, |all| all.insert(address.clone(), speed));
                out.introduce();
                out.refresh();
                return Ok(out);
            }
        }
        Err(Error::new(Kind::WrongPrinter).say("The board does not answer.").hint(
            "It has to run Marlin. A board with Klipper only talks to its own computer: connect to that one over the network instead.",
        ))
    }

    fn now(&self) -> marlin::Time {
        self.born.elapsed().as_millis() as marlin::Time
    }

    fn introduce(&mut self) {
        let board = &self.talk.board;
        let firmware = board.firmware.split('(').next().unwrap_or_default().trim();
        self.info.firmware = crate::json::clean_to(firmware, 60);
        self.info.model = crate::json::clean_to(if board.machine.is_empty() { "Marlin" } else { &board.machine }, 60);
    }

    /// Hears and speaks for so long.
    fn turn(&mut self, time: Duration) {
        let end = Instant::now() + time;
        let mut buf = [0; 1024];
        while !self.lost {
            if self.halter.wanted.swap(false, Ordering::SeqCst) {
                self.talk.halt();
            }
            self.feed();
            let now = self.now();
            while let Some(bytes) = self.talk.say(now) {
                if self.cable.write(&bytes).is_err() {
                    return self.gone();
                }
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            match self.cable.read(&mut buf, left.min(Duration::from_millis(20))) {
                Ok(count) => {
                    let now = self.now();
                    self.talk.hear(&buf[..count], now);
                    if self.talk.halted {
                        self.halter.heard.store(true, Ordering::SeqCst);
                    }
                }
                Err(_) => return self.gone(),
            }
        }
    }

    fn gone(&mut self) {
        self.talk.gone();
        self.lost = true;
    }

    /// The next lines of the file.
    fn feed(&mut self) {
        let Some(print) = &mut self.print else { return };
        let mut line = Vec::new();
        while self.talk.wants() > 0 {
            line.clear();
            match (&mut print.lines).take(LINE_MAX).read_until(b'\n', &mut line) {
                Ok(0) => self.talk.give(None),
                Ok(count) => {
                    print.read += count as u64;
                    self.talk.give(Some(&String::from_utf8_lossy(&line)));
                }
                // the file cannot be read any more: a clean end is better than a hot nozzle that stands still
                Err(_) => {
                    self.talk.stop();
                    return;
                }
            }
        }
    }

    fn refresh(&mut self) {
        let talk = &self.talk;
        let heat = |h: marlin::Heat| Heat::new(Some(h.now), Some(h.target), None);
        let mut out = Status {
            nozzles: talk.nozzles.iter().copied().map(heat).collect(),
            bed: talk.bed.map(heat),
            chamber: talk.chamber.map(heat),
            can: vec![Can::Start, Can::Pause, Can::Stop, Can::Nozzle, Can::Speed, Can::Move, Can::Fans, Can::Flow, Can::Emergency, Can::Line],
            // before it has gone home once it can still be moved away from the part, but nobody knows its height
            axes: Some(Axes { at: talk.at, homed: Some(talk.homed).filter(|h| h.contains(&true)), ..Axes::default() }),
            fans: vec![Fan { id: "part".into(), name: "part".into(), percent: talk.fan }],
            own_off: talk.board.halts.map(u64::from),
            tune: Tune { flow: Some(talk.flow), offset: talk.board.can_nudge.then_some(talk.offset), ..Tune::default() },
            ..Status::default()
        };
        if talk.board.can_nudge {
            out.can.push(Can::Offset);
        }
        if out.bed.is_some() {
            out.can.push(Can::Bed);
        }
        let cold = |h: marlin::Heat| h.target > 0.0 && h.now < h.target - 8.0;
        out.state = match talk.state {
            marlin::State::Greeting => State::Busy,
            marlin::State::Idle if !talk.is_open() => State::Busy,
            marlin::State::Idle => State::Idle,
            marlin::State::Printing if talk.layer == 0 && talk.bed.is_some_and(cold) => {
                out.stage = "Heating the bed".into();
                State::Preparing
            }
            marlin::State::Printing if talk.layer == 0 && talk.nozzles.iter().any(|h| cold(*h)) => {
                out.stage = "Heating the nozzle".into();
                State::Preparing
            }
            marlin::State::Printing => State::Printing,
            marlin::State::Pausing => State::Pausing,
            marlin::State::Paused => State::Paused,
            marlin::State::Resuming => State::Resuming,
            marlin::State::Stopping => State::Stopping,
            marlin::State::Finished => State::Finished,
            marlin::State::Stopped => State::Stopped,
            marlin::State::Failed => State::Failed,
        };
        // somebody has started something at its screen: nothing here may touch it
        if talk.card == Card::Prints && !out.state.has_job() {
            out.state = State::Busy;
            out.stage = "Printing from its card".into();
        }
        if !talk.waits.is_empty() {
            out.stage = crate::json::clean_to(&talk.waits, 160);
        }
        if let Some(print) = &self.print {
            let mut job = Job::of(&print.file);
            // what waits in memory is not printed yet, but that is only a second or two
            let part = if out.state == State::Finished { 1.0 } else { print.read as f64 / print.size.max(1) as f64 };
            job.percent = Some((part * 1000.0).floor() / 10.0);
            job.layers = print.facts.layers.filter(|l| *l > 0);
            job.layer = (talk.layer > 0).then_some(talk.layer);
            job.elapsed = Some(print.begun.elapsed().as_secs());
            if out.state.has_job() {
                let all = print.facts.seconds.map(|s| (s as f64 * (1.0 - part)) as u64);
                job.left = talk.left.map(|minutes| u64::from(minutes) * 60).or(all);
            }
            out.job = Some(job);
        }
        if let Some(trouble) = &talk.trouble {
            let words =
                if trouble.words.is_empty() { String::new() } else { format!(" It says: {}", crate::json::clean_to(&trouble.words, 160)) };
            out.problems.push(Problem {
                code: trouble.kind.into(),
                text: format!("{} {}{words}", trouble.text, trouble.hint),
                ..Problem::default()
            });
        }
        if out.state == State::Failed && talk.is_open() {
            out.can.push(Can::ClearProblem);
        }
        self.status = out;
    }

    fn orders(&mut self, lines: &[String]) -> Result<()> {
        if !self.talk.is_open() {
            return Err(Error::new(Kind::Busy));
        }
        let fine = lines.iter().all(|line| self.talk.order(line));
        if fine { self.allowed() } else { Err(Error::new(Kind::Argument)) }
    }

    /// What moves or heats only goes out when nothing is printed from the card. This waits for the word about it.
    fn allowed(&mut self) -> Result<()> {
        let end = Instant::now() + WORD;
        while self.talk.hand() == Hand::Waits && Instant::now() < end && !self.lost {
            self.turn(Duration::from_millis(20));
        }
        match self.talk.take_hand() {
            _ if self.lost => Err(pulled()),
            Hand::None | Hand::Sent => Ok(()),
            Hand::Prints => Err(Error::new(Kind::Busy).say(marlin::PRINTS.0).hint(marlin::PRINTS.1)),
            Hand::Ask(doubt) => Err(Error::new(Kind::Busy).say(doubt.text()).hint("").extra(json!({"ask": "nothing_prints"}))),
            Hand::Waits | Hand::Late => Err(Error::new(Kind::Busy).say(marlin::LATE.0).hint(marlin::LATE.1)),
        }
    }
}

fn pulled() -> Error {
    Error::new(Kind::Lost).say("The printer is not connected any more.").hint("Check the cable and whether the printer is on.")
}

impl Link for Usb {
    fn info(&self) -> &Info {
        &self.info
    }

    fn status(&self) -> &Status {
        &self.status
    }

    fn step(&mut self) -> Result<Duration> {
        if self.lost {
            return Err(pulled());
        }
        self.turn(TURN);
        if self.talk.is_open() && self.info.firmware.is_empty() {
            self.introduce();
        }
        if !self.talk.state.has_job()
            && let Some(print) = &self.print
        {
            // the name stays on the screen, the copy goes
            let _ = fs::remove_file(&print.path);
        }
        self.refresh();
        Ok(Duration::ZERO)
    }

    fn stopper(&self) -> Option<Arc<dyn Stopper>> {
        Some(Arc::new(self.halter.clone()))
    }

    fn stays(&self) -> bool {
        self.talk.state.has_job()
    }

    fn act(&mut self, action: &Action) -> Result<()> {
        let free = !self.talk.state.has_job();
        match action {
            Action::Start { file, .. } => {
                if !free || !self.talk.is_open() {
                    return Err(Error::new(Kind::Busy));
                }
                if file.contains(['/', '\\']) || file.starts_with('.') {
                    return Err(Error::new(Kind::Argument).detail("odd file name"));
                }
                let path = self.folder.join(file);
                let mut source = File::open(&path).map_err(unreadable)?;
                let facts = facts::read(&mut source, None).unwrap_or_default();
                let size = source.seek(SeekFrom::End(0)).map_err(unreadable)?;
                source.seek(SeekFrom::Start(0)).map_err(unreadable)?;
                if self.talk.card == Card::Prints {
                    return Err(Error::new(Kind::Busy).say(marlin::PRINTS.0).hint(marlin::PRINTS.1));
                }
                if !self.talk.begin() {
                    return Err(Error::new(Kind::Busy));
                }
                self.print = Some(Print {
                    lines: BufReader::with_capacity(256 * 1024, source),
                    size,
                    read: 0,
                    facts,
                    file: file.clone(),
                    path,
                    begun: Instant::now(),
                });
                // the board is asked once more whether its card prints, before the first line
                let end = Instant::now() + WORD_PRINT;
                while self.talk.unchecked() && Instant::now() < end && !self.lost {
                    self.turn(Duration::from_millis(20));
                }
                if let Some(trouble) = self.talk.trouble.clone().filter(|t| t.kind == "busy") {
                    // nothing has happened yet, so nothing has failed either
                    self.talk.forgive();
                    self.print = None;
                    self.refresh();
                    return Err(Error::new(Kind::Busy).say(trouble.text).hint(trouble.hint));
                }
            }
            Action::Pause => self.talk.pause(),
            Action::Resume => self.talk.resume(),
            Action::Stop => self.talk.stop(),
            Action::Nozzle { index, degrees } => {
                let tool = if self.talk.nozzles.len() > 1 { format!(" T{index}") } else { String::new() };
                self.orders(&[format!("M104{tool} S{degrees:.0}")])?;
            }
            Action::Bed { degrees } => self.orders(&[format!("M140 S{degrees:.0}")])?,
            Action::Chamber { degrees } => self.orders(&[format!("M141 S{degrees:.0}")])?,
            Action::Speed { percent } => self.orders(&[format!("M220 S{percent}")])?,
            Action::Move { .. } | Action::Home { .. } if !free => return Err(Error::new(Kind::Busy)),
            Action::Move { axis, mm, .. } => {
                let speed = match axis {
                    'Z' => 600,
                    'E' => 180,
                    _ => 3_000,
                };
                // millimeters, whatever somebody has typed before
                self.orders(&["G21".into(), "G91".into(), "M83".into(), format!("G1 {axis}{mm:.2} F{speed}"), "G90".into(), "M82".into(), "M114".into()])?;
            }
            Action::Home { axes } => {
                self.orders(&[format!("G28{}", axes.chars().map(|a| format!(" {a}")).collect::<String>()), "M114".into()])?;
            }
            Action::Fan { percent, .. } => self.orders(&[format!("M106 S{}", (f64::from(*percent) * 2.55).round())])?,
            Action::Flow { percent } => self.orders(&[format!("M221 S{percent}")])?,
            Action::Offset { mm } => self.orders(&[format!("M290 Z{mm:.3}")])?,
            Action::Emergency => self.talk.halt(),
            Action::Line { text } if crate::hands::is_emergency(text) => self.talk.halt(),
            Action::Line { text } => {
                let lines: Vec<String> = text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect();
                self.orders(&lines)?;
            }
            Action::ClearProblem => self.talk.forgive(),
            Action::Refresh => self.orders(&["M105".into()])?,
            Action::Light { .. }
            | Action::Skip { .. }
            | Action::Spool { .. }
            | Action::Refill { .. }
            | Action::Load { .. }
            | Action::Unload
            | Action::Reread { .. }
            | Action::Dry { .. }
            | Action::Fill { .. }
            | Action::Advance { .. }
            | Action::Limits { .. } => return Err(super::unsupported()),
        }
        self.refresh();
        Ok(())
    }

    fn assured(&mut self) {
        let now = self.now();
        self.talk.assure(now);
    }

    fn uploader(&self, _net: Net) -> Result<Box<dyn Uploader>> {
        Ok(Box::new(Copy { folder: self.folder.clone() }))
    }

    fn camera(&mut self, _net: Net) -> Result<Camera> {
        Err(super::no_camera())
    }

    fn parts(&mut self, _net: Net) -> Result<Layout> {
        Err(super::unsupported())
    }
}

/// The print comes from this device, so the file only gets a place of its own until it is over.
struct Copy {
    folder: PathBuf,
}

impl Uploader for Copy {
    fn name(&self, wanted: &str) -> String {
        safe_name(wanted, plain_letter, 80)
    }

    fn send(&mut self, file: &mut LocalFile, name: &str, _start: Option<&Options>, told: &mut dyn FnMut(u64)) -> Result<Sent> {
        let full = |e: std::io::Error| match e.kind() {
            std::io::ErrorKind::StorageFull => Error::new(Kind::Full)
                .say("There is no room on this device for the print file.")
                .hint("Delete something and try again.")
                .detail(e.to_string()),
            _ => Error::new(Kind::File).detail(e.to_string()),
        };
        fs::create_dir_all(&self.folder).map_err(full)?;
        // what an earlier print left behind
        fs::read_dir(&self.folder).into_iter().flatten().flatten().for_each(|e| drop(fs::remove_file(e.path())));
        let mut out = File::create(self.folder.join(name)).map_err(full)?;
        file.file.seek(SeekFrom::Start(0)).map_err(unreadable)?;
        let mut piece = vec![0; 256 * 1024];
        let mut sent = 0;
        loop {
            let count = file.file.read(&mut piece).map_err(unreadable)?;
            if count == 0 {
                break;
            }
            if sent == 0 && piece.starts_with(b"PK") {
                return Err(Error::new(Kind::File)
                    .say("This file is not for this kind of printer.")
                    .hint("Slice the model for a printer with Marlin."));
            }
            out.write_all(&piece[..count]).map_err(full)?;
            sent += count as u64;
            told(sent);
        }
        out.sync_all().map_err(full)?;
        Ok(Sent { file: name.to_owned(), started: false })
    }
}
