//! Every lesson is done from beginning to end by its own instructions, through the same door as the app. A change of the
//! tool that breaks a lesson fails here.

use serde_json::{Value, json};
use std::ffi::{CStr, CString};

fn call(c: Value) -> Value {
    let c = CString::new(c.to_string()).unwrap();
    let a = unsafe { cadkit::ffi::cad_call(c.as_ptr()) };
    let v: Value = serde_json::from_str(unsafe { CStr::from_ptr(a) }.to_str().unwrap()).unwrap();
    unsafe { cadkit::ffi::cad_text_free(a) };
    assert!(v["error"].is_null(), "{c:?}: {v}");
    v["ok"].clone()
}
fn settled() -> Value {
    call(json!({ "do": "settle", "seconds": 60 }))
}

#[test]
fn every_lesson_can_be_done_as_it_says() {
    extern "C" fn news() {}
    cadkit::ffi::cad_start(news);
    let fonts = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/fonts/HarmonyOS_Sans_SC_Regular.ttf");
    let folder = std::env::temp_dir().join(format!("cadkit-lessons-{}", std::process::id()));
    call(json!({ "do": "prepare", "font": fonts, "folder": folder }));
    // the user's own work, before and after
    call(json!({ "do": "new" }));
    call(json!({ "do": "arm", "kind": "cone" }));
    call(json!({ "do": "set", "key": "height", "value": "33" }));
    let own = settled();

    let list = lessons::read(cadkit::teach::EASY).unwrap();
    let mut done = Vec::new();
    assert_eq!(call(json!({ "do": "lessons" })).as_array().unwrap().len(), list.len());
    for l in &list {
        let mut s = call(json!({ "do": "lesson", "id": l.id }));
        for (n, step) in l.steps.iter().enumerate() {
            assert_eq!((s["lesson"]["id"].as_str(), s["lesson"]["at"].as_u64()), (Some(l.id.as_str()), Some(n as u64)), "{}: {}", l.id, step.title);
            // what a step points at has to exist
            let target = step.target.as_deref().unwrap_or("hint");
            let (kind, name) = target.split_once(':').unwrap_or((target, ""));
            let there = match kind {
                "tool" => ["round", "bevel", "hollow", "thread", "repeat", "mirror", "draw"].contains(&name) || !s["pen"].is_null() && ["line", "rectangle", "circle", "arc", "erase", "move"].contains(&name) || cadkit::shapes::Kind::ALL.iter().any(|k| json!(k) == name),
                "size" => s["marks"].as_array().unwrap().iter().any(|m| m["key"] == name),
                "value" => name == "text" && s["text"].is_string() || s["values"].as_array().unwrap().iter().any(|v| v["key"] == name || v["name"] == name),
                "how" => s["how"].is_string(),
                "main" | "hint" | "undo" | "mode" => true,
                // a rule is offered as soon as the right things are picked
                "rule" => !s["pen"].is_null(),
                // the bar over what is picked
                "act" if name.starts_with("mate:") => s["mates"].as_array().unwrap().iter().any(|a| Some(a.as_str().unwrap()) == name.strip_prefix("mate:")),
                "again" => s["again"].is_string(),
                "act" => s["actions"].as_array().unwrap().iter().any(|a| a == name),
                "done" => !s["pen"].is_null(),
                _ => false,
            };
            assert!(there, "{}: {:?} points at {target}, which is not to be seen", l.id, step.title);
            if step.until.is_some() {
                assert!(!step.show.is_empty(), "{}: nobody knows how to do {:?}", l.id, step.title);
                for c in &step.show { call(c.clone()); }
                s = settled();
                if s["lesson"]["at"] == n { s = call(json!({ "do": "show" })) }
            } else {
                s = call(json!({ "do": "lesson_next" }));
            }
            done.push((l.id.clone(), n + 1, s["volume"].as_f64().unwrap(), s["steps"].as_array().unwrap().len()));
            assert!(s["message"].is_null() || s["lesson"].is_null(), "{}: {:?} leaves a complaint: {}", l.id, step.title, s["message"]);
            assert!(s["steps"].as_array().unwrap().iter().all(|s| s["left_out"] == false), "{}: {:?}", l.id, step.title);
        }
        assert!(s["lesson"].is_null(), "{} is over", l.id);
        let back = settled();
        assert_eq!((&back["steps"], &back["volume"], &back["can_undo"]), (&own["steps"], &own["volume"], &own["can_undo"]), "after {} the user's design is as it was", l.id);
    }
    // a step that is skipped is done by the lesson: after it everything is there as if it had been followed
    for l in &list {
        // (Easy again: the first step of one of them is to leave it)
        call(json!({ "do": "pen_more", "on": false }));
        call(json!({ "do": "lesson", "id": l.id }));
        for n in 1..l.steps.len() {
            call(json!({ "do": "lesson_next" }));
            let s = settled();
            assert_eq!(s["lesson"]["at"], n, "{}", l.id);
            let is = done.iter().find(|d| d.0 == l.id && d.1 == n).unwrap();
            assert!((s["volume"].as_f64().unwrap() - is.2).abs() < 1e-6 * is.2.max(1.0) && s["steps"].as_array().unwrap().len() == is.3, "{}, skipped to {n}: {} instead of {is:?}", l.id, s["volume"]);
        }
        call(json!({ "do": "lesson_next" }));
        assert!(settled()["lesson"].is_null() && settled()["volume"] == own["volume"], "{} is over", l.id);
    }
    // the wrong face: a jar without a side takes no thread, so the lesson waits until the top is open and the side is closed
    call(json!({ "do": "lesson", "id": "jar" }));
    for c in &list.iter().find(|l| l.id == "jar").unwrap().steps[0].show { call(c.clone()); }
    assert_eq!(settled()["lesson"]["at"], 1);
    let touch = |ray: [f64; 8]| { call(json!({ "do": "touch", "phase": 4, "ray": ray })); settled()["lesson"]["at"].clone() };
    let side = [0.0, -230.0, 20.0, 0.0, 1.0, 0.0, 0.2, 200.0];
    call(json!({ "do": "arm", "kind": "hollow" }));
    assert_eq!(touch(side), 1);
    call(json!({ "do": "undo" }));
    call(json!({ "do": "arm", "kind": "hollow" }));
    assert_eq!(touch([0.0, 0.0, 250.0, 0.0, 0.0, -1.0, 0.2, 200.0]), 2);
    call(json!({ "do": "lesson_leave" }));
    // left in the middle
    call(json!({ "do": "lesson", "id": "first-part" }));
    call(json!({ "do": "arm", "kind": "box" }));
    call(json!({ "do": "lesson_leave" }));
    assert_eq!(settled()["volume"], own["volume"]);
    let at = |id: &str| call(json!({ "do": "lessons" })).as_array().unwrap().iter().find(|l| l["id"] == id).unwrap()["at"].clone();
    assert_eq!(at("first-part"), 1);
    // how far everything is stays known when the app ends
    let kept: Vec<(String, usize)> = serde_json::from_slice(&std::fs::read(folder.with_extension("lessons")).unwrap()).unwrap();
    assert!(kept.contains(&("first-part".into(), 1)) && kept.iter().filter(|k| k.0 == "spacer").all(|k| k.1 == 4) && kept.len() == list.len(), "{kept:?}");
    // and gone on with: what was done before is there again
    let s = call(json!({ "do": "lesson", "id": "box-with-lid", "at": 5 }));
    assert_eq!((s["lesson"]["at"].as_u64(), s["parts"].as_u64()), (Some(5), Some(2)));
    call(json!({ "do": "lesson_leave" }));
    assert_eq!(settled()["volume"], own["volume"]);
    let _ = std::fs::remove_file(folder.with_extension("lessons"));
    let _ = std::fs::remove_dir_all(folder);
}
