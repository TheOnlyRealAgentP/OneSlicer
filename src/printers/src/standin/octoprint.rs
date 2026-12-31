//! OctoPrint with a printer behind it.

use super::http::{self, Reply};
use super::{Bench, Doing, Ports, Standin};
use crate::model::Family;
use serde_json::{Value, json};
use std::io;
use std::sync::Mutex;

pub const KEY: &str = "0c70e0c1d2e3f4a5b6c7d8e9f0a1b2c3";
/// The key a person gives out when asked.
pub const NEW_KEY: &str = "fedcba98765432100123456789abcdef";

pub fn start(mut ports: Ports) -> io::Result<Standin> {
    let bench = Bench::new();
    let asked = Mutex::new(0);
    let port = bench.tcp(ports.next(), move |mut socket, bench| {
        // the camera is on the same address, as with the usual setup
        let head = super::moonraker::peek_head(&socket)?;
        if head.starts_with("GET /webcam/?action=stream ") {
            assert!(!head.to_lowercase().contains("x-api-key"), "a camera must not see the key");
            return http::pictures(&mut socket, bench, "boundarydonotcross");
        }
        http::serve(&mut socket, bench, |r| answer(r, bench, &asked))
    })?;
    Ok(Standin::new("octoprint", Family::OctoPrint, bench, json!({"key": KEY, "ports": {"http": port, "octoprint": port}})))
}

fn answer(r: &mut http::Request<'_>, bench: &Bench, asked: &Mutex<u32>) -> io::Result<Option<Reply>> {
    let faults = bench.faults();
    let path = r.path.clone();
    if path == "/plugin/appkeys/probe" {
        return Ok(Some(Reply::empty(204)));
    }
    if path == "/plugin/appkeys/request" {
        let ask = r.value()?;
        assert!(ask["app"].as_str().is_some_and(|a| !a.is_empty()));
        *super::lock(asked) = 0;
        return Ok(Some(
            Reply::json(201, &json!({"app_token": "TOKEN1"})).header("Location", "http://octopi.local/plugin/appkeys/request/TOKEN1"),
        ));
    }
    if path == "/plugin/appkeys/request/TOKEN1" {
        let mut count = super::lock(asked);
        *count += 1;
        return Ok(Some(match *count {
            1 => Reply::json(202, &json!({"message": "Awaiting decision"})),
            _ if faults.locked => Reply::empty(404),
            _ => Reply::json(200, &json!({"api_key": NEW_KEY})),
        }));
    }
    if r.header("X-Api-Key") != Some(KEY) || faults.wrong_secret {
        return Ok(Some(Reply::json(403, &json!({"error": "You don't have the permission to access the requested resource."}))));
    }
    let note = |r: &mut http::Request<'_>| -> io::Result<Value> {
        let order = r.value()?;
        bench.note(json!({"path": path, "body": order}));
        Ok(order)
    };
    let conflict = || Ok(Some(Reply::json(409, &json!({"error": "Printer is not operational"}))));
    match (r.method.as_str(), r.path.as_str()) {
        ("GET", "/api/version") => Ok(Some(Reply::json(200, &json!({"api": "0.1", "server": "1.11.0", "text": "OctoPrint 1.11.0"})))),
        ("GET", "/api/settings") => Ok(Some(Reply::json(
            200,
            &json!({"appearance": {"name": "Workshop"}, "webcam": {"webcamEnabled": true, "streamUrl": "/webcam/?action=stream", "snapshotUrl": "http://127.0.0.1:8080/?action=snapshot"}}),
        ))),
        ("GET", "/api/files/local") => {
            Ok(Some(Reply::json(200, &json!({"files": [], "free": if faults.full { 1000u64 } else { 1 << 33 }, "total": 1u64 << 34}))))
        }
        ("POST", "/api/files/local") => {
            let machine = bench.machine();
            let (busy, now) = (machine.doing.has_job(), machine.file.clone());
            drop(machine);
            let Some(form) = r.form(bench)? else { return Ok(None) };
            let print = form.get("print") == Some("true");
            let Some((_, name, file)) = form.file else { return Ok(Some(Reply::empty(400))) };
            if busy && now == name {
                return Ok(Some(Reply::json(409, &json!({"error": "Trying to overwrite file that is currently being printed"}))));
            }
            let mut machine = bench.machine();
            machine.files.insert(name.clone(), file);
            let started = print && !faults.refuse_start && machine.start(&name);
            Ok(Some(Reply::json(
                201,
                &json!({"files": {"local": {"name": name, "path": name, "origin": "local"}}, "done": true, "effectiveSelect": started, "effectivePrint": started}),
            )))
        }
        ("GET", "/api/printer") => {
            if faults.locked {
                return conflict();
            }
            let machine = bench.machine();
            let is = |doing: &[Doing]| doing.contains(&machine.doing);
            let round = |t: f64| (t * 10.0).round() / 10.0;
            Ok(Some(Reply::json(
                200,
                &json!({
                    "temperature": {"tool0": {"actual": round(machine.nozzle.0), "target": machine.nozzle.1, "offset": 0}, "bed": {"actual": round(machine.bed.0), "target": machine.bed.1, "offset": 0}},
                    "state": {"text": "Whatever", "flags": {
                        "operational": true, "printing": is(&[Doing::Preparing, Doing::Printing]), "paused": is(&[Doing::Paused]), "pausing": false, "resuming": false, "finishing": false,
                        "cancelling": is(&[Doing::Stopping]), "ready": !machine.doing.has_job(), "error": is(&[Doing::Failed]), "closedOrError": false, "sdReady": false
                    }}
                }),
            )))
        }
        ("GET", "/api/job") => {
            let machine = bench.machine();
            let active = !matches!(machine.doing, Doing::Idle | Doing::Stopped);
            let file = if machine.file.is_empty() { Value::Null } else { json!(machine.file) };
            Ok(Some(Reply::json(
                200,
                &json!({
                    "job": {"file": {"name": file, "path": file, "display": file, "origin": "local"}},
                    "progress": {"completion": if active { json!(machine.percent) } else { Value::Null }, "printTime": if active { json!(machine.spent()) } else { Value::Null }, "printTimeLeft": if active { json!(machine.left()) } else { Value::Null }},
                    "state": "Whatever"
                }),
            )))
        }
        ("POST", "/api/job") => {
            let order = note(r)?;
            if faults.locked {
                return conflict();
            }
            if faults.ignore_orders {
                return Ok(Some(Reply::empty(204)));
            }
            let mut machine = bench.machine();
            let done = match (order["command"].as_str(), order["action"].as_str()) {
                (Some("pause"), Some("pause")) => machine.pause(),
                (Some("pause"), Some("resume")) => machine.resume(),
                (Some("cancel"), _) => machine.stop(),
                _ => false,
            };
            if done { Ok(Some(Reply::empty(204))) } else { conflict() }
        }
        ("POST", "/api/printer/tool") => {
            let order = note(r)?;
            bench.machine().nozzle.1 = order["targets"]["tool0"].as_f64().unwrap_or(0.0);
            Ok(Some(Reply::empty(204)))
        }
        ("POST", "/api/printer/bed") => {
            let order = note(r)?;
            bench.machine().bed.1 = order["target"].as_f64().unwrap_or(0.0);
            Ok(Some(Reply::empty(204)))
        }
        ("POST", "/api/printer/printhead" | "/api/connection") => {
            let order = note(r)?;
            if order["command"] == "feedrate" {
                bench.machine().speed = order["factor"].as_i64().unwrap_or(100);
            }
            Ok(Some(Reply::empty(204)))
        }
        ("POST", other) if other.starts_with("/api/files/local/") => {
            let name = other.trim_start_matches("/api/files/local/").to_owned();
            let order = note(r)?;
            let mut machine = bench.machine();
            if order["command"] != "select" || order["print"] != true || !machine.files.contains_key(&name) {
                return Ok(Some(Reply::empty(404)));
            }
            if faults.refuse_start || !machine.start(&name) { conflict() } else { Ok(Some(Reply::empty(204))) }
        }
        _ => Ok(Some(Reply::empty(404))),
    }
}
