//! What a person does to a printer by hand: with a simulated Klipper that refuses what a real one refuses.

mod common;

use common::Stage;
use printers::standin::Doing;
use serde_json::{Value, json};
use std::thread::sleep;
use std::time::{Duration, Instant};

fn status(stage: &Stage) -> Value {
    stage.now()["status"].clone()
}

fn can(stage: &Stage, what: &str) -> bool {
    status(stage)["can"].as_array().unwrap().contains(&json!(what))
}

fn fan(stage: &Stage, id: &str) -> Value {
    status(stage)["fans"].as_array().unwrap().iter().find(|f| f["id"] == id).unwrap().clone()
}

fn moves(stage: &Stage) -> usize {
    stage.printer.machine().orders.iter().filter(|o| o.to_string().contains("G1 ")).count()
}

#[test]
fn home_first_then_as_far_as_there_is_room() {
    let stage = Stage::online("moonraker");
    assert_eq!(status(&stage)["axes"]["homed"], json!([false, false, false]));
    let no = stage.act("move", json!({"axis": "X", "mm": 10}));
    assert_eq!((&no["ok"], &no["error"]["hint"]), (&json!(false), &json!("Press Home first.")), "{no}");
    assert_eq!(moves(&stage), 0, "nothing was even sent");
    assert_eq!(stage.act("home", json!({}))["ok"], true);
    stage.until("home", 5, || status(&stage)["axes"]["homed"] == json!([true, true, true]));
    assert_eq!(status(&stage)["axes"]["at"], json!([175.0, 175.0, 10.0]));
    assert_eq!(stage.act("move", json!({"axis": "X", "mm": -10}))["ok"], true);
    stage.until("the move", 5, || status(&stage)["axes"]["at"][0] == 165.0);
    // the plate comes up to the nozzle and stops there, although this Klipper would go on to -2
    assert_eq!(stage.act("move", json!({"axis": "Z", "mm": -20}))["ok"], true);
    stage.until("the plate", 5, || status(&stage)["axes"]["at"][2] == 0.0);
    let no = stage.act("move", json!({"axis": "Z", "mm": -0.1}));
    assert_eq!(no["error"]["text"], "There is no more room in this direction.", "{no}");
    // the slicer knows a smaller plate than the printer
    let own = json!([[0, 170], [0, 350], [0, 300]]);
    assert_eq!(stage.act("move", json!({"axis": "X", "mm": 50, "own": own}))["ok"], true);
    stage.until("the edge", 5, || status(&stage)["axes"]["at"][0] == 170.0);
}

#[test]
fn nothing_moves_while_it_prints() {
    let stage = Stage::online("moonraker");
    stage.act("home", json!({}));
    stage.printer.machine().file = "a.gcode".into();
    stage.printer.machine().doing = Doing::Paused;
    stage.until("a pause", 5, || status(&stage)["state"] == "paused");
    assert!(!can(&stage, "move"));
    for order in [json!({"axis": "X", "mm": 1}), json!({"axis": "E", "mm": 1})] {
        assert_eq!(stage.act("move", order)["ok"], false);
    }
    assert_eq!(stage.act("home", json!({"axes": "Z"}))["ok"], false);
    assert_eq!(moves(&stage), 0);
    // but this can be changed then
    for what in ["fans", "flow", "offset", "advance", "limits", "emergency"] {
        assert!(can(&stage, what), "{what}");
    }
}

#[test]
fn fans_light_and_tuning() {
    let stage = Stage::online("moonraker");
    // the fan of the hotend is not in the list: it turns by itself
    let names: Vec<Value> = status(&stage)["fans"].as_array().unwrap().iter().map(|f| f["name"].clone()).collect();
    assert_eq!(names, ["part", "side"]);
    assert_eq!(stage.act("fan", json!({"fan": "fan", "percent": 40}))["ok"], true);
    assert_eq!(stage.act("fan", json!({"fan": "Aux_fan", "percent": 100}))["ok"], true);
    stage.until("the fans", 5, || fan(&stage, "fan")["percent"] == 40 && fan(&stage, "Aux_fan")["percent"] == 100);
    for bad in [json!({"fan": "hotend_fan", "percent": 0}), json!({"fan": "fan\nM112", "percent": 1})] {
        assert_eq!(stage.act("fan", bad.clone())["ok"], false, "{bad}");
    }
    assert_eq!(status(&stage)["light"], false);
    assert_eq!(stage.act("light", json!({"on": true}))["ok"], true);
    stage.until("the light", 5, || status(&stage)["light"] == true);

    let tune = |stage: &Stage| status(stage)["tune"].clone();
    assert_eq!(tune(&stage), json!({"flow": 100, "offset": 0.0, "advance": 0.04, "acceleration": 10000.0, "velocity": 500.0}));
    // the height is for a print that runs
    assert_eq!(stage.act("offset", json!({"mm": -0.02}))["error"]["text"], "This is for a print that runs.");
    {
        let mut machine = stage.printer.machine();
        (machine.file, machine.print_time, machine.doing) = ("a.gcode".into(), Duration::from_secs(600), Doing::Printing);
    }
    stage.until("a print", 5, || status(&stage)["state"] == "printing");
    assert_eq!(stage.act("flow", json!({"percent": 95}))["ok"], true);
    assert_eq!(stage.act("offset", json!({"mm": -0.02}))["ok"], true);
    assert_eq!(stage.act("offset", json!({"mm": -0.02}))["ok"], true);
    assert_eq!(stage.act("advance", json!({"value": 0.05}))["ok"], true);
    assert_eq!(stage.act("limits", json!({"acceleration": 5000}))["ok"], true);
    let want = json!({"flow": 95, "offset": -0.04, "advance": 0.05, "acceleration": 5000.0, "velocity": 500.0});
    stage.until("all of it", 5, || tune(&stage) == want);
    // never far from where it began, and back from there
    for (now, no, yes) in [(-0.45, -0.1, 0.1), (1.95, 0.1, -0.1)] {
        stage.printer.machine().hands.offset = now;
        stage.until("another height", 5, || tune(&stage)["offset"] == now);
        assert_eq!(stage.act("offset", json!({"mm": no}))["error"]["kind"], "refused");
        assert_eq!(stage.act("offset", json!({"mm": yes}))["ok"], true);
    }
}

#[test]
fn stopping_everything_and_coming_back() {
    let stage = Stage::online("moonraker");
    assert_eq!(stage.act("emergency", json!({}))["ok"], true);
    stage.until("the end of everything", 10, || status(&stage)["state"] == "offline");
    assert!(!can(&stage, "move") && !can(&stage, "emergency") && can(&stage, "clear_problem"));
    assert_eq!(stage.act("clear_problem", json!({}))["ok"], true);
    stage.until("a restart", 15, || status(&stage)["state"] == "idle");
}

#[test]
fn a_typed_line_is_named_before_it_is_sent() {
    let stage = Stage::online("moonraker");
    let sent = |stage: &Stage| stage.printer.machine().orders.len();
    assert_eq!(stage.act("line", json!({"text": "STATUS"}))["ok"], true);
    let before = sent(&stage);
    let no = stage.hub.call("printers.act", &json!({"id": stage.id(), "action": "line", "text": "G28"})).unwrap_err();
    assert!(no.text.contains("moves the printer"), "{no}");
    // a question, not a fault: an odd line is one, and nothing can be agreed to there
    assert_eq!(no.extra["ask"], true);
    let odd = stage.hub.call("printers.act", &json!({"id": stage.id(), "action": "line", "text": "G28\u{7}"})).unwrap_err();
    assert!(odd.extra.is_null());
    assert_eq!(sent(&stage), before);
    assert_eq!(stage.act("line", json!({"text": "G28", "yes": true}))["ok"], true);
    stage.until("home", 5, || status(&stage)["axes"]["homed"] == json!([true, true, true]));
    // as a line this would wait behind everything else
    assert_eq!(stage.act("line", json!({"text": "m112", "yes": true}))["ok"], true);
    assert!(stage.printer.machine().orders.iter().any(|o| o["method"] == "printer.emergency_stop"));
}

#[test]
fn odd_orders_are_refused() {
    let stage = Stage::online("moonraker");
    for bad in [
        json!({"action": "fan", "fan": "fan", "percent": 101}),
        json!({"action": "fan", "percent": 1}),
        json!({"action": "flow", "percent": 20}),
        json!({"action": "offset", "mm": 1}),
        json!({"action": "offset", "mm": 0}),
        json!({"action": "advance", "value": -1}),
        json!({"action": "limits"}),
        json!({"action": "limits", "acceleration": 1e9}),
        json!({"action": "line", "text": ""}),
        json!({"action": "line", "text": "G28\u{7}"}),
    ] {
        let mut args = bad.clone();
        args["id"] = json!(stage.id());
        assert!(stage.hub.call("printers.act", &args).is_err(), "{bad}");
    }
}

#[test]
fn heat_from_here_goes_off_again() {
    let stage = Stage::online("moonraker");
    let target = |stage: &Stage| status(stage)["nozzles"][0]["target"].as_f64().unwrap();
    let left = |stage: &Stage| status(stage)["warm"].clone();
    assert_eq!(stage.call("printers.heat_off", json!({}))["minutes"], 30.0);
    // somebody has heated it at the printer: that is theirs
    stage.printer.machine().bed.1 = 50.0;
    stage.until("foreign heat", 5, || status(&stage)["bed"]["target"] == 50.0);
    assert_eq!(left(&stage), Value::Null);
    stage.printer.machine().bed.1 = 0.0;

    assert_eq!(stage.act("nozzle", json!({"degrees": 200}))["ok"], true);
    stage.until("the heat", 5, || target(&stage) == 200.0);
    assert!(left(&stage).as_u64().is_some_and(|s| (1790..=1800).contains(&s)), "{}", left(&stage));
    assert_eq!(stage.call("printers.heat_off", json!({"minutes": 0.02}))["minutes"], 0.02);
    stage.until("the end of it", 15, || target(&stage) == 0.0);
    let told = |stage: &Stage| stage.log.lock().unwrap().iter().filter(|(k, v)| k == "printer_heat" && v["off"] == true && v["due"] == true).count();
    stage.until("a word about it", 5, || told(&stage) == 1);
    stage.until("nobody watches any more", 25, || left(&stage) == Value::Null);

    // everything off at once, by hand
    stage.call("printers.heat_off", json!({"minutes": 30}));
    stage.act("nozzle", json!({"degrees": 200}));
    stage.act("bed", json!({"degrees": 60}));
    stage.until("the heat", 5, || target(&stage) == 200.0 && status(&stage)["bed"]["target"] == 60.0);
    stage.call("printers.cool", json!({"id": stage.id()}));
    stage.until("all off", 5, || target(&stage) == 0.0 && status(&stage)["bed"]["target"] == 0.0);
    let log = stage.log.lock().unwrap().clone();
    assert!(log.iter().filter(|(k, v)| k == "printer_heat" && v["due"] == true).skip(1).all(|(_, v)| v["wanted"] == true && v["later"] == false), "it was not the clock");
    for bad in [json!({"minutes": -1}), json!({"minutes": "x"})] {
        assert!(stage.hub.call("printers.heat_off", &bad).is_err());
    }
}

/// Two touches one right after the other: the second is reckoned from where the first one ends, not from what was said last. Never below the plate,
/// although both of these would go there.
#[test]
fn two_quick_steps_never_meet_the_plate() {
    for (kind, first) in [("moonraker", 10.0), ("creality-real", 173.0)] {
        let stage = Stage::online(kind);
        stage.until("its hands", 5, || can(&stage, "move"));
        if kind == "moonraker" {
            assert_eq!(stage.act("home", json!({}))["ok"], true);
        }
        stage.until("its height", 5, || status(&stage)["axes"]["at"][2] == first);
        let down = |mm: f64| stage.act("move", json!({"axis": "Z", "mm": -mm}));
        // near the plate
        let mut left = first;
        while left > 1.5 {
            let step = (left - 1.5f64).min(50.0);
            assert_eq!(down(step)["ok"], true, "{kind} at {left}");
            left -= step;
        }
        let answers: Vec<Value> = (0..3).map(|_| down(1.0)).collect();
        assert_eq!((&answers[0]["ok"], &answers[1]["ok"], &answers[2]["ok"]), (&json!(true), &json!(true), &json!(false)), "{kind}: {answers:?}");
        stage.until("the plate", 5, || status(&stage)["axes"]["at"][2] == 0.0);
        assert_eq!(answers[2]["error"]["text"], "There is no more room in this direction.");
    }
}

#[test]
fn nobody_looks_any_more_and_it_still_goes_off() {
    let stage = Stage::online("moonraker");
    stage.call("printers.heat_off", json!({"minutes": 0.05}));
    stage.act("bed", json!({"degrees": 60}));
    stage.until("the heat", 5, || status(&stage)["bed"]["target"] == 60.0);
    stage.call("printers.sleep", json!({}));
    // its own word, not ours: the connection may end right after it
    stage.until("the end of it", 15, || stage.printer.machine().bed.1 == 0.0);
}

/// The program is closed: what it has heated goes off at once, somebody else's heat and a print do not.
#[test]
fn closing_the_program_leaves_nothing_hot() {
    let stage = Stage::online("moonraker");
    assert_eq!(stage.call("printers.leave", json!({})), json!({"hot": []}));
    stage.printer.machine().bed.1 = 50.0;
    stage.until("foreign heat", 5, || status(&stage)["bed"]["target"] == 50.0);
    assert_eq!(stage.call("printers.leave", json!({})), json!({"hot": []}));
    assert_eq!(stage.printer.machine().bed.1, 50.0, "that is theirs");
    stage.printer.machine().bed.1 = 0.0;
    // also when its owner wants no limit
    stage.call("printers.heat_off", json!({"minutes": 0}));
    assert_eq!(stage.act("nozzle", json!({"degrees": 200}))["ok"], true);
    stage.until("the heat", 5, || status(&stage)["nozzles"][0]["target"] == 200.0);
    assert_eq!(stage.call("printers.leave", json!({})), json!({"hot": []}));
    assert_eq!(stage.printer.machine().nozzle.1, 0.0);
    // it does not do what it is told: then it is named, and nobody waits for long
    assert_eq!(stage.act("nozzle", json!({"degrees": 200}))["ok"], true);
    stage.printer.faults(|f| f.slow = Some(std::time::Duration::from_secs(20)));
    let begun = std::time::Instant::now();
    assert_eq!(stage.call("printers.leave", json!({})), json!({"hot": [stage.id()]}));
    assert!(begun.elapsed().as_secs() < 8, "{:?}", begun.elapsed());
}

#[test]
fn a_print_keeps_its_heat() {
    let stage = Stage::online("moonraker");
    stage.call("printers.heat_off", json!({"minutes": 0.02}));
    stage.act("nozzle", json!({"degrees": 200}));
    stage.printer.machine().file = "a.gcode".into();
    stage.printer.machine().doing = Doing::Paused;
    stage.until("a print", 5, || status(&stage)["state"] == "paused");
    std::thread::sleep(std::time::Duration::from_secs(7));
    assert_eq!(status(&stage)["nozzles"][0]["target"], 200.0);
}

/// Only what a print stands comes through while it runs: no heat, no moves, no line that could do either.
#[test]
fn a_print_is_left_alone() {
    let stage = Stage::online("moonraker");
    assert_eq!(stage.act("nozzle", json!({"degrees": 200}))["ok"], true);
    stage.printer.machine().file = "a.gcode".into();
    for doing in [Doing::Printing, Doing::Paused] {
        stage.printer.machine().doing = doing;
        let word = if doing == Doing::Paused { "paused" } else { "printing" };
        stage.until("the print", 5, || status(&stage)["state"] == word);
        let before = stage.printer.machine().orders.len();
        for (action, more) in [
            ("nozzle", json!({"degrees": 230})),
            ("nozzle", json!({"degrees": 0})),
            ("bed", json!({"degrees": 0})),
            ("move", json!({"axis": "X", "mm": 1})),
            ("home", json!({})),
            ("line", json!({"text": "G1 E5", "yes": true})),
            ("line", json!({"text": "M104 S0", "yes": true})),
            ("line", json!({"text": "MY_MACRO", "yes": true})),
            ("line", json!({"text": "M117 hello\nG28", "yes": true})),
        ] {
            assert_eq!(stage.act(action, more.clone())["error"]["kind"], "busy", "{action} {more} while {word}");
        }
        assert_eq!(stage.hub.call("printers.cool", &json!({"id": stage.id()})).unwrap_err().kind.name(), "busy", "no for that, too");
        assert_eq!(stage.printer.machine().orders.len(), before, "nothing went out");
        for (action, more) in [
            ("fan", json!({"fan": "fan", "percent": 50})),
            ("light", json!({"on": true})),
            ("speed", json!({"percent": 90})),
            ("flow", json!({"percent": 98})),
            ("offset", json!({"mm": 0.02})),
            ("line", json!({"text": "M117 hello"})),
        ] {
            assert_eq!(stage.act(action, more.clone())["ok"], true, "{action} {more} while {word}");
        }
    }
    assert_eq!(stage.act("line", json!({"text": "M25", "yes": true}))["ok"], true, "pausing and ending it");
    assert_eq!(status(&stage)["nozzles"][0]["target"], 200.0);
}

#[test]
fn what_the_printer_does_when_nobody_uses_it() {
    for (kind, own) in [("moonraker", json!(600)), ("moonraker-k2", json!(0)), ("creality-real", json!(0)), ("bambu-p2s", Value::Null)] {
        let stage = Stage::online(kind);
        stage.until("its word", 5, || status(&stage)["heat_off"] == 30.0);
        assert_eq!(status(&stage)["own_off"], own, "{kind}");
    }
}

/// What a real K2 Plus took on 2027-01-01, word for word.
#[test]
fn a_k2_plus_by_hand() {
    let stage = Stage::online("creality-real");
    stage.until("its slots", 5, || can(&stage, "move"));
    let orders = |stage: &Stage| -> Vec<Value> { stage.printer.machine().orders.clone() };
    let now = status(&stage);
    assert_eq!((&now["axes"]["at"], &now["axes"]["homed"]), (&json!([225.0, 345.0, 173.0]), &json!([true, true, true])));
    assert_eq!(now["axes"]["home_heats"], true, "finding its height may warm the nozzle");
    assert_eq!(now["fans"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect::<Vec<_>>(), ["part", "case", "side"]);
    assert_eq!(now["tune"], json!({"flow": 100, "offset": 0.0, "advance": 0.04, "acceleration": 5000.0, "velocity": 800.0}));
    // it tells them, but there is no order for them
    for what in ["flow", "offset", "advance", "limits", "emergency", "line"] {
        assert!(!can(&stage, what), "{what}");
    }
    assert_eq!(stage.act("fan", json!({"fan": "P0", "percent": 30}))["ok"], true);
    assert_eq!(fan(&stage, "P0")["percent"], 30);
    assert_eq!(stage.act("move", json!({"axis": "X", "mm": -10}))["ok"], true);
    assert_eq!(stage.act("move", json!({"axis": "Z", "mm": 10}))["ok"], true);
    assert_eq!(status(&stage)["axes"]["at"], json!([215.0, 345.0, 183.0]));
    assert_eq!(stage.act("home", json!({"axes": "XY"}))["ok"], true);
    // no numbers while it looks for its start, and nothing else is moved then
    assert_eq!((&status(&stage)["stage"], &status(&stage)["axes"]["at"]), (&json!("Homing"), &Value::Null));
    assert_eq!(stage.act("move", json!({"axis": "X", "mm": 1}))["ok"], false);
    stage.until("its end", 5, || status(&stage)["axes"]["at"] == json!([342.5, 3.8, 183.0]));
    let sent: Vec<String> =
        orders(&stage).iter().flat_map(|o| o.as_object().unwrap().values().map(|v| v.to_string()).collect::<Vec<_>>()).collect();
    assert_eq!(sent, [r#""M106 P0 S77""#, r#""X-10 F3000""#, r#""Z10 F600""#, r#""X Y""#]);
}

#[test]
fn both_homes_of_a_k2_plus_one_after_the_other() {
    let stage = Stage::online("creality-real");
    stage.until("its slots", 5, || can(&stage, "move"));
    assert_eq!(stage.act("home", json!({}))["ok"], true);
    stage.until("its height", 10, || status(&stage)["axes"]["at"][2] == 5.0);
    let sent: Vec<Value> = stage.printer.machine().orders.iter().map(|o| o["autohome"].clone()).collect();
    assert_eq!(sent, ["X Y", "Z"]);
    // and the plate never into the nozzle
    assert_eq!(stage.act("move", json!({"axis": "Z", "mm": -10}))["ok"], true);
    stage.until("the plate", 5, || status(&stage)["axes"]["at"][2] == 0.0);
}

/// As OrcaSlicer's own source has it: lines of G-code for the older printers.
#[test]
fn a_bambu_a1_by_hand() {
    let stage = Stage::online("bambu-a1");
    stage.until("its state", 5, || can(&stage, "move"));
    assert_eq!(status(&stage)["axes"]["homed"], json!([false, false, false]));
    assert_eq!(stage.act("move", json!({"axis": "Z", "mm": -1}))["error"]["hint"], "Press Home first.");
    assert_eq!(stage.act("home", json!({}))["ok"], true);
    stage.until("home", 10, || status(&stage)["axes"]["homed"] == json!([true, true, true]));
    let z = stage.printer.machine().hands.at[2];
    assert_eq!(stage.act("move", json!({"axis": "Z", "mm": -1}))["ok"], true);
    assert_eq!(stage.printer.machine().hands.at[2], z - 1.0);
    assert_eq!(status(&stage)["fans"].as_array().unwrap().len(), 3);
    assert_eq!(stage.act("fan", json!({"fan": "P1", "percent": 40}))["ok"], true);
    stage.until("the fan", 10, || fan(&stage, "P1")["percent"] == 40);
    let sent: Vec<String> = stage.printer.machine().orders.iter().filter_map(|o| o["param"].as_str().map(str::to_owned)).collect();
    assert_eq!(sent[0], "G28\n");
    assert_eq!(sent[1], "M211 S \nM211 X1 Y1 Z1\nM1002 push_ref_mode\nG91 \nG1 Z-1.0 F900\nM1002 pop_ref_mode\nM211 R\n");
    assert_eq!(sent[2], "M106 P1 S102 \n");
}

/// The newer ones have orders of their own for it.
#[test]
fn a_bambu_p2s_by_hand() {
    let stage = Stage::online("bambu-p2s");
    stage.until("its state", 5, || can(&stage, "move"));
    assert_eq!(stage.act("home", json!({}))["ok"], true);
    stage.until("home", 10, || status(&stage)["axes"]["homed"] == json!([true, true, true]));
    let at = stage.printer.machine().hands.at;
    assert_eq!(stage.act("move", json!({"axis": "X", "mm": -10}))["ok"], true);
    assert_eq!(stage.act("move", json!({"axis": "Z", "mm": 1}))["ok"], true);
    assert_eq!(stage.printer.machine().hands.at, [at[0] - 10.0, at[1], at[2] + 1.0]);
    assert_eq!(stage.act("move", json!({"axis": "X", "mm": 0.5}))["error"]["text"], "This printer only takes steps of 1 and 10 mm.");
    // three fans and no flap
    assert_eq!(
        status(&stage)["fans"].as_array().unwrap().iter().map(|f| f["id"].as_str().unwrap()).collect::<Vec<_>>(),
        ["N1", "N2", "N3"]
    );
    assert_eq!(stage.act("fan", json!({"fan": "N2", "percent": 70}))["ok"], true);
    stage.until("the fan", 10, || fan(&stage, "N2")["percent"] == 70);
    assert!(stage.printer.machine().orders.iter().all(|o| o["command"] != "gcode_line"));
}

#[test]
fn what_the_page_says() {
    let stage = Stage::online("creality-real");
    stage.until("its slots", 5, || can(&stage, "move"));
    let page = |mode: &str| stage.call("printers.desk", json!({"id": stage.id(), "mode": mode}));
    assert_eq!(page("easy")["groups"], json!([]));
    let titles: Vec<Value> = page("pro")["groups"].as_array().unwrap().iter().map(|g| json!([g["title"], g["line"]])).collect();
    assert_eq!(
        titles,
        [json!(["Tune", "As sliced"]), json!(["Load and unload", "Nothing is loaded"]), json!(["Move", "X 225, Y 345, Z 173 mm"]), json!(["Heat", "Off"]), json!(["Fans", "Off"])]
    );
    assert_eq!(page("pro")["missing"], Value::Null);
}

fn heat_words(stage: &Stage) -> Vec<Value> {
    stage.log.lock().unwrap().iter().filter(|(k, _)| k == "printer_heat").map(|(_, v)| v.clone()).collect()
}

/// A temperature that is refused ends nothing: what is hot already still goes off.
#[test]
fn a_refused_temperature_leaves_the_watch() {
    let stage = Stage::online("moonraker");
    assert_eq!(stage.act("nozzle", json!({"degrees": 200}))["ok"], true);
    stage.until("the heat", 5, || status(&stage)["nozzles"][0]["target"] == 200.0);
    assert_eq!(stage.act("nozzle", json!({"degrees": 450}))["ok"], false);
    stage.call("printers.heat_off", json!({"minutes": 0.05}));
    stage.until("cold", 20, || stage.printer.machine().nozzle.1 == 0.0);
}

/// It says yes to the order to cool and stays hot: it is told again and again, and a person is told once.
#[test]
fn somebody_is_told_when_it_stays_hot() {
    let stage = Stage::online("moonraker");
    stage.call("printers.heat_off", json!({"minutes": 0.02}));
    assert_eq!(stage.act("bed", json!({"degrees": 60}))["ok"], true);
    stage.printer.faults(|f| f.ignore_orders = true);
    let cools = || stage.printer.machine().orders.iter().filter(|o| o["params"]["script"] == "SET_HEATER_TEMPERATURE HEATER=heater_bed TARGET=0").count();
    stage.until("somebody is told", 45, || !heat_words(&stage).is_empty());
    let word = heat_words(&stage)[0].clone();
    assert_eq!((&word["due"], &word["off"], &word["error"]["text"]), (&json!(true), &json!(false), &json!("The printer doesn't say that its heat is off.")), "{word}");
    assert!(cools() >= 3, "{}", cools());
    let before = cools();
    stage.until("another try", 20, || cools() > before);
    assert_eq!(heat_words(&stage).len(), 1, "once");
    // in the end it listens
    stage.printer.faults(|f| f.ignore_orders = false);
    stage.until("cold", 20, || stage.printer.machine().bed.1 == 0.0);
    stage.until("the good word", 10, || heat_words(&stage).last().unwrap()["off"] == true);
}

/// Nobody can reach it any more: that is told, too.
#[test]
fn somebody_is_told_when_it_is_gone() {
    let stage = Stage::online("moonraker");
    stage.call("printers.heat_off", json!({"minutes": 0.02}));
    assert_eq!(stage.act("nozzle", json!({"degrees": 200}))["ok"], true);
    stage.printer.faults(|f| f.hang_up = true);
    stage.printer.cut();
    stage.until("somebody is told", 90, || heat_words(&stage).iter().any(|w| w["error"]["text"] == "The printer can't be reached, and it may still be hot."));
    // it comes back and is switched off at last
    stage.printer.faults(|f| f.hang_up = false);
    stage.until("cold", 40, || stage.printer.machine().nozzle.1 == 0.0);
}

/// "Everything off" while another program moves it: not now, but as soon as it stands still.
#[test]
fn cooling_waits_for_what_moves() {
    let stage = Stage::online("moonraker");
    assert_eq!(stage.act("nozzle", json!({"degrees": 200}))["ok"], true);
    stage.until("the heat", 5, || status(&stage)["nozzles"][0]["target"] == 200.0);
    stage.printer.machine().foreign = true;
    stage.reach(&["busy"]);
    let job = stage.call("printers.cool", json!({"id": stage.id()}));
    let word = stage.event("printer_heat", &job, |_| true);
    assert_eq!((&word["off"], &word["later"]), (&json!(false), &json!(true)), "{word}");
    sleep(Duration::from_secs(8));
    assert_eq!(stage.printer.machine().nozzle.1, 200.0, "the heat of a print that runs");
    stage.printer.machine().foreign = false;
    stage.until("cold", 15, || stage.printer.machine().nozzle.1 == 0.0);
}

fn stops(stage: &Stage) -> Vec<String> {
    stage.log.lock().unwrap().iter().filter(|(k, _)| k == "printer_stop").map(|(_, v)| v["state"].as_str().unwrap().to_owned()).collect()
}

/// Every family: it stops within a second, or says from the beginning that it can't.
#[test]
fn stopped_at_once_or_said_before() {
    for name in ["moonraker", "moonraker-key", "creality-real", "creality-k1c", "bambu-a1", "bambu-h2s", "prusalink"] {
        let stage = Stage::online(name);
        stage.until("its state", 10, || !["offline", "unknown"].contains(&status(&stage)["state"].as_str().unwrap()));
        let page = stage.call("printers.desk", json!({"id": stage.id(), "mode": "intermediate"}));
        let hands = page["groups"].as_array().unwrap().iter().any(|g| ["move", "heat"].contains(&g["id"].as_str().unwrap()));
        let order = json!({"id": stage.id(), "action": "emergency"});
        if can(&stage, "emergency") {
            assert!(page["no_stop"].is_null());
            stage.printer.machine().behind = 8_000;
            stage.call("printers.act", json!({"id": stage.id(), "action": "home"}));
            sleep(Duration::from_millis(300));
            let begun = Instant::now();
            stage.call("printers.act", order);
            stage.until("the stop", 5, || stage.printer.machine().hands.dead);
            assert!(begun.elapsed() < Duration::from_secs(1), "{name}: {:?}", begun.elapsed());
            stage.until("its word", 3, || stops(&stage) == ["sent", "stopped"]);
        } else {
            assert!(!hands || page["no_stop"].as_str().is_some_and(|t| t.contains("switch it off at the printer")), "{name}: {page}");
            assert_eq!(stage.hub.call("printers.act", &order).unwrap_err().hint, "Switch it off at the printer.", "{name}");
        }
    }
}

/// A typed M112 takes the same way, and what was ordered before it never happens.
#[test]
fn the_stop_is_the_last_word() {
    let stage = Stage::online("moonraker");
    assert_eq!(stage.act("home", json!({}))["ok"], true);
    stage.printer.machine().behind = 1_500;
    stage.call("printers.act", json!({"id": stage.id(), "action": "home"}));
    sleep(Duration::from_millis(100));
    let waits = stage.call("printers.act", json!({"id": stage.id(), "action": "fan", "fan": "fan", "percent": 100}));
    let begun = Instant::now();
    stage.call("printers.act", json!({"id": stage.id(), "action": "line", "text": "M112", "yes": true}));
    stage.until("the stop", 5, || stage.printer.machine().hands.dead);
    assert!(begun.elapsed() < Duration::from_secs(1), "{:?}", begun.elapsed());
    let word = stage.event("printer_reply", &waits, |_| true);
    assert_eq!(word["error"]["text"], "Everything was stopped before this order.", "{word}");
}

/// No answer: it is sent on and on, and somebody hears that within seconds.
#[test]
fn a_stop_without_an_answer() {
    let stage = Stage::online("moonraker");
    stage.printer.faults(|f| f.silent = true);
    let job = stage.call("printers.act", json!({"id": stage.id(), "action": "emergency"}));
    stage.until("sent", 1, || stops(&stage) == ["sent"]);
    let begun = Instant::now();
    let word = stage.event("printer_reply", &job, |_| true);
    assert_eq!((&word["ok"], &word["error"]["hint"]), (&json!(false), &json!("Switch it off at the printer.")), "{word}");
    assert!(begun.elapsed() < Duration::from_secs(6), "{:?}", begun.elapsed());
    // it answers in the end
    stage.printer.faults(|f| f.silent = false);
    stage.until("stopped", 15, || stops(&stage) == ["sent", "silent", "stopped"]);
    assert!(stage.printer.machine().hands.dead);
}

/// Somebody else has moved a Creality at this very moment, and it only knows steps.
#[test]
fn the_newest_height_counts() {
    let stage = Stage::online("creality-real");
    let height = || status(&stage)["axes"]["at"][2].clone();
    stage.until("its height", 10, || can(&stage, "move") && height() == 173.0);
    for (there, want) in [(20.0, 19.0), (0.4, 0.0)] {
        stage.printer.machine().shoved = Some(there);
        let said = stage.act("move", json!({"axis": "Z", "mm": -1}));
        assert_eq!(said["ok"], true, "{said}");
        // it stands still
        sleep(Duration::from_millis(1500));
        assert_eq!(height(), want, "from {there}");
    }
}

/// The pass for a user is good for an hour, and the connection goes on without it. The stop must not fail because of that.
#[test]
fn stopped_although_the_pass_has_run_out() {
    let mut stage = Stage::new("moonraker-key");
    stage.printer.connect["key"] = Value::Null;
    (stage.printer.connect["user"], stage.printer.connect["password"]) = (json!("tester"), json!("open-sesame"));
    stage.connect();
    stage.link("online");
    stage.printer.faults(|f| f.forget_session = true);
    let begun = Instant::now();
    stage.call("printers.act", json!({"id": stage.id(), "action": "emergency"}));
    stage.until("its word", 5, || stops(&stage) == ["sent", "stopped"]);
    assert!(stage.printer.machine().hands.dead && begun.elapsed() < Duration::from_secs(1), "{:?}", begun.elapsed());
}

/// Heat by a typed line is ours, too: nobody is asked about it afterwards.
#[test]
fn heat_of_a_typed_line_is_ours() {
    let stage = Stage::online("moonraker");
    assert_eq!(stage.act("home", json!({}))["ok"], true);
    assert_eq!(stage.act("line", json!({"text": "M104 S200", "yes": true}))["ok"], true);
    stage.until("the heat", 5, || status(&stage)["nozzles"][0]["target"] == 200.0);
    assert_eq!(stage.act("move", json!({"axis": "X", "mm": 1}))["ok"], true);
}
