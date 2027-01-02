//! Elegoo Centauri Carbon (the first one). It speaks the maker's open protocol SDCP: JSON over a WebSocket, files over HTTP.

use super::{Link, LocalFile, Sent, Uploader, plain_letter, safe_name, split_name, wrong_sort};
use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::find::udp;
use crate::json::{self, Look};
use crate::model::{Action, CameraKind, Can, Filled, Heat, Info, Job, Options, Slot, State, Status, Target};
use crate::net::http::{Feed, Http, Login};
use crate::net::url::Place;
use crate::net::ws::{Message, Ws};
use crate::net::{Net, hex_id};
use serde_json::{Value, json};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const WS: u16 = 3030;
const CAMERA: u16 = 3031;
const MESSAGE_MAX: usize = 4 << 20;
/// Files are sent in pieces of this size.
const CHUNK: u64 = 1 << 20;

const STATUS: i64 = 0;
const FACTS: i64 = 1;
const START: i64 = 128;
const PAUSE: i64 = 129;
const STOP: i64 = 130;
const RESUME: i64 = 131;
const BOXES: i64 = 324;
const VIDEO: i64 = 386;
const SETTINGS: i64 = 403;

pub struct ElegooCc {
    net: Net,
    host: String,
    ws: Ws,
    /// The number of its main board belongs into every message.
    board: String,
    raw: Value,
    boxes: Value,
    info: Info,
    status: Status,
    beat: Instant,
    reported: Instant,
    asked: Instant,
    boxes_asked: Instant,
    /// Doors for files: the usual one, and the one in the maker's document.
    files: [u16; 2],
    camera_port: Option<u16>,
}

impl ElegooCc {
    pub fn open(target: &Target, net: &Net) -> Result<Self> {
        let host = target.address.host.clone();
        let mut board = target.login.serial.trim().to_owned();
        if board.is_empty() {
            let found = udp::ask(net, &host, target.port("discovery", 3000), b"M99999", Duration::from_millis(1500));
            board = found.and_then(|bytes| json::parse(&bytes).ok()).and_then(|v| v.text("Data.MainboardID")).unwrap_or_default();
        }
        let port = target.port("ws", WS);
        let place = Place { tls: false, host: host.clone(), port: Some(port), path: String::new() };
        let ws = Ws::open(&Http::new(net.clone(), place, Login::None), "/websocket", None, MESSAGE_MAX)?;
        let now = Instant::now();
        let mut out = Self {
            net: net.clone(),
            info: Info { web: format!("http://{}", crate::net::url::host_text(&host)), ..Info::default() },
            host,
            ws,
            board,
            raw: json!({}),
            boxes: Value::Null,
            status: Status::default(),
            beat: now,
            reported: now,
            asked: now,
            boxes_asked: now,
            files: [target.port("http", 80), port],
            camera_port: target.ports.get("camera").copied(),
        };
        out.send(FACTS, json!({}))?;
        out.send(STATUS, json!({}))?;
        let end = Instant::now() + net.limits.reply;
        while !out.raw.has("CurrentStatus") {
            if Instant::now() > end {
                return Err(Error::new(Kind::WrongPrinter)
                    .say("The device at this address does not report like an Elegoo Centauri Carbon.")
                    .hint("Check the address and the kind of printer."));
            }
            out.hear(Duration::from_millis(250))?;
        }
        out.send(BOXES, json!({}))?;
        Ok(out)
    }

    /// Sends one order and returns its number.
    fn send(&mut self, command: i64, data: Value) -> Result<String> {
        let number = hex_id::<8>();
        let time = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis() as u64);
        let message = json!({
            "Id": hex_id::<16>(),
            "Data": {"Cmd": command, "Data": data, "RequestID": number, "MainboardID": self.board, "TimeStamp": time, "From": 1},
            "Topic": format!("sdcp/request/{}", self.board),
        });
        self.ws.send_text(&message.to_string())?;
        Ok(number)
    }

    /// Takes in one message; returns it if it answers an order.
    fn hear(&mut self, wait: Duration) -> Result<Option<Value>> {
        if self.beat.elapsed() > Duration::from_secs(10) {
            self.beat = Instant::now();
            self.ws.send_text("ping")?;
        }
        let Some(Message::Text(text)) = self.ws.next(wait)? else { return Ok(None) };
        // "pong" only shows that it is there
        let Ok(value) = json::parse(text.as_bytes()) else { return Ok(None) };
        if self.board.is_empty()
            && let Some(board) = value.text("MainboardID").or_else(|| value.text("Data.MainboardID"))
        {
            self.board = board;
        }
        if value.at("Status").is_object() {
            self.reported = Instant::now();
            json::merge(&mut self.raw, value.at("Status").clone());
            self.status = status(&self.raw, &self.boxes);
        } else if value.at("Attributes").is_object() {
            let facts = value.at("Attributes");
            self.info.model = facts.text("MachineName").unwrap_or_else(|| "Centauri Carbon".into());
            self.info.name = facts.text("Name").unwrap_or_else(|| self.info.model.clone());
            self.info.firmware = facts.text("FirmwareVersion").unwrap_or_default();
            self.info.serial = facts.text("MainboardID").unwrap_or_else(|| self.board.clone());
        } else if value.at("Data").has("RequestID") {
            let answer = value.at("Data");
            if answer.int("Cmd") == Some(BOXES) && answer.int("Data.Ack") == Some(0) {
                self.boxes = answer.at("Data").clone();
                self.status = status(&self.raw, &self.boxes);
            }
            return Ok(Some(answer.clone()));
        }
        Ok(None)
    }

    fn ask(&mut self, command: i64, data: Value) -> Result<Value> {
        let number = self.send(command, data)?;
        let end = Instant::now() + self.net.limits.reply;
        while Instant::now() < end {
            if let Some(answer) = self.hear(Duration::from_millis(250))?
                && answer.raw("RequestID") == Some(number.as_str())
            {
                return Ok(answer.at("Data").clone());
            }
        }
        Err(Error::new(Kind::Timeout).detail(format!("no answer to command {command}")))
    }

    fn order(&mut self, command: i64, data: Value) -> Result<()> {
        match self.ask(command, data)?.int("Ack") {
            Some(0) | None => Ok(()),
            Some(code) => Err(refusal(code)),
        }
    }

    fn until(&mut self, wait: Duration, done: impl Fn(&Self) -> bool) -> Result<bool> {
        let end = Instant::now() + wait;
        while !done(self) {
            if Instant::now() > end {
                return Ok(false);
            }
            self.step()?;
        }
        Ok(true)
    }

    fn start(&mut self, file: &str, options: &Options) -> Result<()> {
        let map = slot_map(options, &self.status.slots)?;
        // it looks through a fresh file first and takes no orders meanwhile
        self.until(Duration::from_secs(90), |s| !matches!(machine(&s.raw), Some(2 | 8)))?;
        let path = if file.starts_with('/') { file.to_owned() } else { format!("/local/{file}") };
        let other_side = options.plate_type.as_deref().is_some_and(|p| p.eq_ignore_ascii_case("b"));
        self.order(
            START,
            json!({
                "Filename": path,
                "StartLayer": 0,
                "Calibration_switch": i32::from(options.level_bed.unwrap_or(true)),
                "PrintPlatformType": i32::from(other_side),
                "Tlp_Switch": i32::from(options.timelapse == Some(true)),
                "slot_map": map,
            }),
        )?;
        if self.until(Duration::from_secs(30), |s| s.status.state.has_job())? {
            return Ok(());
        }
        Err(Error::new(Kind::Timeout)
            .say("The printer did not confirm the start.")
            .hint("Look at the screen of the printer before you try again."))
    }
}

/// What the printer means by the number in its answer.
fn refusal(code: i64) -> Error {
    let error = match code {
        1 => Error::new(Kind::Busy),
        2 => Error::new(Kind::NotFound),
        3 => Error::new(Kind::Lost).say("The file did not arrive whole.").hint("Send it again."),
        4 => Error::new(Kind::Storage)
            .say("The printer cannot read the file.")
            .hint("Send it again. If that does not help, restart the printer."),
        5..=7 => wrong_sort("The file does not fit this printer."),
        _ => Error::new(Kind::Refused),
    };
    error.detail(format!("answer {code}"))
}

/// What the whole machine is doing. A transfer of a file (2) goes on beside the rest, so it only counts when it is alone.
fn machine(raw: &Value) -> Option<i64> {
    let all: Vec<i64> = match raw.at("CurrentStatus") {
        Value::Array(list) => list.iter().filter_map(json::integer).collect(),
        one => json::integer(one).into_iter().collect(),
    };
    all.iter().copied().find(|s| *s != 2).or_else(|| all.first().copied())
}

/// The status in common words.
fn status(raw: &Value, boxes: &Value) -> Status {
    let mut out = Status::default();
    let print = raw.at("PrintInfo");
    let step = print.int("Status").unwrap_or(0);
    let (state, stage) = match (machine(raw), step) {
        (Some(0 | 1), 9) => (State::Finished, ""),
        (Some(0 | 1), 8) => (State::Stopped, ""),
        (Some(0 | 1), 14) => (State::Failed, ""),
        (Some(0), _) => (State::Idle, ""),
        (Some(1), 1 | 21) => (State::Preparing, "Moving to the start position"),
        (Some(1), 5) => (State::Pausing, ""),
        (Some(1), 6) => (State::Paused, ""),
        (Some(1), 7) => (State::Stopping, ""),
        (Some(1), 10) => (State::Preparing, "Checking the file"),
        (Some(1), 11) => (State::Preparing, "Checking itself"),
        (Some(1), 12) => (State::Resuming, ""),
        (Some(1), 15 | 19) => (State::Preparing, "Leveling the bed"),
        (Some(1), 16 | 20) => (State::Preparing, "Heating"),
        (Some(1), 17 | 22) => (State::Preparing, "Checking vibrations"),
        (Some(1), 18) => (State::Preparing, ""),
        (Some(1), 23) => (State::Printing, "Loading filament"),
        (Some(1), 24) => (State::Printing, "Unloading filament"),
        (Some(1), 25 | 26) => (State::Paused, "Paused: the filament could not be unloaded"),
        (Some(1), _) => (State::Printing, ""),
        (Some(2), _) => (State::Busy, "Receiving a file"),
        (Some(3 | 4), _) => (State::Busy, "Checking itself"),
        (Some(5), _) => (State::Busy, "Leveling the bed"),
        (Some(6), _) => (State::Busy, "Checking vibrations"),
        (Some(7), _) => (State::Busy, ""),
        (Some(8), _) => (State::Busy, "Checking the file"),
        (Some(9), _) => (State::Busy, "Moving to the start position"),
        (Some(10), _) => (State::Busy, "Changing filament"),
        (Some(11), _) => (State::Busy, "Adjusting the heating"),
        _ => (State::Unknown, ""),
    };
    out.state = state;
    out.stage = stage.to_owned();
    let file = print.raw("Filename").unwrap_or_default();
    if !file.is_empty() && !matches!(state, State::Idle | State::Busy | State::Unknown) {
        let mut job = Job::of(file);
        let count = |key: &str| print.int(key).and_then(|l| u32::try_from(l).ok());
        job.percent = print.num("Progress");
        job.layer = count("CurrentLayer");
        job.layers = count("TotalLayer").filter(|l| *l > 0);
        // seconds, although the document (written for resin printers) says milliseconds
        let spent = print.num("CurrentTicks").filter(|t| *t >= 0.0);
        job.elapsed = spent.map(|t| t as u64);
        job.left = print
            .num("TotalTicks")
            .zip(spent)
            .filter(|(all, _)| *all > 0.0 && state.has_job())
            .map(|(all, spent)| (all - spent).max(0.0) as u64);
        out.job = Some(job);
    }
    out.nozzles = Heat::new(raw.num("TempOfNozzle"), raw.num("TempTargetNozzle"), None).known().into_iter().collect();
    out.bed = Heat::new(raw.num("TempOfHotbed"), raw.num("TempTargetHotbed"), None).known();
    out.chamber = Heat::new(raw.num("TempOfBox"), None, None).known();
    out.speed = print.int("PrintSpeedPct").and_then(|s| u16::try_from(s).ok()).filter(|s| *s > 0);
    out.camera = CameraKind::Pictures;
    out.slots = canvas_slots(boxes);
    out.can = vec![
        Can::Upload,
        Can::Start,
        Can::Pause,
        Can::Stop,
        Can::Nozzle,
        Can::Bed,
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

/// The slots of the filament boxes. The second Centauri Carbon describes them in the same way.
pub(super) fn canvas_slots(boxes: &Value) -> Vec<Slot> {
    let now = (boxes.int("active_canvas_id"), boxes.int("active_tray_id"));
    let units: Vec<&Value> = boxes.list("canvas_list").iter().filter(|u| u.flag("connected") != Some(false)).take(16).collect();
    let mut out = Vec::new();
    for unit in &units {
        let Some(id) = unit.int("canvas_id").filter(|id| (0..26).contains(id)) else { continue };
        let letter = char::from(b'A' + id as u8);
        for tray in unit.list("tray_list").iter().take(16) {
            let Some(place) = tray.int("tray_id").filter(|t| (0..100).contains(t)) else { continue };
            let filled = match tray.int("status") {
                Some(0) => Filled::Empty,
                Some(1 | 2) => Filled::Loaded,
                _ => Filled::Unknown,
            };
            let mut slot = Slot {
                id: format!("{id}-{place}"),
                label: format!("{letter}{}", place + 1),
                unit: if units.len() > 1 { format!("Canvas {letter}") } else { "Canvas".into() },
                filled,
                active: tray.int("status") == Some(2) || now == (Some(id), Some(place)),
                ..Slot::default()
            };
            if filled != Filled::Empty {
                let degrees = |key: &str| tray.int(key).and_then(|t| u16::try_from(t).ok()).filter(|t| *t > 0);
                slot.material = tray.text("filament_type").unwrap_or_default();
                slot.name = tray.text("filament_name").unwrap_or_default();
                slot.brand = tray.text("brand").unwrap_or_default();
                slot.colors = tray.raw("filament_color").and_then(json::color).into_iter().collect();
                slot.temps = degrees("min_nozzle_temp").zip(degrees("max_nozzle_temp"));
            }
            out.push(slot);
        }
    }
    out
}

/// Which filament of the file comes from which slot. The printer takes a wrong slot without a word and prints from the
/// first one, so it has to be checked here.
pub(super) fn slot_map(options: &Options, slots: &[Slot]) -> Result<Value> {
    let mut out = Vec::new();
    for (tool, filament) in options.filaments.iter().enumerate() {
        let Some(id) = filament.slot.as_deref() else { continue };
        let known = slots.iter().any(|s| s.id == id);
        let place = id.split_once('-').and_then(|(unit, tray)| Some((unit.parse::<u8>().ok()?, tray.parse::<u8>().ok()?)));
        let Some((unit, tray)) = place.filter(|_| known) else {
            return Err(Error::new(Kind::Argument).detail(format!("no such slot: {}", json::clean_to(id, 20))));
        };
        out.push(json!({"t": tool, "canvas_id": unit, "tray_id": tray}));
    }
    Ok(Value::Array(out))
}

impl Link for ElegooCc {
    fn info(&self) -> &Info {
        &self.info
    }

    fn status(&self) -> &Status {
        &self.status
    }

    fn step(&mut self) -> Result<Duration> {
        self.hear(Duration::from_millis(250))?;
        if self.ws.heard.elapsed() > self.net.limits.silence * 2 {
            return Err(Error::new(Kind::Lost).detail("no sign of life"));
        }
        // it reports changes, but not all of them
        let pause = if self.status.state.is_free() { self.net.limits.poll * 4 } else { self.net.limits.poll };
        if self.reported.elapsed() > pause && self.asked.elapsed() > pause {
            self.asked = Instant::now();
            self.send(STATUS, json!({}))?;
        }
        if self.boxes_asked.elapsed() > Duration::from_secs(30) {
            self.boxes_asked = Instant::now();
            self.send(BOXES, json!({}))?;
        }
        Ok(Duration::ZERO)
    }

    fn act(&mut self, action: &Action) -> Result<()> {
        match action {
            Action::Pause => self.order(PAUSE, json!({})),
            Action::Resume => self.order(RESUME, json!({})),
            Action::Stop => self.order(STOP, json!({})),
            Action::Start { file, options, .. } => self.start(file, options),
            Action::Nozzle { degrees, .. } => self.order(SETTINGS, json!({"TempTargetNozzle": degrees.round() as i64})),
            Action::Bed { degrees } => self.order(SETTINGS, json!({"TempTargetHotbed": degrees.round() as i64})),
            Action::Speed { percent } => self.order(SETTINGS, json!({"PrintSpeedPct": percent})),
            Action::Refresh => {
                self.send(FACTS, json!({}))?;
                self.send(BOXES, json!({}))?;
                self.send(STATUS, json!({})).map(drop)
            }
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
        Ok(Box::new(Sender { net, host: self.host.clone(), ports: self.files }))
    }

    fn camera(&mut self, net: Net) -> Result<Camera> {
        let answer = self.ask(VIDEO, json!({"Enable": 1}))?;
        match answer.int("Ack") {
            Some(0) | None => {}
            Some(1) => {
                return Err(Error::new(Kind::Busy)
                    .say("Too many programs are watching the camera.")
                    .hint("Close one of them and try again."));
            }
            Some(_) => return Err(super::no_camera()),
        }
        // the address is sent without http:// and may name an old number, so only its door and its page count
        let url = answer.raw("VideoUrl").unwrap_or_default();
        let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
        let port = Place::parse(rest).ok().and_then(|p| p.port).unwrap_or(CAMERA);
        let path = rest.find('/').map(|cut| &rest[cut..]).filter(|p| p.bytes().all(|b| b.is_ascii_graphic())).unwrap_or("/video");
        let place = Place { tls: false, host: self.host.clone(), port: Some(self.camera_port.unwrap_or(port)), path: String::new() };
        Ok(Camera::Stream { http: Http::new(net, place, Login::None), path: path.to_owned() })
    }

    fn close(self: Box<Self>) {
        self.ws.close();
    }
}

struct Sender {
    net: Net,
    host: String,
    ports: [u16; 2],
}

impl Uploader for Sender {
    fn name(&self, wanted: &str) -> String {
        safe_name(wanted, plain_letter, 100)
    }

    fn send(&mut self, file: &mut LocalFile, name: &str, _: Option<&Options>, told: &mut dyn FnMut(u64)) -> Result<Sent> {
        if split_name(name).1 != ".gcode" {
            return Err(wrong_sort("The Centauri Carbon needs a .gcode file."));
        }
        let sum = file.md5(&self.net)?;
        let (size, id) = (file.size, hex_id::<16>());
        let total = size.to_string();
        let [first, second] = self.ports;
        let (mut port, mut from) = (first, 0);
        while from < size {
            let count = CHUNK.min(size - from);
            let offset = from.to_string();
            let fields = [
                ("Check", "1"),
                ("S-File-MD5", sum.as_str()),
                ("Offset", offset.as_str()),
                ("Uuid", id.as_str()),
                ("TotalSize", total.as_str()),
            ];
            let mut here = |sent: u64| told(from + sent);
            let feed = Feed { before: Vec::new(), file: &mut file.file, from, size: count, after: Vec::new(), told: &mut here };
            let place = Place { tls: false, host: self.host.clone(), port: Some(port), path: String::new() };
            let http = Http::new(self.net.clone(), place, Login::None);
            let reply = http.post("/uploadFile/upload").wait(self.net.limits.digest).multipart(&fields, "File", name, feed).send();
            match reply.and_then(|r| r.good()?.json()) {
                Ok(answer) if answer.text("code").as_deref() == Some("000000") => from += count,
                // the document does not say what its numbers mean
                Ok(answer) => {
                    return Err(Error::new(Kind::Refused)
                        .say("The printer did not take the file.")
                        .hint("Check that there is room on it, then send the file again.")
                        .detail(format!(
                            "upload answer {}",
                            answer.text("messages.0.message").or_else(|| answer.text("code")).unwrap_or_default()
                        )));
                }
                // some versions take files at the other door
                Err(e) if from == 0 && port != second && matches!(e.kind, Kind::Unreachable | Kind::NotFound) => port = second,
                Err(e) => return Err(e),
            }
        }
        Ok(Sent { file: name.to_owned(), started: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Filament;
    use proptest::prelude::*;

    fn printing() -> Value {
        json!({
            "CurrentStatus": [1], "TempOfNozzle": 219.8, "TempTargetNozzle": 220, "TempOfHotbed": 60.1, "TempTargetHotbed": 60, "TempOfBox": 31.5, "TempTargetBox": 0,
            "PrintInfo": {"Status": 13, "CurrentLayer": 12, "TotalLayer": 100, "CurrentTicks": 600.4, "TotalTicks": 3600, "Filename": "/local/box.gcode", "Progress": 17, "PrintSpeedPct": 100}
        })
    }

    fn boxes() -> Value {
        json!({"Ack": 0, "active_canvas_id": 0, "active_tray_id": 1, "canvas_list": [{"canvas_id": 0, "connected": 1, "tray_list": [
            {"tray_id": 0, "brand": "ELEGOO", "filament_type": "PLA", "filament_name": "PLA Basic", "filament_color": "#2850DF", "min_nozzle_temp": 190, "max_nozzle_temp": 230, "status": 1},
            {"tray_id": 1, "filament_type": "PETG", "filament_color": "#FFFFFF", "status": 2},
            {"tray_id": 2, "filament_type": "PLA", "filament_color": "#000000", "status": 0}
        ]}, {"canvas_id": 1, "connected": 0, "tray_list": [{"tray_id": 0, "status": 1}]}]})
    }

    #[test]
    fn a_print() {
        let s = status(&printing(), &boxes());
        let job = s.job.unwrap();
        assert_eq!(
            (s.state, job.name.as_str(), job.percent, job.layer, job.layers),
            (State::Printing, "box", Some(17.0), Some(12), Some(100))
        );
        assert_eq!((job.elapsed, job.left, s.speed), (Some(600), Some(2999), Some(100)));
        assert_eq!((s.nozzles[0].target, s.bed.unwrap().now, s.chamber.unwrap().target), (Some(220.0), Some(60.1), None));
        assert!(s.can.contains(&Can::PickSlots));
    }

    #[test]
    fn states() {
        let state = |machine: Value, step: i64| {
            let mut raw = printing();
            raw["CurrentStatus"] = machine;
            raw["PrintInfo"]["Status"] = json!(step);
            let s = status(&raw, &Value::Null);
            (s.state, s.stage)
        };
        assert_eq!(state(json!([2, 1]), 13).0, State::Printing, "a transfer beside a print");
        assert_eq!(state(json!([2]), 0), (State::Busy, "Receiving a file".into()));
        assert_eq!(state(json!(8), 0), (State::Busy, "Checking the file".into()));
        assert_eq!(state(json!([1]), 15), (State::Preparing, "Leveling the bed".into()));
        for (step, want) in [
            (5, State::Pausing),
            (6, State::Paused),
            (7, State::Stopping),
            (8, State::Stopped),
            (9, State::Finished),
            (12, State::Resuming),
            (14, State::Failed),
            (99, State::Printing),
        ] {
            assert_eq!(state(json!([1]), step).0, want, "{step}");
        }
        assert_eq!(state(json!([0]), 0).0, State::Idle);
        assert_eq!(state(json!([0]), 9).0, State::Finished);
        assert_eq!(state(json!([]), 0).0, State::Unknown);
        assert_eq!(state(json!("x"), 0).0, State::Unknown);
    }

    #[test]
    fn slots_and_their_order() {
        let slots = canvas_slots(&boxes());
        assert_eq!(
            slots.iter().map(|s| (s.id.as_str(), s.label.as_str(), s.filled, s.active)).collect::<Vec<_>>(),
            [("0-0", "A1", Filled::Loaded, false), ("0-1", "A2", Filled::Loaded, true), ("0-2", "A3", Filled::Empty, false),]
        );
        assert_eq!((slots[0].temps, slots[0].colors[0].as_str(), slots[2].material.as_str()), (Some((190, 230)), "#2850DF", ""));
        let pick = |id: Option<&str>| Filament { slot: id.map(str::to_owned), ..Filament::default() };
        let map = |filaments| slot_map(&Options { filaments, ..Options::default() }, &slots);
        assert_eq!(
            map(vec![pick(Some("0-1")), pick(None), pick(Some("0-0"))]).unwrap(),
            json!([{"t": 0, "canvas_id": 0, "tray_id": 1}, {"t": 2, "canvas_id": 0, "tray_id": 0}])
        );
        assert_eq!(map(vec![]).unwrap(), json!([]));
        for wrong in ["0-9", "1-0", "x", ""] {
            assert_eq!(map(vec![pick(Some(wrong))]).unwrap_err().kind, Kind::Argument, "{wrong}");
        }
    }

    #[test]
    fn answers() {
        assert_eq!(
            [refusal(1).kind, refusal(2).kind, refusal(4).kind, refusal(6).kind, refusal(77).kind],
            [Kind::Busy, Kind::NotFound, Kind::Storage, Kind::File, Kind::Refused]
        );
    }

    proptest! {
        #[test]
        fn any_report_is_handled(key in proptest::sample::select(vec!["CurrentStatus", "PrintInfo", "TempOfNozzle", "canvas_list", "active_tray_id"]), number: f64, whole: i64, text in ".{0,12}") {
            for value in [json!(number), json!(whole), json!(text), json!([whole, text]), json!({"Status": whole, "Filename": text, "CurrentTicks": number, "TotalTicks": whole}), json!([{"canvas_id": whole, "tray_list": [{"tray_id": number, "status": text}]}])] {
                let mut raw = printing();
                raw[key] = value.clone();
                let mut more = boxes();
                more[key] = value;
                let _ = status(&raw, &more).json().to_string();
            }
        }
    }
}
