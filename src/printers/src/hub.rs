//! All printers of the app behind one interface: commands in, events out, both as JSON.
//!
//! Every command returns at once. What takes time gets a number (`job`) and reports with events.

use crate::error::{Error, Kind, Result};
#[cfg(feature = "later")]
use crate::family::octoprint;
use crate::find::{self, Places, probe};
use crate::json::{self, Look};
use crate::model::{Action, CameraKind, Family, Login, Options, Target};
use crate::net::stop::Stop;
use crate::net::tls::Trust;
use crate::net::url::Place;
use crate::net::{Limits, Net};
#[cfg(feature = "later")]
use crate::secret::Scrubber;
use crate::secret::Secret;
use crate::send::{self, Step, Wish};
use crate::session::{LinkState, News, Session};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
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
    pub limits: Limits,
    pub places: Places,
}

impl Config {
    pub fn read(value: &Value) -> Self {
        let client = value.text("client").filter(|c| c.bytes().all(|b| b.is_ascii_graphic()));
        Self { client, trust_file: value.raw("trust_file").filter(|f| !f.is_empty()).map(PathBuf::from), ..Self::default() }
    }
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
    printers: Mutex<BTreeMap<String, Arc<Session>>>,
    jobs: Mutex<BTreeMap<u64, Job>>,
    cameras: Mutex<BTreeMap<String, (u64, Stop)>>,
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
        Net { limits: self.limits, client: self.client.clone(), ..Net::new(id, self.trust.clone(), self.stop.child()) }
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
    Ok(Target {
        id: id.to_owned(),
        family,
        address: Place::parse(args.raw("address").unwrap_or_default())?,
        login: Login { code: secret("code"), key: secret("key"), user: text("user"), password: secret("password"), serial: text("serial") },
        unit: text("unit"),
        ports: doors(args),
    })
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
        Self(Arc::new(Inner {
            out: RwLock::new(Some((events, pictures))),
            trust: config.trust_file.map_or_else(Trust::in_memory, Trust::load),
            limits: config.limits,
            client: config.client.as_deref().unwrap_or(crate::CLIENT).into(),
            places: config.places,
            stop: Stop::new(),
            next: AtomicU64::new(1),
            printers: Mutex::default(),
            jobs: Mutex::default(),
            cameras: Mutex::default(),
            listeners: RwLock::default(),
        }))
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
            "printers.scan" => self.scan(args),
            "printers.probe" => self.probe(args),
            "printers.connect" => self.connect(args),
            "printers.disconnect" => {
                let id = args.raw("id").ok_or_else(|| wrong("id missing"))?;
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
                let status = inner.printer(args)?.snapshot().status;
                let known: Vec<_> = args
                    .list("presets")
                    .iter()
                    .map(|p| crate::slots::Known {
                        name: p.text("name").unwrap_or_default(),
                        material: p.text("material").unwrap_or_default(),
                    })
                    .collect();
                let loaded = |s: &&crate::model::Slot| s.filled == crate::model::Filled::Loaded;
                let boxes: Vec<_> = status.slots.iter().filter(loaded).filter(|s| !s.external).collect();
                // without a filament box there is only the spool holder
                let slots = if boxes.is_empty() { status.slots.iter().filter(loaded).collect() } else { boxes };
                Ok(slots.iter().map(|s| json!({"id": s.id, "material": s.material, "color": s.colors.first(), "preset": crate::slots::preset(s, &known).map(|k| &k.name)})).collect())
            }
            "printers.send" => self.send(args),
            "printers.cancel" => {
                let job = args.at("job").as_u64().ok_or_else(|| wrong("job missing"))?;
                // the job is still in the list until it has ended
                let stop = lock(&inner.jobs).get(&job).map(|j| j.stop.clone());
                Ok(json!(stop.inspect(Stop::stop).is_some()))
            }
            "printers.camera" => self.camera(args),
            "printers.camera_stop" => Ok(json!(self.camera_stop(args.raw("id").unwrap_or_default()))),
            "printers.camera_greet" => self.camera_greet(args),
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
                inner.trust.forget(args.raw("id").ok_or_else(|| wrong("id missing"))?);
                Ok(json!(true))
            }
            "printers.wake" | "printers.sleep" => {
                let busy: Vec<String> = lock(&inner.jobs).values().filter(|j| j.upload).map(|j| j.printer.clone()).collect();
                let one = args.raw("id");
                for (id, session) in lock(&inner.printers).iter().filter(|(id, _)| one.is_none_or(|one| one == id.as_str())) {
                    // a file on its way keeps its printer awake
                    match command {
                        "printers.wake" => session.wake(),
                        _ if busy.contains(id) => {}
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
        out["address"] = json!(session.target.address.text());
        out["status"] = now.status.json();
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
            printers.remove(&id);
        }
        let out = Arc::downgrade(inner);
        let name = id.clone();
        let tell = Box::new(move |news| {
            let Some(inner) = out.upgrade() else { return };
            match news {
                News::Link(state, info) => inner.tell("printer_link", link_json(&name, &state, &info)),
                News::Status(status) => inner.tell("printer_status", json!({"id": name, "status": status.json()})),
            }
        });
        let net = inner.net(&id);
        printers.insert(id.clone(), Arc::new(Session::start(target, net, tell)?));
        Ok(json!({"id": id}))
    }

    fn act(&self, args: &Value) -> Result<Value> {
        let inner = self.0.clone();
        let session = inner.printer(args)?;
        let action = Action::read(args)?;
        let (job, id, name) = (inner.number(), session.target.id.clone(), action.name());
        session.act(action, move |result| {
            let mut out = json!({"id": id, "job": job, "action": name, "ok": result.is_ok()});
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
        let id = session.target.id.clone();
        self.0.clone().job(&id.clone(), true, move |inner, job, net| {
            let base = |state: &str| json!({"id": id, "job": job, "state": state});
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
            match result {
                Ok(done) => {
                    out["file"] = json!(done.file);
                    out["started"] = json!(done.started);
                }
                Err(error) => out["error"] = error.json(),
            }
            // free for the next file before anybody hears that this one is done
            lock(&inner.jobs).remove(&job);
            inner.tell("printer_send", out);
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
