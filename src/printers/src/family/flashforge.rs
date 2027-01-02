//! Flashforge printers of the newer sort: Adventurer 5M and 5M Pro, AD5X, Creator 5. Needs LAN-only mode, the serial
//! number and the check code, all three on the printer's screen. The printer is asked every few seconds.

use super::octoprint::seen_from;
use super::{Link, LocalFile, Sent, Uploader, plain_letter, safe_name, split_name, wrong_sort};
use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::json::{self, Look};
use crate::model::{Action, CameraKind, Can, Filled, Heat, Info, Job, Options, Problem, Slot, State, Status, Storage, Target};
use crate::net::Net;
use crate::net::http::{Feed, Http, Login, Reply};
use crate::net::url::Place;
use crate::secret::Secret;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const PORT: u16 = 8898;

pub struct Flashforge {
    http: Http,
    serial: String,
    code: Secret,
    raw: Value,
    info: Info,
    status: Status,
    camera_port: Option<u16>,
}

/// The printer always answers with HTTP 200 and says in `code` how it went.
fn verdict(answer: &Value) -> Result<()> {
    let words = answer.text("message").unwrap_or_default();
    let error = match answer.int("code") {
        Some(0) => return Ok(()),
        Some(1) => {
            Error::new(Kind::Secret).say("The serial number or the code is wrong.").hint("The printer shows both in its network settings.")
        }
        Some(-2) => Error::new(Kind::Locked)
            .hint("On the printer open the network settings and switch on LAN-only mode. On some versions it has to be restarted then."),
        Some(2) => Error::new(Kind::Busy),
        Some(3) => Error::new(Kind::NotFound),
        Some(_) if words.to_lowercase().contains("send file") => Error::new(Kind::Storage)
            .say("The printer could not save the file.")
            .hint("Check that there is room on it, then send the file again."),
        Some(_) => Error::new(Kind::Refused),
        None => Error::new(Kind::WrongPrinter).say("The device at this address does not answer like a Flashforge printer."),
    };
    Err(error.detail(words))
}

fn checked(reply: Reply) -> Result<Value> {
    let answer = reply.good()?.json()?;
    verdict(&answer)?;
    Ok(answer)
}

impl Flashforge {
    pub fn open(target: &Target, net: &Net) -> Result<Self> {
        let login = &target.login;
        if login.serial.trim().is_empty() || login.code.is_empty() {
            return Err(Error::new(Kind::Secret)
                .say("The serial number or the code of the printer is missing.")
                .hint(target.family.help()));
        }
        let place = Place { port: Some(target.port("http", PORT)), path: String::new(), ..target.address.clone() };
        let mut out = Self {
            http: Http::new(net.clone(), place, Login::None),
            serial: login.serial.trim().to_owned(),
            code: login.code.clone(),
            raw: Value::Null,
            info: Info { serial: login.serial.trim().to_owned(), ..Info::default() },
            status: Status::default(),
            camera_port: target.ports.get("camera").copied(),
        };
        out.ask()?;
        out.info.name = out.raw.text("name").unwrap_or_else(|| "Flashforge".into());
        out.info.model = model(&out.raw);
        out.info.firmware = out.raw.text("firmwareVersion").unwrap_or_default();
        Ok(out)
    }

    fn call(&self, path: &str, more: Value) -> Result<Value> {
        let mut body = json!({"serialNumber": self.serial, "checkCode": self.code.expose()});
        json::merge(&mut body, more);
        checked(self.http.post(path).json(&body).send()?)
    }

    fn control(&self, command: &str, args: Value) -> Result<()> {
        self.call("/control", json!({"payload": {"cmd": command, "args": args}})).map(drop)
    }

    fn ask(&mut self) -> Result<()> {
        self.raw = self.call("/detail", json!({}))?.at("detail").clone();
        self.status = status(&self.raw);
        Ok(())
    }

    /// The printer says yes to every order, whether it does it or not, so its state has to show it.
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
            self.http.net.stop.wait(self.http.net.limits.poll / 2)?;
        }
    }

    fn job(&mut self, what: &str, done: impl Fn(&Status) -> bool, failed: &'static str) -> Result<()> {
        self.control("jobCtl_cmd", json!({"jobID": "", "action": what}))?;
        if self.until(Duration::from_secs(20), done)? {
            Ok(())
        } else {
            Err(Error::new(Kind::Refused).say(failed).hint("Try again, or do it at the printer."))
        }
    }

    fn start(&mut self, file: &str, options: &Options) -> Result<()> {
        let mut order = json!({
            "fileName": file,
            "levelingBeforePrint": options.level_bed.unwrap_or(true),
            "flowCalibration": options.check_flow == Some(true),
            "firstLayerInspection": options.check_first_layer == Some(true),
            "timeLapseVideo": options.timelapse == Some(true),
        });
        let map = mappings(options, &self.status.slots)?;
        if self.status.able(Can::PickSlots) {
            order["useMatlStation"] = json!(!map.is_empty());
            order["gcodeToolCnt"] = json!(map.len());
            order["materialMappings"] = Value::Array(map);
        }
        self.call("/printGcode", order)?;
        if self.until(Duration::from_secs(30), |s| s.state.has_job() || s.state == State::Busy)? {
            return Ok(());
        }
        Err(Error::new(Kind::Timeout)
            .say("The printer did not confirm the start.")
            .hint("Look at the screen of the printer before you try again."))
    }
}

fn model(raw: &Value) -> String {
    // a number, or its four hex digits as text
    let id = match raw.at("pid") {
        Value::String(text) => i64::from_str_radix(text.trim(), 16).ok(),
        other => json::integer(other),
    };
    match id {
        Some(35) => "Adventurer 5M".into(),
        Some(36) => "Adventurer 5M Pro".into(),
        Some(38) => "AD5X".into(),
        _ if raw.int("nozzleCnt") == Some(4) => "Creator 5".into(),
        _ => raw.text("model").unwrap_or_else(|| "Flashforge".into()),
    }
}

/// The status in common words.
fn status(raw: &Value) -> Status {
    let mut out = Status::default();
    let word = raw.raw("status").unwrap_or_default().to_lowercase();
    let file = raw.raw("printFileName").unwrap_or_default();
    let (state, stage) = match word.as_str() {
        "ready" => (State::Idle, ""),
        "printing" | "building" | "working" => (State::Printing, ""),
        "heating" => (State::Preparing, "Heating"),
        "pausing" => (State::Pausing, ""),
        "pause" | "paused" => (State::Paused, ""),
        "completed" => (State::Finished, ""),
        "error" => (State::Failed, ""),
        // also seen for a moment when a print is paused
        "canceling" | "cancel" => (State::Stopping, ""),
        "calibrate_doing" => (State::Busy, "Calibrating"),
        "downloading" | "sending" | "unzipping" => (State::Busy, "Receiving a file"),
        "busy" => (State::Busy, ""),
        _ => (State::Unknown, ""),
    };
    (out.state, out.stage) = (state, stage.to_owned());
    if !file.is_empty() && !matches!(state, State::Idle | State::Busy | State::Unknown) {
        let mut job = Job::of(file);
        let count = |key: &str| raw.int(key).and_then(|l| u32::try_from(l).ok());
        let seconds = |key: &str| raw.num(key).filter(|t| *t >= 0.0).map(|t| t as u64);
        job.percent = raw.num("printProgress").map(|p| p * 100.0);
        job.layer = count("printLayer");
        job.layers = count("targetPrintLayer").filter(|l| *l > 0);
        job.elapsed = seconds("printDuration");
        job.left = seconds("estimatedTime").filter(|t| *t > 0 && state.has_job());
        out.job = Some(job);
    }
    let tools = raw.list("nozzleTemps");
    out.nozzles = if tools.len() > 1 {
        (0..tools.len().min(16))
            .map(|i| Heat::new(raw.num(&format!("nozzleTemps.{i}")), raw.num(&format!("nozzleTargetTemps.{i}")), None))
            .collect()
    } else {
        Heat::new(raw.num("rightTemp"), raw.num("rightTargetTemp"), None).known().into_iter().collect()
    };
    out.bed = Heat::new(raw.num("platTemp"), raw.num("platTargetTemp"), None).known();
    out.chamber =
        Heat::new(raw.num("chamberTemp").filter(|t| *t > 0.0), raw.num("chamberTargetTemp"), None).known().filter(|c| c.now.is_some());
    out.light = raw.flag("lightStatus");
    out.speed = raw.num("printSpeedAdjust").filter(|s| (1.0..=1000.0).contains(s)).map(|s| s as u16);
    // in GB
    out.storage =
        raw.num("remainingDiskSpace").filter(|g| *g >= 0.0).map(|g| Storage { free: Some((g * 1e9) as u64), ..Storage::default() });
    if raw.raw("cameraStreamUrl").is_some_and(|u| !u.is_empty()) {
        out.camera = CameraKind::Pictures;
    }
    out.slots = slots(raw);
    if let Some(code) = raw.text("errorCode").filter(|c| c != "0") {
        out.problems.push(Problem { text: error_text(&code).into(), code, mild: state != State::Failed, ..Problem::default() });
    }
    out.can = vec![Can::Upload, Can::Start, Can::Pause, Can::Stop, Can::Nozzle, Can::Bed, Can::Light, Can::Speed, Can::LevelBed];
    if out.slots.iter().any(|s| !s.external) {
        out.can.extend([Can::PickSlots, Can::CheckFlow, Can::Timelapse]);
    }
    out
}

fn error_text(code: &str) -> &'static str {
    match code {
        "E0100" | "E0101" | "E0102" | "E0103" => "The filament box could not load the filament.",
        "E0104" | "E0105" | "E0106" | "E0107" => "The filament box could not pull the filament back.",
        "E0108" => "The filament did not reach the print head.",
        "E0109" => "The filament is stuck or tangled.",
        "E0114" => "The filament box has a problem with its selector.",
        _ => "The printer reports a problem. Its screen shows more about it.",
    }
}

fn slots(raw: &Value) -> Vec<Slot> {
    let mut out = Vec::new();
    // seen with a capital letter in front, too
    let either = |small: &str, large: &str| if raw.has(small) { raw.at(small).clone() } else { raw.at(large).clone() };
    if either("hasMatlStation", "HasMatlStation").as_i64() == Some(0) {
        return out;
    }
    let station = either("matlStationInfo", "MatlStationInfo");
    let list = if station.has("slotInfos") { station.list("slotInfos") } else { station.list("SlotInfos") };
    let now = station.int("currentSlot").unwrap_or(0);
    for slot in list.iter().take(16) {
        let Some(id) = slot.int("slotId").filter(|i| (1..=64).contains(i)) else { continue };
        let there = slot.flag("hasFilament") == Some(true);
        out.push(Slot {
            id: id.to_string(),
            label: id.to_string(),
            unit: "Filament box".into(),
            filled: if there { Filled::Loaded } else { Filled::Empty },
            material: slot.text("materialName").filter(|_| there).unwrap_or_default(),
            colors: slot.raw("materialColor").filter(|_| there).and_then(json::color).into_iter().collect(),
            active: now == id,
            ..Slot::default()
        });
    }
    out
}

/// One entry for every filament of the file, also for a single one: without it the printer takes the slot with the
/// number of the filament.
fn mappings(options: &Options, slots: &[Slot]) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    for (tool, filament) in options.filaments.iter().enumerate() {
        let Some(id) = filament.slot.as_deref() else { continue };
        let slot = slots.iter().find(|s| s.id == id).ok_or_else(|| Error::new(Kind::Argument).detail("no such slot"))?;
        if tool >= 4 {
            return Err(Error::new(Kind::Unsupported).say("This printer can only use four filaments in one print."));
        }
        let color = slot.colors.first().cloned().unwrap_or_else(|| filament.color.clone());
        out.push(json!({
            "toolId": tool,
            "slotId": id.parse::<i64>().unwrap_or(1),
            "materialName": if filament.material.is_empty() { &slot.material } else { &filament.material },
            "toolMaterialColor": if filament.color.is_empty() { &color } else { &filament.color },
            "slotMaterialColor": color,
        }));
    }
    Ok(out)
}

impl Link for Flashforge {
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
        // 0 means "do not change", so off has a number of its own
        let target = |degrees: f64| if degrees < 1.0 { -100 } else { degrees.round() as i64 };
        match action {
            Action::Pause => self.job("pause", |s| matches!(s.state, State::Paused | State::Pausing), "The printer did not pause."),
            Action::Resume => self.job("continue", |s| s.state != State::Paused, "The printer did not go on."),
            Action::Stop => self.job("cancel", |s| s.state == State::Stopping || !s.state.has_job(), "The printer did not stop."),
            Action::Start { file, options, .. } => self.start(file, options),
            Action::Nozzle { index, degrees } => {
                let count = self.status.nozzles.len();
                if *index >= count.max(1) {
                    return Err(Error::new(Kind::Argument).detail("no such nozzle"));
                }
                if count > 1 {
                    let all: Vec<i64> = (0..count).map(|i| if i == *index { degrees.round() as i64 } else { -200 }).collect();
                    self.control("temperatureCtl_cmd", json!({"nozzles": all}))
                } else {
                    self.control(
                        "temperatureCtl_cmd",
                        json!({"rightNozzle": target(*degrees), "platform": -200, "leftNozzle": -200, "chamber": -200}),
                    )
                }
            }
            Action::Bed { degrees } => {
                let mut args = json!({"platform": target(*degrees), "rightNozzle": -200, "leftNozzle": -200, "chamber": -200});
                if self.status.nozzles.len() > 1 {
                    args["nozzles"] = json!(vec![-200; self.status.nozzles.len()]);
                }
                self.control("temperatureCtl_cmd", args)
            }
            Action::Light { on } => self.control("lightControl_cmd", json!({"status": if *on { "open" } else { "close" }})),
            Action::Speed { percent } => self.control("printerCtl_cmd", json!({"speed": percent})),
            Action::Refresh => self.ask(),
            Action::Chamber { .. }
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
        let http = Http::new(net, self.http.place.clone(), Login::None);
        Ok(Box::new(Sender { http, serial: self.serial.clone(), code: self.code.clone() }))
    }

    fn camera(&mut self, net: Net) -> Result<Camera> {
        // may be switched off; the address appears when it runs
        self.control("streamCtrl_cmd", json!({"action": "open"}))?;
        self.ask()?;
        let url = self.raw.raw("cameraStreamUrl").filter(|u| !u.is_empty()).ok_or_else(super::no_camera)?;
        let (place, path) = seen_from(&self.http.place, url, None)?;
        let place = Place { host: self.http.place.host.clone(), port: self.camera_port.or(place.port), ..place };
        Ok(Camera::Stream { http: Http::new(net, place, Login::None), path })
    }
}

struct Sender {
    http: Http,
    serial: String,
    code: Secret,
}

impl Uploader for Sender {
    fn name(&self, wanted: &str) -> String {
        safe_name(wanted, plain_letter, 100)
    }

    /// Only sends. Printing is asked for afterwards, because only that order takes the choice of slots on every model.
    fn send(&mut self, file: &mut LocalFile, name: &str, _: Option<&Options>, told: &mut dyn FnMut(u64)) -> Result<Sent> {
        if !matches!(split_name(name).1, ".gcode" | ".gcode.3mf" | ".3mf" | ".gx" | ".g") {
            return Err(wrong_sort("Flashforge printers need a .gcode or .3mf file."));
        }
        let size = file.size;
        let feed = Feed { before: Vec::new(), file: &mut file.file, from: 0, size, after: Vec::new(), told };
        let mut request = self
            .http
            .post("/uploadGcode")
            .wait(self.http.net.limits.digest)
            .header("serialNumber", self.serial.as_str())
            .header("checkCode", self.code.expose())
            .header("fileSize", size.to_string());
        for name in ["printNow", "levelingBeforePrint", "flowCalibration", "firstLayerInspection", "timeLapseVideo", "useMatlStation"] {
            request = request.header(name, "false");
        }
        checked(request.header("gcodeToolCnt", "0").multipart(&[], "gcodeFile", name, feed).send()?)?;
        Ok(Sent { file: name.to_owned(), started: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Filament;

    fn printing() -> Value {
        json!({
            "status": "printing", "printFileName": "box.gcode", "printProgress": 0.45, "printLayer": 50, "targetPrintLayer": 100, "printDuration": 1800, "estimatedTime": 3600.0,
            "rightTemp": 219.5, "rightTargetTemp": 220, "leftTemp": 0, "platTemp": 60, "platTargetTemp": 60, "chamberTemp": -108, "lightStatus": "open", "printSpeedAdjust": 100,
            "pid": "0026", "errorCode": "", "remainingDiskSpace": 5.5, "cameraStreamUrl": "http://10.0.0.43:8080/?action=stream", "hasMatlStation": 1,
            "matlStationInfo": {"slotCnt": 4, "currentSlot": 2, "slotInfos": [
                {"slotId": 1, "hasFilament": true, "materialName": "PLA", "materialColor": "#FFFF00"}, {"slotId": 2, "hasFilament": true, "materialName": "PETG", "materialColor": "#112233"},
                {"slotId": 3, "hasFilament": false, "materialName": "ABS", "materialColor": "#000000"}, {"slotId": "x"}
            ]}
        })
    }

    #[test]
    fn a_print() {
        let s = status(&printing());
        let job = s.job.unwrap();
        assert_eq!(
            (s.state, job.percent, job.layer, job.layers, job.elapsed, job.left),
            (State::Printing, Some(45.0), Some(50), Some(100), Some(1800), Some(3600))
        );
        assert_eq!((s.nozzles.len(), s.chamber, s.light, s.camera), (1, None, Some(true), CameraKind::Pictures));
        assert_eq!(
            s.slots.iter().map(|s| (s.id.as_str(), s.filled, s.active, s.material.as_str())).collect::<Vec<_>>(),
            [("1", Filled::Loaded, false, "PLA"), ("2", Filled::Loaded, true, "PETG"), ("3", Filled::Empty, false, "")]
        );
        assert_eq!(model(&printing()), "AD5X");
        assert_eq!((model(&json!({"pid": 36})), model(&json!({"nozzleCnt": 4}))), ("Adventurer 5M Pro".into(), "Creator 5".into()));
        let state = |word: &str| status(&json!({"status": word, "printFileName": "a.gx"})).state;
        assert_eq!(
            [state("pause"), state("canceling"), state("completed"), state("ready"), state("cloud_slicing")],
            [State::Paused, State::Stopping, State::Finished, State::Idle, State::Unknown]
        );
        assert_eq!(status(&json!({"nozzleTemps": [20, 21, 22, 23], "nozzleTargetTemps": [0, 200]})).nozzles.len(), 4);
        assert_eq!(status(&json!({"errorCode": "E0109", "status": "error"})).problems[0].text, "The filament is stuck or tangled.");
    }

    #[test]
    fn which_slot_for_which_filament() {
        let slots = slots(&printing());
        let pick = |id: Option<&str>| Filament { slot: id.map(str::to_owned), material: "PLA".into(), color: "#ABCDEF".into() };
        let map = |filaments| mappings(&Options { filaments, ..Options::default() }, &slots);
        assert_eq!(
            map(vec![pick(None), pick(Some("2"))]).unwrap(),
            [json!({"toolId": 1, "slotId": 2, "materialName": "PLA", "toolMaterialColor": "#ABCDEF", "slotMaterialColor": "#112233"})]
        );
        assert_eq!(map(vec![pick(Some("9"))]).unwrap_err().kind, Kind::Argument);
        let mut many = vec![Filament::default(); 5];
        many[4] = pick(Some("1"));
        assert_eq!(map(many).unwrap_err().kind, Kind::Unsupported);
    }

    #[test]
    fn verdicts() {
        let kind = |code: i64, words: &str| verdict(&json!({"code": code, "message": words})).unwrap_err().kind;
        assert!(verdict(&json!({"code": 0})).is_ok());
        assert_eq!(
            [kind(1, "SN is different"), kind(-2, ""), kind(2, ""), kind(3, ""), kind(-1, "Send file error"), kind(-1, "x")],
            [Kind::Secret, Kind::Locked, Kind::Busy, Kind::NotFound, Kind::Storage, Kind::Refused]
        );
        assert_eq!(verdict(&json!([])).unwrap_err().kind, Kind::WrongPrinter);
    }
}
