//! Bambu Lab printers over the local network, the way the maker leaves open for other programs: LAN Only Mode with
//! Developer Mode switched on at the printer (MQTT over TLS, FTPS, access code).
//!
//! This never poses as Bambu Studio and does not touch the maker's cloud. Without Developer Mode the printer still shows
//! its state but refuses orders; that is said in plain words.

use super::{Layout, Link, LocalFile, Sent, Uploader, plain_letter, safe_name, split_name, wrong_sort};
use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::feed::{self, What};
use crate::hands::{Axes, Fan};
use crate::json::{self, Look};
use crate::model::{
    Action, Air, CameraKind, Can, Filled, Heat, Info, Job, Options, Problem, SentFile, Slot, State, Status, Storage, Target, UnitNow,
};
use crate::net::Net;
use crate::net::ftps::Ftp;
use crate::net::hex_id;
use crate::net::http::Feed;
use crate::net::mqtt::{Greeting, Mqtt};
use crate::net::tls::Certificate;
use crate::net::url::Place;
use crate::parts::{self, Plan};
use crate::secret::Secret;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub const USER: &str = "bblp";
const MQTT: u16 = 8883;
const FTPS: u16 = 990;
pub const CAMERA: u16 = 6000;
/// A full report is some 20 kB.
const MESSAGE_MAX: usize = 2 << 20;
/// The printer cancels a print on request with this "error".
const CANCELED: i64 = 0x0300_400C;
/// "mqtt message verify failed" in its variants: Developer Mode is off.
const LOCKED: [i64; 3] = [84_033_543, 84_033_544, 84_033_546];

/// What differs from model to model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    /// The code names in announcements, version reports and the beginnings of serial numbers.
    codes: &'static [&'static str],
    /// Files are named `file:///sdcard/...` when a print is started, otherwise `ftp:///...`.
    sdcard: bool,
    /// Pictures on port 6000 instead of a video stream.
    pictures: bool,
    chamber_sensor: bool,
}

const fn model(name: &'static str, codes: &'static [&'static str], sdcard: bool, pictures: bool, chamber_sensor: bool) -> Model {
    Model { name, codes, sdcard, pictures, chamber_sensor }
}

const MODELS: [Model; 12] = [
    model("A1", &["N2S", "039", "A1"], true, true, false),
    model("A1 mini", &["N1", "030", "A1MINI"], true, true, false),
    model("P1S", &["C12", "01P", "P1S"], true, true, false),
    model("P1P", &["C11", "01S", "P1P"], true, true, false),
    model("X1 Carbon", &["BL-P001", "00M", "X1C", "3DPRINTER-X1-CARBON"], true, false, true),
    model("X1", &["BL-P002", "00W", "X1", "3DPRINTER-X1"], true, false, true),
    model("X1E", &["C13", "03W", "X1E"], true, false, true),
    model("P2S", &["N7", "22E", "P2S"], false, false, true),
    model("H2D", &["O1D", "094", "H2D"], false, false, true),
    model("H2D Pro", &["O1E", "O2D", "239", "H2DPRO"], false, false, true),
    model("H2S", &["O1S", "093", "H2S"], false, false, true),
    model("H2C", &["O1C", "O1C2", "31B", "H2C"], false, false, true),
];

/// Newer ones behave like the latest known.
const UNKNOWN: Model = model("", &[], false, false, true);

impl Model {
    /// From a code name (`N2S`), a product name (`Bambu Lab A1`) or a serial number.
    pub fn find(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_uppercase().replace("BAMBU LAB", "").replace(['_', ' '], "");
        if text.is_empty() {
            return None;
        }
        let same = |code: &str| code.replace('-', "") == text.replace('-', "");
        MODELS.into_iter().find(|m| m.codes.iter().any(|code| same(code)) || same(&m.name.to_ascii_uppercase().replace(' ', "")))
    }

    /// From the beginning of a serial number.
    pub fn by_serial(serial: &str) -> Option<Self> {
        (serial.len() >= 12)
            .then(|| MODELS.into_iter().find(|m| serial.get(..3) == Some(m.codes[1]) || serial.get(..3) == m.codes.get(2).copied()))?
    }
}

pub struct Bambu {
    mqtt: Mqtt,
    host: String,
    ports: (u16, u16),
    code: Secret,
    serial: String,
    model: Model,
    /// Everything the printer has reported, put together.
    raw: Value,
    info: Info,
    status: Status,
    number: u32,
    silence: Duration,
    reported: Instant,
    /// When everything was asked for last; small printers do not like to be asked often.
    asked: Instant,
    /// An order was refused because Developer Mode is off.
    locked: bool,
}

fn locked() -> Error {
    Error::new(Kind::Locked)
        .say("The printer only shows its state, it does not take orders from other programs.")
        .hint("On the printer open the network settings, switch on LAN Only Mode and then Developer Mode.")
}

impl Bambu {
    pub fn open(target: &Target, net: &Net) -> Result<Self> {
        let login = &target.login;
        if login.code.is_empty() {
            return Err(Error::new(Kind::Secret).say("The access code is missing.").hint(target.family.help()));
        }
        let host = target.address.host.clone();
        let port = target.port("mqtt", MQTT);
        let typed = login.serial.trim().to_ascii_uppercase();
        let conn = net.tls(&host, port, (!typed.is_empty()).then_some(typed.as_str()))?;
        let serial = serial(conn.certificate(), &typed)?;
        let greeting = Greeting {
            client: &format!("printers-{}", hex_id::<4>()),
            user: USER,
            password: &login.code,
            alive: Duration::from_secs(20).min(net.limits.silence * 2),
        };
        let mut mqtt = Mqtt::open(conn, &greeting, MESSAGE_MAX).map_err(|e| {
            if e.kind == Kind::Secret {
                e.say("The access code is wrong.")
                    .hint("The printer shows it in its network settings. It changes when LAN Only Mode is switched off and on.")
            } else {
                e
            }
        })?;
        mqtt.subscribe(&[&format!("device/{serial}/report")])?;
        let model = Model::by_serial(&serial).unwrap_or(UNKNOWN);
        let now = Instant::now();
        let info = Info { serial: serial.clone(), model: model.name.to_owned(), ..Info::default() };
        let mut out = Self {
            mqtt,
            host,
            ports: (target.port("ftps", FTPS), target.port("camera", CAMERA)),
            code: login.code.clone(),
            serial,
            model,
            raw: json!({}),
            info,
            status: Status::default(),
            number: first_number(),
            silence: net.limits.silence,
            reported: now,
            asked: now,
            locked: false,
        };
        out.order("info", json!({"command": "get_version"}), false)?;
        out.ask_all()?;
        let end = Instant::now() + net.limits.reply;
        while !out.raw.has("print") {
            if Instant::now() > end {
                return Err(Error::new(Kind::Timeout)
                    .say("The printer lets us in but reports nothing.")
                    .hint("Check the serial number. If it is right, restart the printer."));
            }
            out.step()?;
        }
        Ok(out)
    }

    fn ask_all(&mut self) -> Result<()> {
        self.asked = Instant::now();
        self.order("pushing", json!({"command": "pushall", "version": 1, "push_target": 1}), false).map(drop)
    }

    /// Sends one order and returns its number.
    fn order(&mut self, section: &str, mut body: Value, urgent: bool) -> Result<String> {
        self.number += 1;
        let number = self.number.to_string();
        body["sequence_id"] = json!(number);
        let mut message = json!({});
        message[section] = body;
        self.mqtt.publish(&format!("device/{}/request", self.serial), message.to_string().as_bytes(), urgent)?;
        Ok(number)
    }

    /// Takes in one message. Returns the answer to order `number` if this is it.
    fn hear(&mut self, wait: Duration, number: Option<&str>) -> Result<Option<Result<()>>> {
        let Some(message) = self.mqtt.next(wait)? else { return Ok(None) };
        if !message.topic.ends_with("/report") {
            return Ok(None);
        }
        // one garbled message is not the end, the next one repeats it
        let Ok(value) = json::parse(&message.body) else { return Ok(None) };
        Ok(self.take(&value, number))
    }

    fn take(&mut self, value: &Value, number: Option<&str>) -> Option<Result<()>> {
        let mut answer = None;
        for (section, body) in value.as_object().into_iter().flatten() {
            let command = body.raw("command").unwrap_or_default();
            if section == "print" && command == "push_status" {
                self.reported = Instant::now();
                absorb(&mut self.raw, body);
                self.status = status(&self.raw, &self.model, self.locked);
            } else if section == "info" && command == "get_version" {
                self.versions(body);
            }
            if number.is_some() && body.text("sequence_id").as_deref() == number {
                let out = verdict(body);
                if matches!(&out, Err(e) if e.kind == Kind::Locked) {
                    self.locked = true;
                    self.status = status(&self.raw, &self.model, true);
                }
                answer = Some(out);
            }
        }
        answer
    }

    fn versions(&mut self, body: &Value) {
        for module in body.list("module") {
            if module.raw("name") == Some("ota") {
                self.info.firmware = module.text("sw_ver").unwrap_or_default();
                let named = ["product_name", "project_name"].iter().filter_map(|key| module.raw(key)).find_map(Model::find);
                if let Some(model) = named {
                    self.model = model;
                    self.info.model = model.name.to_owned();
                } else if let Some(name) = module.text("product_name") {
                    self.info.model = name.trim_start_matches("Bambu Lab").trim().to_owned();
                }
                if self.raw.has("print") {
                    self.status = status(&self.raw, &self.model, self.locked);
                }
            }
        }
    }

    /// Sends an order and waits for the answer, or for `done` to become true.
    fn ask(&mut self, section: &str, body: Value, urgent: bool, wait: Duration, done: impl Fn(&Status) -> bool) -> Result<bool> {
        let number = self.order(section, body, urgent)?;
        let end = Instant::now() + wait;
        while let Some(left) = end.checked_duration_since(Instant::now()).filter(|t| !t.is_zero()) {
            if let Some(answer) = self.hear(left.min(Duration::from_millis(250)), Some(&number))? {
                answer?;
                return Ok(true);
            }
            if done(&self.status) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn gcode(&mut self, line: String) -> Result<()> {
        self.ask("print", json!({"command": "gcode_line", "param": line}), false, Duration::from_secs(5), |_| false).map(drop)
    }

    fn start(&mut self, file: &str, options: &Options, sent: Option<&SentFile>) -> Result<()> {
        let title = sent.map_or(file, |s| s.name.as_str());
        let order = start_order(&self.model, &self.raw, file, title, options)?;
        // problems of the last print must not be taken for answers
        let before = self.raw.int("print.print_error").unwrap_or(0);
        self.ask("print", order, true, Duration::from_secs(20), |s| s.state.has_job())?;
        // the printer agrees first and looks at the file afterwards
        let end = Instant::now() + Duration::from_secs(20);
        while Instant::now() < end && !self.status.state.has_job() {
            self.hear(Duration::from_millis(250), None)?;
            let error = self.raw.int("print.print_error").unwrap_or(0);
            if error != 0 && error != before {
                let text = problem_text(error as u32 >> 24);
                return Err(Error::new(Kind::Refused)
                    .say("The printer did not start the print.")
                    .detail(format!("{} {text}", error_code(error))));
            }
        }
        // its yes alone does not mean that it prints
        if self.status.state.has_job() {
            return Ok(());
        }
        Err(Error::new(Kind::Timeout)
            .say("The printer did not confirm the start.")
            .hint("Look at the screen of the printer before you try again."))
    }
}

/// The serial number, from the certificate and from what was typed in.
fn serial(certificate: Option<&Certificate>, typed: &str) -> Result<String> {
    let shown = certificate.map(|c| c.name.trim().to_ascii_uppercase()).unwrap_or_default();
    let looks_real = (10..=20).contains(&shown.len()) && shown.bytes().all(|b| b.is_ascii_alphanumeric());
    match (looks_real, typed.is_empty()) {
        (true, false) if shown != typed => Err(Error::new(Kind::WrongPrinter)
            .say("Another Bambu Lab printer answers at this address.")
            .hint("Check the serial number and the address, or search for the printer again.")
            .detail(format!("serial number {shown}"))),
        (true, _) => Ok(shown),
        (false, false) if typed.bytes().all(|b| b.is_ascii_alphanumeric()) => Ok(typed.to_owned()),
        _ => {
            Err(Error::new(Kind::Argument).say("The serial number of the printer is needed.").hint("The printer shows it in its settings."))
        }
    }
}

/// Away from the numbers Bambu Studio marks its own orders with (20000 to 29999), and small enough for the AMS.
fn first_number() -> u32 {
    let random = u32::from_be_bytes(crate::net::random());
    100_000 + random % 1_000_000_000
}

/// What the printer says to an order.
fn verdict(body: &Value) -> Result<()> {
    let result = body.text("result").unwrap_or_default().to_lowercase();
    let reason = body.text("reason").unwrap_or_default();
    let code = body.int("err_code").unwrap_or(0);
    if LOCKED.contains(&code) || reason.to_lowercase().contains("verify failed") {
        return Err(locked().detail(format!("{reason} ({code})")));
    }
    if matches!(result.as_str(), "fail" | "failed" | "failure" | "error") {
        return Err(Error::new(Kind::Refused).detail(format!("{reason} ({code})")));
    }
    Ok(())
}

/// Puts a report into what is known. AMS units and trays are told apart by their ids, because A1 and P1 only send what changed.
pub fn absorb(raw: &mut Value, report: &Value) {
    let mut report = report.clone();
    let ams = report.at("ams").list("ams").to_vec();
    if let Some(block) = report.get_mut("ams").and_then(Value::as_object_mut) {
        block.remove("ams");
    }
    let known = raw.at("print.ams.ams").clone();
    json::merge(raw, json!({"print": report}));
    if ams.is_empty() {
        if !known.is_null() && raw.at("print.ams").is_object() {
            raw["print"]["ams"]["ams"] = known;
        }
        return;
    }
    let mut units: Vec<Value> = known.as_array().cloned().unwrap_or_default();
    for unit in ams.into_iter().take(32) {
        match units.iter_mut().find(|u| u.text("id") == unit.text("id")) {
            Some(old) => {
                let trays = by_id(old.list("tray"), unit.list("tray"));
                json::merge(old, unit);
                if !trays.is_empty() {
                    old["tray"] = Value::Array(trays);
                }
            }
            None => units.push(unit),
        }
    }
    if raw.at("print.ams").is_object() {
        raw["print"]["ams"]["ams"] = Value::Array(units);
    }
}

fn by_id(old: &[Value], new: &[Value]) -> Vec<Value> {
    let mut out = old.to_vec();
    for tray in new.iter().take(16) {
        // only an id and a state: the slot was emptied or is not known yet
        let bare = tray.as_object().is_some_and(|t| t.keys().all(|k| k == "id" || k == "state"));
        match out.iter_mut().find(|t| t.text("id") == tray.text("id")) {
            Some(known) if bare => *known = tray.clone(),
            Some(known) => json::merge(known, tray.clone()),
            None => out.push(tray.clone()),
        }
    }
    out
}

fn bits(value: &Value) -> u64 {
    value.as_str().and_then(|t| u64::from_str_radix(t.trim_start_matches("0x"), 16).ok()).or_else(|| value.as_u64()).unwrap_or(0)
}

/// `0300-400C`
fn error_code(error: i64) -> String {
    let error = error as u32;
    format!("{:04X}-{:04X}", error >> 16, error & 0xffff)
}

/// Which part of the printer complains, from the first byte of its error numbers.
fn problem_text(module: u32) -> &'static str {
    match module {
        0x03 => "The printer reports a problem with its movement, heating or first layer check.",
        0x05 => "The printer reports a problem with its main board, its storage or the file.",
        0x07 | 0x12 | 0x18 => "The AMS reports a problem.",
        0x08 => "The printer reports a problem with its tool head.",
        0x0C => "The camera or the print check noticed a problem.",
        0x10 => "The printer reports a problem with the print.",
        _ => "The printer reports a problem.",
    }
}

/// The status in common words, from everything the printer has reported.
pub fn status(raw: &Value, model: &Model, refused: bool) -> Status {
    let p = raw.at("print");
    let mut out = Status::default();
    let word = p.raw("gcode_state").unwrap_or_default().to_ascii_uppercase();
    let stage = p.int("stg_cur").unwrap_or(-1);
    let layer = p.int("layer_num").and_then(|l| u32::try_from(l).ok());
    let error = p.int("print_error").unwrap_or(0);
    out.stage = stage_text(stage).to_owned();
    out.state = match word.as_str() {
        "IDLE" => State::Idle,
        "INIT" | "OFFLINE" => State::Busy,
        "PREPARE" | "SLICING" => State::Preparing,
        "RUNNING" if !out.stage.is_empty() && layer.unwrap_or(0) == 0 => State::Preparing,
        "RUNNING" => State::Printing,
        "PAUSE" => State::Paused,
        "FINISH" => State::Finished,
        "FAILED" if error == CANCELED => State::Stopped,
        "FAILED" => State::Failed,
        _ => State::Unknown,
    };
    if !out.state.has_job() && !out.stage.is_empty() && out.state != State::Unknown {
        // calibrating or changing filament without a print; a paused stage is left over
        out.state = if stage_pauses(stage) { out.state } else { State::Busy };
    }
    if word == "PREPARE"
        && let Some(percent) = p.int("gcode_file_prepare_percent").filter(|p| (1..100).contains(p))
    {
        out.stage = format!("Getting the file ready ({percent}%)");
    }
    if matches!(out.state, State::Idle | State::Finished | State::Stopped | State::Failed) {
        out.stage.clear();
    }
    let file = p.raw("gcode_file").unwrap_or_default();
    let title = p.text("subtask_name").unwrap_or_default();
    if out.state != State::Idle && !(file.is_empty() && title.is_empty()) {
        let mut job = Job::of(if file.is_empty() { &title } else { file });
        if !title.is_empty() {
            job.name = crate::model::short_name(&title);
        }
        job.percent = p.num("mc_percent");
        job.left = p.num("mc_remaining_time").filter(|m| *m >= 0.0).map(|minutes| (minutes * 60.0) as u64);
        job.layer = layer;
        job.layers = p.int("total_layer_num").and_then(|l| u32::try_from(l).ok()).filter(|l| *l > 0);
        out.job = Some(job);
    }
    out.nozzles = nozzles(p);
    out.bed = Heat::new(p.num("bed_temper"), p.num("bed_target_temper"), None).known();
    if model.chamber_sensor {
        out.chamber = Heat::new(p.num("chamber_temper").or_else(|| packed(p.at("device.ctc.info.temp")).0), None, None).known();
    }
    (out.slots, out.units) = slots(p, model);
    // newer software says it in `cfg`, older in `home_flag`
    let refill = p.raw("cfg").filter(|c| !c.is_empty()).map(|_| bits(p.at("cfg")) >> 18 & 1 == 1);
    out.refill = refill.or_else(|| p.int("home_flag").map(|f| f >> 10 & 1 == 1)).filter(|_| !out.units.is_empty());
    out.light = p.list("lights_report").iter().find(|l| l.raw("node") == Some("chamber_light")).map(|l| l.raw("mode") == Some("on"));
    out.speed = p.int("spd_mag").and_then(|s| u16::try_from(s).ok()).filter(|s| *s > 0);
    out.storage = storage(p);
    out.camera = if model.pictures {
        CameraKind::Pictures
    } else if p.raw("ipcam.rtsp_url").is_some_and(|url| url.starts_with("rtsp")) {
        CameraKind::Rtsp
    } else {
        CameraKind::None
    };
    out.problems = problems(p, error);
    let closed = refused || p.raw("fun").is_some_and(|_| bits(p.at("fun")) >> 29 & 1 == 1);
    if closed {
        let error = locked();
        out.problems.push(Problem {
            code: "developer-mode".into(),
            text: format!("{} {}", error.text, error.hint),
            mild: true,
            link: String::new(),
        });
        out.can = vec![Can::Upload];
    } else {
        out.can = vec![
            Can::Upload,
            Can::Start,
            Can::Pause,
            Can::Stop,
            Can::Nozzle,
            Can::Bed,
            Can::Light,
            Can::Speed,
            Can::ClearProblem,
            Can::PickSlots,
            Can::LevelBed,
            Can::Timelapse,
            Can::CheckFlow,
            Can::PlateType,
        ];
        if out.refill.is_some() {
            out.can.push(Can::Refill);
        }
        // with two nozzles each unit belongs to one of them, and nobody has looked at that yet
        if !out.units.is_empty() && out.nozzles.len() == 1 {
            out.can.extend([Can::Load, Can::Reread]);
        }
        if out.units.iter().any(|u| matches!(u.kind, "ams_2_pro" | "ams_ht")) {
            out.can.push(Can::Dry);
        }
        by_hand(p, &mut out);
        // small printers have no lidar and no input shaping run before each print
        if !model.pictures || matches!(model.name, "P1S" | "P1P") {
            out.can.push(Can::CheckVibration);
        }
        if model.sdcard && !model.pictures {
            out.can.push(Can::CheckFirstLayer);
        }
        // the printer itself says whether it can leave out parts
        if p.raw("fun").is_some_and(|_| bits(p.at("fun")) >> 49 & 1 == 1) {
            let skipped = p.list("s_obj").iter().take(parts::MAX).filter_map(json::integer).map(|id| id.to_string()).collect();
            out.with_parts(parts::Now { count: None, skipped, current: None });
        }
    }
    out
}

/// The newer printers take these as orders of their own instead of lines of G-code: bits of `fun`, as OrcaSlicer reads them.
const HOME_ORDER: u32 = 32;
const MOVE_ORDER: u32 = 38;

fn able(p: &Value, bit: u32) -> bool {
    p.raw("fun").is_some_and(|_| bits(p.at("fun")) >> bit & 1 == 1)
}

/// Its head and its fans.
fn by_hand(p: &Value, out: &mut Status) {
    // three bits, one for each axis; 0 altogether means that it does not say
    let homed = p.int("home_flag").filter(|flag| *flag != 0).map(|flag| [0, 1, 2].map(|i| flag >> i & 1 == 1));
    out.axes = Some(Axes { at: None, homed, range: None, home_heats: true, guarded: true });
    if !out.state.has_job() && !matches!(out.state, State::Busy | State::Unknown | State::Offline) {
        out.can.push(Can::Move);
    }
    const NAMES: [(i64, &str); 3] = [(1, "part"), (2, "side"), (3, "case")];
    let parts = p.list("device.airduct.parts");
    if parts.is_empty() {
        // 0 to 15, as texts
        for ((number, name), key) in NAMES.into_iter().zip(["cooling_fan_speed", "big_fan1_speed", "big_fan2_speed"]) {
            if let Some(step) = p.int(key).filter(|s| (0..=15).contains(s)) {
                out.fans.push(Fan { id: format!("P{number}"), name: name.into(), percent: Some((step as f64 / 0.15).round() as u8) });
            }
        }
    }
    for part in parts.iter().take(16) {
        let (Some(id), Some(state)) = (part.int("id"), part.int("state")) else { continue };
        // the lower half says what it is: 0 for a fan, 1 for a flap
        if let Some((number, name)) = NAMES.into_iter().find(|(n, _)| id & 15 == 0 && id >> 4 & 255 == *n) {
            out.fans.push(Fan { id: format!("N{number}"), name: name.into(), percent: Some((state & 255).min(100) as u8) });
        }
    }
    if !out.fans.is_empty() {
        out.can.push(Can::Fans);
    }
}

/// Two temperatures in one number: the lower half is now, the upper half is wanted.
fn packed(value: &Value) -> (Option<f64>, Option<f64>) {
    match json::integer(value) {
        Some(both) if both >= 0 => (Some((both & 0xffff) as f64), Some((both >> 16 & 0xffff) as f64)),
        _ => (None, None),
    }
}

fn nozzles(p: &Value) -> Vec<Heat> {
    let tools = p.list("device.extruder.info");
    if tools.len() > 1 {
        let mut tools: Vec<&Value> = tools.iter().take(16).collect();
        tools.sort_by_key(|t| t.int("id").unwrap_or(0));
        return tools
            .iter()
            .map(|t| {
                let (now, target) = packed(t.at("temp"));
                Heat::new(now, target, None)
            })
            .collect();
    }
    Heat::new(p.num("nozzle_temper"), p.num("nozzle_target_temper"), None).known().into_iter().collect()
}

fn storage(p: &Value) -> Option<Storage> {
    // 0 none, 1 there, 2 broken, 3 locked
    let state = if p.has("aux") {
        bits(p.at("aux")) >> 12 & 3
    } else if let Some(flag) = p.int("home_flag") {
        flag as u64 >> 8 & 3
    } else {
        u64::from(p.flag("sdcard")?)
    };
    Some(Storage { missing: state != 1, ..Storage::default() })
}

fn problems(p: &Value, error: i64) -> Vec<Problem> {
    let mut out = Vec::new();
    if error != 0 && error != CANCELED {
        out.push(Problem { code: error_code(error), text: problem_text(error as u32 >> 24).into(), link: HELP.into(), mild: false });
    }
    for entry in p.list("hms").iter().take(20) {
        let (Some(attr), Some(code)) = (entry.int("attr"), entry.int("code")) else { continue };
        let (attr, code) = (attr as u32, code as u32);
        out.push(Problem {
            code: format!("HMS_{:04X}_{:04X}_{:04X}_{:04X}", attr >> 16, attr & 0xffff, code >> 16, code & 0xffff),
            text: problem_text(attr >> 24).into(),
            link: HELP.into(),
            mild: code >> 16 >= 3,
        });
    }
    out
}

/// The maker explains its error numbers here.
const HELP: &str = "https://wiki.bambulab.com/en/hms/home";

fn slots(p: &Value, model: &Model) -> (Vec<Slot>, Vec<UnitNow>) {
    let (mut out, mut units) = (Vec::new(), Vec::new());
    let there = p.at("ams.tray_exist_bits");
    let there = there.is_string().then(|| bits(there));
    let units_there = p.at("ams.ams_exist_bits");
    let units_there = units_there.is_string().then(|| bits(units_there));
    let now = p.int("ams.tray_now").unwrap_or(255);
    let mut boxes = 0;
    for unit in p.list("ams.ams").iter().take(32) {
        let Some(id) = unit.int("id").filter(|id| (0..256).contains(id)) else { continue };
        // units with one slot are counted from 128
        let single = id >= 128;
        if !single && units_there.is_some_and(|bits| id < 32 && bits >> id & 1 == 0) {
            continue;
        }
        let info = bits(unit.at("info"));
        let (kind, name) = match (info & 15, single) {
            (_, true) | (4, _) => ("ams_ht", "AMS HT"),
            (2 | 5, _) => ("ams_lite", "AMS lite"),
            (3, _) => ("ams_2_pro", "AMS 2 Pro"),
            // older software does not say which, and only this printer has never had another one
            (0, _) if model.name == "A1 mini" => ("ams_lite", "AMS lite"),
            _ => ("ams", "AMS"),
        };
        boxes += 1;
        let letter = if single {
            format!("HT-{}", char::from(b'A' + (id - 128).clamp(0, 25) as u8))
        } else {
            char::from(b'A' + id.min(25) as u8).to_string()
        };
        let label = if boxes > 1 || p.list("ams.ams").len() > 1 { format!("{name} {letter}") } else { name.to_owned() };
        let mut now_there = UnitNow::new(kind, label.clone(), if single { 1 } else { 4 });
        let percent = unit.int("humidity_raw").and_then(|h| u8::try_from(h).ok()).filter(|h| (1..=100).contains(h));
        let level = unit.int("humidity").and_then(|h| u8::try_from(h).ok()).filter(|h| (1..=5).contains(h));
        if matches!(kind, "ams_2_pro" | "ams_ht") {
            now_there.air = percent.map(Air::Percent).or(level.map(Air::Level));
            now_there.dry_left = unit.int("dry_time").and_then(|m| u32::try_from(m).ok()).filter(|m| *m > 0);
            now_there.drying = now_there.dry_left.is_some() || matches!(info >> 4 & 15, 1..=4);
            now_there.degrees = unit.num("temp").filter(|t| (1.0..=120.0).contains(t));
        } else if kind == "ams" {
            now_there.air = level.map(Air::Level);
        }
        units.push(now_there);
        let mut trays: Vec<&Value> = unit.list("tray").iter().take(4).collect();
        trays.sort_by_key(|t| t.int("id").unwrap_or(0));
        for tray in trays {
            let Some(place) = tray.int("id").filter(|t| (0..4).contains(t)) else { continue };
            let flat = if single { id } else { id * 4 + place };
            let bit = if single { 16 + id - 128 } else { flat };
            let mut slot = tray_slot(tray);
            slot.filled = match there {
                Some(bits) if bit < 64 && bits >> bit & 1 == 0 => Filled::Empty,
                Some(_) => Filled::Loaded,
                None if tray.has("tray_type") => Filled::Loaded,
                None => Filled::Empty,
            };
            if slot.filled == Filled::Empty {
                slot = Slot { filled: Filled::Empty, ..Slot::default() };
            }
            slot.id = flat.to_string();
            slot.label = if single { letter.clone() } else { format!("{letter}{}", place + 1) };
            slot.unit = label.clone();
            slot.active = now == flat;
            out.push(slot);
        }
    }
    let spools: Vec<&Value> =
        if p.list("vir_slot").is_empty() { vec![p.at("vt_tray")] } else { p.list("vir_slot").iter().take(2).collect() };
    let many = spools.len() > 1;
    for spool in spools {
        if !spool.is_object() {
            continue;
        }
        let id = spool.int("id").unwrap_or(254);
        let mut slot = tray_slot(spool);
        slot.id = format!("ext{}", if id == 255 { 255 } else { 254 });
        // nothing notices whether there is a spool on the holder
        slot.filled = if slot.material.is_empty() { Filled::Unknown } else { Filled::Loaded };
        slot.label = match (many, id) {
            (true, 254) => "Spool holder, left".into(),
            (true, _) => "Spool holder, right".into(),
            _ => "Spool holder".into(),
        };
        slot.percent = None;
        slot.external = true;
        // the two small ones cannot change between the box and the holder (`support_ams_ext_mix_print` in OrcaSlicer)
        slot.beside = !units.is_empty() && !model.name.is_empty() && !model.name.starts_with("A1");
        slot.active = now == 254 && (!many || id == 254);
        out.push(slot);
    }
    (out, units)
}

/// Drying, as OrcaSlicer does it (`CtrlAmsStartDryingHour`, `CtrlAmsStopDrying`).
fn dry_order(status: &Status, unit: &str, on: bool) -> Result<Value> {
    let there = status.units.iter().find(|u| u.label == unit).ok_or_else(|| Error::new(Kind::Argument).detail("no such unit"))?;
    let slots: Vec<&Slot> = status.slots.iter().filter(|s| s.unit == unit).collect();
    let flat = slots.first().and_then(|s| s.id.parse::<i64>().ok()).ok_or_else(super::unsupported)?;
    let number = if flat >= 128 { flat } else { flat / 4 };
    if !on {
        return Ok(json!({"command": "ams_filament_drying", "ams_id": number, "mode": 0, "filament": "", "temp": 0, "duration": 0, "humidity": 0,
            "rotate_tray": false, "cooling_temp": 0, "close_power_conflict": false}));
    }
    crate::hands::free(status.state)
        .map_err(|_| Error::new(Kind::Busy).say("While the printer works nothing is dried from here.").hint("Wait until it is done."))?;
    if let Some(now) = slots.iter().find(|s| s.active) {
        return Err(Error::new(Kind::Refused).say(format!("First unload {}.", now.label)).hint(""));
    }
    let hang = slots.iter().filter(|s| s.filled != Filled::Empty).map(|s| s.material.as_str());
    let plan = crate::dry::plan(there.kind, hang).ok_or_else(|| Error::new(Kind::Refused).say("There is nothing to dry in it.").hint(""))?;
    let material = if plan.for_the.is_empty() { "PLA" } else { plan.for_the.as_str() };
    Ok(json!({"command": "ams_filament_drying", "ams_id": number, "mode": 1, "filament": material, "temp": plan.degrees, "duration": plan.hours,
        "humidity": 0, "rotate_tray": false, "cooling_temp": plan.soft, "close_power_conflict": false}))
}

/// Filament by hand, as OrcaSlicer does it (`command_ams_change_filament`, `command_ams_refresh_rfid`). The printer takes the old filament out by
/// itself before it loads another one, and wants to know how hot each of them has to be.
fn feed_order(status: &Status, action: &Action) -> Result<Value> {
    let (what, slot) = What::of(action);
    let meant = feed::ready(status, what, slot, true)?;
    let middle = |slot: &Slot| slot.temps.map(|(low, high)| (i64::from(low) + i64::from(high)) / 2);
    // units with one slot are counted from 128, the others have four; the spool at the back is 255 here
    let unit_and_place = |id: &str| id.parse::<i64>().ok().map(|flat| if flat >= 128 { (flat, 0) } else { (flat / 4, flat % 4) });
    let now = status.slots.iter().find(|s| s.active).and_then(middle);
    Ok(match what {
        What::Load => {
            let (unit, place) = unit_and_place(&meant.id).ok_or_else(super::unsupported)?;
            // OrcaSlicer sends -1 then, and nobody knows what the printer makes of it
            let new = middle(meant).ok_or_else(|| {
                Error::new(Kind::Refused)
                    .say("The printer doesn't say how hot this filament has to be.")
                    .hint("Set the filament of this slot at the printer first.")
            })?;
            let target = if unit >= 128 { unit } else { unit * 4 + place };
            json!({"command": "ams_change_filament", "ams_id": unit, "slot_id": place, "target": target, "curr_temp": now.unwrap_or(new), "tar_temp": new})
        }
        What::Unload => {
            let (unit, _) = unit_and_place(&meant.id).unwrap_or((255, 0));
            let hot = now.unwrap_or(210);
            json!({"command": "ams_change_filament", "ams_id": unit, "slot_id": 255, "target": 255, "curr_temp": hot, "tar_temp": hot})
        }
        What::Reread => {
            let (unit, place) = unit_and_place(&meant.id).ok_or_else(super::unsupported)?;
            json!({"command": "ams_get_rfid", "ams_id": unit, "slot_id": place})
        }
    })
}

fn tray_slot(tray: &Value) -> Slot {
    let mut colors: Vec<String> = tray.list("cols").iter().take(8).filter_map(|c| c.as_str()).filter_map(json::color).collect();
    if colors.is_empty() {
        colors.extend(tray.raw("tray_color").and_then(json::color));
    }
    let material = tray.text("tray_type").unwrap_or_default();
    if material.is_empty() {
        colors.clear();
    }
    let degrees = |key: &str| tray.int(key).and_then(|t| u16::try_from(t).ok()).filter(|t| *t > 0);
    let from_maker = tray.raw("tag_uid").is_some_and(|t| t.bytes().any(|b| b != b'0'));
    Slot {
        name: tray.text("tray_sub_brands").unwrap_or_default(),
        brand: if from_maker { "Bambu Lab".into() } else { String::new() },
        colors,
        percent: tray.int("remain").and_then(|r| u8::try_from(r).ok()).filter(|r| *r <= 100 && from_maker),
        temps: degrees("nozzle_temp_min").zip(degrees("nozzle_temp_max")),
        material,
        ..Slot::default()
    }
}

/// The order to print `Metadata/plate_N.gcode` out of a project file on the printer.
pub fn start_order(model: &Model, raw: &Value, file: &str, title: &str, options: &Options) -> Result<Value> {
    let path = file.trim_start_matches('/');
    let two_heads = raw.at("print").list("device.extruder.info").len() > 1;
    let mut flat = Vec::new();
    let mut pairs = Vec::new();
    let mut boxed = false;
    for filament in &options.filaments {
        let (number, unit, place) = match filament.slot.as_deref() {
            None => (-1, 255, 255),
            Some("ext254") if two_heads => (-1, 254, 0),
            Some("ext254" | "ext255") => (-1, 255, 0),
            Some(id) => match id.parse::<i64>() {
                Ok(id) if (0..104).contains(&id) => (id, id / 4, id % 4),
                Ok(id) if (128..256).contains(&id) => (id, id, 0),
                _ => return Err(Error::new(Kind::Argument).detail(format!("no such slot: {}", json::clean_to(id, 20)))),
            },
        };
        boxed |= number >= 0;
        flat.push(number);
        pairs.push(json!({"ams_id": unit, "slot_id": place}));
    }
    // printers with two heads want numbers, older ones true and false
    let switch = |on: Option<bool>| if two_heads { json!(i32::from(on.unwrap_or(false))) } else { json!(on.unwrap_or(false)) };
    let level = options.level_bed.unwrap_or(true);
    let flow = options.check_flow.unwrap_or(false);
    let mut out = json!({
        "command": "project_file",
        "param": format!("Metadata/plate_{}.gcode", options.plate),
        "project_id": "0",
        "profile_id": "0",
        "task_id": "0",
        "subtask_id": "0",
        "subtask_name": split_name(title).0,
        "file": path,
        "url": if model.sdcard { format!("file:///sdcard/{path}") } else { format!("ftp:///{path}") },
        "bed_type": options.plate_type.clone().unwrap_or_else(|| "auto".into()),
        "timelapse": switch(options.timelapse),
        "bed_leveling": switch(Some(level)),
        "auto_bed_leveling": i32::from(level),
        "flow_cali": switch(Some(flow)),
        "extrude_cali_flag": i32::from(flow),
        "vibration_cali": switch(options.check_vibration),
        "layer_inspect": switch(options.check_first_layer),
        "use_ams": switch(Some(boxed)),
        "ams_mapping": flat,
        "ams_mapping2": pairs,
    });
    if two_heads {
        out["nozzle_offset_cali"] = json!(2);
    }
    Ok(out)
}

/// A pause that waits for a person.
fn stage_pauses(stage: i64) -> bool {
    matches!(stage, 5 | 6 | 16 | 17 | 20 | 21 | 23 | 26 | 27 | 28 | 30 | 32..=35)
}

/// What the printer is doing at the moment; empty while it simply prints.
fn stage_text(stage: i64) -> &'static str {
    match stage {
        1 | 47 | 48 => "Leveling the bed",
        2 | 54 => "Heating the bed",
        3 => "Checking vibrations",
        4 => "Changing filament",
        5 | 30 => "Paused by the print file",
        6 => "Paused: the filament ran out",
        7 | 64 => "Heating the nozzle",
        8 | 19 | 51 => "Checking the filament flow",
        9 | 57 => "Scanning the bed",
        10 => "Checking the first layer",
        11 | 44 | 73 => "Checking the build plate",
        12 | 18 => "Adjusting the lidar",
        13 => "Moving to the start position",
        14 => "Cleaning the nozzle",
        15 => "Checking the nozzle temperature",
        16 => "Paused",
        17 => "Paused: the front cover came off",
        20 => "Paused: the nozzle temperature is wrong",
        21 => "Paused: the bed temperature is wrong",
        22 => "Unloading filament",
        23 => "Paused: the head lost its position",
        24 => "Loading filament",
        25 | 31 => "Adjusting the motors",
        26 => "Paused: the AMS is gone",
        27 => "Paused: the cooling fan is too slow",
        28 => "Paused: the chamber temperature is wrong",
        29 => "Cooling the chamber",
        32 => "Paused: filament sticks to the nozzle",
        33 => "Paused: the cutter has a problem",
        34 => "Paused: the first layer has a problem",
        35 => "Paused: the nozzle is clogged",
        36..=38 => "Checking the accuracy",
        39 => "Measuring the nozzle offset",
        40 => "Leveling the hot bed",
        41 | 42 => "Checking doors and covers",
        45 | 46 | 53 | 60 => "Adjusting the camera",
        49 | 63 => "Heating the chamber",
        50 => "Cooling the bed",
        52 | 55 => "Checking the material",
        58 | 82 => "Letting the bed settle",
        65 | 66 | 68 | 70..=72 | 74..=77 => "Getting ready",
        69 => "Cooling the nozzle",
        _ => "",
    }
}

impl Link for Bambu {
    fn info(&self) -> &Info {
        &self.info
    }

    fn status(&self) -> &Status {
        &self.status
    }

    fn step(&mut self) -> Result<Duration> {
        self.hear(Duration::from_millis(250), None)?;
        let quiet = self.mqtt.heard.elapsed();
        if quiet > self.silence * 2 {
            return Err(Error::new(Kind::Lost).detail("no sign of life"));
        }
        // the connection lives but the reports stopped
        if self.reported.elapsed() > Duration::from_secs(60) && self.asked.elapsed() > Duration::from_secs(60) {
            self.ask_all()?;
        }
        Ok(Duration::ZERO)
    }

    fn act(&mut self, action: &Action) -> Result<()> {
        let short = Duration::from_secs(5);
        match action {
            Action::Pause => {
                self.ask("print", json!({"command": "pause", "param": ""}), true, short, |s| s.state == State::Paused)?;
            }
            Action::Resume => {
                self.ask("print", json!({"command": "resume", "param": ""}), true, short, |s| s.state == State::Printing)?;
            }
            Action::Stop => {
                self.ask("print", json!({"command": "stop", "param": ""}), true, short, |s| !s.state.has_job())?;
            }
            Action::Start { file, options, sent } => self.start(file, options, sent.as_ref())?,
            Action::Nozzle { index, degrees } => {
                let count = self.status.nozzles.len().max(1);
                if *index >= count {
                    return Err(Error::new(Kind::Argument).detail("no such nozzle"));
                }
                if count > 1 {
                    let order = json!({"command": "set_nozzle_temp", "extruder_index": index, "target_temp": degrees.round() as i64});
                    self.ask("print", order, false, short, |_| false)?;
                } else {
                    self.gcode(format!("M104 S{degrees:.0}\n"))?;
                }
            }
            Action::Bed { degrees } => self.gcode(format!("M140 S{degrees:.0}\n"))?,
            Action::Light { on } => {
                let order = json!({
                    "command": "ledctrl", "led_node": "chamber_light", "led_mode": if *on { "on" } else { "off" },
                    "led_on_time": 500, "led_off_time": 500, "loop_times": 0, "interval_time": 0,
                });
                self.ask("system", order, false, short, |s| s.light == Some(*on))?;
            }
            Action::Load { .. } | Action::Unload | Action::Reread { .. } => {
                let order = feed_order(&self.status, action)?;
                self.ask("print", order, false, Duration::from_secs(8), |s| s.state == State::Busy)?;
            }
            Action::Dry { unit, on } => {
                let order = dry_order(&self.status, unit, *on)?;
                let now = |s: &Status| s.units.iter().any(|u| u.label == *unit && u.drying == *on);
                self.ask("print", order, false, Duration::from_secs(8), now)?;
                // it says yes to the order and no to the drying when its own power supply is missing
                let end = Instant::now() + Duration::from_secs(10);
                while !now(&self.status) {
                    if Instant::now() > end {
                        return Err(Error::new(Kind::Timeout)
                            .say("The printer has not confirmed this.")
                            .hint("An AMS only dries with its own power supply. Look at the printer's screen."));
                    }
                    self.hear(Duration::from_millis(250), None)?;
                }
            }
            Action::Refill { on } => {
                let order = json!({"command": "print_option", "auto_switch_filament": on});
                self.ask("print", order, false, short, |s| s.refill == Some(*on))?;
            }
            Action::Speed { percent } => {
                // four steps, named by their percentages: silent 50, normal 100, sport 124, ludicrous 166
                let step = match percent {
                    0..=75 => "1",
                    76..=112 => "2",
                    113..=145 => "3",
                    _ => "4",
                };
                self.ask("print", json!({"command": "print_speed", "param": step}), false, short, |_| false)?;
            }
            Action::ClearProblem => {
                let error = self.raw.int("print.print_error").unwrap_or(0);
                let task = self.raw.text("print.subtask_id").unwrap_or_else(|| "0".into());
                let order = json!({"command": "clean_print_error", "subtask_id": task, "print_error": error});
                self.ask("print", order, false, short, |s| s.problems.is_empty())?;
            }
            Action::Skip { parts, all } => {
                if all.len() > parts::BAMBU_MAX {
                    return Err(Error::new(Kind::Unsupported)
                        .say("Bambu Lab printers can only leave out a part when there are at most 64 of them."));
                }
                let now = self.status.parts.clone().unwrap_or_default();
                let fresh = parts::check(all, &now.skipped, parts)?;
                let numbers: Vec<i64> = fresh.iter().filter_map(|id| id.parse().ok()).collect();
                if numbers.is_empty() {
                    return Ok(());
                }
                let gone = |s: &Status| s.parts.as_ref().is_some_and(|p| fresh.iter().all(|f| p.skipped.contains(f)));
                self.ask("print", json!({"command": "skip_objects", "obj_list": numbers}), true, Duration::from_secs(10), gone)?;
                // its yes comes first, the list a little later; without a report the picture would show the old state
                let end = Instant::now() + Duration::from_secs(10);
                while !gone(&self.status) {
                    if Instant::now() > end {
                        return Err(Error::new(Kind::Timeout)
                            .say("The printer did not confirm that it leaves out this part.")
                            .hint("Look at the plate again, or at the screen of the printer."));
                    }
                    self.hear(Duration::from_millis(250), None)?;
                }
            }
            Action::Refresh => self.ask_all()?,
            Action::Home { .. } if able(self.raw.at("print"), HOME_ORDER) => {
                self.ask("print", json!({"command": "back_to_center"}), false, short, |_| false)?;
            }
            Action::Home { axes } => {
                let axes: String = axes.chars().map(|a| format!(" {a}")).collect();
                self.gcode(format!("G28{axes}\n"))?;
            }
            Action::Move { axis: 'E', .. } => return Err(super::unsupported()),
            Action::Move { axis, mm, .. } if able(self.raw.at("print"), MOVE_ORDER) => {
                // it knows two steps
                let big = match mm.abs() {
                    1.0 => 0,
                    10.0 => 1,
                    _ => {
                        return Err(Error::new(Kind::Refused).say("This printer only takes steps of 1 and 10 mm.").hint(""));
                    }
                };
                let dir = if *mm > 0.0 { 1 } else { -1 };
                let order = json!({"command": "xyz_ctrl", "axis": axis.to_string(), "dir": dir, "mode": big});
                self.ask("print", order, false, short, |_| false)?;
            }
            Action::Move { axis, mm, .. } => {
                let pace = if *axis == 'Z' { 900 } else { 3000 };
                // with its own ends switched on, and everything as it was afterwards
                self.gcode(format!("M211 S \nM211 X1 Y1 Z1\nM1002 push_ref_mode\nG91 \nG1 {axis}{mm:.1} F{pace}\nM1002 pop_ref_mode\nM211 R\n"))?;
            }
            Action::Fan { id, percent } => {
                let fan = self.status.fans.iter().find(|f| f.id == *id).ok_or_else(|| Error::new(Kind::NotFound).detail(json::clean(id)))?;
                match fan.id.split_at(1) {
                    ("N", number) => {
                        let order = json!({"command": "set_fan", "fan_index": number.parse::<i64>().unwrap_or(1), "speed": percent});
                        self.ask("print", order, false, short, |_| false)?;
                    }
                    _ => self.gcode(format!("M106 {} S{} \n", fan.id, (f64::from(*percent) * 2.55).round()))?,
                }
            }
            Action::Chamber { .. }
            | Action::Spool { .. }
            | Action::Fill { .. }
            | Action::Flow { .. }
            | Action::Offset { .. }
            | Action::Advance { .. }
            | Action::Limits { .. }
            | Action::Emergency
            | Action::Line { .. } => return Err(super::unsupported()),
        }
        Ok(())
    }

    fn uploader(&self, net: Net) -> Result<Box<dyn Uploader>> {
        if self.status.storage.is_some_and(|s| s.missing) {
            return Err(Error::new(Kind::Storage));
        }
        Ok(Box::new(Sender { net, host: self.host.clone(), port: self.ports.0, code: self.code.clone(), serial: self.serial.clone() }))
    }

    fn camera(&mut self, net: Net) -> Result<Camera> {
        match self.status.camera {
            CameraKind::Pictures => {
                Ok(Camera::Bambu { net, host: self.host.clone(), port: self.ports.1, serial: self.serial.clone(), code: self.code.clone() })
            }
            CameraKind::Rtsp => {
                let url = self.raw.raw("print.ipcam.rtsp_url").unwrap_or_default();
                rtsp(url, &self.host, &self.code).map(|url| Camera::Rtsp { url }).ok_or_else(super::no_camera)
            }
            _ => Err(Error::new(Kind::Unsupported)
                .say("The camera is not open to other programs.")
                .hint("On the printer open the network settings and switch on LAN Mode Liveview.")),
        }
    }

    fn parts(&mut self, net: Net) -> Result<Layout> {
        let p = self.raw.at("print");
        let (file, title) = (p.raw("gcode_file").unwrap_or_default(), p.raw("subtask_name").unwrap_or_default());
        let plate = running_plate(p);
        let layers = p.int("total_layer_num").and_then(|l| u32::try_from(l).ok()).filter(|l| *l > 0);
        let places = places(file, title);
        let sender = Sender { net, host: self.host.clone(), port: self.ports.0, code: self.code.clone(), serial: self.serial.clone() };
        Ok(Layout::Fetch(Box::new(move || sender.look(&places, plate, layers))))
    }

    fn close(self: Box<Self>) {
        self.mqtt.close();
    }
}

/// The address of the video with the sign-in in it. The host the printer names may be out of date, so ours is used.
fn rtsp(url: &str, host: &str, code: &Secret) -> Option<Secret> {
    let (scheme, rest) = url.split_once("://")?;
    if !matches!(scheme, "rtsp" | "rtsps") {
        return None;
    }
    let (place, path) = rest.split_once('/').unwrap_or((rest, "streaming/live/1"));
    let port = Place::parse(place.rsplit('@').next()?).ok()?.port.unwrap_or(322);
    let host = crate::net::url::host_text(host);
    let code = crate::net::url::encode(code.expose());
    path.bytes().all(|b| b.is_ascii_graphic()).then(|| Secret::new(format!("{scheme}://{USER}:{code}@{host}:{port}/{path}")))
}

struct Sender {
    net: Net,
    host: String,
    port: u16,
    code: Secret,
    serial: String,
}

/// The plate that is being printed, if the printer tells.
fn running_plate(p: &Value) -> Option<u32> {
    let inside = p.raw("gcode_file").and_then(|f| f.rsplit('/').next()?.strip_prefix("plate_")?.strip_suffix(".gcode")?.parse().ok());
    inside.or_else(|| p.int("plate_idx").and_then(|n| u32::try_from(n).ok())).filter(|n| *n > 0)
}

/// Where the file of the running print may lie. Files sent over the network are at the top; `cache` is where the maker's own
/// programs put theirs.
fn places(file: &str, title: &str) -> Vec<String> {
    let mut names = Vec::new();
    let file = file.rsplit('/').next().unwrap_or_default();
    if file.to_ascii_lowercase().ends_with(".3mf") {
        names.push(file.to_owned());
    }
    if !title.is_empty() && !title.contains(['/', '\\']) {
        names.extend([format!("{title}.gcode.3mf"), format!("{title}.3mf")]);
    }
    let mut out: Vec<String> = Vec::new();
    for name in names.into_iter().filter(|n| !n.chars().any(char::is_control)) {
        for place in [name.clone(), format!("cache/{name}")] {
            if !out.contains(&place) {
                out.push(place);
            }
        }
    }
    out
}

impl Sender {
    /// Fetches the file of the running print and looks into it. Of a name that is there twice only the right one counts.
    fn look(&self, places: &[String], plate: Option<u32>, layers: Option<u32>) -> Result<Plan> {
        let unsure = || {
            Error::new(Kind::NotFound)
                .say("The file of this print is not to be found on the printer.")
                .hint("Leave the part out at the screen of the printer.")
        };
        let mut ftp = Ftp::open(&self.net, &self.host, self.port, Some(&self.serial), USER, &self.code)?;
        let mut problem = None;
        let mut found: Option<Plan> = None;
        for place in places {
            if ftp.size(place)?.is_none() {
                continue;
            }
            let mut bytes = Vec::new();
            match ftp.download(place, FILE_MAX, &mut bytes) {
                Ok(_) => {}
                Err(e) if e.kind == Kind::NotFound => continue,
                Err(e) => return Err(e),
            }
            match parts::project(&mut std::io::Cursor::new(&bytes), plate) {
                Ok(Some(plan)) if layers.is_none() || plan.layers == layers => {
                    if found.as_ref().is_some_and(|other| *other != plan) {
                        ftp.close();
                        return Err(Error::new(Kind::Unsupported)
                            .say("There are two different files with the name of this print on the printer.")
                            .hint("Leave the part out at the screen of the printer."));
                    }
                    found = Some(plan);
                }
                // an older file of the same name
                Ok(Some(_)) => {}
                Ok(None) => drop(problem.get_or_insert_with(super::no_parts)),
                Err(e) => drop(problem.get_or_insert(e)),
            }
        }
        ftp.close();
        found.ok_or_else(|| problem.unwrap_or_else(unsure))
    }
}

/// Larger files are not looked into; they would take minutes.
const FILE_MAX: u64 = 200 << 20;

impl Uploader for Sender {
    fn name(&self, wanted: &str) -> String {
        let (stem, _) = split_name(wanted);
        safe_name(&format!("{stem}.gcode.3mf"), plain_letter, 100)
    }

    fn send(&mut self, file: &mut LocalFile, name: &str, start: Option<&Options>, told: &mut dyn FnMut(u64)) -> Result<Sent> {
        let inside = file.zip_names()?.ok_or_else(|| wrong_sort("Bambu Lab printers need a sliced project file (.gcode.3mf)."))?;
        let plate = format!("Metadata/plate_{}.gcode", start.map_or(1, |o| o.plate));
        let sliced = |name: &str| name.starts_with("Metadata/plate_") && name.ends_with(".gcode");
        if !inside.iter().any(|name| sliced(name)) || (start.is_some() && !inside.contains(&plate)) {
            return Err(wrong_sort("This project file holds no sliced plate."));
        }
        let mut ftp = Ftp::open(&self.net, &self.host, self.port, Some(&self.serial), USER, &self.code)?;
        let size = file.size;
        let feed = Feed { before: Vec::new(), file: &mut file.file, from: 0, size, after: Vec::new(), told };
        ftp.upload(name, feed)?;
        if let Some(there) = ftp.size(name)?
            && there != size
        {
            let _ = ftp.delete(name);
            return Err(Error::new(Kind::Lost).say("The file did not arrive whole.").detail(format!("{there} of {size} bytes")));
        }
        ftp.close();
        Ok(Sent { file: name.to_owned(), started: false })
    }

    fn clean_up(&mut self, net: &Net, name: &str) {
        if let Ok(mut ftp) = Ftp::open(net, &self.host, self.port, Some(&self.serial), USER, &self.code) {
            let _ = ftp.delete(name);
            ftp.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Filament;
    use proptest::prelude::*;

    fn a1() -> Model {
        Model::find("N2S").unwrap()
    }

    /// The way an A1 with an AMS lite reports; made up, after the shape in the public documentation.
    fn report() -> Value {
        json!({
            "command": "push_status", "msg": 0, "sequence_id": "400", "gcode_state": "IDLE", "stg_cur": 0, "print_error": 0,
            "nozzle_temper": 27.8125, "nozzle_target_temper": 0, "bed_temper": 29.75, "bed_target_temper": 0, "chamber_temper": 5,
            "mc_percent": 0, "mc_remaining_time": 0, "layer_num": 0, "total_layer_num": 0, "subtask_name": "", "gcode_file": "",
            "home_flag": 0x100, "sdcard": true, "spd_mag": 100, "spd_lvl": 2, "hms": [], "lights_report": [{"node": "chamber_light", "mode": "off"}],
            "ams": {
                "ams_exist_bits": "1", "tray_exist_bits": "7", "tray_now": "255", "ams": [{"id": "0", "tray": [
                    {"id": "0", "tray_type": "PLA", "tray_color": "76D9F4FF", "cols": ["76D9F4FF"], "remain": 100, "nozzle_temp_min": "190", "nozzle_temp_max": "240", "tag_uid": "0000000000000000", "tray_sub_brands": ""},
                    {"id": "1", "tray_type": "PETG", "tray_color": "FFF144FF", "remain": 40, "tag_uid": "DE6CF07300000100", "tray_sub_brands": "PETG HF"},
                    {"id": "2", "tray_type": "", "tray_color": "00000000"},
                    {"id": "3"}
                ]}]
            },
            "vt_tray": {"id": "254", "tray_type": "TPU", "tray_color": "FF0000FF"}
        })
    }

    #[test]
    fn models() {
        for (text, want) in [
            ("N2S", "A1"),
            ("Bambu Lab A1 mini", "A1 mini"),
            ("Bambu Lab X1-Carbon", "X1 Carbon"),
            ("C12", "P1S"),
            ("H2D", "H2D"),
            ("Bambu Lab P2S", "P2S"),
        ] {
            assert_eq!(Model::find(text).map(|m| m.name), Some(want), "{text}");
        }
        assert_eq!(Model::find("Z99"), None);
        assert_eq!(Model::find(""), None);
        assert_eq!(Model::by_serial("03919A000000000").map(|m| m.name), Some("A1"));
        assert_eq!(Model::by_serial("039"), None);
    }

    #[test]
    fn idle_printer_with_ams_lite() {
        let mut raw = json!({});
        absorb(&mut raw, &report());
        let s = status(&raw, &a1(), false);
        assert_eq!((s.state, s.stage.as_str(), &s.job, &s.chamber), (State::Idle, "", &None, &None));
        assert_eq!(s.nozzles, [Heat { now: Some(27.8125), target: Some(0.0), max: None }]);
        assert_eq!(s.slots.len(), 5);
        let slot = &s.slots[0];
        assert_eq!((slot.id.as_str(), slot.label.as_str(), slot.unit.as_str(), slot.filled), ("0", "A1", "AMS", Filled::Loaded));
        assert_eq!((slot.colors.as_slice(), slot.temps, slot.percent), (&["#76D9F4".to_owned()][..], Some((190, 240)), None));
        assert_eq!((s.slots[1].brand.as_str(), s.slots[1].percent), ("Bambu Lab", Some(40)));
        assert_eq!((s.slots[2].filled, s.slots[2].colors.len()), (Filled::Loaded, 0));
        assert_eq!(s.slots[3].filled, Filled::Empty);
        assert_eq!((s.slots[4].id.as_str(), s.slots[4].external, s.slots[4].material.as_str()), ("ext254", true, "TPU"));
        assert_eq!((s.light, s.storage.map(|s| s.missing), s.camera), (Some(false), Some(false), CameraKind::Pictures));
        assert!(s.can.contains(&Can::Start) && s.problems.is_empty());
    }

    #[test]
    fn small_changes_are_put_in() {
        let mut raw = json!({});
        absorb(&mut raw, &report());
        absorb(
            &mut raw,
            &json!({"command": "push_status", "msg": 1, "gcode_state": "RUNNING", "mc_percent": 12, "mc_remaining_time": 61, "layer_num": 3,
            "total_layer_num": 100, "subtask_name": "box", "gcode_file": "box.gcode.3mf", "nozzle_target_temper": 220,
            "ams": {"tray_now": "1", "ams": [{"id": "0", "tray": [{"id": "1", "remain": 39}, {"id": "0"}]}], "tray_exist_bits": "6"}}),
        );
        let s = status(&raw, &a1(), false);
        let job = s.job.unwrap();
        assert_eq!(
            (s.state, job.name.as_str(), job.percent, job.left, job.layer, job.layers),
            (State::Printing, "box", Some(12.0), Some(3660), Some(3), Some(100))
        );
        assert_eq!((s.slots[1].percent, s.slots[1].material.as_str(), s.slots[1].active), (Some(39), "PETG", true));
        assert_eq!((s.slots[0].filled, s.slots[0].material.as_str()), (Filled::Empty, ""));
        assert_eq!(s.nozzles[0].now, Some(27.8125));
        // a change without the AMS leaves it alone
        absorb(&mut raw, &json!({"command": "push_status", "ams": {"tray_now": "254"}, "stg_cur": 4}));
        let s = status(&raw, &a1(), false);
        assert_eq!((s.slots.len(), s.slots[4].active, s.stage.as_str(), s.state), (5, true, "Changing filament", State::Printing));
    }

    #[test]
    fn states_and_problems() {
        let state = |change: Value| {
            let mut raw = json!({});
            absorb(&mut raw, &report());
            absorb(&mut raw, &change);
            status(&raw, &a1(), false)
        };
        assert_eq!(state(json!({"gcode_state": "FAILED", "print_error": CANCELED})).state, State::Stopped);
        let s = state(json!({"gcode_state": "FAILED", "print_error": 0x0500_C010u32, "gcode_file": "a.3mf"}));
        assert_eq!((s.state, s.problems[0].code.as_str(), s.problems[0].mild), (State::Failed, "0500-C010", false));
        let s = state(
            json!({"hms": [{"attr": 0x0300_0100u32, "code": 0x0002_0001}, {"attr": 0x0700_0200, "code": 0x0003_0002}, {"attr": "x"}, 7]}),
        );
        assert_eq!(
            s.problems.iter().map(|p| (p.code.as_str(), p.mild)).collect::<Vec<_>>(),
            [("HMS_0300_0100_0002_0001", false), ("HMS_0700_0200_0003_0002", true)]
        );
        assert_eq!(state(json!({"gcode_state": "PREPARE", "gcode_file_prepare_percent": "40"})).stage, "Getting the file ready (40%)");
        assert_eq!(state(json!({"gcode_state": "RUNNING", "stg_cur": 1})).state, State::Preparing);
        assert_eq!(state(json!({"gcode_state": "PAUSE", "stg_cur": 6})).stage, "Paused: the filament ran out");
        assert_eq!(state(json!({"stg_cur": 25})).state, State::Busy);
        assert_eq!(state(json!({"stg_cur": 255})).state, State::Idle);
        assert_eq!(state(json!({"gcode_state": "DANCING"})).state, State::Unknown);
        assert!(state(json!({"home_flag": 0})).storage.unwrap().missing);
        let s = state(json!({"fun": "20000000"}));
        assert!(!s.can.contains(&Can::Start) && s.problems[0].code == "developer-mode");
        assert!(state(json!({"fun": "11A30F9CFB"})).can.is_empty() == false);
    }

    #[test]
    fn answers_to_orders() {
        assert!(verdict(&json!({"result": "SUCCESS", "reason": "SUCCESS", "err_code": 0})).is_ok());
        assert!(verdict(&json!({"command": "x"})).is_ok());
        assert_eq!(
            verdict(&json!({"result": "failed", "reason": "mqtt message verify failed", "err_code": 84033543})).unwrap_err().kind,
            Kind::Locked
        );
        assert_eq!(verdict(&json!({"result": "fail", "reason": "no"})).unwrap_err().kind, Kind::Refused);
    }

    #[test]
    fn numbers_of_orders_are_our_own() {
        for _ in 0..1000 {
            let number = first_number();
            assert!(number > 30_000 && number < i32::MAX as u32 - 1_000_000);
        }
    }

    #[test]
    fn start_orders() {
        let slot = |id: Option<&str>| Filament { slot: id.map(str::to_owned), ..Filament::default() };
        let options = Options {
            filaments: vec![slot(Some("5")), slot(None), slot(Some("ext254")), slot(Some("128"))],
            plate: 2,
            level_bed: Some(false),
            ..Options::default()
        };
        let order = start_order(&a1(), &json!({}), "/box.gcode.3mf", "My box.gcode.3mf", &options).unwrap();
        assert_eq!(order["param"], "Metadata/plate_2.gcode");
        assert_eq!((order["url"].as_str(), order["subtask_name"].as_str()), (Some("file:///sdcard/box.gcode.3mf"), Some("My box")));
        assert_eq!(
            (&order["ams_mapping"], &order["use_ams"], &order["bed_leveling"]),
            (&json!([5, -1, -1, 128]), &json!(true), &json!(false))
        );
        assert_eq!(
            order["ams_mapping2"],
            json!([{"ams_id": 1, "slot_id": 1}, {"ams_id": 255, "slot_id": 255}, {"ams_id": 255, "slot_id": 0}, {"ams_id": 128, "slot_id": 0}])
        );
        let heads = json!({"print": {"device": {"extruder": {"info": [{"id": 0}, {"id": 1}]}}}});
        let order = start_order(&Model::find("H2D").unwrap(), &heads, "a.gcode.3mf", "a", &options).unwrap();
        assert_eq!(
            (order["url"].as_str(), &order["use_ams"], &order["nozzle_offset_cali"]),
            (Some("ftp:///a.gcode.3mf"), &json!(1), &json!(2))
        );
        assert_eq!(order["ams_mapping2"][2], json!({"ams_id": 254, "slot_id": 0}));
        let bad = Options { filaments: vec![slot(Some("999"))], ..Options::default() };
        assert_eq!(start_order(&a1(), &json!({}), "a", "a", &bad).unwrap_err().kind, Kind::Argument);
    }

    #[test]
    fn serial_numbers() {
        let shown = |name: &str| Certificate { key: vec![], name: name.into(), fingerprint: String::new() };
        assert_eq!(serial(Some(&shown("03919A000000000")), "").unwrap(), "03919A000000000");
        assert_eq!(serial(Some(&shown("03919A000000000")), "03919A000000001").unwrap_err().kind, Kind::WrongPrinter);
        assert_eq!(serial(Some(&shown("my proxy")), "03919A000000001").unwrap(), "03919A000000001");
        assert_eq!(serial(None, "").unwrap_err().kind, Kind::Argument);
        // the serial becomes part of a topic
        assert_eq!(serial(None, "a/#").unwrap_err().kind, Kind::Argument);
    }

    #[test]
    fn addresses_of_videos() {
        let code = Secret::new("1234 678");
        let url = |text: &str| rtsp(text, "192.0.2.5", &code).map(|u| u.expose().to_owned());
        assert_eq!(url("rtsps://10.0.0.1:322/streaming/live/1").as_deref(), Some("rtsps://bblp:1234%20678@192.0.2.5:322/streaming/live/1"));
        assert_eq!(url("rtsps://10.0.0.1/streaming/live/1").as_deref(), Some("rtsps://bblp:1234%20678@192.0.2.5:322/streaming/live/1"));
        assert_eq!((url("disable"), url("http://x/"), url("rtsps://x/a b")), (None, None, None));
    }

    fn value() -> impl Strategy<Value = Value> {
        let leaf = prop_oneof![
            Just(Value::Null),
            any::<bool>().prop_map(Value::from),
            any::<i64>().prop_map(Value::from),
            any::<f64>().prop_map(Value::from),
            ".{0,12}".prop_map(Value::from),
            "[0-9a-fA-F]{0,18}".prop_map(Value::from)
        ];
        leaf.prop_recursive(3, 24, 6, |inner| {
            prop_oneof![
                proptest::collection::vec(inner.clone(), 0..6).prop_map(Value::from),
                proptest::collection::vec(("id|tray|ams|state|temp|info|code|attr|tray_now|cols|node|mode", inner), 0..6)
                    .prop_map(|p| Value::Object(p.into_iter().collect())),
            ]
        })
    }

    proptest! {
        #[test]
        fn any_report_is_handled(changes in proptest::collection::vec((proptest::sample::select(vec!["ams", "vt_tray", "vir_slot", "hms", "gcode_state", "stg_cur", "print_error", "device", "aux", "fun", "home_flag", "lights_report", "ipcam", "mc_percent", "mc_remaining_time", "layer_num"]), value()), 0..8)) {
            let mut raw = json!({});
            absorb(&mut raw, &report());
            for (key, value) in changes {
                let mut change = json!({});
                change[key] = value;
                absorb(&mut raw, &change);
                let s = status(&raw, &a1(), false);
                prop_assert!(s.slots.len() < 200);
                let _ = s.json().to_string();
            }
            absorb(&mut raw, &json!(5));
        }
    }
}
