//! Repetier-Server with two printers, of which one is ours.

use super::http::{self, Reply, Request};
use super::{Bench, Doing, LAYERS, Ports, Standin};
use crate::model::Family;
use serde_json::{Value, json};
use std::io;
use std::net::TcpStream;

pub const KEY: &str = "7075e377-7472-447a-b77e-86d481995e7b";
const SLUG: &str = "Big_One";

pub fn start(mut ports: Ports) -> io::Result<Standin> {
    let bench = Bench::new();
    let port = bench.tcp(ports.next(), serve)?;
    Ok(Standin::new("repetier", Family::Repetier, bench, json!({"key": KEY, "unit": SLUG, "ports": {"repetier": port}})))
}

fn serve(mut socket: TcpStream, bench: &Bench) -> io::Result<()> {
    let head = super::moonraker::peek_head(&socket)?;
    if head.starts_with(&format!("GET /printer/cammjpg/{SLUG}?cam=0 ")) && head.contains(KEY) {
        return http::pictures(&mut socket, bench, "myboundary");
    }
    http::serve(&mut socket, bench, |r| answer(r, bench))
}

fn answer(r: &mut Request<'_>, bench: &Bench) -> io::Result<Option<Reply>> {
    let faults = bench.faults();
    if r.path == "/printer/info" {
        return Ok(Some(Reply::json(
            200,
            &json!({"name": "Repetier-Server", "software": "Repetier-Server", "version": "1.5.0", "variant": "pro", "printers": []}),
        )));
    }
    // it says no with an ordinary 200
    if r.header("X-Api-Key") != Some(KEY) || faults.wrong_secret {
        return Ok(Some(Reply::json(200, &json!({"error": "Authorization required"}))));
    }
    if r.path == format!("/printer/job/{SLUG}") || r.path == format!("/printer/model/{SLUG}") {
        let print = r.path.contains("/job/");
        let Some(form) = r.form(bench)? else { return Ok(None) };
        assert_eq!(form.get("a"), Some("upload"));
        let Some((field, name, file)) = form.file else { return Ok(Some(Reply::empty(400))) };
        assert_eq!(field, "filename");
        if faults.full {
            return Ok(Some(Reply::json(200, &json!({"error": "Could not store the file, no disk space"}))));
        }
        let mut machine = bench.machine();
        machine.files.insert(name.clone(), file);
        if print && !faults.refuse_start {
            machine.start(&name);
        }
        return Ok(Some(Reply::json(200, &json!({"ok": true}))));
    }
    let slug = r.path.strip_prefix("/printer/api/").unwrap_or_default().to_owned();
    let call = r.arg("a").unwrap_or_default().to_owned();
    let data: Value = r.arg("data").and_then(|d| serde_json::from_str(d).ok()).unwrap_or(Value::Null);
    let mut machine = bench.machine();
    let round = |t: f64| (t * 100.0).round() / 100.0;
    let ok = json!({"ok": true});
    let out = match call.as_str() {
        "listPrinter" => {
            let active = machine.doing.has_job();
            json!([
                {"active": true, "job": "none", "name": "Other", "slug": "other", "online": 0, "paused": false},
                {"active": true, "job": if active { machine.file.trim_end_matches(".gcode") } else { "none" }, "done": machine.percent, "name": "Big One", "slug": SLUG, "online": i32::from(!faults.locked), "paused": machine.doing == Doing::Paused,
                 "printTime": machine.print_time.as_secs_f64(), "printedTimeComp": machine.spent(), "ofLayer": LAYERS}
            ])
        }
        _ if slug != SLUG => json!({"error": "Unknown printer"}),
        "stateList" => {
            json!({SLUG: {"activeExtruder": 0, "extruder": [{"error": 0, "output": 0, "tempRead": round(machine.nozzle.0), "tempSet": machine.nozzle.1}], "heatedBeds": [{"tempRead": round(machine.bed.0), "tempSet": machine.bed.1}], "heatedChambers": [], "layer": machine.layer(), "speedMultiply": machine.speed}})
        }
        "getPrinterConfig" => json!({"webcams": [{"pos": 0, "dynamicUrl": "http://127.0.0.1:8080/?action=stream"}]}),
        "listModels" => {
            json!({"data": machine.files.keys().enumerate().map(|(i, name)| json!({"id": i + 1, "name": name.trim_end_matches(".gcode")})).collect::<Vec<_>>()})
        }
        _ => {
            machine.orders.push(json!({"a": call, "data": data}));
            if !faults.ignore_orders {
                match call.as_str() {
                    "send" if data["cmd"] == "@pause" => drop(machine.pause()),
                    "continueJob" => drop(machine.resume()),
                    "stopJob" => drop(machine.stop()),
                    "setExtruderTemperature" => machine.nozzle.1 = data["temperature"].as_f64().unwrap_or(0.0),
                    "setBedTemperature" => machine.bed.1 = data["temperature"].as_f64().unwrap_or(0.0),
                    "setSpeedMultiply" => machine.speed = data["speed"].as_i64().unwrap_or(100),
                    "copyModel" => {
                        let name = data["id"].as_u64().and_then(|id| machine.files.keys().nth(id as usize - 1).cloned());
                        if let Some(name) = name.filter(|_| !faults.refuse_start) {
                            machine.start(&name);
                        }
                    }
                    _ => return Ok(Some(Reply::json(200, &json!({"error": "Unknown command"})))),
                }
            }
            ok
        }
    };
    Ok(Some(Reply::json(200, &out)))
}
