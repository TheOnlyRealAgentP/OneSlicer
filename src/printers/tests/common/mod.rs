//! A stand-in, the hub of the app beside it, and everything the hub has told.
#![allow(dead_code)]

use printers::hub::{Config, Hub};
use printers::net::Limits;
use printers::standin::Standin;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub type Log = Arc<Mutex<Vec<(String, Value)>>>;

/// Short waits, so that the tests of broken connections do not take minutes.
pub fn limits() -> Limits {
    Limits {
        connect: Duration::from_secs(2),
        reply: Duration::from_secs(3),
        stall: Duration::from_millis(1500),
        digest: Duration::from_secs(5),
        silence: Duration::from_millis(1500),
        poll: Duration::from_millis(100),
        retry: Duration::from_millis(100),
        retry_max: Duration::from_millis(400),
    }
}

pub struct Stage {
    pub printer: Standin,
    pub hub: Hub,
    pub log: Log,
    pub pictures: Arc<Mutex<Vec<Vec<u8>>>>,
    pub dir: PathBuf,
}

impl Stage {
    pub fn new(name: &str) -> Self {
        Self::with(name, |_| {})
    }

    pub fn with(name: &str, faults: impl FnOnce(&mut printers::standin::Faults)) -> Self {
        let printer = Standin::start(name, 0).unwrap();
        printer.faults(faults);
        let log = Log::default();
        let pictures: Arc<Mutex<Vec<Vec<u8>>>> = Arc::default();
        let (heard, seen) = (log.clone(), pictures.clone());
        let config = Config { client: Some("Test/1.0".into()), limits: limits(), ..Config::default() };
        let hub = Hub::new(
            config,
            Box::new(move |kind, data| heard.lock().unwrap().push((kind.to_owned(), data.clone()))),
            Box::new(move |_, picture| seen.lock().unwrap().push(picture.to_vec())),
        );
        let dir = std::env::temp_dir()
            .join(format!("printers-{name}-{}-{:?}", std::process::id(), thread::current().id()).replace(['(', ')'], ""));
        std::fs::create_dir_all(&dir).unwrap();
        Self { printer, hub, log, pictures, dir }
    }

    pub fn call(&self, command: &str, args: Value) -> Value {
        self.hub.call(command, &args).unwrap_or_else(|e| panic!("{command}: {e}"))
    }

    pub fn connect(&self) {
        self.call("printers.connect", self.printer.connect.clone());
    }

    pub fn online(name: &str) -> Self {
        let stage = Self::new(name);
        stage.connect();
        stage.link("online");
        stage
    }

    pub fn id(&self) -> &'static str {
        self.printer.name
    }

    pub fn now(&self) -> Value {
        self.call("printers.status", json!({"id": self.id()}))
    }

    pub fn until(&self, what: &str, seconds: u64, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(seconds);
        while !done() {
            if Instant::now() > end {
                let log = self.log.lock().unwrap();
                let tail: Vec<String> = log.iter().rev().take(12).map(|(k, v)| format!("{k} {v}").chars().take(600).collect()).collect();
                panic!(
                    "{}: waited in vain for {what}\nnow: {}\nlast events:\n{}\norders: {:?}",
                    self.id(),
                    self.now(),
                    tail.join("\n"),
                    self.printer.machine().orders
                );
            }
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Waits until the connection is in this state.
    pub fn link(&self, state: &str) -> Value {
        self.until(&format!("link {state}"), 15, || self.now()["state"] == state);
        self.now()
    }

    pub fn state(&self) -> String {
        self.now()["status"]["state"].as_str().unwrap().to_owned()
    }

    pub fn reach(&self, states: &[&str]) {
        self.until(&format!("state {states:?}"), 15, || states.contains(&self.state().as_str()));
    }

    /// The first event of this kind for a job that `fits`.
    pub fn event(&self, kind: &str, job: &Value, fits: impl Fn(&Value) -> bool) -> Value {
        let find = || self.log.lock().unwrap().iter().find(|(k, v)| k == kind && v["job"] == job["job"] && fits(v)).map(|(_, v)| v.clone());
        self.until(&format!("{kind} of {job}"), 45, || find().is_some());
        find().unwrap()
    }

    /// Gives an order and returns the printer's word.
    pub fn act(&self, action: &str, more: Value) -> Value {
        let mut args = more;
        args["id"] = json!(self.id());
        args["action"] = json!(action);
        let job = self.call("printers.act", args);
        self.event("printer_reply", &job, |_| true)
    }

    pub fn file(&self, size: usize) -> (PathBuf, Vec<u8>) {
        let bambu = self.id().starts_with("bambu");
        let path = self.dir.join(if bambu { "My box.gcode.3mf" } else { "My box.gcode" });
        let mut bytes: Vec<u8> = (0..size).map(|i| (i * 31 % 251) as u8).collect();
        if bambu {
            bytes.extend(project());
        }
        std::fs::write(&path, &bytes).unwrap();
        (path, bytes)
    }

    pub fn end_of(&self, job: &Value) -> Value {
        self.event("printer_send", job, |v| matches!(v["state"].as_str(), Some("done" | "error" | "canceled")))
    }

    /// The bytes of the only file on the printer.
    pub fn stored(&self) -> Option<Vec<u8>> {
        self.printer.machine().files.values().next().cloned()
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
        if thread::panicking() {
            return;
        }
        // whatever happened, no secret was told to anybody
        for (kind, data) in self.log.lock().unwrap().iter() {
            let text = data.to_string();
            for secret in self.printer.secrets() {
                assert!(!text.contains(&secret), "{} tells its secret in {kind}: {text}", self.printer.name);
            }
        }
    }
}

/// The end of a ZIP file with one sliced plate in it.
pub fn project() -> Vec<u8> {
    let name = b"Metadata/plate_1.gcode";
    let mut list = b"PK\x01\x02\x14\0\x14\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0".to_vec();
    list.extend((name.len() as u16).to_le_bytes());
    list.extend([0; 16]);
    list.extend(name);
    list
}

/// Bytes of a project file whose list of contents starts right after `before` bytes.
pub fn finish_project(bytes: &mut Vec<u8>, before: usize) {
    let length = (bytes.len() - before) as u32;
    bytes.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
    bytes.extend(length.to_le_bytes());
    bytes.extend((before as u32).to_le_bytes());
    bytes.extend([0, 0]);
}

/// The options for a print that makes use of what the printer has.
pub fn options(stage: &Stage) -> Value {
    let now = stage.now();
    let slots = now["status"]["slots"].as_array().unwrap();
    let pick: Vec<&Value> = slots.iter().filter(|s| s["filled"] == true && s["external"] == false).take(2).collect();
    let picks = now["status"]["can"].as_array().unwrap().iter().any(|c| c == "slots");
    let filaments: Vec<Value> = if picks {
        pick.iter().map(|s| json!({"material": s["material"], "color": s["colors"][0], "slot": s["id"]})).collect()
    } else {
        vec![]
    };
    json!({"level_bed": true, "timelapse": false, "filaments": filaments})
}

pub fn send_job(stage: &Stage, size: usize, start: bool, options: Value) -> Value {
    let (path, _) = stage.file(size);
    if stage.id().starts_with("bambu") {
        let mut bytes = std::fs::read(&path).unwrap();
        finish_project(&mut bytes, size);
        std::fs::write(&path, &bytes).unwrap();
    }
    stage.call("printers.send", json!({"id": stage.id(), "file": path, "start": start, "options": options}))
}
