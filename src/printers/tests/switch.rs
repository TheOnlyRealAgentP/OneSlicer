//! `hands::BY_HAND`, the one line that takes moving and heating out of "Device". These tests hold for both of its values.

#![cfg(feature = "standins")]

mod common;
use common::Stage;
use printers::hands::BY_HAND;
use serde_json::{Value, json};

#[test]
fn what_is_left_without_hands() {
    for name in ["moonraker", "creality-real", "bambu-h2s", "prusalink"] {
        let stage = Stage::online(name);
        let status = || stage.now()["status"].clone();
        stage.until("its state", 10, || !["offline", "unknown"].contains(&status()["state"].as_str().unwrap()));
        let can = |what: &str| status()["can"].as_array().unwrap().contains(&json!(what));
        assert_eq!(status()["by_hand"], BY_HAND);
        let page = stage.call("printers.desk", json!({"id": stage.id(), "mode": "pro"}));
        let groups: Vec<&Value> = page["groups"].as_array().unwrap().iter().map(|g| &g["id"]).collect();
        if BY_HAND {
            assert!(name == "prusalink" || can("nozzle") && groups.iter().any(|g| **g == "heat"), "{name}: {groups:?}");
            continue;
        }
        for gone in ["nozzle", "bed", "chamber", "load", "reread", "dry", "line", "offset", "flow", "emergency"] {
            assert!(!can(gone), "{name}: {gone}");
        }
        assert!(groups.iter().all(|g| **g == "fans") && page["no_stop"].is_null() && page["missing"].is_null() && page["cool"] == false, "{name}: {page}");
        // whatever is sent all the same is refused
        for order in [json!({"action": "nozzle", "degrees": 200}), json!({"action": "bed", "degrees": 60}), json!({"action": "unload"}), json!({"action": "line", "text": "G28", "yes": true})] {
            assert_eq!(stage.act(order["action"].as_str().unwrap(), order.clone())["ok"], false, "{name}: {order}");
        }
        assert_eq!(stage.printer.machine().nozzle.1, 0.0, "{name}");
        // "Move by hand" as it was before
        assert_eq!(can("move"), name == "moonraker", "{name}");
        if name == "moonraker" {
            assert_eq!(stage.act("home", json!({}))["ok"], true);
            assert_eq!(stage.act("move", json!({"axis": "X", "mm": 10}))["ok"], true);
        }
        // and what neither moves nor heats stays
        assert!(name == "prusalink" || can("fans") && can("light"), "{name}: {}", status()["can"]);
    }
}
