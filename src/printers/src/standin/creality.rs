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
}

/// What the web server and the WebSocket of one printer share.
#[derive(Clone)]
struct Printer {
    sort: Sort,
    /// When the files came in; it takes a moment until they are in the list.
    fresh: Arc<Mutex<BTreeMap<String, Instant>>>,
    /// The choice of slots that came before the order to print.
    colors: Arc<Mutex<Value>>,
}

const TOKEN: &str = "video-token-1";

impl Printer {
    fn folder(&self) -> &'static str {
        if self.sort == Sort::K1c { "/usr/data/printer_data/gcodes" } else { "/mnt/UDISK/printer_data/gcodes" }
    }

    fn model(&self) -> &'static str {
        match self.sort {
            Sort::K1c => "K1C",
            Sort::K2 => "F008",
            Sort::New => "F021",
        }
    }
}

pub fn start(name: &str, mut ports: Ports) -> io::Result<Standin> {
    let (name, sort) = match name {
        "creality-k1c" => ("creality-k1c", Sort::K1c),
        "creality-k2" => ("creality-k2", Sort::K2),
        _ => ("creality-new", Sort::New),
    };
    let bench = Bench::new();
    let printer = Printer { sort, fresh: Arc::default(), colors: Arc::default() };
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
    web(line, bench, &Printer { sort: Sort::K2, fresh: Arc::default(), colors: Arc::default() }, 0)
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
}

/// Numbers come as texts with six digits on many models.
fn worded(number: f64) -> Value {
    json!(format!("{number:.6}"))
}

impl Talk<'_> {
    fn state(&self) -> Map<String, Value> {
        let faults = self.bench.faults();
        let machine = self.bench.machine();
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
            Sort::K2 | Sort::New => {
                out["cfsConnect"] = json!(1);
                out["webrtcSupport"] = json!(1);
                out["deviceSn"] = json!("10000000000000");
                let mut features = if self.printer.sort == Sort::New { vec!["videoInfo.videoEncryption"] } else { Vec::new() };
                if faults.pictures {
                    features.push("printInfo.objectExclusionInfoFromImage");
                }
                if !features.is_empty() {
                    out["features"] = json!(features);
                }
            }
        }
        match out {
            Value::Object(map) => map,
            _ => Map::new(),
        }
    }

    fn boxes(&self) -> Value {
        json!({"boxsInfo": {"name": "MF003", "materialBoxs": [
            {"id": 0, "state": 0, "type": 1, "materials": [{"id": 0, "vendor": "Generic", "type": "PLA", "name": "Generic PLA", "color": "#0ffffff", "minTemp": 190, "maxTemp": 240, "percent": 100, "state": 1, "selected": 0}]},
            {"id": 1, "state": 1, "type": 0, "temp": 25, "humidity": 40, "materials": [
                {"id": 0, "vendor": "Creality", "type": "PLA", "name": "Hyper PLA", "color": "#0ff0000", "minTemp": 190, "maxTemp": 240, "percent": 80, "state": 1, "selected": 1},
                {"id": 1, "vendor": "Creality", "type": "PETG", "name": "Hyper PETG", "color": "#000ff00", "minTemp": 230, "maxTemp": 270, "percent": 50, "state": 1, "selected": 0},
                {"id": 2, "vendor": "", "type": "", "name": "", "color": "#0ffffff", "percent": 0, "state": 0, "selected": 0},
                {"id": 3, "vendor": "Generic", "type": "ABS", "name": "Generic ABS", "color": "#00000ff", "minTemp": 240, "maxTemp": 280, "percent": 0, "state": 2, "selected": 0}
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
                    "reqGcodeFile" => out.push(self.files()),
                    // the old software does not know this one
                    "spaceInfo" if self.printer.sort != Sort::K1c => {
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
        let mut machine = self.bench.machine();
        let number = |value: &Value| value.as_f64().unwrap_or(0.0);
        for (key, value) in &params {
            match key.as_str() {
                "pause" if value == 1 => drop(machine.pause()),
                "pause" => drop(machine.resume()),
                "stop" => drop(machine.stop()),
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
    let mut talk = Talk { printer, bench, sent: Map::new(), hang_up: false };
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
