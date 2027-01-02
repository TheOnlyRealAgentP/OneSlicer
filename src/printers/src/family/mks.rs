//! Boards with an MKS Wi-Fi module. Files go over HTTP, orders are single G-code lines on port 8080. It only talks to one
//! program at a time.

use super::{Link, LocalFile, Sent, Uploader, plain_letter, safe_name, split_name, wrong_sort};
use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::json::{self, Look};
use crate::model::{Action, Can, Heat, Info, Job, Options, State, Status, Target};
use crate::net::http::{Feed, Http, Login};
use crate::net::url::{Place, encode};
use crate::net::{Conn, Net};
use std::io::Write;
use std::time::{Duration, Instant};

const CONSOLE: u16 = 8080;
const LINE_MAX: usize = 2000;

pub struct Mks {
    net: Net,
    place: Place,
    console: Conn,
    buf: Vec<u8>,
    raw: Notes,
    info: Info,
    status: Status,
    heard: Instant,
}

/// What the lines of the printer have told so far.
#[derive(Debug, Default, PartialEq)]
struct Notes {
    word: String,
    file: String,
    percent: Option<f64>,
    elapsed: Option<u64>,
    nozzles: Vec<Heat>,
    bed: Option<Heat>,
}

impl Mks {
    pub fn open(target: &Target, net: &Net) -> Result<Self> {
        let host = target.address.host.clone();
        let console = net.tcp(&host, target.port("console", CONSOLE))?;
        let place = Place { tls: false, host, port: Some(target.port("http", target.address.port_or(80))), path: String::new() };
        let info = Info { name: "MKS".into(), model: "MKS Wi-Fi".into(), ..Info::default() };
        let mut out = Self {
            net: net.clone(),
            place,
            console,
            buf: Vec::new(),
            raw: Notes::default(),
            info,
            status: Status::default(),
            heard: Instant::now(),
        };
        out.ask()?;
        let end = Instant::now() + net.limits.reply;
        while out.raw.word.is_empty() && out.raw.nozzles.is_empty() {
            if Instant::now() > end {
                return Err(Error::new(Kind::WrongPrinter).say("The device at this address does not answer like an MKS Wi-Fi module."));
            }
            out.hear(Duration::from_millis(250))?;
        }
        Ok(out)
    }

    fn line(&mut self, line: &str) -> Result<()> {
        self.console.write_all(format!("{line}\r\n").as_bytes()).map_err(Error::from)
    }

    fn ask(&mut self) -> Result<()> {
        self.line("M105\r\nM997\r\nM27\r\nM994\r\nM992")
    }

    fn hear(&mut self, wait: Duration) -> Result<()> {
        let mut piece = [0; 2048];
        match self.console.read_within(&mut piece, wait)? {
            Some(0) => return Err(Error::new(Kind::Lost).detail("the printer hung up")),
            Some(count) => {
                self.heard = Instant::now();
                self.buf.extend_from_slice(&piece[..count]);
            }
            None => return Ok(()),
        }
        while let Some(end) = self.buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=end).collect();
            self.raw.read(&String::from_utf8_lossy(&line));
        }
        if self.buf.len() > LINE_MAX {
            self.buf.clear();
        }
        self.status = self.raw.status();
        Ok(())
    }

    fn until(&mut self, done: impl Fn(&Status) -> bool, failed: &'static str) -> Result<()> {
        let end = Instant::now() + Duration::from_secs(30);
        let mut next = Instant::now();
        while !done(&self.status) {
            if Instant::now() > end {
                return Err(Error::new(Kind::Refused).say(failed).hint("Look at the screen of the printer."));
            }
            if Instant::now() >= next {
                self.ask()?;
                next = Instant::now() + self.net.limits.poll;
            }
            self.hear(Duration::from_millis(250))?;
        }
        Ok(())
    }
}

/// `T:200.1 /210.0 B:60.0 /60.0 T0:200.1 /210.0 @:0` in its many forms: name, now, wanted.
pub fn heats(line: &str) -> Vec<(String, Heat)> {
    let mut out: Vec<(String, Heat)> = Vec::new();
    let spaced = line.replace('/', " /");
    let mut words = spaced.split_whitespace().peekable();
    while let Some(word) = words.next() {
        let Some((name, now)) = word.split_once(':') else { continue };
        if !matches!(name.as_bytes(), [b'T' | b'B' | b'C'] | [b'T', b'0'..=b'9']) {
            continue;
        }
        let Ok(now) = now.parse::<f64>() else { continue };
        let target = words.peek().and_then(|w| w.strip_prefix('/')).and_then(|w| w.trim().parse::<f64>().ok());
        out.push((name.to_owned(), Heat::new(Some(now), target, None)));
        if out.len() > 12 {
            break;
        }
    }
    out
}

impl Notes {
    fn read(&mut self, line: &str) {
        let line = line.trim();
        let after = |key: &str| line.find(key).map(|at| line[at + key.len()..].trim());
        if let Some(rest) = after("M997") {
            self.word = rest.split_whitespace().next().unwrap_or_default().to_uppercase();
        } else if let Some(rest) = after("M994") {
            // name;size
            self.file = rest.split(';').next().unwrap_or_default().trim().to_owned();
        } else if let Some(rest) = after("M992") {
            let mut parts = rest.split(':').map(|p| p.trim().parse::<u64>().ok());
            if let (Some(Some(h)), Some(Some(m)), Some(Some(s))) = (parts.next(), parts.next(), parts.next()) {
                self.elapsed = Some(h.min(10_000) * 3600 + m.min(59) * 60 + s.min(59));
            }
        } else if let Some(rest) = after("M27") {
            self.percent = rest.trim_end_matches('%').trim().parse::<f64>().ok().filter(|p| (0.0..=100.0).contains(p));
        } else if line.contains("T:") {
            let all = heats(line);
            let find = |name: &str| all.iter().find(|(n, _)| n == name).map(|(_, h)| *h);
            self.nozzles = find("T0").or_else(|| find("T")).into_iter().chain(find("T1")).collect();
            self.bed = find("B").or(self.bed);
        }
    }

    fn status(&self) -> Status {
        let state = match self.word.as_str() {
            "PRINTING" if self.percent.unwrap_or(0.0) <= 0.0 => State::Preparing,
            "PRINTING" => State::Printing,
            "PAUSE" | "PAUSED" => State::Paused,
            "IDLE" => State::Idle,
            _ => State::Unknown,
        };
        let job = state.has_job().then(|| Job { percent: self.percent, elapsed: self.elapsed, ..Job::of(&self.file) });
        Status {
            state,
            job,
            nozzles: self.nozzles.clone(),
            bed: self.bed,
            can: vec![Can::Upload, Can::Start, Can::Pause, Can::Stop, Can::Nozzle, Can::Bed, Can::Speed],
            ..Status::default()
        }
    }
}

impl Link for Mks {
    fn info(&self) -> &Info {
        &self.info
    }

    fn status(&self) -> &Status {
        &self.status
    }

    fn step(&mut self) -> Result<Duration> {
        self.ask()?;
        let end = Instant::now() + Duration::from_millis(400);
        while Instant::now() < end {
            self.hear(Duration::from_millis(100))?;
        }
        if self.heard.elapsed() > self.net.limits.silence * 2 {
            return Err(Error::new(Kind::Lost).detail("no sign of life"));
        }
        Ok(self.net.limits.poll)
    }

    fn act(&mut self, action: &Action) -> Result<()> {
        match action {
            Action::Pause => {
                self.line("M25")?;
                self.until(|s| s.state == State::Paused, "The printer did not pause.")
            }
            Action::Resume => {
                self.line("M24")?;
                self.until(|s| s.state != State::Paused, "The printer did not go on.")
            }
            Action::Stop => {
                self.line("M26")?;
                self.until(|s| !s.state.has_job(), "The printer did not stop.")
            }
            Action::Start { file, .. } => {
                // right after a file has come in it does not listen
                self.net.stop.wait(Duration::from_millis(1500))?;
                self.line(&format!("M23 {file}"))?;
                self.line("M24")?;
                self.until(|s| s.state.has_job(), "The printer did not start the print.")
            }
            Action::Nozzle { index, degrees } => self.line(&format!("M104 T{index} S{degrees:.0}")),
            Action::Bed { degrees } => self.line(&format!("M140 S{degrees:.0}")),
            Action::Speed { percent } => self.line(&format!("M220 S{percent}")),
            Action::Refresh => self.ask(),
            Action::Chamber { .. }
            | Action::Light { .. }
            | Action::ClearProblem
            | Action::Skip { .. }
            | Action::Spool { .. }
            | Action::Refill { .. }
            | Action::Load { .. }
            | Action::Unload
            | Action::Reread { .. }
            | Action::Dry { .. }
            | Action::Fill { .. }
            | Action::Fan { .. }
            | Action::Flow { .. }
            | Action::Offset { .. }
            | Action::Advance { .. }
            | Action::Limits { .. }
            | Action::Emergency
            | Action::Line { .. }
            | Action::Move { .. }
            | Action::Home { .. } => Err(super::unsupported()),
        }
    }

    fn uploader(&self, net: Net) -> Result<Box<dyn Uploader>> {
        Ok(Box::new(Sender { http: Http::new(net, self.place.clone(), Login::None) }))
    }

    fn camera(&mut self, _: Net) -> Result<Camera> {
        Err(super::no_camera())
    }

    fn close(self: Box<Self>) {
        self.console.close();
    }
}

struct Sender {
    http: Http,
}

impl Uploader for Sender {
    fn name(&self, wanted: &str) -> String {
        safe_name(wanted, plain_letter, 40)
    }

    fn send(&mut self, file: &mut LocalFile, name: &str, _: Option<&Options>, told: &mut dyn FnMut(u64)) -> Result<Sent> {
        if split_name(name).1 != ".gcode" {
            return Err(wrong_sort("This printer needs a .gcode file."));
        }
        let size = file.size;
        let feed = Feed { before: Vec::new(), file: &mut file.file, from: 0, size, after: Vec::new(), told };
        let path = format!("/upload?X-Filename={}", encode(name));
        let reply = self
            .http
            .post(&path)
            .header("Content-Type", "application/octet-stream")
            .wait(self.http.net.limits.digest)
            .file(feed)
            .send()?
            .good()?;
        match reply.json().ok().and_then(|v| v.int("err")) {
            None | Some(0) => Ok(Sent { file: name.to_owned(), started: false }),
            Some(code) => Err(Error::new(Kind::Storage)
                .say("The printer could not save the file.")
                .hint("Check its card, and that it is not printing.")
                .detail(format!("err {code}: {}", json::clean(&reply.text())))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn lines() {
        let mut notes = Notes::default();
        for line in [
            "ok",
            "M997 PRINTING",
            "M27 45",
            "M994 box.gcode;12345",
            "M992 01:02:03",
            "T:200.1 /210.0 B:60.0 /60.0 T0:200.1 /210.0 T1:25.0 /0.0 @:0 B@:0",
        ] {
            notes.read(line);
        }
        let s = notes.status();
        let job = s.job.unwrap();
        assert_eq!((s.state, job.name.as_str(), job.percent, job.elapsed), (State::Printing, "box", Some(45.0), Some(3723)));
        assert_eq!((s.nozzles.len(), s.nozzles[0].target, s.bed.unwrap().now), (2, Some(210.0), Some(60.0)));
        notes.read("M997 PAUSE");
        assert_eq!(notes.status().state, State::Paused);
        notes.read("M997 IDLE");
        assert_eq!((notes.status().state, notes.status().job), (State::Idle, None));
        assert_eq!(heats("ok T:25.3/0.0 B:24/0").len(), 2);
        assert_eq!(heats("T:x B: C:-5"), [("C".to_owned(), Heat::new(Some(-5.0), None, None))]);
    }

    proptest! {
        #[test]
        fn any_line_is_handled(line in "(M997|M994|M992|M27|T:|B:|T0:|[0-9]{1,30}|:|;|/|.| ){0,12}") {
            let mut notes = Notes::default();
            notes.read(&line);
            let _ = notes.status().json().to_string();
            heats(&line);
        }
    }
}
