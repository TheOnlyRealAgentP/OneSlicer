//! "Move by hand" with Klipper: it only knows its own files as prints. What another program sends it line by line has to be seen all the same.

#![cfg(feature = "standins")]

mod common;
use common::Stage;
use printers::standin::Doing;
use serde_json::{Value, json};
use std::thread::sleep;
use std::time::Duration;

fn moved(stage: &Stage) -> usize {
    let orders = stage.printer.machine().orders.clone();
    orders.iter().filter(|o| o["params"]["script"].as_str().is_some_and(|s| s.contains("G1 ") || s.contains("G28"))).count()
}

fn can_move(stage: &Stage) -> bool {
    stage.now()["status"]["can"].as_array().unwrap().contains(&json!("move"))
}

const STEP: fn() -> Value = || json!({"axis": "X", "mm": 1});

/// OctoPrint prints through the same Klipper, whose own last print is over, was stopped, failed, or never was.
#[test]
fn a_print_of_another_program() {
    let stage = Stage::online("moonraker");
    assert_eq!(stage.act("home", json!({}))["ok"], true);
    for (doing, own) in [(Doing::Idle, "idle"), (Doing::Finished, "finished"), (Doing::Stopped, "stopped"), (Doing::Failed, "failed")] {
        stage.printer.machine().doing = doing;
        stage.reach(&[own]);
        assert_eq!(stage.act("move", STEP())["ok"], true, "{own}");
        sleep(Duration::from_secs(2));
        let before = moved(&stage);
        stage.printer.machine().foreign = true;
        stage.reach(&["busy"]);
        for (order, more) in [("move", STEP()), ("home", json!({}))] {
            let said = stage.act(order, more);
            assert_eq!((&said["ok"], &said["error"]["kind"]), (&json!(false), &json!("busy")), "{own}: {said}");
            assert!(said["error"].to_string().contains("from another program"), "{said}");
        }
        assert_eq!(moved(&stage), before, "after {own}");
        // and nothing else is printed on top of it
        let (file, _) = stage.file(1000);
        let job = stage.call("printers.send", json!({"id": stage.id(), "file": file, "start": true}));
        assert_eq!(stage.end_of(&job)["state"], "error");
        stage.printer.machine().foreign = false;
        stage.reach(&[own]);
        assert_eq!(stage.act("move", STEP())["ok"], true);
        sleep(Duration::from_secs(2));
    }
}

/// Klipper says "Printing" of our own moves, too. They neither lock the buttons nor hide somebody else's print for long.
#[test]
fn one_touch_after_the_other() {
    let stage = Stage::online("moonraker");
    assert_eq!(stage.act("home", json!({}))["ok"], true);
    for _ in 0..8 {
        assert_eq!(stage.act("move", STEP())["ok"], true);
        assert!(stage.state() == "idle" && can_move(&stage));
        sleep(Duration::from_millis(150));
    }
    // it begins while somebody keeps pressing
    stage.printer.machine().foreign = true;
    let mut passed = 0;
    for _ in 0..40 {
        if stage.act("move", STEP())["ok"] == false {
            break;
        }
        passed += 1;
        sleep(Duration::from_millis(400));
    }
    assert!(passed < 2, "{passed} touches went through");
    assert_eq!(stage.act("move", STEP())["ok"], false);
    stage.reach(&["busy"]);
}

/// It begins right after a move from here, while Klipper would say "Printing" of that anyway.
#[test]
fn a_print_right_behind_our_own_move() {
    let stage = Stage::online("moonraker");
    for (order, more) in [("home", json!({})), ("move", STEP())] {
        assert_eq!(stage.act(order, more)["ok"], true);
        let before = moved(&stage);
        stage.printer.machine().foreign = true;
        for _ in 0..5 {
            let said = stage.act("move", STEP());
            assert_eq!(said["ok"], false, "after {order}: {said}");
            sleep(Duration::from_millis(200));
        }
        assert_eq!(moved(&stage), before);
        stage.printer.machine().foreign = false;
        sleep(Duration::from_secs(2));
        stage.reach(&["idle"]);
    }
}

/// Klipper moves Z no faster than `max_z_velocity`, often half of what it is told. One touch after the other goes through all the same, and it never
/// looks as if somebody else was printing (kernel).
#[test]
fn touches_on_a_slow_axis() {
    let stage = Stage::online("moonraker");
    assert_eq!(stage.act("home", json!({}))["ok"], true);
    for pause in [0, 300, 800, 1200, 1900] {
        for _ in 0..2 {
            let said = stage.act("move", json!({"axis": "Z", "mm": 10}));
            assert_eq!(said["ok"], true, "after {pause} ms: {said}");
            sleep(Duration::from_millis(pause));
        }
        for _ in 0..50 {
            assert_eq!(stage.state(), "idle", "{pause} ms");
            sleep(Duration::from_millis(100));
        }
    }
    // a long way: ten seconds, and somebody begins to print in the middle of it
    assert_eq!(stage.act("move", json!({"axis": "Z", "mm": 50}))["ok"], true);
    for _ in 0..60 {
        assert_eq!(stage.state(), "idle");
        sleep(Duration::from_millis(100));
    }
    stage.printer.machine().foreign = true;
    assert_eq!(stage.act("move", json!({"axis": "Z", "mm": 10}))["ok"], false);
    stage.reach(&["busy"]);
}

/// Another program heats up before it moves for the first time: until then Klipper itself says nothing.
#[test]
fn heat_of_somebody_else() {
    let stage = Stage::online("moonraker");
    stage.printer.machine().nozzle.1 = 215.0;
    stage.until("the heat", 5, || stage.now()["status"]["nozzles"][0]["target"] == 215.0);
    let said = stage.act("home", json!({}));
    assert_eq!((&said["ok"], &said["error"]["extra"]), (&json!(false), &json!({"ask": "nothing_prints"})), "{said}");
    assert!(said["error"]["text"].as_str().unwrap().starts_with("Is nothing printing right now? A heater is on"));
    assert_eq!(moved(&stage), 0);
    // somebody has looked
    assert_eq!(stage.act("home", json!({"nothing_prints": true}))["ok"], true);
    assert_eq!(stage.act("move", STEP())["ok"], true);
    // other heat than somebody has seen: it is asked again
    stage.printer.machine().bed.1 = 60.0;
    stage.until("the bed", 5, || stage.now()["status"]["bed"]["target"] == 60.0);
    assert_eq!(stage.act("move", STEP())["error"]["extra"], json!({"ask": "nothing_prints"}));
    stage.printer.machine().bed.1 = 0.0;
    stage.until("the bed", 5, || stage.now()["status"]["bed"]["target"] == 0.0);
    // but that helps nobody when it clearly prints
    sleep(Duration::from_secs(2));
    stage.printer.machine().foreign = true;
    stage.reach(&["busy"]);
    assert_eq!(stage.act("move", json!({"axis": "X", "mm": 1, "nothing_prints": true}))["ok"], false);
    // heat from here is no question
    let stage = Stage::online("moonraker");
    assert_eq!(stage.act("home", json!({}))["ok"], true);
    for degrees in [200, 220, 0] {
        assert_eq!(stage.act("nozzle", json!({"degrees": degrees}))["ok"], true);
        assert_eq!(stage.act("move", STEP())["ok"], true, "{degrees}");
    }
}
