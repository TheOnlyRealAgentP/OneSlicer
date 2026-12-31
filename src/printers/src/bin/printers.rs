//! A small program for trying things: one command of the app's interface, then its events, one per line.
//!
//! ```text
//! printers scan
//! printers probe 192.168.1.20
//! printers watch creality 192.168.1.20
//! printers send creality 192.168.1.20 box.gcode [start]
//! printers act creality 192.168.1.20 '{"action": "pause"}'
//! printers parts box.gcode.3mf [PLATE]      what a sliced project file says about its parts
//! printers facts box.gcode [PLATE]         time, weight and filaments of a print file
//! printers mark box.gcode marked.gcode      the file as the newest Creality printers get it
//! ```
//! Codes and keys come from the environment (`PRINTER_CODE`, `PRINTER_KEY`, `PRINTER_USER`, `PRINTER_PASSWORD`,
//! `PRINTER_SERIAL`), so that they do not stay in the history of the shell. Certificates are kept in the file named by
//! `PRINTER_TRUST`. `PRINTER_PORTS` holds other ports as JSON, for the stand-ins.

use printers::hub::{Config, Hub};
use serde_json::{Value, json};
use std::sync::mpsc::channel;
use std::time::Duration;

fn main() {
    if let Err(words) = run() {
        eprintln!("{words}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    const USAGE: &str = "printers scan | probe ADDRESS | watch FAMILY ADDRESS | send FAMILY ADDRESS FILE [start] | act FAMILY ADDRESS JSON | parts FILE [PLATE]";
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).cloned().ok_or(USAGE.to_owned());
    let env = |name: &str| std::env::var(name).unwrap_or_default();
    if args.first().is_some_and(|a| a == "parts") {
        let mut file = std::fs::File::open(arg(1)?).map_err(|e| e.to_string())?;
        let plan = printers::parts::project(&mut file, args.get(2).and_then(|p| p.parse().ok())).map_err(|e| e.to_string())?;
        println!("{}", plan.map_or(Value::Null, |p| json!({"plan": p.json(), "layers": p.layers})));
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "settings") {
        let mut file = std::fs::File::open(arg(1)?).map_err(|e| e.to_string())?;
        println!("{:#}", printers::settings_file::read(&mut file).map_err(|e| e.to_string())?.json());
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "facts") {
        let mut file = std::fs::File::open(arg(1)?).map_err(|e| e.to_string())?;
        println!("{}", printers::facts::read(&mut file, args.get(2).and_then(|p| p.parse().ok())).map_err(|e| e.to_string())?.json());
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "mark") {
        let mut from = std::fs::File::open(arg(1)?).map_err(|e| e.to_string())?;
        let to = std::fs::File::create(arg(2)?).map_err(|e| e.to_string())?;
        println!("{}", printers::marks::mark(&mut from, to).map_err(|e| e.to_string())?);
        return Ok(());
    }
    let ports: Value = serde_json::from_str(&env("PRINTER_PORTS")).unwrap_or(Value::Null);
    let (tell, told) = channel::<(String, Value)>();
    let config = Config::read(&json!({"trust_file": env("PRINTER_TRUST")}));
    let hub = Hub::new(config, Box::new(move |kind, data| drop(tell.send((kind.to_owned(), data.clone())))), Box::new(|_, _| {}));
    let call = |command: &str, args: Value| hub.call(command, &args).map_err(|e| e.to_string());
    let command = arg(0)?;
    let ends: &[&str] = match command.as_str() {
        "scan" => {
            call("printers.scan", json!({}))?;
            &["printer_scan"]
        }
        "probe" => {
            call("printers.probe", json!({"address": arg(1)?, "ports": ports}))?;
            &["printer_probe"]
        }
        "watch" | "send" | "act" => {
            call(
                "printers.connect",
                json!({"id": "printer", "family": arg(1)?, "address": arg(2)?, "code": env("PRINTER_CODE"), "key": env("PRINTER_KEY"), "user": env("PRINTER_USER"),
                    "password": env("PRINTER_PASSWORD"), "serial": env("PRINTER_SERIAL"), "ports": ports}),
            )?;
            match command.as_str() {
                "send" => {
                    call("printers.send", json!({"id": "printer", "file": arg(3)?, "start": args.get(4).is_some_and(|a| a == "start")}))?;
                    &["done", "error", "canceled"]
                }
                "act" => &["printer_reply"],
                _ => &[],
            }
        }
        _ => return Err(USAGE.into()),
    };
    let mut asked = false;
    while let Ok((kind, data)) = told.recv_timeout(Duration::from_secs(600)) {
        println!("{kind} {data}");
        let state = data["state"].as_str().unwrap_or_default();
        if kind == "printer_link" && state == "refused" {
            return Err(String::new());
        }
        if command == "act" && kind == "printer_link" && state == "online" && !asked {
            asked = true;
            let mut order: Value = serde_json::from_str(&arg(3)?).map_err(|e| e.to_string())?;
            order["id"] = json!("printer");
            call("printers.act", order)?;
        }
        if ends.contains(&kind.as_str()) || (kind == "printer_send" && ends.contains(&state)) {
            break;
        }
    }
    Ok(())
}
