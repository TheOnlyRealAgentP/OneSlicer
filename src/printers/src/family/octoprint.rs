//! OctoPrint, the well-known program on a small computer beside the printer. It is asked every few seconds.

use super::{Link, LocalFile, Sent, Uploader, safe_name};
use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::json::Look;
use crate::model::{Action, CameraKind, Can, Heat, Info, Job, Options, Problem, State, Status, Storage, Target};
use crate::net::Net;
use crate::net::http::{Feed, Http, Login, Reply};
use crate::net::url::{self, Place};
use crate::secret::Secret;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const FILES_MAX: usize = 32 << 20;

pub struct OctoPrint {
    http: Http,
    info: Info,
    status: Status,
    free: Option<Storage>,
    camera: Option<(CameraKind, String)>,
    looked: Instant,
    camera_port: Option<u16>,
}

/// Finds the program: usual ports are 80 (OctoPi) and 5000.
fn door(target: &Target, net: &Net, login: Login) -> Result<(Http, Value)> {
    let given = &target.address;
    let ports = match given.port {
        Some(port) => vec![port],
        None if given.tls => vec![443],
        None => vec![target.port("http", 80), target.port("octoprint", 5000)],
    };
    let mut problem = None;
    for port in ports {
        let mut http = Http::new(net.clone(), Place { port: Some(port), ..given.clone() }, login.clone());
        let reply = match http.get("/api/version").send() {
            Ok(reply) => reply,
            Err(e) if matches!(e.kind, Kind::Canceled | Kind::Certificate | Kind::Argument) => return Err(e),
            Err(e) => {
                problem.get_or_insert(e);
                continue;
            }
        };
        if let Some(place) = &reply.moved {
            http.place = place.clone();
        }
        if matches!(reply.status, 401 | 403) {
            return Err(who_is_it(&reply));
        }
        match reply.good().and_then(|r| r.json()) {
            Ok(version) if version.has("server") || version.has("api") => return Ok((http, version)),
            _ => problem = Some(Error::new(Kind::WrongPrinter).say("OctoPrint does not answer at this address.")),
        }
    }
    Err(problem.unwrap_or_default())
}

fn who_is_it(reply: &Reply) -> Error {
    if reply.header("WWW-Authenticate").is_some_and(|w| w.to_lowercase().starts_with("digest")) {
        return other("prusalink", "This is a Prusa printer with PrusaLink, not OctoPrint.");
    }
    Error::new(Kind::Secret)
        .say("OctoPrint does not know this key.")
        .hint("In OctoPrint open Settings, Application Keys, and make a key for this app.")
        .detail(format!("HTTP {}", reply.status))
}

/// The app can switch to the right family by itself.
fn other(family: &str, text: &'static str) -> Error {
    Error::new(Kind::WrongPrinter).say(text).hint("Choose the right kind of printer.").extra(json!({"family": family}))
}

impl OctoPrint {
    pub fn open(target: &Target, net: &Net) -> Result<Self> {
        if target.login.key.is_empty() {
            return Err(Error::new(Kind::Secret).say("The key for OctoPrint is missing.").hint(target.family.help()));
        }
        let (http, version) = door(target, net, Login::Header("X-Api-Key", target.login.key.clone()))?;
        let text = version.text("text").unwrap_or_default();
        if text.contains("Moonraker") {
            return Err(other("moonraker", "This printer runs Klipper with Moonraker, not OctoPrint."));
        }
        if text.starts_with("PrusaLink") {
            return Err(other("prusalink", "This is a Prusa printer with PrusaLink, not OctoPrint."));
        }
        let info = Info {
            name: "OctoPrint".into(),
            model: "OctoPrint".into(),
            firmware: version.text("server").unwrap_or_default(),
            web: http.place.text(),
            ..Info::default()
        };
        let mut out = Self {
            http,
            info,
            status: Status::default(),
            free: None,
            camera: None,
            looked: Instant::now(),
            camera_port: target.ports.get("camera").copied(),
        };
        out.settings()?;
        out.storage()?;
        out.ask()?;
        Ok(out)
    }

    /// Name and camera. Keys may not be allowed to see this, then it stays unknown.
    fn settings(&mut self) -> Result<()> {
        let Some(settings) = self.maybe("/api/settings", 8 << 20)? else { return Ok(()) };
        if let Some(name) = settings.text("appearance.name") {
            self.info.name = name;
        }
        self.camera = camera_of(&settings);
        Ok(())
    }

    fn storage(&mut self) -> Result<()> {
        self.looked = Instant::now();
        if let Some(files) = self.maybe("/api/files/local?recursive=false", FILES_MAX)? {
            let size = |key: &str| files.int(key).and_then(|b| u64::try_from(b).ok());
            self.free = Some(Storage { free: size("free"), total: size("total"), missing: false });
        }
        Ok(())
    }

    /// A question whose answer is nice to have.
    fn maybe(&self, path: &str, max: usize) -> Result<Option<Value>> {
        match self.http.get(path).max(max).send() {
            Ok(reply) => Ok(reply.good().and_then(|r| r.json()).ok()),
            // too large or odd: do without
            Err(e) if e.kind == Kind::Protocol => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn ask(&mut self) -> Result<()> {
        let printer = self.http.get("/api/printer?exclude=sd").send()?;
        let printer = match printer.status {
            // the program is there, the printer is not connected to it
            409 => Value::Null,
            401 | 403 => return Err(who_is_it(&printer)),
            _ => printer.good()?.json()?,
        };
        let job = self.http.get("/api/job").send()?.good()?.json()?;
        self.status = status(&printer, &job);
        self.status.storage = self.free;
        self.status.camera = self.camera.as_ref().map_or(CameraKind::None, |(kind, _)| *kind);
        Ok(())
    }

    fn order(&self, path: &str, body: Value) -> Result<()> {
        let reply = self.http.post(path).json(&body).send()?;
        if reply.status == 409 {
            return Err(Error::new(Kind::Busy).say("The printer cannot do that right now.").detail(reply.words()));
        }
        reply.good().map(drop)
    }
}

/// The first camera address that this library can fetch.
fn camera_of(settings: &Value) -> Option<(CameraKind, String)> {
    if settings.flag("webcam.webcamEnabled") == Some(false) {
        return None;
    }
    for (path, kind) in [
        ("webcam.streamUrl", CameraKind::Pictures),
        ("plugins.classicwebcam.stream", CameraKind::Pictures),
        ("webcam.snapshotUrl", CameraKind::Snapshots),
        ("plugins.classicwebcam.snapshot", CameraKind::Snapshots),
    ] {
        if let Some(address) = settings.raw(path).map(str::trim).filter(|a| !a.is_empty()) {
            let lower = address.to_lowercase();
            let playable =
                !lower.contains(".m3u8") && !lower.contains(".mp4") && !lower.starts_with("webrtc") && !lower.starts_with("rtsp");
            // an address on the other computer itself means nothing here
            let ours = lower.contains("//127.0.0.1") || lower.contains("//localhost");
            if playable && !ours {
                return Some((kind, address.to_owned()));
            }
        }
    }
    None
}

/// The status in common words. `printer` is null when no printer is connected.
fn status(printer: &Value, job: &Value) -> Status {
    let mut out = Status::default();
    let flag = |name: &str| printer.at("state.flags").flag(name) == Some(true);
    let words = printer.text("state.text").or_else(|| job.text("state")).unwrap_or_default();
    let percent = job.num("progress.completion");
    out.state = if printer.is_null() || flag("closedOrError") {
        State::Offline
    } else if flag("cancelling") {
        State::Stopping
    } else if flag("pausing") {
        State::Pausing
    } else if flag("resuming") {
        State::Resuming
    } else if flag("paused") {
        State::Paused
    } else if flag("printing") || flag("finishing") {
        if job.num("progress.printTime").unwrap_or(0.0) <= 0.0 { State::Preparing } else { State::Printing }
    } else if percent.is_some_and(|p| p >= 100.0) {
        State::Finished
    } else if flag("ready") || flag("operational") {
        State::Idle
    } else {
        State::Unknown
    };
    let file = job.raw("job.file.path").or_else(|| job.raw("job.file.name")).unwrap_or_default();
    if !file.is_empty() && (out.state.has_job() || out.state == State::Finished) {
        let mut one = Job::of(file);
        let seconds = |path: &str| job.num(path).filter(|t| *t >= 0.0).map(|t| t as u64);
        if let Some(shown) = job.raw("job.file.display") {
            one.name = crate::model::short_name(shown);
        }
        one.percent = percent;
        one.elapsed = seconds("progress.printTime");
        one.left = seconds("progress.printTimeLeft").filter(|_| out.state.has_job());
        out.job = Some(one);
    }
    let heat = |name: &str| {
        let part = printer.at("temperature").key(name);
        Heat::new(part.num("actual"), part.num("target"), None).known()
    };
    out.nozzles = (0..16).map_while(|i| heat(&format!("tool{i}"))).collect();
    out.bed = heat("bed");
    out.chamber = heat("chamber");
    out.can = vec![Can::Upload];
    if out.state == State::Offline {
        let more = printer.text("state.error").unwrap_or(words);
        let more = if more.is_empty() { String::new() } else { format!(" ({more})") };
        out.problems.push(Problem {
            code: "connection".into(),
            text: format!("OctoPrint has no connection to the printer{more}. Switch the printer on, then connect it in OctoPrint."),
            ..Problem::default()
        });
        out.can.push(Can::ClearProblem);
    } else {
        out.can.extend([Can::Start, Can::Pause, Can::Stop, Can::Nozzle, Can::Speed]);
        if out.bed.is_some() {
            out.can.push(Can::Bed);
        }
        if out.chamber.is_some() {
            out.can.push(Can::Chamber);
        }
    }
    out
}

impl Link for OctoPrint {
    fn info(&self) -> &Info {
        &self.info
    }

    fn status(&self) -> &Status {
        &self.status
    }

    fn step(&mut self) -> Result<Duration> {
        self.ask()?;
        if self.looked.elapsed() > Duration::from_secs(600) {
            self.storage()?;
        }
        Ok(self.http.net.limits.poll)
    }

    fn act(&mut self, action: &Action) -> Result<()> {
        match action {
            Action::Pause => self.order("/api/job", json!({"command": "pause", "action": "pause"}))?,
            Action::Resume => self.order("/api/job", json!({"command": "pause", "action": "resume"}))?,
            Action::Stop => self.order("/api/job", json!({"command": "cancel"}))?,
            Action::Start { file, .. } => {
                self.order(
                    &format!("/api/files/local/{}", url::encode_path(file.trim_start_matches('/'))),
                    json!({"command": "select", "print": true}),
                )?;
            }
            Action::Nozzle { index, degrees } => {
                let mut targets = json!({});
                targets[format!("tool{index}")] = json!(degrees.round() as i64);
                self.order("/api/printer/tool", json!({"command": "target", "targets": targets}))?;
            }
            Action::Bed { degrees } => self.order("/api/printer/bed", json!({"command": "target", "target": degrees.round() as i64}))?,
            Action::Chamber { degrees } => {
                self.order("/api/printer/chamber", json!({"command": "target", "target": degrees.round() as i64}))?
            }
            Action::Speed { percent } => self.order("/api/printer/printhead", json!({"command": "feedrate", "factor": percent}))?,
            // the only problem known here is the missing connection
            Action::ClearProblem => self.order("/api/connection", json!({"command": "connect"}))?,
            Action::Refresh => self.storage()?,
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
        self.ask()
    }

    fn uploader(&self, net: Net) -> Result<Box<dyn Uploader>> {
        Ok(Box::new(Sender { http: Http::new(net, self.http.place.clone(), self.http.login.clone()) }))
    }

    fn camera(&mut self, net: Net) -> Result<Camera> {
        let (kind, address) = self.camera.clone().ok_or_else(super::no_camera)?;
        let (place, path) = seen_from(&self.http.place, &address, self.camera_port)?;
        // the camera may be another device, it must not see the key
        let http = Http::new(net, place, Login::None);
        Ok(match kind {
            CameraKind::Pictures => Camera::Stream { http, path },
            _ => Camera::Snapshots { http, path, every: Duration::from_secs(1) },
        })
    }
}

/// An address from a web page as seen from this page.
pub(super) fn seen_from(page: &Place, address: &str, port: Option<u16>) -> Result<(Place, String)> {
    let wrong = || Error::new(Kind::Unsupported).say("The address of the camera in the printer's settings is not usable.");
    let address = if let Some(rest) = address.strip_prefix("//") { format!("http://{rest}") } else { address.to_owned() };
    if !address.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(wrong());
    }
    if let Some((_, rest)) = address.split_once("://") {
        let place = Place::parse(&address).map_err(|_| wrong())?;
        let path = rest.find(['/', '?']).map_or("/", |cut| &rest[cut..]);
        let path = if path.starts_with('?') { format!("/{path}") } else { path.to_owned() };
        return Ok((Place { path: String::new(), ..place }, path));
    }
    let path = if address.starts_with('/') { address } else { format!("{}/{address}", page.path) };
    Ok((Place { path: String::new(), port: port.or(page.port), ..page.clone() }, path))
}

struct Sender {
    http: Http,
}

impl Uploader for Sender {
    fn name(&self, wanted: &str) -> String {
        safe_name(wanted, |c| super::plain_letter(c) || c == ' ', 150)
    }

    fn send(&mut self, file: &mut LocalFile, name: &str, start: Option<&Options>, told: &mut dyn FnMut(u64)) -> Result<Sent> {
        let size = file.size;
        let feed = Feed { before: Vec::new(), file: &mut file.file, from: 0, size, after: Vec::new(), told };
        let print = if start.is_some() { "true" } else { "false" };
        let reply = self
            .http
            .post("/api/files/local")
            .wait(self.http.net.limits.digest)
            .multipart(&[("select", print), ("print", print)], "file", name, feed)
            .send()?;
        match reply.status {
            409 => return Err(Error::new(Kind::Busy).say("OctoPrint is printing a file with this name.").detail(reply.words())),
            413 | 507 => return Err(Error::new(Kind::Full).detail(reply.words())),
            415 => return Err(super::wrong_sort("OctoPrint does not take this sort of file.")),
            _ => {}
        }
        let answer = reply.good()?.json()?;
        let path = answer.raw("files.local.path").or_else(|| answer.raw("files.local.name")).unwrap_or(name).to_owned();
        Ok(Sent { file: path, started: answer.flag("effectivePrint") == Some(true) })
    }
}

/// Lets the person allow this app inside OctoPrint instead of copying a key. `told` hears once where to click.
pub fn ask_key(target: &Target, net: &Net, app: &str, told: &mut dyn FnMut()) -> Result<Secret> {
    let mut http = None;
    let mut problem = None;
    let given = &target.address;
    let ports = match given.port {
        Some(port) => vec![port],
        None if given.tls => vec![443],
        None => vec![target.port("http", 80), target.port("octoprint", 5000)],
    };
    for port in ports {
        let mut one = Http::new(net.clone(), Place { port: Some(port), ..given.clone() }, Login::None);
        let reply = one.get("/plugin/appkeys/probe").send();
        match reply {
            Ok(reply) if reply.status == 204 => {
                one.place = reply.moved.unwrap_or(one.place);
                http = Some(one);
                break;
            }
            Ok(_) => {
                problem = Some(
                    Error::new(Kind::Unsupported)
                        .say("OctoPrint cannot be asked for a key here.")
                        .hint("Make a key in OctoPrint under Settings, Application Keys, and type it in."),
                )
            }
            Err(e) => {
                problem.get_or_insert(e);
            }
        }
    }
    let http = http.ok_or_else(|| problem.unwrap_or_default())?;
    let reply = http.post("/plugin/appkeys/request").json(&json!({"app": app})).send()?;
    let place = (reply.status == 201).then(|| reply.header("Location").map(str::to_owned)).flatten();
    let token = reply.json().ok().and_then(|v| v.text("app_token"));
    let path = match (place, token) {
        (_, Some(token)) => format!("/plugin/appkeys/request/{}", url::encode(&token)),
        (Some(place), None) => {
            let tail = place.rsplit('/').next().unwrap_or_default().to_owned();
            format!("/plugin/appkeys/request/{}", url::encode(&tail))
        }
        _ => return Err(reply.error()),
    };
    told();
    let end = Instant::now() + Duration::from_secs(300);
    loop {
        net.stop.wait(Duration::from_secs(1))?;
        let reply = http.get(&path).send()?;
        match reply.status {
            200 => {
                let answer = reply.json()?;
                let key = answer
                    .raw("api_key")
                    .filter(|k| !k.is_empty())
                    .ok_or_else(|| Error::new(Kind::Protocol).detail("no key in the answer"))?;
                return Ok(Secret::new(key));
            }
            202 if Instant::now() < end => {}
            202 => {
                return Err(Error::new(Kind::Timeout)
                    .say("Nobody answered the question in OctoPrint.")
                    .hint("Open OctoPrint in a browser and try again."));
            }
            404 => {
                return Err(Error::new(Kind::Refused)
                    .say("OctoPrint was told not to give a key.")
                    .hint("Try again and press Allow in OctoPrint."));
            }
            _ => return Err(reply.error()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn printer() -> Value {
        json!({
            "temperature": {"tool0": {"actual": 214.8, "target": 220.0, "offset": 0}, "tool1": {"actual": 25.3, "target": null, "offset": 0}, "bed": {"actual": 50.2, "target": 70.0, "offset": 5}},
            "state": {"text": "Printing", "flags": {"operational": true, "paused": false, "printing": true, "cancelling": false, "pausing": false, "sdReady": true, "error": false, "ready": false, "closedOrError": false}}
        })
    }

    fn job() -> Value {
        json!({
            "job": {"file": {"name": "whistle_v2.gcode", "display": "Whistle v2.gcode", "path": "a/whistle_v2.gcode", "origin": "local", "size": 1468987, "date": 1378847754}, "estimatedPrintTime": 8811},
            "progress": {"completion": 22.5, "filepos": 337942, "printTime": 276, "printTimeLeft": 912}, "state": "Printing"
        })
    }

    #[test]
    fn a_print() {
        let s = status(&printer(), &job());
        let one = s.job.unwrap();
        assert_eq!(
            (s.state, one.name.as_str(), one.percent, one.left, one.elapsed),
            (State::Printing, "Whistle v2", Some(22.5), Some(912), Some(276))
        );
        assert_eq!((s.nozzles.len(), s.bed.unwrap().target, s.chamber), (2, Some(70.0), None));
        let with = |flag: &str| {
            let mut p = printer();
            p["state"]["flags"][flag] = json!(true);
            status(&p, &job()).state
        };
        assert_eq!(
            [with("cancelling"), with("pausing"), with("paused"), with("closedOrError")],
            [State::Stopping, State::Pausing, State::Paused, State::Offline]
        );
    }

    #[test]
    fn no_printer_and_no_job() {
        let s = status(&Value::Null, &json!({"job": {"file": {"name": null}}, "progress": {}, "state": "Offline"}));
        assert_eq!((s.state, s.can.as_slice()), (State::Offline, &[Can::Upload, Can::ClearProblem][..]));
        assert!(s.problems[0].text.contains("(Offline)"));
        let mut p = printer();
        p["state"]["flags"]["printing"] = json!(false);
        p["state"]["flags"]["ready"] = json!(true);
        assert_eq!(status(&p, &json!({})).state, State::Idle);
        assert_eq!(status(&p, &json!({"job": {"file": {"path": "a.gcode"}}, "progress": {"completion": 100}})).state, State::Finished);
        assert_eq!(status(&json!([]), &json!(3)).state, State::Unknown);
    }

    #[test]
    fn cameras() {
        let find = |stream: &str, snapshot: &str| camera_of(&json!({"webcam": {"streamUrl": stream, "snapshotUrl": snapshot}}));
        assert_eq!(find("/webcam/?action=stream", "x"), Some((CameraKind::Pictures, "/webcam/?action=stream".into())));
        assert_eq!(find("/live/stream.m3u8", "http://127.0.0.1:8080/?action=snapshot"), None);
        assert_eq!(find("", "http://192.0.2.3/snap.jpg"), Some((CameraKind::Snapshots, "http://192.0.2.3/snap.jpg".into())));
        assert_eq!(camera_of(&json!({"webcam": {"webcamEnabled": false, "streamUrl": "/x"}})), None);
        let page = Place::parse("https://octopi.local/octo").unwrap();
        let go = |address: &str| seen_from(&page, address, None).map(|(p, path)| p.text() + &path).ok();
        assert_eq!(go("/webcam/?action=stream").as_deref(), Some("https://octopi.local/webcam/?action=stream"));
        assert_eq!(go("cam?x").as_deref(), Some("https://octopi.local/octo/cam?x"));
        assert_eq!(go("//192.0.2.4:81/a").as_deref(), Some("http://192.0.2.4:81/a"));
        assert_eq!((go("rtsp://x/y"), go("/a b")), (None, None));
    }
}
