//! All printers of the app behind one interface: commands in, events out, both as JSON.
//!
//! Every command returns at once. What takes time gets a number (`job`) and reports with events.

mod fill;
mod heat;
mod spools;
mod units;

use crate::error::{Error, Kind, Result};
#[cfg(feature = "later")]
use crate::family::octoprint;
use crate::find::{self, Places, probe};
use crate::journal::{Entry, Journal};
use crate::json::{self, Look};
use crate::mesh::{self, Mesh};
use crate::model::{Action, CameraKind, Can, Family, Login, Options, Status, Target};
use crate::net::stop::Stop;
use crate::net::tls::Trust;
use crate::net::url::Place;
use crate::net::{Limits, Net};
use crate::parts::{self, Plan};
use crate::queue::Queue;
#[cfg(feature = "later")]
use crate::secret::Scrubber;
use crate::secret::Secret;
use crate::send::{self, Step, Wish};
use crate::session::{Halt, LinkState, News, Session};
use crate::warm::Moment;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, Weak};
use std::thread;
use std::time::{Duration, Instant};

/// Gets the name of an event and its data. Called from many threads.
pub type Events = Box<dyn Fn(&str, &Value) + Send + Sync>;
/// Gets the id of a printer and one picture (JPEG or PNG).
pub type Pictures = Box<dyn Fn(&str, &[u8]) + Send + Sync>;

/// How the app wants things; everything may be left out.
#[derive(Clone, Default)]
pub struct Config {
    /// What the app calls itself when a printer asks, such as `Name/1.0`.
    pub client: Option<String>,
    /// Where the certificates of the printers are remembered.
    pub trust_file: Option<PathBuf>,
    /// A folder of our own for the queue and the journal of prints; without it there is no queue.
    pub folder: Option<PathBuf>,
    pub limits: Limits,
    pub places: Places,
}

impl Config {
    pub fn read(value: &Value) -> Self {
        let client = value.text("client").filter(|c| c.bytes().all(|b| b.is_ascii_graphic()));
        let path = |key: &str| value.raw(key).filter(|f| !f.is_empty()).map(PathBuf::from);
        Self { client, trust_file: path("trust_file"), folder: path("folder"), ..Self::default() }
    }
}

/// Where a file on its way comes from; for the journal.
struct Errand {
    how: String,
    about: Value,
    from: String,
    /// Its place in the queue.
    waiting: Option<String>,
}

struct Job {
    printer: String,
    stop: Stop,
    upload: bool,
}

struct Inner {
    /// Empty once the hub is closed; nobody is called any more then.
    out: RwLock<Option<(Events, Pictures)>>,
    trust: Trust,
    limits: Limits,
    client: Arc<str>,
    places: Places,
    stop: Stop,
    next: AtomicU64,
    folder: Option<PathBuf>,
    printers: Mutex<BTreeMap<String, Arc<Session>>>,
    jobs: Mutex<BTreeMap<u64, Job>>,
    cameras: Mutex<BTreeMap<String, (u64, Stop)>>,
    /// The parts of the running print, for printers that only have them in the file: file name, name for people, parts.
    plans: Mutex<BTreeMap<String, (String, String, Plan)>>,
    /// What each printer calls its parts, as it was shown last.
    names: Mutex<BTreeMap<String, BTreeMap<String, String>>>,
    journal: Mutex<Journal>,
    queue: Mutex<Queue>,
    spools: Mutex<spools::Spools>,
    filled: Mutex<crate::fill::Filled>,
    warm: Mutex<crate::warm::Warm>,
    changed: AtomicBool,
    listeners: RwLock<Vec<Listener>>,
}

/// Hears every event, beside the app.
pub type Listener = Arc<dyn Fn(&str, &Value) + Send + Sync>;

/// The one object the app talks to.
pub struct Hub(Arc<Inner>);

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

fn wrong(why: impl Into<String>) -> Error {
    Error::new(Kind::Argument).detail(why)
}

impl Inner {
    fn tell(&self, kind: &str, data: Value) {
        if let Some((events, _)) = &*self.out.read().unwrap_or_else(PoisonError::into_inner) {
            events(kind, &data);
            let listeners = self.listeners.read().unwrap_or_else(PoisonError::into_inner).clone();
            listeners.iter().for_each(|l| l(kind, &data));
        }
    }

    fn show(&self, id: &str, picture: &[u8]) {
        if let Some((_, pictures)) = &*self.out.read().unwrap_or_else(PoisonError::into_inner) {
            pictures(id, picture);
        }
    }

    fn net(&self, id: &str) -> Net {
        Net {
            limits: self.limits,
            client: self.client.clone(),
            folder: self.folder.clone(),
            ..Net::new(id, self.trust.clone(), self.stop.child())
        }
    }

    fn number(&self) -> u64 {
        self.next.fetch_add(1, Ordering::Relaxed)
    }

    fn printer(&self, args: &Value) -> Result<Arc<Session>> {
        let id = args.raw("id").ok_or_else(|| wrong("id missing"))?;
        lock(&self.printers)
            .get(id)
            .cloned()
            .ok_or_else(|| Error::new(Kind::NotFound).say("This printer is not connected.").hint("").detail(json::clean(id)))
    }

    /// How many parts there are, for printers that do not tell: then it is clear whether one can be left out.
    fn count_parts(&self, id: &str, status: &mut Status) {
        let count = lock(&self.plans).get(id).map(|(_, _, plan)| plan.parts.len());
        if let Some(now) = &mut status.parts
            && now.count.is_none()
        {
            now.count = count;
            if !now.choice() {
                status.can.retain(|can| *can != Can::Skip);
            }
        }
    }

    /// Sends a file and starts it if that is wished; everything comes as `printer_send`.
    fn carry(self: &Arc<Self>, session: Arc<Session>, wish: Wish, errand: Errand) -> Result<Value> {
        let Errand { how, about, from, waiting } = errand;
        let id = session.target.id.clone();
        let (inner, queued) = (self.clone(), waiting.clone());
        // the number of the job has to be known before anybody hears of it
        let begun = Arc::new(Mutex::new(()));
        let wait = begun.clone();
        let hold = lock(&begun);
        let out = self.job(&id.clone(), true, move |inner, job, net| {
            drop(lock(&wait));
            // later nobody may have the file any more
            let facts = |wish: &Wish| crate::facts::read(&mut std::fs::File::open(&wish.path).ok()?, Some(wish.options.plate)).ok();
            let facts = wish.start.then(|| facts(&wish)).flatten();
            let plan = (session.target.family == Family::Bambu && wish.start)
                .then(|| std::fs::File::open(&wish.path).ok().and_then(|mut f| parts::project(&mut f, Some(wish.options.plate)).ok()?))
                .flatten();
            let base = |state: &str| {
                let mut out = json!({"id": id, "job": job, "state": state});
                if let Some(waiting) = &waiting {
                    out["queue"] = json!(waiting);
                }
                out
            };
            let mut last = None;
            let result = send::send(&session, &net, &wish, &mut |step| {
                if last == Some(step) {
                    return;
                }
                last = Some(step);
                inner.tell(
                    "printer_send",
                    match step {
                        Step::Connecting => base("connecting"),
                        Step::Checking => base("checking"),
                        Step::Starting => base("starting"),
                        Step::Sending { sent, total } => {
                            let mut out = base("sending");
                            out["sent"] = json!(sent);
                            out["total"] = json!(total);
                            out["percent"] = json!(((sent as f64 / total.max(1) as f64) * 1000.0).floor() / 10.0);
                            out
                        }
                    },
                );
            });
            let mut out = match &result {
                Ok(_) => base("done"),
                Err(error) if error.kind == Kind::Canceled => base("canceled"),
                Err(_) => base("error"),
            };
            match &result {
                Ok(done) => {
                    out["file"] = json!(done.file);
                    out["started"] = json!(done.started);
                    if done.started {
                        if let Some(plan) = plan {
                            lock(&inner.plans).insert(id.clone(), (done.file.clone(), crate::model::short_name(&wish.name), plan));
                        }
                        let facts = facts.map_or(Value::Null, |f| f.json());
                        let now = session.snapshot();
                        let mut entry = Entry::new(&id, &now.info.model, &wish.name, &done.file, &how, facts, about);
                        entry.from = from;
                        entry.reported_by = now.status.spool.and_then(|s| s.number).map(|_| "moonraker".to_owned());
                        out["mark"] = json!(entry.mark);
                        let told = lock(&inner.journal).start(entry);
                        inner.tell("print", told);
                        // it may have said that it prints before this was written down, and then says nothing new for a while
                        let end = lock(&inner.journal).follow(&id, &session.snapshot().status);
                        if let Some(end) = end {
                            inner.tell("print", end);
                        }
                    }
                }
                Err(error) => out["error"] = error.json(),
            }
            if let Some(waiting) = &waiting {
                let trouble = match &result {
                    Ok(done) if done.started => None,
                    Ok(_) => Some(Error::new(Kind::Refused).say("The file is on the printer, but the print did not start.").json()),
                    Err(error) if error.kind == Kind::Canceled => Some(Value::Null),
                    Err(error) => Some(error.json()),
                };
                lock(&inner.queue).ended(waiting, trouble);
                inner.tell_queue();
            }
            // free for the next file before anybody hears that this one is done
            lock(&inner.jobs).remove(&job);
            inner.tell("printer_send", out);
        });
        if let (Some(waiting), Ok(job)) = (queued, &out) {
            lock(&inner.queue).sending(&waiting, job["job"].as_u64().unwrap_or(0)).ok();
            inner.tell_queue();
        }
        drop(hold);
        out
    }

    /// Tells how the queue stands, and which print each connected printer could take next.
    fn tell_queue(&self) {
        let out = self.queue_json();
        self.tell("queue", out);
    }

    fn queue_json(&self) -> Value {
        let printers: Vec<(String, bool)> =
            lock(&self.printers).iter().map(|(id, session)| (id.clone(), session.target.family == Family::Bambu)).collect();
        let queue = lock(&self.queue);
        let mut out = queue.json();
        out["next"] = json!({});
        for (id, project) in printers {
            if let Some(next) = queue.next_for(&id, project) {
                out["next"][id] = json!(next.id);
            }
        }
        out
    }

    /// Starts a print out of the queue. Somebody has said that the plate is empty.
    fn start_waiting(self: &Arc<Self>, id: &str, printer: Option<&str>, options: Option<&Value>, how: &str) -> Result<Value> {
        let (waiting, path) = {
            let queue = lock(&self.queue);
            (queue.get(id)?.clone(), queue.path(id)?)
        };
        if waiting.job.is_some() {
            return Err(Error::new(Kind::Busy).say("This print is on its way to the printer.").hint(""));
        }
        let printer = printer.or(waiting.printer.as_deref()).ok_or_else(|| wrong("no printer"))?;
        let session = self.printer(&json!({"id": printer}))?;
        if waiting.project() != (session.target.family == Family::Bambu) {
            return Err(Error::new(Kind::Argument)
                .say("This file is not for this kind of printer.")
                .hint("Slice the model for this printer and put it into the queue again."));
        }
        let options = Options::read(options.unwrap_or(&waiting.options));
        let errand = Errand { how: how.to_owned(), about: waiting.about, from: waiting.from, waiting: Some(id.to_owned()) };
        self.carry(session, Wish { path, name: waiting.name, start: true, options }, errand)
    }

    /// Does what has to be done at a set time, and sleeps until then.
    fn clock(weak: &Weak<Self>, stop: &Stop) {
        loop {
            let pause = {
                let Some(inner) = weak.upgrade() else { return };
                let now = crate::journal::now();
                for (id, session) in lock(&inner.printers).iter() {
                    let known = session.snapshot();
                    let status = (known.link == LinkState::Online).then_some(&known.status);
                    if lock(&inner.queue).follow(id, status, Instant::now()) {
                        inner.changed.store(true, Ordering::Relaxed);
                    }
                }
                let (due, late) = lock(&inner.queue).due(now);
                for id in due {
                    let printer = lock(&inner.queue).get(&id).ok().and_then(|w| w.printer.clone()).unwrap_or_default();
                    let online = lock(&inner.printers).get(&printer).is_some_and(|s| s.snapshot().link == LinkState::Online);
                    if online && let Err(error) = inner.start_waiting(&id, None, None, "queue") {
                        lock(&inner.queue).ended(&id, Some(error.json()));
                        inner.changed.store(true, Ordering::Relaxed);
                    }
                }
                inner.cool_down();
                if inner.changed.swap(false, Ordering::Relaxed) || late {
                    inner.tell_queue();
                }
                // the clock of the device may be set while we sleep, so never for long
                let next = lock(&inner.queue).next_time();
                next.map_or(5, |at| (at - now).clamp(1, 5))
            };
            if stop.wait(Duration::from_secs(pause as u64)).is_err() {
                return;
            }
        }
    }

    /// The parts of the print that is running now, if they were found out before.
    fn plan(&self, session: &Session) -> Option<Plan> {
        let job = session.snapshot().status.job?;
        let mut plans = lock(&self.plans);
        let (file, name, plan) = plans.get(&session.target.id)?;
        let same = job.file == *file || job.name == *name;
        let layers = plan.layers.zip(job.layers).is_none_or(|(a, b)| a == b);
        if same && layers {
            return Some(plan.clone());
        }
        plans.remove(&session.target.id);
        None
    }

    /// Runs `work` in a thread of its own. The job is known under its number until it ends.
    fn job(self: &Arc<Self>, printer: &str, upload: bool, work: impl FnOnce(&Arc<Self>, u64, Net) + Send + 'static) -> Result<Value> {
        let job = self.number();
        let net = self.net(printer);
        {
            let mut jobs = lock(&self.jobs);
            if upload && jobs.values().any(|j| j.upload && j.printer == printer) {
                return Err(Error::new(Kind::Busy)
                    .say("A file is already on its way to this printer.")
                    .hint("Wait until it has arrived, or cancel it."));
            }
            jobs.insert(job, Job { printer: printer.to_owned(), stop: net.stop.clone(), upload });
        }
        let inner = self.clone();
        let started = thread::Builder::new().name("printer-job".into()).spawn(move || {
            work(&inner, job, net);
            lock(&inner.jobs).remove(&job);
        });
        if let Err(e) = started {
            lock(&self.jobs).remove(&job);
            return Err(Error::new(Kind::Internal).detail(e.to_string()));
        }
        Ok(json!({"job": job}))
    }
}

fn target(args: &Value) -> Result<Target> {
    let id = args.raw("id").filter(|id| !id.is_empty() && id.len() <= 200).ok_or_else(|| wrong("id missing"))?;
    let family = match (args.raw("family"), args.raw("host_type")) {
        (Some(name), _) => Family::from_name(name),
        (None, Some(host)) => Family::from_host_type(host),
        (None, None) => None,
    };
    let family =
        family.ok_or_else(|| Error::new(Kind::Unsupported).say("This kind of connection is not supported.").detail("unknown family"))?;
    let secret = |key: &str| Secret::new(args.raw(key).unwrap_or_default().trim());
    let text = |key: &str| args.raw(key).unwrap_or_default().trim().to_owned();
    if family == Family::Usb {
        // no place in a network: a serial port, or a name the app gave
        let unit = text("address");
        if unit.is_empty() || unit.len() > 500 {
            return Err(wrong("address missing"));
        }
        let address = Place { tls: false, host: "usb".into(), port: None, path: String::new() };
        return Ok(Target { id: id.to_owned(), family, address, login: Login::default(), unit, ports: BTreeMap::new() });
    }
    Ok(Target {
        id: id.to_owned(),
        family,
        address: Place::parse(args.raw("address").unwrap_or_default())?,
        login: Login { code: secret("code"), key: secret("key"), user: text("user"), password: secret("password"), serial: text("serial") },
        unit: text("unit"),
        ports: doors(args),
    })
}

/// What is plugged in. Nothing is opened for that.
fn ports() -> Value {
    #[cfg(target_os = "linux")]
    return crate::cable::tty::ports().iter().map(|p| json!({"address": p.address, "name": p.name})).collect();
    #[cfg(not(target_os = "linux"))]
    json!([])
}

fn doors(args: &Value) -> BTreeMap<String, u16> {
    let ports = args.at("ports").as_object().into_iter().flatten();
    ports.filter_map(|(name, port)| Some((name.clone(), json::integer(port).and_then(|p| u16::try_from(p).ok())?))).collect()
}

fn link_json(id: &str, link: &LinkState, info: &crate::model::Info) -> Value {
    let mut out = json!({"id": id, "state": link.name(), "info": info.json()});
    match link {
        LinkState::Waiting { error, pause } => {
            out["error"] = error.json();
            out["retry_ms"] = json!(pause.as_millis() as u64);
        }
        LinkState::Refused { error } => out["error"] = error.json(),
        _ => {}
    }
    out
}

impl Hub {
    pub fn new(config: Config, events: Events, pictures: Pictures) -> Self {
        let inner = Arc::new(Inner {
            out: RwLock::new(Some((events, pictures))),
            trust: config.trust_file.map_or_else(Trust::in_memory, Trust::load),
            limits: config.limits,
            client: config.client.as_deref().unwrap_or(crate::CLIENT).into(),
            places: config.places,
            stop: Stop::new(),
            next: AtomicU64::new(1),
            folder: config.folder.clone(),
            printers: Mutex::default(),
            jobs: Mutex::default(),
            cameras: Mutex::default(),
            plans: Mutex::default(),
            names: Mutex::default(),
            journal: Mutex::new(Journal::load(config.folder.as_ref().map(|f| f.join("journal.json")))),
            queue: Mutex::new(Queue::load(config.folder.as_ref().map(|f| f.join("queue")))),
            spools: Mutex::new(spools::Spools::load(config.folder.as_ref().map(|f| f.join("spoolman.json")))),
            filled: Mutex::new(crate::fill::Filled::load(config.folder.as_ref().map(|f| f.join("slots.json")))),
            warm: Mutex::default(),
            changed: AtomicBool::new(false),
            listeners: RwLock::default(),
        });
        let (weak, stop) = (Arc::downgrade(&inner), inner.stop.child());
        // without it only starts at a set time are missing
        drop(thread::Builder::new().name("printer-clock".into()).spawn(move || Inner::clock(&weak, &stop)));
        Self(inner)
    }

    /// `listener` hears all events until the hub is closed. It must not wait for anything.
    pub fn listen(&self, listener: Listener) {
        self.0.listeners.write().unwrap_or_else(PoisonError::into_inner).push(listener);
    }

    /// Runs one command, see `PRINTERS.md`. Returns at once.
    pub fn call(&self, command: &str, args: &Value) -> Result<Value> {
        let inner = &self.0;
        inner.stop.check()?;
        match command {
            "printers.families" => Ok(Family::ALL.iter().map(|f| f.json()).collect()),
            "printers.ports" => Ok(ports()),
            // reads a few megabytes at most, except of a project without its list of settings
            "printers.settings" => {
                let path = args.raw("file").ok_or_else(|| wrong("file missing"))?;
                let mut file = std::fs::File::open(path).map_err(crate::net::http::unreadable)?;
                Ok(crate::settings_file::read(&mut file)?.json())
            }
            "printers.scan" => self.scan(args),
            "printers.probe" => self.probe(args),
            "printers.connect" => self.connect(args),
            "printers.disconnect" => {
                let id = args.raw("id").ok_or_else(|| wrong("id missing"))?;
                // whoever is hot because of us is told to cool before nobody here can reach it any more
                inner.let_go(id);
                self.camera_stop(id);
                for job in lock(&inner.jobs).values().filter(|j| j.printer == id) {
                    job.stop.stop();
                }
                Ok(json!(lock(&inner.printers).remove(id).is_some()))
            }
            "printers.list" => Ok(lock(&inner.printers).values().map(|s| self.describe(s)).collect()),
            "printers.status" => Ok(self.describe(&*inner.printer(args)?)),
            "printers.act" => self.act(args),
            "printers.match" => {
                let status = inner.printer(args)?.snapshot().status;
                let wanted = Options::read(args).filaments;
                let used = args.list("filaments").iter().map(|f| f.flag("used") != Some(false));
                let filaments: Vec<_> = wanted.into_iter().zip(used).collect();
                Ok(json!({"slots": crate::slots::propose(&filaments, &status.slots)}))
            }
            "printers.presets" => {
                let session = inner.printer(args)?;
                let (id, status) = (&session.target.id, session.snapshot().status);
                let list = |key: &str| -> Vec<_> {
                    let one = |p: &Value| crate::slots::Known {
                        name: p.text("name").unwrap_or_default(),
                        material: p.text("material").unwrap_or_default(),
                    };
                    args.list(key).iter().map(one).collect()
                };
                // `hidden`: those the person has not switched on
                let (known, hidden) = (list("presets"), list("hidden"));
                // a slot nobody knows anything about is asked for, so it is in the list too
                let there = |s: &&crate::model::Slot| s.filled != crate::model::Filled::Empty;
                let boxes: Vec<_> = status.slots.iter().filter(there).filter(|s| !s.external).collect();
                // without a filament box there is only the spool holder
                let slots = if boxes.is_empty() {
                    status.slots.iter().filter(there).filter(|s| s.filled == crate::model::Filled::Loaded).collect()
                } else {
                    boxes
                };
                let one = |s: &&crate::model::Slot| {
                    let found = inner.setting(id, s, &known, &hidden);
                    let mine = inner.spool_in(id, s);
                    let (material, name, brand) =
                        mine.as_ref().map_or((&s.material, &s.name, &s.brand), |m| (&m.material, &m.name, &m.brand));
                    json!({"id": s.id, "label": s.label, "unit": s.unit, "fresh": found.is_some_and(|(_, off)| off), "filled": s.filled == crate::model::Filled::Loaded, "material": material, "name": name, "brand": brand, "spool": mine.as_ref().map(|m| &m.id),
                        "color": s.colors.first(), "colors": s.colors, "percent": s.percent, "preset": found.map(|(k, _)| &k.name)})
                };
                Ok(slots.iter().map(one).collect())
            }
            "printers.send" => self.send(args),
            "printers.queue" => Ok(inner.queue_json()),
            "printers.journal" => Ok(lock(&inner.journal).news()),
            "printers.journal_told" => {
                let change = args.at("change").as_u64().ok_or_else(|| wrong("change missing"))?;
                Ok(json!(lock(&inner.journal).told(args.raw("mark").unwrap_or_default(), change)))
            }
            "printers.setting" => crate::fill::setting(args),
            // what stands on the tag of a spool: `message` (NDEF) or `memory` of the chip, as base64; null: nothing that is known
            "printers.tag" => {
                let bytes = |key: &str| args.raw(key).filter(|t| t.len() < 20_000).and_then(|t| STANDARD.decode(t).ok());
                let tag = bytes("message").and_then(|b| crate::tag::message(&b)).or_else(|| crate::tag::memory(&bytes("memory")?));
                Ok(tag.map_or(Value::Null, |t| t.json()))
            }
            // what the page "Device" shows of this printer, in words: `mode` is `easy`, `intermediate` or `pro`
            "printers.desk" => {
                let about = self.describe(&*inner.printer(args)?);
                let mode = crate::desk::Mode::from_name(args.raw("mode").unwrap_or_default());
                Ok(crate::desk::page(&about["status"], mode, about["family"].as_str().unwrap_or_default()))
            }
            "printers.touch" | "printers.cool" | "printers.heat_off" | "printers.leave" => self.heat(command, args),
            _ if command.starts_with("printers.fill") => self.fill(command, args),
            _ if command.starts_with("printers.unit") => self.units(command, args),
            _ if command.starts_with("printers.queue_") => self.queue(command, args),
            _ if command.starts_with("printers.spoolman") => self.spoolman(command, args),
            "printers.cancel" => {
                let job = args.at("job").as_u64().ok_or_else(|| wrong("job missing"))?;
                // the job is still in the list until it has ended
                let stop = lock(&inner.jobs).get(&job).map(|j| j.stop.clone());
                Ok(json!(stop.inspect(Stop::stop).is_some()))
            }
            "printers.camera" => self.camera(args),
            "printers.camera_stop" => Ok(json!(self.camera_stop(args.raw("id").unwrap_or_default()))),
            "printers.camera_greet" => self.camera_greet(args),
            "printers.parts" => self.parts(args),
            "printers.mesh" => self.mesh(args),
            "printers.records" => self.records(args),
            "printers.mesh_view" => {
                let mesh = Mesh::read(args.at("mesh")).ok_or_else(|| wrong("no mesh"))?;
                let area: Option<Vec<f64>> = args.list("area").iter().map(|n| n.as_f64()).collect();
                Ok(mesh::view(&mesh, area.and_then(|a| a.try_into().ok()), args.num("turn").unwrap_or(-30.0)))
            }
            #[cfg(feature = "later")]
            "printers.ask_key" => self.ask_key(args),
            "printers.certificates" => Ok(inner.trust.known(args.raw("id").ok_or_else(|| wrong("id missing"))?)),
            "printers.trust" => {
                let id = args.raw("id").ok_or_else(|| wrong("id missing"))?;
                let port = args.int("port").and_then(|p| u16::try_from(p).ok()).ok_or_else(|| wrong("port missing"))?;
                let print = args.raw("fingerprint").filter(|f| f.len() == 64 && f.bytes().all(|b| b.is_ascii_hexdigit()));
                inner.trust.accept(id, port, print.ok_or_else(|| wrong("fingerprint missing"))?);
                if let Some(session) = lock(&inner.printers).get(id) {
                    session.wake();
                }
                Ok(json!(true))
            }
            "printers.forget" => {
                let id = args.raw("id").ok_or_else(|| wrong("id missing"))?;
                inner.trust.forget(id);
                lock(&inner.filled).forget_printer(id);
                if lock(&inner.queue).without(id) {
                    inner.tell_queue();
                }
                Ok(json!(true))
            }
            "printers.wake" | "printers.sleep" => {
                let busy: Vec<String> = lock(&inner.jobs).values().filter(|j| j.upload).map(|j| j.printer.clone()).collect();
                let one = args.raw("id");
                for (id, session) in lock(&inner.printers).iter().filter(|(id, _)| one.is_none_or(|one| one == id.as_str())) {
                    // a file on its way keeps its printer awake, and so does heat from here: without a connection nobody would switch it off
                    let warm = !lock(&inner.warm).hot(id).is_empty();
                    match command {
                        "printers.wake" => session.wake(),
                        _ if warm || busy.contains(id) => {}
                        _ => session.sleep(),
                    }
                }
                Ok(json!(true))
            }
            _ => Err(wrong(format!("unknown command {}", json::clean_to(command, 60)))),
        }
    }

    fn describe(&self, session: &Session) -> Value {
        let now = session.snapshot();
        let mut out = link_json(&session.target.id, &now.link, &now.info);
        out["family"] = json!(session.target.family.name());
        let usb = session.target.family == Family::Usb;
        out["address"] = json!(if usb { session.target.unit.clone() } else { session.target.address.text() });
        let mut status = now.status;
        self.0.count_parts(&session.target.id, &mut status);
        out["status"] = self.0.status_json(&session.target.id, &status);
        out
    }

    fn scan(&self, args: &Value) -> Result<Value> {
        let seconds = args.num("seconds").unwrap_or(8.0).clamp(1.0, 60.0);
        self.0.job("", false, move |inner, job, net| {
            find::scan(&inner.places, &net, Duration::from_secs_f64(seconds), &|found| {
                inner.tell("printer_found", json!({"job": job, "printer": found.json()}));
            });
            inner.tell("printer_scan", json!({"job": job, "state": if net.stop.is_stopped() { "canceled" } else { "done" }}));
        })
    }

    fn probe(&self, args: &Value) -> Result<Value> {
        let place = Place::parse(args.raw("address").unwrap_or_default())?;
        let doors = doors(args);
        self.0.job("", false, move |inner, job, net| {
            let mut out = json!({"job": job, "address": place.text()});
            match probe::probe(&net, &place, &doors) {
                Ok(found) => out["printers"] = found.iter().map(find::Found::json).collect(),
                Err(error) => out["error"] = error.json(),
            }
            inner.tell("printer_probe", out);
        })
    }

    fn connect(&self, args: &Value) -> Result<Value> {
        let inner = &self.0;
        let target = target(args)?;
        let id = target.id.clone();
        let mut printers = lock(&inner.printers);
        if let Some(old) = printers.get(&id) {
            if old.target == target {
                // the same again: at least try at once
                if matches!(old.snapshot().link, LinkState::Waiting { .. } | LinkState::Refused { .. } | LinkState::Asleep) {
                    old.wake();
                }
                return Ok(json!({"id": id}));
            }
            // the old one may be another printer: it must not stay hot
            drop(printers);
            inner.let_go(&id);
            printers = lock(&inner.printers);
            printers.remove(&id);
        }
        let out = Arc::downgrade(inner);
        let name = id.clone();
        let tell = Box::new(move |news| {
            let Some(inner) = out.upgrade() else { return };
            match news {
                News::Link(state, info) => inner.tell("printer_link", link_json(&name, &state, &info)),
                News::Status(mut status) => {
                    if !status.state.has_job() {
                        lock(&inner.plans).remove(&name);
                    }
                    inner.count_parts(&name, &mut status);
                    inner.follow_heat(&name, &status, Moment::now());
                    let end = lock(&inner.journal).follow(&name, &status);
                    if let Some(end) = end {
                        inner.tell("print", end);
                    }
                    if lock(&inner.queue).follow(&name, Some(&status), Instant::now()) {
                        inner.tell_queue();
                    }
                    inner.tell("printer_status", json!({"id": name, "status": inner.status_json(&name, &status)}));
                }
            }
        });
        let net = inner.net(&id);
        printers.insert(id.clone(), Arc::new(Session::start(target, net, tell)?));
        Ok(json!({"id": id}))
    }

    fn act(&self, args: &Value) -> Result<Value> {
        let inner = self.0.clone();
        let session = inner.printer(args)?;
        let mut action = Action::read(args)?;
        if let Action::Skip { all, .. } = &mut action {
            *all = inner.plan(&session).map(|plan| plan.ids()).unwrap_or_default();
        }
        let (job, id, name) = (inner.number(), session.target.id.clone(), action.name());
        let typed = match &action {
            Action::Line { text } => crate::hands::is_emergency(text),
            other => matches!(other, Action::Emergency),
        };
        if typed {
            let told = inner.clone();
            let (to, mark) = (id.clone(), name);
            let answered = AtomicBool::new(false);
            session.emergency(move |halt| {
                told.tell("printer_stop", json!({"id": to, "job": job, "state": halt.name()}));
                // whoever waits for the answer of an order hears it, too, and once
                if halt != Halt::Sent && !answered.swap(true, Ordering::SeqCst) {
                    let error = (halt == Halt::Silent).then(|| {
                        Error::new(Kind::Timeout).say("The printer has not answered the emergency stop.").hint("Switch it off at the printer.").json()
                    });
                    told.tell("printer_reply", json!({"id": to, "job": job, "action": mark, "ok": error.is_none(), "error": error}));
                }
            })?;
            return Ok(json!({"job": job}));
        }
        // watched from before it goes out: its answer may never come, and it gets hot all the same
        let heats = crate::warm::orders_heat(&action);
        if heats {
            lock(&inner.warm).heated(&id, &action, &session.snapshot().status, Moment::now());
        }
        let order = action.clone();
        // the answer to `"ask": "nothing_prints"`
        if args.flag("nothing_prints") == Some(true) {
            session.assured();
        }
        let skipped = if let Action::Skip { parts, .. } = &action { parts.clone() } else { Vec::new() };
        session.act(action, move |result| {
            let mut out = json!({"id": id, "job": job, "action": name, "ok": result.is_ok()});
            if result.is_ok() && !skipped.is_empty() {
                let known = lock(&inner.names).get(&id).cloned().unwrap_or_default();
                let names: Vec<String> = skipped.iter().map(|part| known.get(part).unwrap_or(part).clone()).collect();
                let told = lock(&inner.journal).skipped(&id, &names);
                if let Some(told) = told {
                    inner.tell("print", told);
                }
            }
            if heats {
                let no = result.as_ref().is_err_and(|e| matches!(e.kind, Kind::Refused | Kind::Busy | Kind::Unsupported | Kind::Argument | Kind::Canceled | Kind::NotFound));
                lock(&inner.warm).answered(&id, &order, no, result.is_ok(), Moment::now());
            }
            inner.someone_is_there(&id);
            if let Err(error) = result {
                out["error"] = error.json();
            }
            inner.tell("printer_reply", out);
        });
        Ok(json!({"job": job}))
    }

    fn send(&self, args: &Value) -> Result<Value> {
        let session = self.0.printer(args)?;
        let path = PathBuf::from(args.raw("file").filter(|f| !f.is_empty()).ok_or_else(|| wrong("file missing"))?);
        let given = args.raw("name").filter(|n| !n.trim().is_empty()).map(str::to_owned);
        let name = given.or_else(|| path.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
        let wish = Wish { path, name, start: args.flag("start") == Some(true), options: Options::read(args.at("options")) };
        let how = args.raw("how").filter(|h| h.len() < 20).unwrap_or("sent").to_owned();
        let from = args.text("from").unwrap_or_default();
        self.0.carry(session, wish, Errand { how, about: args.at("about").clone(), from, waiting: None })
    }

    /// The prints that wait: see `queue.rs`.
    fn queue(&self, command: &str, args: &Value) -> Result<Value> {
        let inner = &self.0;
        let id = || args.raw("id").ok_or_else(|| wrong("id missing"));
        // every start needs the word of a person, and it has to be said for exactly this one
        let empty = || {
            let said = args.flag("empty") == Some(true);
            said.then_some(()).ok_or_else(|| wrong("nobody has said that the plate is empty"))
        };
        let out = match command {
            "printers.queue_add" => {
                let path = PathBuf::from(args.raw("file").filter(|f| !f.is_empty()).ok_or_else(|| wrong("file missing"))?);
                let printers: Vec<String> = args.list("printers").iter().filter_map(|p| p.as_str()).map(str::to_owned).collect();
                let name = args.raw("name").filter(|n| !n.trim().is_empty()).unwrap_or("print");
                json!(lock(&inner.queue).add(&path, name, &printers, args)?)
            }
            "printers.queue_move" => {
                let to = args.int("to").and_then(|to| usize::try_from(to).ok()).ok_or_else(|| wrong("to missing"))?;
                lock(&inner.queue).move_to(id()?, to)?;
                json!(true)
            }
            "printers.queue_remove" => {
                lock(&inner.queue).remove(id()?)?;
                json!(true)
            }
            "printers.queue_change" => {
                lock(&inner.queue).change(id()?, args.raw("printer"), Some(args.at("options")).filter(|o| !o.is_null()))?;
                json!(true)
            }
            "printers.queue_times" => {
                lock(&inner.queue).allow_times(args.flag("on") == Some(true));
                json!(true)
            }
            "printers.queue_time" => {
                let at = args.int("at");
                let status = match at {
                    Some(_) => {
                        empty()?;
                        let printer = lock(&inner.queue).get(id()?)?.printer.clone().unwrap_or_default();
                        let session = lock(&inner.printers).get(&printer).cloned();
                        session.map(|s| s.snapshot()).filter(|now| now.link == LinkState::Online).map(|now| now.status)
                    }
                    None => None,
                };
                lock(&inner.queue).set_time(id()?, at, crate::journal::now(), status.as_ref())?;
                json!(true)
            }
            "printers.queue_start" => {
                empty()?;
                let options = Some(args.at("options")).filter(|o| !o.is_null());
                return inner.start_waiting(id()?, args.raw("printer"), options, "queue");
            }
            _ => return Err(wrong(format!("unknown command {}", json::clean_to(command, 60)))),
        };
        inner.tell_queue();
        Ok(out)
    }

    /// Finds out what is on the plate of the running print; comes as `printer_parts`.
    fn parts(&self, args: &Value) -> Result<Value> {
        let session = self.0.printer(args)?;
        self.0.job("", false, move |inner, job, net| {
            let id = &session.target.id;
            let mut out = json!({"id": id, "job": job});
            let result = match (session.snapshot().status.job, inner.plan(&session)) {
                (None, _) => Err(Error::new(Kind::NotFound).say("Nothing is being printed right now.").hint("")),
                (Some(_), Some(plan)) => Ok(plan),
                (Some(printed), None) => session.parts(Net { id: id.clone(), ..net }).inspect(|plan| {
                    if session.target.family == Family::Bambu {
                        lock(&inner.plans).insert(id.clone(), (printed.file, printed.name, plan.clone()));
                    }
                }),
            };
            match result {
                Ok(plan) => {
                    let names = plan.parts.iter().map(|p| (p.id.clone(), p.name.clone())).collect();
                    lock(&inner.names).insert(id.clone(), names);
                    json::merge(&mut out, plan.json());
                    // newer than the last report, for those who only listen to this one
                    let mut status = session.snapshot().status;
                    inner.count_parts(id, &mut status);
                    out["now"] = status.parts.map_or(Value::Null, |now| now.json());
                }
                Err(error) => out["error"] = error.json(),
            }
            inner.tell("printer_parts", out);
        })
    }

    /// How high the plate is; comes as `printer_mesh`.
    /// What lies on the printer: an answer `printer_records` with `files`, `prints` and `films`.
    fn records(&self, args: &Value) -> Result<Value> {
        let session = self.0.printer(args)?;
        self.0.job("", false, move |inner, job, _| {
            let mut out = json!({"id": session.target.id, "job": job});
            match session.records() {
                Ok(records) => json::merge(&mut out, records.json()),
                Err(error) => out["error"] = error.json(),
            }
            inner.tell("printer_records", out);
        })
    }

    fn mesh(&self, args: &Value) -> Result<Value> {
        let session = self.0.printer(args)?;
        let name = args.raw("name").map(str::to_owned);
        self.0.job("", false, move |inner, job, _| {
            let mut out = json!({"id": session.target.id, "job": job});
            let result = session.mesh().and_then(|own| {
                let mesh = Mesh::klipper(&own, name.as_deref()).ok_or_else(|| {
                    Error::new(Kind::NotFound)
                        .say("The plate has not been measured yet.")
                        .hint("Start it at the printer or its web page: BED_MESH_CALIBRATE. Many printers do it before each print.")
                })?;
                Ok((mesh.json(), own.at("area").clone()))
            });
            match result {
                Ok((mesh, area)) => (out["mesh"], out["area"]) = (mesh, area),
                Err(error) => out["error"] = error.json(),
            }
            inner.tell("printer_mesh", out);
        })
    }

    /// Starts to fetch pictures, or tells where a player finds them.
    fn camera(&self, args: &Value) -> Result<Value> {
        let session = self.0.printer(args)?;
        let id = session.target.id.clone();
        let fps = args.num("fps").unwrap_or(10.0).clamp(0.1, 30.0);
        self.camera_stop(&id);
        let inner = self.0.clone();
        let place = id.clone();
        self.0
            .job("", false, move |_, job, net| {
                lock(&inner.cameras).insert(id.clone(), (job, net.stop.clone()));
                let scrub = session.target.secrets();
                let say = |state: &str, more: Value| {
                    let mut out = json!({"id": id, "job": job, "state": state});
                    json::merge(&mut out, more);
                    inner.tell("printer_camera", out);
                };
                let pause = Duration::from_secs_f64(1.0 / fps);
                let mut tries = 0;
                loop {
                    let camera = match session.camera(Net { id: id.clone(), ..net.clone() }) {
                        Ok(camera) => camera,
                        Err(error) => {
                            say("error", json!({"error": scrub.error(error).json()}));
                            break;
                        }
                    };
                    if !matches!(camera.kind(), CameraKind::Pictures | CameraKind::Snapshots) {
                        say("ready", json!({"camera": camera.json()}));
                        break;
                    }
                    let mut shown: Option<Instant> = None;
                    let result = camera.watch(&mut |picture| {
                        if shown.is_none() {
                            say("on", json!({"camera": camera.json()}));
                            tries = 0;
                        }
                        if shown.is_none_or(|t| t.elapsed() >= pause) {
                            shown = Some(Instant::now());
                            inner.show(&id, picture);
                        }
                        true
                    });
                    if net.stop.is_stopped() {
                        say("off", json!({}));
                        break;
                    }
                    tries += 1;
                    let error = scrub.error(result.err().unwrap_or_default());
                    // cameras drop out now and then; a few new tries before a person hears of it
                    if error.needs_person() || tries > 4 || net.stop.wait(Duration::from_millis(500 * tries)).is_err() {
                        say(if net.stop.is_stopped() { "off" } else { "error" }, json!({"error": error.json()}));
                        break;
                    }
                }
                let mut cameras = lock(&inner.cameras);
                if cameras.get(&id).is_some_and(|(owner, _)| *owner == job) {
                    cameras.remove(&id);
                }
            })
            .map(|mut out| {
                out["id"] = json!(place);
                out
            })
    }

    fn camera_stop(&self, id: &str) -> bool {
        let camera = lock(&self.0.cameras).remove(id);
        camera.inspect(|(_, stop)| stop.stop()).is_some()
    }

    /// Passes the offer of a WebRTC player to the printer; the answer comes as an event.
    fn camera_greet(&self, args: &Value) -> Result<Value> {
        let session = self.0.printer(args)?;
        let offer = args.raw("sdp").filter(|s| !s.is_empty() && s.len() < 200_000).ok_or_else(|| wrong("sdp missing"))?.to_owned();
        self.0.job("", false, move |inner, job, net| {
            let id = &session.target.id;
            let answer = session.camera(Net { id: id.clone(), ..net }).and_then(|camera| camera.greet(&offer));
            let mut out = json!({"id": id, "job": job, "state": "answer"});
            match answer {
                Ok(sdp) => out["sdp"] = json!(sdp),
                Err(error) => {
                    out["state"] = json!("error");
                    out["error"] = session.target.secrets().error(error).json();
                }
            }
            inner.tell("printer_camera", out);
        })
    }

    #[cfg(feature = "later")]
    /// Asks OctoPrint for a key; a person has to allow it there.
    fn ask_key(&self, args: &Value) -> Result<Value> {
        let mut args = args.clone();
        args["family"] = json!("octoprint");
        if !args.has("id") {
            args["id"] = json!("octoprint-key");
        }
        let target = target(&args)?;
        let app = self.0.client.split('/').next().unwrap_or("app").to_owned();
        self.0.job("", false, move |inner, job, net| {
            let net = Net { id: target.id.clone(), ..net };
            let say = |state: &str, key: &str, value: Value| {
                let mut out = json!({"job": job, "state": state});
                out[key] = value;
                inner.tell("printer_key", out);
            };
            match octoprint::ask_key(&target, &net, &app, &mut || say("waiting", "address", json!(target.address.text()))) {
                Ok(key) => say("done", "key", json!(key.expose())),
                Err(error) => {
                    say(if error.kind == Kind::Canceled { "canceled" } else { "error" }, "error", Scrubber::default().error(error).json())
                }
            }
        })
    }

    /// Lets tests of the C interface send events and pictures without a printer.
    #[cfg(test)]
    pub fn echo(&self, kind: &str, data: Value, picture: &[u8]) {
        self.0.tell(kind, data);
        self.0.show(kind, picture);
    }

    /// Ends everything. No event is delivered after this has returned.
    pub fn close(&self) {
        self.0.stop.stop();
        lock(&self.0.cameras).clear();
        // waits for events that are being delivered right now
        *self.0.out.write().unwrap_or_else(PoisonError::into_inner) = None;
        self.0.listeners.write().unwrap_or_else(PoisonError::into_inner).clear();
        lock(&self.0.printers).clear();
    }
}

impl Drop for Hub {
    fn drop(&mut self) {
        self.close();
    }
}
