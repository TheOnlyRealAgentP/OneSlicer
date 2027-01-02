//! kernel: two devices of one person, or of two, at the same printer.
#![cfg(feature = "standins")]

mod common;
use common::{Stage, limits};
use printers::hub::{Config, Hub};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Other {
    hub: Hub,
    id: &'static str,
    log: Arc<Mutex<Vec<(String, Value)>>>,
}
impl Other {
    fn new(stage: &Stage) -> Self {
        let log: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
        let heard = log.clone();
        let config = Config { client: Some("Test/1.0".into()), limits: limits(), ..Config::default() };
        let hub = Hub::new(config, Box::new(move |k, d| heard.lock().unwrap().push((k.to_owned(), d.clone()))), Box::new(|_, _| ()));
        hub.call("printers.connect", &stage.printer.connect).unwrap();
        let me = Self { hub, id: stage.id(), log };
        me.until("online", || me.now()["state"] == "online");
        me
    }
    fn now(&self) -> Value {
        self.hub.call("printers.status", &json!({"id": self.id})).unwrap()
    }
    fn until(&self, what: &str, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(Instant::now() < end, "the other device waited in vain for {what}: {}", self.now());
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn act(&self, action: &str, mut more: Value) -> Value {
        more["id"] = json!(self.id);
        more["action"] = json!(action);
        let job = self.hub.call("printers.act", &more).unwrap();
        let find = || self.log.lock().unwrap().iter().find(|(k, v)| k == "printer_reply" && v["job"] == job["job"]).map(|(_, v)| v.clone());
        self.until("an answer", || find().is_some());
        find().unwrap()
    }
}
fn nozzle(now: &Value) -> Value {
    now["status"]["nozzles"][0]["target"].clone()
}

#[test]
fn a_both_see_the_heat_and_who_watches_it() {
    let stage = Stage::online("moonraker");
    let other = Other::new(&stage);
    assert_eq!(stage.act("nozzle", json!({"degrees": 200}))["ok"], true);
    other.until("the heat of the first", || nozzle(&other.now()) == 200.0);
    let page = |hub: &Hub| hub.call("printers.desk", &json!({"id": stage.id(), "mode": "intermediate"})).unwrap();
    for (who, hub) in [("who heated", &stage.hub), ("the other", &other.hub)] {
        let p = page(hub);
        let heat = p["groups"].as_array().unwrap().iter().find(|g| g["id"] == "heat").unwrap().clone();
        println!("{who}: cool {} | {} | {}", p["cool"], heat["line"], heat["note"]);
    }
    stage.until("its own heat", 5, || nozzle(&stage.now()) == 200.0);
    // the other one wants it off: that heat is not from there, so it is asked first
    let words = || other.log.lock().unwrap().iter().filter(|(k, _)| k == "printer_heat").map(|(_, v)| v.clone()).collect::<Vec<_>>();
    other.hub.call("printers.cool", &json!({"id": stage.id()})).unwrap();
    other.until("the question", || words().iter().any(|w| w["error"]["extra"]["ask"] == "nothing_prints"));
    assert_eq!(stage.printer.machine().nozzle.1, 200.0);
    other.hub.call("printers.cool", &json!({"id": stage.id(), "nothing_prints": true})).unwrap();
    stage.until("off", 5, || nozzle(&stage.now()) == 0.0);
}

/// Both touch "Closer" at the same moment, one millimeter above the plate.
#[test]
fn b_two_steps_at_once_never_meet_the_plate() {
    let stage = Stage::online("moonraker");
    let other = Other::new(&stage);
    stage.act("home", json!({}));
    assert_eq!(stage.act("move", json!({"axis": "Z", "mm": -9}))["ok"], true);
    other.until("its height", || other.now()["status"]["axes"]["at"][2] == 1.0);
    std::thread::sleep(Duration::from_millis(300));
    stage.printer.machine().behind = 200;
    let (one, two) = std::thread::scope(|s| {
        let a = s.spawn(|| stage.act("move", json!({"axis": "Z", "mm": -1})));
        let b = s.spawn(|| other.act("move", json!({"axis": "Z", "mm": -1})));
        (a.join().unwrap(), b.join().unwrap())
    });
    stage.printer.machine().behind = 0;
    let at = stage.printer.machine().hands.at[2];
    assert!(at > -0.01, "the nozzle is {at} mm in the plate; {} {}", one["ok"], two["ok"]);
}

/// The first one heated long ago and went away; the second one heats anew and works with it.
#[test]
fn c_the_clock_of_the_first_and_the_work_of_the_second() {
    let stage = Stage::online("moonraker");
    let other = Other::new(&stage);
    stage.call("printers.heat_off", json!({"minutes": 0.1}));
    stage.act("nozzle", json!({"degrees": 200}));
    let end = Instant::now() + Duration::from_secs(14);
    while Instant::now() < end {
        // the heat of the first is not from here, so the second is asked and has looked
        assert_eq!(other.act("nozzle", json!({"degrees": 210, "nothing_prints": true}))["ok"], true);
        std::thread::sleep(Duration::from_millis(900));
        let now = stage.printer.machine().nozzle.1;
        assert_eq!(now, 210.0, "switched off under the hands of the second one");
    }
}
