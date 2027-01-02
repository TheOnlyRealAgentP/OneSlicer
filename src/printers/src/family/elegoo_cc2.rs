//! Elegoo Centauri Carbon 2. The printer itself is the MQTT server; files go to it over HTTP. Needs LAN Only Mode.

use super::elegoo_cc::{canvas_slots, slot_map};
use super::{Link, LocalFile, Sent, Uploader, plain_letter, safe_name, split_name, wrong_sort};
use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::find::udp;
use crate::json::{self, Look};
use crate::model::{Action, CameraKind, Can, Heat, Info, Job, Options, Problem, State, Status, Storage, Target};
use crate::net::Net;
use crate::net::http::{Feed, Http, Login};
use crate::net::mqtt::{Greeting, Mqtt};
use crate::net::url::Place;
use crate::secret::Secret;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const MQTT: u16 = 1883;
const DISCOVERY: u16 = 52700;
const USER: &str = "elegoo";
/// The password of every printer on which no access code was set.
const NO_CODE: &str = "123456";
const MESSAGE_MAX: usize = 4 << 20;
const CHUNK: u64 = 1 << 20;

const FACTS: i64 = 1001;
const STATUS: i64 = 1002;
const START: i64 = 1020;
const PAUSE: i64 = 1021;
const STOP: i64 = 1022;
const RESUME: i64 = 1023;
const HEAT: i64 = 1028;
const LIGHT: i64 = 1029;
const SPEED: i64 = 1031;
const VIDEO: i64 = 1042;
const ROOM: i64 = 1048;
const BOXES: i64 = 2005;
/// Sent by the printer when something changed.
const CHANGED: i64 = 6000;
const FACTS_CHANGED: i64 = 6008;

pub struct ElegooCc2 {
    net: Net,
    host: String,
    mqtt: Mqtt,
    serial: String,
    client: String,
    code: Secret,
    number: i64,
    raw: Value,
    boxes: Value,
    room: Option<Storage>,
    info: Info,
    status: Status,
    /// The number of the last change, to notice when some were lost.
    last: Option<i64>,
    gaps: u32,
    beat: Instant,
    boxes_asked: Instant,
    http_port: u16,
    camera_port: u16,
}

impl ElegooCc2 {
    pub fn open(target: &Target, net: &Net) -> Result<Self> {
        let host = target.address.host.clone();
        let found = udp::ask(net, &host, target.port("discovery", DISCOVERY), br#"{"id":0,"method":7000}"#, Duration::from_millis(2500));
        let found = found.and_then(|bytes| json::parse(&bytes).ok()).unwrap_or(Value::Null);
        net.stop.check()?;
        if found.int("result.lan_status") == Some(0) {
            return Err(Error::new(Kind::Locked).hint("On the printer open Settings, Network and switch on LAN Only Mode."));
        }
        let typed = target.login.serial.trim();
        let serial = found.raw("result.sn").filter(|s| !s.is_empty()).unwrap_or(typed).to_owned();
        if !typed.is_empty() && !serial.eq_ignore_ascii_case(typed) {
            return Err(Error::new(Kind::WrongPrinter)
                .say("Another Elegoo printer answers at this address.")
                .detail(format!("serial number {}", json::clean(&serial))));
        }
        // it becomes part of the topics
        if serial.is_empty() || !serial.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return Err(Error::new(Kind::Argument)
                .say("The serial number of the printer is needed.")
                .hint("The printer shows it in its settings."));
        }
        let code = if target.login.code.is_empty() { Secret::new(NO_CODE) } else { target.login.code.clone() };
        let conn = net.tcp(&host, target.port("mqtt", MQTT))?;
        // the form the maker's open library uses
        let client = format!("1_PC_{}", 1000 + u16::from_be_bytes(crate::net::random()) % 9000);
        let greeting = Greeting { client: &client, user: USER, password: &code, alive: Duration::from_secs(60) };
        let mut mqtt = Mqtt::open(conn, &greeting, MESSAGE_MAX).map_err(|e| {
            if e.kind == Kind::Secret {
                e.say("The access code is wrong or missing.").hint("The printer shows it in its network settings.")
            } else {
                e
            }
        })?;
        register(&mut mqtt, &serial, &client, net.limits.reply)?;
        mqtt.subscribe(&[&format!("elegoo/{serial}/{client}/api_response"), &format!("elegoo/{serial}/api_status")])?;
        let now = Instant::now();
        let mut out = Self {
            net: net.clone(),
            info: Info {
                name: found.text("result.host_name").unwrap_or_default(),
                model: found.text("result.machine_model").unwrap_or_else(|| "Centauri Carbon 2".into()),
                serial: serial.clone(),
                ..Info::default()
            },
            host,
            mqtt,
            serial,
            client,
            code,
            number: 0,
            raw: json!({}),
            boxes: Value::Null,
            room: None,
            status: Status::default(),
            last: None,
            gaps: 0,
            beat: now,
            boxes_asked: now,
            http_port: target.port("http", 80),
            camera_port: target.port("camera", 8080),
        };
        let facts = out.ask(FACTS, json!({}))?;
        out.learn(&facts);
        out.raw = out.ask(STATUS, json!({}))?;
        out.look_at_room()?;
        out.look_at_boxes()?;
        out.refresh();
        Ok(out)
    }

    fn learn(&mut self, facts: &Value) {
        for (field, key) in [
            (&mut self.info.name, "hostname"),
            (&mut self.info.model, "machine_model"),
            (&mut self.info.firmware, "software_version.ota_version"),
        ] {
            if let Some(text) = facts.text(key) {
                *field = text;
            }
        }
    }

    fn look_at_room(&mut self) -> Result<()> {
        if let Some(room) = self.maybe(ROOM, json!({"storage_media": "local"}))? {
            let size = |key: &str| room.int(key).and_then(|b| u64::try_from(b).ok());
            self.room = Some(Storage { free: size("free_bytes"), total: size("total_bytes"), missing: false });
        }
        Ok(())
    }

    fn look_at_boxes(&mut self) -> Result<()> {
        self.boxes_asked = Instant::now();
        if let Some(boxes) = self.maybe(BOXES, json!({}))? {
            self.boxes = boxes.at("canvas_info").clone();
        }
        Ok(())
    }

    fn refresh(&mut self) {
        self.status = status(&self.raw, &self.boxes);
        self.status.storage = self.room;
    }

    fn send(&mut self, method: i64, params: Value) -> Result<i64> {
        self.number += 1;
        let topic = format!("elegoo/{}/{}/api_request", self.serial, self.client);
        self.mqtt.publish(&topic, json!({"id": self.number, "method": method, "params": params}).to_string().as_bytes(), false)?;
        Ok(self.number)
    }

    /// Takes in one message; returns it if it answers a question.
    fn hear(&mut self, wait: Duration) -> Result<Option<Value>> {
        if self.beat.elapsed() > Duration::from_secs(10) {
            // the printer forgets us after 65 seconds without this
            self.beat = Instant::now();
            self.mqtt.publish(&format!("elegoo/{}/{}/api_request", self.serial, self.client), br#"{"type":"PING"}"#, false)?;
        }
        let Some(message) = self.mqtt.next(wait)? else { return Ok(None) };
        let Ok(value) = json::parse(&message.body) else { return Ok(None) };
        if message.topic.ends_with("/api_response") {
            return Ok((value.raw("type") != Some("PONG")).then_some(value));
        }
        match value.int("method") {
            Some(CHANGED) => {
                let id = value.int("id");
                self.gaps = if self.last.zip(id).is_some_and(|(last, id)| id != last.wrapping_add(1)) { self.gaps + 1 } else { 0 };
                self.last = id.or(self.last);
                json::merge(&mut self.raw, value.at("result").clone());
                self.refresh();
            }
            Some(FACTS_CHANGED) => self.learn(value.at("result")),
            _ => {}
        }
        Ok(None)
    }

    fn ask(&mut self, method: i64, params: Value) -> Result<Value> {
        let number = self.send(method, params)?;
        let end = Instant::now() + self.net.limits.reply;
        while Instant::now() < end {
            if let Some(answer) = self.hear(Duration::from_millis(250))?
                && answer.int("id") == Some(number)
            {
                let result = answer.at("result");
                return match result.int("error_code").unwrap_or(0) {
                    0 => Ok(result.clone()),
                    code => Err(refusal(code)),
                };
            }
        }
        Err(Error::new(Kind::Timeout).detail(format!("no answer to method {method}")))
    }

    /// A question whose answer is nice to have; not every version knows all of them.
    fn maybe(&mut self, method: i64, params: Value) -> Result<Option<Value>> {
        match self.ask(method, params) {
            Ok(answer) => Ok(Some(answer)),
            Err(e) if matches!(e.kind, Kind::Lost | Kind::Canceled) => Err(e),
            Err(_) => Ok(None),
        }
    }

    fn until(&mut self, wait: Duration, done: impl Fn(&Status) -> bool) -> Result<bool> {
        let end = Instant::now() + wait;
        while !done(&self.status) {
            if Instant::now() > end {
                return Ok(false);
            }
            self.step()?;
        }
        Ok(true)
    }

    fn start(&mut self, file: &str, options: &Options) -> Result<()> {
        let map = slot_map(options, &self.status.slots)?;
        // it may still be looking through the file
        self.until(Duration::from_secs(60), |s| s.stage != RECEIVING)?;
        let level = options.level_bed.unwrap_or(true);
        let other_side = options.plate_type.as_deref().is_some_and(|p| p.eq_ignore_ascii_case("b"));
        let order = json!({
            "storage_media": "local",
            "filename": file.trim_start_matches('/'),
            "config": {
                "delay_video": options.timelapse == Some(true),
                "printer_check": level,
                "print_layout": if other_side { "B" } else { "A" },
                "bedlevel_force": false,
                "slot_map": map,
            },
        });
        self.ask(START, order)?;
        if self.until(Duration::from_secs(30), |s| s.state.has_job())? {
            return Ok(());
        }
        Err(Error::new(Kind::Timeout)
            .say("The printer did not confirm the start.")
            .hint("Look at the screen of the printer before you try again."))
    }
}

/// The printer only listens to programs that have put themselves on its list; there are about four places.
fn register(mqtt: &mut Mqtt, serial: &str, client: &str, wait: Duration) -> Result<()> {
    let request = format!("{client}_req");
    let answers = format!("elegoo/{serial}/{request}/register_response");
    mqtt.subscribe(&[&answers])?;
    let end = Instant::now() + wait;
    let mut next = Instant::now();
    while Instant::now() < end {
        if Instant::now() >= next {
            let body = json!({"client_id": client, "request_id": request}).to_string();
            mqtt.publish(&format!("elegoo/{serial}/api_register"), body.as_bytes(), false)?;
            next += Duration::from_secs(3);
        }
        let Some(message) = mqtt.next(Duration::from_millis(250))? else { continue };
        if message.topic != answers {
            continue;
        }
        let words = json::parse(&message.body).ok().and_then(|v| v.text("error")).unwrap_or_default();
        return match words.as_str() {
            "ok" => Ok(()),
            _ if words.contains("too many") => Err(Error::new(Kind::Busy)
                .say("Too many programs are connected to the printer.")
                .hint("Close other slicers and apps that use this printer, wait a minute and try again.")),
            _ => Err(Error::new(Kind::Refused).detail(words)),
        };
    }
    Err(Error::new(Kind::Timeout)
        .say("The printer lets us in but does not answer.")
        .hint("Check the serial number. If it is right, restart the printer."))
}

/// The printer's error numbers in our words.
fn refusal(code: i64) -> Error {
    let error = match code {
        1000 => Error::new(Kind::Secret).say("The access code is wrong or missing.").hint("The printer shows it in its network settings."),
        1001 => Error::new(Kind::Unsupported),
        1004 | 1011 | 9001..=9003 => Error::new(Kind::Storage)
            .say("The printer could not save the file.")
            .hint("Check that there is room on it, then send the file again."),
        1009 => Error::new(Kind::Busy),
        1010 => Error::new(Kind::Refused).say("There is no print to do this with.").hint(""),
        1021 | 9007 => Error::new(Kind::NotFound),
        1026 => Error::new(Kind::Refused)
            .say("The bed was never leveled.")
            .hint("Switch on bed leveling for this print, or level the bed at the printer."),
        9000 | 9004 => Error::new(Kind::Lost).say("The file did not arrive whole.").hint("Send it again."),
        _ => Error::new(Kind::Refused),
    };
    error.detail(format!("error {code}"))
}

const RECEIVING: &str = "Receiving a file";

/// The status in common words.
fn status(raw: &Value, boxes: &Value) -> Status {
    let mut out = Status::default();
    let print = raw.at("print_status");
    let step = raw.int("machine_status.sub_status").unwrap_or(0);
    let layer = print.int("current_layer").and_then(|l| u32::try_from(l).ok());
    let running = matches!(print.raw("state"), Some("printing" | "paused"));
    let (state, stage) = match raw.int("machine_status.status") {
        Some(0) => (State::Busy, "Starting"),
        Some(1) => match print.raw("state") {
            Some("complete") => (State::Finished, ""),
            Some("cancelled") => (State::Stopped, ""),
            Some("error") => (State::Failed, ""),
            _ => (State::Idle, ""),
        },
        Some(2) => match step {
            1045 | 1096 => (State::Preparing, "Heating the nozzle"),
            1405 | 1906 => (State::Preparing, "Heating the bed"),
            2077 => (State::Finished, ""),
            2401 => (State::Resuming, ""),
            2501 => (State::Pausing, ""),
            2502 | 2505 => (State::Paused, ""),
            2503 => (State::Stopping, ""),
            2504 => (State::Stopped, ""),
            2801 | 2802 => (State::Preparing, "Moving to the start position"),
            2901 | 2902 => (State::Preparing, "Leveling the bed"),
            _ => (State::Printing, ""),
        },
        Some(3 | 4 | 13) if running => (State::Printing, "Changing filament"),
        Some(3 | 4 | 13) => (State::Busy, "Changing filament"),
        Some(5) => (State::Busy, "Leveling the bed"),
        Some(6) => (State::Busy, "Adjusting the heating"),
        Some(7) => (State::Busy, "Checking vibrations"),
        Some(8) => (State::Busy, "Checking itself"),
        Some(9) => (State::Busy, "Updating its software"),
        Some(10) => (State::Busy, "Moving to the start position"),
        Some(11) => (State::Busy, RECEIVING),
        Some(12) => (State::Busy, "Making a time-lapse video"),
        Some(14) => (State::Failed, ""),
        Some(15) => (State::Attention, ""),
        _ => (State::Unknown, ""),
    };
    // heating and moving also happen in the middle of a print
    out.state = if state == State::Preparing && layer.unwrap_or(0) > 0 { State::Printing } else { state };
    out.stage = stage.to_owned();
    let file = print.raw("filename").unwrap_or_default();
    if !file.is_empty() && !matches!(out.state, State::Idle | State::Busy | State::Unknown) {
        let mut job = Job::of(file);
        let seconds = |key: &str| print.num(key).filter(|t| *t >= 0.0).map(|t| t as u64);
        job.percent = print.num("progress").or_else(|| raw.num("machine_status.progress"));
        job.layer = layer;
        job.layers = print.int("total_layer").and_then(|l| u32::try_from(l).ok()).filter(|l| *l > 0);
        job.elapsed = seconds("print_duration");
        job.left = seconds("remaining_time_sec").filter(|_| out.state.has_job());
        out.job = Some(job);
    }
    let heat = |name: &str| Heat::new(raw.at(name).num("temperature"), raw.at(name).num("target"), None).known();
    out.nozzles = heat("extruder").into_iter().collect();
    out.bed = heat("heater_bed");
    out.chamber = heat("ztemperature_sensor").or_else(|| heat("chamber"));
    out.light = raw.int("led.status").map(|l| l > 0);
    // four steps: silent, balanced, sport, ludicrous
    out.speed = raw.int("gcode_move_inf.speed_mode").and_then(|m| [50, 100, 150, 200].get(usize::try_from(m).ok()?).copied());
    out.camera = if raw.flag("external_device.camera") == Some(false) { CameraKind::None } else { CameraKind::Pictures };
    out.slots = canvas_slots(boxes);
    out.problems = problems(raw, &out);
    out.can = vec![
        Can::Upload,
        Can::Start,
        Can::Pause,
        Can::Stop,
        Can::Nozzle,
        Can::Bed,
        Can::Light,
        Can::Speed,
        Can::LevelBed,
        Can::Timelapse,
        Can::PlateType,
    ];
    if !out.slots.is_empty() {
        out.can.push(Can::PickSlots);
    }
    out
}

fn problems(raw: &Value, status: &Status) -> Vec<Problem> {
    let mut out: Vec<Problem> = Vec::new();
    let mut add = |code: &str, text: &str, mild: bool| {
        if out.iter().all(|p| p.code != code) {
            out.push(Problem { code: code.to_owned(), text: text.to_owned(), link: String::new(), mild });
        }
    };
    for code in raw.list("machine_status.exception_status").iter().take(20).filter_map(json::integer).filter(|c| *c != 0) {
        match code {
            109 => add("109", RUNOUT, false),
            _ => add(&code.to_string(), "The printer reports a problem. Its screen shows more about it.", status.state == State::Printing),
        }
    }
    let sensor = raw.at("extruder");
    if status.state == State::Paused
        && sensor.flag("filament_detect_enable") == Some(true)
        && sensor.flag("filament_detected") == Some(false)
    {
        add("109", RUNOUT, false);
    }
    match raw.int("machine_status.status") {
        Some(14) => add("stop", "The printer was stopped by an emergency stop and has to be restarted.", false),
        Some(15) => add("power", "The power was off during a print. The printer asks whether to go on: answer at its screen.", false),
        _ => {}
    }
    if status.state == State::Failed
        && let Some(words) = raw.text("print_status.message")
    {
        add("print", &words, false);
    }
    out
}

const RUNOUT: &str = "The filament ran out. Put in a new spool and go on with the print.";

impl Link for ElegooCc2 {
    fn info(&self) -> &Info {
        &self.info
    }

    fn status(&self) -> &Status {
        &self.status
    }

    fn step(&mut self) -> Result<Duration> {
        self.hear(Duration::from_millis(250))?;
        if self.mqtt.heard.elapsed() > self.net.limits.silence * 2 {
            return Err(Error::new(Kind::Lost).detail("no sign of life"));
        }
        if self.gaps >= 5 {
            // changes were lost, so everything is asked for again
            self.gaps = 0;
            self.raw = self.ask(STATUS, json!({}))?;
            self.refresh();
        }
        if self.boxes_asked.elapsed() > Duration::from_secs(30) {
            self.look_at_boxes()?;
            self.refresh();
        }
        Ok(Duration::ZERO)
    }

    fn act(&mut self, action: &Action) -> Result<()> {
        let done = match action {
            Action::Pause => self.ask(PAUSE, json!({})),
            Action::Resume => self.ask(RESUME, json!({})),
            Action::Stop => self.ask(STOP, json!({})),
            Action::Start { file, options, .. } => return self.start(file, options),
            Action::Nozzle { degrees, .. } => self.ask(HEAT, json!({"extruder": degrees.round() as i64})),
            Action::Bed { degrees } => self.ask(HEAT, json!({"heater_bed": degrees.round() as i64})),
            Action::Light { on } => self.ask(LIGHT, json!({"brightness": if *on { 255 } else { 0 }})),
            Action::Speed { percent } => {
                let mode = match percent {
                    0..=75 => 0,
                    76..=125 => 1,
                    126..=175 => 2,
                    _ => 3,
                };
                self.ask(SPEED, json!({"mode": mode}))
            }
            Action::Refresh => {
                self.raw = self.ask(STATUS, json!({}))?;
                self.look_at_room()?;
                self.look_at_boxes()?;
                self.refresh();
                return Ok(());
            }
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
            | Action::Home { .. } => return Err(super::unsupported()),
        };
        done.map(drop)
    }

    fn uploader(&self, net: Net) -> Result<Box<dyn Uploader>> {
        let place = Place { tls: false, host: self.host.clone(), port: Some(self.http_port), path: String::new() };
        Ok(Box::new(Sender { http: Http::new(net, place, Login::Header("X-Token", self.code.clone())) }))
    }

    fn camera(&mut self, net: Net) -> Result<Camera> {
        if self.status.camera == CameraKind::None {
            return Err(super::no_camera());
        }
        self.ask(VIDEO, json!({"enable": true}))?;
        let place = Place { tls: false, host: self.host.clone(), port: Some(self.camera_port), path: String::new() };
        Ok(Camera::Stream { http: Http::new(net, place, Login::None), path: "/?action=stream".into() })
    }

    fn close(self: Box<Self>) {
        self.mqtt.close();
    }
}

struct Sender {
    http: Http,
}

impl Uploader for Sender {
    fn name(&self, wanted: &str) -> String {
        safe_name(wanted, plain_letter, 100)
    }

    fn send(&mut self, file: &mut LocalFile, name: &str, _: Option<&Options>, told: &mut dyn FnMut(u64)) -> Result<Sent> {
        if split_name(name).1 != ".gcode" {
            return Err(wrong_sort("The Centauri Carbon 2 needs a .gcode file."));
        }
        let sum = file.md5(&self.http.net)?;
        let size = file.size;
        let mut from = 0;
        while from < size {
            let count = CHUNK.min(size - from);
            let mut here = |sent: u64| told(from + sent);
            let feed = Feed { before: Vec::new(), file: &mut file.file, from, size: count, after: Vec::new(), told: &mut here };
            let answer = self
                .http
                .request("PUT", "/upload")
                .header("Content-Type", "application/octet-stream")
                .header("Content-Range", format!("bytes {from}-{}/{size}", from + count - 1))
                .header("X-File-Name", name)
                .header("X-File-MD5", sum.as_str())
                .wait(self.http.net.limits.digest)
                .file(feed)
                .send()?
                .good()?
                .json()?;
            match answer.int("error_code") {
                Some(0) => from += count,
                Some(code) => return Err(refusal(code)),
                None => return Err(Error::new(Kind::Protocol).detail("no error_code in the answer to the upload")),
            }
        }
        Ok(Sent { file: name.to_owned(), started: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn printing() -> Value {
        json!({
            "machine_status": {"status": 2, "sub_status": 2075, "exception_status": [], "progress": 45},
            "print_status": {"filename": "box.gcode", "uuid": "x", "current_layer": 225, "total_layer": 500, "print_duration": 3600, "remaining_time_sec": 4400, "progress": 45, "state": "printing"},
            "extruder": {"temperature": 215.0, "target": 220, "filament_detect_enable": 1, "filament_detected": 1}, "heater_bed": {"temperature": 58.5, "target": 60},
            "ztemperature_sensor": {"temperature": 33.0, "measured_max_temperature": 0}, "led": {"status": 1}, "gcode_move_inf": {"speed_mode": 1}, "external_device": {"camera": true}
        })
    }

    fn with(change: Value) -> Status {
        let mut raw = printing();
        json::merge(&mut raw, change);
        status(&raw, &Value::Null)
    }

    #[test]
    fn a_print() {
        let s = with(json!({}));
        let job = s.job.unwrap();
        assert_eq!(
            (s.state, job.name.as_str(), job.percent, job.layer, job.layers, job.elapsed, job.left),
            (State::Printing, "box", Some(45.0), Some(225), Some(500), Some(3600), Some(4400))
        );
        assert_eq!((s.light, s.speed, s.chamber.unwrap().now, s.camera), (Some(true), Some(100), Some(33.0), CameraKind::Pictures));
        assert_eq!(
            with(json!({"print_status": {"current_layer": 226}, "extruder": {"temperature": 219.5}})).nozzles[0].target,
            Some(220.0),
            "a change keeps the rest"
        );
    }

    #[test]
    fn states() {
        let step = |status: i64, step: i64, layer: i64| {
            let s = with(json!({"machine_status": {"status": status, "sub_status": step}, "print_status": {"current_layer": layer}}));
            (s.state, s.stage)
        };
        assert_eq!(step(2, 1045, 0), (State::Preparing, "Heating the nozzle".into()));
        assert_eq!(step(2, 2801, 7), (State::Printing, "Moving to the start position".into()));
        for (number, want) in [
            (2501, State::Pausing),
            (2502, State::Paused),
            (2505, State::Paused),
            (2503, State::Stopping),
            (2504, State::Stopped),
            (2401, State::Resuming),
            (2077, State::Finished),
            (1, State::Printing),
        ] {
            assert_eq!(step(2, number, 7).0, want, "{number}");
        }
        assert_eq!(step(3, 1133, 7), (State::Printing, "Changing filament".into()));
        assert_eq!(step(11, 3000, 0), (State::Busy, RECEIVING.into()));
        assert_eq!(step(99, 0, 0).0, State::Unknown);
        let idle = |word: &str| with(json!({"machine_status": {"status": 1}, "print_status": {"state": word}})).state;
        assert_eq!(
            [idle("standby"), idle("complete"), idle("cancelled"), idle("error")],
            [State::Idle, State::Finished, State::Stopped, State::Failed]
        );
    }

    #[test]
    fn problems_are_told_once() {
        let s = with(
            json!({"machine_status": {"sub_status": 2502, "exception_status": [109, 109, 0, 7]}, "extruder": {"filament_detected": 0}}),
        );
        assert_eq!(s.problems.iter().map(|p| p.code.as_str()).collect::<Vec<_>>(), ["109", "7"]);
        assert!(with(json!({"extruder": {"filament_detected": 0}})).problems.is_empty(), "only counts in a pause");
        assert_eq!(with(json!({"machine_status": {"status": 15}})).problems[0].code, "power");
        assert_eq!(
            [refusal(1000).kind, refusal(1009).kind, refusal(1021).kind, refusal(9004).kind, refusal(5).kind],
            [Kind::Secret, Kind::Busy, Kind::NotFound, Kind::Lost, Kind::Refused]
        );
    }

    proptest! {
        #[test]
        fn any_report_is_handled(part in proptest::sample::select(vec!["machine_status", "print_status", "extruder", "led", "gcode_move_inf", "external_device"]), key in proptest::sample::select(vec!["status", "sub_status", "exception_status", "state", "filename", "progress", "current_layer", "speed_mode", "temperature", "camera"]), number: f64, whole: i64, text in ".{0,12}") {
            for value in [json!(number), json!(whole), json!(text), json!([whole, text, null]), json!({"a": whole})] {
                let mut raw = printing();
                raw[part][key] = value.clone();
                let _ = status(&raw, &value).json().to_string();
                raw[part] = value;
                let _ = status(&raw, &Value::Null).json().to_string();
            }
        }
    }
}
