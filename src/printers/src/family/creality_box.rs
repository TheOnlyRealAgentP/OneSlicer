//! Older Creality printers with a Wi-Fi box or a built-in one of that sort. Orders and state over a small web page on
//! port 81, files over FTP without a sign-in, everything unencrypted. The printer is asked every few seconds.

use super::{Link, LocalFile, Sent, Uploader, plain_letter, safe_name, split_name, wrong_sort};
use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::json::Look;
use crate::model::{Action, Can, Heat, Info, Job, Options, Problem, State, Status, Target};
use crate::net::Net;
use crate::net::ftps::Ftp;
use crate::net::http::{Feed, Http, Login};
use crate::net::url::{Place, query};
use crate::secret::Secret;
use serde_json::Value;
use std::time::{Duration, Instant};

const PORT: u16 = 81;
/// The same folder as the web page and the FTP server name it.
const FOLDER: &str = "/media/mmcblk0p1/creality/gztemp/";
const FTP_FOLDER: &str = "/mmcblk0p1/creality/gztemp/";

pub struct CrealityBox {
    http: Http,
    ftp_port: u16,
    raw: Value,
    info: Info,
    status: Status,
}

impl CrealityBox {
    pub fn open(target: &Target, net: &Net) -> Result<Self> {
        let place = Place { tls: false, port: Some(target.port("http", PORT)), path: String::new(), host: target.address.host.clone() };
        let mut out = Self {
            http: Http::new(net.clone(), place, Login::None),
            ftp_port: target.port("ftp", 21),
            raw: Value::Null,
            info: Info::default(),
            status: Status::default(),
        };
        out.ask()?;
        if !(out.raw.has("model") || out.raw.has("nozzleTemp")) {
            return Err(Error::new(Kind::WrongPrinter).say("The device at this address does not answer like a Creality Wi-Fi box."));
        }
        out.info.model = out.raw.text("model").unwrap_or_else(|| "Creality".into());
        out.info.name = out.raw.text("hostname").unwrap_or_else(|| out.info.model.clone());
        out.info.firmware = out.raw.text("modelVersion").or_else(|| out.raw.text("version")).unwrap_or_default();
        out.info.serial = out.raw.text("ssid").and_then(|s| s.split_once('-').map(|(_, mac)| mac.to_owned())).unwrap_or_default();
        Ok(out)
    }

    fn order(&self, key: &str, value: &str) -> Result<()> {
        let path = format!("/protocal.csp?{}", query(&[("fname", "net"), ("opt", "iot_conf"), ("function", "set"), (key, value)]));
        self.http.get(&path).send()?.good().map(drop)
    }

    fn ask(&mut self) -> Result<()> {
        // it only brings its numbers up to date when told so
        self.order("ReqPrinterPara", "1")?;
        let reply = self.http.get("/protocal.csp?fname=Info&opt=main&function=get").send()?.good()?;
        self.raw = reply
            .json()
            .map_err(|_| Error::new(Kind::WrongPrinter).say("The device at this address does not answer like a Creality Wi-Fi box."))?;
        self.status = status(&self.raw);
        Ok(())
    }

    fn until(&mut self, wait: Duration, done: impl Fn(&Status) -> bool, failed: &'static str) -> Result<()> {
        let end = Instant::now() + wait;
        loop {
            self.ask()?;
            if done(&self.status) {
                return Ok(());
            }
            if Instant::now() > end {
                return Err(Error::new(Kind::Refused).say(failed).hint("Look at the screen of the printer."));
            }
            self.http.net.stop.wait(self.http.net.limits.poll / 2)?;
        }
    }
}

/// The status in common words.
fn status(raw: &Value) -> Status {
    let mut out = Status::default();
    let percent = raw.num("printProgress");
    out.state = if raw.int("connect").is_some_and(|c| c != 1) {
        State::Offline
    } else {
        match raw.int("state") {
            Some(0) => State::Idle,
            Some(1) if percent.unwrap_or(0.0) <= 0.0 => State::Preparing,
            Some(1) => State::Printing,
            Some(2) => State::Finished,
            Some(3) => State::Failed,
            Some(4) => State::Stopped,
            Some(5) => State::Paused,
            Some(_) => State::Busy,
            None => State::Unknown,
        }
    };
    let file = raw.raw("print").unwrap_or_default();
    if !file.is_empty() && !matches!(out.state, State::Idle | State::Offline | State::Unknown) {
        let mut job = Job::of(file);
        let seconds = |key: &str| raw.int(key).and_then(|t| u64::try_from(t).ok());
        job.percent = percent;
        job.elapsed = seconds("printJobTime");
        job.left = seconds("printLeftTime").filter(|t| *t > 0 && out.state.has_job());
        out.job = Some(job);
    }
    out.nozzles = Heat::new(raw.num("nozzleTemp"), raw.num("nozzleTemp2"), None).known().into_iter().collect();
    out.bed = Heat::new(raw.num("bedTemp"), raw.num("bedTemp2"), None).known();
    out.speed = raw.int("curFeedratePct").and_then(|s| u16::try_from(s).ok()).filter(|s| *s > 0);
    if out.state == State::Offline {
        out.problems.push(Problem {
            code: "cable".into(),
            text: "The Wi-Fi box has no connection to the printer. Check its cable and switch the printer on.".into(),
            ..Problem::default()
        });
        out.can = vec![Can::Upload];
        return out;
    }
    out.can = vec![Can::Upload, Can::Start, Can::Pause, Can::Stop, Can::Nozzle, Can::Bed, Can::Speed];
    out
}

impl Link for CrealityBox {
    fn info(&self) -> &Info {
        &self.info
    }

    fn status(&self) -> &Status {
        &self.status
    }

    fn step(&mut self) -> Result<Duration> {
        self.ask()?;
        Ok(self.http.net.limits.poll)
    }

    fn act(&mut self, action: &Action) -> Result<()> {
        let wait = Duration::from_secs(20);
        match action {
            Action::Pause => {
                self.order("pause", "1")?;
                self.until(wait, |s| s.state == State::Paused || !s.state.has_job(), "The printer did not pause.")
            }
            Action::Resume => {
                self.order("pause", "0")?;
                self.until(wait, |s| s.state != State::Paused, "The printer did not go on.")
            }
            Action::Stop => {
                self.order("stop", "1")?;
                self.until(wait, |s| !s.state.has_job(), "The printer did not stop.")
            }
            Action::Start { file, .. } => {
                let path = if file.starts_with('/') { file.clone() } else { format!("{FOLDER}{file}") };
                self.order("print", &path)?;
                self.until(Duration::from_secs(40), |s| s.state.has_job(), "The printer did not start the print.")
            }
            Action::Nozzle { degrees, .. } => self.order("nozzleTemp2", &format!("{degrees:.0}")),
            Action::Bed { degrees } => self.order("bedTemp2", &format!("{degrees:.0}")),
            Action::Speed { percent } => self.order("setFeedratePct", &percent.to_string()),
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
        Ok(Box::new(Sender { net, host: self.http.place.host.clone(), port: self.ftp_port }))
    }

    fn camera(&mut self, _: Net) -> Result<Camera> {
        Err(super::no_camera())
    }
}

struct Sender {
    net: Net,
    host: String,
    port: u16,
}

impl Sender {
    fn ftp(&self, net: &Net) -> Result<Ftp> {
        Ftp::open(net, &self.host, self.port, None, "anonymous", &Secret::new("printers"))
    }
}

impl Uploader for Sender {
    fn name(&self, wanted: &str) -> String {
        safe_name(wanted, plain_letter, 60)
    }

    fn send(&mut self, file: &mut LocalFile, name: &str, _: Option<&Options>, told: &mut dyn FnMut(u64)) -> Result<Sent> {
        if split_name(name).1 != ".gcode" {
            return Err(wrong_sort("This printer needs a .gcode file."));
        }
        let mut ftp = self.ftp(&self.net)?;
        let size = file.size;
        let feed = Feed { before: Vec::new(), file: &mut file.file, from: 0, size, after: Vec::new(), told };
        ftp.upload(&format!("{FTP_FOLDER}{name}"), feed)?;
        ftp.close();
        Ok(Sent { file: name.to_owned(), started: false })
    }

    fn clean_up(&mut self, net: &Net, name: &str) {
        if let Ok(mut ftp) = self.ftp(net) {
            let _ = ftp.delete(&format!("{FTP_FOLDER}{name}"));
            ftp.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_print() {
        let raw = json!({"model": "Ender-3 S1 ", "ssid": "Creality-AABBCC", "connect": 1, "state": 1, "print": "/media/mmcblk0p1/creality/gztemp/box.gcode", "printProgress": 30, "printLeftTime": 600, "printJobTime": 200,
            "nozzleTemp": 200, "nozzleTemp2": 205, "bedTemp": "59.5", "bedTemp2": 60, "curFeedratePct": 100});
        let s = status(&raw);
        let job = s.job.unwrap();
        assert_eq!((s.state, job.name.as_str(), job.percent, job.left), (State::Printing, "box", Some(30.0), Some(600)));
        assert_eq!((s.nozzles[0].target, s.bed.unwrap().now), (Some(205.0), Some(59.5)));
        let state = |change: Value| {
            let mut raw = raw.clone();
            crate::json::merge(&mut raw, change);
            status(&raw)
        };
        assert_eq!(state(json!({"state": 5})).state, State::Paused);
        assert_eq!(state(json!({"state": 1, "printProgress": 0})).state, State::Preparing);
        let off = state(json!({"connect": 0}));
        assert_eq!((off.state, off.can.as_slice(), off.problems.len()), (State::Offline, &[Can::Upload][..], 1));
        assert_eq!(status(&json!("x")).state, State::Unknown);
    }
}
