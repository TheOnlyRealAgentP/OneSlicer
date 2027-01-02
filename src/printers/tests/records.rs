//! What lies on a printer, only read.

mod common;

use common::Stage;
use serde_json::{Value, json};

fn records(stage: &Stage) -> Value {
    let job = stage.call("printers.records", json!({"id": stage.id()}))["job"].clone();
    let mut out = Value::Null;
    for _ in 0..400 {
        let log = stage.log.lock().unwrap();
        if let Some((_, v)) = log.iter().find(|(k, v)| k == "printer_records" && v["job"] == job) {
            out = v.clone();
            break;
        }
        drop(log);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    out
}

#[test]
fn a_k2_tells_files_prints_and_films() {
    let stage = Stage::online("creality-real");
    stage.printer.machine().files.insert("box.gcode".into(), vec![0; 1234]);
    let before = stage.printer.machine().orders.len();
    let all = records(&stage);
    assert_eq!((&all["files"][0]["name"], &all["files"][0]["bytes"]), (&json!("box.gcode"), &json!(1234)), "{all}");
    let prints: Vec<_> = all["prints"].as_array().unwrap().iter().map(|p| (p["name"].as_str().unwrap(), p["finished"].as_bool(), p["seconds"].as_u64())).collect();
    assert_eq!(prints, [("second.gcode", Some(false), Some(61)), ("first.gcode", Some(true), Some(5771))], "the newest first");
    assert_eq!((&all["films"][0]["name"], &all["films"][0]["seconds"]), (&json!("first.gcode"), &json!(11)));
    assert_eq!(stage.printer.machine().orders.len(), before, "nothing was ordered");
    assert!(stage.now()["status"]["can"].as_array().unwrap().contains(&json!("records")));
}

#[test]
fn klipper_tells_what_is_switched_on() {
    let stage = Stage::online("moonraker");
    stage.printer.machine().files.insert("box.gcode".into(), vec![0; 5]);
    let all = records(&stage);
    assert_eq!((&all["files"][0]["name"], &all["prints"][0]["name"], &all["prints"][0]["finished"]), (&json!("box.gcode"), &json!("part.gcode"), &json!(false)), "{all}");
    assert_eq!(all["films"], Value::Null, "without the plug-in there is no list, not an empty one");
}

/// Old software tells the names and no more; others can't at all.
#[test]
fn old_ones_and_others() {
    let stage = Stage::online("creality-k1c");
    stage.printer.machine().files.insert("a b.gcode".into(), vec![0; 5]);
    let all = records(&stage);
    assert_eq!((&all["files"][0]["name"], &all["prints"], &all["films"]), (&json!("a b.gcode"), &Value::Null, &Value::Null), "{all}");
    let other = Stage::online("bambu-a1");
    assert!(records(&other)["error"]["text"].is_string() && !other.now()["status"]["can"].as_array().unwrap().contains(&json!("records")));
}
