//! Answers commands from another program, one JSON object in a line: {"cmd": "check", "args": {...}}. For the tests of
//! the screens on this computer. usage: serve FOLDER

use pluginkit::commands::call;
use serde_json::{Value, json};
use std::io::{BufRead, Write};

fn main() {
    let data = std::env::args().nth(1).expect("a folder for the data");
    call("init", &json!({"data": data})).unwrap();
    call("api_set", &serde_json::from_str(include_str!("../tests/data/api.json")).unwrap()).unwrap();
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let q: Value = serde_json::from_str(&line).unwrap_or_default();
        let r = match call(q["cmd"].as_str().unwrap_or(""), &q["args"]) { Ok(v) => json!({"ok": v}), Err(e) => json!({"error": e}) };
        if writeln!(out, "{r}").and_then(|()| out.flush()).is_err() {
            break;
        }
    }
}
