//! "Put into slot" with the simulated K2 Plus, which does it as the real one did on 2027-01-01.

mod common;

use common::Stage;
use printers::standin::Doing;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const SLOT: &str = "1-3";

fn spool(id: &str, brand: &str, name: &str, color: &str) -> Value {
    json!({"id": id, "brand": brand, "name": name, "material": "PLA", "color": color, "preset": format!("{name} @K2 Plus-all")})
}

fn matte() -> Value {
    spool("s1", "Polymaker", "Panchroma PLA Matte", "#2060FF")
}

fn terra() -> Value {
    spool("s2", "Polymaker", "PolyTerra PLA", "#112233")
}

fn stage() -> Stage {
    let stage = Stage::online("creality-real");
    stage.until("its slots", 5, || stage.now()["status"]["slots"].as_array().is_some_and(|s| s.len() == 5));
    stage
}

fn run(stage: &Stage, command: &str, more: Value) -> Value {
    let mut args = json!({"id": stage.id(), "slot": SLOT});
    for (key, value) in more.as_object().unwrap() {
        args[key] = value.clone();
    }
    let job = stage.call(command, args);
    stage.event("printer_fill", &job, |_| true)
}

fn slot(stage: &Stage) -> Value {
    stage.now()["status"]["slots"].as_array().unwrap().iter().find(|s| s["id"] == SLOT).unwrap().clone()
}

fn orders(stage: &Stage) -> Vec<Value> {
    stage.printer.machine().orders.iter().filter_map(|o| o.get("modifyMaterial").cloned()).collect()
}

#[test]
fn a_spool_the_printer_knows() {
    let stage = stage();
    let before = slot(&stage);
    let others =
        || -> Vec<Value> { stage.now()["status"]["slots"].as_array().unwrap().iter().filter(|s| s["id"] != SLOT).cloned().collect() };
    let rest = others();
    let start = Instant::now();
    let out = run(&stage, "printers.fill", json!({"spool": matte()}));
    assert_eq!(
        (&out["state"], &out["text"], &out["back"]),
        (&json!("done"), &json!("Slot 1D is now Polymaker Panchroma PLA Matte."), &json!(true)),
        "{out}"
    );
    assert!(start.elapsed() < Duration::from_secs(3), "{:?}", start.elapsed());
    // word for word what a real K2 Plus has taken
    let want = json!({"boxId": 1, "id": 3, "rfid": "P1003", "type": "PLA", "vendor": "Polymaker", "name": "Panchroma PLA Matte",
        "color": "#02060ff", "minTemp": 190.000_000_01, "maxTemp": 230.000_000_01, "pressure": 0.04});
    assert_eq!(orders(&stage), [want]);
    let now = slot(&stage);
    assert_eq!((&now["name"], &now["brand"], &now["colors"][0]), (&json!("Panchroma PLA Matte"), &json!("Polymaker"), &json!("#2060FF")));
    assert_eq!(now["mine"]["spool"], "s1", "{now}");
    assert_eq!(others(), rest);
    // the same again is there already
    assert_eq!(run(&stage, "printers.fill", json!({"spool": matte()}))["state"], "done");
    assert_eq!(orders(&stage).len(), 1);

    let out = run(&stage, "printers.fill_back", json!({}));
    assert_eq!((&out["state"], &out["text"]), (&json!("done"), &json!("Slot 1D is as it was before: Generic PLA.")), "{out}");
    assert_eq!(slot(&stage), before);
    assert_eq!(run(&stage, "printers.fill_back", json!({}))["state"], "error");
}

#[test]
fn one_it_does_not_know_is_asked_and_keeps_its_own_preset() {
    let stage = stage();
    let out = run(&stage, "printers.fill", json!({"spool": terra()}));
    assert_eq!((&out["state"], &out["number"], &out["name"]), (&json!("ask"), &json!("00001"), &json!("Generic PLA")), "{out}");
    assert!(out["lines"][0].as_str().unwrap().contains("Polymaker PolyTerra PLA"));
    assert!(orders(&stage).is_empty());
    // a yes to something else is none
    assert_eq!(run(&stage, "printers.fill", json!({"spool": terra(), "yes": "P1003"}))["state"], "ask");
    let out = run(&stage, "printers.fill", json!({"spool": terra(), "yes": "00001"}));
    assert_eq!(out["text"], "Slot 1D is now Generic PLA at the printer. OneSlicer slices it as Polymaker PolyTerra PLA.", "{out}");
    assert_eq!(slot(&stage)["name"], "Generic PLA");
    // what is sliced comes from the spool, not from the printer
    let list = |names: &[&str]| -> Vec<Value> { names.iter().map(|n| json!({"name": n, "material": "PLA"})).collect() };
    let take = |on: &[&str], off: &[&str]| {
        let out = stage.call("printers.presets", json!({"id": stage.id(), "presets": list(on), "hidden": list(off)}));
        out.as_array().unwrap().iter().find(|s| s["id"] == SLOT).unwrap().clone()
    };
    let (plain, own) = ("Generic PLA @K2 Plus-all", "PolyTerra PLA @K2 Plus-all");
    let taken = take(&[plain], &[own]);
    assert_eq!(
        (&taken["preset"], &taken["fresh"], &taken["name"], &taken["spool"]),
        (&json!(own), &json!(true), &json!("PolyTerra PLA"), &json!("s2"))
    );
    assert_eq!(take(&[plain, own], &[])["fresh"], false);
    // after a change of the printer's presets there may be none of this name
    assert_eq!(take(&[plain], &[])["preset"], plain);
}

#[test]
fn not_while_it_prints_and_not_into_an_empty_slot() {
    let stage = stage();
    let can = |stage: &Stage| stage.now()["status"]["can"].as_array().unwrap().contains(&json!("fill"));
    assert!(can(&stage));
    stage.printer.machine().doing = Doing::Printing;
    stage.printer.machine().file = "a.gcode".into();
    stage.until("a print", 5, || stage.now()["status"]["state"] == "printing" || stage.now()["status"]["state"] == "preparing");
    assert!(!can(&stage));
    let out = run(&stage, "printers.fill", json!({"spool": matte()}));
    assert_eq!((&out["state"], &out["error"]["kind"]), (&json!("error"), &json!("busy")), "{out}");
    stage.printer.machine().doing = Doing::Finished;
    stage.until("its end", 5, || can(&stage));
    stage.printer.machine().written.insert((1, 3), json!({"state": 0}));
    stage.act("refresh", json!({}));
    stage.until("an empty slot", 5, || slot(&stage)["filled"] == false);
    let out = run(&stage, "printers.fill", json!({"spool": matte()}));
    assert_eq!(out["error"]["text"], "The printer sees no filament in slot 1D.", "{out}");
    assert!(orders(&stage).is_empty());
}

#[test]
fn a_tag_is_not_written_over_without_a_question() {
    let stage = stage();
    stage.printer.machine().written.insert((1, 3), json!({"state": 2, "vendor": "Creality", "name": "Hyper PLA", "rfid": "01001"}));
    stage.act("refresh", json!({}));
    stage.until("the tag", 5, || slot(&stage)["name"] == "Hyper PLA");
    let out = run(&stage, "printers.fill", json!({"spool": matte()}));
    assert_eq!(out["state"], "ask", "{out}");
    assert!(out["lines"][0].as_str().unwrap().starts_with("The printer has read a tag in slot 1D: Creality Hyper PLA."));
    assert!(orders(&stage).is_empty());
    assert_eq!(run(&stage, "printers.fill", json!({"spool": matte(), "yes": "P1003"}))["state"], "done");
}

#[test]
fn a_printer_that_takes_it_and_does_nothing() {
    let stage = stage();
    stage.printer.faults(|f| f.ignore_orders = true);
    let out = run(&stage, "printers.fill", json!({"spool": matte()}));
    assert_eq!((&out["state"], &out["error"]["text"]), (&json!("error"), &json!("The printer has not confirmed this.")), "{out}");
    assert_eq!((&slot(&stage)["mine"], &slot(&stage)["lost"]), (&Value::Null, &Value::Null));
}

/// The color a printer shows is its own word, as the name is.
#[test]
fn a_printer_with_few_colors() {
    let stage = stage();
    stage.printer.faults(|f| f.few_colors = true);
    let odd = spool("s1", "Polymaker", "Panchroma PLA Matte", "#2367FA");
    assert_eq!(run(&stage, "printers.fill", json!({"spool": odd}))["state"], "done");
    assert_eq!(run(&stage, "printers.fill", json!({"spool": odd}))["state"], "done");
    assert_eq!(orders(&stage).len(), 1);
    let now = slot(&stage);
    assert_eq!((&now["colors"][0], &now["mine"]["color"], &now["lost"]), (&json!("#2060F0"), &json!("#2367FA"), &Value::Null), "{now}");
    assert_eq!(run(&stage, "printers.fill_back", json!({}))["state"], "done");
}

#[test]
fn what_it_forgot_is_noticed_and_can_be_put_there_again() {
    let stage = stage();
    assert_eq!(run(&stage, "printers.fill", json!({"spool": matte()}))["state"], "done");
    // switched off and on
    stage.printer.machine().written.clear();
    stage.call("printers.disconnect", json!({"id": stage.id()}));
    stage.connect();
    stage.until("its slots", 10, || stage.now()["status"]["slots"].as_array().is_some_and(|s| s.len() == 5));
    let now = slot(&stage);
    assert_eq!((&now["mine"], &now["lost"]["title"]), (&Value::Null, &json!("Polymaker Panchroma PLA Matte")), "{now}");
    let out = run(&stage, "printers.fill_back", json!({}));
    assert_eq!(out["error"]["text"], "Somebody has changed slot 1D since then.", "{out}");
    assert_eq!(run(&stage, "printers.fill_again", json!({}))["text"], "Slot 1D is Polymaker Panchroma PLA Matte again.");
    assert_eq!(slot(&stage)["mine"]["spool"], "s1");
    // or a person leaves it as it is
    stage.printer.machine().written.clear();
    stage.act("refresh", json!({}));
    stage.until("the old one", 5, || slot(&stage)["lost"].is_object());
    assert_eq!(stage.call("printers.fill_forget", json!({"id": stage.id(), "slot": SLOT})), true);
    assert_eq!(slot(&stage)["lost"], Value::Null);
}

/// A phone reads the tag of a spool, and what stands on it goes into the slot.
#[test]
fn from_a_tag_into_the_slot() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let stage = stage();
    let text = br##"{"protocol": "openspool", "version": "1.0", "type": "PLA", "subtype": "Panchroma Matte", "color_hex": "2060FF", "brand": "Polymaker", "min_temp": "190", "max_temp": "230"}"##;
    let mut message = vec![0xD2, 16, text.len() as u8];
    message.extend(b"application/json");
    message.extend(text);
    let tag = stage.call("printers.tag", json!({"message": STANDARD.encode(&message)}));
    assert_eq!((&tag["format"], &tag["brand"], &tag["colors"][0]), (&json!("OpenSpool"), &json!("Polymaker"), &json!("#2060FF")));
    let spool = json!({"id": "t", "brand": tag["brand"], "name": tag["name"], "material": tag["material"], "color": tag["colors"][0]});
    assert_eq!(run(&stage, "printers.fill", json!({"spool": spool}))["text"], "Slot 1D is now Polymaker Panchroma Matte.");
    for nothing in [json!({}), json!({"message": "%%"}), json!({"memory": ""}), json!({"memory": STANDARD.encode([0; 200])})] {
        assert_eq!(stage.call("printers.tag", nothing), Value::Null);
    }
}

#[test]
fn what_is_wrong_in_the_question() {
    let stage = stage();
    let no = |command: &str, args: Value| stage.hub.call(command, &args).unwrap_err();
    let id = stage.id();
    for args in [
        json!({"id": id, "spool": matte()}),
        json!({"id": id, "slot": SLOT}),
        json!({"id": id, "slot": SLOT, "spool": {"material": "PLA"}}),
        json!({"id": id, "slot": SLOT, "spool": {"color": "#FFFFFF"}}),
    ] {
        assert_eq!(no("printers.fill", args.clone()).kind, printers::Kind::Argument, "{args}");
    }
    assert_eq!(no("printers.fill_what", json!({"id": id, "slot": SLOT})).kind, printers::Kind::Argument);
    for other in ["9-9", "ext", "1", "1-3-5", "../x"] {
        let job = stage.call("printers.fill", json!({"id": id, "slot": other, "spool": matte()}));
        assert_eq!(stage.event("printer_fill", &job, |_| true)["error"]["kind"], "not_found", "{other}");
    }
    // never by the plain way for orders
    assert!(stage.hub.call("printers.act", &json!({"id": id, "action": "fill", "slot": SLOT})).is_err());
    assert!(orders(&stage).is_empty());
}
