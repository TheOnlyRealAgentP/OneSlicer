//! The service beside the printers.
//!
//! It is off until somebody switches it on ([`Station::call`] with `station.start`), and it tells what it does: every
//! change comes as an event `station` with the whole state. Commands and events are JSON, for the app and for the program
//! without a window alike.
//!
//! | Command | Arguments | |
//! |---|---|---|
//! | `station.start` | `name`, `version`?, `port`?, `ask`?, `camera`?, `names`?, `browsers`? | listens; answers with the state. `version`: of the program, for the pages; `browsers`: what `station_keep` gave |
//! | `station.stop` | | files that are on their way from a page are dropped, one on its way to a printer still gets there |
//! | `station.state` | | `{on, name, port, addresses, ask, camera, code, browsers, jobs, asking}` |
//! | `station.code`, `.no_code` | | a new code for one browser, or none any more |
//! | `station.remove` | `id` | forgets a browser and ends its connection |
//! | `station.ask` | `ask`: `first` `always` `never` | when somebody has to tap "Print" here |
//! | `station.camera` | `camera` | whether the paired pages may see the cameras; off at first |
//! | `station.hands` | `hands` | whether they may move, heat and tune the printers; off at first |
//! | `station.answer` | `job`, `yes` | the tap |
//! | `station.names` | `names: {printer: name}`, `browsers`? | how the printers are called here |
//!
//! Events: `station` (the state), `station_keep` (`{browsers}` with their keys, to be stored where only this program can read
//! it, and given back in [`Config::browsers`]).

mod check;
mod door;
mod guest;
mod work;

use crate::crypt::{Id, Key, new_code};
use crate::wire::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Whoever knows the printers: the hub of the crate `printers`.
pub trait Printers: Send + Sync {
    /// The commands of `PRINTERS.md`. An error is `{kind, text, hint}`.
    fn call(&self, command: &str, args: &Value) -> Result<Value, Value>;
}

impl Printers for Arc<printers::hub::Hub> {
    fn call(&self, command: &str, args: &Value) -> Result<Value, Value> {
        printers::hub::Hub::call(self, command, args).map_err(|e| e.json())
    }
}

/// Hears the station's events. Is called from its threads and must not wait for anything.
pub type Tell = Box<dyn Fn(&str, &Value) + Send + Sync>;

const CODE_LASTS: Duration = Duration::from_secs(300);
const TRIES: u8 = 5;
const MOST_BROWSERS: usize = 20;
/// Connections at the same time; most of them belong to people who are paired.
const MOST_GUESTS: usize = 10;
/// Files at the same time.
const MOST_JOBS: usize = 4;
/// The greeting of a player: a browser's has some thousand letters.
const MOST_GREETING: usize = 64 << 10;
/// How long the end of a job can still be asked for.
const REMEMBER: Duration = Duration::from_secs(3600);
/// of all browsers together, and only in memory
const MOST_PRINTS: usize = 200;
/// Files, prints and films of a printer, of each kind.
const MOST_RECORDS: usize = 100;
/// so that one message stays small
const SPOOLS_AT_ONCE: usize = 100;

/// When somebody has to tap "Print" on the station, too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    /// at the first print of each browser
    #[default]
    First,
    Always,
    Never,
}

/// A paired browser, with its key.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Browser {
    pub id: Id,
    pub label: String,
    pub key: Key,
    /// seconds since 1970
    pub paired: u64,
    pub seen: u64,
    #[serde(default)]
    pub prints: u32,
}

pub struct Config {
    /// The web pages that may talk to the station, each as [`crate::wire::origin`] writes it. Nobody else, and no patterns.
    pub origins: Vec<String>,
    /// The page itself, for the link in the picture code. When the same page stands at several addresses: the main one.
    pub page: Option<String>,
    /// A folder of our own for files that are on their way. Emptied at the start.
    pub folder: PathBuf,
    /// Who was paired before.
    pub browsers: Vec<Browser>,
    /// The largest file, in bytes.
    pub largest: u64,
}

struct Code {
    digits: String,
    until: Instant,
    left: u8,
}

struct State {
    name: String,
    /// of the whole program, as the pages show it
    version: String,
    names: HashMap<String, String>,
    ask: Ask,
    /// the paired pages may see the cameras
    camera: bool,
    /// and do something to the printers by hand
    hands: bool,
    browsers: Vec<Browser>,
    code: Option<Code>,
    door: Option<door::Door>,
    jobs: BTreeMap<u64, work::Work>,
    next_job: u64,
    /// what was started here: printer, by whom, and how the file is called there
    started: HashMap<String, (Id, String)>,
    /// questions to the printers whose answers a browser waits for: number of the job, whose, which printer
    asked: Vec<(u64, Id, String)>,
    /// what the browsers have printed, the newest last
    prints: VecDeque<(Id, Print)>,
    /// the program around the station tells Spoolman what was printed
    reports: bool,
    guests: Vec<Arc<Mail>>,
}

/// What a conversation has to do between two messages of the page.
#[derive(Default)]
struct Mail {
    /// How far the two clocks of the page are behind ours, at the least: an order that was on its way for long is further behind.
    clock: Mutex<Option<[f64; 2]>>,
    who: Mutex<Option<Id>>,
    news: Mutex<VecDeque<News>>,
    /// something about the printers has changed
    printers: AtomicBool,
    /// the page wants to hear of the queue, and it has changed
    queue: AtomicBool,
    queue_changed: AtomicBool,
    /// it wants to hear of its prints
    prints: AtomicBool,
    over: AtomicBool,
}

struct Inner {
    config: Config,
    printers: Box<dyn Printers>,
    tell: Tell,
    state: Mutex<State>,
}

pub struct Station(Arc<Inner>);

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn wrong(what: &str) -> Trouble {
    Trouble::new("argument", "The program made a mistake.", what)
}

/// Only what is meant for people. Details may name an address.
fn trouble(error: &Value) -> Trouble {
    let text = |key: &str| error[key].as_str().unwrap_or_default().to_owned();
    let what = text("text");
    // a question for the person, who can send the same order with "nothing_prints"
    let asks = error["extra"]["ask"] == "nothing_prints";
    Trouble::new(if asks { "nothing_prints" } else { error["kind"].as_str().unwrap_or_default() }, if what.is_empty() { "The printer could not do it.".into() } else { what }, text("hint"))
}

impl Station {
    pub fn new(config: Config, printers: Box<dyn Printers>, tell: Tell) -> Self {
        work::empty(&config.folder);
        let state = State {
            name: String::new(),
            version: String::new(),
            names: HashMap::new(),
            ask: Ask::default(),
            camera: false,
            hands: false,
            browsers: config.browsers.iter().take(MOST_BROWSERS).cloned().collect(),
            code: None,
            door: None,
            jobs: BTreeMap::new(),
            next_job: 1,
            started: HashMap::new(),
            asked: Vec::new(),
            prints: VecDeque::new(),
            reports: false,
            guests: Vec::new(),
        };
        let inner = Inner { config, printers, tell, state: Mutex::new(state) };
        // those that were still running when the program ended
        for print in inner.printers.call("printers.journal", &json!({})).unwrap_or_default().as_array().into_iter().flatten() {
            inner.printed(print);
        }
        Self(Arc::new(inner))
    }

    /// The printers' events have to come in here.
    pub fn heard(&self, kind: &str, data: &Value) {
        self.0.heard(kind, data);
    }

    /// The same, as something to hand to the hub. Does not keep the station alive.
    pub fn ear(&self) -> impl Fn(&str, &Value) + Send + Sync + 'static {
        let inner = Arc::downgrade(&self.0);
        move |kind, data| {
            if let Some(inner) = inner.upgrade() {
                inner.heard(kind, data);
            }
        }
    }

    pub fn call(&self, command: &str, args: &Value) -> Result<Value, Trouble> {
        let inner = &self.0;
        if let Some(kept) = args["browsers"].as_array() {
            let mut state = lock(&inner.state);
            if state.browsers.is_empty() {
                // one that cannot be read, for example after a restore on another device, has to be paired again
                state.browsers = kept.iter().filter_map(|b| serde_json::from_value(b.clone()).ok()).take(MOST_BROWSERS).collect();
            }
        }
        let id = || args["id"].as_str().and_then(crate::crypt::unhex).map(Id).ok_or_else(|| wrong("id"));
        match command {
            "station.state" => return Ok(inner.describe()),
            "station.start" => {
                let port = match args.get("port").filter(|p| !p.is_null()) {
                    Some(p) => p.as_u64().and_then(|p| u16::try_from(p).ok()).ok_or_else(|| wrong("port"))?,
                    None => PORT,
                };
                if lock(&inner.state).door.is_some() {
                    return Ok(inner.describe());
                }
                let door = door::Door::open(inner, port)?;
                let mut state = lock(&inner.state);
                state.name = Some(tidy(args["name"].as_str().unwrap_or_default(), 40))
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| "Print station".into());
                state.version = tidy(args["version"].as_str().unwrap_or_default(), 20);
                state.door = Some(door);
            }
            "station.stop" => inner.stop(),
            "station.code" => {
                let mut state = lock(&inner.state);
                if state.door.is_none() {
                    return Err(Trouble::new("off", "The print station is off.", "Switch it on first."));
                }
                if state.browsers.len() >= MOST_BROWSERS {
                    return Err(Trouble::new("full", "Too many web pages are connected.", "Remove one that is no longer used."));
                }
                state.code = Some(Code { digits: new_code(), until: Instant::now() + CODE_LASTS, left: TRIES });
            }
            "station.no_code" => lock(&inner.state).code = None,
            "station.remove" => inner.remove(id()?),
            "station.answer" => {
                let job = args["job"].as_u64().ok_or_else(|| wrong("job"))?;
                inner.answer(job, args["yes"] == json!(true));
            }
            "station.ask" | "station.names" | "station.camera" | "station.hands" => {}
            _ => return Err(wrong("command")),
        }
        if let Some(ask) = args.get("ask").filter(|a| !a.is_null()) {
            lock(&inner.state).ask = serde_json::from_value(ask.clone()).map_err(|_| wrong("ask"))?;
        }
        if let Some(hands) = args["hands"].as_bool() {
            lock(&inner.state).hands = hands;
            // the pages get a button, or lose it: not only when a printer has something to tell
            inner.printers_changed();
        }
        if let Some(camera) = args["camera"].as_bool() {
            lock(&inner.state).camera = camera;
            inner.printers_changed();
        }
        if let Some(reports) = args["reports"].as_bool() {
            lock(&inner.state).reports = reports;
        }
        if let Some(names) = args["names"].as_object() {
            lock(&inner.state).names = names.iter().filter_map(|(k, v)| Some((k.clone(), tidy(v.as_str()?, 40)))).collect();
            inner.printers_changed();
        }
        inner.changed();
        Ok(inner.describe())
    }
}

impl Drop for Station {
    fn drop(&mut self) {
        self.0.stop();
    }
}

/// Whom one lets in with "Control the printer": name of each connected web page, and whether it is here right now.
fn let_in(browsers: &[(&str, bool)]) -> String {
    const LATER: &str = "Every web page that you connect later can do it, too.";
    let names: Vec<String> = browsers.iter().map(|(name, here)| format!("{name}{}", if *here { " (here now)" } else { "" })).collect();
    match names.len() {
        0 => format!("No web page is connected yet. {LATER}"),
        1 => format!("One web page is connected: {}. {LATER}", names[0]),
        n => format!("{n} web pages are connected: {}. {LATER}", names.join(", ")),
    }
}

impl Inner {
    /// Tells the app how things stand.
    fn changed(&self) {
        let state = self.describe();
        (self.tell)("station", &state);
    }

    fn keep(&self) {
        let browsers = json!({"browsers": lock(&self.state).browsers});
        (self.tell)("station_keep", &browsers);
    }

    fn describe(&self) -> Value {
        let mut state = lock(&self.state);
        if state.code.as_ref().is_some_and(|c| c.until <= Instant::now()) {
            state.code = None;
        }
        let here: Vec<Id> = state.guests.iter().filter_map(|g| *lock(&g.who)).collect();
        let browsers = state.browsers.iter().map(|b| json!({"id": b.id, "label": b.label, "paired": b.paired, "seen": b.seen, "prints": b.prints, "here": here.contains(&b.id)})).collect::<Vec<_>>();
        let people: Vec<(&str, bool)> = state.browsers.iter().map(|b| (b.label.as_str(), here.contains(&b.id))).collect();
        let let_in = let_in(&people);
        let who = |id: &Id| state.browsers.iter().find(|b| b.id == *id).map(|b| b.label.clone()).unwrap_or_default();
        let jobs =
            state.jobs.values().map(|w| json!({"job": w.job, "browser": who(&w.who), "printer_name": w.printer_name})).collect::<Vec<_>>();
        json!({
            "on": state.door.is_some(),
            "name": state.name,
            "port": state.door.as_ref().map(|d| d.port),
            "addresses": if state.door.is_some() { door::addresses() } else { Vec::new() },
            "ask": state.ask,
            "camera": state.camera,
            "hands": state.hands,
            "let_in": let_in,
            "code": state.code.as_ref().map(|c| self.show(c, state.door.as_ref())),
            "browsers": browsers,
            "jobs": jobs,
        })
    }

    /// The code, and a picture of it with the page and the address, for the camera of a phone.
    fn show(&self, code: &Code, door: Option<&door::Door>) -> Value {
        let mut out =
            json!({"digits": code.digits, "seconds": code.until.saturating_duration_since(Instant::now()).as_secs(), "tries": code.left});
        let address = door::addresses().into_iter().next().unwrap_or_else(|| "127.0.0.1".into());
        if let (Some(page), Some(door)) = (&self.config.page, door) {
            let link = invitation(page, &format!("{address}:{}", door.port), &code.digits);
            if let Ok(picture) = qrcode::QrCode::new(link.as_bytes()) {
                let dots = picture.to_colors().into_iter().map(|c| if c == qrcode::Color::Dark { '1' } else { '0' }).collect::<Vec<_>>();
                out["picture"] = dots.chunks(picture.width()).map(|row| row.iter().collect::<String>()).collect();
            }
            out["link"] = json!(link);
        }
        out
    }

    fn stop(&self) {
        let (door, guests) = {
            let mut state = lock(&self.state);
            state.code = None;
            for work in state.jobs.values_mut() {
                // a file that is already on its way to the printer gets there: the person has said so
                if matches!(work.job.stage, Stage::Taking | Stage::Checking | Stage::Asking) {
                    work.stop();
                }
            }
            (state.door.take(), state.guests.clone())
        };
        for guest in guests {
            lock(&guest.news).push_back(News::Bye);
            guest.over.store(true, Ordering::Relaxed);
        }
        if let Some(door) = door {
            door.close();
            self.changed();
        }
    }

    fn remove(&self, id: Id) {
        {
            let mut state = lock(&self.state);
            state.browsers.retain(|b| b.id != id);
            state.prints.retain(|(by, _)| *by != id);
            for guest in state.guests.iter().filter(|g| *lock(&g.who) == Some(id)) {
                guest.over.store(true, Ordering::Relaxed);
            }
            for work in state.jobs.values_mut().filter(|w| w.who == id) {
                work.stop();
            }
        }
        self.keep();
    }

    fn printers_changed(&self) {
        for guest in &lock(&self.state).guests {
            guest.printers.store(true, Ordering::Relaxed);
        }
    }

    fn heard(&self, kind: &str, data: &Value) {
        match kind {
            "printer_status" | "printer_link" => self.printers_changed(),
            "printer_send" => self.sent(data),
            "queue" => {
                for guest in &lock(&self.state).guests {
                    guest.queue_changed.store(true, Ordering::Relaxed);
                }
            }
            "print" => self.printed(data),
            "spoolman" => self.spools(data),
            "printer_parts" => self.answered(data, |printer| {
                let all = json!({"printer": printer, "parts": data["parts"], "area": data["area"]});
                let mut plate: Plate = serde_json::from_value(all).unwrap_or_default();
                plate.printer = printer;
                plate.trouble = data["error"].is_object().then(|| trouble(&data["error"]));
                News::Plate(plate)
            }),
            "printer_records" => self.answered(data, |printer| {
                // what a page shows, and no folders of the printer
                let some = |list: &Value| -> Value {
                    let one = |r: &Value| {
                        let keys = ["name", "when", "bytes", "seconds", "millimeters", "grams", "finished"];
                        keys.iter().filter(|key| !r[**key].is_null()).map(|key| ((*key).to_owned(), r[*key].clone())).collect::<serde_json::Map<_, _>>()
                    };
                    list.as_array().map_or(Value::Null, |list| list.iter().take(MOST_RECORDS).map(|r| Value::Object(one(r))).collect())
                };
                let trouble = data["error"].is_object().then(|| trouble(&data["error"]));
                News::Records { printer, records: json!({"files": some(&data["files"]), "prints": some(&data["prints"]), "films": some(&data["films"])}), trouble }
            }),
            "printer_mesh" => self.answered(data, |printer| News::Mesh {
                printer,
                mesh: data["mesh"].clone(),
                area: serde_json::from_value(data["area"].clone()).ok(),
                trouble: data["error"].is_object().then(|| trouble(&data["error"])),
            }),
            "printer_camera" if matches!(data["state"].as_str(), Some("answer" | "error")) => self.answered(data, |printer| News::Camera {
                printer,
                sdp: data["sdp"].as_str().unwrap_or_default().to_owned(),
                trouble: data["error"].is_object().then(|| trouble(&data["error"])),
            }),
            "printer_fill" => self.answered(data, |printer| {
                let text = |key: &str| data[key].as_str().unwrap_or_default().to_owned();
                let is = Filled {
                    state: text("state"),
                    lines: data["lines"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(str::to_owned)).collect(),
                    number: text("number"),
                    name: text("name"),
                    text: text("text"),
                    back: data["back"] == json!(true),
                    trouble: data["error"].is_object().then(|| trouble(&data["error"])),
                };
                News::Filled { printer, slot: text("slot"), is }
            }),
            "printer_reply" | "printer_heat" => self.answered(data, |printer| {
                let trouble = data["error"].is_object().then(|| trouble(&data["error"]));
                match data["action"].as_str() {
                    Some("skip") => News::Skipped { printer, trouble },
                    action => {
                        // done as soon as the printer stands still: no fault, but something to say
                        let later = data["later"].as_bool() == Some(true);
                        let trouble = trouble.or_else(|| later.then(|| Trouble::new("later", data["text"].as_str().unwrap_or_default(), "")));
                        News::Hand { printer, action: action.unwrap_or("cool").to_owned(), trouble }
                    }
                }
            }),
            _ => {}
        }
    }

    /// Passes an answer of a printer on to the browser that asked, and to nobody else.
    fn answered(&self, data: &Value, news: impl FnOnce(String) -> News) {
        let mut state = lock(&self.state);
        let Some(job) = data["job"].as_u64() else { return };
        let Some(place) = state.asked.iter().position(|(number, ..)| *number == job) else { return };
        let (_, who, printer) = state.asked.remove(place);
        let news = news(printer);
        for guest in state.guests.iter().filter(|g| *lock(&g.who) == Some(who)) {
            lock(&guest.news).push_back(news.clone());
        }
    }

    /// A print has started or changed. Only the browser that wanted it hears of it.
    fn printed(&self, data: &Value) {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        let Some(who) = data["from"].as_str().and_then(|f| crate::crypt::unhex(f.split(' ').next()?)).map(Id) else { return };
        let mut state = lock(&self.state);
        let (id, model) = (text(&data["printer"]), tidy(&text(&data["model"]), 40));
        let name = [state.names.get(&id).cloned().unwrap_or_default(), model.clone(), "Printer".into()].into_iter().find(|n| !n.is_empty());
        let skipped = data["skipped"].as_array().into_iter().flatten().map(|s| (tidy(&text(&s["name"]), 80), s["part"].as_f64()));
        let by = data["reported_by"].as_str().unwrap_or(if state.reports { "station" } else { "" });
        let print = Print {
            mark: text(&data["mark"]),
            at: data["at"].as_i64().unwrap_or(0),
            name: tidy(&text(&data["name"]), 80),
            how: text(&data["how"]),
            printer: name.unwrap_or_default(),
            model,
            state: text(&data["state"]),
            part: data["part"].as_f64(),
            skipped: skipped.collect(),
            reported_by: by.to_owned(),
            facts: data["facts"].clone(),
        };
        match state.prints.iter_mut().find(|(_, p)| p.mark == print.mark) {
            Some((_, known)) => {
                // who reports it was settled at its start
                *known = Print { reported_by: known.reported_by.clone(), ..print.clone() };
            }
            None => state.prints.push_back((who, print.clone())),
        }
        while state.prints.len() > MOST_PRINTS {
            state.prints.pop_front();
        }
        let Some(print) = state.prints.iter().find(|(_, p)| p.mark == print.mark).map(|(_, p)| p.clone()) else { return };
        for guest in state.guests.iter().filter(|g| *lock(&g.who) == Some(who) && g.prints.load(Ordering::Relaxed)) {
            lock(&guest.news).push_back(News::Print(print.clone()));
        }
    }

    fn prints_of(&self, who: Id) -> Vec<Print> {
        lock(&self.state).prints.iter().filter(|(by, _)| *by == who).map(|(_, p)| p.clone()).collect()
    }

    /// Passes on what Spoolman says to the browser that asked.
    fn spools(&self, data: &Value) {
        let Some(who) = data["who"].as_str().and_then(crate::crypt::unhex).map(Id) else { return };
        let (spool, grams) = (data["spool"].as_str().unwrap_or_default().to_owned(), data["grams"].as_f64().unwrap_or(0.0));
        let news = match data["state"].as_str().unwrap_or_default() {
            "told" => vec![Spools::Told { spool, grams }],
            "gone" => vec![Spools::Gone { spool, grams }],
            "refused" => vec![Spools::Refused { spool, trouble: trouble(&data["error"]) }],
            "done" => {
                let list = data["spools"].as_array().map_or(&[][..], Vec::as_slice);
                let end = Spools::Done { currency: data["currency"].as_str().unwrap_or_default().to_owned() };
                list.chunks(SPOOLS_AT_ONCE).map(|part| Spools::List(part.to_vec())).chain([end]).collect()
            }
            "error" => vec![Spools::Trouble(trouble(&data["error"]))],
            _ => return,
        };
        for guest in lock(&self.state).guests.iter().filter(|g| *lock(&g.who) == Some(who)) {
            lock(&guest.news).extend(news.iter().cloned().map(News::Spools));
        }
    }

    /// What waits, as this browser may see it.
    fn queue(&self, who: Id) -> Queue {
        let all = self.printers.call("printers.queue", &json!({})).unwrap_or_default();
        let own = crate::crypt::hex(&who.0);
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        let one = |w: &Value| {
            let filaments = || w["facts"]["filaments"].as_array().into_iter().flatten();
            Waiting {
                id: text(&w["id"]),
                name: tidy(&text(&w["name"]), 80),
                printer: w["printer"].as_str().map(str::to_owned),
                takes: if w["facts"]["project"] == json!(true) { Takes::Project } else { Takes::Gcode },
                model: tidy(&text(&w["facts"]["model"]), 60),
                seconds: w["facts"]["seconds"].as_u64(),
                grams: filaments().filter_map(|f| f["grams"].as_f64()).sum(),
                filaments: filaments().map(|f| Filament { material: text(&f["material"]), color: text(&f["color"]), slot: None }).collect(),
                used: filaments().map(|f| f["used"] == json!(true)).collect(),
                at: w["at"].as_i64(),
                trouble: w["trouble"].is_object().then(|| trouble(&w["trouble"])),
                going: w["job"].is_u64(),
                mine: w["from"].as_str().is_some_and(|from| from.split(' ').next() == Some(own.as_str())),
            }
        };
        Queue { waiting: all["waiting"].as_array().into_iter().flatten().map(one).collect(), times: all["timed"] == json!(true) }
    }

    /// The printers as the page may see them: no address, no serial number, nothing to sign in with.
    fn list(&self, who: Id) -> Vec<Printer> {
        let all = self.printers.call("printers.list", &json!({})).unwrap_or_default();
        let mut state = lock(&self.state);
        all.as_array().into_iter().flatten().filter_map(|p| state.printer(p, who)).collect()
    }
}

impl State {
    fn printer(&mut self, p: &Value, who: Id) -> Option<Printer> {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        let id = text(&p["id"]);
        let (info, status) = (&p["info"], &p["status"]);
        let model = text(&info["model"]);
        let family = text(&p["family"]);
        let online = p["state"] == "online";
        let (running, show) = (&status["job"], self.camera);
        let number = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok());
        let state = text(&status["state"]);
        let free = matches!(state.as_str(), "idle" | "finished" | "stopped" | "failed");
        let mine = match self.started.get(&id) {
            Some((by, file)) => *by == who && online && !free && work::same_file(file, running),
            None => false,
        };
        let mut troubles: Vec<String> = status["problems"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["mild"] != json!(true))
            .map(|p| text(&p["text"]))
            .filter(|t| !t.is_empty())
            .collect();
        if let Some(why) = p["error"]["text"].as_str().filter(|_| !online) {
            troubles.push(why.to_owned());
        }
        let name = [self.names.get(&id).cloned().unwrap_or_default(), text(&info["name"]), model.clone()]
            .into_iter()
            .map(|n| tidy(&n, 40))
            .find(|n| !n.is_empty());
        let slot = |s: &Value| Slot {
            id: text(&s["id"]),
            label: text(&s["label"]),
            unit: text(&s["unit"]),
            material: text(&s["material"]),
            name: text(&s["name"]),
            color: text(&s["colors"][0]),
            percent: s["percent"].as_f64(),
            grams: s["grams"].as_f64(),
            colors: s["colors"].as_array().filter(|l| l.len() > 1).into_iter().flatten().take(8).map(text).collect(),
            external: s["external"] == json!(true),
            beside: s["beside"] == json!(true),
            filled: s["filled"].as_bool(),
            mine: serde_json::from_value(s["mine"].clone()).ok(),
            lost: serde_json::from_value(s["lost"].clone()).ok(),
        };
        Some(Printer {
            name: name.unwrap_or_else(|| "Printer".into()),
            takes: if family == "bambu" { Takes::Project } else { Takes::Gcode },
            family,
            model,
            firmware: tidy(&text(&info["firmware"]), 40),
            online,
            state: if state.is_empty() { "unknown".into() } else { state },
            stage: text(&status["stage"]),
            job: running.is_object().then(|| Running {
                name: tidy(&text(&running["name"]), 80),
                percent: running["percent"].as_f64(),
                layer: number(&running["layer"]),
                layers: number(&running["layers"]),
                left: running["left"].as_u64(),
            }),
            trouble: troubles,
            can: status["can"]
                .as_array()
                .into_iter()
                .flatten()
                .map(text)
                .filter(|c| {
                    matches!(c.as_str(), "start" | "pause" | "stop" | "skip" | "may_skip" | "mesh" | "level_bed" | "timelapse" | "slots" | "fill")
                })
                .collect(),
            slots: status["slots"].as_array().into_iter().flatten().map(slot).collect(),
            units: status["units"].as_array().into_iter().flatten().filter_map(|u| serde_json::from_value(u.clone()).ok()).collect(),
            refill: status["refill"].as_bool(),
            timelapse: status["timelapse"].as_bool(),
            camera: status["camera"].as_str().filter(|c| !matches!(*c, "" | "none")).map(str::to_owned),
            light: status["light"].as_bool().filter(|_| show || self.hands),
            hands: self.hands.then(|| {
                const PARTS: [&str; 15] = [
                    "by_hand", "state", "stage", "nozzles", "bed", "chamber", "speed", "axes", "fans", "tune", "warm", "heat_off", "own_off", "light", "can",
                ];
                const SLOT: [&str; 8] = ["id", "label", "unit", "name", "material", "filled", "active", "external"];
                const UNIT: [&str; 4] = ["kind", "label", "drying", "dry_left"];
                let some = |of: &Value, keys: &[&str]| -> Value {
                    keys.iter().map(|key| ((*key).to_owned(), of[*key].clone())).collect::<serde_json::Map<_, _>>().into()
                };
                let mut out = some(status, &PARTS);
                for (key, keys) in [("slots", &SLOT[..]), ("units", &UNIT[..])] {
                    out[key] = status[key].as_array().into_iter().flatten().take(64).map(|one| some(one, keys)).collect();
                }
                out
            }),
            mine,
            reports: status["spool"].is_object().then(|| SpoolNumber { number: status["spool"]["id"].as_i64() }),
            parts: Some(&status["parts"]).filter(|p| mine && p.is_object()).and_then(|p| serde_json::from_value(p.clone()).ok()),
            id: Some(id).filter(|i| !i.is_empty())?,
        })
    }
}
