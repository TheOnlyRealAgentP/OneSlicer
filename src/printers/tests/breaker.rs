//! Somebody who wants to break "Device": faults that the second reading found (kernel, 2027-01-01). Each test says what should be true.
#![cfg(feature = "standins")]

mod common;
use common::Stage;
use printers::standin::Doing;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

fn status(stage: &Stage) -> Value {
    stage.now()["status"].clone()
}
fn wish(stage: &Stage, action: &str, mut more: Value) -> Value {
    more["id"] = json!(stage.id());
    more["action"] = json!(action);
    stage.call("printers.act", more)
}

#[test]
fn a1_emergency_while_it_homes() {
    let stage = Stage::online("moonraker");
    stage.printer.machine().behind = 8000;
    wish(&stage, "home", json!({}));
    std::thread::sleep(Duration::from_millis(500));
    let begun = Instant::now();
    wish(&stage, "emergency", json!({}));
    stage.until("the stop", 20, || stage.printer.machine().hands.dead);
    assert!(begun.elapsed() < Duration::from_secs(1), "stopped only after {:?}", begun.elapsed());
}

#[test]
fn a2_heat_whose_answer_comes_late_is_watched() {
    let stage = Stage::online("moonraker");
    stage.printer.machine().behind = 5000;
    let said = stage.act("nozzle", json!({"degrees": 200}));
    assert_eq!(said["ok"], false, "{said}");
    stage.link("online");
    stage.until("the heat", 20, || status(&stage)["nozzles"][0]["target"] == 200.0);
    assert!(!status(&stage)["warm"].is_null(), "hot, ordered from here, and nobody watches: {said}");
}

#[test]
fn a3_the_order_to_cool_gets_lost_once() {
    let stage = Stage::online("moonraker");
    stage.call("printers.heat_off", json!({"minutes": 0.05}));
    stage.act("nozzle", json!({"degrees": 200}));
    stage.printer.machine().lose = true;
    stage.until("a try", 25, || stage.printer.machine().lost > 0);
    stage.printer.machine().lose = false;
    stage.link("online");
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end && stage.printer.machine().nozzle.1 > 0.0 {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(stage.printer.machine().nozzle.1, 0.0, "the connection is back for 30 s and it is still hot");
}

#[test]
fn a4_the_connection_breaks_while_hot() {
    for kind in ["moonraker", "creality-real", "bambu-a1"] {
        let stage = Stage::online(kind);
        stage.until("its hands", 5, || status(&stage)["can"].as_array().unwrap().contains(&json!("nozzle")));
        assert_eq!(stage.act("bed", json!({"degrees": 55}))["ok"], true, "{kind}");
        stage.until("the heat", 5, || status(&stage)["bed"]["target"] == 55.0);
        // longer than the first moment
        std::thread::sleep(Duration::from_secs(16));
        assert!(!status(&stage)["warm"].is_null(), "{kind} before");
        for _ in 0..3 {
            stage.printer.cut();
            std::thread::sleep(Duration::from_millis(700));
            stage.link("online");
            stage.until("the heat again", 5, || status(&stage)["bed"]["target"] == 55.0);
        }
        assert!(!status(&stage)["warm"].is_null(), "{kind}: forgotten with the connection");
    }
}

#[test]
fn a5_a_typed_line_that_heats_is_watched() {
    let stage = Stage::online("moonraker");
    assert_eq!(stage.act("line", json!({"text": "M104 S200", "yes": true}))["ok"], true);
    stage.until("the heat", 5, || status(&stage)["nozzles"][0]["target"] == 200.0);
    assert!(!status(&stage)["warm"].is_null(), "heat from here that never goes off");
}

#[test]
fn a6_touches_during_homing_all_come_later() {
    let stage = Stage::online("moonraker");
    stage.act("home", json!({}));
    stage.printer.machine().behind = 2500;
    wish(&stage, "home", json!({}));
    std::thread::sleep(Duration::from_millis(200));
    for _ in 0..4 {
        wish(&stage, "move", json!({"axis": "X", "mm": 10}));
    }
    std::thread::sleep(Duration::from_secs(14));
    let moved = stage.printer.machine().hands.at[0] - 175.0;
    assert!(moved < 0.01, "moved by {moved} mm up to 12 s after somebody touched it");
}

#[test]
fn a7_a_print_that_is_no_file_of_the_printer() {
    let stage = Stage::online("moonraker");
    stage.act("home", json!({}));
    for (doing, word) in [(Doing::Idle, "standby"), (Doing::Finished, "complete"), (Doing::Stopped, "cancelled")] {
        stage.printer.machine().doing = doing;
        stage.printer.machine().foreign = true;
        std::thread::sleep(Duration::from_millis(600));
        let said = stage.act("move", json!({"axis": "X", "mm": 1}));
        assert_eq!(said["ok"], false, "moves in the middle of a print from OctoPrint when its last own print is {word}; state {}", status(&stage)["state"]);
        stage.printer.machine().foreign = false;
    }
}

#[test]
fn a8_the_printer_is_removed_while_hot() {
    let stage = Stage::online("moonraker");
    stage.act("nozzle", json!({"degrees": 200}));
    stage.until("the heat", 5, || status(&stage)["nozzles"][0]["target"] == 200.0);
    stage.call("printers.disconnect", json!({"id": stage.id()}));
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(stage.printer.machine().nozzle.1, 0.0, "nobody can switch it off from here any more, and nobody was told");
}

#[test]
fn a9_the_height_is_tuned_without_a_print() {
    let stage = Stage::online("moonraker");
    stage.act("home", json!({}));
    stage.until("home", 5, || status(&stage)["axes"]["at"][2] == 10.0);
    assert_eq!(stage.act("move", json!({"axis": "Z", "mm": -10}))["ok"], true);
    for _ in 0..5 {
        stage.act("offset", json!({"mm": -0.1}));
    }
    let offset = stage.printer.machine().hands.offset;
    assert!(offset > -0.01, "the nozzle stands on the plate and was pressed {offset} mm into it");
}

#[test]
fn b1_the_height_while_it_prints_has_an_end_near_the_plate() {
    let stage = Stage::online("moonraker");
    stage.printer.machine().file = "a.gcode".into();
    stage.printer.machine().doing = Doing::Printing;
    stage.until("a print", 5, || status(&stage)["state"] == "printing");
    for _ in 0..40 {
        stage.act("offset", json!({"mm": -0.1}));
    }
    let offset = stage.printer.machine().hands.offset;
    assert!(offset > -1.0, "a first layer of 0.2 mm and the nozzle {offset} mm lower");
}

#[test]
fn b2_words_that_are_not_harmless() {
    for text in ["SET_GCODE_OFFSET Z=-2 MOVE=1", "G92 Z50", "G20", "M104 I1", "SET_HEATER_TEMPERATURE HEATER=extruder TARGET=\"250\"", "SET_PIN PIN=heater VALUE=1", "M220 S999"] {
        let said = printers::hands::effects(text);
        println!("{text}: {said:?}");
    }
    let quiet: Vec<&str> = ["SET_GCODE_OFFSET Z=-2 MOVE=1", "G92 Z50", "G20", "M104 I1", "SET_HEATER_TEMPERATURE HEATER=extruder TARGET=\"250\""]
        .into_iter().filter(|t| printers::hands::effects(t).is_empty()).collect();
    assert!(quiet.is_empty(), "sent without a question: {quiet:?}");
}

#[test]
fn b3_a_bed_of_300_degrees() {
    let mut through = Vec::new();
    for kind in ["moonraker", "creality-real", "bambu-a1"] {
        let stage = Stage::online(kind);
        stage.until("its state", 5, || status(&stage)["can"].as_array().unwrap().contains(&json!("bed")));
        let said = stage.act("bed", json!({"degrees": 300}));
        through.push(format!("{kind}: ok {} max {} target {}", said["ok"], status(&stage)["bed"]["max"], stage.printer.machine().bed.1));
    }
    println!("{through:#?}");
}

#[test]
fn b4_a_print_begins_between_the_two_homes() {
    let stage = Stage::online("creality-real");
    stage.until("its hands", 5, || status(&stage)["can"].as_array().unwrap().contains(&json!("move")));
    wish(&stage, "home", json!({}));
    stage.until("the first", 5, || stage.printer.machine().orders.iter().any(|o| o["autohome"] == "X Y"));
    std::thread::sleep(Duration::from_millis(100));
    stage.printer.machine().start("a.gcode");
    let end = Instant::now() + Duration::from_secs(6);
    while Instant::now() < end {
        let m = stage.printer.machine();
        assert!(!m.orders.iter().any(|o| o["autohome"] == "Z"), "Home Z goes out while it is {:?}", m.doing);
        drop(m);
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The cable: a print runs from the card of the printer, started at its own knob. What goes out before the first order of a person?
#[test]
fn b5_a_print_from_the_card_over_the_cable() {
    let mut m = printers::marlin::Marlin::new(0);
    let mut out = Vec::new();
    let mut say = |m: &mut printers::marlin::Marlin, t: u64, words: &str| { m.hear(words.as_bytes(), t); while let Some(b) = m.say(t) { out.extend(b); } };
    say(&mut m, 5000, "");
    say(&mut m, 5100, "FIRMWARE_NAME:Marlin 2.1.2 MACHINE_TYPE:Ender EXTRUDER_COUNT:1\nok\n");
    say(&mut m, 5200, "ok T:200.0 /200.0 B:60.0 /60.0 @:0 B@:0\n");
    m.order("G28");
    for i in 0..20u64 { say(&mut m, 5300 + i * 100, "ok\n"); }
    let text = String::from_utf8_lossy(&out).to_string();
    println!("{text}");
    assert!(text.contains("M27"), "nobody asks whether a print runs from the card: {text}");
}

/// Warmed up from here, then somebody starts a print from OctoPrint on the same Klipper.
#[test]
fn c1_the_clock_cools_a_print_it_does_not_know() {
    let stage = Stage::online("moonraker");
    stage.call("printers.heat_off", json!({"minutes": 0.1}));
    assert_eq!(stage.act("nozzle", json!({"degrees": 200}))["ok"], true);
    stage.until("the heat", 5, || status(&stage)["nozzles"][0]["target"] == 200.0);
    stage.printer.machine().foreign = true;
    stage.until("busy", 5, || status(&stage)["state"] == "busy");
    std::thread::sleep(Duration::from_secs(14));
    let now = stage.printer.machine().nozzle.1;
    assert_eq!(now, 200.0, "the nozzle was switched off in the middle of a print");
}
