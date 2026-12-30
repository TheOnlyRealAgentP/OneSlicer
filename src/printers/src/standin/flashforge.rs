//! A Flashforge AD5X with its filament box.

use super::http::{self, Reply, Request};
use super::{Bench, Doing, LAYERS, Ports, Standin};
use crate::model::Family;
use serde_json::{Value, json};
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};

const SERIAL: &str = "SNADVA5X000001";
pub const CODE: &str = "3f9a0c1e";

pub fn start(mut ports: Ports) -> io::Result<Standin> {
    let bench = Bench::new();
    let shown = Arc::new(AtomicU16::new(0));
    let camera = bench.tcp(ports.next(), |mut socket, bench| http::pictures(&mut socket, bench, "boundarydonotcross"))?;
    let port = bench.tcp(ports.next(), move |mut socket, bench| http::serve(&mut socket, bench, |r| answer(r, bench, &shown)))?;
    let one = bench.clone();
    let discovery = bench.udp(ports.next(), move |_| {
        let mut packet = vec![0; 276];
        packet[..9].copy_from_slice(b"Adventure");
        packet[0x84..0x90].copy_from_slice(&[0x22, 0xc3, 0x2b, 0x71, 0, 0x26, 0, 0, 0x5a, 2, 0x22, 0xc2]);
        packet[0x90] = u8::from(one.faults().locked);
        packet[0x92..0x92 + SERIAL.len()].copy_from_slice(SERIAL.as_bytes());
        Some(packet)
    })?;
    Ok(Standin::new(
        "flashforge",
        Family::Flashforge,
        bench,
        json!({"serial": SERIAL, "code": CODE, "ports": {"http": port, "camera": camera, "flashforge": discovery}}),
    ))
}

fn say(code: i64, words: &str) -> io::Result<Option<Reply>> {
    Ok(Some(Reply::json(200, &json!({"code": code, "message": words}))))
}

fn answer(r: &mut Request<'_>, bench: &Bench, camera: &AtomicU16) -> io::Result<Option<Reply>> {
    let faults = bench.faults();
    let head = |name: &str| r.header(name).unwrap_or_default().to_owned();
    if r.path == "/uploadGcode" {
        if bench.machine().doing.has_job() {
            return say(2, "Printer is busy");
        }
        if head("serialNumber") != SERIAL || head("checkCode") != CODE || faults.wrong_secret {
            return say(1, "Access code is different");
        }
        assert_eq!((head("printNow").as_str(), head("levelingBeforePrint").as_str()), ("false", "false"));
        let size: usize = head("fileSize").parse().unwrap_or(0);
        let Some(form) = r.form(bench)? else { return Ok(None) };
        let Some((field, name, file)) = form.file else { return say(-1, "File size is 0") };
        assert_eq!(field, "gcodeFile");
        if faults.full || file.len() != size {
            return say(-1, "Send file error");
        }
        bench.machine().files.insert(name, file);
        return say(0, "Success");
    }
    let body = r.value()?;
    if faults.locked {
        return say(-2, "Lan mode error");
    }
    if body["serialNumber"] != SERIAL {
        return say(1, "SN is different");
    }
    if body["checkCode"] != CODE || faults.wrong_secret {
        return say(1, "Access code is different");
    }
    match r.path.as_str() {
        "/detail" => Ok(Some(Reply::json(
            200,
            &json!({"code": 0, "message": "Success", "detail": detail(bench, camera.load(Ordering::SeqCst) > 0)}),
        ))),
        "/printGcode" => {
            bench.note(body.clone());
            let mut machine = bench.machine();
            let name = body["fileName"].as_str().unwrap_or_default().to_owned();
            if !body["levelingBeforePrint"].is_boolean() {
                return say(-1, "Parameter is error.");
            }
            if !machine.files.contains_key(&name) {
                return say(3, "File does not exist.");
            }
            if faults.refuse_start || !machine.start(&name) { say(2, "Printer is Busy.") } else { say(0, "Success") }
        }
        "/control" => {
            let (command, args) = (body["payload"]["cmd"].as_str().unwrap_or_default(), &body["payload"]["args"]);
            bench.note(json!({command: args}));
            if !faults.ignore_orders {
                let mut machine = bench.machine();
                let degrees = |key: &str, now: f64| match args[key].as_i64() {
                    None | Some(-200) => now,
                    Some(-100) => 0.0,
                    Some(t) => t as f64,
                };
                match command {
                    "jobCtl_cmd" => match args["action"].as_str() {
                        Some("pause") => drop(machine.pause()),
                        Some("continue") => drop(machine.resume()),
                        Some("cancel") => drop(machine.stop()),
                        _ => {}
                    },
                    "temperatureCtl_cmd" => {
                        machine.nozzle.1 = degrees("rightNozzle", machine.nozzle.1);
                        machine.bed.1 = degrees("platform", machine.bed.1);
                    }
                    "lightControl_cmd" => machine.light = args["status"] == "open",
                    "printerCtl_cmd" => machine.speed = args["speed"].as_i64().unwrap_or(machine.speed),
                    "streamCtrl_cmd" => camera.store(u16::from(args["action"] == "open"), Ordering::SeqCst),
                    _ => {}
                }
            }
            // it always says yes
            say(0, "Success")
        }
        _ => Ok(Some(Reply::empty(404))),
    }
}

fn detail(bench: &Bench, camera: bool) -> Value {
    let faults = bench.faults();
    let machine = bench.machine();
    let round = |t: f64| (t * 100.0).round() / 100.0;
    json!({
        "status": match machine.doing {
            Doing::Idle | Doing::Stopped => "ready",
            Doing::Preparing => "heating",
            Doing::Printing => "printing",
            Doing::Paused => "pause",
            Doing::Stopping => "canceling",
            Doing::Finished => "completed",
            Doing::Failed => "error",
        },
        "name": "Adventure", "pid": "0026", "firmwareVersion": "3.1.4", "errorCode": "",
        "printFileName": machine.file, "printProgress": machine.percent / 100.0, "printLayer": machine.layer(), "targetPrintLayer": LAYERS,
        "printDuration": machine.spent() as i64, "estimatedTime": machine.left(),
        "rightTemp": round(machine.nozzle.0), "rightTargetTemp": machine.nozzle.1, "leftTemp": 0, "leftTargetTemp": 0, "platTemp": round(machine.bed.0), "platTargetTemp": machine.bed.1,
        "chamberTemp": 0, "lightStatus": if machine.light { "open" } else { "close" }, "printSpeedAdjust": machine.speed,
        "remainingDiskSpace": if faults.full { 0.0001 } else { 4.2 }, "cameraStreamUrl": if camera { "http://10.0.0.43:8080/?action=stream" } else { "" },
        "hasMatlStation": 1, "matlStationInfo": {"slotCnt": 4, "currentSlot": 1, "slotInfos": [
            {"slotId": 1, "hasFilament": true, "materialName": "PLA", "materialColor": "#FFFF00"}, {"slotId": 2, "hasFilament": true, "materialName": "PETG", "materialColor": "#112233"},
            {"slotId": 3, "hasFilament": false, "materialName": "", "materialColor": ""}, {"slotId": 4, "hasFilament": true, "materialName": "ABS", "materialColor": "#00FF00"}
        ]}
    })
}
