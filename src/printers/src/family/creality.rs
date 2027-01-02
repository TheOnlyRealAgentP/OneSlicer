//! Creality printers with the maker's own software: K1, K2, Hi, Ender-3 V3, CR-10 SE and their relatives.
//!
//! A WebSocket on port 9999 reports what changes and takes orders; files go to the web server of the printer. The newest
//! software encrypts both. There is no sign-in. Numbers often come as texts, and many fields differ from model to model.

use super::{Layout, Link, LocalFile, Sent, Uploader, plain_letter, safe_name, wrong_sort};
use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::feed::{self, What};
use crate::fill::Entry;
use crate::hands::{Axes, Fan, Tune};
use crate::json::{self, Look};
use crate::model::{
    Action, Air, CameraKind, Can, Filled, Heat, Info, Job, Options, Problem, Slot, State, Status, Storage, Target, UnitNow,
};
use crate::net::Net;
use crate::net::http::{Feed, Http, Login};
use crate::net::url::{self, Place};
use crate::net::ws::{Message, Ws};
use crate::parts::{self, Plan};
use crate::records::{Record, Records};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const WS: u16 = 9999;
/// A list of several hundred files with their details is some hundred kB.
const MESSAGE_MAX: usize = 16 << 20;
/// Fields that are large and only wanted as an answer, never as part of the state.
const BULKY: [&str; 6] = ["retGcodeFileInfo2", "retGcodeFileInfo", "historyList", "retMaterials", "elapseVideoList", "objects"];

/// The three lists of what lies on it, and the questions for them.
const LISTS: [&str; 3] = ["retGcodeFileInfo2", "historyList", "elapseVideoList"];
const LIST_QUESTIONS: [&str; 3] = ["reqGcodeFile", "reqHistory", "reqElapseVideoList"];

/// The model codes of the maker and what is written on the printer.
const MODELS: [(&str, &str); 14] = [
    ("F001", "Ender-3 V3"),
    ("F002", "Ender-3 V3 Plus"),
    ("F003", "CR-10 SE"),
    ("F004", "Ender-5 Max"),
    ("F005", "Ender-3 V3 KE"),
    ("F008", "K2 Plus"),
    ("F009", "Ender-3 V4"),
    ("F012", "K2 Pro"),
    ("F018", "Hi"),
    ("F021", "K2"),
    ("F022", "SPARKX i7"),
    ("CR-K1", "K1"),
    ("CR-K1 Max", "K1 Max"),
    ("CR-K1C", "K1C"),
];

pub fn model_name(code: &str) -> String {
    MODELS.iter().find(|(c, _)| c.eq_ignore_ascii_case(code.trim())).map_or_else(|| json::clean(code), |(_, name)| (*name).to_owned())
}

/// Printers that keep their files in `/usr/data` instead of `/mnt/UDISK`.
fn is_k1(code: &str) -> bool {
    let code = code.to_ascii_uppercase();
    code.starts_with("K1") || code.starts_with("CR-K1") || matches!(code.as_str(), "F001" | "F002" | "F003" | "F004" | "F005")
}

fn is_k2(code: &str) -> bool {
    matches!(code, "F008" | "F012" | "F021")
}

pub struct Creality {
    net: Net,
    target: Target,
    ws: Ws,
    /// The web server of the printer.
    http: Http,
    secure: bool,
    /// Everything the printer has reported, put together.
    raw: Value,
    runout: Runout,
    info: Info,
    status: Status,
    beat: Instant,
    probed: Option<Instant>,
    /// When the filament boxes were asked for last. Some printers without boxes hang up when asked.
    boxes_asked: Option<Instant>,
    /// Somebody has it feed or take back filament right now.
    feeds: bool,
    /// It hangs up when it is asked how its boxes are set.
    no_config: bool,
    no_boxes: bool,
    files: Option<Vec<String>>,
    /// As in `LISTS`, as they came last.
    lists: [Option<Vec<Record>>; 3],
    /// The list of filaments, once somebody asked for it: a K2 Plus sends nearly half a megabyte.
    filaments: Vec<Entry>,
    /// The file being printed, and its parts once somebody asked.
    job: String,
    plan: Plan,
    /// The picture it was read from.
    picture: String,
}

impl Creality {
    pub fn open(target: &Target, net: &Net) -> Result<Self> {
        let host = &target.address.host;
        let (facts, http) = who(target, net)?;
        let secure = http.place.tls && facts.has("wssPort");
        let ws = connect(target, net, &facts, secure)?;
        let mut raw = json!({});
        for key in ["model", "hostname", "webrtcSupport", "features"] {
            if facts.has(key) {
                raw[key] = facts.at(key).clone();
            }
        }
        for (key, own) in [("videoPort", "_videoPort"), ("wssPort", "_wssPort")] {
            if facts.has(key) {
                raw[own] = facts.at(key).clone();
            }
        }
        let info = Info { serial: facts.text("mac").unwrap_or_default(), web: http.place.text(), ..Info::default() };
        let mut out = Self {
            net: net.clone(),
            target: target.clone(),
            ws,
            http,
            secure,
            raw,
            runout: Runout::default(),
            info,
            status: Status::default(),
            beat: Instant::now(),
            probed: None,
            boxes_asked: None,
            feeds: false,
            no_config: false,
            no_boxes: false,
            files: None,
            lists: [None, None, None],
            filaments: Vec::new(),
            job: String::new(),
            plan: Plan::default(),
            picture: String::new(),
        };
        out.get("ReqPrinterPara")?;
        let end = Instant::now() + net.limits.reply;
        while !(out.raw.has("state") || out.raw.has("nozzleTemp")) {
            if Instant::now() > end {
                return Err(Error::new(Kind::WrongPrinter)
                    .say("The device at this address does not report like a Creality printer.")
                    .hint("Check the address and the kind of printer.")
                    .detail(format!("{host}: no state on the WebSocket")));
            }
            out.hear(Duration::from_millis(250))?;
        }
        out.get("spaceInfo")?;
        out.ask_boxes()?;
        // the boxes belong to the first picture people see, but nobody has to wait long for them; about the room for files a
        // K2 Plus (1.1.8.2) never answers, so that one may come whenever it likes
        let end = Instant::now() + Duration::from_millis(1500);
        while Instant::now() < end && !(out.no_boxes || out.raw.has("boxsInfo")) {
            out.listen(Duration::from_millis(100))?;
        }
        if !out.status.units.is_empty() {
            out.ask_more()?;
            let end = Instant::now() + Duration::from_millis(700);
            while Instant::now() < end && !out.no_config && !out.raw.has("boxConfig") {
                out.listen(Duration::from_millis(100))?;
            }
        }
        Ok(out)
    }

    fn send(&mut self, method: &str, params: Value) -> Result<()> {
        self.ws.send_text(&json!({"method": method, "params": params}).to_string())
    }

    fn get(&mut self, what: &str) -> Result<()> {
        let mut params = json!({});
        params[what] = json!(1);
        self.send("get", params)
    }

    fn set(&mut self, params: Value) -> Result<()> {
        self.send("set", params)
    }

    /// Filament by hand, with the words of Creality Print's page. It heats as it needs for what is in the slot. Whether it takes out one filament
    /// before it loads another is not known, so the person does that.
    fn feed(&mut self, action: &Action) -> Result<()> {
        let (what, slot) = What::of(action);
        let meant = feed::ready(&self.status, what, slot, false)?.id.clone();
        let (unit, place) = meant.split_once('-').and_then(|(u, p)| Some((u.parse::<i64>().ok()?, p.parse::<i64>().ok()?))).ok_or_else(super::unsupported)?;
        let before = self.status.slots.clone();
        self.set(match what {
            What::Reread => json!({"refreshBox": {"boxId": unit, "materialId": place}}),
            _ => json!({"feedInOrOut": {"boxId": unit, "materialId": place, "isFeed": i32::from(what == What::Load)}}),
        })?;
        // it moves for a minute or two; here only that it has begun
        if self.until(Duration::from_secs(8), |s| s.status.state == State::Busy || s.status.slots != before)? {
            return Ok(());
        }
        Err(Error::new(Kind::Timeout).say("The printer has not confirmed this.").hint("Look at its screen whether it moves the filament."))
    }

    fn ask_boxes(&mut self) -> Result<()> {
        // 0: there is no connection for boxes at all
        self.no_boxes |= self.raw.int("cfsConnect") == Some(0);
        if self.no_boxes {
            return Ok(());
        }
        self.boxes_asked = Some(Instant::now());
        self.get("boxsInfo")?;
        self.ask_more()
    }

    /// Only a printer that has told of its boxes is asked more about them: some hang up on what they do not know.
    fn ask_more(&mut self) -> Result<()> {
        if self.no_config || self.status.units.is_empty() {
            return Ok(());
        }
        self.boxes_asked = Some(Instant::now());
        self.get("boxConfig")?;
        if self.status.units.iter().any(|u| u.kind == "cfs_2") {
            self.send("get", json!({"materialBinStatus": {"addr": -1}}))?;
        }
        Ok(())
    }

    /// Like [`hear`](Self::hear), but survives printers that hang up after some orders and questions.
    fn listen(&mut self, wait: Duration) -> Result<()> {
        match self.hear(wait) {
            Err(e) if e.kind == Kind::Lost && self.boxes_asked.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) => {
                self.no_boxes = !self.raw.has("boxsInfo");
                self.no_config = !self.raw.has("boxConfig");
                self.boxes_asked = None;
                self.reconnect()
            }
            out => out,
        }
    }

    fn reconnect(&mut self) -> Result<()> {
        let facts = json!({"wssPort": self.target.port("wss", self.ws_port())});
        self.ws = connect(&self.target, &self.net, &facts, self.secure)?;
        self.beat = Instant::now();
        self.get("ReqPrinterPara")
    }

    fn ws_port(&self) -> u16 {
        self.raw.int("_wssPort").and_then(|p| u16::try_from(p).ok()).unwrap_or(443)
    }

    fn hear(&mut self, wait: Duration) -> Result<()> {
        if self.beat.elapsed() > Duration::from_secs(8) {
            self.beat = Instant::now();
            self.ws.send_text(r#"{"ModeCode":"heart_beat","msg":"alive"}"#)?;
        }
        let text = match self.ws.next(wait)? {
            Some(Message::Text(text)) => text,
            Some(Message::Binary(bytes)) => String::from_utf8_lossy(&bytes).into_owned(),
            None => return Ok(()),
        };
        self.probed = None;
        // "ok" answers our heartbeats
        let Ok(value) = json::parse(text.as_bytes()) else { return Ok(()) };
        if value.raw("ModeCode") == Some("heart_beat") {
            return self.ws.send_text("ok");
        }
        self.take(value);
        Ok(())
    }

    fn take(&mut self, mut value: Value) {
        if let Some(files) = file_paths(&value) {
            self.files = Some(files);
        }
        for (key, list) in LISTS.iter().zip(&mut self.lists) {
            if value.at(key).is_array() {
                *list = Some(crate::records::creality(key, value.at(key)));
            }
        }
        let filaments = filaments(&value);
        if !filaments.is_empty() {
            self.filaments = filaments;
        }
        // answers are wrapped, reports are not
        if let Some(megabytes) = value.num("result.canUseSize").filter(|m| *m >= 0.0) {
            self.raw["_free"] = json!((megabytes * 1_048_576.0) as u64);
            self.status = status(&self.raw);
            return;
        }
        let parts = parts::creality(&value);
        if PICTURES.iter().any(|key| value.at("result").has(key)) {
            value = value.at("result").clone();
        }
        let Some(map) = value.as_object_mut() else { return };
        BULKY.iter().for_each(|key| {
            map.remove(*key);
        });
        // the way it was marked by us
        map.retain(|key, _| !key.starts_with('_'));
        let paused = matches!(self.status.state, State::Paused | State::Pausing);
        self.runout.before(paused, Instant::now());
        json::merge(&mut self.raw, value);
        if let Some(parts) = parts {
            self.know(Plan { parts, ..Plan::default() }, false);
        }
        self.status = status(&self.raw);
        let job = self.status.job.as_ref().filter(|_| self.status.state.has_job()).map(|j| j.file.clone()).unwrap_or_default();
        if job != self.job {
            // what is known about the parts belongs to one print
            self.job = job;
            self.plan = Plan::default();
            self.picture.clear();
            for key in ["_parts", "_pictures", "_told", "_asked", "current_object", "excluded_objects"].iter().chain(&PICTURES) {
                self.raw[*key] = Value::Null;
            }
            self.status = status(&self.raw);
        }
        let paused = matches!(self.status.state, State::Paused | State::Pausing);
        self.raw["_old_runout"] = json!(self.runout.after(no_filament(&self.raw), paused, Instant::now()));
        self.status = status(&self.raw);
        self.identify();
    }

    fn identify(&mut self) {
        let raw = &self.raw;
        let code = raw.text("model").unwrap_or_default();
        self.info.model = model_name(&code);
        self.info.name = raw.text("hostname").unwrap_or_else(|| self.info.model.clone());
        if let Some(serial) = raw.text("deviceSn") {
            self.info.serial = serial;
        }
        if let Some(version) = raw.raw("modelVersion").and_then(firmware) {
            self.info.firmware = version;
        }
    }

    /// How far plate and nozzle may come together, by the height it tells right now.
    fn nearer(&mut self, mm: f64) -> Result<f64> {
        let height = |s: &Self| s.status.axes.as_ref().and_then(|a| a.at).map(|at| at[2]);
        let before = self.raw["curPosition"].take();
        self.status = status(&self.raw);
        self.get("ReqPrinterPara")?;
        if !self.until(Duration::from_millis(1500), |s| height(s).is_some())? {
            self.raw["curPosition"] = before;
            self.status = status(&self.raw);
        }
        // A real one still tells the old place for a moment after it has begun to move, then places on the way. So it has to stay the same for a while
        let last = std::cell::Cell::new((height(self), Instant::now()));
        let still = self.until(Duration::from_secs(8), |s| {
            if last.get().0 != height(s) {
                last.set((height(s), Instant::now()));
            }
            last.get().1.elapsed() > STILL
        })?;
        if !still {
            return Err(Error::new(Kind::Busy).say("Somebody else moves the printer right now.").hint("Wait until it stands still, then press again."));
        }
        crate::hands::step(&self.status.axes.clone().unwrap_or_default(), self.status.state, 'Z', mm, None)
    }

    /// Sends orders and waits until `done`, over a fresh connection if the printer hangs up meanwhile.
    fn until(&mut self, wait: Duration, done: impl Fn(&Self) -> bool) -> Result<bool> {
        let end = Instant::now() + wait;
        let mut again = 0;
        while Instant::now() < end {
            if done(self) {
                return Ok(true);
            }
            if let Err(e) = self.hear(Duration::from_millis(250)) {
                if e.kind != Kind::Lost || again == 3 {
                    return Err(e);
                }
                again += 1;
                self.net.stop.wait(Duration::from_millis(300))?;
                self.reconnect()?;
            }
        }
        Ok(done(self))
    }

    /// The whole path of a file on the printer.
    fn path_of(&mut self, name: &str) -> Result<String> {
        if name.starts_with('/') {
            return Ok(name.to_owned());
        }
        // a fresh file takes a moment to show up in the list
        let mut some = None;
        for _ in 0..6 {
            self.files = None;
            self.get("reqGcodeFile")?;
            self.until(Duration::from_secs(3), |s| s.files.is_some())?;
            let Some(files) = &self.files else { break };
            if let Some(path) = files.iter().find(|path| path.rsplit('/').next() == Some(name)) {
                return Ok(path.clone());
            }
            some = files.iter().find_map(|path| path.rfind('/').map(|cut| path[..=cut].to_owned())).or(some);
            self.net.stop.wait(Duration::from_secs(2))?;
        }
        let folder = some.unwrap_or_else(|| {
            let root = if is_k1(self.raw.raw("model").unwrap_or_default()) { "/usr/data" } else { "/mnt/UDISK" };
            format!("{root}/printer_data/gcodes/")
        });
        Ok(folder + name)
    }

    /// The order for one slot, as the maker's own page writes it. An entry without a name empties what the printer knows.
    fn fill_order(&self, slot: &str, entry: &Entry, color: &str) -> Result<Value> {
        let place = slot.split_once('-').and_then(|(unit, place)| Some((unit.parse::<i64>().ok()?, place.parse::<i64>().ok()?)));
        let (unit, place) = place.ok_or_else(|| Error::new(Kind::NotFound).detail(json::clean(slot)))?;
        let boxes = self.raw.list("boxsInfo.materialBoxs");
        let now = boxes.iter().find(|b| b.int("id") == Some(unit)).ok_or_else(|| Error::new(Kind::NotFound).detail("no such box"))?;
        // never a whole number: that is how the maker's page sends them
        let degrees = |t: u16| if entry.material.is_empty() { 0.0 } else { f64::from(t) + 1e-8 };
        let mut out = json!({
            "boxId": unit,
            "id": place,
            "rfid": entry.number,
            "type": entry.material,
            "vendor": entry.brand,
            "name": entry.name,
            "color": color.strip_prefix('#').map_or_else(String::new, |digits| format!("#0{}", digits.to_ascii_lowercase())),
            "minTemp": degrees(entry.temps.0),
            "maxTemp": degrees(entry.temps.1),
            "pressure": entry.pressure,
        });
        if now.raw("materialBoxName").is_some_and(|name| box_kind(name).0 == "cfs_mini") {
            out["boxType"] = now.at("type").clone();
        }
        Ok(out)
    }

    fn know(&mut self, plan: Plan, pictures: bool) {
        self.raw["_parts"] = json!(plan.ids());
        self.raw["_pictures"] = json!(pictures);
        self.raw["_told"] = json!(true);
        self.plan = plan;
        self.status = status(&self.raw);
    }

    /// The way of the newest software: the printer has a picture in which each part has its number as color. It takes it from
    /// the print file, so there is none for files that were made without. `Ok(false)`: no picture.
    fn ask_pictures(&mut self) -> Result<bool> {
        self.raw["exclude_object_pick_image"] = Value::Null;
        self.get("reqExcludeObjectImages")?;
        let there = |s: &Self| s.raw.raw("exclude_object_pick_image").is_some();
        self.until(Duration::from_secs(8), there)?;
        let path = self.raw.raw("exclude_object_pick_image").unwrap_or_default().to_owned();
        let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
        if name.is_empty() {
            return Ok(false);
        }
        if self.picture == path && !self.plan.parts.is_empty() {
            self.know(self.plan.clone(), true);
            return Ok(true);
        }
        let picture = self.http.get(&format!("/downloads/pickview/{}", url::encode(name))).max(8 << 20).send()?.good()?;
        let own = self.raw.at("exclude_object_names");
        let inside = own.as_str().and_then(|text| json::parse(text.as_bytes()).ok());
        let names: Vec<(u32, String)> = inside
            .as_ref()
            .unwrap_or(own)
            .list("")
            .iter()
            .filter_map(|n| Some((n.int("object_id").and_then(|id| u32::try_from(id).ok())?, n.raw("name")?.to_owned())))
            .collect();
        let Some(plan) = parts::from_picture(&picture.body, &names).filter(|p| !p.parts.is_empty()) else { return Ok(false) };
        self.picture = path;
        self.know(plan, true);
        Ok(true)
    }

    /// Asks for the parts of the running print. Only when a person wants to see them: old software may not know the question.
    fn ask_parts(&mut self) -> Result<()> {
        let newest = has_pictures(&self.raw);
        if newest && self.ask_pictures()? {
            return Ok(());
        }
        self.raw["_parts"] = Value::Null;
        self.get("reqPrintObjects")?;
        if self.until(Duration::from_secs(6), |s| s.raw.has("_parts"))? {
            return if self.plan.parts.is_empty() { Err(super::no_parts()) } else { Ok(()) };
        }
        self.raw["_asked"] = json!(true);
        self.status = status(&self.raw);
        Err(Error::new(Kind::Unsupported).say("This printer's software does not take this from here.").hint(if newest {
            "For this print, use its screen. Prints that are sent from here with \"Exclude objects\" switched on have what it needs."
        } else {
            "Use its screen. A newer software for the printer may help."
        }))
    }

    fn start(&mut self, file: &str, options: &Options) -> Result<()> {
        let path = self.path_of(file)?;
        let before = self.raw.int("err.errcode").unwrap_or(0);
        if options.timelapse.is_some() && self.raw.has("videoElapse") {
            self.set(json!({"videoElapse": i32::from(options.timelapse == Some(true))}))?;
        }
        for order in start_orders(&self.raw, &path, options)? {
            self.set(order)?;
        }
        let name = path.rsplit('/').next().unwrap_or_default().to_owned();
        let running = |s: &Self| {
            let error = s.raw.int("err.errcode").unwrap_or(0);
            let same = s.raw.raw("printFileName").is_some_and(|f| f.rsplit('/').next() == Some(name.as_str()));
            (s.status.state.has_job() && same) || (error != 0 && error != before)
        };
        let started = self.until(Duration::from_secs(25), running)?;
        if started && self.status.state.has_job() {
            return Ok(());
        }
        if let Some(problem) = self.status.problems.first().filter(|_| started) {
            return Err(Error::new(Kind::Refused)
                .say("The printer did not start the print.")
                .detail(format!("{}: {}", problem.code, problem.text)));
        }
        Err(Error::new(Kind::Timeout)
            .say("The printer did not confirm the start.")
            .hint("Look at the screen of the printer before you try again."))
    }
}

/// Asks the web server who it is: first the old open one, then the new encrypted one. Works without an answer, too.
/// A printer that was encrypted once has to stay so: another device must not get in by simply speaking plainly.
fn who(target: &Target, net: &Net) -> Result<(Value, Http)> {
    let host = &target.address.host;
    let place = |tls: bool, port: u16| Place { tls, host: host.clone(), port: Some(port), path: String::new() };
    let mut quick = net.clone();
    quick.limits.connect = net.limits.connect.min(Duration::from_secs(3));
    let doors = [place(false, target.port("http", 80)), place(true, target.port("https", 443))];
    let known = net.trust.known(&net.id).as_array().is_some_and(|k| !k.is_empty());
    for door in doors.iter().filter(|d| d.tls || !known) {
        let http = Http::new(quick.clone(), door.clone(), Login::None);
        match http.get("/info").max(64 * 1024).wait(Duration::from_secs(4)).send().and_then(|r| r.good()?.json()) {
            Ok(facts) if facts.is_object() => return Ok((facts, Http::new(net.clone(), door.clone(), Login::None))),
            Err(e) if matches!(e.kind, Kind::Certificate | Kind::Canceled) || known => return Err(e),
            _ => {}
        }
    }
    let [plain, _] = doors;
    Ok((json!({}), Http::new(net.clone(), plain, Login::None)))
}

/// The model of the printer at `address`, for lists of found printers.
pub fn describe(address: &str, net: &Net) -> Option<String> {
    let target = Target {
        id: net.id.clone(),
        family: crate::model::Family::Creality,
        address: Place::parse(address).ok()?,
        login: Default::default(),
        unit: String::new(),
        ports: Default::default(),
    };
    who(&target, net).ok()?.0.text("model").map(|code| model_name(&code))
}

fn connect(target: &Target, net: &Net, facts: &Value, secure: bool) -> Result<Ws> {
    let port = if secure {
        target.port("wss", facts.int("wssPort").and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0).unwrap_or(443))
    } else {
        target.port("ws", WS)
    };
    let place = Place { tls: secure, host: target.address.host.clone(), port: Some(port), path: String::new() };
    let http = Http::new(net.clone(), place, Login::None);
    match Ws::open(&http, "/", Some("wsslicer"), MESSAGE_MAX) {
        // some servers do not know the name of the protocol
        Err(e) if e.kind == Kind::WrongPrinter => Ws::open(&http, "/", None, MESSAGE_MAX),
        out => out,
    }
}

/// The paths in an answer to `reqGcodeFile`, in either of its two forms.
fn file_paths(value: &Value) -> Option<Vec<String>> {
    if value.has("retGcodeFileInfo2") {
        let list = value.list("retGcodeFileInfo2").iter().take(20_000);
        return Some(list.filter_map(|f| f.raw("path")).filter(|p| p.starts_with('/')).map(str::to_owned).collect());
    }
    // "folder:name:size:...;folder:name:..."
    let old = value.raw("retGcodeFileInfo.fileInfo")?;
    let one = |entry: &str| {
        let mut parts = entry.split(':');
        let (folder, name) = (parts.next()?.trim(), parts.next()?);
        (folder.starts_with('/') && !name.is_empty()).then(|| format!("{}/{name}", folder.trim_end_matches('/')))
    };
    Some(old.split(';').take(20_000).filter_map(one).collect())
}

/// The version in `printer hw ver:;printer sw ver:;DWIN hw ver:CR4CU220812S11;DWIN sw ver:1.3.5.22;`.
fn firmware(text: &str) -> Option<String> {
    let version = |key: &str| {
        text.split(';')
            .find_map(|part| part.split_once(':').filter(|(name, _)| name.trim().eq_ignore_ascii_case(key)))
            .map(|(_, version)| json::clean(version))
            .filter(|v| !v.is_empty())
    };
    version("DWIN sw ver").or_else(|| version("printer sw ver"))
}

/// The orders that start a print. The filaments of the file are called T1A to T1D, T2A and so on, whichever slot they come from.
fn start_orders(raw: &Value, path: &str, options: &Options) -> Result<Vec<Value>> {
    let test = i32::from(options.level_bed.unwrap_or(true));
    let used: Vec<(usize, &crate::model::Filament, &str)> =
        options.filaments.iter().enumerate().filter_map(|(i, f)| f.slot.as_deref().map(|slot| (i, f, slot))).collect();
    let outside = used.iter().filter(|(_, _, slot)| slot.starts_with("0-")).count();
    if used.is_empty() || outside == used.len() && used.len() == 1 {
        return Ok(vec![json!({"opGcodeFile": format!("printprt:{path}"), "enableSelfTest": test})]);
    }
    if outside > 0 {
        return Err(Error::new(Kind::Unsupported)
            .say("A print with several colors can only take filament from the CFS.")
            .hint("Choose a slot of the CFS for every color, or put the filament into it."));
    }
    let slots = slots(raw);
    let mut list = Vec::new();
    for (i, filament, id) in used {
        let slot = slots.iter().find(|s| s.id == id).ok_or_else(|| Error::new(Kind::Argument).detail("no such slot"))?;
        let (unit, place) = id.split_once('-').and_then(|(u, p)| Some((u.parse::<i64>().ok()?, p.parse::<i64>().ok()?))).unwrap_or((1, 0));
        let color = slot.colors.first().map_or(filament.color.as_str(), String::as_str);
        list.push(json!({
            "id": format!("T{}{}", i / 4 + 1, char::from(b'A' + (i % 4) as u8)),
            "type": if slot.material.is_empty() { &filament.material } else { &slot.material },
            "color": format!("#0{}", color.trim_start_matches('#').to_ascii_lowercase()),
            "boxId": unit,
            "materialId": place,
        }));
    }
    Ok(vec![json!({"colorMatch": {"path": path, "list": list}}), json!({"multiColorPrint": {"gcode": path, "enableSelfTest": test}})])
}

/// The status in common words, from everything the printer has reported.
pub fn status(raw: &Value) -> Status {
    let mut out = Status::default();
    let code = raw.raw("model").unwrap_or_default();
    let device = raw.int("deviceState").unwrap_or(0);
    let test = raw.int("withSelfTest").unwrap_or(0);
    let layers = raw.int("TotalLayer").and_then(|l| u32::try_from(l).ok()).filter(|l| *l > 0);
    let layer = raw.int("layer").and_then(|l| u32::try_from(l).ok());
    let percent = raw.num("printProgress").or_else(|| raw.num("dProgress"));
    let file = raw.raw("printFileName").unwrap_or_default();
    let changing = matches!(device, 10 | 11);
    let feed = raw.int("feedState").unwrap_or(0);
    let (state, stage) = match raw.int("state") {
        Some(1 | 9) if (1..100).contains(&test) => (State::Preparing, "Checking itself"),
        Some(9) => (State::Preparing, ""),
        Some(1) if changing => (State::Printing, "Changing filament"),
        Some(1) if layers.is_none() && layer.unwrap_or(0) == 0 && percent.unwrap_or(0.0) == 0.0 => (State::Preparing, ""),
        Some(1) => (State::Printing, ""),
        // a change of filament in the middle of a print looks like a pause between two prints
        Some(0) if device == 1 && !file.is_empty() && percent.is_some_and(|p| p > 0.0 && p < 100.0) => {
            (State::Printing, "Changing filament")
        }
        // somebody feeds by hand (the numbers are those of Creality Print's page)
        Some(0 | 2..=4) if matches!(feed, 1 | 2 | 4 | 101..=107) => (State::Busy, "Loading filament"),
        Some(0 | 2..=4) if matches!(feed, 11..=13 | 111..=113) => (State::Busy, "Unloading filament"),
        // between two prints the state stays what the last print left, and only this says that something moves
        Some(0 | 2..=4) if changing => (State::Busy, "Changing filament"),
        Some(0 | 2..=4) if device == 7 => (State::Busy, "Homing"),
        Some(0) if !file.is_empty() && percent.is_some_and(|p| p >= 100.0) => (State::Finished, ""),
        Some(0) => (State::Idle, ""),
        Some(2) => (State::Finished, ""),
        Some(3) => (State::Failed, ""),
        Some(4) => (State::Stopped, ""),
        Some(5) => (State::Paused, ""),
        Some(6) => (State::Pausing, ""),
        Some(7) => (State::Stopping, ""),
        Some(8) => (State::Resuming, ""),
        Some(101..=103) => (State::Busy, ""),
        _ => (State::Unknown, ""),
    };
    out.state = state;
    out.stage = stage.to_owned();
    if !file.is_empty() && !matches!(state, State::Idle | State::Unknown) {
        let mut job = Job::of(file);
        let running = matches!(state, State::Printing | State::Preparing | State::Paused | State::Pausing | State::Resuming);
        // it says 100 while the last minute is still printing
        job.percent = percent.map(|p| if running { p.min(99.0) } else { p });
        job.layer = layer;
        job.layers = layers;
        job.elapsed = raw.int("printJobTime").and_then(|t| u64::try_from(t).ok());
        job.left = raw.int("printLeftTime").and_then(|t| u64::try_from(t).ok()).filter(|t| *t > 0 && running);
        out.job = Some(job);
    }
    out.nozzles = Heat::new(raw.num("nozzleTemp"), raw.num("targetNozzleTemp"), raw.num("maxNozzleTemp")).known().into_iter().collect();
    out.bed = Heat::new(raw.num("bedTemp0"), raw.num("targetBedTemp0"), raw.num("maxBedTemp")).known();
    if raw.num("boxTemp").is_some_and(|t| t != 0.0) || is_k2(code) {
        out.chamber = Heat::new(raw.num("boxTemp"), raw.num("targetBoxTemp").filter(|_| is_k2(code)), raw.num("maxBoxTemp")).known();
    }
    (out.slots, out.units) = (slots(raw), units(raw));
    out.light = raw.flag("lightSw");
    out.speed = raw.int("curFeedratePct").and_then(|s| u16::try_from(s).ok()).filter(|s| *s > 0);
    out.storage = raw.at("_free").as_u64().map(|free| Storage { free: Some(free), ..Storage::default() });
    out.camera = match (raw.flag("video"), raw.flag("webrtcSupport")) {
        (Some(false), _) => CameraKind::None,
        (_, Some(true)) => CameraKind::WebRtc,
        (Some(true), _) => CameraKind::Pictures,
        _ => CameraKind::None,
    };
    out.problems = problems(raw, state);
    out.can = vec![Can::Upload, Can::Start, Can::Pause, Can::Stop, Can::Nozzle, Can::Bed, Can::Speed, Can::ClearProblem, Can::LevelBed];
    // it does not say so here, but the maker's published settings do, for all of them: 99999999 seconds
    out.own_off = Some(0);
    if out.light.is_some() {
        out.can.push(Can::Light);
    }
    if is_k2(code) {
        out.can.push(Can::Chamber);
    }
    if raw.has("videoElapse") {
        out.can.push(Can::Timelapse);
        out.timelapse = raw.flag("videoElapse");
    }
    if out.slots.iter().any(|s| !s.external) {
        out.can.push(Can::PickSlots);
        out.refill = raw.flag("boxConfig.autoRefill");
    }
    if out.refill.is_some() {
        out.can.push(Can::Refill);
    }
    // the holder alone was never tried
    let free = !state.has_job() && !matches!(state, State::Busy | State::Unknown);
    by_hand(raw, free, &mut out);
    if free && out.slots.iter().any(|s| !s.external && s.filled == Filled::Loaded) {
        out.can.extend([Can::Fill, Can::Load, Can::Reread]);
    }
    out.can.extend([Can::Names, Can::Records]);
    let pictures = raw.flag("_pictures") == Some(true);
    out.with_parts(parts::Now {
        count: raw.has("_parts").then(|| raw.list("_parts").len()),
        skipped: if pictures { parts::numbers_in(raw.at("excluded_object_ids")) } else { parts::names_in(raw.at("excluded_objects")) },
        current: if pictures {
            raw.int("current_object_id").filter(|id| *id >= 0).map(|id| id.to_string())
        } else {
            raw.raw("current_object").filter(|c| !c.is_empty()).map(str::to_owned)
        },
    });
    // Only the newest software says by itself that it can leave out parts. With any other it takes a question, and then either
    // the parts come or nothing.
    if !raw.has("_told") && !has_pictures(raw) {
        let asked = raw.flag("_asked") == Some(true);
        out.can.retain(|c| *c != Can::Skip || !asked);
        out.can.iter_mut().filter(|c| **c == Can::Skip).for_each(|c| *c = Can::MaySkip);
    }
    out
}

/// Nobody has moved it for so long. A real one tells where it is every now and then, and was up to 0.7 s behind.
const STILL: Duration = Duration::from_millis(900);

/// `deviceState` while it finds its start position.
const HOMING: i64 = 7;

/// Where its head is and how its fans turn; what it says of its own tuning. `X:225.00 Y:345.00 Z:173.00`
fn by_hand(raw: &Value, free: bool, out: &mut Status) {
    let three = |key: &str| {
        let mut all = raw.raw(key)?.split_whitespace().zip(["X:", "Y:", "Z:"]).map(|(word, axis)| word.strip_prefix(axis)?.parse::<f64>().ok());
        Some([all.next()??, all.next()??, all.next()??])
    };
    let moving = raw.int("deviceState") == Some(HOMING);
    out.axes = three("autohome").map(|homed| Axes {
        // while it looks for its start, and for a moment after an order, what it says means nothing
        at: three("curPosition").filter(|at| !moving && *at != [0.0; 3]),
        homed: Some(homed.map(|h| h > 0.0)),
        range: None,
        home_heats: is_k2(raw.raw("model").unwrap_or_default()),
        guarded: false,
    });
    if out.axes.is_some() && free {
        out.can.push(Can::Move);
    }
    for (key, id, name) in [("modelFanPct", "P0", "part"), ("caseFanPct", "P1", "case"), ("auxiliaryFanPct", "P2", "side")] {
        if let Some(percent) = raw.int(key).and_then(|p| u8::try_from(p).ok()).filter(|p| *p <= 100) {
            out.fans.push(Fan { id: id.into(), name: name.into(), percent: Some(percent) });
        }
    }
    if !out.fans.is_empty() {
        out.can.push(Can::Fans);
    }
    out.tune = Tune {
        flow: raw.int("curFlowratePct").and_then(|f| u16::try_from(f).ok()).filter(|f| *f > 0),
        offset: raw.num("curZOffset"),
        advance: raw.num("pressureAdvance"),
        acceleration: raw.num("accelerationLimits").filter(|a| *a > 0.0),
        velocity: raw.num("velocityLimits").filter(|v| *v > 0.0),
    };
}

/// What the newest software says about the parts of a print.
const PICTURES: [&str; 5] =
    ["exclude_object_top_image", "exclude_object_pick_image", "current_object_id", "excluded_object_ids", "exclude_object_names"];

/// The printer leaves out parts by their numbers in a picture, which has to be in the print file.
fn has_pictures(raw: &Value) -> bool {
    raw.list("features").iter().any(|f| f.as_str() == Some("printInfo.objectExclusionInfoFromImage"))
}

/// It measures how much is on the spools.
fn tells_rest(raw: &Value) -> bool {
    raw.list("features").iter().any(|f| f.as_str() == Some("printSettings.filamentRemaining"))
}

/// The printer's mark for "no filament".
fn no_filament(raw: &Value) -> bool {
    raw.flag("materialStatus") == Some(true) || raw.flag("materialDetector1") == Some(true)
}

/// Tells a fresh "no filament" from an old one. Some printers keep the mark for days without a reason, and with a CFS the
/// spool holder may just be empty. Only a mark that came shortly before a pause, or in it, is the reason for the pause.
#[derive(Default)]
struct Runout {
    /// When the mark came. `None`: there is no mark.
    since: Option<Instant>,
    old: bool,
    /// Something was heard from the printer before.
    known: bool,
}

impl Runout {
    const FRESH: Duration = Duration::from_secs(60);

    /// Before a report is taken in: a mark that did not stop the printer for a while means nothing.
    fn before(&mut self, paused: bool, now: Instant) {
        if !paused && self.since.is_some_and(|since| now.duration_since(since) > Self::FRESH) {
            self.old = true;
        }
    }

    /// After a report was taken in. Returns true if the mark is an old one.
    fn after(&mut self, mark: bool, paused: bool, now: Instant) -> bool {
        if !mark {
            (self.since, self.old) = (None, false);
        } else if self.since.is_none() {
            self.since = Some(now);
            self.old = !self.known && !paused;
        }
        self.known = true;
        self.old
    }
}

fn problems(raw: &Value, state: State) -> Vec<Problem> {
    let mut out = Vec::new();
    if state == State::Paused && no_filament(raw) && raw.flag("_old_runout") != Some(true) {
        out.push(Problem {
            code: "filament".into(),
            text: "The filament ran out. Put in a new spool and go on with the print.".into(),
            ..Problem::default()
        });
    }
    let code = raw.int("err.errcode").unwrap_or(0);
    if code != 0 {
        let text = error_text(code);
        out.push(Problem {
            code: code.to_string(),
            text: if text.is_empty() { "The printer reports a problem. Its screen shows more about it.".into() } else { text.to_owned() },
            link: String::new(),
            mild: matches!(state, State::Printing | State::Preparing | State::Idle | State::Finished),
        });
    }
    if raw.int("repoPlrStatus") == Some(1) {
        out.push(Problem {
            code: "power".into(),
            text: "The power was off during a print. The printer asks whether to go on: answer at its screen.".into(),
            ..Problem::default()
        });
    }
    out
}

/// Our own words for the error numbers that are known.
fn error_text(code: i64) -> &'static str {
    match code {
        1 => "A motor driver has a problem.",
        2 => "The printer has an internal problem. Switch it off and on.",
        3 => "Two parts of the printer cannot talk to each other. Switch it off and on.",
        4 | 209 => "A heater does not get warm as it should.",
        6 => "The extruder has a problem.",
        7 => "The file moves beyond the edges of this printer. Check that the right printer was chosen for slicing.",
        9 => "The vibration sensor has a problem.",
        10 | 204 => "A fan has a problem.",
        101 | 206 => "The camera noticed a problem with the print.",
        115 => "The power was off during a print.",
        201 => "The chamber temperature is wrong.",
        205 => "The network of the printer has a problem.",
        207 => "The height sensor has a problem.",
        208 => "The print file has a problem. Send it again.",
        508 => "The storage of the printer is nearly full. Delete old files.",
        800 => "An axis cannot move freely.",
        2839 | 2939 => "The filament ran out or is missing.",
        _ => "",
    }
}

fn slots(raw: &Value) -> Vec<Slot> {
    let mut out = Vec::new();
    let boxes = raw.list("boxsInfo.materialBoxs");
    let count = boxes.iter().filter(|b| b.int("type").unwrap_or(0) != 1).count();
    for unit in boxes.iter().take(32) {
        let Some(id) = unit.int("id").filter(|id| (0..1000).contains(id)) else { continue };
        let external = unit.int("type") == Some(1);
        if !external && unit.int("state") == Some(0) {
            continue; // it was there once
        }
        // several kinds at one printer: then each says its own
        let (kind_of_box, name) = box_kind(unit.raw("materialBoxName").or_else(|| raw.raw("boxsInfo.name")).unwrap_or_default());
        for material in unit.list("materials").iter().take(16) {
            let Some(place) = material.int("id").filter(|p| (0..100).contains(p)) else { continue };
            let kind = material.text("type").unwrap_or_default();
            let filled = match material.int("state") {
                Some(0) => Filled::Empty,
                // it says so of the holder even when nobody has told it what hangs there
                _ if external && kind.is_empty() => Filled::Unknown,
                Some(1 | 2) => Filled::Loaded,
                _ if kind.is_empty() => Filled::Unknown,
                _ => Filled::Loaded,
            };
            let empty = filled == Filled::Empty && !external;
            let degrees = |key: &str| material.int(key).and_then(|t| u16::try_from(t).ok()).filter(|t| *t > 0);
            // Only a spool with a chip (2) tells how much is left. One that a person has set (1) says 100 until it is empty.
            let measured = material.int("state") == Some(2) && (kind_of_box == "cfs_c" || tells_rest(raw)) && !external;
            let percent = material.int("percent").and_then(|p| u8::try_from(p).ok()).filter(|p| (1..=100).contains(p) && measured);
            out.push(Slot {
                id: format!("{id}-{place}"),
                label: if external { "Spool holder".into() } else { format!("{id}{}", char::from(b'A' + (place % 26) as u8)) },
                unit: match (external, count > 1) {
                    (true, _) => String::new(),
                    (false, true) => format!("{name} {id}"),
                    (false, false) => name.to_owned(),
                },
                filled,
                colors: if empty {
                    Vec::new()
                } else {
                    material.raw("color").into_iter().flat_map(|c| c.split([',', ';'])).take(8).filter_map(json::color).collect()
                },
                material: if empty { String::new() } else { kind },
                name: if empty { String::new() } else { material.text("name").unwrap_or_default() },
                brand: if empty { String::new() } else { material.text("vendor").unwrap_or_default() },
                percent,
                grams: None,
                temps: degrees("minTemp").zip(degrees("maxTemp")),
                number: if empty { String::new() } else { material.text("rfid").unwrap_or_default() },
                pressure: material.num("pressure").filter(|p| (0.0..10.0).contains(p)),
                tag: material.int("state") == Some(2) && !external,
                active: material.flag("selected") == Some(true),
                external,
                // one print cannot take from the box and from the holder
                beside: false,
            });
        }
    }
    out
}

/// The list of filaments out of an answer, without the thousand settings of each.
fn filaments(value: &Value) -> Vec<Entry> {
    let one = |material: &Value| {
        let base = material.at("base");
        let degrees = |key: &str| base.int(key).and_then(|t| u16::try_from(t).ok()).unwrap_or(0);
        Some(Entry {
            number: base.text("id")?,
            brand: base.text("brand").unwrap_or_default(),
            name: base.text("name")?,
            // spelled like this in all versions
            material: base.text("meterialType")?,
            temps: (degrees("minTemp"), degrees("maxTemp")),
            pressure: material.num("kvParam.pressure_advance").filter(|p| (0.0..10.0).contains(p)).unwrap_or(0.0),
        })
    };
    value.list("retMaterials").iter().take(2000).filter_map(one).collect()
}

/// The kinds of boxes by the number of their model, as Creality Print has them: the name in `units.rs`, and for people.
fn box_kind(number: &str) -> (&'static str, &'static str) {
    match number {
        "MF040" => ("cfs_lite", "CFS Lite"),
        "MF042" => ("cfs_2", "CFS 2"),
        "MF046" => ("cfs_mini", "CFS Mini"),
        "MF049" | "MF054" => ("cfs_nano", "CFS Nano"),
        "MF050" => ("cfs_c", "CFS-C"),
        _ => ("cfs", "CFS"),
    }
}

fn units(raw: &Value) -> Vec<UnitNow> {
    let boxes: Vec<&Value> =
        raw.list("boxsInfo.materialBoxs").iter().take(32).filter(|b| b.int("type") != Some(1) && b.int("state") != Some(0)).collect();
    let one = |unit: &&Value| {
        let id = unit.int("id")?;
        let (kind, name) = box_kind(unit.raw("materialBoxName").or_else(|| raw.raw("boxsInfo.name")).unwrap_or_default());
        let label = if boxes.len() > 1 { format!("{name} {id}") } else { name.to_owned() };
        let mut out = UnitNow::new(kind, label, unit.list("materials").len().clamp(1, 16));
        out.air = unit.int("humidity").and_then(|h| u8::try_from(h).ok()).filter(|h| (1..=100).contains(h)).map(Air::Percent);
        out.degrees = unit.num("temp").filter(|t| (1.0..=120.0).contains(t));
        // each half of a CFS 2 by itself; 1: started by a person, 2: by the box
        out.drying = raw.list("materialBinStatus").iter().any(|b| b.int("addr") == Some(id) && matches!(b.int("mode"), Some(1 | 2)));
        Some(out)
    };
    boxes.iter().filter_map(one).collect()
}

impl Link for Creality {
    fn info(&self) -> &Info {
        &self.info
    }

    fn status(&self) -> &Status {
        &self.status
    }

    fn step(&mut self) -> Result<Duration> {
        self.listen(Duration::from_millis(250))?;
        let quiet = self.ws.heard.elapsed();
        if quiet > self.net.limits.silence * 2 {
            return Err(Error::new(Kind::Lost).detail("no sign of life"));
        }
        if quiet > self.net.limits.silence && self.probed.is_none_or(|t| t < self.ws.heard) {
            self.probed = Some(Instant::now());
            self.get("ReqPrinterPara")?;
        }
        // colors and amounts change while printing, and only an answer tells
        let feeds = matches!(self.status.stage.as_str(), "Loading filament" | "Unloading filament");
        let over = std::mem::replace(&mut self.feeds, feeds) && !feeds;
        if over || self.boxes_asked.is_some_and(|t| t.elapsed() > Duration::from_secs(30)) {
            self.ask_boxes()?;
        }
        Ok(Duration::ZERO)
    }

    fn act(&mut self, action: &Action) -> Result<()> {
        let short = Duration::from_secs(3);
        match action {
            Action::Pause => {
                self.set(json!({"pause": 1}))?;
                if !self.until(Duration::from_secs(12), |s| matches!(s.status.state, State::Paused | State::Pausing))? {
                    return Err(Error::new(Kind::Busy)
                        .say("The printer did not pause.")
                        .hint("While it checks itself or moves to the start it does not listen. Try again in a moment."));
                }
            }
            Action::Resume => {
                self.set(json!({"pause": 0}))?;
                if !self.until(Duration::from_secs(12), |s| !matches!(s.status.state, State::Paused))? {
                    return Err(Error::new(Kind::Refused).say("The printer did not go on."));
                }
            }
            Action::Stop => {
                self.set(json!({"stop": 1}))?;
                if !self.until(Duration::from_secs(12), |s| s.status.state == State::Stopping || !s.status.state.has_job())? {
                    return Err(Error::new(Kind::Refused).say("The printer did not stop.").hint("Stop it at its screen."));
                }
            }
            Action::Start { file, options, .. } => self.start(file, options)?,
            Action::Nozzle { degrees, .. } => {
                let want = degrees.round();
                self.set(json!({"nozzleTempControl": want as i64}))?;
                self.until(short, |s| s.raw.num("targetNozzleTemp") == Some(want))?;
            }
            Action::Bed { degrees } => {
                let want = degrees.round();
                self.set(json!({"bedTempControl": {"num": 0, "val": want as i64}}))?;
                self.until(short, |s| s.raw.num("targetBedTemp0") == Some(want))?;
            }
            Action::Chamber { degrees } => self.set(json!({"boxTempControl": degrees.round() as i64}))?,
            Action::Light { on } => {
                self.set(json!({"lightSw": i32::from(*on)}))?;
                self.until(short, |s| s.status.light == Some(*on))?;
            }
            Action::Refill { on } => {
                // the printer takes all of its settings for the box at once, so the others go back as they are
                let mut all = json!({"autoRefill": i32::from(*on)});
                // which ones there are differs from one software to the next
                for (key, now) in self.raw.at("boxConfig").as_object().into_iter().flatten().filter(|(key, _)| *key != "autoRefill") {
                    all[key.as_str()] = now.clone();
                }
                self.set(json!({"boxConfig": all}))?;
                let done = self.until(short, |s| s.status.refill == Some(*on))?;
                if !done {
                    self.get("boxConfig")?;
                    self.until(short, |s| s.status.refill == Some(*on))?;
                }
            }
            Action::Fill { slot, entry, color } => {
                let order = self.fill_order(slot, entry, color)?;
                let of = |s: &Self| s.status.slots.iter().find(|now| now.id == *slot).cloned();
                let before = of(self).and_then(|now| now.colors.first().cloned());
                self.set(json!({"modifyMaterial": order}))?;
                // it tells all slots by itself as soon as it has written this one
                let shows = |s: &Self| of(s).is_some_and(|now| entry.shown(color, &now));
                if !self.until(Duration::from_secs(4), shows)? {
                    self.ask_boxes()?;
                    if !self.until(Duration::from_secs(5), shows)? {
                        // it may have made another color of it; what counts is what it says now
                        let other = of(self).and_then(|now| {
                            let new = now.colors.first().cloned().unwrap_or_default();
                            (before.as_ref() != Some(&new) && entry.shown(&new, &now)).then_some(())
                        });
                        other.ok_or_else(|| {
                            Error::new(Kind::Timeout)
                                .say("The printer has not confirmed this.")
                                .hint("Look at its screen what it shows for this slot.")
                        })?;
                    }
                }
            }
            Action::Load { .. } | Action::Unload | Action::Reread { .. } => self.feed(action)?,
            // only a CFS 2 dries. Its order is known, but not how its two halves are meant, and it was never seen
            Action::Dry { .. } => return Err(super::unsupported()),
            Action::Speed { percent } => {
                self.set(json!({"setFeedratePct": percent}))?;
                self.until(short, |s| s.status.speed == Some(*percent))?;
            }
            Action::ClearProblem => {
                self.set(json!({"cleanErr": 1}))?;
                self.until(short, |s| s.raw.int("err.errcode") == Some(0))?;
            }
            Action::Skip { parts, .. } => {
                // the newest word on what is out already and what is being printed
                self.ask_parts()?;
                let now = self.status.parts.clone().unwrap_or_default();
                let all = self.plan.ids();
                let pictures = self.raw.flag("_pictures") == Some(true);
                let fresh = parts::check(&all, &now.skipped, parts)?;
                if now.current.as_ref().is_some_and(|c| fresh.contains(c)) {
                    return Err(Error::new(Kind::Busy)
                        .say("This part is being printed at this moment.")
                        .hint("Creality printers only leave out the others. Try again when the printer is at another part."));
                }
                for id in &fresh {
                    self.set(match id.parse::<u32>() {
                        Ok(number) if pictures => json!({"excludeObjectIds": [number]}),
                        _ => json!({"excludeObjects": [id]}),
                    })?;
                }
                let gone = |s: &Self| s.status.parts.as_ref().is_some_and(|p| fresh.iter().all(|f| p.skipped.contains(f)));
                for _ in 0..5 {
                    if self.until(Duration::from_secs(2), gone)? {
                        return Ok(());
                    }
                    self.get(if pictures { "reqExcludeObjectImages" } else { "reqPrintObjects" })?;
                }
                return Err(Error::new(Kind::Timeout)
                    .say("The printer did not confirm that it leaves out this part.")
                    .hint("Look at the plate again, or at the screen of the printer."));
            }
            Action::Refresh => {
                self.get("ReqPrinterPara")?;
                self.get("spaceInfo")?;
                self.ask_boxes()?;
            }
            Action::Move { axis: 'E', .. } => return Err(super::unsupported()),
            Action::Move { axis, mm, .. } => {
                // It only knows steps, no places. Another device may have moved it since it told its height, and then this step would end in the plate
                let nearer = if *axis == 'Z' && *mm < 0.0 { Some(self.nearer(*mm)?) } else { None };
                let mm = nearer.as_ref().unwrap_or(mm);
                // by so many millimeters, as slowly as the maker's page does it
                let pace = if *axis == 'Z' { 600 } else { 3000 };
                let way = format!("{mm:.2}");
                let way = way.trim_end_matches('0').trim_end_matches('.');
                let i = "XYZ".find(*axis).unwrap_or(0);
                let at = |s: &Self| s.status.axes.as_ref().and_then(|a| a.at).map(|at| at[i]);
                let from = at(self);
                self.set(json!({"setPosition": format!("{axis}{way} F{pace}")}))?;
                // A real one first says 0, 0, 0 for a moment, then the places on the way. The next step is reckoned from here, so it counts only when
                // it is where it was sent.
                let time = Duration::from_secs_f64(mm.abs() / f64::from(pace) * 60.0) + Duration::from_secs(4);
                // Close to it is not there yet: the next step would begin where this one has not ended. Only a head that stands still may be a little off
                let last = std::cell::Cell::new((f64::NAN, Instant::now()));
                let there = self.until(time, |s| {
                    let Some((from, now)) = from.zip(at(s)) else { return false };
                    if last.get().0 != now {
                        last.set((now, Instant::now()));
                    }
                    let off = (now - from - mm).abs();
                    off < 0.006 || off < 0.06 && last.get().1.elapsed() > Duration::from_millis(600)
                })?;
                // at its own end it stops before that
                if !there && (i == 2 || at(self) == from) {
                    // where the nozzle is over the plate is not known any more, until it says so again
                    self.raw["curPosition"] = Value::Null;
                    self.status = status(&self.raw);
                    return Err(Error::new(Kind::Timeout).say("The printer has not confirmed this.").hint("Look whether it moves before you try again."));
                }
            }
            Action::Home { axes } => {
                // it only knows these two, and the second would be lost while the first is under way
                for (one, order) in [(['X', 'Y'].as_slice(), "X Y"), (['Z'].as_slice(), "Z")] {
                    if !axes.is_empty() && !axes.contains(one) {
                        continue;
                    }
                    if !self.until(Duration::from_secs(60), |s| s.raw.int("deviceState") != Some(HOMING))? {
                        return Err(Error::new(Kind::Timeout)
                            .say("The printer hasn't found its start yet.")
                            .hint("Look at it, and try again when it stands still."));
                    }
                    // somebody may have started something at its screen meanwhile
                    crate::hands::free(self.status.state)?;
                    self.set(json!({"autohome": order}))?;
                    if !self.until(short, |s| s.raw.int("deviceState") == Some(HOMING))? {
                        return Err(Error::new(Kind::Timeout)
                            .say("The printer has not confirmed this.")
                            .hint("Look whether it moves before you try again."));
                    }
                }
            }
            Action::Fan { id, percent } => {
                let fan = self.status.fans.iter().find(|f| f.id == *id).ok_or_else(|| Error::new(Kind::NotFound).detail(json::clean(id)))?;
                let line = format!("M106 {} S{}", fan.id, (f64::from(*percent) * 2.55).round());
                self.set(json!({"gcodeCmd": line}))?;
                let near = |now: u8| now.abs_diff(*percent) <= 1;
                self.until(short, |s| s.status.fans.iter().any(|f| f.id == *id && f.percent.is_some_and(near)))?;
            }
            // it tells its flow, its height and its pressure advance, but no order for them is known
            Action::Spool { .. }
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
        Ok(Box::new(Sender { http: Http::new(net, self.http.place.clone(), Login::None), pictures: has_pictures(&self.raw) }))
    }

    fn parts(&mut self, _net: Net) -> Result<Layout> {
        self.ask_parts()?;
        Ok(Layout::Known(self.plan.clone()))
    }

    fn records(&mut self) -> Result<Records> {
        self.lists = [None, None, None];
        self.files = None;
        // one after the other: the lists are long, and the printer works on something else meanwhile
        for (i, question) in LIST_QUESTIONS.iter().enumerate() {
            self.get(question)?;
            self.until(Duration::from_secs(5), |s| s.lists[i].is_some() || i == 0 && s.files.is_some())?;
        }
        let [files, prints, films] = std::mem::take(&mut self.lists);
        // older software tells its files in another way: only the names
        let files = files.or_else(|| Some(self.files.as_ref()?.iter().map(|path| Record::named(path)).collect()));
        if files.is_none() && prints.is_none() && films.is_none() {
            return Err(Error::new(Kind::Timeout).say("The printer did not tell its files.").hint("Look at its screen."));
        }
        Ok(Records { files, prints, films })
    }

    fn filaments(&mut self) -> Result<Vec<Entry>> {
        if self.filaments.is_empty() {
            self.get("reqMaterials")?;
            if !self.until(Duration::from_secs(12), |s| !s.filaments.is_empty())? {
                return Err(Error::new(Kind::Timeout)
                    .say("The printer did not send its list of filaments.")
                    .hint("Choose the filament for this slot at its screen."));
            }
        }
        Ok(self.filaments.clone())
    }

    fn camera(&mut self, net: Net) -> Result<Camera> {
        let host = self.target.address.host.clone();
        let http = |tls: bool, port: u16| {
            Http::new(net.clone(), Place { tls, host: host.clone(), port: Some(port), path: String::new() }, Login::None)
        };
        match self.status.camera {
            CameraKind::WebRtc => {
                let coded = self.raw.list("features").iter().any(|f| f.as_str() == Some("videoInfo.videoEncryption"));
                if coded && self.secure {
                    // the encrypted way wants a fresh token
                    self.get("getToken")?;
                    self.until(Duration::from_secs(5), |s| s.raw.has("videoToken"))?;
                    let token = self.raw.text("videoToken").unwrap_or_default();
                    let port = self.raw.int("_videoPort").and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0).unwrap_or(443);
                    let path = if token.is_empty() {
                        "/call/webrtc_local".to_owned()
                    } else {
                        format!("/call/webrtc_local?token={}", url::encode(&token))
                    };
                    return Ok(Camera::WebRtc { http: http(true, self.target.port("webrtc", port)), path });
                }
                Ok(Camera::WebRtc { http: http(false, self.target.port("webrtc", 8000)), path: "/call/webrtc_local".into() })
            }
            CameraKind::Pictures => {
                Ok(Camera::Stream { http: http(false, self.target.port("mjpeg", 8080)), path: "/?action=stream".into() })
            }
            _ => Err(super::no_camera()),
        }
    }

    fn close(self: Box<Self>) {
        self.ws.close();
    }
}

struct Sender {
    http: Http,
    /// The printer wants pictures in its files.
    pictures: bool,
}

impl Uploader for Sender {
    fn name(&self, wanted: &str) -> String {
        safe_name(wanted, plain_letter, 120)
    }

    fn send(&mut self, file: &mut LocalFile, name: &str, _: Option<&Options>, told: &mut dyn FnMut(u64)) -> Result<Sent> {
        if !(name.ends_with(".gcode") || name.ends_with(".3mf")) {
            return Err(wrong_sort("Creality printers need a .gcode file."));
        }
        if self.pictures && name.ends_with(".gcode") {
            // without them it prints as well, only no part can be left out then
            let _ = file.rewrite(|from, to| crate::marks::mark(from, to));
        }
        let size = file.size;
        let feed = Feed { before: Vec::new(), file: &mut file.file, from: 0, size, after: Vec::new(), told };
        let reply = self
            .http
            .post(&format!("/upload/{}", url::encode(name)))
            .wait(self.http.net.limits.digest)
            .multipart(&[], "file", name, feed)
            .send()?;
        let words = reply.words();
        if reply.ok() && reply.text().contains("OK") {
            return Ok(Sent { file: name.to_owned(), started: false });
        }
        let lower = words.to_lowercase();
        if ["space", "full", "storage", "memory"].iter().any(|w| lower.contains(w)) {
            return Err(Error::new(Kind::Full).detail(words));
        }
        if reply.ok() { Err(Error::new(Kind::Refused).say("The printer did not take the file.").detail(words)) } else { Err(reply.error()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Filament;
    use proptest::prelude::*;

    /// The way a K2 Plus with one CFS reports; made up, after the shape in the maker's open source and public notes.
    fn k2() -> Value {
        json!({
            "model": "F008", "hostname": "K2Plus-0000", "state": 0, "deviceState": 0, "nozzleTemp": "25.310000", "targetNozzleTemp": 0, "maxNozzleTemp": 350,
            "bedTemp0": "24.1", "targetBedTemp0": 0, "maxBedTemp": 120, "boxTemp": 27, "targetBoxTemp": 0, "maxBoxTemp": 60, "cfsConnect": 1, "lightSw": 1,
            "video": 1, "webrtcSupport": 1, "features": ["videoInfo.videoEncryption", "printSettings.filamentRemaining"], "curFeedratePct": 100, "err": {"errcode": 0, "key": 0, "value": ""}, "printFileName": "", "materialStatus": 0,
            "modelVersion": "printer hw ver:;printer sw ver:;DWIN hw ver:CR0CN240110C10;DWIN sw ver:1.1.3.13;",
            "boxsInfo": {"name": "MF003", "materialBoxs": [
                {"id": 0, "state": 0, "type": 1, "materials": [{"id": 0, "vendor": "Generic", "type": "PLA", "name": "Generic PLA", "color": "#0ffffff", "minTemp": 190, "maxTemp": 240, "percent": 100, "state": 1, "selected": 0}]},
                {"id": 1, "state": 1, "type": 0, "temp": 25, "humidity": 40, "materials": [
                    {"id": 0, "vendor": "Creality", "type": "PLA", "name": "Hyper PLA", "color": "#0ff0000", "minTemp": 190, "maxTemp": 240, "percent": 80, "state": 2, "selected": 1},
                    {"id": 1, "vendor": "Creality", "type": "PETG", "name": "Hyper PETG", "color": "#000ff00", "percent": 100, "state": 1},
                    {"id": 2, "vendor": "", "type": "", "name": "", "color": "#0ffffff", "state": 0},
                    {"id": 3, "vendor": "x", "type": "ABS", "color": "#00000ff,#0ffff00", "state": 1}
                ]}
            ]}
        })
    }

    fn with(change: Value) -> Status {
        let mut raw = k2();
        json::merge(&mut raw, change);
        status(&raw)
    }

    #[test]
    fn idle_printer_with_box() {
        let s = status(&k2());
        assert_eq!((s.state, &s.job), (State::Idle, &None));
        assert_eq!(s.nozzles[0], Heat { now: Some(25.31), target: Some(0.0), max: Some(350.0) });
        assert_eq!(s.chamber.unwrap().max, Some(60.0));
        assert_eq!(
            s.slots.iter().map(|s| (s.id.as_str(), s.label.as_str(), s.filled)).collect::<Vec<_>>(),
            [
                ("0-0", "Spool holder", Filled::Loaded),
                ("1-0", "1A", Filled::Loaded),
                ("1-1", "1B", Filled::Loaded),
                ("1-2", "1C", Filled::Empty),
                ("1-3", "1D", Filled::Loaded),
            ]
        );
        assert_eq!(
            (s.slots[1].colors[0].as_str(), s.slots[1].percent, s.slots[1].active, s.slots[1].unit.as_str()),
            ("#FF0000", Some(80), true, "CFS")
        );
        assert_eq!((s.slots[2].percent, s.slots[4].colors.len()), (None, 2));
        assert_eq!(s.camera, CameraKind::WebRtc);
        assert!(s.can.contains(&Can::PickSlots) && s.can.contains(&Can::Chamber));
        assert_eq!(firmware("printer hw ver:;printer sw ver:;DWIN hw ver:F005;DWIN sw ver:V1.1.0.17;").as_deref(), Some("V1.1.0.17"));
        assert_eq!((model_name("F008"), model_name("K1C"), model_name("F999")), ("K2 Plus".into(), "K1C".into(), "F999".into()));
    }

    #[test]
    fn states() {
        let file = "/mnt/UDISK/printer_data/gcodes/a b_PLA.gcode";
        let print = |more: Value| {
            let mut change = json!({"printFileName": file, "deviceState": 1, "printProgress": 45, "layer": 10, "TotalLayer": 100, "printLeftTime": 300, "printJobTime": 200});
            json::merge(&mut change, more);
            with(change)
        };
        let s = print(json!({"state": 1, "withSelfTest": 100}));
        let job = s.job.unwrap();
        assert_eq!(
            (s.state, job.name.as_str(), job.percent, job.left, job.layers),
            (State::Printing, "a b_PLA", Some(45.0), Some(300), Some(100))
        );
        assert_eq!(print(json!({"state": 1, "withSelfTest": 35})).stage, "Checking itself");
        assert_eq!(print(json!({"state": 9, "printProgress": 0})).state, State::Preparing);
        assert_eq!(print(json!({"state": 1, "printProgress": 100})).job.unwrap().percent, Some(99.0));
        assert_eq!(print(json!({"state": 0, "deviceState": 1})).state, State::Printing);
        assert_eq!(print(json!({"state": 0, "deviceState": 0, "printProgress": 100})).state, State::Finished);
        assert_eq!(print(json!({"state": 0, "deviceState": 0, "printProgress": 0})).state, State::Idle);
        for (number, want) in [
            (2, State::Finished),
            (3, State::Failed),
            (4, State::Stopped),
            (5, State::Paused),
            (6, State::Pausing),
            (7, State::Stopping),
            (8, State::Resuming),
            (102, State::Busy),
            (77, State::Unknown),
        ] {
            assert_eq!(print(json!({"state": number})).state, want, "{number}");
            assert_eq!(print(json!({"state": number.to_string()})).state, want, "as text: {number}");
        }
        // a real K2 Plus: the last print is still "finished" while it homes
        for state in [0, 2, 4] {
            let s = with(json!({"deviceState": 7, "state": state}));
            assert_eq!((s.state, s.stage.as_str()), (State::Busy, "Homing"), "{state}");
        }
        assert_eq!(print(json!({"state": 1, "deviceState": 7})).state, State::Printing);
    }

    #[test]
    fn an_old_runout_mark_is_no_reason_for_a_pause() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        // there from the start (K1C, or an empty spool holder next to a CFS): never the reason
        let mut r = Runout::default();
        assert!(r.after(true, false, at(0)));
        r.before(false, at(1));
        assert!(r.after(true, true, at(1)));
        // it goes away and comes back in a pause: a real one, however long the pause lasts
        r.before(true, at(2));
        assert!(!r.after(false, false, at(2)));
        r.before(false, at(3));
        assert!(!r.after(true, false, at(3)));
        r.before(false, at(5));
        assert!(!r.after(true, true, at(5)));
        r.before(true, at(900));
        assert!(!r.after(true, true, at(900)));
        // the print went on for minutes with the mark: not the reason for a later pause
        let mut r = Runout::default();
        r.after(false, false, at(0));
        r.after(true, false, at(10));
        r.before(false, at(200));
        assert!(r.after(true, true, at(200)));
        // first seen in a pause: could be the reason, so say it
        assert!(!Runout::default().after(true, true, at(0)));
        assert!(with(json!({"state": 5, "materialStatus": 1, "_old_runout": true})).problems.is_empty());
    }

    #[test]
    fn runout_only_counts_in_a_pause() {
        assert!(with(json!({"state": 1, "materialStatus": 1})).problems.is_empty());
        assert_eq!(with(json!({"state": 5, "materialStatus": 1})).problems[0].code, "filament");
        let s = with(json!({"err": {"errcode": 208, "key": 5}, "state": 3}));
        assert_eq!((s.problems[0].code.as_str(), s.problems[0].mild), ("208", false));
        assert!(with(json!({"err": {"errcode": 99_999}})).problems[0].text.contains("screen"));
    }

    #[test]
    fn names_of_filaments_in_the_start_order() {
        let pick = |slot: &str| Filament { slot: Some(slot.into()), material: "PLA".into(), color: "#112233".into() };
        let path = "/x/a.gcode";
        let start =
            |filaments: Vec<Filament>| start_orders(&k2(), path, &Options { filaments, level_bed: Some(false), ..Options::default() });
        assert_eq!(start(vec![]).unwrap(), [json!({"opGcodeFile": "printprt:/x/a.gcode", "enableSelfTest": 0})]);
        assert_eq!(start(vec![pick("0-0")]).unwrap(), start(vec![]).unwrap());
        let mut many = vec![Filament::default(); 6];
        many[0] = pick("1-1");
        many[5] = pick("1-3");
        let orders = start(many).unwrap();
        assert_eq!(
            orders[0]["colorMatch"],
            json!({"path": path, "list": [
                {"id": "T1A", "type": "PETG", "color": "#000ff00", "boxId": 1, "materialId": 1},
                {"id": "T2B", "type": "ABS", "color": "#00000ff", "boxId": 1, "materialId": 3}
            ]})
        );
        assert_eq!(orders[1], json!({"multiColorPrint": {"gcode": path, "enableSelfTest": 0}}));
        assert_eq!(start(vec![pick("0-0"), pick("1-1")]).unwrap_err().kind, Kind::Unsupported);
        assert_eq!(start(vec![pick("7-1"), pick("1-1")]).unwrap_err().kind, Kind::Argument);
    }

    #[test]
    fn lists_of_files() {
        let new = json!({"retGcodeFileInfo2": [{"name": "a.gcode", "path": "/usr/data/printer_data/gcodes/a.gcode", "file_size": 5}, {"name": "b"}, 3]});
        assert_eq!(file_paths(&new).unwrap(), ["/usr/data/printer_data/gcodes/a.gcode"]);
        let old = json!({"retGcodeFileInfo": {"totalNum": 2, "fileInfo": "/usr/data/printer_data/gcodes:a b.gcode:123:0:1700000000;/usr/data/printer_data/gcodes/:c.gcode:1;;x"}});
        assert_eq!(file_paths(&old).unwrap(), ["/usr/data/printer_data/gcodes/a b.gcode", "/usr/data/printer_data/gcodes/c.gcode"]);
        assert_eq!(file_paths(&json!({"state": 1})), None);
        assert_eq!(file_paths(&json!({"retGcodeFileInfo2": "x"})), Some(vec![]));
    }

    fn value() -> impl Strategy<Value = Value> {
        let leaf = prop_oneof![
            Just(Value::Null),
            any::<bool>().prop_map(Value::from),
            any::<i64>().prop_map(Value::from),
            any::<f64>().prop_map(Value::from),
            ".{0,12}".prop_map(Value::from),
            "[0-9.#a-f]{0,9}".prop_map(Value::from)
        ];
        leaf.prop_recursive(3, 24, 6, |inner| {
            prop_oneof![
                proptest::collection::vec(inner.clone(), 0..6).prop_map(Value::from),
                proptest::collection::vec(
                    ("id|materialBoxs|materials|state|type|color|percent|errcode|path|fileInfo|selected", inner),
                    0..6
                )
                .prop_map(|p| Value::Object(p.into_iter().collect())),
            ]
        })
    }

    proptest! {
        #[test]
        fn any_report_is_handled(key in proptest::sample::select(vec!["state", "deviceState", "withSelfTest", "printProgress", "layer", "TotalLayer", "printFileName", "nozzleTemp", "boxTemp", "err", "boxsInfo", "model", "features", "retGcodeFileInfo2", "retGcodeFileInfo", "modelVersion", "curFeedratePct"]), value in value()) {
            let mut change = json!({});
            change[key] = value;
            let s = with(change.clone());
            prop_assert!(s.slots.len() <= 512);
            file_paths(&change);
            change.raw("modelVersion").and_then(firmware);
        }
    }
}
