//! Spools of a Spoolman: reading them, reporting what was used, and never reporting anything twice.
//!
//! Everything runs against the stand-in. With `SPOOLMAN_REAL=http://127.0.0.1:7912` the same tests run against a real one that
//! was started for them and is empty (they put spools into it); what only a stand-in can do (losing answers) is left out then.

#![cfg(feature = "standins")]

mod common;
use common::limits;
use printers::hub::{Config, Hub};
use printers::net::Net;
use printers::net::http::{Http, Login};
use printers::net::stop::Stop;
use printers::net::tls::Trust;
use printers::net::url::Place;
use printers::spoolman::{Owed, Round, Say};
use printers::standin::Standin;
use printers::standin::spoolman::Spoolman;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

type Log = Arc<Mutex<Vec<(String, Value)>>>;

struct Home {
    standin: Option<Spoolman>,
    address: String,
    hub: Hub,
    log: Log,
    folder: PathBuf,
    filament: i64,
}

fn hub(folder: &Path, log: &Log) -> Hub {
    let heard = log.clone();
    let config = Config { limits: limits(), folder: Some(folder.to_owned()), ..Config::default() };
    Hub::new(config, Box::new(move |k, d| heard.lock().unwrap().push((k.into(), d.clone()))), Box::new(|_, _| {}))
}

fn real() -> Option<String> {
    std::env::var("SPOOLMAN_REAL").ok()
}

impl Home {
    fn new() -> Self {
        match real() {
            Some(address) => Self::at(None, address),
            None => Self::standin(),
        }
    }

    fn standin() -> Self {
        let standin = Spoolman::start(0).unwrap();
        let address = standin.address.clone();
        Self::at(Some(standin), address)
    }

    fn at(standin: Option<Spoolman>, address: String) -> Self {
        let folder =
            std::env::temp_dir().join(format!("spoolman-test-{}-{:?}", std::process::id(), thread::current().id()).replace(['(', ')'], ""));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let log = Log::default();
        let mut home = Self { standin, address, hub: hub(&folder, &log), log, folder, filament: 0 };
        let filament = json!({"name": "Galaxy", "material": "PLA", "density": 1.24, "diameter": 1.75, "weight": 1000, "spool_weight": 200, "color_hex": "D32F2F"});
        home.filament = home.raw("POST", "/filament", filament)["id"].as_i64().unwrap();
        home
    }

    /// The app is closed and opened again.
    fn again(&mut self) {
        self.log.lock().unwrap().clear();
        self.hub = hub(&self.folder, &self.log);
    }

    fn ask(&self, method: &'static str, path: &str, body: Value) -> (u16, Value) {
        let net = Net { limits: limits(), ..Net::new("test", Trust::in_memory(), Stop::new()) };
        let http = Http::new(net, Place::parse(&self.address).unwrap(), Login::None);
        let mut request = http.request(method, &format!("/api/v1{path}"));
        if !body.is_null() {
            request = request.json(&body);
        }
        let reply = request.send().unwrap();
        (reply.status, reply.json().unwrap_or_default())
    }

    fn raw(&self, method: &'static str, path: &str, body: Value) -> Value {
        let (status, value) = self.ask(method, path, body);
        assert!(status < 300, "{method} {path}: {status} {value}");
        value
    }

    fn spool(&self, more: Value) -> i64 {
        let mut body = json!({"filament_id": self.filament});
        body.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.raw("POST", "/spool", body)["id"].as_i64().unwrap()
    }

    /// New, left, used.
    fn weights(&self, id: i64) -> [Option<f64>; 3] {
        let spool = self.raw("GET", &format!("/spool/{id}"), Value::Null);
        ["initial_weight", "remaining_weight", "used_weight"].map(|k| spool[k].as_f64().map(|n| (n * 100.0).round() / 100.0))
    }

    fn call(&self, command: &str, args: Value) -> Value {
        self.hub.call(command, &args).unwrap_or_else(|e| panic!("{command} {args}: {e}"))
    }

    /// Everything a job says until it is over.
    fn wait(&self, job: &Value) -> Vec<Value> {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let said: Vec<Value> = self
                .log
                .lock()
                .unwrap()
                .iter()
                .filter(|(k, v)| k == "spoolman" && v["job"] == job["job"])
                .map(|(_, v)| v.clone())
                .collect();
            if said.last().is_some_and(|v| ["set", "done", "error"].iter().any(|s| v["state"] == *s)) {
                return said;
            }
            assert!(Instant::now() < end, "waited in vain: {said:?}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn set(&self, args: Value) -> Value {
        self.wait(&self.call("printers.spoolman_set", args)).pop().unwrap()
    }

    fn sync(&self, owed: Value) -> Vec<Value> {
        self.wait(&self.call("printers.spoolman_sync", json!({"owed": owed})))
    }

    fn hear(&self, said: &[Value]) {
        for told in said.iter().filter(|s| s["state"] == "told") {
            self.call("printers.spoolman_heard", json!({"spool": told["spool"], "grams": told["grams"]}));
        }
    }

    /// Reports for one spool and confirms it like the app does; what was told in all.
    fn report(&self, id: i64, grams: f64, set: bool) -> f64 {
        let mut one = json!({"spool": format!("s{id}"), "spoolman": id, "grams": grams});
        if set {
            one["set"] = json!(true);
        }
        let said = self.sync(json!([one]));
        assert_eq!(said.last().unwrap()["state"], "done", "{said:?}");
        self.hear(&said);
        said.iter().filter(|s| s["state"] == "told").map(|s| s["grams"].as_f64().unwrap()).sum()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn some(new: f64, left: f64, used: f64) -> [Option<f64>; 3] {
    [Some(new), Some(left), Some(used)]
}

/// The stand-in is only worth something if it counts like the real one.
#[test]
fn it_counts_like_this() {
    let home = Home::new();
    let used = |id: i64, grams: f64| home.raw("PUT", &format!("/spool/{id}/use"), json!({"use_weight": grams}));
    let id = home.spool(json!({}));
    used(id, 100.0);
    assert_eq!(home.weights(id), some(1000.0, 900.0, 100.0));
    used(id, -30.0);
    assert_eq!(home.weights(id), some(1000.0, 930.0, 70.0));
    // more comes back than was taken: the rest is dropped without a word
    used(id, -100.0);
    assert_eq!(home.weights(id), some(1000.0, 1000.0, 0.0));
    used(id, 1200.0);
    assert_eq!(home.weights(id), some(1000.0, 0.0, 1200.0));
    used(id, -200.0);
    assert_eq!(home.weights(id), some(1000.0, 0.0, 1000.0));
    home.raw("PATCH", &format!("/spool/{id}"), json!({"remaining_weight": 1100}));
    assert_eq!(home.weights(id), some(1000.0, 1000.0, 0.0));
    home.raw("PUT", &format!("/spool/{id}/measure"), json!({"weight": 1300}));
    assert_eq!(home.weights(id), some(1100.0, 1100.0, 0.0));
    home.raw("PUT", &format!("/spool/{id}/measure"), json!({"weight": 700}));
    assert_eq!(home.weights(id), some(1100.0, 500.0, 600.0));
    home.raw("PATCH", &format!("/spool/{id}"), json!({"initial_weight": 1500}));
    assert_eq!(home.weights(id), some(1500.0, 900.0, 600.0));
    home.raw("PUT", &format!("/spool/{id}/use"), json!({"use_length": 1000}));
    assert_eq!(home.weights(id), some(1500.0, 897.02, 602.98));
    let begun = home.spool(json!({"initial_weight": 750, "remaining_weight": 400}));
    assert_eq!(home.weights(begun), some(750.0, 400.0, 350.0));
    for (method, path, body, status, words) in [
        ("GET", "/spool/9999", Value::Null, 404, "No spool with ID 9999 found."),
        ("PUT", "/spool/9999/use", json!({"use_weight": 1}), 404, "No spool with ID 9999 found."),
        ("PUT", &format!("/spool/{id}/use"), json!({}), 400, "Either use_weight or use_length must be specified."),
        (
            "PATCH",
            &format!("/spool/{id}"),
            json!({"used_weight": 1, "remaining_weight": 1}),
            400,
            "Only specify either remaining_weight or used_weight.",
        ),
    ] {
        assert_eq!(home.ask(method, path, body), (status, json!({"message": words})), "{method} {path}");
    }
    home.raw("PATCH", &format!("/spool/{begun}"), json!({"archived": true}));
    let listed = |query: &str| home.raw("GET", &format!("/spool{query}"), Value::Null).as_array().unwrap().iter().any(|s| s["id"] == begun);
    assert!(!listed("") && listed("?allow_archived=true&sort=id:asc&limit=200&offset=0"));
}

#[test]
fn where_it_is() {
    let home = Home::new();
    assert_eq!(home.call("printers.spoolman", json!({})), json!({"address": null, "printer": null, "version": ""}));
    assert_eq!(home.hub.call("printers.spoolman_sync", &json!({"owed": []})).unwrap_err().kind.name(), "not_found");
    // nothing answers there, and then it is not kept
    let away = home.set(json!({"address": "127.0.0.1:9"}));
    assert_eq!((&away["state"], &away["error"]["kind"]), (&json!("error"), &json!("unreachable")));
    assert_eq!(home.call("printers.spoolman", json!({}))["address"], Value::Null);
    // an address outside is not even tried
    let outside = home.set(json!({"address": "http://192.0.2.7:7912"}));
    assert_eq!(outside["error"]["text"], "This address is not in your own network.");
    let printer = Standin::start("moonraker", 0).unwrap();
    let port = printer.connect["ports"]["moonraker"].clone();
    let other = home.set(json!({"address": format!("127.0.0.1:{port}")}));
    assert_eq!(other["error"]["text"], "Something else than Spoolman answers at this address.");
    // as copied from the browser
    let set = home.set(json!({"address": format!("{}/spool/show/1", home.address)}));
    assert_eq!((&set["state"], &set["address"], &set["version"]), (&json!("set"), &json!(home.address), &json!("0.27.1")));
    let kept = std::fs::read_to_string(home.folder.join("spoolman.json")).unwrap();
    assert!(kept.contains(&home.address));
    home.call("printers.spoolman_set", json!({}));
    assert_eq!(home.call("printers.spoolman", json!({}))["address"], Value::Null);
}

#[test]
fn reports_and_reads() {
    let home = Home::new();
    home.set(json!({"address": home.address}));
    let (a, b) = (home.spool(json!({"price": 20.5, "lot_nr": "L7"})), home.spool(json!({})));
    home.raw("PATCH", &format!("/spool/{b}"), json!({"archived": true}));
    let said = home.sync(json!([{"spool": "x", "spoolman": a, "grams": 12.345}, {"spool": "y", "spoolman": b, "grams": 5}, {"spool": "z", "spoolman": 99_999, "grams": 3.0}, {"spool": "", "spoolman": 1, "grams": 3}, {"spool": "q", "grams": "x"}]));
    let brief: Vec<_> =
        said.iter().map(|s| (s["state"].as_str().unwrap(), s["spool"].as_str().unwrap_or_default(), s["grams"].as_f64())).collect();
    assert_eq!(brief, [("told", "x", Some(12.345)), ("told", "y", Some(5.0)), ("gone", "z", Some(3.0)), ("done", "", None)]);
    home.hear(&said);
    assert_eq!(home.weights(a), some(1000.0, 987.65, 12.35));
    let done = said.last().unwrap();
    assert_eq!((&done["currency"], &done["version"]), (&json!("EUR"), &json!("0.27.1")));
    let list = done["spools"].as_array().unwrap();
    let find = |id: i64| list.iter().find(|s| s["id"] == id).unwrap();
    // the list is from after the report, and those that were put away are in it
    assert_eq!((find(a)["used_weight"].as_f64(), &find(a)["lot_nr"], find(a)["price"].as_f64()), (Some(12.35), &json!("L7"), Some(20.5)));
    assert_eq!(find(b)["archived"], true);
    // a print that failed gives a part of it back
    assert_eq!(home.report(a, -7.35, false), -7.35);
    assert_eq!(home.weights(a), some(1000.0, 995.0, 5.0));
}

#[test]
fn weighed_by_hand() {
    let home = Home::new();
    home.set(json!({"address": home.address}));
    let id = home.spool(json!({}));
    assert_eq!(home.report(id, 70.0, false), 70.0);
    // 930 were left, the scale says 1100: more than it ever had
    assert_eq!(home.report(id, -170.0, true), -170.0);
    assert_eq!(home.weights(id), some(1100.0, 1100.0, 0.0));
    // printed until nothing should be left and beyond
    assert_eq!(home.report(id, 1300.0, false), 1300.0);
    assert_eq!(home.weights(id), some(1100.0, 0.0, 1300.0));
    // the scale says that there are 200: then there are, whatever was counted
    assert_eq!(home.report(id, -200.0, true), -200.0);
    assert_eq!(home.weights(id), some(1100.0, 200.0, 900.0));
    // a print beyond the end failed because it ran out: what comes back was never there
    let id = home.spool(json!({"initial_weight": 1000, "used_weight": 900}));
    assert_eq!(home.report(id, 300.0, false), 300.0);
    assert_eq!(home.report(id, -200.0, false), -200.0);
    assert_eq!(home.weights(id), some(1000.0, 0.0, 1000.0));
}

/// Spoolman gives the number of a deleted spool to the next new one. Nobody else's print may be told to that.
#[test]
fn a_number_that_was_given_again() {
    let home = Home::new();
    home.set(json!({"address": home.address}));
    let id = home.spool(json!({}));
    let registered = home.raw("GET", &format!("/spool/{id}"), Value::Null)["registered"].clone();
    assert!(registered.is_string());
    let owed = |registered: &Value| json!([{"spool": "x", "spoolman": id, "grams": 5, "registered": registered}]);
    let said = home.sync(owed(&registered));
    assert_eq!(said[0]["state"], "told");
    home.hear(&said);
    home.raw("DELETE", &format!("/spool/{id}"), Value::Null);
    // it only knows seconds
    thread::sleep(Duration::from_millis(1100));
    assert_eq!(home.spool(json!({})), id, "a new number");
    let said = home.sync(owed(&registered));
    assert_eq!((&said[0]["state"], said[0]["grams"].as_f64()), (&json!("gone"), Some(5.0)));
    assert_eq!(home.weights(id), some(1000.0, 1000.0, 0.0));
    let list = said.last().unwrap()["spools"].as_array().unwrap();
    assert_ne!(list.iter().find(|s| s["id"] == id).unwrap()["registered"], registered);
}

/// Not everybody tells Spoolman what a full spool weighs.
#[test]
fn a_spool_without_a_weight() {
    let mut home = Home::new();
    home.set(json!({"address": home.address}));
    home.filament = home.raw("POST", "/filament", json!({"density": 1.24, "diameter": 1.75}))["id"].as_i64().unwrap();
    let id = home.spool(json!({}));
    assert_eq!(home.report(id, 50.0, false), 50.0);
    assert_eq!(home.weights(id), [None, None, Some(50.0)]);
    // there is no place for it, so nothing may stay owed for ever
    assert_eq!(home.report(id, -80.0, true), -80.0);
    assert_eq!(home.weights(id), [None, None, Some(0.0)]);
    assert_eq!(home.report(id, -80.0, true), -80.0);
    assert_eq!(home.weights(id), [None, None, Some(0.0)]);
}

#[test]
fn nothing_counts_twice() {
    let mut home = Home::standin();
    home.set(json!({"address": home.address}));
    let id = home.spool(json!({}));
    let owed = json!([{"spool": "x", "spoolman": id, "grams": 100}]);
    for (round, restart) in [false, true].into_iter().enumerate() {
        let before = 200.0 * round as f64;
        // it arrived, but the answer did not
        home.standin.as_ref().unwrap().store().lose = 1;
        let said = home.sync(owed.clone());
        assert_eq!((said.len(), &said[0]["error"]["text"]), (1, &json!("Spoolman does not answer.")));
        assert_eq!(home.weights(id)[2], Some(before + 100.0));
        if restart {
            home.again();
        }
        let said = home.sync(owed.clone());
        assert_eq!((said.len(), &said[0]["state"], said[0]["grams"].as_f64()), (2, &json!("told"), Some(100.0)));
        assert_eq!(home.weights(id)[2], Some(before + 100.0), "counted twice");
        home.hear(&said);
        // it never arrived
        home.standin.as_ref().unwrap().store().drop = 1;
        assert_eq!(home.sync(owed.clone())[0]["state"], "error");
        if restart {
            home.again();
        }
        assert_eq!(home.weights(id)[2], Some(before + 100.0));
        let said = home.sync(owed.clone());
        assert_eq!((said.len(), &said[0]["state"]), (2, &json!("told")));
        assert_eq!(home.weights(id)[2], Some(before + 200.0), "lost");
        home.hear(&said);
    }
    // the two steps of a weight that is higher than ever, with a break after the first and in the middle of the second
    let heavy = json!([{"spool": "x", "spoolman": id, "grams": -700, "set": true}]);
    home.raw("PUT", &format!("/spool/{id}/use"), json!({"use_weight": -350}));
    assert_eq!(home.weights(id), some(1000.0, 950.0, 50.0));
    home.standin.as_ref().unwrap().store().lose = 1;
    assert_eq!(home.sync(heavy.clone()).len(), 1);
    home.standin.as_ref().unwrap().store().lose = 0;
    assert_eq!(home.weights(id), some(1000.0, 1000.0, 0.0));
    let said = home.sync(heavy);
    let told: Vec<_> = said.iter().filter(|s| s["state"] == "told").map(|s| s["grams"].as_f64().unwrap()).collect();
    assert_eq!(told, [-50.0, -650.0]);
    assert_eq!(home.weights(id), some(1650.0, 1650.0, 0.0));
}

/// What was worked out before an answer was written down must not go out again.
#[test]
fn one_after_the_other() {
    let mut home = Home::standin();
    home.set(json!({"address": home.address}));
    let id = home.spool(json!({}));
    let owed = json!([{"spool": "x", "spoolman": id, "grams": 40}]);
    let said = home.sync(owed.clone());
    let busy = |args: Value| home.hub.call("printers.spoolman_sync", &args).unwrap_err().kind.name() == "busy";
    assert!(busy(json!({"owed": owed})));
    // somebody else is not kept waiting, and does not hear of it
    let page =
        home.wait(&home.call("printers.spoolman_sync", json!({"who": "page", "owed": [{"spool": "p", "spoolman": id, "grams": 1}]})));
    assert_eq!((page.len(), &page[0]["spool"], &page[0]["who"]), (2, &json!("p"), &json!("page")));
    assert!(busy(json!({"who": "page", "owed": []})));
    home.hear(&said);
    assert_eq!(home.sync(json!([])).len(), 1);
    // closed before it was written down: told again, not reported again
    assert_eq!(home.sync(owed.clone()).len(), 2);
    home.again();
    let said = home.sync(owed.clone());
    assert_eq!((said.len(), &said[0]["state"]), (2, &json!("told")));
    assert_eq!(home.weights(id)[2], Some(81.0));
    // the same without closing, for a page that was loaded again
    let page = home.wait(
        &home.call("printers.spoolman_sync", json!({"who": "page", "fresh": true, "owed": [{"spool": "p", "spoolman": id, "grams": 1}]})),
    );
    assert_eq!((page.len(), &page[0]["state"]), (2, &json!("told")));
    assert_eq!(home.weights(id)[2], Some(81.0));
}

#[test]
fn many_spools() {
    let home = Home::standin();
    home.set(json!({"address": home.address}));
    for _ in 0..450 {
        home.standin.as_ref().unwrap().store().answer("POST", "/v1/spool", &[], &json!({"filament_id": 1}));
    }
    let said = home.sync(json!([]));
    assert_eq!(said[0]["spools"].as_array().unwrap().len(), 450);
}

#[test]
fn through_a_printer() {
    let home = Home::standin();
    let printer = Standin::start("moonraker", 0).unwrap();
    printer.machine().print_time = Duration::from_millis(400);
    let connect = || {
        home.call("printers.connect", printer.connect.clone());
        let end = Instant::now() + Duration::from_secs(15);
        while home.call("printers.status", json!({"id": "moonraker"}))["state"] != "online" {
            assert!(Instant::now() < end, "no connection");
            thread::sleep(Duration::from_millis(10));
        }
    };
    let status = || home.call("printers.status", json!({"id": "moonraker"}))["status"].clone();
    connect();
    // this one knows nothing of a Spoolman
    assert_eq!(status()["spool"], Value::Null);
    let no = home.set(json!({"printer": "moonraker"}));
    assert_eq!(no["error"]["text"], "This printer does not know a Spoolman.");
    home.call("printers.disconnect", json!({"id": "moonraker"}));
    printer.machine().shelf = Some(home.standin.as_ref().unwrap().shelf.clone());
    connect();
    assert_eq!(status()["spool"], json!({"id": null, "connected": true}));
    assert!(status()["can"].as_array().unwrap().contains(&json!("spool")));
    let set = home.set(json!({"printer": "moonraker"}));
    assert_eq!((&set["state"], &set["printer"], &set["address"]), (&json!("set"), &json!("moonraker"), &Value::Null));
    let id = home.spool(json!({}));
    // more than it ever had, all through Moonraker
    let said = home.sync(json!([{"spool": "x", "spoolman": id, "grams": -100, "set": true}, {"spool": "y", "spoolman": 77, "grams": 1}]));
    let states: Vec<_> = said.iter().map(|s| s["state"].as_str().unwrap()).collect();
    assert_eq!(states, ["told", "gone", "done"]);
    home.hear(&said);
    assert_eq!(home.weights(id), some(1100.0, 1100.0, 0.0));
    home.standin.as_ref().unwrap().store().down = true;
    let away = home.sync(json!([]));
    assert_eq!((&away[0]["state"], &away[0]["error"]["text"]), (&json!("error"), &json!("Spoolman does not answer right now.")));
    home.standin.as_ref().unwrap().store().down = false;

    // the printer reports what it uses, so the app has to know from which spool, and must not report it, too
    let file = home.folder.join("cube.gcode");
    std::fs::write(&file, "G28\n; filament used [g] = 6\n").unwrap();
    let send = |options: Value| {
        let job = home.call("printers.send", json!({"id": "moonraker", "file": file, "start": true, "options": options}));
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let log = home.log.lock().unwrap().clone();
            if let Some((_, print)) = log.iter().rev().find(|(k, v)| k == "print" && v["state"] == "printing")
                && log.iter().any(|(k, v)| k == "printer_send" && v["job"] == job["job"] && v["state"] == "done")
            {
                return print["reported_by"].clone();
            }
            assert!(Instant::now() < end, "never started: {log:?}");
            thread::sleep(Duration::from_millis(10));
        }
    };
    let finished = || {
        let end = Instant::now() + Duration::from_secs(20);
        // the end of this one, not of the one before
        while !home.log.lock().unwrap().iter().any(|(k, v)| k == "print" && v["state"] == "good") {
            assert!(Instant::now() < end, "never finished");
            thread::sleep(Duration::from_millis(10));
        }
        home.log.lock().unwrap().clear();
    };
    assert_eq!(send(json!({"spool": id})), "moonraker");
    assert_eq!(printer.machine().spool, Some(id));
    finished();
    // left as it is
    assert_eq!(send(json!({})), "moonraker");
    finished();
    // from a spool Spoolman does not know: then the one before must not pay for it
    assert_eq!(send(json!({"spool": null})), Value::Null);
    assert_eq!(printer.machine().spool, None);
    finished();
    // changed at the printer or in another program
    printer.machine().spool = Some(5);
    let end = Instant::now() + Duration::from_secs(5);
    while status()["spool"]["id"] != 5 {
        assert!(Instant::now() < end, "the change was not noticed");
        thread::sleep(Duration::from_millis(10));
    }
    home.call("printers.disconnect", json!({"id": "moonraker"}));
    let gone = home.sync(json!([]));
    assert_eq!(gone[0]["error"]["text"], "The printer that leads to Spoolman is not connected.");
}

proptest::proptest! {
    /// Whatever a server says, a round ends, and what is told is never more than what was owed.
    #[test]
    fn any_answers(answers in proptest::collection::vec((proptest::sample::select(vec![200u16, 200, 200, 404, 400]), 0u8..6, -50.0..1500.0f64), 0..40), grams in -900.0..900.0f64, set in proptest::option::of(proptest::bool::ANY)) {
        let mut round = Round::new(vec![Owed { spool: "a".into(), number: 1, grams, set, registered: None }, Owed { spool: "b".into(), number: 2, grams: 4.0, set: None, registered: None }], vec![]);
        let mut left = grams;
        let mut answers = answers.into_iter().chain(std::iter::repeat((200, 0, 0.0)));
        let mut count = 0;
        while let Some(_ask) = round.next() {
            count += 1;
            assert!(count < 200, "no end");
            let (status, sort, n) = answers.next().unwrap();
            let body = match sort {
                0 => json!({"version": "1", "value": "\"EUR\""}),
                1 => json!([{"id": 1}, {"id": 2}, {"id": "x"}, 7]),
                2 => json!({"used_weight": n}),
                3 => json!({"used_weight": n, "initial_weight": 1000.0}),
                4 => json!({"used_weight": 10.0, "filament": {"weight": n}}),
                _ => Value::Null,
            };
            match round.answer(status, &body) {
                Err(_) => break,
                Ok(said) => for one in said {
                    if let Say::Told { spool, grams: told } | Say::Gone { spool, grams: told } = one && spool == "a" {
                        left -= told;
                    }
                }
            }
        }
        assert!(left.abs() <= grams.abs() + 0.01 && left * grams >= -0.01, "{left} of {grams}");
    }
}
