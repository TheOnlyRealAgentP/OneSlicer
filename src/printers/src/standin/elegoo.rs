//! The two Elegoo Centauri Carbon printers. They have little in common but the filament box.

use super::creality::{greet, next, nonsense, say};
use super::http::{self, Reply, Request};
use super::mqtt::{self, Handler, Out};
use super::{Bench, Doing, LAYERS, Ports, Standin};
use crate::model::Family;
use md5::{Digest, Md5};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::io;
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tungstenite::Message;

const BOARD: &str = "0011aabb22cc33dd";
const SERIAL: &str = "CC2ABCD1234567890";
pub const CODE: &str = "Xy7Kp2";

/// Files that are not complete yet, by their id or name.
type Parts = Arc<Mutex<BTreeMap<String, Vec<u8>>>>;

fn hash(file: &[u8]) -> String {
    Md5::digest(file).iter().map(|b| format!("{b:02x}")).collect()
}

fn canvas() -> Value {
    let tray = |id: i64, kind: &str, color: &str, status: i64| json!({"tray_id": id, "brand": "ELEGOO", "filament_type": kind, "filament_name": kind, "filament_color": color, "min_nozzle_temp": 190, "max_nozzle_temp": 230, "status": status});
    json!({"active_canvas_id": 0, "active_tray_id": 0, "auto_refill": false, "canvas_list": [{"canvas_id": 0, "connected": 1, "tray_list": [tray(0, "PLA", "#2850DF", 2), tray(1, "PETG", "#FFFFFF", 1), tray(2, "", "", 0), tray(3, "ABS", "#000000", 1)]}]})
}

pub fn cc(mut ports: Ports) -> io::Result<Standin> {
    let bench = Bench::new();
    // a fresh file is looked through for a moment
    let checking: Arc<Mutex<Option<Instant>>> = Arc::default();
    let state = checking.clone();
    let ws = bench.tcp(ports.next(), move |socket, bench| {
        socket.set_read_timeout(Some(Duration::from_millis(15)))?;
        cc_talk(socket, bench, &state)
    })?;
    let parts = Parts::default();
    let http =
        bench.tcp(ports.next(), move |mut socket, bench| http::serve(&mut socket, bench, |r| cc_upload(r, bench, &parts, &checking)))?;
    let camera = bench.tcp(ports.next(), |mut socket, bench| http::pictures(&mut socket, bench, "--foo"))?;
    let discovery = bench.udp(ports.next(), |question| {
        (question == b"M99999").then(|| json!({"Id": "x", "Data": {"Name": "Centauri", "MachineName": "Centauri Carbon", "BrandName": "ELEGOO", "MainboardIP": "127.0.0.1", "MainboardID": BOARD, "ProtocolVersion": "V3.0.0", "FirmwareVersion": "V1.2.10"}}).to_string().into_bytes())
    })?;
    Ok(Standin::new(
        "elegoo-cc",
        Family::ElegooCc,
        bench,
        json!({"ports": {"ws": ws, "http": http, "camera": camera, "discovery": discovery, "elegoo_cc": discovery}}),
    ))
}

fn cc_status(bench: &Bench, checking: &Mutex<Option<Instant>>) -> Value {
    let machine = bench.machine();
    let fresh = super::lock(checking).is_some_and(|t| t.elapsed() < Duration::from_millis(400));
    let (status, step) = match machine.doing {
        Doing::Idle if fresh => (8, 0),
        Doing::Idle => (0, 0),
        Doing::Preparing => (1, 16),
        Doing::Printing => (1, 13),
        Doing::Paused => (1, 6),
        Doing::Stopping => (1, 7),
        Doing::Finished => (if fresh { 8 } else { 0 }, 9),
        Doing::Stopped => (if fresh { 8 } else { 0 }, 8),
        Doing::Failed => (0, 14),
    };
    json!({
        "CurrentStatus": [status], "TimeLapseStatus": 0, "TempOfHotbed": machine.bed.0, "TempTargetHotbed": machine.bed.1, "TempOfNozzle": machine.nozzle.0, "TempTargetNozzle": machine.nozzle.1, "TempOfBox": 30.0, "TempTargetBox": 0,
        "PrintInfo": {"Status": step, "CurrentLayer": machine.layer(), "TotalLayer": LAYERS, "CurrentTicks": machine.spent(), "TotalTicks": machine.print_time.as_secs_f64(), "Filename": machine.file, "Progress": machine.percent as i64, "PrintSpeedPct": machine.speed}
    })
}

fn cc_order(bench: &Bench, checking: &Mutex<Option<Instant>>, command: i64, data: &Value) -> Value {
    if !matches!(command, 0 | 1 | 324) {
        bench.note(json!({"Cmd": command, "Data": data}));
    }
    let faults = bench.faults();
    if faults.ignore_orders {
        return json!({"Ack": 0});
    }
    let busy = super::lock(checking).is_some_and(|t| t.elapsed() < Duration::from_millis(400));
    let mut machine = bench.machine();
    let ack = |fine: bool| json!({"Ack": i32::from(!fine)});
    match command {
        0 | 1 => json!({"Ack": 0}),
        128 => {
            let name = data["Filename"].as_str().unwrap_or_default().trim_start_matches("/local/").to_owned();
            if !machine.files.contains_key(&name) {
                return json!({"Ack": 2});
            }
            ack(!busy && !faults.refuse_start && machine.start(&name))
        }
        129 => ack(machine.pause()),
        130 => ack(machine.stop()),
        131 => ack(machine.resume()),
        324 => {
            let mut out = canvas();
            out["Ack"] = json!(0);
            out
        }
        386 => json!({"Ack": 0, "VideoUrl": "127.0.0.1:3031/video"}),
        403 => {
            let number = |key: &str| data[key].as_f64();
            if let Some(t) = number("TempTargetNozzle") {
                machine.nozzle.1 = t;
            }
            if let Some(t) = number("TempTargetHotbed") {
                machine.bed.1 = t;
            }
            if let Some(p) = number("PrintSpeedPct") {
                machine.speed = p as i64;
            }
            json!({"Ack": 0})
        }
        _ => json!({"Ack": 1}),
    }
}

fn cc_talk(socket: TcpStream, bench: &Bench, checking: &Mutex<Option<Instant>>) -> io::Result<()> {
    let mut ws = greet(socket, &[])?;
    nonsense(&mut ws, bench)?;
    let mut last = Value::Null;
    loop {
        if let Some(Message::Text(text)) = next(&mut ws)? {
            if text.as_str() == "ping" {
                say(&mut ws, "pong".into())?;
                continue;
            }
            let value: Value = serde_json::from_str(&text).expect("orders are JSON");
            let data = &value["Data"];
            assert_eq!(data["MainboardID"], BOARD);
            assert_eq!(value["Topic"], json!(format!("sdcp/request/{BOARD}")));
            let command = data["Cmd"].as_i64().unwrap_or(-1);
            let answer = cc_order(bench, checking, command, &data["Data"]);
            say(&mut ws, json!({"Id": value["Id"], "Data": {"Cmd": command, "Data": answer, "RequestID": data["RequestID"], "MainboardID": BOARD, "TimeStamp": 1}, "Topic": format!("sdcp/response/{BOARD}")}).to_string())?;
            if command == 1 {
                say(&mut ws, json!({"Attributes": {"Name": "Centauri", "MachineName": "Centauri Carbon", "FirmwareVersion": "V1.2.10", "MainboardID": BOARD}, "MainboardID": BOARD, "Topic": format!("sdcp/attributes/{BOARD}")}).to_string())?;
            }
            if command == 0 {
                last = Value::Null;
            }
        }
        // reports by itself when the state changes, not for every degree
        let now = cc_status(bench, checking);
        let state = |v: &Value| (v["CurrentStatus"].clone(), v["PrintInfo"]["Status"].clone(), v["PrintInfo"]["CurrentLayer"].clone());
        if state(&now) != state(&last) {
            say(
                &mut ws,
                json!({"Status": now, "MainboardID": BOARD, "TimeStamp": 1, "Topic": format!("sdcp/status/{BOARD}")}).to_string(),
            )?;
            last = now;
        }
    }
}

fn cc_upload(r: &mut Request<'_>, bench: &Bench, parts: &Parts, checking: &Mutex<Option<Instant>>) -> io::Result<Option<Reply>> {
    if r.path != "/uploadFile/upload" || r.method != "POST" {
        return Ok(Some(Reply::empty(404)));
    }
    let faults = bench.faults();
    let no = |code: i64| {
        Ok(Some(Reply::json(
            200,
            &json!({"code": "111111", "messages": [{"field": "common_field", "message": code}], "data": null, "success": false}),
        )))
    };
    let Some(form) = r.form(bench)? else { return Ok(None) };
    let text = |key: &str| form.get(key).unwrap_or_default().to_owned();
    let number = |key: &str| text(key).parse::<usize>().unwrap_or(usize::MAX);
    let Some((field, name, part)) = form.file.clone() else { return no(1) };
    assert!(field == "File" && text("Check") == "1" && part.len() <= 1 << 20);
    if faults.full {
        return no(100_003);
    }
    let mut parts = super::lock(parts);
    let whole = parts.entry(text("Uuid")).or_default();
    if whole.len() != number("Offset") {
        return no(100_001);
    }
    whole.extend_from_slice(&part);
    if whole.len() == number("TotalSize") {
        let mut file = std::mem::take(whole);
        if faults.lose_bytes {
            file.pop();
        }
        if hash(&file) != text("S-File-MD5") {
            return no(100_002);
        }
        bench.machine().files.insert(name, file);
        *super::lock(checking) = Some(Instant::now());
    }
    Ok(Some(Reply::json(200, &json!({"code": "000000", "messages": null, "data": {}, "success": true}))))
}

pub fn cc2(mut ports: Ports) -> io::Result<Standin> {
    let bench = Bench::new();
    let mqtt = bench.tcp(ports.next(), |mut socket, bench| {
        socket.set_read_timeout(Some(Duration::from_millis(15)))?;
        let mut talk = Cc2 {
            bench: bench.clone(),
            client: String::new(),
            welcome: false,
            sent: Map::new(),
            number: 0,
            told: Instant::now(),
            pinged: Instant::now(),
        };
        mqtt::serve(&mut socket, bench, &mut talk)
    })?;
    let parts = Parts::default();
    let http = bench.tcp(ports.next(), move |mut socket, bench| http::serve(&mut socket, bench, |r| cc2_upload(r, bench, &parts)))?;
    let camera = bench.tcp(ports.next(), |mut socket, bench| http::pictures(&mut socket, bench, "--frame_boundary"))?;
    let one = bench.clone();
    let discovery = bench.udp(ports.next(), move |question| {
        let value: Value = serde_json::from_slice(question).ok()?;
        let lan = i32::from(!one.faults().locked);
        (value["method"] == 7000).then(|| json!({"id": 0, "result": {"host_name": "Second", "machine_model": "Centauri Carbon 2", "sn": SERIAL, "token_status": 1, "lan_status": lan}}).to_string().into_bytes())
    })?;
    Ok(Standin::new(
        "elegoo-cc2",
        Family::ElegooCc2,
        bench,
        json!({"code": CODE, "ports": {"mqtt": mqtt, "http": http, "camera": camera, "discovery": discovery, "elegoo_cc2": discovery}}),
    ))
}

struct Cc2 {
    bench: Bench,
    client: String,
    welcome: bool,
    sent: Map<String, Value>,
    number: i64,
    told: Instant,
    pinged: Instant,
}

impl Cc2 {
    fn state(&self) -> Map<String, Value> {
        let machine = self.bench.machine();
        let round = |t: f64| (t * 10.0).round() / 10.0;
        let (status, step, word) = match machine.doing {
            Doing::Idle => (1, 0, "standby"),
            Doing::Preparing => (2, 1405, "printing"),
            Doing::Printing => (2, 2075, "printing"),
            Doing::Paused => (2, 2502, "paused"),
            Doing::Stopping => (2, 2503, "printing"),
            Doing::Finished => (1, 2077, "complete"),
            Doing::Stopped => (1, 2504, "cancelled"),
            Doing::Failed => (1, 0, "error"),
        };
        let mode = [50, 100, 150, 200].iter().position(|s| *s == machine.speed).unwrap_or(1);
        let all = json!({
            "machine_status": {"status": status, "sub_status": step, "exception_status": [], "progress": machine.percent as i64},
            "print_status": {"filename": machine.file, "uuid": "u", "current_layer": machine.layer(), "total_layer": LAYERS, "print_duration": machine.spent() as i64, "remaining_time_sec": machine.left() as i64, "progress": machine.percent as i64, "state": word},
            "extruder": {"temperature": round(machine.nozzle.0), "target": machine.nozzle.1, "filament_detect_enable": 1, "filament_detected": 1},
            "heater_bed": {"temperature": round(machine.bed.0), "target": machine.bed.1},
            "ztemperature_sensor": {"temperature": 33.0},
            "led": {"status": i32::from(machine.light)},
            "gcode_move_inf": {"x": 1, "speed_mode": mode},
            "external_device": {"camera": true, "u_disk": false}
        });
        match all {
            Value::Object(map) => map,
            _ => Map::new(),
        }
    }

    fn order(&mut self, method: i64, params: &Value) -> Value {
        let faults = self.bench.faults();
        if !matches!(method, 1001 | 1002 | 1048 | 2005) {
            self.bench.note(json!({"method": method, "params": params}));
        }
        let code = |code: i64| json!({"error_code": code});
        if method == 1002 {
            self.sent = self.state();
            let mut all = Value::Object(self.sent.clone());
            all["error_code"] = json!(0);
            return all;
        }
        let mut machine = self.bench.machine();
        match method {
            1001 => {
                json!({"error_code": 0, "hostname": "Second", "machine_model": "Centauri Carbon 2", "sn": SERIAL, "software_version": {"ota_version": "02.01.01.07"}})
            }
            1048 => json!({"error_code": 0, "total_bytes": 1u64 << 33, "free_bytes": if faults.full { 1000u64 } else { 1 << 32 }}),
            2005 => json!({"error_code": 0, "canvas_info": canvas()}),
            _ if faults.ignore_orders => code(0),
            1020 => {
                let name = params["filename"].as_str().unwrap_or_default().to_owned();
                assert!(params["config"]["slot_map"].is_array());
                if !machine.files.contains_key(&name) {
                    code(1021)
                } else if faults.refuse_start || !machine.start(&name) {
                    code(1009)
                } else {
                    code(0)
                }
            }
            1021 => code(if machine.pause() { 0 } else { 1010 }),
            1022 => code(if machine.stop() { 0 } else { 1010 }),
            1023 => code(if machine.resume() { 0 } else { 1010 }),
            1028 => {
                if let Some(t) = params["extruder"].as_f64() {
                    machine.nozzle.1 = t;
                }
                if let Some(t) = params["heater_bed"].as_f64() {
                    machine.bed.1 = t;
                }
                code(0)
            }
            1029 => {
                machine.light = params["brightness"].as_i64().unwrap_or(0) > 0;
                code(0)
            }
            1031 => {
                machine.speed = [50, 100, 150, 200][params["mode"].as_u64().unwrap_or(1) as usize % 4];
                code(0)
            }
            1042 => code(0),
            _ => code(1001),
        }
    }
}

impl Handler for Cc2 {
    fn greet(&mut self, client: &str, user: &str, password: &str) -> u8 {
        self.client = client.to_owned();
        if user == "elegoo" && password == CODE && !self.bench.faults().wrong_secret { 0 } else { 5 }
    }

    fn message(&mut self, topic: &str, body: &[u8]) -> Out {
        let value: Value = serde_json::from_slice(body).expect("orders are JSON");
        if topic == format!("elegoo/{SERIAL}/api_register") {
            assert_eq!(value["client_id"], json!(self.client));
            let words = if self.bench.faults().too_many { "too many clients" } else { "ok" };
            self.welcome = words == "ok";
            let request = value["request_id"].as_str().unwrap_or_default();
            return vec![(
                format!("elegoo/{SERIAL}/{request}/register_response"),
                json!({"client_id": self.client, "error": words}).to_string().into_bytes(),
            )];
        }
        assert_eq!(topic, format!("elegoo/{SERIAL}/{}/api_request", self.client));
        if !self.welcome {
            // strangers get no answer
            return Out::new();
        }
        let answers = format!("elegoo/{SERIAL}/{}/api_response", self.client);
        if value["type"] == "PING" {
            self.pinged = Instant::now();
            return vec![(answers, br#"{"type":"PONG"}"#.to_vec())];
        }
        let method = value["method"].as_i64().unwrap_or(0);
        let result = self.order(method, &value["params"]);
        vec![(answers, json!({"id": value["id"], "method": method, "result": result}).to_string().into_bytes())]
    }

    fn tick(&mut self) -> Out {
        if self.sent.is_empty() || self.told.elapsed() < Duration::from_millis(60) {
            return Out::new();
        }
        self.told = Instant::now();
        let now = self.state();
        let mut change = json!({"error_code": 0});
        for (name, part) in &now {
            let old = self.sent.get(name).and_then(Value::as_object);
            let fields: Map<String, Value> = part
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(k, v)| old.and_then(|o| o.get(*k)) != Some(*v))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            if !fields.is_empty() {
                change[name] = Value::Object(fields);
            }
        }
        self.sent = now;
        if change.as_object().is_some_and(|c| c.len() == 1) {
            return Out::new();
        }
        self.number += 1;
        vec![(format!("elegoo/{SERIAL}/api_status"), json!({"id": self.number, "method": 6000, "result": change}).to_string().into_bytes())]
    }

    fn hang_up(&mut self) -> bool {
        self.pinged.elapsed() > Duration::from_secs(65)
    }
}

fn cc2_upload(r: &mut Request<'_>, bench: &Bench, parts: &Parts) -> io::Result<Option<Reply>> {
    if r.path != "/upload" || r.method != "PUT" {
        return Ok(Some(Reply::empty(404)));
    }
    let faults = bench.faults();
    let answer = |code: i64, offset: usize| Ok(Some(Reply::json(200, &json!({"error_code": code, "offset": offset}))));
    let head = |name: &str| r.header(name).unwrap_or_default().to_owned();
    if head("X-Token") != CODE || faults.wrong_secret {
        return answer(1000, 0);
    }
    if faults.full {
        return answer(9002, 0);
    }
    let (name, sum, range) = (head("X-File-Name"), head("X-File-MD5"), head("Content-Range"));
    let (span, total) = range.trim_start_matches("bytes ").split_once('/').unwrap_or_default();
    let (first, last) = span.split_once('-').unwrap_or_default();
    let number = |text: &str| text.parse::<usize>().unwrap_or(usize::MAX);
    assert!(number(last) - number(first) < 1 << 20);
    let size = r.size;
    let Some(part) = super::take_file(&mut r.line, size, bench)? else { return Ok(None) };
    let mut parts = super::lock(parts);
    if first == "0" {
        parts.insert(name.clone(), Vec::new());
    }
    let whole = parts.entry(name.clone()).or_default();
    if whole.len() != number(first) || part.len() != number(last) - number(first) + 1 {
        return answer(9000, whole.len());
    }
    whole.extend_from_slice(&part);
    let offset = whole.len() - 1;
    if whole.len() == number(total) {
        let mut file = std::mem::take(whole);
        if faults.lose_bytes {
            file.pop();
        }
        if hash(&file) != sum {
            return answer(9004, 0);
        }
        bench.machine().files.insert(name, file);
    }
    answer(0, offset)
}
