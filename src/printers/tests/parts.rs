//! Leaving out one part of a running print: the right one, never the last one, and a clear word when it is not possible.

#![cfg(feature = "standins")]

mod common;
use common::*;
use printers::parts::{test_plates, test_project};
use printers::standin::Doing;
use serde_json::{Value, json};
use std::time::Duration;

/// Two copies of a clip and a lid, as our slicing writes them; the lid stands between the clips.
const CODE: &str = "; made up\n\
EXCLUDE_OBJECT_DEFINE NAME=Clip.stl_id_0_copy_0 CENTER=50,50 POLYGON=[[40,40],[60,40],[60,60],[40,60],[40,40]]\n\
EXCLUDE_OBJECT_DEFINE NAME=Clip.stl_id_0_copy_1 CENTER=150,50 POLYGON=[[140,40],[160,40],[160,60],[140,60],[140,40]]\n\
EXCLUDE_OBJECT_DEFINE NAME=Lid.stl_id_1_copy_0 CENTER=100,50 POLYGON=[[90,40],[110,40],[110,60],[90,60],[90,40]]\nG28\n";

const TELLING: [&str; 4] = ["creality-k2", "creality-new", "moonraker", "moonraker-k2"];

fn print(stage: &Stage, bytes: &[u8], plate: u32) {
    let bambu = stage.id().starts_with("bambu");
    let path = stage.dir.join(if bambu { "Clips.gcode.3mf" } else { "Clips.gcode" });
    std::fs::write(&path, bytes).unwrap();
    stage.printer.machine().print_time = Duration::from_secs(120);
    let args = json!({"id": stage.id(), "file": path, "start": true, "options": {"plate": plate}});
    let end = stage.end_of(&stage.call("printers.send", args));
    assert_eq!((&end["state"], &end["started"]), (&json!("done"), &json!(true)), "{end}");
    stage.reach(&["printing"]);
}

fn stop(stage: &Stage) {
    stage.act("stop", json!({}));
    stage.until("the end", 5, || stage.printer.machine().doing == Doing::Stopped);
    stage.reach(&["stopped"]);
}

fn parts(stage: &Stage) -> Value {
    let job = stage.call("printers.parts", json!({"id": stage.id()}));
    stage.event("printer_parts", &job, |_| true)
}

/// What a finger hits: the parts whose outline is around this point.
fn tap(plan: &Value, x: f64, y: f64) -> Vec<(String, String)> {
    let inside = |outline: &Value| {
        let points: Vec<(f64, f64)> =
            outline.as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect();
        let next = points.iter().cycle().skip(1);
        points.iter().zip(next).filter(|(a, b)| (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0).count() % 2 == 1
    };
    let all = plan["parts"].as_array().unwrap().iter();
    let hit = all.filter(|p| p["outlines"].as_array().unwrap().iter().any(inside));
    hit.map(|p| (p["id"].as_str().unwrap().to_owned(), p["name"].as_str().unwrap().to_owned())).collect()
}

fn skipped(stage: &Stage) -> Vec<String> {
    let now = stage.now();
    now["status"]["parts"]["skipped"].as_array().map(|l| l.iter().map(|s| s.as_str().unwrap().to_owned()).collect()).unwrap_or_default()
}

fn can(stage: &Stage) -> bool {
    may(stage, "skip")
}

fn may(stage: &Stage, what: &str) -> bool {
    stage.now()["status"]["can"].as_array().unwrap().iter().any(|c| c == what)
}

#[test]
fn the_part_that_was_tapped_and_never_the_last() {
    for name in TELLING {
        let stage = Stage::online(name);
        assert!(!can(&stage), "{name}: nothing is printing");
        assert_eq!(parts(&stage)["error"]["kind"], "not_found", "{name}");
        print(&stage, CODE.as_bytes(), 1);
        stage.act("pause", json!({}));
        stage.reach(&["paused"]);
        // Klipper tells by itself; whether a Creality printer can do it is only known after a question
        if name.starts_with("creality") {
            stage.until("the question", 5, || may(&stage, "may_skip"));
            assert!(!can(&stage));
            parts(&stage);
        }
        stage.until("skip", 5, || can(&stage) && !may(&stage, "may_skip"));
        let plan = parts(&stage);
        assert_eq!(plan["now"]["count"], 3, "{name}: {plan}");
        if name.starts_with("moonraker") {
            assert_eq!(plan["area"], json!([22.0, 0.0, 178.0, 116.7]));
        }
        // the second clip is the one on the right
        let hit = tap(&plan, 150.0, 50.0);
        assert_eq!(hit, [("CLIP.STL_ID_0_COPY_1".to_owned(), "Clip (2)".to_owned())], "{name}");
        assert_eq!((tap(&plan, 50.0, 50.0)[0].1.as_str(), tap(&plan, 100.0, 50.0)[0].1.as_str()), ("Clip (1)", "Lid"));
        let reply = stage.act("skip", json!({"parts": [hit[0].0]}));
        assert_eq!(reply["ok"], true, "{name}: {reply}");
        assert_eq!(stage.printer.machine().skipped, ["CLIP.STL_ID_0_COPY_1"], "{name}");
        stage.until("the report", 5, || skipped(&stage) == ["CLIP.STL_ID_0_COPY_1"]);
        // both that are left at once: no; and nothing was sent
        let orders = stage.printer.machine().orders.len();
        let reply = stage.act("skip", json!({"parts": ["CLIP.STL_ID_0_COPY_0", "LID.STL_ID_1_COPY_0"]}));
        assert_eq!((&reply["error"]["kind"], &reply["error"]["text"]), (&json!("refused"), &json!("At least one part has to stay.")));
        assert_eq!(stage.act("skip", json!({"parts": ["SOMETHING"]}))["error"]["kind"], "not_found");
        // the same again changes nothing
        assert_eq!(stage.act("skip", json!({"parts": ["CLIP.STL_ID_0_COPY_1"]}))["ok"], true);
        assert_eq!(stage.printer.machine().orders.len(), orders, "{name}");
        assert_eq!(stage.act("skip", json!({"parts": ["LID.STL_ID_1_COPY_0"]}))["ok"], true, "{name}");
        stage.until("no more choice", 5, || !can(&stage));
        assert_eq!(stage.act("skip", json!({"parts": ["CLIP.STL_ID_0_COPY_0"]}))["ok"], false);
        let (gone, doing) = {
            let m = stage.printer.machine();
            (m.skipped.len(), m.doing)
        };
        assert_eq!((gone, doing), (2, Doing::Paused), "{name}");
        // the next print begins with all of them
        stop(&stage);
        assert!(stage.now()["status"]["parts"].is_null() && !can(&stage));
        print(&stage, CODE.as_bytes(), 1);
        assert_eq!((skipped(&stage), &parts(&stage)["now"]["count"]), (vec![], &json!(3)), "{name}");
    }
}

#[test]
fn creality_waits_until_the_head_is_elsewhere() {
    let stage = Stage::online("creality-k2");
    print(&stage, CODE.as_bytes(), 1);
    // a person sees the parts before one of them can be tapped, and only then the printer has said that it can leave one out
    assert_eq!(stage.act("skip", json!({"parts": ["CLIP.STL_ID_0_COPY_1"]}))["error"]["kind"], "unsupported");
    parts(&stage);
    let mut busy = 0;
    for _ in 0..40 {
        let Some(now) = stage.printer.machine().current() else { continue };
        let reply = stage.act("skip", json!({"parts": [now]}));
        // the head may have moved on in between
        if reply["ok"] == true {
            break;
        }
        assert_eq!(reply["error"]["kind"], "busy", "{reply}");
        busy += 1;
    }
    assert!(busy > 0);
}

#[test]
fn the_newest_creality_software_wants_pictures() {
    for name in ["creality-k2", "creality-new"] {
        let code = format!(
            "; THUMBNAIL_BLOCK_END\n; EXECUTABLE_BLOCK_START\n{CODE}M83\n{}; EXECUTABLE_BLOCK_END\n; printable_area = 0x0,200x0,200x200,0x200\n",
            ["Clip.stl_id_0_copy_0", "Clip.stl_id_0_copy_1", "Lid.stl_id_1_copy_0"]
                .map(|n| format!("EXCLUDE_OBJECT_START NAME={n}\nG1 X5 Y5\nG1 X9 Y5 E1\nEXCLUDE_OBJECT_END NAME={n}\n"))
                .concat()
        );
        let stage = Stage::with(name, |f| (f.pictures, f.no_names) = (true, true));
        stage.connect();
        stage.link("online");
        print(&stage, code.as_bytes(), 1);
        stage.act("pause", json!({}));
        stage.reach(&["paused"]);
        let plan = parts(&stage);
        // the plate is 200 mm wide and the picture 300 dots: the second clip on the right, at the front
        let hit = tap(&plan, 225.0, 75.0);
        assert_eq!(hit, [("2".to_owned(), "Clip (2)".to_owned())], "{name}: {plan}");
        assert_eq!((tap(&plan, 75.0, 75.0)[0].0.as_str(), tap(&plan, 150.0, 75.0)[0].1.as_str()), ("1", "Lid"));
        let reply = stage.act("skip", json!({"parts": ["2"]}));
        assert_eq!(reply["ok"], true, "{name}: {reply}");
        assert_eq!(stage.printer.machine().order("excludeObjectIds"), Some(&json!([2])));
        stage.until("the report", 5, || skipped(&stage) == ["2"]);
        assert_eq!(stage.act("skip", json!({"parts": ["1", "3"]}))["error"]["kind"], "refused");
        assert_eq!(stage.act("skip", json!({"parts": ["3"]}))["ok"], true);
        stage.until("no more choice", 5, || !can(&stage));
        assert!(stage.dir.read_dir().unwrap().count() == 1, "nothing is left beside the file");
        // a file that came from elsewhere has no pictures; then the names, and without them a clear word
        stop(&stage);
        let start = |stage: &Stage| {
            let mut machine = stage.printer.machine();
            machine.files.insert("old.gcode".into(), CODE.as_bytes().to_vec());
            assert!(machine.start("old.gcode"));
        };
        start(&stage);
        stage.reach(&["printing"]);
        let answer = parts(&stage);
        assert_eq!(answer["error"]["text"], "This printer's software does not take this from here.", "{answer}");
        assert!(answer["error"]["hint"].as_str().unwrap().contains("use its screen"));
        stage.printer.faults(|f| f.no_names = false);
        assert_eq!(parts(&stage)["parts"][1]["id"], "CLIP.STL_ID_0_COPY_1");
    }
}

#[test]
fn files_without_names_and_old_software() {
    let unnamed = json!("This print file does not name its parts.");
    for name in TELLING {
        let stage = Stage::online(name);
        print(&stage, b"; no names\nG28\n", 1);
        let answer = parts(&stage);
        assert_eq!((&answer["error"]["kind"], &answer["error"]["text"]), (&json!("not_found"), &unnamed), "{name}");
        assert!(!answer["error"]["hint"].as_str().unwrap().is_empty());
        assert_eq!(stage.act("skip", json!({"parts": ["X"]}))["ok"], false, "{name}");
        // only one: nothing to choose from
        stop(&stage);
        let one: String = CODE.lines().take(2).map(|l| format!("{l}\n")).collect();
        print(&stage, one.as_bytes(), 1);
        assert_eq!(parts(&stage)["parts"].as_array().unwrap().len(), 1);
        stage.until("no choice", 5, || !can(&stage));
    }
    let stage = Stage::online("creality-k1c");
    print(&stage, CODE.as_bytes(), 1);
    assert!(may(&stage, "may_skip") && !can(&stage));
    assert_eq!(parts(&stage)["error"]["kind"], "unsupported");
    assert!(!may(&stage, "may_skip") && !can(&stage), "it was asked and did not answer");
    let stage = Stage::online("bambu-a1");
    print(&stage, &test_project(&[(1, "a"), (2, "b")], true), 1);
    assert!(!can(&stage), "this one does not say that it can");
    assert_eq!(stage.act("skip", json!({"parts": ["1"]}))["error"]["kind"], "unsupported");
}

#[test]
fn silence_is_not_a_yes() {
    for name in ["creality-k2", "bambu-p2s"] {
        let stage = Stage::online(name);
        let bambu = name.starts_with("bambu");
        let file = if bambu { test_project(&[(11, "Clip"), (12, "Clip"), (13, "Lid")], true) } else { CODE.as_bytes().to_vec() };
        print(&stage, &file, 1);
        stage.act("pause", json!({}));
        stage.reach(&["paused"]);
        let plan = parts(&stage);
        stage.printer.faults(|f| f.ignore_orders = true);
        let id = plan["parts"][0]["id"].clone();
        let reply = stage.act("skip", json!({"parts": [id]}));
        assert_eq!(reply["error"]["kind"], "timeout", "{name}: {reply}");
    }
}

#[test]
fn bambu_numbers_belong_to_the_plate_that_prints() {
    let stage = Stage::online("bambu-p2s");
    let file = test_plates(&[&[(11, "Clip"), (12, "Clip")], &[(70_021, "Clip"), (22, "Lid"), (23, "Clip")]], true);
    print(&stage, &file, 2);
    let plan = parts(&stage);
    // the test picture has two rows of two: the first clip at the back on the left, the second in front of it
    assert_eq!(tap(&plan, 32.0, 96.0), [("70021".to_owned(), "Clip (1)".to_owned())]);
    assert_eq!(tap(&plan, 32.0, 32.0), [("23".to_owned(), "Clip (2)".to_owned())]);
    assert_eq!(tap(&plan, 96.0, 96.0), [("22".to_owned(), "Lid".to_owned())]);
    assert!(tap(&plan, 96.0, 32.0).is_empty());
    let reply = stage.act("skip", json!({"parts": ["23"]}));
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(stage.printer.machine().order("obj_list"), Some(&json!([23])));
    assert_eq!(skipped(&stage), ["23"]);
    assert!(can(&stage) && stage.now()["status"]["parts"]["count"] == 3);
    // a number of the other plate
    assert_eq!(stage.act("skip", json!({"parts": ["11"]}))["error"]["kind"], "not_found");
    assert_eq!(stage.act("skip", json!({"parts": ["22", "70021"]}))["error"]["kind"], "refused");
    assert_eq!(stage.act("skip", json!({"parts": ["22"]}))["ok"], true);
    assert!(!can(&stage), "only one is left");
    // a file with one part: nothing to choose from, right from the start
    stop(&stage);
    print(&stage, &test_project(&[(5, "Hook")], true), 1);
    assert!(!can(&stage) && stage.now()["status"]["parts"]["count"] == 1);
}

#[test]
fn bambu_files_that_somebody_else_sent() {
    let ours = test_plates(&[&[(11, "Clip"), (12, "Clip")], &[(21, "Clip"), (22, "Lid"), (23, "Clip")]], true);
    let (one, other) = (test_project(&[(11, "Clip"), (12, "Clip")], true), test_project(&[(31, "Clip"), (32, "Clip")], true));
    let begin = |places: &[(&str, &[u8])], plate: u32| {
        let stage = Stage::online("bambu-p2s");
        {
            let mut machine = stage.printer.machine();
            for (place, bytes) in places {
                machine.files.insert((*place).to_owned(), bytes.to_vec());
            }
            machine.print_time = Duration::from_secs(120);
            machine.plate = plate;
            assert!(machine.start("Clips.gcode.3mf"));
        }
        stage.reach(&["printing"]);
        let plan = parts(&stage);
        (stage, plan)
    };
    // out of the maker's folder, the second plate
    let (stage, plan) = begin(&[("cache/Clips.gcode.3mf", &ours)], 2);
    let ids: Vec<_> = plan["parts"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["21", "22", "23"], "{plan}");
    // from now on without fetching it again
    stage.printer.machine().files.clear();
    assert_eq!(parts(&stage)["parts"], plan["parts"]);
    // nobody says which plate it is
    let (stage, plan) = begin(&[("cache/Clips.gcode.3mf", &ours)], 0);
    assert_eq!(plan["error"]["kind"], "unsupported", "{plan}");
    assert_eq!(stage.act("skip", json!({"parts": ["21"]}))["error"]["kind"], "not_found", "without the picture nothing is skipped");
    // two files of the same name with other parts
    let (_, plan) = begin(&[("Clips.gcode.3mf", &other), ("cache/Clips.gcode.3mf", &one)], 1);
    assert_eq!(plan["error"]["kind"], "unsupported", "{plan}");
    // an older one with another number of layers does not count
    let mut old = other.clone();
    let at = old.windows(24).position(|w| w == b"total layer number: 100\n").unwrap();
    old[at + 20] = b'2';
    let (_, plan) = begin(&[("Clips.gcode.3mf", &old), ("cache/Clips.gcode.3mf", &one)], 1);
    assert_eq!(plan["parts"][0]["id"], "11", "{plan}");
    // not there at all, and one that marks nothing
    let (_, plan) = begin(&[], 1);
    assert_eq!(plan["error"]["text"], "The file of this print is not to be found on the printer.");
    let (_, plan) = begin(&[("Clips.gcode.3mf", &test_project(&[(1, "a"), (2, "b")], false))], 1);
    assert_eq!(plan["error"]["text"], "This print file does not name its parts.");
}
