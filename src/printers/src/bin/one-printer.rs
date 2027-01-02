//! One real printer, carefully: reads everything it tells, and changes only what was named on the command line.
//!
//! ```text
//! one-printer ADDRESS read [SECONDS]                 what this crate makes of it, then every question on the list
//! one-printer ADDRESS watch SECONDS                  only listens and shows what changes
//! one-printer ADDRESS ask NAME                       one question
//! one-printer ADDRESS look PORT PATH                 one page of its web servers (only GET, only those on the list)
//! one-printer ADDRESS greet < offer > answer         the greeting of a player for its camera (WebRTC)
//! one-printer ADDRESS picture NAME FILE              a picture or video of a timelapse that it has made, to a file
//! one-printer ADDRESS do light on for 5 --may light  sets it, waits until the printer says so, and puts it back
//! one-printer ADDRESS slot record FILE               keeps what the boxes hold, for the next three
//! one-printer ADDRESS slot color FILE --may slot-1d  another color for the last slot of the first box, and back again
//! one-printer ADDRESS slot matte FILE --may slot-1d  another material for it, and back again
//! one-printer ADDRESS slot back FILE --may slot-1d   only back to what FILE says
//! ```
//! `--may` takes `light`, `fans`, `timelapse`, `refill`, `move`, `heat`, `feed`, `slot-1d`, with commas between them. Without it nothing
//! is changed. There is no way to start, send, pause, stop or delete anything with this program: see [`order`]. The list
//! sits under the network part of the crate ([`printers::net::watch`]), so it holds for everything, not only for what is
//! written here. Nothing is changed while the printer works or heats, and no other address is ever contacted.
//!
//! `--keep` leaves a change as it is. `--log FILE` keeps every message in both directions, without names, numbers and addresses that belong to somebody.
//! Creality only so far. `PRINTER_PORTS` holds other ports as JSON, for the stand-ins.

use printers::error::{Error, Kind, Result};
use printers::json::Look;
use printers::model::{Family, Target};
use printers::net::Net;
use printers::net::http::{Http, Login};
use printers::net::stop::Stop;
use printers::net::tls::Trust;
use printers::net::url::Place;
use printers::net::watch::{Out, Watch, Watcher};
use printers::net::ws::{Message, Ws};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::net::IpAddr;
use std::os::unix::fs::OpenOptionsExt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const USAGE: &str = "one-printer ADDRESS read [SECONDS] | watch SECONDS | ask NAME | look PORT PATH | greet | picture NAME FILE | do WHAT VALUE [for SECONDS] | slot record|color|matte|back FILE  [--may light,fans,timelapse,refill,move,heat,feed,slot-1d] [--log FILE]";

/// What may be changed, if it is named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum May {
    Light,
    Fans,
    Timelapse,
    Refill,
    Move,
    Heat,
    Feed,
    Slot1D,
}

const MAY: [(&str, May); 8] = [
    ("light", May::Light),
    ("fans", May::Fans),
    ("timelapse", May::Timelapse),
    ("refill", May::Refill),
    ("move", May::Move),
    ("heat", May::Heat),
    ("feed", May::Feed),
    ("slot-1d", May::Slot1D),
];

/// Questions that change nothing, each with the one form it may have.
fn questions() -> Vec<(&'static str, Value)> {
    vec![
        ("ReqPrinterPara", json!(1)),
        ("spaceInfo", json!(1)),
        ("boxsInfo", json!(1)),
        ("boxConfig", json!(1)),
        ("materialBinStatus", json!({"addr": -1})),
        ("reqMaterials", json!(1)),
        ("nozzleList", json!(1)),
        ("nozzleState", json!(1)),
        ("nozzleFilament", json!(1)),
        ("reqPrintObjects", json!(1)),
        ("reqExcludeObjectImages", json!(1)),
        ("reqGcodeFile", json!(1)),
        ("reqGcodeList", json!(1)),
        ("pFileList", json!(1)),
        ("reqHistory", json!(1)),
        ("reqElapseVideoList", json!(1)),
        ("getToken", json!(1)),
    ]
}

/// Pages that only show something. `PORT PATH`, where a path that ends in `*` may go on.
const PAGES: [(u16, &str); 14] = [
    (80, "/info"),
    (80, "/downloads/*"),
    (443, "/info"),
    (7125, "/server/info"),
    (7125, "/server/config"),
    (7125, "/server/webcams/list"),
    (7125, "/server/files/roots"),
    (7125, "/server/files/list?root=*"),
    (7125, "/machine/update/status"),
    (7125, "/printer/info"),
    (7125, "/printer/objects/list"),
    (7125, "/printer/objects/query?*"),
    (7125, "/printer/gcode/help"),
    (4408, "/"),
];

const GREETING: &str = "/call/webrtc_local";

/// What one order needs, or nothing if this program never sends it. Everything that prints, sends, pauses, stops, deletes,
/// renames, calibrates or answers an error is missing here on purpose. What the printer knows about its spools can only be changed for
/// one slot, and only to what [`spool_1d`] lists.
fn order(key: &str, value: &Value) -> Option<Vec<May>> {
    let switch = || matches!(value.as_i64(), Some(0 | 1));
    let below = |value: &Value, most: f64| value.as_f64().is_some_and(|v| (0.0..=most).contains(&v));
    let need = match key {
        "lightSw" if switch() => vec![May::Light],
        "videoElapse" if switch() => vec![May::Timelapse],
        "fan" | "fanCase" | "fanAuxiliary" if switch() => vec![May::Fans],
        "gcodeCmd" if fan_line(value.as_str()?) => vec![May::Fans],
        // all of its settings at once, or it forgets the others
        "boxConfig" if value.has("autoRefill") && value.as_object()?.values().all(|v| matches!(v.as_i64(), Some(0 | 1))) => {
            vec![May::Refill]
        }
        // finding the start position can warm the nozzle by itself (`g28_ext_temp` in the maker's configuration)
        "autohome" if matches!(value.as_str(), Some("X Y")) => vec![May::Move],
        "autohome" if matches!(value.as_str(), Some("Z")) => vec![May::Move, May::Heat],
        "setPosition" if small_move(value.as_str()?) => vec![May::Move],
        "nozzleTempControl" if below(value, 200.0) => vec![May::Heat],
        "bedTempControl" if below(value.get("val")?, 50.0) => vec![May::Heat],
        "boxTempControl" if below(value, 40.0) => vec![May::Heat],
        "refreshBox" if value.has("boxId") && value.has("materialId") => vec![May::Feed],
        "modifyMaterial" if spool_1d(value) => vec![May::Slot1D],
        "feedInOrOut" if value.has("boxId") && value.has("materialId") => vec![May::Feed, May::Heat],
        _ => return None,
    };
    Some(need)
}

/// What the owner of the printer allowed to be written, and nothing else: the last slot of the first box, as it was or with one other color or
/// with one other material.
fn spool_1d(value: &Value) -> bool {
    const KEYS: [&str; 10] = ["boxId", "color", "id", "maxTemp", "minTemp", "name", "pressure", "rfid", "type", "vendor"];
    let Some(map) = value.as_object() else { return false };
    let near = |key: &str, wanted: f64| map.get(key).and_then(Value::as_f64).is_some_and(|v| (v - wanted).abs() < 1e-6);
    let text = |key: &str| map.get(key).and_then(Value::as_str).unwrap_or_default();
    let spool = match text("rfid") {
        "00001" => text("vendor") == "Generic" && text("name") == "Generic PLA" && near("maxTemp", 240.0),
        "P1003" => text("vendor") == "Polymaker" && text("name") == "Panchroma PLA Matte" && near("maxTemp", 230.0),
        _ => false,
    };
    map.len() == KEYS.len()
        && KEYS.iter().all(|key| map.contains_key(*key))
        && map["boxId"] == 1
        && map["id"] == 3
        && spool
        && text("type") == "PLA"
        && ["#03ddf57", "#02060ff"].contains(&text("color"))
        && near("minTemp", 190.0)
        && near("pressure", 0.04)
}

/// `M106 P0 S80`: one of three fans, not more than half of its power.
fn fan_line(line: &str) -> bool {
    let Some((fan, power)) = line.strip_prefix("M106 P").and_then(|rest| rest.split_once(" S")) else { return false };
    matches!(fan, "0" | "1" | "2") && plain(power).is_some_and(|p| p <= 128.0)
}

/// `Z-5 F600`: one axis, at most 10 mm, as slowly as the maker's page does it.
fn small_move(line: &str) -> bool {
    let Some((way, pace)) = line.split_once(" F") else { return false };
    let Some((axis, mm)) = way.split_at_checked(1) else { return false };
    let pace = match axis {
        "X" | "Y" => pace == "3000",
        "Z" => pace == "600",
        _ => false,
    };
    pace && plain(mm.strip_prefix('-').unwrap_or(mm)).is_some_and(|mm| mm <= 10.0)
}

/// A number with nothing but digits and a point.
fn plain(text: &str) -> Option<f64> {
    (!text.is_empty() && text.len() < 6 && text.bytes().all(|b| b.is_ascii_digit() || b == b'.')).then(|| text.parse().ok())?
}

/// Sits between the crate and the network.
struct Gate {
    ip: IpAddr,
    ports: Vec<u16>,
    may: Vec<May>,
    /// The newest state the printer has told.
    state: Mutex<Value>,
    log: Option<Mutex<File>>,
    start: Instant,
}

fn no(why: impl Into<String>) -> Error {
    Error::new(Kind::Refused).say("This program does not send that.").hint("").detail(why.into())
}

impl Gate {
    fn write(&self, way: &str, what: Value) {
        if let Some(log) = &self.log {
            let line =
                json!({"at": (self.start.elapsed().as_secs_f64() * 1000.0).round() / 1000.0, "way": way, "what": scrub(what, self.ip)});
            let mut log = log.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let _ = writeln!(log, "{line}");
        }
    }

    /// Why nothing may be changed at the moment.
    fn busy(&self) -> Option<String> {
        let state = self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match (state.int("state"), state.int("deviceState")) {
            (Some(0 | 2), None | Some(0)) => {}
            (state, device) => return Some(format!("the printer is not idle (state {state:?}, {device:?})")),
        }
        let warm = ["targetNozzleTemp", "targetBedTemp0", "targetBoxTemp"].into_iter().find(|key| state.num(key).is_some_and(|t| t > 0.0));
        warm.filter(|_| !self.may.contains(&May::Heat)).map(|key| format!("somebody heats it ({key})"))
    }

    fn words(&self, text: &str) -> Result<()> {
        if text == "ok" || text == r#"{"ModeCode":"heart_beat","msg":"alive"}"# {
            return Ok(());
        }
        let value: Value = serde_json::from_str(text).map_err(|e| no(e.to_string()))?;
        let whole = value.as_object().is_some_and(|map| map.len() == 2);
        let Some(params) = value.at("params").as_object().filter(|p| whole && !p.is_empty()) else { return Err(no("unknown form")) };
        let set = match value.raw("method") {
            Some("get") => false,
            Some("set") => true,
            _ => return Err(no("neither a question nor an order")),
        };
        for (key, value) in params {
            if !set {
                if !questions().iter().any(|(name, form)| name == key && form == value) {
                    return Err(no(format!("the question {key} is not on the list")));
                }
                continue;
            }
            let need = order(key, value).ok_or_else(|| no(format!("the order {key} {value} is not on the list")))?;
            if let Some(missing) = need.iter().find(|n| !self.may.contains(n)) {
                let name = MAY.iter().find(|(_, may)| *may == *missing).map_or("", |(name, _)| *name);
                return Err(no(format!("{key} needs --may {name}")));
            }
        }
        self.busy().filter(|_| set).map_or(Ok(()), |why| Err(no(why)))
    }

    fn check(&self, what: Out<'_>) -> Result<()> {
        match what {
            Out::Open(place) => {
                if place.ip() != self.ip {
                    return Err(no("another address"));
                }
                if !self.ports.contains(&place.port()) {
                    return Err(no(format!("port {}", place.port())));
                }
                Ok(())
            }
            Out::Request { file: true, .. } => Err(no("a file")),
            Out::Request { method: "GET", path, body: [], .. } if path == "/" || allowed_page(path) => Ok(()),
            Out::Request { method: "POST", path, .. } if path == GREETING || path.starts_with(&format!("{GREETING}?token=")) => Ok(()),
            Out::Request { method, path, .. } => Err(no(format!("{method} {path}"))),
            Out::Words(text) => self.words(text),
        }
    }
}

fn allowed_page(path: &str) -> bool {
    !path.contains("..")
        && PAGES.iter().any(|(_, page)| match page.strip_suffix('*') {
            Some(start) => path.starts_with(start),
            None => path == *page,
        })
}

impl Watch for Gate {
    fn goes(&self, what: Out<'_>) -> Result<()> {
        let out = self.check(what);
        let words = match what {
            Out::Open(place) => json!({"open": place.port()}),
            Out::Request { method, path, body, .. } => json!({"method": method, "path": path, "bytes": body.len()}),
            Out::Words(text) => serde_json::from_str(text).unwrap_or_else(|_| json!(text)),
        };
        match &out {
            Ok(()) => self.write("out", words),
            Err(e) => self.write("refused", json!({"why": e.detail, "what": words})),
        }
        out
    }

    fn came(&self, from: &str, status: u16, what: &[u8]) {
        let value: Value = serde_json::from_slice(what).unwrap_or_else(|_| match std::str::from_utf8(what) {
            Ok(text) if text.len() <= 200 => json!(text),
            _ => json!({"bytes": what.len()}),
        });
        if from == "ws" {
            let mut state = self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(map) = value.as_object() {
                for key in ["state", "deviceState", "targetNozzleTemp", "targetBedTemp0", "targetBoxTemp"] {
                    if let Some(v) = map.get(key) {
                        state[key] = v.clone();
                    }
                }
            }
        }
        // the greeting of a player has addresses and keys in it
        let value = if from.starts_with(GREETING) { json!({"bytes": what.len()}) } else { value };
        self.write("in", if status == 0 { value } else { json!({"from": from, "status": status, "body": value}) });
    }
}

/// Takes out what belongs to somebody: numbers of the device, names, addresses, and the names of files.
fn scrub(value: Value, ip: IpAddr) -> Value {
    const PRIVATE: [&str; 22] = [
        "mac",
        "macaddress",
        "sn",
        "devicesn",
        "serial",
        "serialnumber",
        "hostname",
        "ssid",
        "ip",
        "ipaddress",
        "address",
        "uuid",
        "instanceid",
        "userid",
        "account",
        "email",
        "tbid",
        "network",
        "did",
        "devicename",
        "nickname",
        "location",
    ];
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, value)| {
                    let low: String = key.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
                    let hide =
                        PRIVATE.contains(&low.as_str()) || ["token", "passw", "ssid", "wifi", "secret"].iter().any(|w| low.contains(w));
                    let empty = value.as_str() == Some("") || value.is_null();
                    (key, if hide && !empty { json!("(left out)") } else { scrub(value, ip) })
                })
                .collect(),
        ),
        Value::Array(list) => Value::Array(list.into_iter().map(|v| scrub(v, ip)).collect()),
        Value::String(text) => json!(files_out(&text.replace(&ip.to_string(), "PRINTER"))),
        other => other,
    }
}

/// `/mnt/UDISK/x/my thing.gcode` becomes `/mnt/UDISK/x/FILE.gcode`, also in the middle of a longer text.
fn files_out(text: &str) -> String {
    const ENDS: [&str; 8] = [".gcode", ".3mf", ".mp4", ".png", ".jpg", ".jpeg", ".stl", ".step"];
    let mut out = String::new();
    for (i, piece) in text.split([':', ';', '?', '\n', '"']).enumerate() {
        if i > 0 {
            let at = piece.as_ptr() as usize - text.as_ptr() as usize;
            out.push_str(&text[at - 1..at]);
        }
        let low = piece.to_lowercase();
        match ENDS.iter().filter_map(|end| low.rfind(end).map(|at| (at, *end))).max() {
            Some((_, end)) => {
                out.push_str(piece.rfind('/').map_or("", |cut| &piece[..=cut]));
                out.push_str("FILE");
                out.push_str(end);
            }
            None => out.push_str(piece),
        }
    }
    out
}

fn main() {
    if let Err(words) = run() {
        eprintln!("{words}");
        std::process::exit(1);
    }
}

struct Tool {
    net: Net,
    target: Target,
    gate: Arc<Gate>,
    /// Leaves a change as it is, for putting back by hand what an earlier run could not.
    keep: bool,
}

/// A connection of our own beside the crate's, for what the crate does not do yet.
struct Talk {
    ws: Ws,
    raw: Value,
}

impl Talk {
    fn open(tool: &Tool) -> Result<Self> {
        let port = tool.target.port("ws", 9999);
        let http = tool.http(port);
        let ws = match Ws::open(&http, "/", Some("wsslicer"), 16 << 20) {
            Err(e) if e.kind == Kind::WrongPrinter => Ws::open(&http, "/", None, 16 << 20)?,
            out => out?,
        };
        let mut out = Self { ws, raw: json!({}) };
        out.ask("ReqPrinterPara")?;
        let end = Instant::now() + Duration::from_secs(10);
        while !out.raw.has("state") {
            if Instant::now() > end {
                return Err(Error::new(Kind::Timeout).detail("no state"));
            }
            out.hear(Duration::from_millis(250))?;
        }
        Ok(out)
    }

    fn ask(&mut self, name: &str) -> Result<()> {
        let form = questions().into_iter().find(|(n, _)| *n == name).ok_or_else(|| no(format!("{name} is not on the list")))?.1;
        let mut params = json!({});
        params[name] = form;
        self.ws.send_text(&json!({"method": "get", "params": params}).to_string())
    }

    /// The fields of the next message, if one comes.
    fn hear(&mut self, wait: Duration) -> Result<Option<Value>> {
        let Some(Message::Text(text)) = self.ws.next(wait)? else { return Ok(None) };
        let Ok(value) = serde_json::from_str::<Value>(&text) else { return Ok(None) };
        if value.raw("ModeCode") == Some("heart_beat") {
            self.ws.send_text("ok")?;
            return Ok(None);
        }
        printers::json::merge(&mut self.raw, value.clone());
        Ok(Some(value))
    }

    fn until(&mut self, wait: Duration, done: impl Fn(&Value) -> bool) -> Result<Option<Duration>> {
        let start = Instant::now();
        while start.elapsed() < wait {
            if done(&self.raw) {
                return Ok(Some(start.elapsed()));
            }
            self.hear(Duration::from_millis(200))?;
        }
        Ok(None)
    }
}

impl Tool {
    fn http(&self, port: u16) -> Http {
        let place = Place { tls: port == 443, host: self.target.address.host.clone(), port: Some(port), path: String::new() };
        Http::new(self.net.clone(), place, Login::None)
    }

    /// What the crate makes of it.
    fn crate_view(&self, time: Duration) -> Result<()> {
        let start = Instant::now();
        let mut link = printers::family::open(&self.target, &self.net)?;
        println!("connected after {} ms", start.elapsed().as_millis());
        let mut shown = String::new();
        let end = Instant::now() + time;
        loop {
            let status = scrub(link.status().json(), self.gate.ip).to_string();
            if status != shown {
                println!("{:>7.1} {status}", start.elapsed().as_secs_f64());
                shown = status;
            }
            if Instant::now() >= end {
                break;
            }
            let wait = link.step()?;
            self.net.stop.wait(wait.min(Duration::from_millis(500)))?;
        }
        println!("info {}", scrub(link.info().json(), self.gate.ip));
        link.close();
        Ok(())
    }

    /// Asks one thing and shows what came within two seconds.
    fn question(&self, name: &str) -> Result<()> {
        let mut talk = Talk::open(self)?;
        // what is still on its way belongs to the greeting
        while talk.hear(Duration::from_millis(400))?.is_some() {}
        let start = Instant::now();
        talk.ask(name)?;
        let mut some = false;
        while start.elapsed() < Duration::from_secs(3) {
            match talk.hear(Duration::from_millis(300)) {
                Ok(Some(value)) => {
                    some = true;
                    let text = scrub(value, self.gate.ip).to_string();
                    let short: String = text.chars().take(1500).collect();
                    println!("{name} {} ms, {} bytes: {short}", start.elapsed().as_millis(), text.len());
                }
                Ok(None) => {}
                Err(e) => {
                    println!("{name}: it hangs up after {} ms ({})", start.elapsed().as_millis(), e.detail);
                    return Ok(());
                }
            }
        }
        if !some {
            println!("{name}: no answer");
        }
        talk.ws.close();
        Ok(())
    }

    fn change(&self, what: &str, value: &str, time: Duration) -> Result<()> {
        let mut talk = Talk::open(self)?;
        if what == "refill" {
            talk.ask("boxConfig")?;
            talk.until(Duration::from_secs(3), |raw| raw.has("boxConfig"))?;
        }
        // `10,-10`: the second order right behind the first
        let mut values = value.split(',');
        let change = Change::read(what, values.next().unwrap_or_default(), &talk.raw)?;
        let more = values.map(|v| Change::read(what, v, &talk.raw)).collect::<Result<Vec<_>>>()?;
        let field = |raw: &Value| change.field.map(|f| raw.at(f).clone()).unwrap_or(Value::Null);
        talk.until(Duration::from_secs(2), |raw| change.field.is_none_or(|f| raw.has(f)))?;
        let before = field(&talk.raw);
        println!("before: {} = {before}", change.field.unwrap_or("(nothing to read)"));
        println!("sends: {}", change.order);
        let back = change.back(&before).filter(|_| !self.keep);
        if let Some(back) = &back {
            println!("puts back: {back}");
        }
        talk.ws.send_text(&json!({"method": "set", "params": change.order}).to_string())?;
        for one in &more {
            println!("sends: {}", one.order);
            talk.ws.send_text(&json!({"method": "set", "params": one.order}).to_string())?;
        }
        let result = self.hold(&mut talk, &change, &before, time);
        if let Some(back) = back {
            // it may be at work just now: then as soon as it is done
            talk.until(Duration::from_secs(90), |_| self.gate.busy().is_none())?;
            // over a fresh connection if this one is gone
            let text = json!({"method": "set", "params": back}).to_string();
            if talk.ws.send_text(&text).is_err() {
                talk = Talk::open(self)?;
                talk.ws.send_text(&text)?;
            }
            let same = talk.until(Duration::from_secs(8), |raw| alike(&field(raw), &before))?;
            println!(
                "back: {} = {} ({})",
                change.field.unwrap_or("-"),
                field(&talk.raw),
                same.map_or("NOT seen".to_owned(), |t| format!("seen after {} ms", t.as_millis()))
            );
        }
        talk.ws.close();
        result
    }

    /// Changes the last slot of the first box and puts it back, or keeps in FILE how everything is.
    fn slot(&self, what: &str, file: &str) -> Result<()> {
        let own = |e: std::io::Error| no(e.to_string());
        if what != "record" && !self.gate.may.contains(&May::Slot1D) {
            return Err(no("slot needs --may slot-1d"));
        }
        let mut talk = Talk::open(self)?;
        if let Some(why) = self.gate.busy() {
            return Err(no(why));
        }
        if let Some(warm) = ["nozzleTemp", "bedTemp0"].into_iter().find(|key| talk.raw.num(key).is_none_or(|t| t > 50.0)) {
            return Err(no(format!("it is not cold ({warm} {})", talk.raw.at(warm))));
        }
        let (now, _) = self.boxes(&mut talk)?;
        if what == "record" {
            let mut out = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(file).map_err(own)?;
            println!("{now}");
            talk.ws.close();
            return writeln!(out, "{now}").map_err(own);
        }
        let record: Value = serde_json::from_slice(&std::fs::read(file).map_err(own)?).map_err(|e| no(e.to_string()))?;
        let spool = spool_of(&record).cloned().ok_or_else(|| no("FILE has no slot 1D"))?;
        // as the maker's page writes it: temperatures with a little more, so that they are never whole numbers
        let was = json!({"boxId": 1, "id": 3, "rfid": spool.at("rfid"), "type": spool.at("type"), "vendor": spool.at("vendor"), "name": spool.at("name"),
            "color": spool.at("color"), "minTemp": spool.num("minTemp").unwrap_or(0.0) + 1e-8, "maxTemp": spool.num("maxTemp").unwrap_or(0.0) + 1e-8, "pressure": spool.at("pressure")});
        let mut new = was.clone();
        match what {
            "color" => new["color"] = json!("#02060ff"),
            "matte" => {
                for (key, value) in [
                    ("rfid", json!("P1003")),
                    ("vendor", json!("Polymaker")),
                    ("name", json!("Panchroma PLA Matte")),
                    ("maxTemp", json!(230.00000001)),
                ] {
                    new[key] = value;
                }
            }
            "back" => {}
            _ => return Err(no("record, color, matte or back")),
        }
        if !spool_1d(&was) || !spool_1d(&new) {
            return Err(no(format!("the slot is not as it was when this was allowed: {was}")));
        }
        if what != "back" {
            let other = differences(&slots_of(&record), &slots_of(&now));
            if !other.is_empty() {
                return Err(no(format!("the slots are not as in FILE any more: {}", other.join("; "))));
            }
            let sent = self.write_slot(&mut talk, &new, &record, "change");
            if let Err(e) = sent {
                println!("change: {e}");
            }
        }
        // until it is back, whatever the line does
        let end = Instant::now() + Duration::from_secs(900);
        loop {
            match self.write_slot(&mut talk, &was, &record, "back") {
                Ok(true) => break,
                Ok(false) => println!("back: not yet as in FILE"),
                Err(e) => println!("back: {e}"),
            }
            if Instant::now() > end {
                return Err(Error::new(Kind::Timeout).say("Slot 1D is NOT as it was.").hint("").detail("gave up after 15 minutes"));
            }
            std::thread::sleep(Duration::from_secs(2));
            // over a fresh connection; the last order may have arrived although its answer did not
            let fresh = Talk::open(self).and_then(|mut fresh| {
                let (now, _) = self.boxes(&mut fresh)?;
                talk = fresh;
                Ok(differences(&slots_of(&record), &slots_of(&now)))
            });
            match fresh {
                Ok(other) if other.is_empty() => {
                    println!("back: it is as in FILE");
                    break;
                }
                Ok(other) => println!("back: still different: {}", other.join("; ")),
                Err(e) => println!("line: {e}"),
            }
        }
        talk.ws.close();
        Ok(())
    }

    /// What the boxes hold, asked for now, and how long the answer took.
    fn boxes(&self, talk: &mut Talk) -> Result<(Value, Duration)> {
        let start = Instant::now();
        talk.ask("boxsInfo")?;
        while start.elapsed() < Duration::from_secs(8) {
            if let Some(boxes) = talk.hear(Duration::from_millis(100))?.filter(|v| v.has("boxsInfo")) {
                return Ok((scrub(boxes.at("boxsInfo").clone(), self.gate.ip), start.elapsed()));
            }
        }
        Err(Error::new(Kind::Timeout).detail("no boxsInfo"))
    }

    /// Writes slot 1D, listens what the printer says by itself, then asks. True if everything is as in `record` afterwards.
    fn write_slot(&self, talk: &mut Talk, order: &Value, record: &Value, name: &str) -> Result<bool> {
        println!("{name}: sends {order}");
        let start = Instant::now();
        talk.ws.send_text(&json!({"method": "set", "params": {"modifyMaterial": order}}).to_string())?;
        let shows = |boxes: &Value| {
            spool_of(boxes).is_some_and(|s| ["rfid", "vendor", "name", "color", "type"].iter().all(|key| s.at(key) == order.at(key)))
        };
        let mut seen = None;
        while start.elapsed() < Duration::from_secs(3) {
            let Some(value) = talk.hear(Duration::from_millis(50))? else { continue };
            let ms = start.elapsed().as_millis();
            let keys: Vec<&str> = value.as_object().into_iter().flatten().map(|(key, _)| key.as_str()).collect();
            if value.has("boxsInfo") {
                let right = shows(value.at("boxsInfo"));
                println!("{name}: {ms} ms, tells the boxes by itself, {}", if right { "as ordered" } else { "not as ordered" });
                if right && seen.is_none() {
                    seen = Some(ms);
                }
            } else {
                println!("{name}: {ms} ms, tells {}", keys.join(" "));
            }
            if value.has("modifyMaterial") || value.has("err") || value.has("code") {
                println!("{name}: {}", scrub(value, self.gate.ip));
            }
        }
        // asked until it shows, for a slow one
        let mut last = self.boxes(talk)?;
        while !shows(&last.0) && start.elapsed() < Duration::from_secs(15) {
            std::thread::sleep(Duration::from_millis(500));
            last = self.boxes(talk)?;
        }
        println!(
            "{name}: shown by itself after {seen:?} ms; when asked (answer in {} ms): {}",
            last.1.as_millis(),
            if shows(&last.0) { "as ordered" } else { "NOT as ordered" }
        );
        println!("{name}: slot 1D is {}", spool_of(&last.0).unwrap_or(&Value::Null));
        let other = differences(record, &last.0);
        println!("{name}: different from FILE: {}", if other.is_empty() { "nothing".to_owned() } else { other.join("; ") });
        Ok(differences(&slots_of(record), &slots_of(&last.0)).is_empty())
    }

    /// Waits until the printer shows it, then as long as was asked for, and ends early when somebody else uses the printer.
    fn hold(&self, talk: &mut Talk, change: &Change, before: &Value, time: Duration) -> Result<()> {
        let now = |raw: &Value| change.field.map(|f| raw.at(f).clone()).unwrap_or(Value::Null);
        let seen = talk.until(Duration::from_secs(8), |raw| !alike(&now(raw), before))?;
        println!("now: {} ({})", now(&talk.raw), seen.map_or("no change seen".into(), |t| format!("seen after {} ms", t.as_millis())));
        let start = Instant::now();
        while start.elapsed() < time {
            if let Some(value) = talk.hear(Duration::from_millis(200))? {
                let text: String = scrub(value, self.gate.ip).to_string().chars().take(400).collect();
                println!("{:>7.2} {text}", start.elapsed().as_secs_f64());
            }
            if talk.raw.int("err.errcode").is_some_and(|code| code != 0) {
                return Err(Error::new(Kind::Refused)
                    .say("The printer reports a problem.")
                    .hint("")
                    .detail(talk.raw.at("err").to_string()));
            }
            if let Some(why) = self.gate.busy().filter(|_| !matches!(change.kind, May::Move | May::Heat | May::Feed)) {
                println!("stops: {why}");
                break;
            }
        }
        Ok(())
    }
}

/// One change, and how it is taken back.
struct Change {
    kind: May,
    order: Value,
    /// Where the printer shows it.
    field: Option<&'static str>,
}

impl Change {
    fn read(what: &str, value: &str, raw: &Value) -> Result<Self> {
        let switch = || match value {
            "on" => Ok(json!(1)),
            "off" => Ok(json!(0)),
            _ => Err(no("on or off")),
        };
        let power = |fan: u8| {
            let percent: f64 = value.parse().map_err(|_| no("percent"))?;
            Ok::<_, Error>(json!({"gcodeCmd": format!("M106 P{fan} S{}", (percent * 2.55).round())}))
        };
        let (kind, order, field) = match what {
            "light" => (May::Light, json!({"lightSw": switch()?}), Some("lightSw")),
            "timelapse" => (May::Timelapse, json!({"videoElapse": switch()?}), Some("videoElapse")),
            "fan-part" => (May::Fans, power(0)?, Some("modelFanPct")),
            "fan-case" => (May::Fans, power(1)?, Some("caseFanPct")),
            "fan-side" => (May::Fans, power(2)?, Some("auxiliaryFanPct")),
            "refill" => {
                let mut all = raw.at("boxConfig").clone();
                if !all.has("autoRefill") {
                    return Err(no("the printer does not tell how its boxes are set"));
                }
                all["autoRefill"] = switch()?;
                (May::Refill, json!({"boxConfig": all}), Some("boxConfig.autoRefill"))
            }
            "home" => (May::Move, json!({"autohome": if value == "xy" { "X Y" } else { "Z" }}), Some("curPosition")),
            "move-x" => (May::Move, json!({"setPosition": format!("X{value} F3000")}), Some("curPosition")),
            "move-y" => (May::Move, json!({"setPosition": format!("Y{value} F3000")}), Some("curPosition")),
            "move-z" => (May::Move, json!({"setPosition": format!("Z{value} F600")}), Some("curPosition")),
            "read-spool" => {
                let (unit, place) = value
                    .split_once('-')
                    .and_then(|(u, p)| Some((u.parse::<i64>().ok()?, p.parse::<i64>().ok()?)))
                    .ok_or_else(|| no("UNIT-PLACE"))?;
                (May::Feed, json!({"refreshBox": {"boxId": unit, "materialId": place}}), None)
            }
            _ => return Err(no("light, timelapse, fan-part, fan-case, fan-side, refill, home, move-x, move-y, move-z or read-spool")),
        };
        Ok(Self { kind, order, field })
    }

    fn back(&self, before: &Value) -> Option<Value> {
        let number = before.as_f64().or_else(|| before.as_str()?.parse().ok());
        let (key, value) = self.order.as_object()?.iter().next()?;
        Some(match (self.kind, key.as_str()) {
            (May::Light | May::Timelapse, key) => json!({key: i64::from(number? != 0.0)}),
            (May::Refill, _) => {
                let mut all = value.clone();
                all["autoRefill"] = json!(i64::from(number? != 0.0));
                json!({"boxConfig": all})
            }
            (May::Fans, _) => {
                let line = value.as_str()?;
                // what the printer shows is percent of what it was asked for
                json!({"gcodeCmd": format!("{}S{}", &line[..line.rfind('S')?], (number.unwrap_or(0.0) * 2.55).round())})
            }
            _ => return None,
        })
    }
}

/// The slot this program may write to.
fn spool_of(boxes: &Value) -> Option<&Value> {
    let first = boxes.list("materialBoxs").iter().find(|b| b.int("id") == Some(1))?;
    first.list("materials").iter().find(|s| s.int("id") == Some(3))
}

/// Everything about the spools, without the air in the boxes.
fn slots_of(boxes: &Value) -> Value {
    let all: Vec<Value> = boxes.list("materialBoxs").iter().map(|b| json!({"id": b.at("id"), "materials": b.at("materials")})).collect();
    json!({"boxes": all, "same": boxes.at("same_material"), "match": boxes.at("colorMatch"), "enable": boxes.at("enable")})
}

/// Each field that is not the same, with its place.
fn differences(a: &Value, b: &Value) -> Vec<String> {
    fn walk(at: &str, a: &Value, b: &Value, out: &mut Vec<String>) {
        match (a, b) {
            (Value::Object(x), Value::Object(y)) => {
                let keys: std::collections::BTreeSet<&String> = x.keys().chain(y.keys()).collect();
                for key in keys {
                    walk(&format!("{at}/{key}"), x.get(key).unwrap_or(&Value::Null), y.get(key).unwrap_or(&Value::Null), out);
                }
            }
            (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
                for (i, (x, y)) in x.iter().zip(y).enumerate() {
                    walk(&format!("{at}/{i}"), x, y, out);
                }
            }
            _ if a == b || a.as_f64().zip(b.as_f64()).is_some_and(|(a, b)| a == b) => {}
            _ => out.push(format!("{at}: {a} -> {b}")),
        }
    }
    let mut out = Vec::new();
    walk("", a, b, &mut out);
    out
}

/// Numbers come as numbers or as texts.
fn alike(a: &Value, b: &Value) -> bool {
    let number = |v: &Value| v.as_f64().or_else(|| v.as_str()?.parse().ok()).or_else(|| v.as_bool().map(f64::from));
    match (number(a), number(b)) {
        // a power comes back rounded, a switch does not
        (Some(a), Some(b)) if a > 1.0 && b > 1.0 => (a - b).abs() < 2.5,
        (Some(a), Some(b)) => a == b,
        _ => a == b,
    }
}

fn run() -> std::result::Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut option = |name: &str| {
        args.iter().position(|a| a == name).map(|at| {
            args.remove(at);
            if at < args.len() { args.remove(at) } else { String::new() }
        })
    };
    let (may, log) = (option("--may"), option("--log"));
    let may = may
        .iter()
        .flat_map(|m| m.split(','))
        .map(|name| MAY.iter().find(|(n, _)| *n == name).map(|(_, may)| *may).ok_or(format!("--may {name}?")))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let arg = |i: usize| args.get(i).cloned().ok_or(USAGE.to_owned());
    let ip: IpAddr = arg(0)?.parse().map_err(|_| "The address has to be a plain IP address.".to_owned())?;
    let ports: BTreeMap<String, u16> =
        std::env::var("PRINTER_PORTS").ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    let log = match log {
        Some(path) => {
            Some(Mutex::new(std::fs::OpenOptions::new().append(true).create(true).mode(0o600).open(path).map_err(|e| e.to_string())?))
        }
        None => None,
    };
    let doors = if ports.is_empty() { vec![80, 443, 8000, 9999, 7125, 4408] } else { ports.values().copied().collect() };
    let gate = Arc::new(Gate { ip, ports: doors, may, state: Mutex::new(json!({})), log, start: Instant::now() });
    let mut net = Net::new("printer", Trust::in_memory(), Stop::default());
    net.home = true;
    net.watch = Watcher(Some(gate.clone()));
    let address = Place { tls: false, host: ip.to_string(), port: None, path: String::new() };
    let target = Target { id: "printer".into(), family: Family::Creality, address, login: Default::default(), unit: String::new(), ports };
    let keep = args.iter().any(|a| a == "--keep");
    let tool = Tool { net, target, gate, keep };
    let seconds =
        |i: usize, usual: u64| args.get(i).map_or(Ok(usual), |s| s.parse::<u64>().map_err(|_| USAGE.to_owned())).map(Duration::from_secs);
    let words = |e: Error| e.to_string();
    match arg(1)?.as_str() {
        "read" => {
            tool.crate_view(seconds(2, 5)?).map_err(words)?;
            for (name, _) in questions().into_iter().filter(|(name, _)| *name != "getToken") {
                tool.question(name).map_err(words)?;
            }
            Ok(())
        }
        "watch" => tool.crate_view(seconds(2, 30)?).map_err(words),
        "ask" => tool.question(&arg(2)?).map_err(words),
        "look" => {
            let (port, path) = (arg(2)?.parse().map_err(|_| USAGE.to_owned())?, arg(3)?);
            if !PAGES.iter().any(|(p, _)| *p == port) {
                return Err("not on the list".into());
            }
            let start = Instant::now();
            let reply = tool.http(port).get(&path).max(8 << 20).send().map_err(words)?;
            eprintln!("HTTP {} after {} ms, {} bytes", reply.status, start.elapsed().as_millis(), reply.body.len());
            match reply.json() {
                Ok(value) => println!("{}", scrub(value, ip)),
                Err(_) => println!("{}", files_out(&reply.text()).chars().take(600).collect::<String>()),
            }
            Ok(())
        }
        "picture" => {
            let (name, file) = (arg(2)?, arg(3)?);
            let reply = tool.http(80).get(&format!("/downloads/{name}")).max(256 << 20).send().and_then(|r| r.good()).map_err(words)?;
            let mut out = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(file).map_err(|e| e.to_string())?;
            out.write_all(&reply.body).map_err(|e| e.to_string())
        }
        "greet" => {
            let mut offer = String::new();
            std::io::stdin().take(200_000).read_to_string(&mut offer).map_err(|e| e.to_string())?;
            let mut link = printers::family::open(&tool.target, &tool.net).map_err(words)?;
            let start = Instant::now();
            let answer = link.camera(tool.net.clone()).and_then(|camera| camera.greet(&offer)).map_err(words);
            link.close();
            eprintln!("answer after {} ms", start.elapsed().as_millis());
            print!("{}", answer?);
            Ok(())
        }
        "do" => {
            let time = if args.get(4).is_some_and(|a| a == "for") { seconds(5, 0)? } else { Duration::ZERO };
            tool.change(&arg(2)?, &arg(3)?, time).map_err(words)
        }
        "slot" => tool.slot(&arg(2)?, &arg(3)?).map_err(words),
        _ => Err(USAGE.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gate(may: &[May]) -> Gate {
        let state = json!({"state": 0, "deviceState": 0, "targetNozzleTemp": 0, "targetBedTemp0": 0});
        Gate {
            ip: "127.0.0.1".parse().unwrap(),
            ports: vec![9999],
            may: may.to_vec(),
            state: Mutex::new(state),
            log: None,
            start: Instant::now(),
        }
    }

    fn set(gate: &Gate, params: Value) -> bool {
        gate.goes(Out::Words(&json!({"method": "set", "params": params}).to_string())).is_ok()
    }

    const ALL: [May; 8] = [May::Light, May::Fans, May::Timelapse, May::Refill, May::Move, May::Heat, May::Feed, May::Slot1D];

    fn generic() -> Value {
        json!({"boxId": 1, "id": 3, "rfid": "00001", "type": "PLA", "vendor": "Generic", "name": "Generic PLA", "color": "#03ddf57", "minTemp": 190.00000001, "maxTemp": 240.00000001, "pressure": 0.04})
    }

    #[test]
    fn only_one_slot_and_only_what_was_allowed() {
        let with = |changes: &[(&str, Value)]| {
            let mut out = generic();
            for (key, value) in changes {
                out[*key] = value.clone();
            }
            json!({"modifyMaterial": out})
        };
        let matte = [
            ("rfid", json!("P1003")),
            ("vendor", json!("Polymaker")),
            ("name", json!("Panchroma PLA Matte")),
            ("maxTemp", json!(230.00000001)),
        ];
        let gate = gate(&[May::Slot1D]);
        for fine in [with(&[]), with(&[("color", json!("#02060ff"))]), with(&matte)] {
            assert!(set(&gate, fine.clone()), "{fine}");
            assert!(!set(&self::gate(&ALL[..7]), fine.clone()), "{fine} without its word");
        }
        for (key, value) in [
            ("id", json!(0)),
            ("id", json!(2)),
            ("boxId", json!(0)),
            ("boxId", json!(2)),
            ("color", json!("#0ffffff")),
            ("rfid", json!("")),
            ("rfid", json!("P1003")),
            ("type", json!("ABS")),
            ("name", json!("")),
            ("vendor", json!("Polymaker")),
            ("minTemp", json!(0)),
            ("maxTemp", json!(300)),
            ("pressure", json!(1)),
            ("boxType", json!(0)),
        ] {
            assert!(!set(&gate, with(&[(key, value.clone())])), "{key} {value}");
        }
        let mut less = generic();
        less.as_object_mut().unwrap().remove("pressure");
        assert!(!set(&gate, json!({"modifyMaterial": less})));
        assert!(!set(&gate, json!({"modifyMaterial": generic(), "lightSw": 1})));
    }

    #[test]
    fn differences_have_a_place() {
        let (a, b) = (json!({"x": [{"c": 1, "d": 2}], "y": 1}), json!({"x": [{"c": 1.0, "d": 3}], "z": 1}));
        assert_eq!(differences(&a, &b), ["/x/0/d: 2 -> 3", "/y: 1 -> null", "/z: null -> 1"]);
        assert!(differences(&a, &a).is_empty());
    }

    #[test]
    fn what_prints_sends_or_deletes_never_goes_out() {
        let gate = gate(&ALL);
        for params in [
            json!({"opGcodeFile": "printprt:/mnt/UDISK/printer_data/gcodes/a.gcode"}),
            json!({"opGcodeFile": "deleteprt:/mnt/UDISK/printer_data/gcodes/a.gcode"}),
            json!({"multiColorPrint": {"gcode": "/a.gcode"}}),
            json!({"colorMatch": {"path": "/a.gcode", "list": []}}),
            json!({"pause": 1}),
            json!({"pause": 0}),
            json!({"stop": 1}),
            json!({"deleteLocalFiles": ["a"]}),
            json!({"deleteHistory": 1}),
            json!({"ctrlVideoFiles": {"cmd": "remove"}}),
            json!({"modifyMaterial": {"id": 1}}),
            json!({"hostname": "x"}),
            json!({"enableSelfTest": 1}),
            json!({"cleanErr": 1}),
            json!({"errorHandling": 0}),
            json!({"repoPlrStatus": 1}),
            json!({"autoDry": 1}),
            json!({"dryBox": {"addr": 1}}),
            json!({"replaceCutter": 1}),
            json!({"setFeedratePct": 100}),
            json!({"gcodeCmd": "G28"}),
            json!({"gcodeCmd": "M106 P0 S255"}),
            json!({"gcodeCmd": "M106 P0 S10\nG28"}),
            json!({"gcodeCmd": "M106 P3 S10"}),
            json!({"gcodeCmd": "M104 S200"}),
            json!({"setPosition": "Z-11 F600"}),
            json!({"setPosition": "X5 F9000"}),
            json!({"setPosition": "X5 F3000\nG1 E5"}),
            json!({"autohome": "X Y Z"}),
            json!({"nozzleTempControl": 300}),
            json!({"lightSw": 2}),
            json!({"lightSw": 1, "stop": 1}),
            json!({}),
        ] {
            assert!(!set(&gate, params.clone()), "{params}");
        }
        for text in ["", "G28", "[]", r#"{"method":"do","params":{"lightSw":1}}"#, r#"{"method":"set","params":{"lightSw":1},"more":1}"#] {
            assert!(gate.goes(Out::Words(text)).is_err(), "{text}");
        }
    }

    #[test]
    fn each_change_needs_its_word() {
        for (params, need) in [
            (json!({"lightSw": 1}), vec![May::Light]),
            (json!({"gcodeCmd": "M106 P1 S77"}), vec![May::Fans]),
            (json!({"fanCase": 1}), vec![May::Fans]),
            (json!({"videoElapse": 0}), vec![May::Timelapse]),
            (json!({"boxConfig": {"autoRefill": 0, "cAutoFeed": 1}}), vec![May::Refill]),
            (json!({"autohome": "X Y"}), vec![May::Move]),
            (json!({"autohome": "Z"}), vec![May::Move, May::Heat]),
            (json!({"setPosition": "Z-5 F600"}), vec![May::Move]),
            (json!({"nozzleTempControl": 60}), vec![May::Heat]),
            (json!({"bedTempControl": {"num": 0, "val": 40}}), vec![May::Heat]),
            (json!({"refreshBox": {"boxId": 1, "materialId": 0}}), vec![May::Feed]),
            (json!({"feedInOrOut": {"boxId": 1, "materialId": 0, "isFeed": 1}}), vec![May::Feed, May::Heat]),
        ] {
            assert!(set(&gate(&need), params.clone()), "{params}");
            assert!(!set(&gate(&[]), params.clone()), "{params}");
            for missing in &need {
                let others: Vec<May> = ALL.into_iter().filter(|m| m != missing).collect();
                assert!(!set(&gate(&others), params.clone()), "{params} without {missing:?}");
            }
        }
    }

    #[test]
    fn nothing_is_changed_while_it_works_or_somebody_heats_it() {
        let gate = gate(&[May::Light]);
        assert!(set(&gate, json!({"lightSw": 1})));
        for (told, fine) in [
            (json!({"state": 1}), false),
            (json!({"state": 2}), true),
            (json!({"state": 5}), false),
            (json!({"state": 2, "deviceState": 7}), false),
            (json!({"deviceState": 0, "targetNozzleTemp": 200}), false),
            (json!({"targetNozzleTemp": 0}), true),
        ] {
            gate.came("ws", 0, told.to_string().as_bytes());
            assert_eq!(set(&gate, json!({"lightSw": 1})), fine, "{told}");
        }
        // a printer that has told nothing yet
        *gate.state.lock().unwrap() = json!({});
        assert!(!set(&gate, json!({"lightSw": 1})));
    }

    #[test]
    fn only_this_printer_and_only_pages_that_show() {
        let gate = gate(&ALL);
        let open = |place: &str| gate.goes(Out::Open(place.parse().unwrap())).is_ok();
        assert!(open("127.0.0.1:9999") && !open("127.0.0.1:22") && !open("127.0.0.2:9999") && !open("8.8.8.8:9999"));
        let ask = |method: &str, path: &str, body: &[u8], file: bool| gate.goes(Out::Request { method, path, body, file }).is_ok();
        assert!(
            ask("GET", "/info", b"", false)
                && ask("GET", "/printer/objects/query?box", b"", false)
                && ask("POST", "/call/webrtc_local", b"x", false)
        );
        assert!(
            !ask("POST", "/upload/a.gcode", b"", true) && !ask("POST", "/call/webrtc_local", b"", true) && !ask("GET", "/info", b"", true)
        );
        assert!(
            !ask("POST", "/printer/gcode/script?script=G28", b"", false) && !ask("GET", "/printer/gcode/script?script=G28", b"", false)
        );
        assert!(
            !ask("GET", "/downloads/../etc/passwd", b"", false)
                && !ask("DELETE", "/info", b"", false)
                && !ask("GET", "/machine/reboot", b"", false)
        );
    }

    #[test]
    fn what_belongs_to_somebody_stays_out_of_the_log() {
        let ip = "192.168.1.20".parse().unwrap();
        let told = json!({"hostname": "K2Plus-1234", "deviceSn": "123", "mac": "AA", "videoToken": "t", "ssid": "Home", "materialBoxName": "MF003", "name": "Hyper PLA", "model": "F008", "printFileName": "/mnt/UDISK/printer_data/gcodes/my secret thing.stl_PLA.gcode", "url": "http://192.168.1.20/x", "list": "/usr/data:my thing.gcode:12:0:17;/usr/data:b c.gcode:1", "empty": {"ssid": ""}});
        let text = scrub(told, ip).to_string();
        for bad in ["1234", "123\"", "AA", "\"t\"", "Home", "secret", "192.168", "my thing", "b c"] {
            assert!(!text.contains(bad), "{bad}: {text}");
        }
        for good in [
            "MF003",
            "Hyper PLA",
            "F008",
            "/mnt/UDISK/printer_data/gcodes/FILE.gcode",
            "http://PRINTER/x",
            "/usr/data:FILE.gcode:12:0:17;/usr/data:FILE.gcode:1",
            "\"ssid\":\"\"",
        ] {
            assert!(text.contains(good), "{good}: {text}");
        }
    }

    #[test]
    fn a_switch_that_changed_is_noticed() {
        assert!(!alike(&json!(0), &json!(1)) && !alike(&json!("1"), &json!(0)) && alike(&json!("1"), &json!(1)));
        assert!(alike(&json!(30), &json!(31)) && !alike(&json!(30), &json!(0)) && !alike(&Value::Null, &json!(0)));
    }

    #[test]
    fn changes_are_taken_back() {
        let raw = json!({"boxConfig": {"autoRefill": 1, "cAutoFeed": 1}});
        let back = |what: &str, value: &str, before: Value| Change::read(what, value, &raw).unwrap().back(&before);
        assert_eq!(back("light", "on", json!(0)), Some(json!({"lightSw": 0})));
        assert_eq!(back("fan-part", "30", json!("0")), Some(json!({"gcodeCmd": "M106 P0 S0"})));
        assert_eq!(back("fan-side", "30", json!(40)), Some(json!({"gcodeCmd": "M106 P2 S102"})));
        assert_eq!(back("refill", "off", json!(1)), Some(json!({"boxConfig": {"autoRefill": 1, "cAutoFeed": 1}})));
        // not known how it was: better not to guess
        assert_eq!(back("light", "on", Value::Null), None);
        assert_eq!(Change::read("fan-case", "30", &raw).unwrap().order, json!({"gcodeCmd": "M106 P1 S77"}));
    }
}
