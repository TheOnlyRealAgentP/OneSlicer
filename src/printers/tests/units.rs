//! Filament units: what each printer tells about its own, and that a print takes its filaments from the chosen slots.

#![cfg(feature = "standins")]

mod common;
use common::*;
use printers::standin::{Doing, NAMES, WITH_UNITS};
use serde_json::{Value, json};

/// The units as one line each: kind, name, slots, air, drying.
fn units(stage: &Stage) -> Vec<String> {
    let now = stage.now();
    let one = |u: &Value| {
        let word = |key: &str| u[key].as_str().unwrap_or("-").to_owned();
        let dry = match (&u["drying"], &u["dry_left"]) {
            (Value::Bool(true), Value::Number(n)) => format!("dries {n}"),
            (Value::Bool(true), _) => "dries".into(),
            _ => "-".into(),
        };
        format!("{} {:?} {} {} {} {dry}", word("kind"), word("label"), u["slots"], word("air"), u["humidity"])
    };
    now["status"]["units"].as_array().unwrap().iter().map(one).collect()
}

fn slots(stage: &Stage) -> Vec<String> {
    let now = stage.now();
    let text = |v: &Value| v.as_str().unwrap_or("-").to_owned();
    now["status"]["slots"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            let what = if s["filled"] == true {
                text(&s["material"])
            } else if s["filled"] == false {
                "empty".into()
            } else {
                "?".into()
            };
            format!("{}={what}", text(&s["label"]))
        })
        .collect()
}

fn can(stage: &Stage, what: &str) -> bool {
    stage.now()["status"]["can"].as_array().unwrap().iter().any(|c| c == what)
}

/// What is asked when these presets are chosen and this printer is the one of the person.
fn seen(stage: &Stage, preset: &str) -> Value {
    let all = stage.call("printers.units", json!({"model": preset, "current": stage.id()}));
    assert_eq!(all["id"], stage.id(), "{preset}: {all}");
    all["seen"].clone()
}

fn print(stage: &Stage, slots: &[&str]) -> Value {
    let filaments: Vec<Value> = slots.iter().map(|s| json!({"material": "PLA", "color": "#FF0000", "slot": s})).collect();
    stage.end_of(&send_job(stage, 2000, true, json!({"filaments": filaments})))
}

#[test]
fn what_each_printer_has() {
    for (name, preset, wanted, labels, question) in [
        (
            "bambu-a1",
            "Bambu Lab A1",
            vec![r#"ams "AMS" 4 dry null -"#],
            "A1=PLA A2=PETG A3=PLA A4=empty Spool holder=PLA",
            "Your A1 has 1 AMS with 3 spools. Use them?",
        ),
        (
            "bambu-h2s",
            "Bambu Lab H2S",
            vec![
                r#"ams_2_pro "AMS 2 Pro A" 4 dry 22 dries 95"#,
                r#"ams_2_pro "AMS 2 Pro B" 4 damp 71 -"#,
                r#"ams_ht "AMS HT HT-A" 1 dry 15 -"#,
            ],
            "A1=PLA A2=PLA A3=empty A4=empty B1=PETG B2=empty B3=empty B4=empty HT-A=PA-CF Spool holder=PLA",
            "Your H2S has 2 AMS 2 Pro and 1 AMS HT with 4 spools. Use them?",
        ),
        (
            "creality-k2",
            "Creality K2 Plus",
            vec![r#"cfs "CFS" 4 a little damp 40 -"#],
            "Spool holder=PLA 1A=PLA 1B=PETG 1C=empty 1D=ABS",
            "Your K2 Plus has 1 CFS with 3 spools. Use them?",
        ),
        (
            "creality-two",
            "Creality K2 Plus",
            vec![r#"cfs "CFS 1" 4 damp 62 -"#, r#"cfs_2 "CFS 2 2" 4 dry 20 dries"#],
            "1A=PLA 1B=PLA 1C=PLA 1D=empty 2A=PETG 2B=empty 2C=empty 2D=empty Spool holder=empty",
            "Your K2 Plus has 1 CFS and 1 CFS 2 with 4 spools. Use them?",
        ),
        (
            "creality-real",
            "Creality K2 Plus",
            vec![r#"cfs "CFS" 4 dry 37 -"#],
            "Spool holder=? 1A=PLA 1B=PLA 1C=PLA 1D=PLA",
            "Your K2 Plus has 1 CFS with 4 spools. Use them?",
        ),
        (
            "happy-hare",
            "Voron 2.4 350",
            vec![r#"happy_hare "MMU" 4 - null -"#],
            "Gate 0=PLA Gate 1=PETG Gate 2=empty Gate 3=?",
            "Your Voron 2.4 350 has a unit with Happy Hare with 2 spools. Use them?",
        ),
        (
            "qidi-box",
            "Qidi Q2",
            vec![r#"qidi_box "QIDI Box 1" 4 - null -"#, r#"qidi_box "QIDI Box 2" 4 - null -"#],
            "1A=PLA 1B=empty 1C=empty 1D=empty 2A=empty 2B=PETG 2C=empty 2D=empty",
            "Your Qidi Q2 has 2 QIDI Box with 2 spools. Use them?",
        ),
        (
            "afc",
            "Voron 2.4 350",
            vec![r#"afc "AFC" 4 - null -"#],
            "T0=PLA T1=PETG T2=empty T3=PLA",
            "Your Voron 2.4 350 has a unit with AFC (Box Turtle) with 3 spools. Use them?",
        ),
        (
            "snapmaker-u1",
            "Snapmaker U1",
            vec![r#"u1 "" 4 - null -"#],
            "1=PLA 2=PETG 3=empty 4=empty",
            "Your Snapmaker U1 has 4 tools with 2 spools. Use them?",
        ),
        ("prusa-mmu3", "Prusa MK4S", vec![r#"mmu3 "MMU3" 5 - null -"#], "", "Your MK4S has 1 MMU3. Use it?"),
        ("prusa-indx", "Prusa CORE One INDX 4T", vec![r#"indx "INDX" 0 - null -"#], "", "How many tools does your CORE One have?"),
    ] {
        let stage = Stage::online(name);
        stage.until("its units", 5, || {
            units(&stage).len() == wanted.len() && (name != "creality-two" || units(&stage)[1].ends_with("dries"))
        });
        assert_eq!(units(&stage), wanted, "{name}");
        assert_eq!(slots(&stage).join(" "), labels, "{name}");
        let seen = seen(&stage, preset);
        assert_eq!(seen["question"], question, "{name}: {seen}");
        assert_eq!(seen["size_open"], json!(name == "prusa-indx"), "{name}");
    }
}

/// Two printers are connected: the question is about the one the presets are for, and nobody is asked about another.
#[test]
fn the_question_belongs_to_the_presets() {
    let stage = Stage::online("creality-k2");
    let ask = |preset: &str, current: &str| stage.call("printers.units", json!({"model": preset, "current": current}));
    assert_eq!(ask("Creality K2 Plus", "")["id"], "creality-k2");
    for preset in ["Creality K2", "Bambu Lab A1", "Voron 2.4 350", ""] {
        let out = ask(preset, "creality-k2");
        assert!(out["id"].is_null() && out["seen"].is_null(), "{preset}: {out}");
    }
}

#[test]
fn printers_without_a_unit_say_so() {
    for (name, preset) in [("creality-k1c", "Creality K1C"), ("prusalink", "Prusa MK4")] {
        let stage = Stage::online(name);
        assert!(units(&stage).is_empty() && seen(&stage, preset).is_null(), "{name}");
        assert!(stage.now()["status"]["refill"].is_null() && !can(&stage, "refill"), "{name}");
    }
}

#[test]
fn refilling_is_switched_by_a_person_and_nobody_else() {
    for name in ["bambu-a1", "bambu-h2s", "creality-k2", "creality-two"] {
        let stage = Stage::online(name);
        stage.until("the setting", 5, || stage.now()["status"]["refill"] == false && can(&stage, "refill"));
        assert!(!stage.printer.machine().refill && stage.printer.machine().orders.is_empty(), "{name}: nothing by itself");
        for on in [true, false] {
            assert_eq!(stage.act("refill", json!({"on": on}))["ok"], true, "{name}");
            stage.until("the printer", 5, || stage.printer.machine().refill == on && stage.now()["status"]["refill"] == on);
        }
    }
    // these say how it stands, but it is set up there
    let stage = Stage::online("happy-hare");
    assert_eq!(stage.now()["status"]["refill"], false);
    assert_eq!(stage.act("refill", json!({"on": true}))["error"]["kind"], "unsupported");
}

/// An older printer hangs up on the question how its boxes are set. It is asked once, and everything else goes on.
#[test]
fn a_box_that_does_not_know_the_question() {
    let stage = Stage::with("creality-k2", |f| f.touchy_config = true);
    stage.connect();
    stage.link("online");
    stage.until("its slots", 10, || slots(&stage).len() == 5);
    assert!(!can(&stage, "refill") && can(&stage, "slots"));
    assert_eq!(stage.act("light", json!({"on": true}))["ok"], true);
}

/// An H2S can take one color from the spool holder and the other from its units, an A1 cannot.
#[test]
fn the_holder_beside_the_units() {
    for (name, beside) in [("bambu-h2s", true), ("bambu-a1", false), ("creality-k2", false)] {
        let stage = Stage::online(name);
        let slots = stage.now()["status"]["slots"].clone();
        let holder = slots.as_array().unwrap().iter().find(|s| s["external"] == true).unwrap();
        assert_eq!(holder["beside"], beside, "{name}");
        let other = slots.as_array().unwrap().iter().find(|s| s["external"] == false && s["material"] == "PLA").unwrap();
        let two = json!([{"material": "PLA", "color": "#FF0000"}, {"material": "PLA", "color": "#FFFFFF"}]);
        let out = stage.call("printers.unit_check", json!({"id": stage.id(), "filaments": two, "chosen": [other["id"], holder["id"]]}));
        assert_eq!(out["heaviest"] == "stop", !beside, "{name}: {out}");
    }
    let stage = Stage::online("bambu-h2s");
    assert_eq!(print(&stage, &["0", "ext254"])["state"], "done");
    let machine = stage.printer.machine();
    let order = machine.orders.iter().find(|o| o["command"] == "project_file").unwrap();
    assert_eq!((&order["ams_mapping"], &order["use_ams"]), (&json!([0, -1]), &json!(true)));
    assert_eq!(order["ams_mapping2"], json!([{"ams_id": 0, "slot_id": 0}, {"ams_id": 255, "slot_id": 0}]));
}

#[test]
fn happy_hare_prints_from_the_chosen_gates() {
    let stage = Stage::online("happy-hare");
    assert!(can(&stage, "slots"));
    assert_eq!(print(&stage, &["1", "0"])["state"], "done");
    let machine = stage.printer.machine();
    assert_eq!(machine.gates, [1, 0, 2, 3], "the tools the print does not use stay as they are");
    let place = |what: &str| {
        machine.orders.iter().position(|o| o.to_string().contains(what)).unwrap_or_else(|| panic!("{what}: {:?}", machine.orders))
    };
    assert!(place("MMU_TTG_MAP") < place("printer.print.start"));
}

#[test]
fn a_qidi_prints_from_the_chosen_slots() {
    let stage = Stage::online("qidi-box");
    assert_eq!(print(&stage, &["5", "0"])["state"], "done");
    let kept = stage.printer.machine().kept.clone();
    assert_eq!(json!(kept), json!({"enable_box": 1, "value_t0": "slot5", "value_t1": "slot0"}));
}

/// The choice did not arrive: then nothing is printed at all, instead of a print from the wrong spool.
#[test]
fn no_print_without_the_right_slots() {
    for name in ["happy-hare", "qidi-box"] {
        let stage = Stage::with(name, |f| f.refuse_start = true);
        stage.connect();
        stage.link("online");
        let end = print(&stage, &["1", "0"]);
        assert_eq!(end["state"], "error", "{name}: {end}");
        assert!(end["error"]["text"].as_str().unwrap().contains("did not take the choice of slots"), "{name}: {end}");
        assert!(!stage.printer.machine().orders.iter().any(|o| o.to_string().contains("print.start")), "{name}");
    }
    let stage = Stage::online("happy-hare");
    let end = print(&stage, &["0", "0", "0", "0", "1"]);
    assert!(end["error"]["text"].as_str().unwrap().contains("more filaments than the printer has slots"), "{end}");
}

#[test]
fn a_prusa_asks_at_its_own_screen() {
    let stage = Stage::with("prusa-mmu3", |f| f.asks_first = true);
    stage.connect();
    stage.link("online");
    assert!(!can(&stage, "slots"), "there is no way to tell it");
    assert_eq!(print(&stage, &[])["state"], "done", "the file is there and the printer has taken the order");
    stage.reach(&["attention"]);
    let problem = stage.now()["status"]["problems"][0]["text"].as_str().unwrap().to_owned();
    assert!(problem.contains("check it and tap Print there"), "{problem}");
    // a printer without a unit is not told about a list it does not have
    let stage = Stage::with("prusalink", |f| f.asks_first = true);
    stage.connect();
    stage.link("online");
    print(&stage, &[]);
    stage.reach(&["attention"]);
    assert_eq!(stage.now()["status"]["problems"][0]["text"], "The printer waits for you at its screen.");
}

#[test]
fn what_is_said_before_printing() {
    let stage = Stage::online("creality-two");
    stage.until("its slots", 5, || slots(&stage).len() == 9);
    let ask = |filaments: Value, chosen: Value, rest: Value| {
        let mut args = json!({"id": stage.id(), "filaments": filaments, "rest": rest});
        if chosen.is_array() {
            args["chosen"] = chosen;
        }
        stage.call("printers.unit_check", args)
    };
    let green = json!([{"material": "PLA", "color": "#00FF00", "grams": 60}]);
    // proposed by itself: the nearest color of the same material
    let out = ask(green.clone(), Value::Null, Value::Null);
    assert_eq!(out["chosen"], json!(["1-1"]), "{out}");
    let text =
        "Slot 1B may run out: 60 g needed, about 40 g left. Slot 1C has the same: switch on refilling, and the printer goes on with it.";
    assert_eq!(out["words"], json!([[{"weight": "care", "text": text}]]));
    assert_eq!(out["heaviest"], "care");
    assert_eq!(stage.act("refill", json!({"on": true}))["ok"], true);
    stage.until("the setting", 5, || stage.now()["status"]["refill"] == true);
    let out = ask(green.clone(), json!(["1-1"]), Value::Null);
    assert!(out["words"][0][0]["text"].as_str().unwrap().ends_with("The printer then goes on with slot 1C, which has the same."), "{out}");
    // somebody has weighed the spool
    let out = ask(green.clone(), json!(["1-1"]), json!({"1-1": 75.0}));
    assert_eq!((&out["heaviest"], &out["words"]), (&Value::Null, &json!([[]])));
    let out = ask(green, json!(["2-0"]), Value::Null);
    assert_eq!(
        (out["heaviest"].as_str(), out["words"][0][0]["text"].as_str()),
        (Some("ask"), Some("Slot 2A has PETG, the plate wants PLA."))
    );

    // what was taken over once is compared with what hangs there now
    let before = stage.now()["status"]["slots"].clone();
    let changed = |before: &Value| stage.call("printers.unit_changed", json!({"id": stage.id(), "before": before}));
    assert_eq!(changed(&before), json!([]));
    let mut old = before.clone();
    old[0]["material"] = json!("ABS");
    old[3] = json!({"id": "1-3", "label": "1D", "material": "PLA", "filled": true, "colors": ["#FFFFFF"]});
    assert_eq!(changed(&old), json!(["Slot 1A had ABS, now it has PLA.", "Slot 1D is empty now."]));
}

#[test]
fn a_choice_and_what_comes_with_it() {
    let stage = Stage::new("creality-k2");
    let plan = |model: &str, with: &str| stage.call("printers.unit_plan", json!({"model": model, "with": with}));
    let p = plan("Prusa CORE One", "indx:8*1");
    assert_eq!(
        (&p["model"], &p["slots"], &p["order"], &p["tools"], &p["purge"]),
        (&json!("Prusa CORE One INDX 8T"), &json!(8), &json!("file"), &json!(true), &json!("little"))
    );
    assert!(p["why"].as_str().unwrap().starts_with("Your printer takes the order from the file") && p["trouble"].is_null());
    let p = plan("Bambu Lab H2S", "ams_2_pro*2+ams_ht*1");
    assert_eq!((&p["model"], &p["slots"], &p["say"]), (&json!("Bambu Lab H2S"), &json!(9), &json!("2 AMS 2 Pro and 1 AMS HT")));
    assert_eq!(p["labels"], json!(["A1", "A2", "A3", "A4", "B1", "B2", "B3", "B4", "HT-A"]));
    assert!(plan("Creality K1", "cfs_c*2")["trouble"].as_str().unwrap().contains("takes one CFS-C"));
    assert_eq!(plan("Voron", "none")["slots"], 0);
    assert_eq!(stage.hub.call("printers.unit_plan", &json!({"model": "x", "with": "nonsense"})).unwrap_err().kind.name(), "argument");
    let u = stage.call("printers.units", json!({"model": "Creality K1C_CFS-C"}));
    assert_eq!(
        (&u["has"], &u["seen"], &u["known"], &u["offers"][0]["name"]),
        (&json!("cfs_c*1"), &Value::Null, &json!(true), &json!("CFS-C"))
    );
    // by hand, without any printer
    let out = stage.call("printers.unit_check", json!({"filaments": [{"material": "PLA", "color": "#FF0000"}, {"material": "PETG", "color": "#FF0000", "used": false}],
        "places": [{"id": "0", "label": "Tool 1", "material": "PETG", "filled": true}, {"id": "1", "label": "Tool 2", "material": "PLA", "color": "#EE0000", "filled": true}]}));
    assert_eq!((&out["chosen"], &out["heaviest"]), (&json!(["1", null]), &Value::Null), "{out}");
}

#[test]
fn every_simulated_printer_has_its_name_once() {
    let mut all: Vec<_> = NAMES.iter().chain(WITH_UNITS).collect();
    all.sort_unstable();
    let count = all.len();
    all.dedup();
    assert_eq!(all.len(), count);
}

/// What a real K2 Plus taught: see `Sort::Real` in the stand-in.
#[test]
fn a_real_k2_plus() {
    let start = std::time::Instant::now();
    let stage = Stage::online("creality-real");
    // it never answers how much room it has, and nobody waits for that
    assert!(start.elapsed() < std::time::Duration::from_millis(1200), "{:?}", start.elapsed());
    stage.until("its boxes", 5, || stage.now()["status"]["refill"].is_boolean());
    let now = stage.now();
    let status = &now["status"];
    assert_eq!((&status["storage"], &status["camera"], &status["state"]), (&Value::Null, &json!("webrtc"), &json!("idle")), "{status}");
    // it says 100 percent of each spool, but a person has set them: nobody has measured anything
    for slot in status["slots"].as_array().unwrap() {
        assert_eq!(slot["percent"], Value::Null, "{slot}");
    }
    assert_eq!((&status["slots"][0]["filled"], &status["slots"][0]["label"]), (&Value::Null, &json!("Spool holder")));
    // while it homes it is busy, although its state stays what the last print left
    stage.printer.machine().doing = Doing::Finished;
    stage.until("the end of a print", 5, || stage.now()["status"]["state"] == "finished");
    stage.printer.machine().homing = Some(std::time::Instant::now());
    stage.until("homing", 5, || stage.now()["status"]["stage"] == "Homing");
    assert_eq!(stage.now()["status"]["state"], "busy");
    stage.until("its end", 5, || stage.now()["status"]["state"] == "finished");
    // its settings for the box have other names than those of the next software, and all of them go back
    assert_eq!(stage.act("refill", json!({"on": true}))["ok"], true);
    assert_eq!(stage.now()["status"]["refill"], true);
    // the presets as OrcaSlicer has them for this printer
    let known: Vec<Value> = [
        ("Generic PLA @K2 Plus-all", "PLA"),
        ("Panchroma PLA Satin @K2 Plus-all", "PLA"),
        ("Panchroma PLA Matte @K2 Plus-all", "PLA"),
        ("Hyper PLA @K2 Plus-all", "PLA"),
    ]
    .iter()
    .map(|(name, material)| json!({"name": name, "material": material}))
    .collect();
    let out = stage.call("printers.presets", json!({"id": stage.id(), "presets": known}));
    let names: Vec<&str> = out.as_array().unwrap().iter().map(|s| s["preset"].as_str().unwrap_or("-")).collect();
    let matte = "Panchroma PLA Matte @K2 Plus-all";
    assert_eq!(names, [matte, matte, matte, "Generic PLA @K2 Plus-all"], "{out}");
}

/// It films every print because its owner has set it so. A print from here keeps that, unless somebody says otherwise.
#[test]
fn the_timelapse_setting_of_a_real_k2_plus() {
    let stage = Stage::online("creality-real");
    let elapse = |stage: &Stage| stage.now()["status"]["timelapse"].clone();
    let told = |stage: &Stage| stage.printer.machine().orders.iter().filter(|o| o.to_string().contains("videoElapse")).count();
    assert_eq!(elapse(&stage), true);
    stage.until("its boxes", 5, || stage.now()["status"]["slots"].as_array().is_some_and(|s| s.len() == 5));
    assert_eq!(print(&stage, &["1-0", "1-2"])["state"], "done");
    assert_eq!((told(&stage), elapse(&stage)), (0, json!(true)));
    let stage = Stage::online("creality-real");
    let filaments = json!([{"material": "PLA", "color": "#FF0000", "slot": "1-0"}]);
    assert_eq!(stage.end_of(&send_job(&stage, 2000, true, json!({"filaments": filaments, "timelapse": false})))["state"], "done");
    stage.until("the setting", 5, || elapse(&stage) == false);
    assert_eq!(told(&stage), 1);
}
