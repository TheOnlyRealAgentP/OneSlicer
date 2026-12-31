//! The core behind stdin and stdout, for test scripts that need its events and questions while a command runs (like
//! app/tools/plugin_tests). One JSON object in a line: {"id", "op": "call" | "pure" | "events" | "asks" | "answer", ...};
//! answers come as {"id", "ok" | "error"}, in the order in which they are ready.
//! usage: serve LIBRARY RESOURCES DATA

use core_api::{Core, Host};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{BufRead, Write};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::Duration;

#[derive(Default)]
struct Shared {
    events: Mutex<(u64, VecDeque<Value>)>,
    /// questions, oldest first, with the place for the answer
    asks: Mutex<Vec<(u64, Value, Option<Value>)>>,
    answered: Condvar,
    after: Mutex<Option<mpsc::Sender<Value>>>,
}

fn parsed(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

struct Listener(Arc<Shared>);

impl Host for Listener {
    fn event(&self, kind: &str, data: &str) {
        let mut e = self.0.events.lock().unwrap();
        e.0 += 1;
        let n = e.0;
        e.1.push_back(json!({"n": n, "kind": kind, "data": parsed(data)}));
        if e.1.len() > 5000 {
            e.1.pop_front();
        }
        drop(e);
        // like the app: what the core queued runs soon
        if kind == "call_after" && let Some(s) = self.0.after.lock().unwrap().as_ref() {
            let _ = s.send(json!({"op": "call", "cmd": "core.call_after", "args": {}}));
        }
    }
    fn ask(&self, request: &str) -> Option<String> {
        let mut a = self.0.asks.lock().unwrap();
        let id = a.last().map_or(1, |l| l.0 + 1);
        a.push((id, parsed(request), None));
        loop {
            if let Some(i) = a.iter().position(|x| x.0 == id && x.2.is_some()) {
                return a.remove(i).2.map(|v| v.to_string());
            }
            a = self.0.answered.wait_timeout(a, Duration::from_secs(1)).unwrap().0;
        }
    }
}

fn say(id: &Value, r: Result<Value, String>) {
    let mut out = std::io::stdout().lock();
    let line = match r { Ok(v) => json!({"id": id, "ok": v}), Err(e) => json!({"id": id, "error": e}) };
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let shared = Arc::new(Shared::default());
    let core = Core::load(Path::new(&a[0]), Box::new(Listener(shared.clone()))).unwrap_or_else(|e| panic!("{}", e.0));
    let (send, work) = mpsc::channel::<Value>();
    *shared.after.lock().unwrap() = Some(send.clone());
    let (c, s) = (core.clone(), shared.clone());
    // the engine thread is the main one, like in the other programs
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let Ok(q) = serde_json::from_str::<Value>(&line) else { continue };
            match q["op"].as_str().unwrap_or("") {
                "call" => { let _ = send.send(q); }
                "pure" => {
                    let c = c.clone();
                    std::thread::spawn(move || say(&q["id"], c.call_pure(q["cmd"].as_str().unwrap_or(""), &q["args"]).map_err(|e| e.0)));
                }
                "events" => {
                    let since = q["since"].as_u64().unwrap_or(0);
                    let e = s.events.lock().unwrap();
                    let r = json!({"last": e.0, "events": e.1.iter().filter(|x| x["n"].as_u64() > Some(since)).collect::<Vec<_>>()});
                    drop(e);
                    say(&q["id"], Ok(r));
                }
                "asks" => { let l: Vec<Value> = s.asks.lock().unwrap().iter().filter(|x| x.2.is_none()).map(|x| x.1.clone()).collect(); say(&q["id"], Ok(l.into())); }
                "answer" => {
                    let mut l = s.asks.lock().unwrap();
                    let there = l.iter_mut().find(|x| x.2.is_none()).map(|x| x.2 = Some(q["args"].clone())).is_some();
                    drop(l);
                    s.answered.notify_all();
                    say(&q["id"], Ok(there.into()));
                }
                x => say(&q["id"], Err(format!("unknown op {x}"))),
            }
        }
        std::process::exit(0);
    });
    let engine = core.start(Path::new(&a[1]), Path::new(&a[2]), "en").unwrap_or_else(|e| panic!("{}", e.0));
    // how the last run ended, before the plugins start
    if let Ok(e) = std::env::var("LAST_END") {
        let _ = engine.call("maker.last_end", &parsed(&e));
    }
    say(&json!("ready"), Ok(json!(std::process::id())));
    for q in work {
        let r = engine.call(q["cmd"].as_str().unwrap_or(""), &q["args"]).map_err(|e| e.0);
        if !q["id"].is_null() {
            say(&q["id"], r);
        }
    }
}
