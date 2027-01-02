//! Creality printers with the maker's own software: a K1C as it was for years, a K2 Plus with a CFS, and the newest
//! software with everything encrypted.

use super::http::{self, Line, Reply};
use super::tls::{Encryption, Identity};
use super::{Bench, Doing, LAYERS, Machine, Ports, Standin};
use crate::model::Family;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::io;
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tungstenite::handshake::server::{Request, Response};
use tungstenite::{Message, WebSocket};

#[derive(Clone, Copy, PartialEq)]
enum Sort {
    K1c,
    K2,
    New,
    /// with a CFS and a CFS 2 that dries
    Two,
    /// A real K2 Plus with one CFS and the software 1.1.8.2, as it was heard on 2027-01-01: the same questions, answers and
    /// silences, with the names, numbers and files of somebody else.
    Real,
}

/// What can be moved and blown by hand.
#[derive(Clone)]
struct Hands {
    at: [f64; 3],
    /// Where it was when the last step began, and when that was.
    from: ([f64; 3], Option<Instant>),
    /// Part, case and side, in percent.
    fans: [i64; 3],
    elapse: bool,
    homed: [bool; 3],
}

/// What the web server and the WebSocket of one printer share.
#[derive(Clone)]
struct Printer {
    sort: Sort,
    /// When the files came in; it takes a moment until they are in the list.
    fresh: Arc<Mutex<BTreeMap<String, Instant>>>,
    /// The choice of slots that came before the order to print.
    colors: Arc<Mutex<Value>>,
    hands: Arc<Mutex<Hands>>,
}

const TOKEN: &str = "video-token-1";

impl Printer {
    fn new(sort: Sort) -> Self {
        let hands = Hands { at: [225.0, 345.0, 173.0], from: ([0.0; 3], None), fans: [0; 3], elapse: true, homed: [true; 3] };
        Self { sort, fresh: Arc::default(), colors: Arc::default(), hands: Arc::new(Mutex::new(hands)) }
    }

    fn folder(&self) -> &'static str {
        if self.sort == Sort::K1c { "/usr/data/printer_data/gcodes" } else { "/mnt/UDISK/printer_data/gcodes" }
    }

    fn model(&self) -> &'static str {
        match self.sort {
            Sort::K1c => "K1C",
            Sort::K2 | Sort::Two | Sort::Real => "F008",
            Sort::New => "F021",
        }
    }
}

pub fn start(name: &str, mut ports: Ports) -> io::Result<Standin> {
    let (name, sort) = match name {
        "creality-k1c" => ("creality-k1c", Sort::K1c),
        "creality-k2" => ("creality-k2", Sort::K2),
        "creality-two" => ("creality-two", Sort::Two),
        "creality-real" => ("creality-real", Sort::Real),
        _ => ("creality-new", Sort::New),
    };
    let bench = Bench::new();
    let printer = Printer::new(sort);
    if sort == Sort::New {
        let encryption = Encryption::new(Identity::new("My Private CA")?, false)?;
        let (secure, one) = (encryption.clone(), printer.clone());
        let wss = bench.tcp(ports.next(), move |socket, bench| {
            socket.set_read_timeout(Some(Duration::from_millis(15)))?;
            talk(secure.accept_slow(socket)?, bench, &one)
        })?;
        let (secure, one) = (encryption.clone(), printer);
        let https = bench.tcp(ports.next(), move |socket, bench| web(&mut secure.accept(socket)?, bench, &one, wss))?;
        // the old doors are closed
        let closed = std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        let connect = json!({"ports": {"http": closed, "https": https, "ws": closed, "wss": wss, "webrtc": https}});
        let mut standin = Standin::new(name, Family::Creality, bench, connect);
        standin.new_certificate =
            Some(Box::new(move || encryption.show(Identity::new("My Private CA").expect("a certificate")).expect("settings")));
        return Ok(standin);
    }
    let one = printer.clone();
    let ws = bench.tcp(ports.next(), move |socket, bench| {
        socket.set_read_timeout(Some(Duration::from_millis(15)))?;
        talk(socket, bench, &one)
    })?;
    let one = printer.clone();
    let http = bench.tcp(ports.next(), move |mut socket, bench| web(&mut socket, bench, &one, 0))?;
    let camera = bench.tcp(ports.next(), move |mut socket, bench| match sort {
        Sort::K1c => camera(&mut socket, bench),
        _ => web(&mut socket, bench, &printer, 0),
    })?;
    let door = if sort == Sort::K1c { "mjpeg" } else { "webrtc" };
    let connect = json!({"ports": {"http": http, "https": http, "ws": ws, door: camera}});
    Ok(Standin::new(name, Family::Creality, bench, connect))
}

/// The door for video of a printer that has nothing else to do with this module.
pub(super) fn video(line: &mut dyn Line, bench: &Bench) -> io::Result<()> {
    web(line, bench, &Printer::new(Sort::K2), 0)
}

fn camera(line: &mut dyn Line, bench: &Bench) -> io::Result<()> {
    let mut right = false;
    let mut quiet = Quiet(line);
    http::serve(&mut quiet, bench, |r| {
        right = r.path == "/" && r.arg("action") == Some("stream");
        Ok(None)
    })?;
    if right { http::pictures(quiet.0, bench, "boundarydonotcross") } else { Ok(()) }
}

/// Lets the head of a request be read without giving the line away.
struct Quiet<'a>(&'a mut dyn Line);

impl io::Read for Quiet<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}

impl io::Write for Quiet<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

fn web(line: &mut dyn Line, bench: &Bench, printer: &Printer, wss: u16) -> io::Result<()> {
    http::serve(line, bench, |r| {
        let faults = bench.faults();
        if r.path == "/info" {
            let mut facts = json!({"model": printer.model(), "mac": "AABBCCDDEEFF", "version": "1.1.3.13"});
            if printer.sort == Sort::Real {
                // it offers the encrypted door and keeps the plain ones open
                facts = json!({"mac": "AABBCCDDEEFF", "model": "F008", "sn": "10000000000000", "version": "1.0.0", "videoPort": 443, "wssPort": 443});
            }
            if wss > 0 {
                facts["wssPort"] = json!(wss);
                facts["videoPort"] = json!(443);
            }
            return Ok(Some(Reply::json(200, &facts)));
        }
        if let Some(name) = r.path.strip_prefix("/downloads/pickview/") {
            let machine = bench.machine();
            let right = name == format!("{}.png", machine.file);
            return Ok(Some(match picture(&machine).filter(|_| right) {
                Some(bytes) => Reply { status: 200, headers: vec![("Content-Type".into(), "image/png".into())], body: bytes },
                None => Reply::empty(404),
            }));
        }
        if r.path == "/call/webrtc_local" && r.method == "POST" {
            if printer.sort == Sort::New && r.arg("token") != Some(TOKEN) {
                return Ok(Some(Reply::empty(401)));
            }
            // a test can put a camera behind it that really plays
            if let Ok(camera) = std::env::var("STANDIN_CAMERA") {
                let net = crate::net::Net::new("camera", crate::net::tls::Trust::in_memory(), crate::net::stop::Stop::default());
                let place = crate::net::url::Place::parse(&camera).map_err(io::Error::from)?;
                let http = crate::net::http::Http::new(net, place, crate::net::http::Login::None);
                let answer = http.post("/").bytes("text/plain", r.text()?.into_bytes()).send().map_err(io::Error::from)?;
                return Ok(Some(Reply::new(200, "text/plain", answer.text())));
            }
            let offer: Value = STANDARD.decode(r.text()?).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
            let answer = json!({"type": "answer", "sdp": format!("answer to {}", offer["sdp"].as_str().unwrap_or("?"))});
            return Ok(Some(Reply::new(200, "text/plain", STANDARD.encode(answer.to_string()))));
        }
        if let Some(name) = r.path.strip_prefix("/upload/").map(str::to_owned)
            && r.method == "POST"
        {
            if faults.full {
                // it answers before it has the whole file
                return Ok(Some(Reply::json(200, &json!({"code": 500, "message": "No space left on device"}))));
            }
            let Some(form) = r.form(bench)? else { return Ok(None) };
            let Some((field, _, file)) = form.file else { return Ok(Some(Reply::empty(400))) };
            assert_eq!(field, "file");
            super::lock(&printer.fresh).insert(name.clone(), Instant::now());
            bench.machine().files.insert(name, file);
            return Ok(Some(Reply::json(200, &json!({"code": 200, "message": "OK"}))));
        }
        Ok(Some(Reply::empty(404)))
    })
}

struct Talk<'a> {
    printer: &'a Printer,
    bench: &'a Bench,
    sent: Map<String, Value>,
    hang_up: bool,
    /// Told at that time: all slots, or one.
    later: Vec<(Instant, Option<(i64, i64)>)>,
}

/// Numbers come as texts with six digits on many models.
fn worded(number: f64) -> Value {
    json!(format!("{number:.6}"))
}

impl Talk<'_> {
    fn state(&self) -> Map<String, Value> {
        let faults = self.bench.faults();
        let mut machine = self.bench.machine();
        let folder = self.printer.folder();
        let (state, test, device) = match machine.doing {
            Doing::Idle => (0, 0, 0),
            Doing::Preparing => (1, 40, 1),
            Doing::Printing => (1, 100, 1),
            Doing::Paused => (5, 100, 1),
            Doing::Stopping => (7, 100, 1),
            Doing::Finished => (2, 100, 0),
            Doing::Stopped => (4, 100, 0),
            Doing::Failed => (3, 100, 0),
        };
        let active = machine.doing.has_job();
        let mut out = json!({
            "model": self.printer.model(),
            "hostname": "Printer-0000",
            "modelVersion": "printer hw ver:;printer sw ver:;DWIN hw ver:CR4CU220812S11;DWIN sw ver:1.3.3.46;",
            "state": state,
            "deviceState": device,
            "withSelfTest": test,
            "printFileName": if machine.file.is_empty() { String::new() } else { format!("{folder}/{}", machine.file) },
            "printProgress": machine.percent.ceil() as i64,
            "dProgress": machine.percent.ceil() as i64,
            "printLeftTime": if active { machine.left() as i64 } else { 0 },
            "printJobTime": machine.spent() as i64,
            "layer": if active { machine.layer() } else { 0 },
            "TotalLayer": if active && test == 100 { LAYERS } else { 0 },
            "nozzleTemp": worded(machine.nozzle.0),
            "targetNozzleTemp": machine.nozzle.1 as i64,
            "maxNozzleTemp": 300,
            "bedTemp0": worded(machine.bed.0),
            "targetBedTemp0": machine.bed.1 as i64,
            "maxBedTemp": 100,
            "boxTemp": 26,
            "maxBoxTemp": 60,
            "targetBoxTemp": 0,
            "curFeedratePct": machine.speed,
            "lightSw": i32::from(machine.light),
            "feedState": machine.feeding.as_ref().map_or(0, |(load, ..)| if *load { 102 } else { 112 }),
            // stays at 1 for no reason on some K1C
            "materialStatus": 1,
            "materialDetector1": 0,
            "err": {"errcode": machine.error, "key": 0, "value": ""},
            "video": 1,
            "videoElapse": 1,
        });
        match self.printer.sort {
            Sort::K1c => {
                if !faults.touchy_boxes {
                    out["cfsConnect"] = json!(0);
                }
            }
            Sort::K2 | Sort::New | Sort::Two | Sort::Real => {
                out["cfsConnect"] = json!(1);
                out["webrtcSupport"] = json!(1);
                out["deviceSn"] = json!("10000000000000");
                let coded = matches!(self.printer.sort, Sort::New | Sort::Real);
                let mut features = if coded { vec!["videoInfo.videoEncryption"] } else { Vec::new() };
                features.push("printSettings.filamentRemaining");
                if faults.pictures {
                    features.push("printInfo.objectExclusionInfoFromImage");
                }
                out["features"] = json!(features);
                if self.printer.sort == Sort::Real {
                    self.hands(&mut out, machine.homing, machine.shoved.take());
                }
            }
        }
        match out {
            Value::Object(map) => map,
            _ => Map::new(),
        }
    }

    /// What only the recorded printer tells in this form.
    fn hands(&self, out: &mut Value, homing: Option<Instant>, shoved: Option<f64>) {
        let mut hands = super::lock(&self.printer.hands);
        if let Some(z) = shoved {
            hands.from = (hands.at, Some(Instant::now()));
            hands.at[2] = z;
        }
        // as a real K2 Plus tells it: a moment of zeros, then the places on the way, and after 0.7 s where it is
        let [x, y, z] = match hands.from {
            (from, Some(since)) => match since.elapsed().as_secs_f64() / 0.7 {
                part if part < 0.3 => from,
                part if part < 0.45 => [0.0; 3],
                part => [0, 1, 2].map(|i| from[i] + (hands.at[i] - from[i]) * part.min(1.0)),
            },
            _ => hands.at,
        };
        let [part, case, side] = hands.fans;
        let homed = hands.homed;
        let more = json!({
            "hostname": "K2Plus-0000", "modelVersion": "printer hw ver:;printer sw ver:;DWIN hw ver:CR0CN240110C10;DWIN sw ver:1.1.8.2;",
            "maxBedTemp": 120, "maxBoxTemp": 60, "maxNozzleTemp": 350, "boxTemp": 22, "materialStatus": 0, "materialDetector1": 1,
            "accelerationLimits": 5000, "accelToDecelLimits": 5000, "velocityLimits": 800, "cornerVelocityLimits": 8, "curFlowratePct": 100,
            "pressureAdvance": "0.040000", "smoothTime": "0.040000", "autohome": format!("X:{} Y:{} Z:{}", i32::from(homed[0]), i32::from(homed[1]), i32::from(homed[2])), "curPosition": format!("X:{x:.2} Y:{y:.2} Z:{z:.2}"),
            "curZOffset": "0.000", "fan": i32::from(part > 0), "fanCase": i32::from(case > 0), "fanAuxiliary": i32::from(side > 0),
            "modelFanPct": part, "caseFanPct": case, "auxiliaryFanPct": side,
            "videoElapse": i32::from(hands.elapse), "videoElapseFrame": 15, "videoElapseInterval": 4, "video1": 0,
            "aiSw": 1, "aiDetection": 1, "aiFirstFloor": 0, "aiPausePrint": 1, "speedMode": 0, "powerLoss": 1, "connectionCount": 1,
        });
        crate::json::merge(out, more);
        if homing.is_some_and(|t| t.elapsed() < Duration::from_millis(600)) {
            out["deviceState"] = json!(7);
        }
    }

    /// One order of the hands. True if it was one.
    fn by_hand(&self, machine: &mut Machine, key: &str, value: &Value) -> bool {
        let mut hands = super::lock(&self.printer.hands);
        if let Some(z) = machine.shoved.take() {
            hands.at[2] = z;
        }
        match (key, value.as_str()) {
            ("videoElapse", _) => hands.elapse = value == 1,
            ("gcodeCmd", Some(line)) => {
                let (fan, power) = line.strip_prefix("M106 P").and_then(|l| l.split_once(" S")).expect("only fans are driven by lines");
                hands.fans[fan.parse::<usize>().expect("a fan")] = (power.parse::<f64>().expect("a power") / 2.55).round() as i64;
            }
            ("autohome", Some(axes)) => {
                assert!(matches!(axes, "X Y" | "Z"), "the maker's page asks for nothing else: {axes}");
                machine.homing = Some(Instant::now());
                if axes == "Z" {
                    (hands.at[2], hands.homed[2]) = (5.0, true);
                } else {
                    (hands.at[0], hands.at[1]) = (342.5, 3.8);
                    (hands.homed[0], hands.homed[1]) = (true, true);
                }
            }
            ("setPosition", Some(line)) => {
                let (way, pace) = line.split_once(" F").expect("a pace");
                let axis = "XYZ".find(&way[..1]).expect("an axis");
                assert_eq!(pace, if axis == 2 { "600" } else { "3000" });
                hands.from = (hands.at, Some(Instant::now()));
                hands.at[axis] += way[1..].parse::<f64>().expect("millimeters");
            }
            _ => return false,
        }
        true
    }

    /// What hangs in the boxes, with what was written into the slots by hand.
    fn boxes(&self) -> Value {
        let mut out = self.hung();
        let forgets = std::env::var("STANDIN_FORGETS").ok().and_then(|s| s.parse().ok()).map(Duration::from_secs);
        let (written, loaded) = {
            let mut machine = self.bench.machine();
            if forgets.zip(machine.wrote).is_some_and(|(after, at)| at.elapsed() > after) {
                (machine.written, machine.wrote) = (BTreeMap::new(), None);
            }
            (machine.written.clone(), machine.loaded.clone())
        };
        let info = &mut out["boxsInfo"];
        for unit in info["materialBoxs"].as_array_mut().expect("boxes") {
            let number = unit["id"].as_i64().unwrap_or(-1);
            for place in unit["materials"].as_array_mut().expect("places") {
                // the older ones always have their first slot loaded
                if self.printer.sort == Sort::Real {
                    place["selected"] = json!(i32::from(loaded.as_deref() == Some(&format!("{number}-{}", place["id"]))));
                }
                let Some(new) = written.get(&(number, place["id"].as_i64().unwrap_or(-1))) else { continue };
                crate::json::merge(place, new.clone());
            }
        }
        if !written.is_empty() && self.printer.sort == Sort::Real {
            info["same_material"] = same_material(info);
        }
        out
    }

    /// Writes one slot as the maker's page does it. A real K2 Plus tells all slots after 0.1 to 0.2 s, then this one alone, and after 0.7 to
    /// 0.8 s all of them once more.
    fn write_slot(&mut self, value: &Value) {
        let text = |key: &str| value[key].as_str().unwrap_or_else(|| panic!("{key} is a text")).to_owned();
        let number = |key: &str| value[key].as_f64().unwrap_or_else(|| panic!("{key} is a number"));
        let place = (value["boxId"].as_i64().expect("a box"), value["id"].as_i64().expect("a place"));
        let color = text("color");
        assert!(color.is_empty() || color.len() == 8 && color.starts_with("#0"), "the color has a 0 before it: {color}");
        let color = match color.get(2..) {
            Some(rgb) if self.bench.faults().few_colors && !rgb.is_empty() => {
                format!("#0{}", rgb.chars().enumerate().map(|(i, c)| if i % 2 == 1 { '0' } else { c }).collect::<String>())
            }
            _ => color,
        };
        let new = json!({"rfid": text("rfid"), "type": text("type"), "vendor": text("vendor"), "name": text("name"), "color": color,
            "minTemp": number("minTemp").round() as i64, "maxTemp": number("maxTemp").round() as i64, "pressure": number("pressure"), "editStatus": 1, "state": 1, "percent": 100});
        {
            let mut machine = self.bench.machine();
            machine.written.insert(place, new);
            machine.wrote = Some(Instant::now());
        }
        let after = |ms: u64| Instant::now() + Duration::from_millis(ms);
        self.later = vec![(after(120), None), (after(135), Some(place)), (after(700), None)];
    }

    /// What it says by itself some time after an order.
    fn due(&mut self) -> Vec<Value> {
        let now = Instant::now();
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.later).into_iter().partition(|(at, _)| *at <= now);
        self.later = later;
        let one = |place: Option<(i64, i64)>| match place {
            None => self.boxes(),
            Some((unit, place)) => {
                json!({"materialState": {"boxId": unit, "editStatus": 1, "materialId": place, "percent": 100, "scrap": 0, "selected": 0, "state": 1}})
            }
        };
        due.into_iter().map(|(_, place)| one(place)).collect()
    }

    fn hung(&self) -> Value {
        if self.printer.sort == Sort::Real {
            let spool = |id: i64, vendor: &str, name: &str, number: &str, color: &str, hot: i64| json!({"color": color, "editStatus": 1, "id": id, "maxTemp": hot, "minTemp": 190, "name": name, "percent": 100, "pressure": 0.04, "rfid": number, "scrap": 0, "selected": 0, "state": 1, "type": "PLA", "vendor": vendor});
            let matte = |id: i64, color: &str| spool(id, "Polymaker", "Panchroma PLA Matte", "P1003", color, 230);
            let same = |number: &str, color: &str, id: i64| json!([number, color, [{"boxId": 1, "materialId": id}], "PLA"]);
            return json!({"boxsInfo": {"colorMatch": [{"boxId": 1, "id": "T1A", "materialId": 0}], "enable": 1, "materialBoxs": [
                {"id": 0, "materials": [{"color": "", "editStatus": 2, "id": 0, "maxTemp": 0, "minTemp": 0, "name": "", "percent": 100, "rfid": "", "selected": 0, "state": 1, "type": "", "vendor": ""}], "state": 0, "type": 1},
                {"ac": 0, "humidity": 37.0, "id": 1, "materialBoxName": "MF003", "materials": [matte(0, "#07a92ac"), matte(1, "#0ffffff"), matte(2, "#0ff1e1e"), spool(3, "Generic", "Generic PLA", "00001", "#03ddf57", 240)], "sn": "10000000000000", "state": 1, "temp": 22.0, "type": 0}
            ], "same_material": [same("0P1003", "07a92ac", 0), same("0P1003", "0ffffff", 1), same("0P1003", "0ff1e1e", 2), same("000001", "03ddf57", 3)]}});
        }
        if self.printer.sort == Sort::Two {
            let spool = |id: i64, kind: &str, color: &str, rest: i64| json!({"id": id, "vendor": "Creality", "type": kind, "name": format!("Hyper {kind}"), "color": color, "percent": rest, "state": if kind.is_empty() { 0 } else { 2 }, "selected": 0});
            return json!({"boxsInfo": {"name": "MF003", "otherCfs": ["MF042"], "materialBoxs": [
                {"id": 1, "state": 1, "type": 0, "materialBoxName": "MF003", "temp": 25, "humidity": 62, "materials": [spool(0, "PLA", "#0ff0000", 80), spool(1, "PLA", "#000ff00", 4), spool(2, "PLA", "#000ff00", 100), spool(3, "", "#0ffffff", 0)]},
                {"id": 2, "state": 1, "type": 0, "materialBoxName": "MF042", "temp": 48, "humidity": 20, "materials": [spool(0, "PETG", "#0112233", 50), spool(1, "", "#0ffffff", 0), spool(2, "", "#0ffffff", 0), spool(3, "", "#0ffffff", 0)]},
                {"id": 3, "state": 0, "type": 0, "materials": [spool(0, "ABS", "#0112233", 50)]},
                {"id": 0, "state": 0, "type": 1, "materials": [{"id": 0, "vendor": "", "type": "", "name": "", "color": "#0ffffff", "percent": 0, "state": 0, "selected": 0}]}
            ]}});
        }
        json!({"boxsInfo": {"name": "MF003", "materialBoxs": [
            {"id": 0, "state": 0, "type": 1, "materials": [{"id": 0, "vendor": "Generic", "type": "PLA", "name": "Generic PLA", "color": "#0ffffff", "minTemp": 190, "maxTemp": 240, "percent": 100, "state": 1, "selected": 0}]},
            {"id": 1, "state": 1, "type": 0, "temp": 25, "humidity": 40, "materials": [
                {"id": 0, "vendor": "Creality", "type": "PLA", "name": "Hyper PLA", "color": "#0ff0000", "minTemp": 190, "maxTemp": 240, "percent": 80, "state": 2, "selected": 1},
                {"id": 1, "vendor": "Creality", "type": "PETG", "name": "Hyper PETG", "color": "#000ff00", "minTemp": 230, "maxTemp": 270, "percent": 50, "state": 2, "selected": 0},
                {"id": 2, "vendor": "", "type": "", "name": "", "color": "#0ffffff", "percent": 0, "state": 0, "selected": 0},
                {"id": 3, "vendor": "Generic", "type": "ABS", "name": "Generic ABS", "color": "#00000ff", "minTemp": 240, "maxTemp": 280, "percent": 100, "state": 1, "selected": 0}
            ]}
        ]}})
    }

    fn files(&self) -> Value {
        let folder = self.printer.folder();
        let machine = self.bench.machine();
        let fresh = super::lock(&self.printer.fresh);
        let listed = machine.files.iter().filter(|(name, _)| fresh.get(*name).is_none_or(|t| t.elapsed() > Duration::from_millis(300)));
        if self.printer.sort == Sort::K1c {
            let text: String = listed.map(|(name, file)| format!("{folder}:{name}:{}:0:1700000000;", file.len())).collect();
            return json!({"retGcodeFileInfo": {"totalNum": machine.files.len(), "fileInfo": text}});
        }
        let list: Vec<Value> = listed.map(|(name, file)| json!({"name": name, "path": format!("{folder}/{name}"), "file_size": file.len(), "create_time": 1_700_000_000})).collect();
        json!({"retGcodeFileInfo2": list})
    }

    fn message(&mut self, text: &str) -> Vec<Value> {
        let Ok(value) = serde_json::from_str::<Value>(text) else { return Vec::new() };
        let params = value["params"].as_object().cloned().unwrap_or_default();
        if value["method"] == "get" {
            let mut out = Vec::new();
            for key in params.keys() {
                match key.as_str() {
                    "ReqPrinterPara" => {
                        self.sent = self.state();
                        out.push(Value::Object(self.sent.clone()));
                    }
                    "boxsInfo" if self.bench.faults().touchy_boxes => self.hang_up = true,
                    "boxsInfo" => out.push(self.boxes()),
                    "boxConfig" if self.bench.faults().touchy_config => self.hang_up = true,
                    "boxConfig" if self.printer.sort == Sort::Real => out.push(json!({"boxConfig": {"autoRefill": i32::from(self.bench.machine().refill), "cAutoFeed": 1, "cAutoUpdateFilament": 0, "cSelfTest": 0}})),
                    "boxConfig" => out.push(json!({"boxConfig": {"autoRefill": i32::from(self.bench.machine().refill), "cAutoFeed": 1, "cSelfTest": 0, "ignoreColorAutoFeed": 0}})),
                    "materialBinStatus" if self.printer.sort == Sort::Real => out.push(json!({"materialBinStatus": []})),
                    "materialBinStatus" => {
                        assert!(self.printer.sort == Sort::Two, "only asked for where it can dry");
                        out.push(json!({"materialBinStatus": [{"addr": 2, "num": 1, "mode": 1, "temperature": 48, "targetTemp": 50, "leftTime": 3}, {"addr": 2, "num": 2, "mode": 0}]}));
                    }
                    "reqMaterials" if self.printer.sort != Sort::K1c => out.push(materials()),
                    "reqGcodeFile" => out.push(self.files()),
                    // the real one tells both; what older software does is not known
                    "reqHistory" if self.printer.sort == Sort::Real => out.push(json!({"historyList": [
                        {"ctime": 1_798_700_000, "dateTime": "2027-01-01 01:00:00", "filename": "/mnt/UDISK/printer_data/gcodes/first.gcode", "id": 1, "printfinish": 1, "size": 500, "starttime": 1_798_700_000, "startway": 5, "usagematerial": 9429.468, "usagetime": 5771},
                        {"ctime": 1_798_800_000, "dateTime": "2027-01-02 04:46:40", "filename": "/mnt/UDISK/printer_data/gcodes/second.gcode", "id": 2, "printfinish": 0, "size": 600, "starttime": 1_798_800_000, "startway": 1, "usagematerial": 12.5, "usagetime": 61}]})),
                    "reqElapseVideoList" if self.printer.sort == Sort::Real => out.push(json!({"elapseVideoList": [
                        {"cover": "/mnt/UDISK/creality/userdata/delay_image/cover/1.jpg", "duration": 11, "id": 1, "name": "/mnt/UDISK/printer_data/gcodes/first.gcode", "printtime": 5771, "size": 14_260_868, "starttime": 1_798_700_000, "video": "/mnt/UDISK/creality/userdata/delay_image/video/1.mp4"}]})),
                    // the old software does not know this one, and the real one kept quiet, too
                    "spaceInfo" if !matches!(self.printer.sort, Sort::K1c | Sort::Real) => {
                        out.push(json!({"code": 0, "result": {"code": 0, "canUseSize": if self.bench.faults().full { 1 } else { 5000 }}}))
                    }
                    "getToken" => out.push(json!({"videoToken": TOKEN})),
                    // the list comes as text; the oldest software keeps quiet
                    "reqExcludeObjectImages" if self.bench.faults().pictures => {
                        let machine = self.bench.machine();
                        let numbers = numbers(&machine);
                        let there = !numbers.is_empty() && picture(&machine).is_some();
                        let path = |view: &str| {
                            if there { format!("/mnt/UDISK/creality/downloads/{view}/{}.png", machine.file) } else { String::new() }
                        };
                        let now = machine
                            .current()
                            .and_then(|name| numbers.iter().find(|(_, n, _)| n.to_uppercase() == name).map(|(id, ..)| *id));
                        let names: Vec<Value> = numbers.iter().map(|(id, name, _)| json!({"object_id": id, "name": name})).collect();
                        // the lists come as texts from some versions
                        out.push(json!({"exclude_object_top_image": path("topview"), "exclude_object_pick_image": path("pickview"), "current_object_id": now.unwrap_or(-1),
                            "excluded_object_ids": machine.skipped.iter().filter_map(|s| s.parse::<i64>().ok()).collect::<Vec<_>>(), "exclude_object_names": Value::from(names).to_string()}));
                    }
                    "reqPrintObjects" if self.printer.sort != Sort::K1c && !self.bench.faults().no_names => {
                        let machine = self.bench.machine();
                        out.push(json!({"objects": Value::from(machine.parts()).to_string(), "excluded_objects": machine.skipped, "current_object": machine.current().unwrap_or_default()}));
                    }
                    _ => {}
                }
            }
            return out;
        }
        self.bench.note(Value::Object(params.clone()));
        let faults = self.bench.faults();
        if faults.ignore_orders {
            return Vec::new();
        }
        if let Some(spool) = params.get("modifyMaterial") {
            self.write_slot(spool);
            return Vec::new();
        }
        let mut machine = self.bench.machine();
        let number = |value: &Value| value.as_f64().unwrap_or(0.0);
        for (key, value) in &params {
            if self.printer.sort == Sort::Real && self.by_hand(&mut machine, key, value) {
                continue;
            }
            match key.as_str() {
                "pause" if value == 1 => drop(machine.pause()),
                "pause" => drop(machine.resume()),
                "stop" => drop(machine.stop()),
                "feedInOrOut" => machine.feed(value["isFeed"] == 1, &format!("{}-{}", value["boxId"], value["materialId"])),
                "refreshBox" => {
                    assert!(machine.loaded.is_none(), "the way is free");
                    machine.feeding = Some((false, String::new(), Instant::now()));
                }
                "nozzleTempControl" => machine.nozzle.1 = number(value),
                "bedTempControl" => machine.bed.1 = number(&value["val"]),
                "lightSw" => machine.light = value == 1,
                "setFeedratePct" => machine.speed = number(value) as i64,
                "cleanErr" => machine.error = 0,
                "excludeObjectIds" => {
                    let numbers = numbers(&machine);
                    for id in value.as_array().expect("a list").iter().map(|v| v.as_i64().expect("a number")) {
                        assert!(numbers.iter().any(|(known, ..)| *known == id), "a part that is there: {id}");
                        machine.skipped.push(id.to_string());
                    }
                }
                "excludeObjects" => {
                    let known: Vec<String> = machine.parts().iter().map(|p| p["name"].as_str().unwrap_or_default().to_owned()).collect();
                    for name in value.as_array().expect("a list").iter().filter_map(Value::as_str) {
                        assert!(known.iter().any(|k| k == name), "a part that is there: {name}");
                        machine.skipped.push(name.to_owned());
                    }
                }
                // all of its settings at once, or it forgets the others
                "boxConfig" => {
                    let third = if self.printer.sort == Sort::Real { "cAutoUpdateFilament" } else { "ignoreColorAutoFeed" };
                    assert_eq!((&value["cAutoFeed"], &value["cSelfTest"], &value[third]), (&json!(1), &json!(0), &json!(0)));
                    assert_eq!(value.as_object().expect("settings").len(), 4);
                    machine.refill = value["autoRefill"] == 1;
                }
                "colorMatch" => *super::lock(&self.printer.colors) = value.clone(),
                "opGcodeFile" | "multiColorPrint" => {
                    let path = match value {
                        Value::String(text) => text.strip_prefix("printprt:").unwrap_or_default().to_owned(),
                        other => other["gcode"].as_str().unwrap_or_default().to_owned(),
                    };
                    if key == "multiColorPrint" {
                        let colors = super::lock(&self.printer.colors).clone();
                        assert_eq!(colors["path"], json!(path), "the slots belong to this file");
                        assert!(!colors["list"].as_array().expect("a list").is_empty());
                    }
                    let name = path.strip_prefix(&format!("{}/", self.printer.folder())).unwrap_or_default();
                    if faults.refuse_start || !machine.files.contains_key(name) {
                        machine.error = 208;
                    } else {
                        machine.start(name);
                    }
                    self.hang_up = faults.hang_up_after_start;
                }
                _ => {}
            }
        }
        Vec::new()
    }

    fn change(&mut self) -> Option<Value> {
        let now = self.state();
        let change: Map<String, Value> =
            now.iter().filter(|(k, v)| self.sent.get(*k) != Some(*v)).map(|(k, v)| (k.clone(), v.clone())).collect();
        self.sent = now;
        (!change.is_empty()).then_some(Value::Object(change))
    }
}

/// The filaments a K2 Plus (1.1.8.2) knows, as it told them: number, brand, name, material, degrees from and to, pressure advance.
const FILAMENTS: &str = "\
01001|Creality|Hyper PLA|PLA|190|240|0.044\n\
02001|Creality|Hyper PLA-CF|PLA-CF|190|240|0.04\n\
06002|Creality|Hyper PETG|PETG|220|270|0.05\n\
03001|Creality|Hyper ABS|ABS|240|280|0.03\n\
09002|Creality|ENDER FAST PLA|PLA|190|240|0.04\n\
04001|Creality|CR-PLA|PLA|190|240|0.04\n\
05001|Creality|CR-Silk|PLA|190|240|0.04\n\
06001|Creality|CR-PETG|PETG|220|270|0.07\n\
00001|Generic|Generic PLA|PLA|190|240|0.04\n\
00002|Generic|Generic PLA-Silk|PLA|190|240|0.04\n\
00003|Generic|Generic PETG|PETG|220|270|0.1\n\
00004|Generic|Generic ABS|ABS|240|280|0.06\n\
00005|Generic|Generic TPU|TPU|210|240|0.3\n\
00006|Generic|Generic PLA-CF|PLA-CF|190|240|0.05\n\
00007|Generic|Generic ASA|ASA|240|280|0.04\n\
08001|Creality|Ender-PLA|PLA|190|240|0.04\n\
09001|Creality|EN-PLA+|PLA|190|240|0.04\n\
10001|Creality|HP-TPU|TPU|190|240|0.4\n\
11001|Creality|CR-Nylon|PA|250|270|0.064\n\
13001|Creality|CR-PLA Carbon|PLA-CF|190|240|0.04\n\
14001|Creality|CR-PLA Matte|PLA|190|240|0.04\n\
15001|Creality|CR-PLA Fluo|PLA|190|240|0.044\n\
16001|Creality|CR-TPU|TPU|210|240|0.34\n\
17001|Creality|CR-Wood|PLA|190|240|0.044\n\
18001|Creality|HP Ultra PLA|PLA|190|240|0.04\n\
19001|Creality|HP-ASA|ASA|240|280|0.04\n\
00008|Generic|Generic PA|PA|240|260|0.06\n\
00009|Generic|Generic PA-CF|PA-CF|260|300|0.04\n\
00010|Generic|Generic BVOH|BVOH|200|220|0.04\n\
00011|Generic|Generic PVA|PVA|215|225|0.04\n\
00012|Generic|Generic HIPS|HIPS|220|250|0.05\n\
00013|Generic|Generic PET-CF|PET-CF|280|320|0.034\n\
00014|Generic|Generic PETG-CF|PETG-CF|240|260|0.02\n\
00015|Generic|Generic PA6-CF|PA-CF|280|300|0.048\n\
00016|Generic|Generic PAHT-CF|PA-CF|300|320|0.036\n\
00017|Generic|Generic PPS|PPS|320|350|0.03\n\
00018|Generic|Generic PPS-CF|PPS-CF|300|350|0.058\n\
00019|Generic|Generic PP|PP|220|260|0.08\n\
00020|Generic|Generic PET|PET|250|270|0.1\n\
00021|Generic|Generic PC|PC|250|270|0.03\n\
00025|Generic|Generic PA12-CF|PA-CF|270|310|0.048\n\
00022|Generic|Generic PA612-CF|PA-CF|270|310|0.048\n\
12003|Creality|Hyper PAHT-CF|PA-CF|280|320|0.036\n\
12002|Creality|Hyper PPA-CF|PA-CF|280|320|0.04\n\
00023|Generic|Generic Support for PA|PA|260|300|0.034\n\
00024|Generic|Generic Support for PLA|PLA|190|240|0.04\n\
00026|Generic|Generic TPU 64D|TPU|210|240|0.04\n\
07002|Creality|Hyper PC|PC|250|270|0.03\n\
01601|Creality|Soleyin Ultra PLA|PLA|190|240|0.06\n\
00033|Generic|Generic ASA-CF|ASA-CF|250|280|0.036\n\
00034|Generic|Generic PA6-GF|PA-GF|250|290|0.04\n\
00035|Generic|Generic PLA-LW|PLA|190|270|0.1\n\
00027|Generic|Generic PETG-GF|PETG-GF|240|280|0.08\n\
00031|Generic|Generic PP-CF|PP-CF|220|270|0.02\n\
00032|Generic|Generic PCTG|PCTG|250|270|0.13\n\
06003|Creality|Hyper PETG-CF|PETG-CF|240|260|0.06\n\
01004|Creality|Hyper Stardust|PLA|190|240|0.05\n\
01002|Creality|Hyper L-W PLA|PLA|200|270|0.1\n\
06004|Creality|Hyper PETG-GF|PETG-GF|240|260|0.06\n\
29001|Creality|Hyper Marble|PLA|190|240|0.05\n\
12004|Creality|Hyper PA612-CF|PA-CF|290|320|0.048\n\
12005|Creality|Hyper PA6-CF|PA-CF|290|320|0.048\n\
E1001|eSUN|eSUN PLA+|PLA|210|230|0.04\n\
P1001|Polymaker|Panchroma PLA Satin|PLA|190|230|0.04\n\
P1002|Polymaker|PolySonic PLA Pro|PLA|190|230|0.04\n\
P1003|Polymaker|Panchroma PLA Matte|PLA|190|230|0.04\n\
P1004|Polymaker|PolySonic PLA|PLA|190|230|0.04\n\
E1002|eSUN|eSUN PLA-Silk|PLA|210|230|0.04\n\
E1003|eSUN|eSUN PLA-Matte|PLA|210|230|0.04\n\
E1004|eSUN|eSUN PLA-Lite|PLA|210|230|0.04\n\
E1006|eSUN|eSUN PLA-HS|PLA|210|230|0.04\n\
E1005|eSUN|eSUN PLA-CF|PLA-CF|220|250|\n\
E2001|eSUN|eSUN PETG|PETG|230|260|\n\
E2002|eSUN|eSUN PETG+HS|PETG|220|260|\n\
01003|Creality|Hyper Luminous|PLA|190|230|0.042\n\
06005|Creality|Soleyin Basic PETG|PETG|230|250|0.074\n\
E2003|eSUN|eSUN PETG-Basic|PETG|240|260|\n\
E8001|eSUN|eSUN PET-Basic|PET|250|280|\n\
E3001|eSUN|eSUN ABS+|ABS|230|270|\n\
E4001|eSUN|eSUN ASA+|ASA|250|280|\n\
E1008|eSUN|eSUN PLA-LW|PLA|190|270|0.04\n\
E1009|eSUN|eSUN PLA-Basic|PLA|210|230|0.04\n\
E3002|eSUN|eSUN ABS-CF|ABS|240|270|0.06\n\
E3003|eSUN|eSUN ABS+HS|ABS|230|270|0.06\n\
E5001|eSUN|eSUN TPU-95A|TPU|220|250|0.3\n\
E2004|eSUN|eSUN PETG-CF|PETG|240|260|0.1\n\
P7001|Polymaker|Fiberon PA6-GF25|PA|280|300|0.03\n\
P2001|Polymaker|Fiberon PETG-ESD|PETG|250|290|0.042\n\
P7002|Polymaker|Fiberon PA612-CF15|PA|250|300|0.06\n\
P7003|Polymaker|Fiberon PA6-CF20|PA|280|300|0.023\n\
P7004|Polymaker|Fiberon PA12-CF10|PA|260|300|0.06\n\
P9001|Polymaker|Fiberon PPS-CF10|PPS|310|350|0.056\n\
P8001|Polymaker|Fiberon PET-CF17|PET|270|300|0.033\n\
P7005|Polymaker|Fiberon PA612-ESD|PA|260|300|0.023\n\
P2002|Polymaker|Fiberon PETG-rCF08|PETG|240|270|0.033\n\
00040|Generic|Generic PLA-HT-GF|PLA-GF|0|0|0.036\n\
00041|Generic|Generic ABS-GF|ABS-GF|240|270|0.044\n\
00043|Generic|Generic PET-GF15|PETG-GF|0|0|0.06\n\
00044|Generic|Generic PC-CF|PC-CF|240|270|0.05\n\
00045|Generic|Generic ABS-FR|ABS-FR|0|0|0.044\n\
07001|Creality|CR-ABS|ABS|240|280|0.04\n\
";

/// The same answer in the form and about the size of the real one, which has the thousand settings of each filament in it.
fn materials() -> Value {
    let one = |line: &str| {
        let words: Vec<&str> = line.split('|').collect();
        let number = |i: usize| words[i].parse::<i64>().expect("degrees");
        let mut settings = json!({"filler": "x".repeat(4000), "filament_type": words[3]});
        if !words[6].is_empty() {
            settings["pressure_advance"] = json!(words[6]);
        }
        json!({"base": {"id": words[0], "brand": words[1], "name": words[2], "meterialType": words[3], "minTemp": number(4), "maxTemp": number(5), "colors": ["#FFFFFF"], "diameter": "1.75"},
            "engineVersion": "3.0.0", "kvParam": settings, "nozzleDiameter": ["0.4"], "printerName": "K2 Plus"})
    };
    json!({"retMaterials": FILAMENTS.lines().map(one).collect::<Vec<_>>()})
}

/// The slots that can stand in for each other: number of the material, color, places, material.
fn same_material(info: &Value) -> Value {
    let mut out: Vec<(String, String, Vec<Value>, Value)> = Vec::new();
    for unit in info["materialBoxs"].as_array().into_iter().flatten().filter(|u| u["type"] == 0) {
        for place in unit["materials"].as_array().into_iter().flatten().filter(|p| p["type"] != "") {
            let number = format!("0{}", place["rfid"].as_str().unwrap_or_default());
            let color = place["color"].as_str().unwrap_or_default().trim_start_matches('#').to_owned();
            let here = json!({"boxId": unit["id"], "materialId": place["id"]});
            match out.iter_mut().find(|o| o.0 == number && o.1 == color) {
                Some(group) => group.2.push(here),
                None => out.push((number, color, vec![here], place["type"].clone())),
            }
        }
    }
    json!(out)
}

/// The list at the end of a print file: number, name, and where in the file the part ends.
fn numbers(machine: &Machine) -> Vec<(i64, String, usize)> {
    let Some(file) = machine.files.get(&machine.file) else { return Vec::new() };
    let text = String::from_utf8_lossy(file);
    let mut out = Vec::new();
    for line in text.lines().filter_map(|l| l.strip_prefix("; EXCLUDE_OBJECT_ID ID=")) {
        let words: Vec<&str> = line.split(' ').collect();
        let (name, at) = (words[1].strip_prefix("NAME=").expect("a name"), words[2].strip_prefix("END_OFFSET=").expect("a place"));
        let at: usize = at.parse().expect("a number");
        assert!(
            file[..at].ends_with(format!("EXCLUDE_OBJECT_END NAME={name}").as_bytes()) && file[at] == b'\n',
            "{name} does not end at {at}"
        );
        out.push((words[0].parse().expect("a number"), name.to_owned(), at));
    }
    out
}

/// The picture with the numbers in a print file.
fn picture(machine: &Machine) -> Option<Vec<u8>> {
    let text = String::from_utf8_lossy(machine.files.get(&machine.file)?).into_owned();
    let (_, rest) = text.split_once("; plate_pick_image begin ")?;
    let (head, rest) = rest.split_once('\n')?;
    let coded: String = rest.lines().take_while(|l| !l.ends_with("_image end")).map(|l| l.trim_start_matches("; ")).collect();
    let words: Vec<&str> = head.split(' ').collect();
    assert_eq!((words[1].parse(), &words[2..]), (Ok(coded.len()), &["format=png", "id_encoding=rgb24_le"][..]));
    STANDARD.decode(coded).ok()
}

/// Greets a client on a line whose reads give up after a few milliseconds.
pub(super) fn greet<S: io::Read + io::Write>(line: S, known: &[&str]) -> io::Result<WebSocket<S>> {
    #[allow(clippy::result_large_err)]
    let check = |request: &Request, mut response: Response| {
        let wanted = request.headers().get("Sec-WebSocket-Protocol").and_then(|p| p.to_str().ok());
        if let Some(name) = wanted.filter(|w| known.contains(w)) {
            response.headers_mut().insert("Sec-WebSocket-Protocol", name.parse().expect("a header"));
        }
        Ok(response)
    };
    let mut trying = tungstenite::accept_hdr(line, check);
    for _ in 0..400 {
        match trying {
            Ok(ws) => return Ok(ws),
            Err(tungstenite::HandshakeError::Interrupted(more)) => trying = more.handshake(),
            Err(e) => return Err(io::Error::other(e.to_string())),
        }
    }
    Err(io::ErrorKind::TimedOut.into())
}

/// One message, or nothing if none came in time.
pub(super) fn next<S: io::Read + io::Write>(ws: &mut WebSocket<S>) -> io::Result<Option<Message>> {
    match ws.read() {
        Ok(message) => Ok(Some(message)),
        Err(tungstenite::Error::Io(e)) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => Ok(None),
        Err(e) => Err(io::Error::other(e.to_string())),
    }
}

pub(super) fn say<S: io::Read + io::Write>(ws: &mut WebSocket<S>, text: String) -> io::Result<()> {
    ws.send(Message::text(text)).map_err(|e| io::Error::other(e.to_string()))
}

/// Nonsense that no client should trip over.
pub(super) fn nonsense<S: io::Read + io::Write>(ws: &mut WebSocket<S>, bench: &Bench) -> io::Result<()> {
    let faults = bench.faults();
    if faults.odd {
        for text in super::ODD {
            say(ws, text.to_owned())?;
        }
        ws.send(Message::binary(vec![0xff, 0, 0xfe])).map_err(|e| io::Error::other(e.to_string()))?;
        ws.send(Message::Ping(b"x".to_vec().into())).map_err(|e| io::Error::other(e.to_string()))?;
    }
    if faults.huge {
        say(ws, " ".repeat(40 << 20))?;
    }
    Ok(())
}

fn talk<S: io::Read + io::Write>(line: S, bench: &Bench, printer: &Printer) -> io::Result<()> {
    let mut ws = greet(line, &["wsslicer"])?;
    let mut talk = Talk { printer, bench, sent: Map::new(), hang_up: false, later: Vec::new() };
    if printer.sort == Sort::K1c {
        talk.sent = talk.state();
        say(&mut ws, Value::Object(talk.sent.clone()).to_string())?;
    }
    nonsense(&mut ws, bench)?;
    let mut beat = Instant::now();
    let mut answered = Instant::now();
    let mut told = Instant::now();
    loop {
        if let Some(message) = next(&mut ws)? {
            // K1 printers do not read anything else
            assert!(!matches!(message, Message::Binary(_)), "only text messages");
            if let Message::Text(text) = message {
                if text.as_str() == "ok" {
                    answered = Instant::now();
                } else if text.contains("heart_beat") {
                    say(&mut ws, "ok".into())?;
                } else {
                    for answer in talk.message(&text) {
                        say(&mut ws, answer.to_string())?;
                    }
                }
            }
        }
        for news in talk.due() {
            say(&mut ws, news.to_string())?;
        }
        if talk.hang_up {
            let _ = ws.close(None);
            let _ = ws.flush();
            return Ok(());
        }
        if beat.elapsed() > Duration::from_millis(500) {
            beat = Instant::now();
            say(&mut ws, r#"{"ModeCode":"heart_beat"}"#.into())?;
        }
        if answered.elapsed() > Duration::from_secs(4) {
            // nobody answers our heartbeats
            return Ok(());
        }
        if !talk.sent.is_empty() && told.elapsed() > Duration::from_millis(50) {
            told = Instant::now();
            if let Some(change) = talk.change() {
                say(&mut ws, change.to_string())?;
            }
        }
    }
}

impl Machine {
    /// The words of the last orders, for looking at them in tests.
    pub fn order(&self, key: &str) -> Option<&Value> {
        self.orders.iter().rev().find_map(|order| order.get(key))
    }
}

impl Encryption {
    /// For lines whose reads give up early.
    fn accept_slow(&self, socket: TcpStream) -> io::Result<super::tls::Encrypted> {
        socket.set_read_timeout(Some(Duration::from_secs(5)))?;
        let line = self.accept(socket)?;
        line.sock.set_read_timeout(Some(Duration::from_millis(15)))?;
        Ok(line)
    }
}
