//! Prints that wait, start one after the other or at a set time, and the journal that remembers every one of them.

#![cfg(feature = "standins")]

mod common;
use common::limits;
use printers::hub::{Config, Hub};
use printers::parts::test_project;
use printers::standin::{Doing, Standin};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CODE: &str = "; printer_model = Creality K2 Plus\nG28\n; filament_type = PLA;PETG\n; filament used [g] = 6.32, 1\n; estimated printing time (normal mode) = 16m 9s\n";

struct House {
    printers: Vec<Standin>,
    hub: Hub,
    log: Arc<Mutex<Vec<(String, Value)>>>,
    folder: PathBuf,
}

fn hub(folder: &std::path::Path, log: &Arc<Mutex<Vec<(String, Value)>>>) -> Hub {
    let heard = log.clone();
    let config = Config { limits: limits(), folder: Some(folder.join("prints")), ..Config::default() };
    Hub::new(config, Box::new(move |k, d| heard.lock().unwrap().push((k.into(), d.clone()))), Box::new(|_, _| {}))
}

impl House {
    fn new(names: &[&str]) -> Self {
        let printers: Vec<_> = names.iter().map(|n| Standin::start(n, 0).unwrap()).collect();
        let folder =
            std::env::temp_dir().join(format!("queue-test-{}-{:?}", std::process::id(), thread::current().id()).replace(['(', ')'], ""));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("hook.gcode"), CODE).unwrap();
        std::fs::write(folder.join("lid.gcode.3mf"), test_project(&[(1, "Lid"), (2, "Lid")], true)).unwrap();
        let log = Arc::default();
        let house = Self { hub: hub(&folder, &log), printers, log, folder };
        house.connect();
        house
    }

    fn connect(&self) {
        for p in &self.printers {
            self.call("printers.connect", p.connect.clone());
            self.until("the connection", || self.now(p.name)["state"] == "online");
        }
    }

    fn call(&self, command: &str, args: Value) -> Value {
        self.hub.call(command, &args).unwrap_or_else(|e| panic!("{command} {args}: {e}"))
    }

    fn refuse(&self, command: &str, args: Value) -> String {
        self.hub.call(command, &args).unwrap_err().kind.name().to_owned()
    }

    fn now(&self, id: &str) -> Value {
        self.call("printers.status", json!({"id": id}))
    }

    fn until(&self, what: &str, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(Instant::now() < end, "waited in vain for {what}; queue {}", self.queue());
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn queue(&self) -> Value {
        self.call("printers.queue", json!({}))
    }

    fn waiting(&self) -> Vec<Value> {
        self.queue()["waiting"].as_array().unwrap().clone()
    }

    fn add(&self, file: &str, name: &str, printers: &[&str]) -> Vec<String> {
        let args = json!({"file": self.folder.join(file), "name": name, "printers": printers, "about": {"project": "/a.3mf"}});
        self.call("printers.queue_add", args).as_array().unwrap().iter().map(|id| id.as_str().unwrap().to_owned()).collect()
    }

    fn end(&self, job: &Value) -> Value {
        let find = || {
            let log = self.log.lock().unwrap();
            log.iter()
                .find(|(k, v)| {
                    k == "printer_send" && v["job"] == job["job"] && matches!(v["state"].as_str(), Some("done" | "error" | "canceled"))
                })
                .map(|(_, v)| v.clone())
        };
        self.until("the end of sending", || find().is_some());
        find().unwrap()
    }

    fn doing(&self, i: usize) -> Doing {
        self.printers[i].machine().doing
    }

    fn news(&self) -> Vec<Value> {
        self.call("printers.journal", json!({})).as_array().unwrap().clone()
    }
}

impl Drop for House {
    fn drop(&mut self) {
        self.hub.close();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn seconds() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64
}

#[test]
fn one_after_the_other() {
    let house = House::new(&["creality-k2"]);
    house.printers[0].machine().print_time = Duration::from_millis(1200);
    let one = house.add("hook.gcode", "Hook.gcode", &["creality-k2"])[0].clone();
    let two = house.add("hook.gcode", "Second.gcode", &[])[0].clone();
    assert_eq!(house.queue()["next"]["creality-k2"], json!(one));
    assert_eq!(house.waiting()[0]["facts"]["seconds"], 969);
    // nothing starts without the word that the plate is empty
    assert_eq!(house.refuse("printers.queue_start", json!({"id": one})), "argument");
    assert_eq!(house.refuse("printers.queue_start", json!({"id": two, "empty": true})), "argument", "which printer?");
    thread::sleep(Duration::from_millis(300));
    assert_eq!((house.doing(0), house.printers[0].machine().files.len()), (Doing::Idle, 0));
    let options = json!({"filaments": [{"material": "PLA", "slot": "1-0"}, {"material": "PETG", "slot": "1-1"}]});
    let job = house.call("printers.queue_start", json!({"id": one, "empty": true, "options": options}));
    let end = house.end(&job);
    assert_eq!((&end["state"], &end["started"], &end["queue"]), (&json!("done"), &json!(true), &json!(one)), "{end}");
    assert_eq!(house.waiting().len(), 1);
    // the printer is busy: the next one waits on, with the reason
    house.until("the print", || house.doing(0) == Doing::Printing);
    let job = house.call("printers.queue_start", json!({"id": two, "printer": "creality-k2", "empty": true}));
    assert_eq!(house.end(&job)["error"]["kind"], "busy");
    assert_eq!((house.waiting()[0]["trouble"]["kind"].clone(), house.waiting()[0]["job"].clone()), (json!("busy"), Value::Null));
    house.until("the end", || house.doing(0) == Doing::Finished);
    house.until("the report", || house.now("creality-k2")["status"]["state"] == "finished");
    assert_eq!(house.printers[0].machine().files.len(), 1, "nothing started by itself");
    let job = house.call("printers.queue_start", json!({"id": two, "printer": "creality-k2", "empty": true}));
    assert_eq!(house.end(&job)["started"], true);
    assert!(house.waiting().is_empty());
    assert_eq!(std::fs::read_dir(house.folder.join("prints/queue")).unwrap().count(), 1, "only the list is left");
    // both are in the journal, once each
    house.until("the first one's end", || house.news().iter().any(|p| p["state"] == "good"));
    let news = house.news();
    assert_eq!(news.len(), 2, "{news:?}");
    let first = news.iter().find(|p| p["name"] == "Hook.gcode").unwrap();
    assert_eq!((&first["how"], &first["mark"], &first["about"]["project"]), (&json!("queue"), &end["mark"], &json!("/a.3mf")));
    assert_eq!(
        (&first["facts"]["filaments"][1]["grams"], &first["model"], &first["printer"]),
        (&json!(1.0), &json!("K2 Plus"), &json!("creality-k2"))
    );
}

#[test]
fn to_all_of_these_each_with_its_own_word() {
    let house = House::new(&["creality-k2", "moonraker", "bambu-p2s"]);
    house.printers.iter().for_each(|p| p.machine().print_time = Duration::from_secs(60));
    let both = house.add("hook.gcode", "Hook.gcode", &["creality-k2", "moonraker"]);
    let lid = house.add("lid.gcode.3mf", "Lid.gcode.3mf", &[])[0].clone();
    let next = house.queue()["next"].clone();
    assert_eq!(next, json!({"creality-k2": both[0], "moonraker": both[1], "bambu-p2s": lid}), "each its own sort of file");
    assert_eq!(house.refuse("printers.queue_start", json!({"id": lid, "printer": "moonraker", "empty": true})), "argument");
    let jobs: Vec<Value> = both.iter().map(|id| house.call("printers.queue_start", json!({"id": id, "empty": true}))).collect();
    assert!(jobs.iter().all(|j| house.end(j)["started"] == true));
    house.until("two prints", || house.doing(0) == Doing::Printing && house.doing(1) == Doing::Printing);
    assert_eq!((house.doing(2), house.waiting().len()), (Doing::Idle, 1));
    // a printer that is taken away leaves its prints to the others
    let left = house.add("hook.gcode", "Again.gcode", &["creality-k2"])[0].clone();
    house.call("printers.disconnect", json!({"id": "creality-k2"}));
    house.call("printers.forget", json!({"id": "creality-k2"}));
    assert_eq!(house.queue()["next"]["moonraker"], json!(left));
}

#[test]
fn at_a_set_time_or_not_at_all() {
    let house = House::new(&["creality-k2", "moonraker"]);
    house.printers.iter().for_each(|p| p.machine().print_time = Duration::from_millis(500));
    let [one, two] =
        [("Night.gcode", "creality-k2"), ("Other.gcode", "moonraker")].map(|(n, p)| house.add("hook.gcode", n, &[p])[0].clone());
    let soon = || seconds() + 3;
    assert_eq!(house.refuse("printers.queue_time", json!({"id": one, "at": soon(), "empty": true})), "unsupported", "off from the start");
    house.call("printers.queue_times", json!({"on": true}));
    assert_eq!(house.refuse("printers.queue_time", json!({"id": one, "at": soon()})), "argument", "nobody said that the plate is empty");
    house.call("printers.queue_time", json!({"id": one, "at": soon(), "empty": true}));
    house.call("printers.queue_time", json!({"id": two, "at": soon(), "empty": true}));
    assert_eq!((house.doing(0), house.doing(1)), (Doing::Idle, Doing::Idle));
    // somebody prints on the second one at its screen meanwhile
    {
        let mut machine = house.printers[1].machine();
        machine.files.insert("mine.gcode".into(), b"G28\n".to_vec());
        assert!(machine.start("mine.gcode"));
    }
    house.until("the start by itself", || house.doing(0).has_job() || house.doing(0) == Doing::Finished);
    house.until("one left", || house.waiting().len() == 1);
    let left = house.waiting()[0].clone();
    assert_eq!((&left["id"], &left["at"]), (&json!(two), &Value::Null));
    assert!(left["trouble"]["text"].as_str().unwrap().contains("something else was printed"), "{left}");
    thread::sleep(Duration::from_secs(4));
    assert_eq!(house.printers[1].machine().file, "mine.gcode", "it never started");
    let news = house.news();
    assert_eq!((news.len(), news[0]["how"].as_str(), news[0]["name"].as_str()), (1, Some("queue"), Some("Night.gcode")));
}

#[test]
fn written_down_also_when_the_program_ends_in_between() {
    let mut house = House::new(&["moonraker"]);
    house.printers[0].machine().print_time = Duration::from_secs(3);
    let job = house.call(
        "printers.send",
        json!({"id": "moonraker", "file": house.folder.join("hook.gcode"), "name": "Hook.gcode", "start": true, "how": "station"}),
    );
    let end = house.end(&job);
    house.until("the print", || house.news().first().is_some_and(|p| p["part"].as_f64().is_some_and(|p| p > 0.05)));
    let mark = end["mark"].as_str().unwrap().to_owned();
    let first = house.log.lock().unwrap().iter().find(|(k, _)| k == "print").unwrap().1.clone();
    assert_eq!(
        (first["mark"].as_str(), first["how"].as_str(), first["state"].as_str()),
        (Some(mark.as_str()), Some("station"), Some("printing"))
    );
    house.call("printers.journal_told", json!({"mark": mark, "change": first["change"]}));
    assert!(house.news().is_empty());
    // the program is ended; the print goes on and is done when it comes back
    house.hub.close();
    house.until_done();
    house.hub = hub(&house.folder, &house.log);
    house.connect();
    // a fresh start may still be the print before; after a while it is certain
    house.until("the end", || house.news().first().is_some_and(|p| p["state"] == "good"));
    let last = house.news()[0].clone();
    assert_eq!(last["mark"], json!(mark));
    house.call("printers.journal_told", json!({"mark": mark, "change": last["change"]}));
    let text = std::fs::read_to_string(house.folder.join("prints/journal.json")).unwrap();
    assert_eq!(text, r#"{"version":1,"prints":[]}"#.replace(r#""version":1,"prints":[]"#, r#""prints":[],"version":1"#));
    // only sending a file is no print, and a print that is refused is none either
    house.call("printers.send", json!({"id": "moonraker", "file": house.folder.join("hook.gcode"), "start": false}));
    house.printers[0].faults(|f| f.refuse_start = true);
    thread::sleep(Duration::from_millis(500));
    let job =
        house.call("printers.send", json!({"id": "moonraker", "file": house.folder.join("hook.gcode"), "name": "No.gcode", "start": true}));
    assert_ne!(house.end(&job)["started"], true);
    assert!(house.news().is_empty());
}

impl House {
    fn until_done(&self) {
        let end = Instant::now() + Duration::from_secs(20);
        while self.doing(0) != Doing::Finished {
            assert!(Instant::now() < end);
            thread::sleep(Duration::from_millis(20));
        }
    }
}
