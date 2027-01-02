//! Printers with Klipper and Moonraker: self-built ones, Voron, Sovol, QIDI, Snapmaker U1, Creality K2 and opened K1.
//!
//! One WebSocket with JSON-RPC for everything but files. If a key is needed it is only sent to the address the person gave.

use super::{Layout, Link, LocalFile, Sent, Uploader, plain_letter, safe_name, wrong_sort};
use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::json::{self, Look};
use crate::model::{
    Action, Air, CameraKind, Can, Filled, Heat, Info, Job, Options, Problem, Reports, Slot, State, Status, Storage, Target, UnitNow,
};
use crate::net::Net;
use crate::net::http::{Feed, Http, Login, Reply};
use crate::net::url::Place;
use crate::net::ws::{Message, Ws};
use crate::parts::{self, Plan};
use crate::secret::Secret;
use crate::spoolman::{self, Ask};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const PORT: u16 = 7125;
const MESSAGE_MAX: usize = 16 << 20;

pub struct Moonraker {
    net: Net,
    http: Http,
    login: crate::model::Login,
    ws: Ws,
    number: u64,
    /// The newest value of every Klipper object asked for.
    raw: Value,
    /// What was asked once: names of objects, names of filaments, cameras, details of the current file.
    facts: Facts,
    info: Info,
    status: Status,
    probed: Option<Instant>,
    /// Klipper came back and has to be asked again.
    fresh: bool,
    looked: Instant,
    camera_port: Option<u16>,
}

/// Things that do not change by themselves.
#[derive(Default)]
struct Facts {
    klippy: String,
    message: String,
    chamber: Option<String>,
    cameras: Vec<Value>,
    file: String,
    details: Value,
    lanes: Value,
    qidi: Names,
    free: Option<u64>,
    /// How far the head can go: left, front, right, back.
    area: Option<[f32; 4]>,
    /// Creality's own Klipper with its filament box.
    creality: bool,
    /// Moonraker reports to a Spoolman.
    spool: Option<Reports>,
    /// It measures its plate.
    mesh: bool,
}

/// QIDI's own list of colors and materials.
#[derive(Debug, Default, PartialEq)]
pub struct Names {
    colors: BTreeMap<i64, String>,
    materials: BTreeMap<i64, String>,
}

/// Signs in where needed and finds the right door.
fn door(target: &Target, net: &Net) -> Result<Http> {
    let given = &target.address;
    let ports: Vec<(bool, u16)> = match given.port {
        Some(port) => vec![(given.tls, port)],
        None if given.tls => vec![(true, target.port("https", 443)), (true, target.port("moonraker_tls", 7130))],
        // 4408 is the web page of Creality's own Fluidd
        None => vec![(false, target.port("moonraker", PORT)), (false, target.port("fluidd", 4408)), (false, target.port("http", 80))],
    };
    let mut problem = None;
    for (tls, port) in ports {
        let place = Place { tls, port: Some(port), ..given.clone() };
        let mut http = Http::new(net.clone(), place, login(target));
        let reply = match http.get("/server/info").send() {
            Ok(reply) => reply,
            Err(e) if matches!(e.kind, Kind::Canceled | Kind::Certificate) => return Err(e),
            Err(e) => {
                problem.get_or_insert(e);
                continue;
            }
        };
        if let Some(place) = &reply.moved {
            http.place = place.clone();
        }
        if matches!(reply.status, 401 | 403) {
            return if target.login.user.is_empty() { Err(no_key(&reply)) } else { log_in(http, &target.login) };
        }
        match reply.good().and_then(|r| r.json()) {
            Ok(value) if value.at("result").has("klippy_state") || value.at("result").has("moonraker_version") => return Ok(http),
            Ok(_) => problem = Some(not_moonraker("other JSON")),
            Err(e) => problem = Some(not_moonraker(&e.detail)),
        }
    }
    Err(problem.unwrap_or_default())
}

fn not_moonraker(why: &str) -> Error {
    Error::new(Kind::WrongPrinter).say("Moonraker does not answer at this address.").detail(why.to_owned())
}

fn no_key(reply: &Reply) -> Error {
    Error::new(Kind::Secret)
        .say("Moonraker wants to know who you are.")
        .hint("Type in the API key (shown in the settings of Mainsail and Fluidd), or a user name and password.")
        .detail(format!("HTTP {}", reply.status))
}

fn login(target: &Target) -> Login {
    Login::Header("X-Api-Key", target.login.key.clone())
}

/// Swaps name and password for a pass that is good for an hour.
fn log_in(mut http: Http, login: &crate::model::Login) -> Result<Http> {
    let body = json!({"username": login.user, "password": login.password.expose()});
    let reply = http.post("/access/login").unsigned().json(&body).send()?;
    if !reply.ok() {
        return Err(if matches!(reply.status, 400 | 401 | 403 | 404) {
            Error::new(Kind::Secret).say("Moonraker does not know this user name or password.").detail(format!("HTTP {}", reply.status))
        } else {
            reply.error()
        });
    }
    let answer = reply.json()?;
    let pass = answer.raw("result.token").ok_or_else(|| Error::new(Kind::Protocol).detail("no pass in the answer"))?;
    http.login = Login::Header("Authorization", Secret::new(format!("Bearer {pass}")));
    Ok(http)
}

impl Moonraker {
    pub fn open(target: &Target, net: &Net) -> Result<Self> {
        let http = door(target, net)?;
        let ws = Ws::open(&http, "/websocket", None, MESSAGE_MAX)
            .map_err(|e| if e.kind == Kind::Secret { e.say("Moonraker wants to know who you are.") } else { e })?;
        let mut out = Self {
            net: net.clone(),
            login: target.login.clone(),
            info: Info { web: Place { port: None, path: String::new(), ..http.place.clone() }.text(), ..Info::default() },
            http,
            ws,
            number: 0,
            raw: json!({}),
            facts: Facts::default(),
            status: Status::default(),
            probed: None,
            fresh: false,
            looked: Instant::now(),
            camera_port: target.ports.get("camera").copied(),
        };
        out.greet()?;
        out.learn()?;
        Ok(out)
    }

    fn greet(&mut self) -> Result<()> {
        let (name, version) = self.net.client.split_once('/').unwrap_or((&self.net.client, "1"));
        let mut who = json!({"client_name": name, "version": version, "type": "other", "url": "none"});
        match &self.http.login {
            Login::Header("Authorization", pass) => {
                who["access_token"] = json!(pass.expose().trim_start_matches("Bearer "));
            }
            Login::Header(_, key) if !key.is_empty() => who["api_key"] = json!(key.expose()),
            _ => {}
        }
        match self.call("server.connection.identify", who) {
            // older versions do not know this
            Err(e) if e.kind == Kind::Secret || e.broke_link() => Err(e),
            _ => Ok(()),
        }
    }

    /// Asks everything that has to be known once, and for a report of every change.
    fn learn(&mut self) -> Result<()> {
        self.fresh = false;
        let server = self.call("server.info", json!({}))?;
        self.facts.klippy = server.text("klippy_state").unwrap_or_default();
        self.facts.spool = None;
        if server.list("components").iter().any(|c| c == "spoolman")
            && let Ok(spools) = self.maybe("server.spoolman.status", json!({}))?
        {
            self.facts.spool =
                Some(Reports { number: spools.at("spool_id").as_i64(), connected: spools.flag("spoolman_connected") == Some(true) });
        }
        if let Ok(printer) = self.maybe("printer.info", json!({}))? {
            self.info.name = printer.text("hostname").unwrap_or_default();
            self.info.firmware = printer.text("software_version").unwrap_or_default();
            self.facts.message = printer.raw("state_message").and_then(|m| m.lines().next()).map(json::clean).unwrap_or_default();
        }
        if let Ok(list) = self.maybe("server.webcams.list", json!({}))? {
            self.facts.cameras = list.list("webcams").iter().filter(|c| c.flag("enabled") != Some(false)).take(8).cloned().collect();
        }
        self.look_at_storage()?;
        if self.facts.klippy == "ready" {
            let list = self.call("printer.objects.list", json!({}))?;
            let objects: Vec<&str> = list.list("objects").iter().filter_map(Value::as_str).take(5000).collect();
            self.facts.chamber = chamber(&objects);
            self.model(&objects);
            self.facts.mesh = objects.contains(&"bed_mesh");
            self.look_at_boxes(&objects)?;
            let mut wanted = json!({});
            for name in wanted_objects(&objects, self.facts.chamber.as_deref()) {
                wanted[name] = Value::Null;
            }
            let first = self.call("printer.objects.subscribe", json!({"objects": wanted}))?;
            self.raw = json!({});
            json::merge(&mut self.raw, first.at("status").clone());
            self.facts.area = None;
            if objects.contains(&"exclude_object") {
                // asked once and not watched: the position in it changes all the time
                let wanted = json!({"objects": {"toolhead": ["axis_minimum", "axis_maximum"]}});
                let head = self.maybe("printer.objects.query", wanted)?.unwrap_or(Value::Null);
                self.facts.area = parts::area(head.at("status.toolhead"));
            }
        }
        self.look_at_file()?;
        self.refresh();
        Ok(())
    }

    fn model(&mut self, objects: &[&str]) {
        let has = |name: &str| objects.contains(&name);
        self.facts.creality = has("box") && has("filament_rack");
        self.info.model = if self.facts.creality {
            "Creality with CFS".into()
        } else if has("print_task_config") && has("filament_detect") {
            "Snapmaker U1".into()
        } else if objects.iter().any(|o| o.starts_with("box_stepper ")) {
            "QIDI".into()
        } else {
            "Klipper".into()
        };
    }

    fn look_at_storage(&mut self) -> Result<()> {
        self.looked = Instant::now();
        if let Ok(folder) = self.maybe("server.files.get_directory", json!({"path": "gcodes"}))? {
            self.facts.free = folder.int("disk_usage.free").and_then(|f| u64::try_from(f).ok());
        }
        Ok(())
    }

    /// Filament boxes of several makers keep their contents in different places.
    fn look_at_boxes(&mut self, objects: &[&str]) -> Result<()> {
        if let Ok(lanes) = self.maybe("server.database.get_item", json!({"namespace": "lane_data"}))? {
            self.facts.lanes = lanes.at("value").clone();
        }
        if objects.iter().any(|o| o.starts_with("box_stepper ")) && self.facts.qidi == Names::default() {
            let reply = self.http.get("/server/files/config/officiall_filas_list.cfg").send();
            if let Ok(reply) = reply.and_then(Reply::good) {
                self.facts.qidi = names(&reply.text());
            }
        }
        Ok(())
    }

    /// The slicer's own estimate for the file that is printing.
    fn look_at_file(&mut self) -> Result<()> {
        let file = self.raw.raw("print_stats.filename").unwrap_or_default().to_owned();
        if file == self.facts.file {
            return Ok(());
        }
        self.facts.details = if file.is_empty() {
            Value::Null
        } else {
            self.maybe("server.files.metadata", json!({"filename": file}))?.unwrap_or(Value::Null)
        };
        self.facts.file = file;
        Ok(())
    }

    fn refresh(&mut self) {
        self.status = status(&self.raw, &self.facts);
    }

    /// Asks a question whose failure does not matter; only a broken connection does.
    fn maybe(&mut self, method: &str, params: Value) -> Result<Result<Value>> {
        match self.call(method, params) {
            Err(e) if e.broke_link() && e.kind != Kind::Unsupported => Err(e),
            out => Ok(out),
        }
    }

    fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        let wait = self.net.limits.reply;
        self.call_or(method, params, wait, |_| false)?.ok_or_else(|| Error::new(Kind::Timeout).detail(format!("no answer to {method}")))
    }

    /// Asks and waits for the answer. `Ok(None)`: no answer yet, but `done` became true or the time is over.
    fn call_or(&mut self, method: &str, params: Value, wait: Duration, done: impl Fn(&Status) -> bool) -> Result<Option<Value>> {
        self.number += 1;
        let number = self.number;
        self.ws.send_text(&json!({"jsonrpc": "2.0", "method": method, "params": params, "id": number}).to_string())?;
        let end = Instant::now() + wait;
        while let Some(left) = end.checked_duration_since(Instant::now()).filter(|t| !t.is_zero()) {
            if let Some(value) = self.hear(left.min(Duration::from_millis(250)))?
                && value.at("id").as_u64() == Some(number)
            {
                return if value.has("error") { Err(refusal(value.at("error"))) } else { Ok(Some(value.at("result").clone())) };
            }
            if done(&self.status) {
                break;
            }
        }
        Ok(None)
    }

    /// Takes in one message; returns it if it answers a question.
    fn hear(&mut self, wait: Duration) -> Result<Option<Value>> {
        let text = match self.ws.next(wait)? {
            Some(Message::Text(text)) => text,
            Some(Message::Binary(_)) | None => return Ok(None),
        };
        self.probed = None;
        let Ok(value) = json::parse(text.as_bytes()) else { return Ok(None) };
        match value.raw("method") {
            Some("notify_status_update") => {
                json::merge(&mut self.raw, value.at("params.0").clone());
                self.refresh();
            }
            Some("notify_klippy_ready") => self.fresh = true,
            Some(state @ ("notify_klippy_shutdown" | "notify_klippy_disconnected")) => {
                self.facts.klippy = state.trim_start_matches("notify_klippy_").to_owned();
                self.facts.message.clear();
                self.refresh();
                self.fresh = state == "notify_klippy_shutdown";
            }
            Some("notify_active_spool_set") => {
                if let Some(spool) = &mut self.facts.spool {
                    spool.number = value.at("params.0.spool_id").as_i64();
                }
                self.refresh();
            }
            Some("notify_spoolman_status_changed") => {
                if let Some(spool) = &mut self.facts.spool {
                    spool.connected = value.flag("params.0.spoolman_connected") == Some(true);
                }
                self.refresh();
            }
            Some("notify_filelist_changed" | "notify_webcams_changed") => {}
            _ => return Ok(Some(value)),
        }
        Ok(None)
    }
}

/// An error in an answer.
fn refusal(error: &Value) -> Error {
    let words = error.text("message").unwrap_or_default();
    let kind = match error.int("code") {
        Some(401 | 403) => Kind::Secret,
        Some(404) => Kind::NotFound,
        Some(503) => Kind::Busy,
        Some(-32601) => Kind::Unsupported,
        _ => Kind::Refused,
    };
    let lower = words.to_lowercase();
    let mut out = Error::new(if lower.contains("unauthorized") { Kind::Secret } else { kind });
    if lower.contains("must home") {
        out = out.say("The printer has to go home first.").hint("Press Home, then try again.");
    } else if lower.contains("sd busy") || lower.contains("printer is busy") {
        out = Error::new(Kind::Busy);
    } else if lower.contains("shutdown") || lower.contains("klippy") || lower.contains("not ready") {
        out = Error::new(Kind::Busy)
            .say("Klipper is not ready.")
            .hint("Look at the screen or the web page of the printer; it may have to be restarted.");
    }
    out.detail(words)
}

fn chamber(objects: &[&str]) -> Option<String> {
    ["heater_generic", "temperature_fan", "temperature_sensor"].iter().find_map(|kind| {
        let mut names =
            objects.iter().filter(|o| o.split_once(' ').is_some_and(|(k, name)| k == *kind && name.to_lowercase().contains("chamber")));
        names.next().map(|name| (*name).to_owned())
    })
}

fn wanted_objects(objects: &[&str], chamber: Option<&str>) -> Vec<String> {
    const ALWAYS: [&str; 15] = [
        "exclude_object",
        "box",
        "filament_rack",
        "webhooks",
        "print_stats",
        "virtual_sdcard",
        "display_status",
        "idle_timeout",
        "gcode_move",
        "heater_bed",
        "pause_resume",
        "mmu",
        "save_variables",
        "print_task_config",
        "filament_detect",
    ];
    let mut out: Vec<String> = ALWAYS.iter().filter(|name| objects.contains(name)).map(|n| (*n).to_owned()).collect();
    let extruder = |o: &str| o.strip_prefix("extruder").is_some_and(|n| n.len() <= 2 && n.bytes().all(|b| b.is_ascii_digit()));
    out.extend(objects.iter().filter(|o| extruder(o) || o.starts_with("box_stepper slot")).take(48).map(|o| (*o).to_owned()));
    out.extend(chamber.map(str::to_owned));
    out
}

/// The status of a printer of which only its objects are known.
pub fn look(raw: &Value) -> Status {
    status(raw, &Facts { klippy: "ready".into(), creality: raw.key("box").is_object(), ..Facts::default() })
}

/// The status in common words.
fn status(raw: &Value, facts: &Facts) -> Status {
    let mut out = Status::default();
    let ready = facts.klippy == "ready";
    let hook = raw.raw("webhooks.state").unwrap_or("ready");
    let word = raw.raw("print_stats.state").unwrap_or_default();
    let spent = raw.num("print_stats.print_duration").unwrap_or(0.0);
    out.state = match word {
        _ if !ready || hook != "ready" => State::Offline,
        "printing" if spent <= 0.0 => State::Preparing,
        "printing" => State::Printing,
        "paused" => State::Paused,
        "complete" => State::Finished,
        "cancelled" => State::Stopped,
        "error" => State::Failed,
        "standby" | "" if raw.raw("idle_timeout.state") == Some("Printing") => State::Busy,
        "standby" | "" => State::Idle,
        _ => State::Unknown,
    };
    let file = raw.raw("print_stats.filename").unwrap_or_default();
    if !file.is_empty() && !matches!(out.state, State::Idle | State::Busy | State::Offline) {
        let mut job = Job::of(file);
        let part = raw.num("virtual_sdcard.progress").or_else(|| raw.num("display_status.progress")).map(|p| p.clamp(0.0, 1.0));
        job.percent = if out.state == State::Finished { Some(100.0) } else { part.map(|p| p * 100.0) };
        let count = |path: &str| raw.int(path).and_then(|l| u32::try_from(l).ok());
        job.layer = count("print_stats.info.current_layer");
        job.layers = count("print_stats.info.total_layer")
            .or_else(|| facts.details.int("layer_count").and_then(|l| u32::try_from(l).ok()))
            .filter(|l| *l > 0);
        job.elapsed = raw.num("print_stats.total_duration").filter(|t| *t >= 0.0).map(|t| t as u64);
        if out.state.has_job() {
            let estimate = facts.details.num("estimated_time").filter(|t| *t > 0.0);
            // the slicer knows best; without its word the part that is done has to do
            job.left = match (estimate, part) {
                (Some(all), _) => Some((all - spent).max(0.0) as u64),
                (None, Some(part)) if part > 0.02 => Some((spent / part - spent) as u64),
                _ => None,
            };
        }
        out.job = Some(job);
    }
    if ready {
        for i in 0..16 {
            let name = if i == 0 { "extruder".to_owned() } else { format!("extruder{i}") };
            let tool = raw.key(&name);
            if !tool.is_object() {
                break;
            }
            out.nozzles.push(Heat::new(tool.num("temperature"), tool.num("target"), None));
        }
        let heat = |v: &Value| Heat::new(v.num("temperature"), v.num("target"), None).known();
        out.bed = heat(raw.key("heater_bed"));
        out.chamber = facts.chamber.as_deref().and_then(|name| heat(raw.key(name)));
    }
    out.speed = raw.num("gcode_move.speed_factor").filter(|f| *f > 0.0 && *f < 100.0).map(|f| (f * 100.0).round() as u16);
    out.storage = facts.free.map(|free| Storage { free: Some(free), ..Storage::default() });
    out.camera = facts.cameras.iter().map(camera_kind).find(|kind| *kind != CameraKind::None).unwrap_or_default();
    if out.camera == CameraKind::None && facts.creality {
        // not in Moonraker's list, but there
        out.camera = CameraKind::WebRtc;
    }
    (out.slots, out.units) = slots(raw, facts);
    let mmu = raw.key("mmu");
    if mmu.is_object() {
        out.refill = mmu.flag("endless_spool_enabled").or_else(|| mmu.flag("endless_spool"));
    }
    if out.state == State::Offline {
        let words =
            raw.raw("webhooks.state_message").and_then(|m| m.lines().next()).map(json::clean).filter(|m| !m.is_empty() && hook != "ready");
        let words = words.unwrap_or_else(|| facts.message.clone());
        let words = if words.is_empty() { String::new() } else { format!(" It says: {words}") };
        out.problems.push(Problem { code: "klipper".into(), text: format!("Klipper is not ready.{words}"), ..Problem::default() });
    } else if out.state == State::Failed {
        let words = raw.text("print_stats.message").unwrap_or_else(|| "The print failed.".into());
        out.problems.push(Problem { code: "print".into(), text: words, ..Problem::default() });
    }
    out.can = vec![Can::Upload, Can::Start, Can::Pause, Can::Stop, Can::Nozzle, Can::Speed];
    if matches!(out.units.first().map(|u| u.kind), Some("happy_hare" | "qidi_box")) {
        out.can.push(Can::PickSlots);
    }
    if out.bed.is_some() {
        out.can.push(Can::Bed);
    }
    if facts.chamber.as_deref().is_some_and(|c| c.starts_with("heater_generic")) {
        out.can.push(Can::Chamber);
    }
    if out.state == State::Offline {
        out.can = vec![Can::Upload, Can::ClearProblem];
    }
    if out.state != State::Offline && !out.state.has_job() {
        out.can.push(Can::Move);
    }
    if facts.mesh {
        out.can.push(Can::Mesh);
    }
    out.spool = facts.spool;
    if out.spool.is_some() {
        out.can.push(Can::Spool);
    }
    let own = raw.key("exclude_object");
    if own.is_object() {
        out.can.push(Can::Names);
        out.with_parts(parts::Now {
            count: Some(own.list("objects").len()),
            skipped: own.list("excluded_objects").iter().take(parts::MAX).filter_map(|o| o.as_str()).map(str::to_owned).collect(),
            current: own.raw("current_object").map(str::to_owned),
        });
    }
    out
}

fn slots(raw: &Value, facts: &Facts) -> (Vec<Slot>, Vec<UnitNow>) {
    let one = |kind, name: &str, slots: Vec<Slot>| {
        let unit = UnitNow::new(kind, name, slots.len());
        if slots.is_empty() { (slots, Vec::new()) } else { (slots, vec![unit]) }
    };
    if facts.creality {
        let slots = creality(raw);
        let mut units: Vec<UnitNow> = Vec::new();
        for s in slots.iter().filter(|s| !s.external) {
            match units.last_mut().filter(|u| u.label == s.unit) {
                Some(u) => u.slots += 1,
                None => units.push(UnitNow::new("cfs", s.unit.clone(), 1)),
            }
        }
        for unit in &mut units {
            let place = format!("box.T{}", unit.label.strip_prefix("CFS ").unwrap_or("1"));
            let number = |key: &str| raw.at(&format!("{place}.{key}")).as_str().and_then(|t| t.trim().parse::<f64>().ok());
            unit.air = number("dry_and_humidity")
                .or_else(|| number("humidity"))
                .filter(|h| (1.0..=100.0).contains(h))
                .map(|h| Air::Percent(h as u8));
            unit.degrees = number("temperature").filter(|t| (1.0..=120.0).contains(t));
        }
        return (slots, units);
    }
    let mmu = raw.key("mmu");
    if mmu.int("num_gates").is_some_and(|n| n > 0) {
        return one("happy_hare", "MMU", happy_hare(mmu));
    }
    let lanes = lanes(&facts.lanes);
    if !lanes.is_empty() {
        return one("afc", "AFC", lanes);
    }
    if raw.at("print_task_config.filament_exist").is_array() {
        return one("u1", "", snapmaker(raw));
    }
    if raw.at("save_variables.variables").is_object() && raw.as_object().is_some_and(|o| o.keys().any(|k| k.starts_with("box_stepper "))) {
        let slots = qidi(raw, &facts.qidi);
        let units = slots.chunks(4).map(|s| UnitNow::new("qidi_box", s[0].unit.clone(), s.len())).collect();
        return (slots, units);
    }
    Default::default()
}

/// The order that tells the printer which slot each filament comes from.
#[derive(Debug, PartialEq)]
struct SlotOrder {
    lines: String,
    /// where the printer shows that it has understood: one of its objects, and what stands in it then
    object: &'static str,
    then: Vec<(String, Value)>,
}

/// `None` when there is nothing to tell. Both systems keep the choice for the next print, as they do when it is made on their
/// own screens.
fn slot_order(status: &Status, raw: &Value, options: &Options) -> Result<Option<SlotOrder>> {
    let kind = status.units.first().map(|u| u.kind).unwrap_or_default();
    let mut chosen = Vec::new();
    for (tool, filament) in options.filaments.iter().enumerate() {
        let Some(id) = filament.slot.as_deref() else { continue };
        let slot = status.slots.iter().find(|s| s.id == id).and_then(|s| s.id.parse::<i64>().ok());
        chosen.push((tool, slot.ok_or_else(|| Error::new(Kind::Argument).detail("no such slot"))?));
    }
    let count = status.slots.len();
    if chosen.is_empty() || !matches!(kind, "happy_hare" | "qidi_box") {
        return Ok(None);
    }
    if chosen.iter().any(|(tool, _)| *tool >= count) {
        return Err(Error::new(Kind::Unsupported)
            .say("The print has more filaments than the printer has slots.")
            .hint("Join some of its colors, then slice it again."));
    }
    if kind == "happy_hare" {
        // the whole map at once; tools the print does not use stay as they are
        let old = raw.at("mmu.ttg_map");
        let mut map: Vec<i64> = (0..count as i64).map(|i| old.get(i as usize).and_then(json::integer).unwrap_or(i)).collect();
        chosen.iter().for_each(|(tool, slot)| map[*tool] = *slot);
        let text = map.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        let then = vec![("ttg_map".into(), json!(map))];
        return Ok(Some(SlotOrder { lines: format!("MMU_TTG_MAP MAP={text} QUIET=1"), object: "mmu", then }));
    }
    // the value is read like a line of Python, so it keeps its own quotes
    let mut lines = String::from("SAVE_VARIABLE VARIABLE=enable_box VALUE=1");
    let mut then = vec![("variables.enable_box".to_owned(), json!(1))];
    for (tool, slot) in &chosen {
        lines += &format!("\nSAVE_VARIABLE VARIABLE=value_t{tool} VALUE=\"'slot{slot}'\"");
        then.push((format!("variables.value_t{tool}"), json!(format!("slot{slot}"))));
    }
    Ok(Some(SlotOrder { lines, object: "save_variables", then }))
}

fn slot(index: i64, label: String, filled: Filled) -> Slot {
    Slot { id: index.to_string(), label, filled, ..Slot::default() }
}

fn degrees(value: Option<i64>) -> Option<(u16, u16)> {
    let degrees = value.and_then(|t| u16::try_from(t).ok()).filter(|t| *t > 0)?;
    Some((degrees, degrees))
}

/// The common place several filament systems (AFC and others) write their contents to.
fn lanes(value: &Value) -> Vec<Slot> {
    let mut out = Vec::new();
    for (name, lane) in value.as_object().into_iter().flatten().take(64) {
        let Some(index) = lane.int("lane").filter(|i| (0..256).contains(i)) else { continue };
        let material = lane.text("material").unwrap_or_default();
        let mut slot = slot(index, json::clean(name), if material.is_empty() { Filled::Empty } else { Filled::Loaded });
        slot.colors = lane.raw("color").and_then(json::color).into_iter().filter(|_| !material.is_empty()).collect();
        slot.brand = lane.text("vendor_name").unwrap_or_default();
        slot.temps = degrees(lane.int("nozzle_temp"));
        slot.name = lane.text("name").unwrap_or_default();
        // what is left on the spool; 0 when nobody has weighed it
        slot.grams = lane.num("weight").filter(|w| *w > 0.0 && *w < 20_000.0 && !material.is_empty());
        slot.material = material;
        out.push((index, slot));
    }
    out.sort_by_key(|(index, _)| *index);
    out.into_iter().map(|(_, slot)| slot).collect()
}

/// Creality's `box`: up to four units `T1` to `T4`, each with lists for its four slots, and the spool holder beside it.
fn creality(raw: &Value) -> Vec<Slot> {
    let cfs = raw.key("box");
    let material = |code: &str| {
        // the printer names the materials that are in use; the rest is a short list of the usual ones
        let named = cfs.list("same_material").iter().find(|g| g.raw("0") == Some(code)).and_then(|g| g.text("3"));
        named.unwrap_or_else(|| match code {
            "101001" | "100001" => "PLA".into(),
            "102001" => "PLA-CF".into(),
            "106002" | "100003" => "PETG".into(),
            "103001" | "100004" => "ABS".into(),
            "100005" => "TPU".into(),
            _ => String::new(),
        })
    };
    let known = |text: Option<&str>| text.filter(|t| !matches!(*t, "" | "-1" | "None" | "none")).map(str::to_owned);
    let units: Vec<i64> = (1..=4).filter(|u| cfs.raw(&format!("T{u}.state")) == Some("connect")).collect();
    let mut out = Vec::new();
    for unit in &units {
        let one = cfs.key(&format!("T{unit}"));
        for place in 0..4 {
            let letter = char::from(b'A' + place);
            let color = known(one.raw(&format!("color_value.{place}")));
            let code = known(one.raw(&format!("material_type.{place}")));
            let empty = one.raw(&format!("vender.{place}")) == Some("none") || (color.is_none() && code.is_none());
            let mut slot = Slot {
                id: format!("T{unit}{letter}"),
                label: format!("{unit}{letter}"),
                filled: if empty { Filled::Empty } else { Filled::Loaded },
                ..Slot::default()
            };
            slot.unit = if units.len() > 1 { format!("CFS {unit}") } else { "CFS".into() };
            if !empty {
                slot.material = code.map(|c| material(&c)).unwrap_or_default();
                slot.colors = color.and_then(|c| json::color(&c)).into_iter().collect();
            }
            out.push(slot);
        }
    }
    let rack = raw.key("filament_rack");
    let color = known(rack.raw("color_value")).and_then(|c| json::color(&c));
    let code = known(rack.raw("material_type"));
    let filled = if color.is_some() || code.is_some() { Filled::Loaded } else { Filled::Unknown };
    out.push(Slot {
        id: "rack".into(),
        label: "Spool holder".into(),
        filled,
        external: true,
        colors: color.into_iter().collect(),
        material: code.map(|c| material(&c)).unwrap_or_default(),
        ..Slot::default()
    });
    out
}

fn happy_hare(mmu: &Value) -> Vec<Slot> {
    let count = mmu.int("num_gates").unwrap_or(0).clamp(0, 64);
    let now = mmu.int("gate").unwrap_or(-1);
    (0..count)
        .map(|i| {
            // -1 unknown, 0 empty, 1 and 2 there
            let filled = match mmu.int(&format!("gate_status.{i}")) {
                Some(0) => Filled::Empty,
                Some(1 | 2) => Filled::Loaded,
                _ => Filled::Unknown,
            };
            let mut slot = slot(i, format!("Gate {i}"), filled);
            slot.unit = "MMU".into();
            slot.active = now == i && mmu.raw("filament") == Some("Loaded");
            if filled != Filled::Empty {
                slot.material = mmu.text(&format!("gate_material.{i}")).unwrap_or_default();
                slot.name = mmu.text(&format!("gate_filament_name.{i}")).unwrap_or_default();
                slot.colors = mmu.raw(&format!("gate_color.{i}")).and_then(json::color).into_iter().collect();
                slot.temps = degrees(mmu.int(&format!("gate_temperature.{i}")));
            }
            slot
        })
        .collect()
}

fn snapmaker(raw: &Value) -> Vec<Slot> {
    let config = raw.key("print_task_config");
    let count = config.list("filament_exist").len().min(16);
    (0..count as i64)
        .map(|i| {
            let there = config.flag(&format!("filament_exist.{i}"));
            let mut slot = slot(i, (i + 1).to_string(), if there == Some(true) { Filled::Loaded } else { Filled::Empty });
            if there == Some(true) {
                let word = |key: &str| config.text(&format!("{key}.{i}")).filter(|w| !w.eq_ignore_ascii_case("none")).unwrap_or_default();
                slot.material = word("filament_type");
                slot.name = word("filament_sub_type");
                slot.brand = word("filament_vendor");
                slot.colors = config.raw(&format!("filament_color_rgba.{i}")).and_then(json::color).into_iter().collect();
                slot.temps = degrees(raw.key("filament_detect").int(&format!("info.{i}.FIRST_LAYER_TEMP")));
            }
            slot
        })
        .collect()
}

fn qidi(raw: &Value, names: &Names) -> Vec<Slot> {
    let saved = raw.at("save_variables.variables");
    let boxes = saved.int("box_count").unwrap_or(1).clamp(0, 4);
    (0..boxes * 4)
        .map(|i| {
            // the button is not pressed (0) while filament is in
            let filled = match raw.key(&format!("box_stepper slot{i}")).int("runout_button") {
                Some(0) => Filled::Loaded,
                Some(_) => Filled::Empty,
                None => Filled::Unknown,
            };
            let mut slot = slot(i, format!("{}{}", i / 4 + 1, char::from(b'A' + (i % 4) as u8)), filled);
            slot.unit = if boxes > 1 { format!("QIDI Box {}", i / 4 + 1) } else { "QIDI Box".into() };
            if filled == Filled::Loaded {
                let number = |key: &str| saved.int(&format!("{key}_slot{i}")).unwrap_or(0);
                slot.material = names.materials.get(&number("filament")).cloned().unwrap_or_default();
                slot.colors = names.colors.get(&number("color")).and_then(|c| json::color(c)).into_iter().collect();
                slot.brand = if number("vendor") == 1 { "QIDI".into() } else { String::new() };
            }
            slot
        })
        .collect()
}

/// Reads QIDI's list: `[colordict]` with `1 = #FFFFFF`, and one `[fila1]` with `filament = PLA` for each material.
pub fn names(text: &str) -> Names {
    let mut out = Names::default();
    let mut section = "";
    for line in text.lines().take(20_000).map(str::trim) {
        if let Some(name) = line.strip_prefix('[') {
            section = name.trim_end_matches(']');
            continue;
        }
        if line.starts_with(['#', ';']) {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let (key, value) = (key.trim(), value.trim());
        if section == "colordict" {
            if let Ok(number) = key.parse() {
                out.colors.insert(number, value.to_owned());
            }
        } else if let Some(Ok(number)) = section.strip_prefix("fila").map(str::parse)
            && key == "filament"
        {
            out.materials.insert(number, json::clean(value));
        }
    }
    out
}

fn camera_kind(camera: &Value) -> CameraKind {
    let service = camera.raw("service").unwrap_or_default();
    let has = |key: &str| camera.raw(key).is_some_and(|u| !u.trim().is_empty());
    if service.contains("mjpegstreamer") && has("stream_url") {
        CameraKind::Pictures
    } else if has("snapshot_url") {
        CameraKind::Snapshots
    } else {
        CameraKind::None
    }
}

/// Addresses of cameras are often written without the host. They are seen from the web page of the printer.
fn camera_place(url: &str, http: &Http, port: Option<u16>) -> Result<(Place, String)> {
    let url = url.trim();
    let wrong = || Error::new(Kind::Unsupported).say("The address of the camera in the printer's settings is not usable.");
    if url.contains("://") {
        let place = Place::parse(url).map_err(|_| wrong())?;
        let rest = url.split_once("://").and_then(|(_, r)| r.find(['/', '?']).map(|cut| r[cut..].to_owned())).unwrap_or_else(|| "/".into());
        let rest = if rest.starts_with('?') { format!("/{rest}") } else { rest };
        return if rest.bytes().all(|b| b.is_ascii_graphic()) { Ok((Place { path: String::new(), ..place }, rest)) } else { Err(wrong()) };
    }
    let path = format!("/{}", url.trim_start_matches('/'));
    if !path.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(wrong());
    }
    Ok((Place { port, path: String::new(), ..http.place.clone() }, path))
}

impl Link for Moonraker {
    fn info(&self) -> &Info {
        &self.info
    }

    fn status(&self) -> &Status {
        &self.status
    }

    fn step(&mut self) -> Result<Duration> {
        self.hear(Duration::from_millis(250))?;
        if self.fresh {
            self.learn()?;
        }
        self.look_at_file()?;
        let quiet = self.ws.heard.elapsed();
        if quiet > self.net.limits.silence * 2 {
            return Err(Error::new(Kind::Lost).detail("no sign of life"));
        }
        if quiet > self.net.limits.silence && self.probed.is_none_or(|t| t < self.ws.heard) {
            self.probed = Some(Instant::now());
            self.ws.ping()?;
        }
        // a start that is still going on ("startup") ends without a message on some versions
        let pause = Duration::from_secs(if self.facts.klippy == "ready" { 300 } else { 5 });
        if self.looked.elapsed() > pause {
            if self.facts.klippy == "ready" {
                self.look_at_storage()?;
                self.refresh();
            } else {
                self.learn()?;
            }
        }
        Ok(Duration::ZERO)
    }

    fn act(&mut self, action: &Action) -> Result<()> {
        // macros for pausing may take a while; the state tells sooner
        let long = Duration::from_secs(60);
        let script = |line: String| json!({"script": line});
        match action {
            Action::Pause => self.call_or("printer.print.pause", json!({}), long, |s| s.state == State::Paused).map(drop),
            Action::Resume => self.call_or("printer.print.resume", json!({}), long, |s| s.state == State::Printing).map(drop),
            Action::Stop => self.call_or("printer.print.cancel", json!({}), long, |s| !s.state.has_job()).map(drop),
            Action::Start { file, options, .. } => {
                if let Some(order) = slot_order(&self.status, &self.raw, options)? {
                    self.call("printer.gcode.script", script(order.lines))?;
                    // nothing is printed before the printer itself shows the right slots
                    let mut objects = json!({});
                    objects[order.object] = Value::Null;
                    let now = self.call("printer.objects.query", json!({"objects": objects}))?;
                    let now = now.at("status").key(order.object);
                    if order.then.iter().any(|(place, wanted)| now.at(place) != wanted) {
                        return Err(Error::new(Kind::Refused)
                            .say("The printer did not take the choice of slots, so nothing was started.")
                            .hint("Choose the slots at the printer, and print from there."));
                    }
                }
                self.call_or("printer.print.start", json!({"filename": file}), long, |s| s.state.has_job())?;
                Ok(())
            }
            Action::Nozzle { index, degrees } => {
                if *index >= self.status.nozzles.len().max(1) {
                    return Err(Error::new(Kind::Argument).detail("no such nozzle"));
                }
                let name = if *index == 0 { "extruder".to_owned() } else { format!("extruder{index}") };
                self.call("printer.gcode.script", script(format!("SET_HEATER_TEMPERATURE HEATER={name} TARGET={degrees:.0}"))).map(drop)
            }
            Action::Bed { degrees } => {
                self.call("printer.gcode.script", script(format!("SET_HEATER_TEMPERATURE HEATER=heater_bed TARGET={degrees:.0}"))).map(drop)
            }
            // Creality's own order also takes care of the chamber fan
            Action::Chamber { degrees } if self.facts.creality => {
                self.call("printer.gcode.script", script(format!("M141 S{degrees:.0}"))).map(drop)
            }
            Action::Chamber { degrees } => {
                let name = self.facts.chamber.as_deref().and_then(|c| c.strip_prefix("heater_generic ")).ok_or_else(super::unsupported)?;
                self.call("printer.gcode.script", script(format!("SET_HEATER_TEMPERATURE HEATER=\"{name}\" TARGET={degrees:.0}"))).map(drop)
            }
            Action::Speed { percent } => self.call("printer.gcode.script", script(format!("M220 S{percent}"))).map(drop),
            Action::ClearProblem => self.call("printer.firmware_restart", json!({})).map(drop),
            Action::Skip { parts, .. } => {
                let own = self.raw.key("exclude_object");
                let all = parts::klipper(own.list("objects")).into_iter().map(|p| p.id).collect::<Vec<_>>();
                let now = self.status.parts.clone().unwrap_or_default();
                let fresh = parts::check(&all, &now.skipped, parts)?;
                if fresh.is_empty() {
                    return Ok(());
                }
                let orders = parts::orders(&fresh).ok_or_else(|| super::unsupported().detail("odd letters in the name of a part"))?;
                // Klipper looks ahead, so it may take a while until it says so
                let gone = |s: &Status| s.parts.as_ref().is_some_and(|p| fresh.iter().all(|f| p.skipped.contains(f)));
                self.call_or("printer.gcode.script", script(orders), Duration::from_secs(20), gone).map(drop)
            }
            Action::Spool { number } => {
                let now = self.call("server.spoolman.post_spool_id", json!({"spool_id": number}))?;
                // the notification may come later, and whoever starts a print right now has to know
                if let Some(spool) = &mut self.facts.spool {
                    spool.number = now.at("spool_id").as_i64();
                }
                self.refresh();
                if now.at("spool_id").as_i64() == *number { Ok(()) } else { Err(Error::new(Kind::Refused)) }
            }
            Action::Move { .. } | Action::Home { .. } if self.status.state.has_job() => Err(Error::new(Kind::Busy)),
            Action::Move { axis, mm } => {
                let speed = match axis {
                    'Z' => 600,
                    'E' => 180,
                    _ => 6_000,
                };
                // how moves are meant stays as it was
                let lines = format!("SAVE_GCODE_STATE NAME=by_hand\nG91\nM83\nG1 {axis}{mm:.2} F{speed}\nRESTORE_GCODE_STATE NAME=by_hand");
                self.call_or("printer.gcode.script", script(lines), long, |_| false).map(drop)
            }
            Action::Home { axes } => {
                let axes: String = axes.chars().map(|a| format!(" {a}")).collect();
                self.call_or("printer.gcode.script", script(format!("G28{axes}")), long, |_| false).map(drop)
            }
            Action::Refresh => self.learn(),
            Action::Light { .. } | Action::Refill { .. } | Action::Fill { .. } => Err(super::unsupported()),
        }
    }

    fn uploader(&self, net: Net) -> Result<Box<dyn Uploader>> {
        let http = Http::new(net, self.http.place.clone(), self.http.login.clone());
        Ok(Box::new(Sender { http, login: self.login.clone() }))
    }

    fn camera(&mut self, net: Net) -> Result<Camera> {
        for camera in &self.facts.cameras {
            let kind = camera_kind(camera);
            let key = match kind {
                CameraKind::Pictures => "stream_url",
                CameraKind::Snapshots => "snapshot_url",
                _ => continue,
            };
            let (place, path) = camera_place(camera.raw(key).unwrap_or_default(), &self.http, self.camera_port)?;
            // a camera may be another device, it must not see the key
            let http = Http::new(net, place, Login::None);
            return Ok(if kind == CameraKind::Pictures {
                Camera::Stream { http, path }
            } else {
                Camera::Snapshots { http, path, every: Duration::from_secs(1) }
            });
        }
        if self.facts.creality {
            let place = Place { tls: false, port: Some(self.camera_port.unwrap_or(8000)), path: String::new(), ..self.http.place.clone() };
            return Ok(Camera::WebRtc { http: Http::new(net, place, Login::None), path: "/call/webrtc_local".into() });
        }
        Err(super::no_camera())
    }

    fn parts(&mut self, _net: Net) -> Result<Layout> {
        let own = self.raw.key("exclude_object");
        if !own.is_object() {
            return Err(super::unsupported()
                .say("Klipper on this printer cannot leave out a part.")
                .hint("Add the section [exclude_object] to its printer.cfg and restart it."));
        }
        let parts = parts::klipper(own.list("objects"));
        if parts.is_empty() {
            return Err(super::no_parts());
        }
        Ok(Layout::Known(Plan { parts, area: self.facts.area, layers: None }))
    }

    fn mesh(&mut self) -> Result<Value> {
        if !self.facts.mesh {
            return Err(super::unsupported()
                .say("This printer does not measure its plate.")
                .hint("Klipper needs a section [bed_mesh] and a probe for it."));
        }
        let wanted = json!({"objects": {"bed_mesh": null, "toolhead": ["axis_minimum", "axis_maximum"]}});
        let now = self.call("printer.objects.query", wanted)?;
        let mut own = now.at("status.bed_mesh").clone();
        if let Some(area) = parts::area(now.at("status.toolhead")) {
            own["area"] = json!(area);
        }
        Ok(own)
    }

    fn spoolman(&mut self, ask: &Ask) -> Result<(u16, Value)> {
        if self.facts.spool.is_none() {
            return Err(super::unsupported()
                .say("This printer does not know a Spoolman.")
                .hint("Its Moonraker needs a section [spoolman] with the address. Or type the address of Spoolman here."));
        }
        match self.call("server.spoolman.proxy", spoolman::through(ask)) {
            Ok(answer) => Ok(spoolman::passed(&answer)),
            // versions that only know the first form pass the errors of Spoolman on as their own
            Err(e) if e.kind == Kind::NotFound => Ok((404, Value::Null)),
            Err(e) if e.kind == Kind::Busy => Ok((503, Value::Null)),
            Err(e) if e.kind == Kind::Refused => Ok((400, json!({"message": e.detail}))),
            Err(e) => Err(e),
        }
    }

    fn close(self: Box<Self>) {
        self.ws.close();
    }
}

struct Sender {
    http: Http,
    login: crate::model::Login,
}

impl Uploader for Sender {
    fn name(&self, wanted: &str) -> String {
        safe_name(wanted, plain_letter, 120)
    }

    fn send(&mut self, file: &mut LocalFile, name: &str, start: Option<&Options>, told: &mut dyn FnMut(u64)) -> Result<Sent> {
        if !matches!(super::split_name(name).1, ".gcode" | ".g" | ".gco" | ".ufp") {
            return Err(wrong_sort("Klipper printers need a .gcode file."));
        }
        if !self.login.user.is_empty() {
            // the pass of the connection may have run out
            self.http = log_in(self.http.clone(), &self.login)?;
        }
        let sum = file.sha256(&self.http.net)?;
        let size = file.size;
        let feed = Feed { before: Vec::new(), file: &mut file.file, from: 0, size, after: Vec::new(), told };
        // with a choice of slots the printer has to hear that first, and is told to print afterwards
        let print = if start.is_some_and(|o| !o.wants_slots()) { "true" } else { "false" };
        let fields = [("root", "gcodes"), ("checksum", sum.as_str()), ("print", print)];
        let reply =
            self.http.post("/server/files/upload").wait(self.http.net.limits.digest).multipart(&fields, "file", name, feed).send()?;
        match reply.status {
            422 => return Err(Error::new(Kind::Lost).say("The file did not arrive whole.").detail(reply.words())),
            // the file is in use
            403 if reply.words().to_lowercase().contains("in use") || reply.words().to_lowercase().contains("loaded") => {
                return Err(Error::new(Kind::Busy).say("The printer is printing a file with this name.").detail(reply.words()));
            }
            _ => {}
        }
        let answer = reply.good()?.json()?;
        // older versions answer without the wrapping
        let answer = if answer.has("result") { answer.at("result") } else { &answer };
        let path = answer.raw("item.path").unwrap_or(name).to_owned();
        let started = answer.flag("print_started") == Some(true);
        if start.is_some() && !started && answer.flag("print_queued") != Some(true) && answer.has("print_started") {
            return Ok(Sent { file: path, started: false });
        }
        Ok(Sent { file: path, started })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn facts() -> Facts {
        Facts { klippy: "ready".into(), chamber: Some("temperature_sensor chamber_temp".into()), ..Facts::default() }
    }

    fn printing() -> Value {
        json!({
            "webhooks": {"state": "ready", "state_message": "Printer is ready"},
            "print_stats": {"state": "printing", "filename": "sub/box.gcode", "print_duration": 100.0, "total_duration": 130.5, "filament_used": 5, "message": "", "info": {"current_layer": 4, "total_layer": 80}},
            "virtual_sdcard": {"progress": 0.25}, "gcode_move": {"speed_factor": 1.1}, "idle_timeout": {"state": "Printing"},
            "extruder": {"temperature": 209.97, "target": 210}, "extruder1": {"temperature": 30, "target": 0}, "heater_bed": {"temperature": 60.02, "target": 60},
            "temperature_sensor chamber_temp": {"temperature": 41.3}
        })
    }

    #[test]
    fn a_print() {
        let mut facts = facts();
        let s = status(&printing(), &facts);
        let job = s.job.clone().unwrap();
        assert_eq!(
            (s.state, job.name.as_str(), job.percent, job.layer, job.layers, job.elapsed),
            (State::Printing, "box", Some(25.0), Some(4), Some(80), Some(130))
        );
        assert_eq!((job.left, s.speed, s.nozzles.len()), (Some(300), Some(110), 2));
        assert_eq!((s.chamber.unwrap().now, s.can.contains(&Can::Chamber)), (Some(41.3), false));
        facts.details = json!({"estimated_time": 250, "layer_count": 90});
        assert_eq!(status(&printing(), &facts).job.unwrap().left, Some(150));
        let mut raw = printing();
        for (word, want) in [
            ("paused", State::Paused),
            ("complete", State::Finished),
            ("cancelled", State::Stopped),
            ("standby", State::Busy),
            ("error", State::Failed),
            ("new", State::Unknown),
        ] {
            raw["print_stats"]["state"] = json!(word);
            assert_eq!(status(&raw, &facts).state, want);
        }
        raw["webhooks"] = json!({"state": "shutdown", "state_message": "MCU 'mcu' shutdown: Timer too close\nmore"});
        let s = status(&raw, &facts);
        assert_eq!((s.state, s.can.as_slice()), (State::Offline, &[Can::Upload, Can::ClearProblem][..]));
        assert!(s.problems[0].text.ends_with("It says: MCU 'mcu' shutdown: Timer too close"));
    }

    #[test]
    fn objects_to_watch() {
        let objects = [
            "extruder",
            "extruder1",
            "extruder_stepper x",
            "heater_bed",
            "print_stats",
            "gcode_macro A",
            "heater_generic Active_Chamber",
            "temperature_sensor chamber",
        ];
        let chamber = chamber(&objects);
        assert_eq!(chamber.as_deref(), Some("heater_generic Active_Chamber"));
        assert_eq!(
            wanted_objects(&objects, chamber.as_deref()),
            ["print_stats", "heater_bed", "extruder", "extruder1", "heater_generic Active_Chamber"]
        );
    }

    #[test]
    fn parts_of_a_print() {
        let mut raw = printing();
        assert!(status(&raw, &facts()).parts.is_none());
        raw["exclude_object"] =
            json!({"objects": [{"name": "A"}, {"name": "B"}, {"name": "C"}], "excluded_objects": ["B"], "current_object": "C"});
        let s = status(&raw, &facts());
        assert_eq!(s.json()["parts"], json!({"count": 3, "skipped": ["B"], "now": "C"}));
        assert!(s.able(Can::Skip));
        raw["exclude_object"]["excluded_objects"] = json!(["A", "B"]);
        assert!(!status(&raw, &facts()).able(Can::Skip), "the last one stays");
        raw["print_stats"]["state"] = json!("complete");
        assert!(status(&raw, &facts()).parts.is_none(), "it is over");
    }

    #[test]
    fn boxes_of_all_sorts() {
        let lanes = lanes(
            &json!({"lane2": {"lane": "1", "material": "PETG", "color": "#00FF00", "nozzle_temp": 240}, "lane1": {"lane": 0, "material": "", "color": "#FFF"}, "x": {}, "y": 3}),
        );
        assert_eq!(
            lanes.iter().map(|s| (s.id.as_str(), s.label.as_str(), s.filled)).collect::<Vec<_>>(),
            [("0", "lane1", Filled::Empty), ("1", "lane2", Filled::Loaded)]
        );
        let gates = happy_hare(
            &json!({"num_gates": 3, "gate": 1, "filament": "Loaded", "gate_status": [0, 1, -1], "gate_material": ["", "PLA", ""], "gate_color": ["", "ff0000", ""], "gate_temperature": [200, 210, 0]}),
        );
        assert_eq!(
            (gates[0].filled, gates[1].active, gates[1].colors[0].as_str(), gates[2].filled),
            (Filled::Empty, true, "#FF0000", Filled::Unknown)
        );
        let tools = snapmaker(
            &json!({"print_task_config": {"filament_exist": [true, false], "filament_type": ["PLA", "NONE"], "filament_sub_type": ["Silk", "NONE"], "filament_color_rgba": ["112233FF", ""], "filament_vendor": ["Snapmaker", "NONE"]}, "filament_detect": {"info": [{"FIRST_LAYER_TEMP": 220}]}}),
        );
        assert_eq!(
            (tools[0].material.as_str(), tools[0].name.as_str(), tools[0].temps, tools[1].filled),
            ("PLA", "Silk", Some((220, 220)), Filled::Empty)
        );
        let names = names(
            "[colordict]\n1 = #FFFFFF\n2 = #FF0000\n# x\n[fila1]\nfilament = PLA Rapido\nmin_temp = 190\n[fila12]\nfilament=ABS\n[filaX]\nfilament=no",
        );
        assert_eq!((names.colors.len(), names.materials[&12].as_str()), (2, "ABS"));
        let raw = json!({"save_variables": {"variables": {"box_count": 1, "color_slot0": 2, "filament_slot0": 1, "vendor_slot0": 1}}, "box_stepper slot0": {"runout_button": 0}, "box_stepper slot1": {"runout_button": 1}});
        let slots = qidi(&raw, &names);
        assert_eq!(
            (slots.len(), slots[0].material.as_str(), slots[0].colors[0].as_str(), slots[0].label.as_str()),
            (4, "PLA Rapido", "#FF0000", "1A")
        );
        assert_eq!((slots[1].filled, slots[2].filled), (Filled::Empty, Filled::Unknown));
    }

    #[test]
    fn the_box_of_a_k2_plus() {
        let raw = json!({
            "box": {"state": "connect", "T1": {"state": "connect", "vender": ["276A21", "unknown", "none", "-1"], "remain_len": ["35", "57", "-1", "-1"],
                "color_value": ["0C12E1F", "0FFFFFF", "-1", "-1"], "material_type": ["106002", "199999", "-1", "-1"]}, "T2": {"state": "None", "color_value": "None"},
                "same_material": [["199999", "0FFFFFF", ["T1B"], "PA-CF"]]},
            "filament_rack": {"vender": "-1", "color_value": "-1", "material_type": "-1"}
        });
        let slots = creality(&raw);
        let short: Vec<_> =
            slots.iter().map(|s| (s.id.as_str(), s.filled, s.material.as_str(), s.colors.first().map(String::as_str))).collect();
        assert_eq!(
            short,
            [
                ("T1A", Filled::Loaded, "PETG", Some("#C12E1F")),
                ("T1B", Filled::Loaded, "PA-CF", Some("#FFFFFF")),
                ("T1C", Filled::Empty, "", None),
                ("T1D", Filled::Empty, "", None),
                ("rack", Filled::Unknown, "", None)
            ]
        );
        // right after the start nothing is known yet
        assert_eq!(creality(&json!({"box": {"state": "None"}})).len(), 1);
        assert_eq!(creality(&json!({"box": 5, "filament_rack": [1]})).len(), 1);
        let facts = Facts { creality: true, chamber: Some("heater_generic chamber_heater".into()), ..facts() };
        let s = status(&raw, &facts);
        assert!(s.can.contains(&Can::Chamber) && s.camera == CameraKind::WebRtc);
    }

    #[test]
    fn camera_addresses() {
        let net = Net::new("t", Default::default(), Default::default());
        let http = Http::new(net, Place::parse("192.0.2.1:7125").unwrap(), Login::None);
        let go = |url: &str| camera_place(url, &http, None).map(|(p, path)| p.text() + &path);
        assert_eq!(go("/webcam/?action=stream").unwrap(), "http://192.0.2.1/webcam/?action=stream");
        assert_eq!(go("http://192.0.2.9:8080/?action=stream").unwrap(), "http://192.0.2.9:8080/?action=stream");
        assert_eq!(go("http://192.0.2.9:8080").unwrap(), "http://192.0.2.9:8080/");
        assert_eq!(go("http://192.0.2.9?x").unwrap(), "http://192.0.2.9/?x");
        assert!(go("rtsp://x/y").is_err() && go("/a b").is_err());
    }

    #[test]
    fn refusals() {
        let say = |code: i64, text: &str| refusal(&json!({"code": code, "message": text}));
        assert_eq!(say(401, "Unauthorized").kind, Kind::Secret);
        assert_eq!(say(400, "SD busy").kind, Kind::Busy);
        assert_eq!(say(503, "Klippy Host not connected").text, "Klipper is not ready.");
        assert_eq!(say(-32601, "Method not found").kind, Kind::Unsupported);
        assert!(say(400, "Must home axis first").hint.contains("Home"));
    }

    proptest! {
        #[test]
        fn any_list_is_handled(text in "([\\[\\]a-z0-9=#; ]{0,20}\n){0,20}") {
            names(&text);
        }

        #[test]
        fn any_value_is_handled(key in proptest::sample::select(vec!["print_stats", "webhooks", "mmu", "print_task_config", "save_variables", "extruder", "heater_bed", "gcode_move", "virtual_sdcard"]), inner in proptest::sample::select(vec!["state", "num_gates", "gate_status", "filament_exist", "variables", "temperature", "speed_factor", "progress", "print_duration", "filename"]), number: f64, text in ".{0,10}") {
            for value in [json!(number), json!(text), json!([number, text]), json!({"box_count": number})] {
                let mut raw = printing();
                raw[key][inner] = value;
                raw["box_stepper slot0"] = json!({"runout_button": 0});
                let _ = status(&raw, &facts()).json().to_string();
            }
        }
    }
}
