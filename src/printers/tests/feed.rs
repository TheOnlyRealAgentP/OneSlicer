//! Filament by hand with simulated printers: in, out, and the tag once more. They take their time, and stay hot afterwards.

mod common;

use common::Stage;
use serde_json::{Value, json};

fn status(stage: &Stage) -> Value {
    stage.now()["status"].clone()
}

fn can(stage: &Stage, what: &str) -> bool {
    status(stage)["can"].as_array().unwrap().contains(&json!(what))
}

fn slot(stage: &Stage, id: &str) -> Value {
    status(stage)["slots"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap_or_else(|| panic!("no slot {id}")).clone()
}

fn says(stage: &Stage, action: &str, slot: &str, text: &str) {
    let answer = stage.act(action, json!({"slot": slot}));
    assert!(answer["ok"] == false && answer["error"]["text"].as_str().unwrap().contains(text), "{action} {slot}: {answer}");
}

fn orders(stage: &Stage, word: &str) -> Vec<Value> {
    stage.printer.machine().orders.iter().filter_map(|o| if o["command"] == word { Some(o.clone()) } else { o.get(word).cloned() }).collect()
}

#[test]
fn a_cfs_in_and_out() {
    let stage = Stage::online("creality-real");
    stage.until("its slots", 5, || can(&stage, "load") && can(&stage, "reread"));
    says(&stage, "unload", "", "Nothing is loaded.");
    says(&stage, "load", "0-0", "spool holder");
    assert_eq!(stage.act("load", json!({"slot": "1-0"}))["ok"], true);
    assert_eq!((&status(&stage)["state"], &status(&stage)["stage"]), (&json!("busy"), &json!("Loading filament")));
    // nothing else meanwhile
    for (action, more) in [("load", json!({"slot": "1-1"})), ("move", json!({"axis": "X", "mm": 1})), ("home", json!({}))] {
        assert_eq!(stage.act(action, more)["ok"], false, "{action}");
    }
    stage.until("it is in", 8, || slot(&stage, "1-0")["active"] == true && status(&stage)["state"] == "idle");
    assert_eq!(orders(&stage, "feedInOrOut"), [json!({"boxId": 1, "materialId": 0, "isFeed": 1})]);
    // what stays hot because of this is watched like any other heat from here
    assert!(status(&stage)["nozzles"][0]["target"] == 220.0 && status(&stage)["warm"].is_u64(), "{}", status(&stage));
    says(&stage, "load", "1-0", "loaded already");
    says(&stage, "load", "1-1", "First unload 1A.");
    says(&stage, "reread", "1-1", "First unload 1A.");
    assert_eq!(stage.act("unload", json!({}))["ok"], true);
    assert_eq!(status(&stage)["stage"], "Unloading filament");
    stage.until("it is out", 8, || slot(&stage, "1-0")["active"] == false && status(&stage)["state"] == "idle");
    assert_eq!(orders(&stage, "feedInOrOut")[1], json!({"boxId": 1, "materialId": 0, "isFeed": 0}));
    assert_eq!(stage.act("reread", json!({"slot": "1-3"}))["ok"], true);
    assert_eq!(orders(&stage, "refreshBox"), [json!({"boxId": 1, "materialId": 3})]);
}

#[test]
fn an_ams_in_and_out() {
    let stage = Stage::online("bambu-h2s");
    stage.until("its slots", 5, || can(&stage, "load"));
    assert_eq!(stage.act("load", json!({"slot": "1"}))["ok"], true);
    stage.until("it is in", 8, || slot(&stage, "1")["active"] == true && status(&stage)["state"] == "idle");
    let first = orders(&stage, "ams_change_filament")[0].clone();
    assert_eq!((&first["ams_id"], &first["slot_id"], &first["target"]), (&json!(0), &json!(1), &json!(1)));
    // it changes by itself: another one without unloading, also out of a unit with one slot
    let other = status(&stage)["slots"].as_array().unwrap().iter().filter(|s| s["active"] == false && s["external"] == false && s["filled"] == true).map(|s| s["id"].as_str().unwrap().to_owned()).last().unwrap();
    assert_eq!(stage.act("load", json!({"slot": other}))["ok"], true);
    stage.until("the other one is in", 8, || slot(&stage, &other)["active"] == true && status(&stage)["state"] == "idle");
    assert_eq!(stage.act("unload", json!({}))["ok"], true);
    stage.until("it is out", 8, || slot(&stage, &other)["active"] == false && status(&stage)["state"] == "idle");
    let last = orders(&stage, "ams_change_filament").pop().unwrap();
    assert_eq!((&last["slot_id"], &last["target"]), (&json!(255), &json!(255)));
    assert_eq!(stage.act("reread", json!({"slot": "1"}))["ok"], true);
    assert_eq!(orders(&stage, "ams_get_rfid").len(), 1);
}

#[test]
fn not_under_a_print_and_not_without_a_slot() {
    for kind in ["creality-real", "bambu-h2s"] {
        let stage = Stage::online(kind);
        stage.until("its slots", 5, || can(&stage, "load"));
        for bad in [json!({}), json!({"slot": ""}), json!({"slot": "99-99"}), json!({"slot": 1})] {
            let mut args = bad.clone();
            (args["id"], args["action"]) = (json!(stage.id()), json!("load"));
            let refused = stage.hub.call("printers.act", &args).is_err() || stage.act("load", bad.clone())["ok"] == false;
            assert!(refused, "{kind} {bad}");
        }
        stage.printer.machine().file = "a.gcode".into();
        stage.printer.machine().doing = printers::standin::Doing::Paused;
        stage.until("a print", 5, || status(&stage)["state"] == "paused");
        let before = stage.printer.machine().orders.len();
        for (action, more) in [("load", json!({"slot": "1"})), ("unload", json!({})), ("reread", json!({"slot": "1"}))] {
            assert_eq!(stage.act(action, more)["ok"], false, "{kind} {action}");
        }
        assert_eq!(stage.printer.machine().orders.len(), before);
    }
    // these have no slots, or nobody knows the order
    for kind in ["moonraker", "prusalink", "creality-k1c"] {
        assert!(!can(&Stage::online(kind), "load"), "{kind}");
    }
}

/// The third spool of this one has no temperatures.
#[test]
fn nobody_guesses_how_hot() {
    let stage = Stage::online("bambu-p2s");
    stage.until("its slots", 5, || can(&stage, "load"));
    says(&stage, "load", "2", "how hot this filament has to be");
    assert!(orders(&stage, "ams_change_filament").is_empty());
    assert_eq!(stage.act("load", json!({"slot": "0"}))["ok"], true);
    assert_eq!(orders(&stage, "ams_change_filament")[0]["tar_temp"], 215);
}

#[test]
fn an_ams_ht_dries() {
    let stage = Stage::online("bambu-h2s");
    stage.until("its slots", 5, || can(&stage, "dry"));
    let unit = slot(&stage, "128")["unit"].as_str().unwrap().to_owned();
    let of = |stage: &Stage| status(stage)["units"].as_array().unwrap().iter().find(|u| u["label"] == json!(unit)).unwrap().clone();
    let page = stage.call("printers.desk", json!({"id": stage.id(), "mode": "intermediate"}));
    let mine = page["dry"].as_array().unwrap().iter().find(|d| d["unit"] == json!(unit)).unwrap().clone();
    assert_eq!(mine["line"], "85 °C for 12 h", "{page}");
    assert_eq!(stage.act("dry", json!({"unit": unit, "on": true}))["ok"], true);
    assert_eq!((&of(&stage)["drying"], &of(&stage)["dry_left"]), (&json!(true), &json!(720)));
    let order = orders(&stage, "ams_filament_drying")[0].clone();
    assert_eq!((&order["ams_id"], &order["mode"], &order["temp"], &order["duration"], &order["filament"]), (&json!(128), &json!(1), &json!(85), &json!(12), &json!("PA-CF")));
    assert_eq!(stage.act("dry", json!({"unit": unit, "on": false}))["ok"], true);
    assert_eq!(of(&stage)["drying"], false);
    // not while it is in the nozzle, nor a unit that is not there; and these can't
    assert_eq!(stage.act("load", json!({"slot": "128"}))["ok"], true);
    stage.until("it is in", 8, || slot(&stage, "128")["active"] == true && status(&stage)["state"] == "idle");
    let no = stage.act("dry", json!({"unit": unit, "on": true}));
    assert!(no["error"]["text"].as_str().unwrap().starts_with("First unload"), "{no}");
    assert_eq!(stage.act("dry", json!({"unit": "AMS 9", "on": true}))["ok"], false);
    for kind in ["creality-real", "bambu-a1", "moonraker"] {
        assert!(!can(&Stage::online(kind), "dry"), "{kind}");
    }
}

/// It says yes and does nothing: then nobody is told that it is done.
#[test]
fn nothing_moves() {
    let stage = Stage::online("creality-real");
    stage.until("its slots", 5, || can(&stage, "load"));
    stage.printer.faults(|f| f.ignore_orders = true);
    says(&stage, "load", "1-0", "has not confirmed this");
}
