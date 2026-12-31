//! The service beside the printers.
//!
//! It is off until somebody switches it on ([`Station::call`] with `station.start`), and it tells what it does: every
//! change comes as an event `station` with the whole state. Commands and events are JSON, for the app and for the program
//! without a window alike.
//!
//! | Command | Arguments | |
//! |---|---|---|
//! | `station.start` | `name`, `port`?, `ask`?, `names`?, `browsers`? | listens; answers with the state. `browsers`: what `station_keep` gave |
//! | `station.stop` | | files that are on their way from a page are dropped, one on its way to a printer still gets there |
//! | `station.state` | | `{on, name, port, addresses, ask, code, browsers, jobs, asking}` |
//! | `station.code`, `.no_code` | | a new code for one browser, or none any more |
//! | `station.remove` | `id` | forgets a browser and ends its connection |
//! | `station.ask` | `ask`: `first` `always` `never` | when somebody has to tap "Print" here |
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
/// How long the end of a job can still be asked for.
const REMEMBER: Duration = Duration::from_secs(3600);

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
    /// The web pages that may talk to the station: `https://example.org`, without a path.
    pub origins: Vec<String>,
    /// The page itself, for the link in the picture code.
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
    names: HashMap<String, String>,
    ask: Ask,
    browsers: Vec<Browser>,
    code: Option<Code>,
    door: Option<door::Door>,
    jobs: BTreeMap<u64, work::Work>,
    next_job: u64,
    /// what was started here: printer, by whom, and how the file is called there
    started: HashMap<String, (Id, String)>,
    guests: Vec<Arc<Mail>>,
}

/// What a conversation has to do between two messages of the page.
#[derive(Default)]
struct Mail {
    who: Mutex<Option<Id>>,
    news: Mutex<VecDeque<News>>,
    /// something about the printers has changed
    printers: AtomicBool,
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
    Trouble::new(&text("kind"), if what.is_empty() { "The printer could not do it.".into() } else { what }, text("hint"))
}

impl Station {
    pub fn new(config: Config, printers: Box<dyn Printers>, tell: Tell) -> Self {
        work::empty(&config.folder);
        let state = State {
            name: String::new(),
            names: HashMap::new(),
            ask: Ask::default(),
            browsers: config.browsers.iter().take(MOST_BROWSERS).cloned().collect(),
            code: None,
            door: None,
            jobs: BTreeMap::new(),
            next_job: 1,
            started: HashMap::new(),
            guests: Vec::new(),
        };
        Self(Arc::new(Inner { config, printers, tell, state: Mutex::new(state) }))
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
            "station.ask" | "station.names" => {}
            _ => return Err(wrong("command")),
        }
        if let Some(ask) = args.get("ask").filter(|a| !a.is_null()) {
            lock(&inner.state).ask = serde_json::from_value(ask.clone()).map_err(|_| wrong("ask"))?;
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
        let who = |id: &Id| state.browsers.iter().find(|b| b.id == *id).map(|b| b.label.clone()).unwrap_or_default();
        let jobs =
            state.jobs.values().map(|w| json!({"job": w.job, "browser": who(&w.who), "printer_name": w.printer_name})).collect::<Vec<_>>();
        json!({
            "on": state.door.is_some(),
            "name": state.name,
            "port": state.door.as_ref().map(|d| d.port),
            "addresses": if state.door.is_some() { door::addresses() } else { Vec::new() },
            "ask": state.ask,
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
            _ => {}
        }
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
        let running = &status["job"];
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
            external: s["external"] == json!(true),
            filled: s["filled"].as_bool(),
        };
        Some(Printer {
            name: name.unwrap_or_else(|| "Printer".into()),
            takes: if family == "bambu" { Takes::Project } else { Takes::Gcode },
            family,
            model,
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
                .filter(|c| matches!(c.as_str(), "start" | "pause" | "stop" | "level_bed" | "timelapse" | "slots"))
                .collect(),
            slots: status["slots"].as_array().into_iter().flatten().map(slot).collect(),
            mine,
            id: Some(id).filter(|i| !i.is_empty())?,
        })
    }
}
