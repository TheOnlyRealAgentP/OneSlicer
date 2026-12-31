//! Everything the app does with a printer on a cable: a simulated Marlin on a pseudo terminal.

#![cfg(all(feature = "standins", target_os = "linux"))]

mod common;
use common::limits;
use printers::hub::{Config, Hub};
use printers::standin::cable::Plug;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

struct Desk {
    plug: Plug,
    hub: Hub,
    log: Arc<Mutex<Vec<(String, Value)>>>,
    folder: PathBuf,
}

impl Desk {
    fn new(speed: u32) -> Self {
        let plug = Plug::new(speed).unwrap();
        let folder =
            std::env::temp_dir().join(format!("cable-test-{}-{:?}", std::process::id(), thread::current().id()).replace(['(', ')'], ""));
        std::fs::create_dir_all(&folder).unwrap();
        let log: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
        let heard = log.clone();
        let config = Config { limits: limits(), folder: Some(folder.join("prints")), ..Config::default() };
        let hub = Hub::new(config, Box::new(move |k, d| heard.lock().unwrap().push((k.into(), d.clone()))), Box::new(|_, _| {}));
        let desk = Self { plug, hub, log, folder };
        desk.call("printers.connect", json!({"id": "ender", "family": "usb", "address": desk.plug.address}));
        desk
    }

    fn call(&self, command: &str, args: Value) -> Value {
        self.hub.call(command, &args).unwrap_or_else(|e| panic!("{command} {args}: {e}"))
    }

    fn now(&self) -> Value {
        self.call("printers.status", json!({"id": "ender"}))
    }

    fn state(&self) -> String {
        self.now()["status"]["state"].as_str().unwrap().to_owned()
    }

    fn until(&self, what: &str, seconds: u64, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(seconds);
        while !done() {
            assert!(
                Instant::now() < end,
                "waited in vain for {what}: {}\n{:?}",
                self.now(),
                self.plug.board().done.iter().rev().take(6).collect::<Vec<_>>()
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn online(speed: u32) -> Self {
        let desk = Self::new(speed);
        desk.until("the connection", 40, || desk.now()["state"] == "online");
        desk
    }

    fn file(&self, lines: usize) -> (String, Vec<String>) {
        let mut text = String::from(
            "; printer_model = Ender-3\n; total layers count = 10\n; estimated printing time (normal mode) = 10m 0s\nG28\nM104 S200\nM109 S200\nG90\nM83\n",
        );
        for i in 0..lines {
            if i % (lines / 10) == 0 {
                text += &format!(";LAYER_CHANGE\nM73 P{} R{}\n", i * 100 / lines, 10 - i * 10 / lines);
            }
            text += &format!("G1 X{}.5 Y{} E0.02\n", i % 180, i % 170);
        }
        let path = self.folder.join("cube.gcode");
        std::fs::write(&path, &text).unwrap();
        (path.to_string_lossy().into_owned(), text.lines().filter(|l| l.starts_with("G1 X")).map(str::to_owned).collect())
    }

    fn print(&self, file: &str) -> Value {
        let job = self.call("printers.send", json!({"id": "ender", "file": file, "start": true}));
        self.until("the start", 10, || {
            self.event("printer_send", |v| v["job"] == job["job"] && ["done", "error"].contains(&v["state"].as_str().unwrap())).is_some()
        });
        self.event("printer_send", |v| v["job"] == job["job"] && ["done", "error"].contains(&v["state"].as_str().unwrap())).unwrap()
    }

    fn event(&self, kind: &str, fits: impl Fn(&Value) -> bool) -> Option<Value> {
        self.log.lock().unwrap().iter().rev().find(|(k, v)| k == kind && fits(v)).map(|(_, v)| v.clone())
    }

    fn moves(&self) -> Vec<String> {
        self.plug.board().done.iter().filter(|l| l.starts_with("G1 X")).cloned().collect()
    }

    fn act(&self, args: Value) -> Value {
        let mut all = json!({"id": "ender"});
        all.as_object_mut().unwrap().extend(args.as_object().unwrap().clone());
        let job = self.call("printers.act", all);
        self.until("the answer", 10, || self.event("printer_reply", |v| v["job"] == job["job"]).is_some());
        self.event("printer_reply", |v| v["job"] == job["job"]).unwrap()
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// The connection is open for a while, the screen looks at it, and nobody has pressed anything: only questions went out.
#[test]
fn connecting_only_asks() {
    // (at another speed the board hears only rubbish until the right one is found)
    let fast = Desk::online(250_000);
    let desk = Desk::online(115_200);
    desk.until("temperatures", 5, || desk.now()["status"]["bed"]["now"].is_number());
    let end = Instant::now() + Duration::from_secs(12);
    while Instant::now() < end {
        assert_eq!(desk.state(), "idle");
        thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(desk.act(json!({"action": "refresh"}))["ok"], true);
    thread::sleep(Duration::from_secs(1));
    let board = desk.plug.board();
    assert!(board.only_asked() && board.done.len() > 4, "{}", String::from_utf8_lossy(&board.all));
    drop(board);
    let other = fast.plug.board().done.clone();
    assert!(other.len() > 4 && other.iter().all(|l| l == "M105" || l == "M115"), "{other:?}");
    // the first press
    assert_eq!(desk.act(json!({"action": "nozzle", "degrees": 40}))["ok"], true);
    desk.until("the heater", 5, || desk.plug.board().nozzle.1 == 40.0);
}

#[test]
fn from_the_cable_to_the_end_of_the_print() {
    let desk = Desk::online(115_200);
    let now = desk.now();
    assert_eq!(
        (&now["info"]["model"], &now["info"]["firmware"], &now["address"]),
        (&json!("Ender-3"), &json!("Marlin 2.1.2.5"), &json!(desk.plug.address))
    );
    desk.until("temperatures", 5, || desk.now()["status"]["bed"]["now"].is_number());
    assert_eq!(desk.state(), "idle");
    // somebody else may not get in
    assert_eq!(printers::cable::tty::Tty::open(&desk.plug.address).err().map(|e| e.kind.name()), Some("busy"));
    // by hand
    assert_eq!(desk.act(json!({"action": "nozzle", "degrees": 60}))["ok"], true);
    assert_eq!(desk.act(json!({"action": "home", "axes": "XY"}))["ok"], true);
    assert_eq!(desk.act(json!({"action": "move", "axis": "z", "mm": 10}))["ok"], true);
    desk.until("the moves", 5, || desk.plug.board().done.iter().any(|l| l == "G1 Z10.00 F600"));
    let done = desk.plug.board().done.clone();
    assert!(done.contains(&"M104 S60".to_owned()) && done.contains(&"G28 X Y".to_owned()));
    // only to send it makes no sense
    let (file, lines) = desk.file(1500);
    let only = desk.call("printers.send", json!({"id": "ender", "file": file, "start": false}));
    desk.until("the refusal", 5, || desk.event("printer_send", |v| v["job"] == only["job"] && v["state"] == "error").is_some());

    desk.plug.board().slow = 400;
    let sent = desk.print(&file);
    assert_eq!((&sent["state"], &sent["started"], &sent["file"]), (&json!("done"), &json!(true), &json!("cube.gcode")));
    desk.until("printing", 10, || desk.state() == "printing");
    desk.until("half of it", 30, || desk.now()["status"]["job"]["percent"].as_f64().unwrap() > 40.0);
    let job = desk.now()["status"]["job"].clone();
    assert_eq!((&job["file"], &job["layers"]), (&json!("cube.gcode"), &json!(10)));
    assert!(job["layer"].as_u64().unwrap() >= 4 && job["left"].as_u64().unwrap() <= 420, "{job}");
    // the app goes to the back and comes to the front, the network changes: that is nothing to this one
    desk.call("printers.sleep", json!({}));
    desk.call("printers.wake", json!({}));
    assert_eq!(desk.act(json!({"action": "move", "axis": "x", "mm": 1}))["ok"], false, "not while it prints");
    assert_eq!(desk.act(json!({"action": "pause"}))["ok"], true);
    desk.until("the pause", 10, || desk.state() == "paused");
    let count = desk.moves().len();
    thread::sleep(Duration::from_millis(300));
    assert_eq!(desk.moves().len(), count);
    assert_eq!(desk.act(json!({"action": "resume"}))["ok"], true);
    desk.until("the end", 60, || desk.state() == "finished");
    assert_eq!(desk.moves(), lines);
    let print = desk.event("print", |v| v["state"] == "good").expect("written down");
    assert_eq!((&print["file"], print["facts"]["model"].as_str()), (&json!("cube.gcode"), Some("Ender-3")));
    desk.until("the copy is gone", 5, || std::fs::read_dir(desk.folder.join("prints/usb")).unwrap().count() == 0);
}

#[test]
fn another_speed_and_a_bad_cable() {
    let desk = Desk::online(250_000);
    {
        let mut wire = desk.plug.wire();
        (wire.0.lost, wire.0.broken, wire.0.gap, wire.0.seed) = (4, 4, 100, 7);
        (wire.1.lost, wire.1.broken, wire.1.gap, wire.1.seed) = (4, 4, 100, 9);
    }
    let (file, lines) = desk.file(400);
    desk.print(&file);
    desk.until("the end", 120, || desk.state() == "finished");
    assert_eq!(desk.moves(), lines);
    assert!(desk.plug.board().again > 3, "it was a bad cable");
}

#[test]
fn stopped() {
    let desk = Desk::online(115_200);
    let (file, lines) = desk.file(5000);
    desk.print(&file);
    desk.until("some of it", 30, || desk.moves().len() > 100);
    desk.act(json!({"action": "stop"}));
    desk.until("the stop", 10, || desk.state() == "stopped");
    assert!(desk.moves().len() < lines.len());
    let board = desk.plug.board();
    assert_eq!((board.nozzle.1, board.bed.1), (0.0, 0.0));
    drop(board);
    assert_eq!(desk.event("print", |v| v["state"] != "printing").unwrap()["state"], "stopped");
}

#[test]
fn the_cable_is_pulled() {
    let mut desk = Desk::online(115_200);
    let (file, _) = desk.file(5000);
    desk.print(&file);
    desk.until("some of it", 30, || desk.moves().len() > 100);
    desk.plug.pull();
    desk.until("the word of it", 10, || desk.event("print", |v| v["state"] == "failed").is_some());
    let failed = desk.event("printer_status", |v| v["status"]["state"] == "failed").unwrap();
    let text = failed["status"]["problems"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("The connection to the printer broke while it was printing.") && text.contains("stay hot") && text.contains("power switch"), "{text}");
    // It is not opened again by itself: that restarts most boards, and by then somebody may print from the card.
    let lost = || desk.now()["state"] == "refused" && desk.now()["error"]["text"] == "The printer is not connected any more.";
    desk.until("the end of the connection", 10, lost);
    desk.call("printers.sleep", json!({}));
    desk.call("printers.wake", json!({}));
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end {
        thread::sleep(Duration::from_millis(50));
    }
    assert!(lost(), "{}", desk.now());
}

#[test]
fn nobody_answers() {
    // a terminal without a board
    let mut plug = Plug::new(115_200).unwrap();
    plug.board().halted = true;
    plug.board().out.clear();
    let hub = Hub::new(Config { limits: limits(), ..Config::default() }, Box::new(|_, _| {}), Box::new(|_, _| {}));
    hub.call("printers.connect", &json!({"id": "x", "family": "usb", "address": "/dev/ttyUSB99"})).unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    while hub.call("printers.status", &json!({"id": "x"})).unwrap()["state"] != "refused" {
        assert!(Instant::now() < end);
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(hub.call("printers.status", &json!({"id": "x"})).unwrap()["error"]["text"], "The printer is not plugged in.");
    assert!(hub.call("printers.ports", &json!({})).unwrap().is_array());
    assert_eq!(hub.call("printers.connect", &json!({"id": "y", "family": "usb", "address": ""})).unwrap_err().kind.name(), "argument");
    plug.pull();
}
