//! A Duet board, and the program on a small computer in front of one.

use super::http::{self, Reply, Request};
use super::{Bench, Doing, LAYERS, Ports, Standin};
use crate::model::Family;
use serde_json::{Value, json};
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};

pub const PASSWORD: &str = "sesame-door";

pub fn start(name: &str, mut ports: Ports) -> io::Result<Standin> {
    let computer = name == "duet-sbc";
    let bench = Bench::new();
    let round = AtomicU64::new(1);
    let port = bench.tcp(ports.next(), move |mut socket, bench| {
        http::serve(&mut socket, bench, |r| if computer { on_computer(r, bench) } else { on_board(r, bench, &round) })
    })?;
    let name = if computer { "duet-sbc" } else { "duet" };
    Ok(Standin::new(name, Family::Duet, bench, json!({"address": format!("127.0.0.1:{port}"), "password": PASSWORD})))
}

/// The model the printer has of itself.
fn model(bench: &Bench) -> Value {
    let faults = bench.faults();
    let machine = bench.machine();
    let round = |t: f64| (t * 10.0).round() / 10.0;
    let word = match machine.doing {
        Doing::Idle | Doing::Finished | Doing::Stopped | Doing::Failed => "idle",
        Doing::Preparing | Doing::Printing => "processing",
        Doing::Paused => "paused",
        Doing::Stopping => "cancelling",
    };
    let active = machine.doing.has_job();
    let path = format!("0:/gcodes/{}", machine.file);
    let size = machine.files.get(&machine.file).map_or(0, Vec::len);
    json!({
        "boards": [{"name": "Duet 3 Mini5plus", "firmwareVersion": "3.5.4", "uniqueId": "08DLM-000"}],
        "heat": {"bedHeaters": [0], "chamberHeaters": [-1], "heaters": [
            {"active": machine.bed.1, "current": round(machine.bed.0), "standby": 0, "state": if machine.bed.1 > 0.0 { "active" } else { "off" }, "max": 110},
            {"active": machine.nozzle.1, "current": round(machine.nozzle.0), "standby": 0, "state": if machine.nozzle.1 > 0.0 { "active" } else { "off" }, "max": 285}
        ]},
        "job": {
            "duration": if active { json!(machine.spent()) } else { Value::Null }, "filePosition": (size as f64 * machine.percent / 100.0) as u64, "layer": machine.layer(),
            "file": {"fileName": if active { json!(path) } else { Value::Null }, "size": size, "numLayers": LAYERS}, "timesLeft": {"file": machine.left(), "slicer": null, "filament": null},
            "lastFileName": if !active && !machine.file.is_empty() { json!(path) } else { Value::Null }, "lastFileCancelled": machine.doing == Doing::Stopped, "lastFileAborted": machine.doing == Doing::Failed
        },
        "move": {"speedFactor": machine.speed as f64 / 100.0},
        "network": {"name": "Workhorse", "hostname": "duet3"},
        "state": {"status": word},
        "tools": [{"number": 0, "heaters": [1], "active": [machine.nozzle.1], "state": "active"}],
        "volumes": [{"freeSpace": if faults.full { 1000u64 } else { 1 << 30 }, "partitionSize": 1u64 << 31, "mounted": !faults.no_card}]
    })
}

fn code(bench: &Bench, line: &str) -> bool {
    bench.note(json!({"code": line}));
    let faults = bench.faults();
    if faults.ignore_orders {
        return true;
    }
    let mut machine = bench.machine();
    let degrees = line.split_once('S').and_then(|(_, d)| d.split(' ').next()?.parse::<f64>().ok()).unwrap_or(0.0);
    match line.split(' ').next().unwrap_or_default() {
        "M25" => machine.pause(),
        "M24" => machine.resume(),
        // only works in a pause
        "M0" => machine.doing == Doing::Paused && machine.stop(),
        "M104" => {
            machine.nozzle.1 = degrees;
            true
        }
        "M140" => {
            machine.bed.1 = degrees;
            true
        }
        "M220" => {
            machine.speed = degrees as i64;
            true
        }
        "M32" => {
            let name = line.trim_start_matches("M32 \"0:/gcodes/").trim_end_matches('"').to_owned();
            !faults.refuse_start && machine.files.contains_key(&name) && machine.start(&name)
        }
        _ => false,
    }
}

fn on_board(r: &mut Request<'_>, bench: &Bench, round: &AtomicU64) -> io::Result<Option<Reply>> {
    let faults = bench.faults();
    if faults.forget_session {
        round.fetch_add(1, Ordering::SeqCst);
        super::lock(&bench.faults).forget_session = false;
    }
    let session = 1_000_000 + round.load(Ordering::SeqCst);
    if r.path == "/rr_connect" {
        let error = if faults.too_many { 2 } else { i32::from(r.arg("password") != Some(PASSWORD) || faults.wrong_secret) };
        let mut out = json!({"err": error});
        if error == 0 {
            crate::json::merge(&mut out, json!({"sessionTimeout": 8000, "boardType": "duet3mini5plus", "apiLevel": 1}));
            if r.arg("sessionKey") == Some("yes") {
                out["sessionKey"] = json!(session);
            }
        }
        return Ok(Some(Reply::json(200, &out)));
    }
    if r.header("X-Session-Key") != Some(&session.to_string()) {
        return Ok(Some(Reply::empty(401)));
    }
    // short of memory every now and then
    if faults.odd
        && round.fetch_add(0, Ordering::SeqCst) > 0
        && std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).is_ok_and(|t| t.subsec_millis() % 3 == 0)
    {
        return Ok(Some(Reply::empty(503)));
    }
    match r.path.as_str() {
        "/rr_disconnect" => Ok(Some(Reply::json(200, &json!({"err": 0})))),
        "/rr_model" => {
            let all = model(bench);
            let key = r.arg("key").unwrap_or_default();
            if !key.is_empty() {
                return Ok(Some(Reply::json(200, &json!({"key": key, "flags": r.arg("flags"), "result": all[key]}))));
            }
            assert!(r.arg("flags").is_some_and(|f| f.contains('f')));
            // the counters go up when a file starts or ends
            let machine = bench.machine();
            let count = machine.doing as i64 + machine.file.len() as i64 * 100;
            drop(machine);
            let heaters: Vec<Value> = all["heat"]["heaters"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|h| json!({"active": h["active"], "current": h["current"], "standby": h["standby"], "state": h["state"]}))
                .collect();
            let live = json!({
                "heat": {"heaters": heaters},
                "job": {"duration": all["job"]["duration"], "filePosition": all["job"]["filePosition"], "layer": all["job"]["layer"], "timesLeft": all["job"]["timesLeft"]},
                "move": {"speedFactor": all["move"]["speedFactor"]},
                "state": {"status": all["state"]["status"]},
                "seqs": {"boards": 1, "heat": 1, "job": count, "network": 1, "state": count, "tools": 1, "volumes": 1, "reply": 0}
            });
            Ok(Some(Reply::json(200, &json!({"key": "", "flags": "fn", "result": live}))))
        }
        "/rr_gcode" => {
            let line = r.arg("gcode").unwrap_or_default().to_owned();
            code(bench, &line);
            Ok(Some(Reply::json(200, &json!({"buff": 241}))))
        }
        "/rr_upload" => {
            let (name, sum) = (r.arg("name").unwrap_or_default().to_owned(), r.arg("crc32").unwrap_or_default().to_owned());
            let size = r.size;
            let Some(mut file) = super::take_file(&mut r.line, size, bench)? else { return Ok(None) };
            if faults.lose_bytes {
                file.truncate(file.len() / 2);
            }
            let mut crc = u32::MAX;
            for byte in &file {
                crc ^= u32::from(*byte);
                for _ in 0..8 {
                    crc = if crc & 1 == 1 { crc >> 1 ^ 0xedb8_8320 } else { crc >> 1 };
                }
            }
            let right = format!("{:08x}", !crc) == sum && !faults.full;
            if right {
                bench.machine().files.insert(name.trim_start_matches("0:/gcodes/").to_owned(), file);
            }
            Ok(Some(Reply::json(200, &json!({"err": i32::from(!right)}))))
        }
        _ => Ok(Some(Reply::empty(404))),
    }
}

fn on_computer(r: &mut Request<'_>, bench: &Bench) -> io::Result<Option<Reply>> {
    const KEY: &str = "session-7";
    let faults = bench.faults();
    let path = r.path.clone();
    if path == "/machine/connect" {
        let right = r.arg("password") == Some(PASSWORD) && !faults.wrong_secret;
        return Ok(Some(if right { Reply::json(200, &json!({"sessionKey": KEY})) } else { Reply::empty(403) }));
    }
    if !path.starts_with("/machine/") {
        return Ok(Some(Reply::empty(404)));
    }
    if r.header("X-Session-Key") != Some(KEY) {
        return Ok(Some(Reply::empty(403)));
    }
    match (r.method.as_str(), path.as_str()) {
        ("GET", "/machine/status") => Ok(Some(Reply::json(200, &model(bench)))),
        ("GET", "/machine/disconnect") => Ok(Some(Reply::empty(204))),
        ("POST", "/machine/code") => {
            let line = r.text()?;
            let words = if code(bench, &line) { "" } else { "Error: that did not work" };
            Ok(Some(Reply::new(200, "text/plain", words)))
        }
        ("PUT", _) if path.starts_with("/machine/file/gcodes/") => {
            let size = r.size;
            if faults.full {
                return Ok(Some(Reply::empty(507)));
            }
            let Some(file) = super::take_file(&mut r.line, size, bench)? else { return Ok(None) };
            bench.machine().files.insert(path.trim_start_matches("/machine/file/gcodes/").to_owned(), file);
            Ok(Some(Reply::empty(201)))
        }
        _ => Ok(Some(Reply::empty(404))),
    }
}
