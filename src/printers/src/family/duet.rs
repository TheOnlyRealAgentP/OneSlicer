//! Printers with a Duet board or RepRapFirmware 3, with or without a small computer beside the board.

use super::{Link, LocalFile, Sent, Uploader, safe_name, split_name, wrong_sort};
use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::json::{self, Look};
use crate::model::{Action, Can, Heat, Info, Job, Options, Problem, State, Status, Storage, Target};
use crate::net::Net;
use crate::net::http::{Feed, Http, Login, Reply};
use crate::net::url::{self, query};
use crate::secret::Secret;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const FOLDER: &str = "0:/gcodes/";
/// The parts of the printer's model that are asked for whole when they changed.
const PARTS: [&str; 7] = ["boards", "heat", "job", "network", "state", "tools", "volumes"];

/// The board itself, or the program on a small computer in front of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Board,
    Computer,
}

pub struct Duet {
    http: Http,
    way: Way,
    raw: Value,
    /// Counters of the printer that tell which parts changed.
    seen: Value,
    info: Info,
    status: Status,
    /// The board forgets us after a few seconds without a question.
    asked: Instant,
}

/// Signs in. The printer gives a number that goes with every question.
fn sign_in(target: &Target, net: &Net) -> Result<(Http, Way)> {
    let mut http = Http::new(net.clone(), target.address.clone(), Login::None);
    let password = target.login.password.expose();
    // the usual word when no password was set
    let password = if password.is_empty() { "reprap" } else { password };
    let reply = http.get(&format!("/rr_connect?{}&sessionKey=yes", query(&[("password", password)]))).send()?;
    if let Some(place) = &reply.moved {
        http.place = place.clone();
    }
    let answer = if reply.ok() { reply.json().unwrap_or(Value::Null) } else { Value::Null };
    if let Some(error) = answer.int("err") {
        return match error {
            0 => {
                if let Some(key) = answer.text("sessionKey") {
                    http.login = Login::Header("X-Session-Key", Secret::new(key));
                }
                Ok((http, Way::Board))
            }
            1 => Err(wrong_password()),
            2 => Err(Error::new(Kind::Busy)
                .say("Too many programs are connected to the printer.")
                .hint("Close other programs and web pages that use this printer and try again.")),
            _ => Err(Error::new(Kind::Refused).detail(format!("rr_connect: {error}"))),
        };
    }
    if reply.status == 503 {
        return Err(Error::new(Kind::Busy).detail("HTTP 503"));
    }
    let reply = http.get(&format!("/machine/connect?{}", query(&[("password", password)]))).send()?;
    match reply.status {
        200..=299 => {
            if let Some(key) = reply.json().ok().and_then(|v| v.text("sessionKey")) {
                http.login = Login::Header("X-Session-Key", Secret::new(key));
            }
            Ok((http, Way::Computer))
        }
        401 | 403 => Err(wrong_password()),
        502 | 503 => {
            Err(Error::new(Kind::Busy).say("The small computer answers, but the board behind it does not.").hint("Restart the printer."))
        }
        _ => Err(Error::new(Kind::WrongPrinter).say("No Duet answers at this address.").detail(format!("HTTP {}", reply.status))),
    }
}

fn wrong_password() -> Error {
    Error::new(Kind::Secret).say("The password for the printer is wrong.").hint("It is set in the printer's config.g with M551.")
}

/// 401 later on means that the printer has forgotten us, which only needs a new start.
fn checked(reply: Reply) -> Result<Reply> {
    match reply.status {
        401 | 403 => Err(Error::new(Kind::Lost).detail("the session is over")),
        503 => Err(Error::new(Kind::Busy).detail("HTTP 503")),
        _ => reply.good(),
    }
}

impl Duet {
    pub fn open(target: &Target, net: &Net) -> Result<Self> {
        let (http, way) = sign_in(target, net)?;
        let info = Info { web: http.place.text(), ..Info::default() };
        let mut out = Self { http, way, raw: json!({}), seen: json!({}), info, status: Status::default(), asked: Instant::now() };
        out.ask()?;
        Ok(out)
    }

    fn get(&mut self, path: &str) -> Result<Value> {
        // a board that is short of memory says so and is fine again a moment later
        for pause in [100, 300, 900] {
            match self.http.get(path).send().and_then(checked) {
                Err(e) if e.kind == Kind::Busy => self.http.net.stop.wait(Duration::from_millis(pause))?,
                out => {
                    self.asked = Instant::now();
                    return out?.json();
                }
            }
        }
        checked(self.http.get(path).send()?)?.json()
    }

    fn ask(&mut self) -> Result<()> {
        if self.way == Way::Computer {
            self.raw = self.get("/machine/status")?;
        } else {
            let live = match self.get("/rr_model?key=&flags=fn") {
                Err(e) if e.kind == Kind::NotFound => {
                    return Err(Error::new(Kind::Unsupported)
                        .say("The firmware of the printer is too old.")
                        .hint("Update RepRapFirmware to version 3 or newer."));
                }
                out => out?,
            };
            let live = live.at("result").clone();
            let seqs = live.at("seqs").clone();
            overlay(&mut self.raw, live);
            for part in PARTS {
                if self.raw.at(part).is_null() || seqs.at(part) != self.seen.at(part) {
                    let whole = self.get(&format!("/rr_model?key={part}&flags=vn"))?;
                    self.raw[part] = whole.at("result").clone();
                    self.seen[part] = seqs.at(part).clone();
                }
            }
        }
        self.info.name = self.raw.text("network.name").or_else(|| self.raw.text("network.hostname")).unwrap_or_else(|| "Duet".into());
        self.info.model = self.raw.text("boards.0.name").unwrap_or_else(|| "RepRapFirmware".into());
        self.info.firmware = self.raw.text("boards.0.firmwareVersion").unwrap_or_default();
        self.info.serial = self.raw.text("boards.0.uniqueId").unwrap_or_default();
        self.status = status(&self.raw);
        Ok(())
    }

    fn code(&mut self, code: &str) -> Result<()> {
        let reply = match self.way {
            Way::Board => self.http.get(&format!("/rr_gcode?{}", query(&[("gcode", code)]))).send()?,
            // answers when the code is done, which may take a while
            Way::Computer => {
                self.http.post("/machine/code").wait(Duration::from_secs(60)).bytes("text/plain", code.as_bytes().to_vec()).send()?
            }
        };
        let words = checked(reply)?.text();
        if self.way == Way::Computer && words.trim_start().starts_with("Error") {
            return Err(Error::new(Kind::Refused).detail(json::clean(&words)));
        }
        Ok(())
    }

    /// Asks until `done` or the time is over.
    fn until(&mut self, wait: Duration, done: impl Fn(&Status) -> bool) -> Result<bool> {
        let end = Instant::now() + wait;
        loop {
            self.ask()?;
            if done(&self.status) {
                return Ok(true);
            }
            if Instant::now() > end {
                return Ok(false);
            }
            self.http.net.stop.wait(self.http.net.limits.poll / 4)?;
        }
    }
}

/// Puts live values over known ones, also inside lists, place by place.
fn overlay(base: &mut Value, change: Value) {
    match (base, change) {
        (Value::Object(base), Value::Object(change)) => {
            for (key, value) in change {
                let room = base.len() < 1000;
                match base.get_mut(&key) {
                    Some(old) => overlay(old, value),
                    None if room => {
                        base.insert(key, value);
                    }
                    None => {}
                }
            }
        }
        (Value::Array(base), Value::Array(change)) if base.len() == change.len() => {
            base.iter_mut().zip(change).for_each(|(old, new)| overlay(old, new));
        }
        (base, change) => *base = change,
    }
}

/// The status in common words, from the printer's own model of itself.
fn status(raw: &Value) -> Status {
    let mut out = Status::default();
    let word = raw.raw("state.status").unwrap_or_default();
    let job = raw.at("job");
    let last = job.text("lastFileName").is_some();
    out.state = match word {
        "idle" if last && job.flag("lastFileCancelled") == Some(true) => State::Stopped,
        "idle" if last && job.flag("lastFileAborted") == Some(true) => State::Failed,
        "idle" if last => State::Finished,
        "idle" => State::Idle,
        "processing" | "simulating" if job.num("duration").unwrap_or(0.0) <= 0.0 => State::Preparing,
        "processing" | "simulating" => State::Printing,
        "pausing" => State::Pausing,
        "paused" | "held" => State::Paused,
        "resuming" => State::Resuming,
        "cancelling" => State::Stopping,
        "busy" | "starting" | "updating" => State::Busy,
        // while printing with several tools
        "changingTool" if job.raw("file.fileName").is_some() => State::Printing,
        "changingTool" => State::Busy,
        "halted" => State::Failed,
        "off" | "disconnected" => State::Offline,
        _ => State::Unknown,
    };
    let file = job.raw("file.fileName").filter(|_| out.state.has_job()).or_else(|| job.raw("lastFileName"));
    if let Some(file) = file.filter(|f| !f.is_empty()) {
        let mut one = Job::of(file);
        if out.state.has_job() {
            let part =
                job.num("filePosition").zip(job.num("file.size")).filter(|(_, size)| *size > 0.0).map(|(at, size)| at / size * 100.0);
            one.percent = part;
            let count = |path: &str| job.int(path).and_then(|l| u32::try_from(l).ok());
            one.layer = count("layer");
            one.layers = count("file.numLayers").filter(|l| *l > 0);
            let seconds = |path: &str| job.num(path).filter(|t| *t >= 0.0).map(|t| t as u64);
            one.elapsed = seconds("duration");
            one.left = seconds("timesLeft.slicer").or_else(|| seconds("timesLeft.file")).or_else(|| seconds("timesLeft.filament"));
        } else if out.state == State::Finished {
            one.percent = Some(100.0);
        }
        out.job = Some(one);
    }
    let heaters = raw.list("heat.heaters");
    let heat = |index: Option<i64>| {
        let heater = heaters.get(usize::try_from(index?).ok()?)?;
        let target = match heater.raw("state") {
            Some("standby") => heater.num("standby"),
            Some("off") => Some(0.0),
            _ => heater.num("active"),
        };
        Heat::new(heater.num("current"), target, heater.num("max").filter(|m| *m < 500.0)).known()
    };
    let mut seen = Vec::new();
    for tool in raw.list("tools").iter().take(16) {
        let index = tool.int("heaters.0");
        if index.is_some() && !seen.contains(&index) {
            seen.push(index);
            out.nozzles.extend(heat(index));
        }
    }
    let first = |list: &str| raw.list(list).iter().filter_map(json::integer).find(|i| *i >= 0);
    out.bed = heat(first("heat.bedHeaters"));
    out.chamber = heat(first("heat.chamberHeaters"));
    out.speed = raw.num("move.speedFactor").filter(|f| *f > 0.0 && *f < 100.0).map(|f| (f * 100.0).round() as u16);
    if let Some(card) = raw.list("volumes").first() {
        let size = |key: &str| card.int(key).and_then(|b| u64::try_from(b).ok());
        out.storage = Some(Storage {
            free: size("freeSpace"),
            total: size("partitionSize").or_else(|| size("capacity")),
            missing: card.flag("mounted") == Some(false),
        });
    }
    if word == "halted" {
        out.problems.push(Problem {
            code: "halted".into(),
            text: "The printer was stopped by an emergency stop and has to be restarted.".into(),
            ..Problem::default()
        });
    }
    if let Some(words) = raw.text("state.messageBox.message") {
        out.problems.push(Problem { code: "message".into(), text: words, mild: true, ..Problem::default() });
    }
    out.can = vec![Can::Upload, Can::Start, Can::Pause, Can::Stop, Can::Nozzle, Can::Speed];
    if out.bed.is_some() {
        out.can.push(Can::Bed);
    }
    if out.chamber.is_some() {
        out.can.push(Can::Chamber);
    }
    if word == "halted" {
        out.can = vec![Can::ClearProblem];
    }
    out
}

/// A name inside quotes, the way RepRapFirmware reads it.
fn quoted(path: &str) -> String {
    let path = if path.contains(":/") || path.starts_with('/') { path.to_owned() } else { format!("{FOLDER}{path}") };
    format!("\"{}\"", path.replace('"', "\"\"").replace('\'', "''"))
}

impl Link for Duet {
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
        let long = Duration::from_secs(60);
        match action {
            Action::Pause => {
                self.code("M25")?;
                if !self.until(long, |s| matches!(s.state, State::Pausing | State::Paused) || !s.state.has_job())? {
                    return Err(Error::new(Kind::Refused).say("The printer did not pause."));
                }
            }
            Action::Resume => {
                self.code("M24")?;
                self.until(Duration::from_secs(10), |s| s.state != State::Paused)?;
            }
            Action::Stop => {
                // only a paused print can be canceled
                if self.status.state != State::Paused {
                    self.code("M25")?;
                    if !self.until(long, |s| s.state == State::Paused || !s.state.has_job())? {
                        return Err(Error::new(Kind::Refused)
                            .say("The printer did not stop.")
                            .hint("Try again, or stop it at the printer."));
                    }
                }
                if self.status.state.has_job() {
                    self.code("M0")?;
                    self.until(Duration::from_secs(10), |s| !s.state.has_job())?;
                }
            }
            Action::Start { file, .. } => {
                self.code(&format!("M32 {}", quoted(file)))?;
                if !self.until(Duration::from_secs(20), |s| s.state.has_job())? {
                    return Err(Error::new(Kind::Refused)
                        .say("The printer did not start the print.")
                        .hint("Look at its screen or web page, it may show the reason."));
                }
            }
            Action::Nozzle { index, degrees } => {
                if *index >= self.status.nozzles.len().max(1) {
                    return Err(Error::new(Kind::Argument).detail("no such nozzle"));
                }
                self.code(&format!("M104 T{index} S{degrees:.0}"))?;
            }
            Action::Bed { degrees } => self.code(&format!("M140 S{degrees:.0}"))?,
            Action::Chamber { degrees } => self.code(&format!("M141 S{degrees:.0}"))?,
            Action::Speed { percent } => self.code(&format!("M220 S{percent}"))?,
            Action::ClearProblem if self.raw.raw("state.status") == Some("halted") => self.code("M999")?,
            Action::ClearProblem => self.code("M292 P0")?,
            Action::Refresh => {
                self.seen = json!({});
                self.ask()?;
            }
            Action::Light { .. }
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
            | Action::Home { .. } => {
                return Err(super::unsupported());
            }
        }
        Ok(())
    }

    fn uploader(&self, net: Net) -> Result<Box<dyn Uploader>> {
        if self.status.storage.is_some_and(|s| s.missing) {
            return Err(Error::new(Kind::Storage));
        }
        Ok(Box::new(Sender { http: Http::new(net, self.http.place.clone(), self.http.login.clone()), way: self.way }))
    }

    fn camera(&mut self, _: Net) -> Result<Camera> {
        Err(super::no_camera())
    }

    fn close(self: Box<Self>) {
        let path = if self.way == Way::Board { "/rr_disconnect" } else { "/machine/disconnect" };
        // frees the place for the next program; not worth waiting for
        let _ = self.http.get(path).wait(Duration::from_secs(1)).send();
    }
}

struct Sender {
    http: Http,
    way: Way,
}

impl Uploader for Sender {
    fn name(&self, wanted: &str) -> String {
        safe_name(wanted, |c| c.is_ascii_alphanumeric() || "-_.+() ".contains(c), 100)
    }

    fn send(&mut self, file: &mut LocalFile, name: &str, _: Option<&Options>, told: &mut dyn FnMut(u64)) -> Result<Sent> {
        if !matches!(split_name(name).1, ".gcode" | ".g" | ".gco") {
            return Err(wrong_sort("This printer needs a .gcode file."));
        }
        let path = format!("{FOLDER}{name}");
        let size = file.size;
        let sum = if self.way == Way::Board { file.crc32(&self.http.net)? } else { String::new() };
        let feed = Feed { before: Vec::new(), file: &mut file.file, from: 0, size, after: Vec::new(), told };
        let request = match self.way {
            Way::Board => self.http.post(&format!("/rr_upload?{}", query(&[("name", &path), ("crc32", &sum)]))),
            Way::Computer => self.http.request("PUT", &format!("/machine/file/gcodes/{}", url::encode(name))),
        };
        let reply = request.header("Content-Type", "application/octet-stream").wait(self.http.net.limits.digest).file(feed).send()?;
        let reply = checked(reply)?;
        if self.way == Way::Board && reply.json().ok().and_then(|v| v.int("err")) != Some(0) {
            // it only says that something went wrong: no room or a broken transfer
            return Err(Error::new(Kind::Refused)
                .say("The printer could not save the file.")
                .hint("Check that there is room on its card, then send it again.")
                .detail(reply.words()));
        }
        Ok(Sent { file: path, started: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn printing() -> Value {
        json!({
            "boards": [{"name": "Duet 3 Mini5plus", "firmwareVersion": "3.5.4", "uniqueId": "ABC"}],
            "heat": {"bedHeaters": [0, -1], "chamberHeaters": [-1], "heaters": [
                {"active": 60, "current": 59.9, "standby": 0, "state": "active", "max": 110},
                {"active": 210, "current": 150.1, "standby": 150, "state": "standby", "max": 285}
            ]},
            "job": {"duration": 100, "filePosition": 250, "layer": 3, "file": {"fileName": "0:/gcodes/box.gcode", "size": 1000, "numLayers": 50}, "timesLeft": {"file": 300, "slicer": 280}, "lastFileName": "0:/gcodes/old.gcode"},
            "move": {"speedFactor": 1.2}, "network": {"name": "My Duet"}, "state": {"status": "processing"},
            "tools": [{"number": 0, "heaters": [1], "active": [210]}, null, {"number": 2, "heaters": [1]}],
            "volumes": [{"freeSpace": 1000, "partitionSize": 5000, "mounted": true}]
        })
    }

    #[test]
    fn a_print() {
        let s = status(&printing());
        let job = s.job.unwrap();
        assert_eq!(
            (s.state, job.name.as_str(), job.percent, job.layer, job.layers, job.left),
            (State::Printing, "box", Some(25.0), Some(3), Some(50), Some(280))
        );
        assert_eq!(s.nozzles, [Heat { now: Some(150.1), target: Some(150.0), max: Some(285.0) }]);
        assert_eq!((s.bed.unwrap().target, s.chamber, s.speed), (Some(60.0), None, Some(120)));
        assert_eq!(s.storage, Some(Storage { free: Some(1000), total: Some(5000), missing: false }));
        let with = |word: &str| {
            let mut raw = printing();
            raw["state"]["status"] = json!(word);
            status(&raw).state
        };
        assert_eq!(
            [with("paused"), with("idle"), with("changingTool"), with("off"), with("new")],
            [State::Paused, State::Finished, State::Printing, State::Offline, State::Unknown]
        );
        let mut raw = printing();
        raw["state"] = json!({"status": "idle"});
        raw["job"] = json!({"lastFileName": "x.g", "lastFileCancelled": true});
        assert_eq!(status(&raw).state, State::Stopped);
        raw["state"] = json!({"status": "halted"});
        assert_eq!(status(&raw).can, [Can::ClearProblem]);
    }

    #[test]
    fn live_values_go_into_lists() {
        let mut raw = printing();
        overlay(
            &mut raw,
            json!({"heat": {"heaters": [{"current": 61}, {"current": 160}]}, "job": {"filePosition": 500}, "tools": [{}, null, {}]}),
        );
        assert_eq!((raw.num("heat.heaters.1.current"), raw.num("heat.heaters.1.max")), (Some(160.0), Some(285.0)));
        assert_eq!(status(&raw).job.unwrap().percent, Some(50.0));
        overlay(&mut raw, json!({"heat": {"heaters": [{"current": 61}]}}));
        assert_eq!(raw.list("heat.heaters").len(), 1);
        assert!(status(&raw).nozzles.is_empty());
    }

    #[test]
    fn names_in_quotes() {
        assert_eq!(quoted("a.gcode"), "\"0:/gcodes/a.gcode\"");
        assert_eq!(quoted("0:/gcodes/it's \"x\".g"), "\"0:/gcodes/it''s \"\"x\"\".g\"");
    }
}
