//! A print station with simulated printers, for trying the page. No real printer is ever contacted.
//!
//! usage: try-station PAGE [PORT] [NAME of a simulated printer...]     PAGE: the origin of the page, https://localhost:8443
//! Reads lines: `code` (a new code), `yes`, `no` (the tap on the station), `off`, `on`, `state`, `quit`

use printers::hub::{Config as HubConfig, Hub};
use printers::standin::Standin;
use serde_json::{Value, json};
use station::server::{Config, Station};
use std::io::BufRead;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let page = args.first().expect("which page?").clone();
    let port: u16 = args.get(1).map_or(station::wire::PORT, |p| p.parse().expect("a port"));
    let names: Vec<_> = if args.len() > 2 { args[2..].to_vec() } else { vec!["bambu-a1".into(), "creality-k2".into(), "moonraker".into()] };
    let printers: Vec<_> = names.iter().map(|n| Standin::start(n, 0).expect("a simulated printer")).collect();
    let hub = Arc::new(Hub::new(HubConfig::default(), Box::new(|_, _| {}), Box::new(|_, _| {})));
    let folder = std::env::temp_dir().join(format!("try-station-{}", std::process::id()));
    let config = Config {
        origins: vec![page.clone()],
        page: Some(format!("{page}/")),
        folder: folder.clone(),
        browsers: Vec::new(),
        largest: 1 << 30,
    };
    let tell = |kind: &str, data: &Value| {
        // the keys stay here
        if kind == "station" {
            println!("{data}");
        }
    };
    let station = Station::new(config, Box::new(hub.clone()), Box::new(tell));
    hub.listen(Arc::new(station.ear()));
    for p in &printers {
        hub.call("printers.connect", &p.connect).expect("connected");
    }
    let call = |command: &str, args: Value| station.call(command, &args).map_err(|e| println!("{e}")).unwrap_or_default();
    let on = || call("station.start", json!({"name": "Workshop", "port": port}));
    let code = || {
        let state = call("station.code", json!({}));
        println!("code {}", state["code"]["digits"].as_str().unwrap_or("-"));
    };
    for p in &printers {
        println!("printer {} {}", p.name, p.connect["ports"]);
    }
    println!("port {}", on()["port"]);
    code();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        match line.trim() {
            "code" => code(),
            word @ ("yes" | "no") => {
                for job in
                    call("station.state", json!({}))["jobs"].as_array().into_iter().flatten().filter(|j| j["job"]["stage"] == "asking")
                {
                    call("station.answer", json!({"job": job["job"]["job"], "yes": word == "yes"}));
                }
            }
            "off" => drop(call("station.stop", json!({}))),
            "on" => drop(on()),
            "state" => println!("{}", call("station.state", json!({}))),
            "orders" => printers.iter().for_each(|p| println!("orders {} {}", p.name, json!(p.machine().orders))),
            // the printers let the page in directly, or no longer
            word @ ("allow" | "forbid") => printers.iter().for_each(|p| p.faults(|f| f.page = (word == "allow").then(|| page.clone()))),
            "quit" => break,
            _ => {}
        }
    }
    drop(station);
    let _ = std::fs::remove_dir_all(folder);
}
