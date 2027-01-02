//! A Prusa printer with PrusaLink, signing in the way its firmware does (digest).

use super::http::{self, Reply, Request};
use super::{Bench, Doing, Ports, Standin};
use crate::model::Family;
use md5::{Digest, Md5};
use serde_json::{Value, json};
use std::io;
use std::sync::atomic::{AtomicU32, Ordering};

const USER: &str = "maker";
pub const PASSWORD: &str = "tR7qXz2LpW";

pub fn start(name: &str, mut ports: Ports) -> io::Result<Standin> {
    let (name, model, mmu) = match name {
        "prusa-mmu3" => ("prusa-mmu3", "1.4.1", true),
        "prusa-indx" => ("prusa-indx", "7.10.0", false),
        _ => ("prusalink", "1.4.0", false),
    };
    let bench = Bench::new();
    let round = AtomicU32::new(1);
    let port =
        bench.tcp(ports.next(), move |mut socket, bench| http::serve(&mut socket, bench, |r| answer(r, bench, &round, model, mmu)))?;
    Ok(Standin::new(
        name,
        Family::PrusaLink,
        bench,
        json!({"address": format!("http://127.0.0.1:{port}"), "user": USER, "password": PASSWORD}),
    ))
}

fn md5(text: &str) -> String {
    Md5::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// Checks the sign-in. A riddle is only good for a while, and the printer then asks a new one.
fn knows(r: &Request<'_>, nonce: &str) -> bool {
    let Some(text) = r.header("Authorization").and_then(|a| a.strip_prefix("Digest ")) else { return false };
    let field = |name: &str| {
        text.split(", ")
            .find_map(|p| p.split_once('=').filter(|(k, _)| k.trim() == name))
            .map(|(_, v)| v.trim_matches('"').to_owned())
            .unwrap_or_default()
    };
    let who = md5(&format!("{USER}:Printer API:{PASSWORD}"));
    let what = md5(&format!("{}:{}", r.method, field("uri")));
    // the firmware uses the old form without a counter
    field("username") == USER
        && field("nonce") == nonce
        && field("response") == md5(&format!("{who}:{nonce}:{what}"))
        && super::http::percent(field("uri").split('?').next().unwrap_or_default()) == r.path
}

fn answer(r: &mut Request<'_>, bench: &Bench, round: &AtomicU32, model: &str, mmu: bool) -> io::Result<Option<Reply>> {
    let faults = bench.faults();
    if faults.forget_session {
        round.fetch_add(1, Ordering::SeqCst);
        super::lock(&bench.faults).forget_session = false;
    }
    let nonce = format!("nonce{}", round.load(Ordering::SeqCst));
    if !knows(r, &nonce) || faults.wrong_secret {
        return Ok(Some(
            Reply::json(401, &json!({"title": "401: Unauthorized", "message": ""}))
                .header("WWW-Authenticate", &format!("Digest realm=\"Printer API\", nonce=\"{nonce}\", stale=\"false\"")),
        ));
    }
    let conflict = |words: &str| Ok(Some(Reply::json(409, &json!({"code": "#14204", "title": "Conflict", "text": words, "url": ""}))));
    let id = 420;
    let (method, path) = (r.method.clone(), r.path.clone());
    match (method.as_str(), path.as_str()) {
        ("GET", "/api/version") => Ok(Some(Reply::json(
            200,
            &json!({"api": "2.0.0", "version": "2.1.2", "printer": model, "text": "PrusaLink", "firmware": "6.2.4", "capabilities": {"upload-by-put": true}}),
        ))),
        ("GET", "/api/v1/info") => Ok(Some(Reply::json(
            200,
            &json!({"nozzle_diameter": 0.4, "mmu": mmu, "serial": "CZPX0000X000XC00000", "hostname": "prusa-mk4", "min_extrusion_temp": 170}),
        ))),
        ("GET", "/api/v1/storage") => Ok(Some(Reply::json(
            200,
            &json!({"storage_list": [{"path": "/usb/", "name": "usb", "type": "USB", "read_only": false, "available": !faults.no_card, "free_space": if faults.full { 1000u64 } else { 1 << 33 }, "total_space": 1u64 << 34}]}),
        ))),
        ("GET", "/api/v1/status") => {
            let machine = bench.machine();
            let round = |t: f64| (t * 10.0).round() / 10.0;
            let word = match machine.doing {
                Doing::Preparing | Doing::Printing if faults.asks_first => "ATTENTION",
                Doing::Idle => "IDLE",
                Doing::Preparing | Doing::Printing => "PRINTING",
                Doing::Paused => "PAUSED",
                Doing::Stopping => "BUSY",
                Doing::Finished => "FINISHED",
                Doing::Stopped => "STOPPED",
                Doing::Failed => "ERROR",
            };
            let mut out = json!({"storage": {"path": "/usb/", "name": "usb", "read_only": false}, "printer": {"state": word, "temp_nozzle": round(machine.nozzle.0), "target_nozzle": machine.nozzle.1, "temp_bed": round(machine.bed.0), "target_bed": machine.bed.1, "speed": machine.speed, "flow": 100}});
            if machine.doing.has_job() {
                out["job"] = json!({"id": id, "progress": round(machine.percent), "time_remaining": machine.left() as i64, "time_printing": machine.spent() as i64});
            }
            Ok(Some(Reply::json(200, &out)))
        }
        ("GET", "/api/v1/job") => {
            let machine = bench.machine();
            if !machine.doing.has_job() {
                return Ok(Some(Reply::empty(204)));
            }
            Ok(Some(Reply::json(
                200,
                &json!({"id": id, "state": "PRINTING", "progress": machine.percent, "time_remaining": machine.left() as i64, "time_printing": machine.spent() as i64, "file": {"name": "BOX~1.GCO", "display_name": machine.file, "path": "/usb"}}),
            )))
        }
        ("PUT", _) if path.starts_with("/api/v1/files/usb/") => {
            let name = path.trim_start_matches("/api/v1/files/usb/").to_owned();
            assert_eq!(r.header("Overwrite"), Some("?1"));
            let print = r.header("Print-After-Upload") == Some("?1");
            let machine = bench.machine();
            let taken = machine.doing.has_job() && machine.file == name;
            drop(machine);
            if faults.full {
                return Ok(Some(Reply::json(507, &json!({"title": "Insufficient Storage", "text": "No room"}))));
            }
            if taken {
                return conflict("File is being printed");
            }
            let size = r.size;
            let Some(file) = super::take_file(&mut r.line, size, bench)? else { return Ok(None) };
            let mut machine = bench.machine();
            machine.files.insert(name.clone(), file);
            if print && (faults.refuse_start || !machine.start(&name)) {
                return conflict("Printer is not ready");
            }
            Ok(Some(Reply::json(201, &json!({"name": name}))))
        }
        ("POST", _) if path.starts_with("/api/v1/files/usb/") => {
            let name = path.trim_start_matches("/api/v1/files/usb/");
            bench.note(json!({"start": name}));
            let mut machine = bench.machine();
            if !machine.files.contains_key(name) {
                return Ok(Some(Reply::json(404, &json!({"title": "Not Found"}))));
            }
            if faults.refuse_start || !machine.start(name) { conflict("Printer is not ready") } else { Ok(Some(Reply::empty(204))) }
        }
        (_, _) if path.starts_with("/api/v1/job/") => {
            let what = path.trim_start_matches("/api/v1/job/").to_owned();
            bench.note(json!({"job": format!("{method} {what}")}));
            if faults.ignore_orders {
                return Ok(Some(Reply::empty(204)));
            }
            let mut machine = bench.machine();
            let done = match (method.as_str(), what.as_str()) {
                ("PUT", "420/pause") => machine.pause(),
                ("PUT", "420/resume") => machine.resume(),
                ("DELETE", "420") => machine.stop(),
                _ => return Ok(Some(Reply::json(404, &Value::Null))),
            };
            if done { Ok(Some(Reply::empty(204))) } else { conflict("Not possible now") }
        }
        _ => Ok(Some(Reply::json(404, &json!({"title": "Not Found"})))),
    }
}
