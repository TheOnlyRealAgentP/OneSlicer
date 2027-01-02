//! A print station with simulated printers, for trying the page. No real printer is ever contacted.
//!
//! usage: try-station PAGE [PORT] [NAME of a simulated printer...]     PAGE: the origin of the page, https://localhost:8443; several
//! in one word, with spaces between them
//! Reads lines: `code` (a new code), `yes`, `no` (the tap on the station), `off`, `on`, `state`, `slow` (prints take ten
//! minutes from now on), `times` (starts at a set time are allowed), `anyone` (what waits is for any printer that takes it),
//! `spoolman` (a simulated one with a few spools), `away` (it does not answer any more), `spools` (what is in it), `quit`

use printers::hub::{Config as HubConfig, Hub};
use printers::standin::Standin;
use serde_json::{Value, json};
use station::server::{Config, Station};
use std::io::BufRead;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let origins: Vec<String> = args.first().expect("which page?").split_whitespace().map(str::to_owned).collect();
    let page = origins.first().expect("which page?").clone();
    let port: u16 = args.get(1).map_or(station::wire::PORT, |p| p.parse().expect("a port"));
    let names: Vec<_> = if args.len() > 2 { args[2..].to_vec() } else { vec!["bambu-a1".into(), "creality-k2".into(), "moonraker".into()] };
    let printers: Vec<_> = names.iter().map(|n| Standin::start(n, 0).expect("a simulated printer")).collect();
    let folder = std::env::temp_dir().join(format!("try-station-{}", std::process::id()));
    let hub_config = HubConfig { folder: Some(folder.with_extension("prints")), ..HubConfig::default() };
    let hub = Arc::new(Hub::new(hub_config, Box::new(|_, _| {}), Box::new(|_, _| {})));
    let config = Config { origins, page: Some(format!("{page}/")), folder: folder.clone(), browsers: Vec::new(), largest: 1 << 30 };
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
    let on = || call("station.start", json!({"name": "Workshop", "version": "0.0.1", "port": port}));
    let code = || {
        let state = call("station.code", json!({}));
        println!("code {}", state["code"]["digits"].as_str().unwrap_or("-"));
    };
    for p in &printers {
        println!("printer {} {}", p.name, p.connect["ports"]);
    }
    println!("port {}", on()["port"]);
    code();
    let mut shelf = None;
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
            "camera" => drop(call("station.camera", json!({"camera": true}))),
            "hands" => drop(call("station.hands", json!({"hands": true}))),
            "state" => println!("{}", call("station.state", json!({}))),
            "orders" => printers.iter().for_each(|p| println!("orders {} {}", p.name, json!(p.machine().orders))),
            // the printers let the page in directly, or no longer
            word @ ("allow" | "forbid") => printers.iter().for_each(|p| p.faults(|f| f.page = (word == "allow").then(|| page.clone()))),
            // before each test: nothing prints any more; then so many seconds for a print
            "calm" => printers.iter().for_each(|p| {
                let mut m = p.machine();
                (m.doing, m.print_time) = (printers::standin::Doing::Idle, std::time::Duration::from_secs(6));
            }),
            word if word.strip_prefix("pace ").is_some_and(|s| s.parse::<u64>().is_ok()) => {
                let time = std::time::Duration::from_secs(word[5..].parse().unwrap());
                printers.iter().for_each(|p| p.machine().print_time = time);
            }
            "slow" => printers.iter().for_each(|p| p.machine().print_time = std::time::Duration::from_secs(600)),
            "times" => drop(hub.call("printers.queue_times", &json!({"on": true}))),
            // what waits is for any printer that takes it, as after its own was taken off the station
            "anyone" => {
                let all = hub.call("printers.queue", &json!({})).unwrap_or_default();
                for waiting in all["waiting"].as_array().into_iter().flatten() {
                    hub.call("printers.queue_change", &json!({"id": waiting["id"], "printer": ""})).expect("a waiting print");
                }
            }
            "spoolman" => {
                let new = printers::standin::spoolman::Spoolman::start(0).expect("a simulated Spoolman");
                {
                    let mut store = new.store();
                    for (name, material, color) in
                        [("Galaxy black", "PLA", "1D1D22"), ("Signal red", "PETG", "D32F2F"), ("Natural", "TPU", "E8E4D8")]
                    {
                        let filament = json!({"name": name, "material": material, "color_hex": color, "weight": 1000, "spool_weight": 200, "price": 21.5, "density": 1.24, "diameter": 1.75, "vendor": {"name": "Good Filament"}});
                        let id = store.answer("POST", "/v1/filament", &[], &filament).1["id"].clone();
                        store.answer("POST", "/v1/spool", &[], &json!({"filament_id": id, "remaining_weight": 640, "location": "Shelf 2"}));
                    }
                }
                hub.call("printers.spoolman_set", &json!({"address": new.address})).expect("an address");
                // those with Klipper report to it by themselves from their next connection on
                printers.iter().for_each(|p| p.machine().shelf = Some(new.shelf.clone()));
                println!("spoolman {}", new.address);
                shelf = Some(new);
            }
            "away" => drop(shelf.as_ref().inspect(|s| s.store().down = true)),
            "spools" => {
                let all = shelf.as_ref().map(|s| s.store().answer("GET", "/v1/spool", &[], &Value::Null).1).unwrap_or_default();
                println!("spools {all}");
            }
            "quit" => break,
            _ => {}
        }
    }
    drop(station);
    let _ = std::fs::remove_dir_all(folder.with_extension("prints"));
    let _ = std::fs::remove_dir_all(folder);
}
