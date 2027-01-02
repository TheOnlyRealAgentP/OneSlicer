//! The guided examples: their list, their models, their steps and when a step is done. Questions and answers are JSON,
//! the same for the app (through the engine) and for the web page.
//!
//! - `{"op":"list"}`: the examples with their steps.
//! - `{"op":"open", "id", "folder", "guided", "plates", "plate", "objects", "project": name, "settings": {key: value}}`: writes the model
//!   and gives the commands that put it on a free plate, and `keep`, what "leave" needs.
//! - `{"op":"check", "id", "step", "start": state, "now": state}`: is the step done.
//! - `{"op":"leave", "keep", "plates", "objects": [{"name", "plates" or "instances"}], "settings": {key: value}}`: the commands that give back what was there before.
//!
//! - `{"op":"shelf", "resources" or "entries", "group", "search", "own", "favorites", "recent"}`: the useful objects and makers (shelf.rs).
//! - `{"op":"make", "id", "resources", "sizes", "texts"}`: what the design tool builds it from with other values.
//! - `{"op":"place", "id", "resources", "folder", "objects"}`: the commands that put one on a plate.
//!
//! A state: `{"sliced": bool, "slices": n, "saves": n, "height": mm, "settings": {key: value}, "changes": n (color
//! changes and pauses on the plate), "varied": bool, "parts": n (on the plate), "outside": bool (one reaches over
//! the edge), "designing": bool}`.
//! A command: `[name, arguments]`, as the engine takes them.
mod content;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod ffi;
pub mod shelf;

use self::content::{Done, EXAMPLES, Example};
use serde_json::{Map, Value, json};
use std::path::Path;

fn find(id: &str) -> Option<&'static Example> {
    EXAMPLES.iter().find(|e| e.id == id)
}

fn list(resources: &Path) -> Value {
    let examples: Vec<Value> = EXAMPLES
        .iter()
        .map(|e| {
            let steps: Vec<Value> = e.steps.iter().map(|s| json!({"target": s.target, "title": s.title, "text": s.text, "waits": !matches!(s.done, Done::Read)})).collect();
            let picture = Some(resources.join("examples").join(format!("{}.png", e.id))).filter(|p| p.is_file());
            json!({"picture": picture, "id": e.id, "name": e.name, "line": e.line, "minutes": e.minutes, "steps": steps, "learned": e.learned, "next": e.next})
        })
        .collect();
    json!({"examples": examples, "keys": touched()})
}

/// Every process setting an example reads or writes.
fn touched() -> Vec<&'static str> {
    let mut keys: Vec<&str> = EXAMPLES.iter().flat_map(|e| e.touches.iter().copied()).collect();
    keys.sort();
    keys.dedup();
    keys
}

fn set(key: &str, value: &str) -> Value {
    json!(["config.set", {"type": "print", "key": key, "value": value}])
}

/// The example's model as binary STL.
pub fn model(id: &str) -> Option<&'static [u8]> {
    find(id).map(|e| e.model)
}

/// The objects of a project: the name of each and the plates it stands on.
fn objects(q: &Value) -> Vec<(&str, Vec<u64>)> {
    q.as_array()
        .into_iter()
        .flatten()
        .map(|o| {
            let plates = o["plates"].as_array().map(|p| p.iter().filter_map(Value::as_u64).collect::<Vec<_>>());
            let plates = plates.unwrap_or_else(|| o["instances"].as_array().into_iter().flatten().filter_map(|i| i["plate"].as_u64()).collect());
            (o["name"].as_str().unwrap_or(""), plates)
        })
        .collect()
}

fn open(q: &Value) -> Value {
    let Some(e) = q["id"].as_str().and_then(find) else { return json!({"error": "no such example"}) };
    // the file is named after the example: that is the part's name on the plate. A caller without files (the web page)
    // names a "file" of its own and puts the bytes of `model` there itself
    let file = match q["file"].as_str() {
        Some(given) => Path::new(given).to_path_buf(),
        None => {
            let file = Path::new(q["folder"].as_str().unwrap_or("")).join(format!("{}.stl", e.name));
            if let Err(err) = std::fs::write(&file, e.model) {
                return json!({"error": err.to_string()});
            }
            file
        }
    };
    let guided = q["guided"].as_bool().unwrap_or(false);
    let (plates, plate) = (q["plates"].as_u64().unwrap_or(1).max(1), q["plate"].as_u64().unwrap_or(0));
    // the objects of the project, or only their number
    let there = objects(&q["objects"]);
    let empty = there.is_empty() && q["objects"].as_u64().unwrap_or(0) == 0;
    // objects of the person's that happen to carry the name: they stay theirs when the example is left
    let had = there.iter().filter(|(n, _)| *n == e.name).count();
    let mut commands = Vec::new();
    // what the person has stays untouched: the example gets a plate of its own
    if !empty {
        commands.push(json!(["plate.add", {}]));
    }
    let mut before = Map::new();
    if guided {
        for key in e.touches {
            if let Some(v) = q["settings"][*key].as_str() {
                before.insert((*key).into(), json!(v));
            }
        }
        for (key, value) in e.setup {
            if q["settings"][*key].as_str().is_some_and(|now| now != *value) {
                commands.push(set(key, value));
            }
        }
    }
    commands.push(json!(["project.load", {"paths": [file.to_string_lossy()]}]));
    // the part is called like the example, without the file's ending
    commands.push(json!(["object.rename", {"obj": there.len().max(q["objects"].as_u64().unwrap_or(0) as usize), "name": e.name}]));
    json!({"commands": commands, "keep": {"id": e.id, "plates": plates, "plate": plate, "empty": empty, "name": e.name, "had": had, "project": q["project"], "settings": before}})
}

fn leave(q: &Value) -> Value {
    let keep = &q["keep"];
    let mut commands = Vec::new();
    if let Some(before) = keep["settings"].as_object() {
        // spiral vase insists on its own values: it goes off before they are given back, and on after them
        let mut before: Vec<(&String, &Value)> = before.iter().collect();
        before.sort_by_key(|(key, value)| match (key.as_str(), value.as_str()) {
            ("spiral_mode", Some("0")) => 0,
            ("spiral_mode", _) => 2,
            _ => 1,
        });
        for (key, value) in before {
            let Some(value) = value.as_str() else { continue };
            if q["settings"][key].as_str() != Some(value) {
                commands.push(set(key, value));
            }
        }
    }
    let plates = keep["plates"].as_u64().unwrap_or(1).max(1);
    // Only what the example brought is removed. Whatever else the person put there stays, and so does its plate.
    let name = keep["name"].as_str().unwrap_or("");
    let had = keep["had"].as_u64().unwrap_or(0) as usize;
    let there = objects(&q["objects"]);
    let mut mine = Vec::new();
    let mut seen = 0;
    for (i, (n, _)) in there.iter().enumerate() {
        if !name.is_empty() && *n == name {
            if seen >= had {
                mine.push(i);
            }
            seen += 1;
        }
    }
    if !mine.is_empty() {
        let items: Vec<Value> = mine.iter().map(|i| json!({"obj": i, "inst": -1, "vol": -1})).collect();
        commands.push(json!(["selection.set", {"items": items}]));
        commands.push(json!(["selection.delete", {}]));
    }
    // the plates that came with the example and hold nothing of the person's, the last first
    for i in (plates..q["plates"].as_u64().unwrap_or(plates).min(plates + 64)).rev() {
        if !there.iter().enumerate().any(|(n, (_, on))| !mine.contains(&n) && on.contains(&i)) {
            commands.push(json!(["plate.delete", {"plate": i}]));
        }
    }
    commands.push(json!(["plate.select", {"plate": keep["plate"].as_u64().unwrap_or(0).min(plates - 1)}]));
    // a project that had no objects took the example's name: it gets its own back, unless it was given another since
    if keep["empty"].as_bool().unwrap_or(false) && !name.is_empty() && q["project"].as_str() == Some(name) {
        commands.push(json!(["project.name", {"name": keep["project"].as_str().unwrap_or("")}]));
    }
    json!({ "commands": commands })
}

fn done(done: &Done, start: &Value, now: &Value) -> bool {
    let sliced = now["sliced"].as_bool().unwrap_or(false);
    let more = |key: &str| now[key].as_u64().unwrap_or(0) > start[key].as_u64().unwrap_or(0);
    let setting = |key: &str| now["settings"][key].as_str();
    match done {
        Done::Read => false,
        Done::Sliced => sliced,
        Done::SlicedAgain => sliced && more("slices"),
        Done::LowerThan(mm) => now["height"].as_f64().is_some_and(|h| h > 0.0 && h <= *mm),
        Done::AtLeast(key, least) => setting(key).and_then(|v| v.parse::<f64>().ok()).is_some_and(|v| v >= *least),
        Done::Is(key, value) => setting(key) == Some(value),
        Done::NoneOf(key, values) => setting(key).is_some_and(|v| !values.contains(&v)),
        Done::Saved => more("saves"),
        Done::Changed => now["changes"].as_u64().unwrap_or(0) > 0,
        Done::Varied => now["varied"].as_bool().unwrap_or(false),
        Done::Parts(n) => now["parts"].as_u64().unwrap_or(0) >= *n,
        Done::OnPlate(n) => now["parts"].as_u64().unwrap_or(0) >= *n && now["outside"].as_bool() == Some(false),
        Done::Designing => now["designing"].as_bool().unwrap_or(false),
    }
}

fn check(q: &Value) -> Value {
    let step = q["id"].as_str().and_then(find).and_then(|e| e.steps.get(q["step"].as_u64()? as usize));
    match step {
        Some(s) => json!({"done": done(&s.done, &q["start"], &q["now"])}),
        None => json!({"error": "no such step"}),
    }
}

pub fn ask(question: &str) -> String {
    let q: Value = serde_json::from_str(question).unwrap_or_default();
    match q["op"].as_str() {
        Some("list") => list(Path::new(q["resources"].as_str().unwrap_or(""))),
        Some("shelf") => {
            let entries = q["entries"].as_array().cloned().unwrap_or_else(|| shelf::read(Path::new(q["resources"].as_str().unwrap_or(""))));
            shelf::gallery(entries, &q)
        }
        Some("make") => shelf::make(&q),
        Some("place") => shelf::place(&q),
        Some("open") => open(&q),
        Some("check") => check(&q),
        Some("leave") => leave(&q),
        _ => json!({"error": "unknown question"}),
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(v: Value) -> Value {
        serde_json::from_str(&ask(&v.to_string())).unwrap()
    }

    /// Every edge of a binary STL has one neighbor running the other way and the volume is positive: a closed solid
    /// that stands on the plate.
    fn solid(stl: &[u8]) -> (f64, f64) {
        let count = u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize;
        assert_eq!(stl.len(), 84 + 50 * count);
        let mut edges = std::collections::HashMap::<([u32; 3], [u32; 3]), i32>::new();
        let (mut six, mut low) = (0.0, f64::MAX);
        for t in stl[84..].chunks(50) {
            let word = |i: usize| <[u8; 4]>::try_from(&t[12 + 4 * i..16 + 4 * i]).unwrap();
            let v: [[f32; 3]; 3] = std::array::from_fn(|c| std::array::from_fn(|k| f32::from_le_bytes(word(3 * c + k))));
            for (p, q) in [(0, 1), (1, 2), (2, 0)] {
                let key = |i: usize| v[i].map(|x| (x + 0.0).to_bits());
                *edges.entry((key(p), key(q))).or_default() += 1;
                *edges.entry((key(q), key(p))).or_default() -= 1;
            }
            let [a, b, c] = v.map(|p| p.map(f64::from));
            low = low.min(a[2]).min(b[2]).min(c[2]);
            six += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0]);
        }
        assert!(edges.values().all(|n| *n == 0), "open or doubled edges");
        (six / 6.0, low)
    }

    #[test]
    fn every_example_is_whole() {
        assert_eq!(EXAMPLES.len(), 10);
        for e in EXAMPLES {
            let (volume, low) = solid(e.model);
            assert!(volume > 100.0 && low.abs() < 1e-6, "{}: {volume} {low}", e.id);
            assert!(find(e.next).is_some(), "{}", e.id);
            for text in e.steps.iter().flat_map(|s| [s.title, s.text]).chain([e.line, e.learned]) {
                assert!(!text.contains('!'), "{text}");
            }
            for (key, _) in e.setup {
                assert!(e.touches.contains(key), "{} sets what it does not give back", e.id);
            }
            // whatever a step asks to change is given back too
            for s in e.steps {
                if let Done::Is(key, _) | Done::AtLeast(key, _) | Done::NoneOf(key, _) = s.done {
                    assert!(e.touches.contains(&key), "{key}");
                }
            }
        }
        assert_eq!(q(json!({"op": "list"}))["examples"].as_array().unwrap().len(), EXAMPLES.len());
    }

    fn names(commands: &Value) -> Vec<&str> {
        commands["commands"].as_array().unwrap().iter().map(|c| c[0].as_str().unwrap()).collect()
    }

    #[test]
    fn only_what_the_example_brought_is_taken_back() {
        let dir = std::env::temp_dir().join(format!("examples-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let settings = json!({"enable_support": "1", "support_type": "normal(auto)"});
        let cube = json!({"name": "cube.stl", "plates": [0]});
        let part = |plate: u64| json!({"name": "Supports", "instances": [{"plate": plate}]});
        let a = q(json!({"op": "open", "id": "supports", "folder": dir, "guided": true, "plates": 2, "plate": 1, "objects": [cube], "settings": settings}));
        assert_eq!(names(&a), ["plate.add", "config.set", "project.load", "object.rename"]);
        assert_eq!(a["commands"][3][1], json!({"obj": 1, "name": "Supports"}));
        assert!(dir.join("Supports.stl").is_file());
        let changed = json!({"enable_support": "0", "support_type": "tree(auto)"});
        let leave = |keep: &Value, plates: u64, objects: Value| q(json!({"op": "leave", "keep": keep, "plates": plates, "objects": objects, "settings": changed}));
        let back = leave(&a["keep"], 3, json!([cube, part(2)]));
        assert_eq!(names(&back), ["config.set", "config.set", "selection.set", "selection.delete", "plate.delete", "plate.select"]);
        assert_eq!(back["commands"][2][1]["items"], json!([{"obj": 1, "inst": -1, "vol": -1}]));
        assert_eq!(back["commands"][5][1], json!({"plate": 1}));
        // something of the person's came to the example's plate: the plate and that object stay
        let theirs = json!({"name": "mine.stl", "plates": [2]});
        let back = leave(&a["keep"], 3, json!([cube, part(2), theirs]));
        assert!(!names(&back).contains(&"plate.delete"));
        assert_eq!(back["commands"][2][1]["items"], json!([{"obj": 1, "inst": -1, "vol": -1}]));
        // a new project meanwhile: nothing in it is touched
        let back = leave(&a["keep"], 1, json!([theirs]));
        assert_eq!(names(&back), ["config.set", "config.set", "plate.select"]);
        // on an empty project the example uses the plate that is there, and only its part goes
        let b = q(json!({"op": "open", "id": "supports", "folder": dir, "guided": false, "plates": 1, "plate": 0, "objects": [], "settings": settings}));
        assert_eq!(names(&b), ["project.load", "object.rename"]);
        let renamed = q(json!({"op": "leave", "keep": b["keep"], "plates": 1, "objects": [part(0)], "settings": {}, "project": "Supports"}));
        assert_eq!(renamed["commands"][3], json!(["project.name", {"name": ""}]));
        let back = leave(&b["keep"], 1, json!([theirs, part(0)]));
        assert_eq!(names(&back), ["selection.set", "selection.delete", "plate.select"]);
        // an object of the person's that carries the example's name stays
        let own = part(0);
        let c = q(json!({"op": "open", "id": "supports", "folder": dir, "guided": false, "plates": 1, "plate": 0, "objects": [own], "settings": {}}));
        let back = leave(&c["keep"], 2, json!([own, part(1)]));
        assert_eq!(back["commands"][0][1]["items"], json!([{"obj": 1, "inst": -1, "vol": -1}]));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn spiral_vase_goes_off_first_and_on_last() {
        let leave = |before: Value, now: Value| {
            let r = q(json!({"op": "leave", "keep": {"settings": before, "plates": 1}, "plates": 1, "objects": [], "settings": now}));
            r["commands"].as_array().unwrap().iter().filter(|c| c[0] == "config.set").map(|c| c[1]["key"].as_str().unwrap().to_string()).collect::<Vec<_>>()
        };
        let off = json!({"detect_thin_wall": "0", "spiral_mode": "0", "wall_loops": "2"});
        let on = json!({"detect_thin_wall": "1", "spiral_mode": "1", "wall_loops": "1"});
        assert_eq!(leave(off.clone(), on.clone()), ["spiral_mode", "detect_thin_wall", "wall_loops"]);
        assert_eq!(leave(on, off), ["detect_thin_wall", "wall_loops", "spiral_mode"]);
    }

    #[test]
    fn steps_are_done_only_when_it_happened() {
        let check = |id: &str, step: u64, start: Value, now: Value| q(json!({"op": "check", "id": id, "step": step, "start": start, "now": now}))["done"].as_bool().unwrap();
        assert!(!check("first_print", 0, json!({}), json!({"sliced": true})));
        assert!(check("first_print", 1, json!({}), json!({"sliced": true})));
        assert!(!check("first_print", 3, json!({"saves": 2}), json!({"saves": 2})));
        assert!(check("first_print", 3, json!({"saves": 2}), json!({"saves": 3})));
        assert!(!check("supports", 3, json!({"slices": 1}), json!({"sliced": true, "slices": 1})));
        assert!(check("supports", 3, json!({"slices": 1}), json!({"sliced": true, "slices": 2})));
        assert!(!check("strength", 1, json!({}), json!({"height": 60.0})));
        assert!(!check("strength", 1, json!({}), json!({})));
        assert!(check("strength", 1, json!({}), json!({"height": 14.0})));
        assert!(!check("strength", 2, json!({}), json!({"settings": {"wall_loops": "3"}})));
        assert!(check("strength", 2, json!({}), json!({"settings": {"wall_loops": "4"}})));
        assert!(!check("first_layer", 1, json!({}), json!({"settings": {"brim_type": "auto_brim"}})));
        assert!(check("first_layer", 1, json!({}), json!({"settings": {"brim_type": "outer_only"}})));
        assert!(check("colors", 1, json!({}), json!({"changes": 1})) && !check("colors", 1, json!({}), json!({"changes": 0})));
        assert!(check("large", 1, json!({}), json!({"parts": 2})) && !check("large", 1, json!({}), json!({"parts": 1})));
        assert!(check("large", 2, json!({}), json!({"height": 12.0})) && !check("large", 2, json!({}), json!({"height": 150.0})));
        assert!(check("large", 3, json!({}), json!({"parts": 2, "outside": false})));
        assert!(!check("large", 3, json!({}), json!({"parts": 2, "outside": true})) && !check("large", 3, json!({}), json!({"parts": 2})));
        for bad in ["", "{", "{}", r#"{"op":"check","id":"x"}"#, r#"{"op":"open","id":"nothing"}"#] {
            assert!(ask(bad).contains("error"), "{bad}");
        }
    }

    #[test]
    fn the_gallery_has_what_is_ones_own() {
        let entry = |id: &str, name: &str, group: &str| json!({"id": id, "name": name, "line": "x", "group": group});
        let entries = json!([entry("a", "Apple", "home"), entry("b", "Bowl", "kitchen"), entry("c", "Cup", "home")]);
        let of = |group: &str| q(json!({"op": "shelf", "entries": entries, "group": group, "favorites": ["c", "gone"], "recent": ["b", "a"],
            "own": [{"id": "own_1", "name": "Mine", "line": "y", "own": true}, {"id": "qr", "name": "QR", "line": "z", "own": false}]}));
        let all = of("");
        assert_eq!(all["objects"].as_array().unwrap().len(), 4);
        assert_eq!(all["groups"][0]["id"], "favorites");
        assert_eq!(all["groups"][0]["count"], 1);
        assert_eq!(all["groups"][1]["id"], "recent");
        assert_eq!(all["objects"][0]["id"], "own_1");
        assert_eq!(of("favorites")["objects"][0]["favorite"], true);
        let last: Vec<_> = of("recent")["objects"].as_array().unwrap().iter().map(|e| e["id"].clone()).collect();
        assert_eq!(last, ["b", "a"]);
    }
}
