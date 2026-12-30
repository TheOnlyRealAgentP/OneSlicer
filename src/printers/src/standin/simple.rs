//! Printers that can do little over the network: the old Creality Wi-Fi box, MKS Wi-Fi modules and ESP3D.

use super::http::{self, Reply};
use super::{Bench, Doing, Ports, Standin};
use crate::model::Family;
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::sync::Mutex;
use std::time::Duration;

const FOLDER: &str = "/media/mmcblk0p1/creality/gztemp/";

pub fn creality_box(mut ports: Ports) -> io::Result<Standin> {
    let bench = Bench::new();
    let shown = Mutex::new(Value::Null);
    let port =
        bench.tcp(ports.next(), move |mut socket, bench| http::serve(&mut socket, bench, |r| Ok(Some(box_answer(r, bench, &shown)))))?;
    let ftp = bench.tcp(ports.next(), |socket, bench| super::bambu::ftp(None, socket, bench, |user, _| user == "anonymous"))?;
    Ok(Standin::new("creality-box", Family::CrealityBox, bench, json!({"ports": {"http": port, "ftp": ftp, "creality_box": port}})))
}

fn box_answer(r: &http::Request<'_>, bench: &Bench, shown: &Mutex<Value>) -> Reply {
    if r.path != "/protocal.csp" {
        return Reply::empty(404);
    }
    let faults = bench.faults();
    let mut machine = bench.machine();
    if r.arg("function") == Some("get") && r.arg("fname") == Some("Info") && r.arg("opt") == Some("main") {
        // old numbers until somebody asks for new ones
        return Reply::json(200, &super::lock(shown));
    }
    if r.arg("function") != Some("set") || r.arg("fname") != Some("net") || r.arg("opt") != Some("iot_conf") {
        return Reply::empty(400);
    }
    for (key, value) in r.query.iter().filter(|(k, _)| !matches!(k.as_str(), "fname" | "opt" | "function")) {
        let number = value.parse::<f64>().unwrap_or(0.0);
        if key != "ReqPrinterPara" {
            machine.orders.push(json!({key.as_str(): value}));
            if faults.ignore_orders {
                continue;
            }
        }
        match key.as_str() {
            "print" => {
                let name = value.strip_prefix(FOLDER).unwrap_or_default();
                if !faults.refuse_start && machine.files.contains_key(&format!("mmcblk0p1/creality/gztemp/{name}")) {
                    machine.start(name);
                }
            }
            "pause" if value == "1" => drop(machine.pause()),
            "pause" => drop(machine.resume()),
            "stop" => drop(machine.stop()),
            "nozzleTemp2" => machine.nozzle.1 = number,
            "bedTemp2" => machine.bed.1 = number,
            "setFeedratePct" => machine.speed = number as i64,
            _ => {}
        }
    }
    let state = match machine.doing {
        Doing::Idle => 0,
        Doing::Preparing | Doing::Printing | Doing::Stopping => 1,
        Doing::Finished => 2,
        Doing::Failed => 3,
        Doing::Stopped => 4,
        Doing::Paused => 5,
    };
    *super::lock(shown) = json!({
        "model": "Ender-3 S1 ", "ssid": "Creality-AABBCC", "connect": i32::from(!faults.locked), "state": state, "print": if machine.file.is_empty() { String::new() } else { format!("{FOLDER}{}", machine.file) },
        "printProgress": machine.percent as i64, "printLeftTime": machine.left() as i64, "printJobTime": machine.spent() as i64,
        "nozzleTemp": machine.nozzle.0.round(), "nozzleTemp2": machine.nozzle.1, "bedTemp": machine.bed.0.round(), "bedTemp2": machine.bed.1, "curFeedratePct": machine.speed
    });
    Reply::json(200, &json!({"error": 0}))
}

/// The answer of Marlin firmware to one line.
fn marlin(bench: &Bench, line: &str) -> String {
    let faults = bench.faults();
    let mut machine = bench.machine();
    let degrees = line.split_once('S').and_then(|(_, d)| d.trim().parse::<f64>().ok()).unwrap_or(0.0);
    let command = line.split(' ').next().unwrap_or_default();
    if !matches!(command, "M105" | "M997" | "M27" | "M994" | "M992" | "") {
        machine.orders.push(json!({"line": line}));
        if faults.ignore_orders {
            return "ok".into();
        }
    }
    match command {
        "M105" => {
            let heat = |(now, target): (f64, f64)| format!("{now:.1} /{target:.1}");
            return format!("T:{} B:{} T0:{} @:0 B@:0", heat(machine.nozzle), heat(machine.bed), heat(machine.nozzle));
        }
        "M997" => {
            let word = match machine.doing {
                Doing::Preparing | Doing::Printing | Doing::Stopping => "PRINTING",
                Doing::Paused => "PAUSE",
                _ => "IDLE",
            };
            return format!("M997 {word}");
        }
        "M27" => return format!("M27 {}", machine.percent as i64),
        "M994" => return format!("M994 {};1234", machine.file),
        "M992" => return format!("M992 00:00:{:02}", machine.spent() as i64),
        "M23" => {
            let name = line.trim_start_matches("M23 ").to_owned();
            if machine.files.contains_key(&name) && !faults.refuse_start && !machine.doing.has_job() {
                machine.file = name;
            }
        }
        "M24" if machine.doing == Doing::Paused => drop(machine.resume()),
        "M24" if !machine.file.is_empty() && !faults.refuse_start => {
            let file = machine.file.clone();
            machine.start(&file);
        }
        "M25" => drop(machine.pause()),
        "M26" | "M524" => {
            machine.stop();
            machine.file.clear();
        }
        "M104" => machine.nozzle.1 = degrees,
        "M140" => machine.bed.1 = degrees,
        "M220" => machine.speed = degrees as i64,
        _ => {}
    }
    "ok".into()
}

pub fn mks(mut ports: Ports) -> io::Result<Standin> {
    let bench = Bench::new();
    let console = bench.tcp(ports.next(), |mut socket, bench| {
        socket.set_read_timeout(Some(Duration::from_millis(500)))?;
        let mut buf = Vec::new();
        let mut piece = [0; 1000];
        loop {
            match socket.read(&mut piece) {
                Ok(0) => return Ok(()),
                Ok(count) => buf.extend_from_slice(&piece[..count]),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e),
            }
            while let Some(end) = buf.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = buf.drain(..=end).collect();
                let answer = marlin(bench, String::from_utf8_lossy(&line).trim());
                socket.write_all(format!("{answer}\r\n").as_bytes())?;
                if bench.faults().odd {
                    socket.write_all(b"echo:busy: processing\r\n\xff\xfe\r\nM27 abc\r\nT:x /y\r\n")?;
                }
            }
        }
    })?;
    let http = bench.tcp(ports.next(), |mut socket, bench| {
        http::serve(&mut socket, bench, |r| {
            if r.path != "/upload" {
                return Ok(Some(Reply::empty(404)));
            }
            let (name, size) = (r.arg("X-Filename").unwrap_or_default().to_owned(), r.size);
            if bench.faults().full {
                return Ok(Some(Reply::json(200, &json!({"err": 1, "msg": "no card"}))));
            }
            let Some(file) = super::take_file(&mut r.line, size, bench)? else { return Ok(None) };
            bench.machine().files.insert(name, file);
            Ok(Some(Reply::json(200, &json!({"err": 0}))))
        })
    })?;
    Ok(Standin::new("mks", Family::Mks, bench, json!({"ports": {"console": console, "http": http}})))
}

pub fn esp3d(mut ports: Ports) -> io::Result<Standin> {
    let bench = Bench::new();
    let port = bench.tcp(ports.next(), |mut socket, bench| {
        http::serve(&mut socket, bench, |r| match r.path.as_str() {
            "/command" => {
                let line = r.arg("plain").unwrap_or_default();
                if line == "[ESP800]" {
                    return Ok(Some(Reply::new(200, "text/plain", "FW version: 2.1.1 # FW target:marlin # FW HW:Direct SD")));
                }
                Ok(Some(Reply::new(200, "text/plain", marlin(bench, line))))
            }
            "/upload_serial" => {
                let Some(form) = r.form(bench)? else { return Ok(None) };
                let Some((_, name, file)) = form.file else { return Ok(Some(Reply::empty(400))) };
                assert!(name.len() <= 12 && name.split('.').next().is_some_and(|s| s.len() <= 8), "longer names crash the printer");
                bench.machine().files.insert(name, file);
                Ok(Some(Reply::json(200, &json!({"status": "ok"}))))
            }
            _ => Ok(Some(Reply::empty(404))),
        })
    })?;
    Ok(Standin::new("esp3d", Family::Esp3d, bench, json!({"address": format!("127.0.0.1:{port}")})))
}
