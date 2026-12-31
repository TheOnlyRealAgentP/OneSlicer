//! The useful objects of the shelf (resources/objects): each is sound at every size it offers, lies on the plate as it is printed
//! and fits on it. OBJECTS=folder takes another folder, ONLY=id one object, MIX=n more random mixes of sizes.

use cadkit::design::{Computer, Design, State, Store};
use cadkit::letters::Font;
use cadkit::objects;
use serde_json::Value;
use solidkit::rng::Rng;
use solidkit::{Job, Solid, Vec3, vec3};
use std::path::PathBuf;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources");
fn folder() -> PathBuf {
    std::env::var("OBJECTS").map_or_else(|_| PathBuf::from(ROOT).join("objects"), PathBuf::from)
}
fn all() -> Vec<(String, Value, Design)> {
    let only = std::env::var("ONLY").ok();
    let mut v: Vec<_> = std::fs::read_dir(folder()).unwrap().map(|d| d.unwrap()).filter(|d| d.path().is_dir()).map(|d| d.file_name().into_string().unwrap()).filter(|n| only.as_ref().is_none_or(|o| o == n)).map(|n| {
        let read = |f: &str| std::fs::read_to_string(folder().join(&n).join(f)).unwrap();
        (n.clone(), serde_json::from_str(&read("entry.json")).unwrap(), serde_json::from_str(&read("design.json")).unwrap())
    }).collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}
fn font() -> Font {
    Font::new(std::fs::read(format!("{ROOT}/fonts/HarmonyOS_Sans_SC_Regular.ttf")).unwrap()).unwrap()
}
struct Size { name: String, value: f64, min: f64, max: f64, step: f64 }
fn sizes(e: &Value) -> Vec<Size> {
    e["sizes"].as_array().unwrap().iter().map(|s| { let g = |k: &str| s[k].as_f64().unwrap(); Size { name: s["name"].as_str().unwrap().into(), value: g("value"), min: g("min"), max: g("max"), step: g("step") } }).collect()
}
fn compute(d: &Design, sizes: &[(&str, f64)], font: &Font) -> State {
    let mut d = d.clone();
    objects::with_values(&mut d, sizes.iter().copied(), []).unwrap();
    Computer::default().compute(&d, &Store { font: Some(font.clone()), ..Store::default() }, &Job::new()).unwrap()
}
/// What is wrong with a result, or nothing.
fn wrong(s: &State) -> Vec<String> {
    let mut bad: Vec<String> = s.notes.iter().map(|n| format!("step {}: {}", n.step, n.text)).collect();
    let mut low = f64::MAX;
    for b in &s.bodies {
        let c = b.solid.check(&Job::new()).unwrap();
        if !c.is_clean() { bad.push(format!("part {} is not clean: {c:?}", b.id)) }
        if b.solid.slicer_mesh().bad > 0 { bad.push(format!("part {}: {} bad places for the slicer", b.id, b.solid.slicer_mesh().bad)) }
        let n = pieces(&b.solid);
        if n != 1 { bad.push(format!("part {} falls into {n} pieces", b.id)) }
        low = low.min(b.solid.bounds().min.z);
        if b.solid.bounds().min.z.abs() > 1e-6 { bad.push(format!("part {} does not lie on the plate: {}", b.id, b.solid.bounds().min.z)) }
        if flat_foot(&b.solid) < 12.0 { bad.push(format!("part {} touches the plate with {:.0} mm2 only", b.id, flat_foot(&b.solid))) }
    }
    if s.bodies.is_empty() { bad.push("nothing is there".into()) }
    bad
}
fn pieces(s: &Solid) -> usize {
    // (a cavity would be a second shell too, and none of these has one)
    s.check(&Job::new()).unwrap().shells
}
fn flat_foot(s: &Solid) -> f64 {
    s.triangles().iter().map(|t| t.map(|c| s.positions()[c as usize])).filter(|q| q.iter().all(|p| p.z.abs() < 1e-6)).map(|q| (q[1] - q[0]).cross(q[2] - q[0]).length() / 2.0).sum()
}
/// Area that looks down steeper than 45 degrees to the vertical and does not lie on the plate, without what is a flat ceiling
/// (that is bridged, and looked at one by one).
fn hanging(s: &Solid) -> (f64, f64) {
    let (mut slope, mut ceiling) = (0.0, 0.0);
    for t in s.triangles() {
        let q = t.map(|c| s.positions()[c as usize]);
        if q.iter().all(|p| p.z < 1.01) { continue }   // the bevel at the foot
        let n = (q[1] - q[0]).cross(q[2] - q[0]);
        let (a, z) = (n.length() / 2.0, n.z / n.length());
        if z < -0.999 { ceiling += a } else if z < -0.72 { slope += a }
    }
    (slope, ceiling)
}

#[test]
fn every_size_from_the_smallest_to_the_largest() {
    let font = font();
    let mix: u64 = std::env::var("MIX").ok().and_then(|m| m.parse().ok()).unwrap_or(4);
    let mut bad = Vec::new();
    let list = all();
    assert!(!list.is_empty());
    for (id, e, d) in &list {
        let sizes = sizes(e);
        let base: Vec<(&str, f64)> = sizes.iter().map(|s| (s.name.as_str(), s.value)).collect();
        let mut tries: Vec<(String, Vec<(&str, f64)>)> = vec![("as it is".into(), base.clone())];
        for (k, s) in sizes.iter().enumerate() {
            for v in [s.min, s.max] { let mut b = base.clone(); b[k].1 = v; tries.push((format!("{} {v}", s.name), b)) }
        }
        tries.push(("all small".into(), sizes.iter().map(|s| (s.name.as_str(), s.min)).collect()));
        tries.push(("all large".into(), sizes.iter().map(|s| (s.name.as_str(), s.max)).collect()));
        let mut r = Rng::new(7);
        for k in 0..mix {
            let b: Vec<(&str, f64)> = sizes.iter().map(|s| { let n = ((s.max - s.min) / s.step).round(); (s.name.as_str(), s.min + s.step * match k % 3 { 0 => if r.chance(0.5) { 0.0 } else { n }, _ => (r.unit() * (n + 0.999)).floor() }) }).collect();
            tries.push((format!("mix {b:?}"), b));
        }
        for (what, values) in tries {
            let s = compute(d, &values, &font);
            for w in wrong(&s) { bad.push(format!("{id}, {what}: {w}")) }
            for b in &s.bodies { let z = b.solid.bounds().size(); if z.x.min(z.y) > 220.0 || z.x.max(z.y) > 220.0 || z.z > 250.0 { bad.push(format!("{id}, {what}: too large, {z:?}")) } }
        }
    }
    println!("{} objects", list.len());
    assert!(bad.is_empty(), "{} faults\n{}", bad.len(), bad.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn the_shelf_can_read_them() {
    let font = font();
    let mut names = std::collections::HashSet::new();
    for (id, e, d) in all() {
        assert_eq!(e["id"], id.as_str());
        assert!(id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'), "{id}");
        assert!(names.insert(e["name"].as_str().unwrap().to_string()), "{id}: the name is there twice");
        assert_eq!(e["name"], d.title.as_str());
        assert!(["home", "kitchen", "desk", "workshop", "garden", "printer", "blocks"].contains(&e["group"].as_str().unwrap()), "{id}");
        let line = e["line"].as_str().unwrap();
        assert!(line.len() < 60 && !line.contains('!') && !line.ends_with('.'), "{id}: {line}");
        for s in sizes(&e) {
            assert!(s.min <= s.value && s.value <= s.max && s.step > 0.0, "{id} {}", s.name);
            assert!(objects::named(&d, false).iter().any(|n| n.name == s.name && n.value.parse::<f64>().unwrap() == s.value), "{id} {}", s.name);
            assert!(((s.value - s.min) / s.step - ((s.value - s.min) / s.step).round()).abs() < 1e-6, "{id} {}: {} can't be reached in steps of {}", s.name, s.value, s.step);
        }
        assert_eq!(objects::named(&d, false).len(), sizes(&e).len(), "{id}: a size without an entry");
        // a word that is much too long still fits
        for t in e["texts"].as_array().unwrap() {
            let (before, mut d) = (compute(&d, &[], &font).bodies[0].solid.bounds().size(), d.clone());
            let long = "W".repeat(t["max"].as_u64().unwrap() as usize);
            objects::with_values(&mut d, [], [(t["step"].as_u64().unwrap() as u32, long.as_str())]).unwrap();
            let s = compute(&d, &[], &font);
            assert!(wrong(&s).is_empty(), "{id} with {long}: {:?}", wrong(&s));
            // (raised words make a part a little higher at most, and never wider)
            let after = s.bodies[0].solid.bounds().size();
            assert!((after.x - before.x).abs() < 1e-6 && (after.y - before.y).abs() < 1e-6, "{id}: {before:?}, with {long} {after:?}");
        }
        // the parts of the shelf are those of the design tool, and the ones for the plate can be made
        assert!(!objects::build(&d, Some(font.clone()), &Job::new()).unwrap().is_empty());
        let bytes = std::fs::read(folder().join(&id).join("model.stl")).unwrap();
        let n: usize = compute(&d, &[], &font).bodies.iter().map(|b| b.solid.slicer_mesh().triangles.len()).sum();
        assert_eq!(bytes.len(), 84 + 50 * n, "{id}: model.stl is older than the design");
    }
}

#[test]
fn nothing_hangs_in_the_air() {
    let font = font();
    let mut say = Vec::new();
    for (id, _, d) in all() {
        let s = compute(&d, &[], &font);
        for b in &s.bodies {
            let (slope, ceiling) = hanging(&b.solid);
            if slope > 80.0 || ceiling > 30.0 { say.push(format!("{id}, part {}: {slope:.0} mm2 steep, {ceiling:.0} mm2 of ceiling", b.id)) }
        }
    }
    println!("{}", say.join("\n"));
    // each of these was looked at: short ceilings that are bridged, flanks of a thread, the barrel of a hinge, rings that stand out
    // by half a millimeter, grooves of one, the lips of a rail, windows and a tunnel that are at most 10 mm wide.
    // (Up to 80 mm2 are the tops of small holes that lie.)
    let known = ["door_stop", "bolt_and_nut", "hinge", "tube_plug", "hose_adapter", "dibber", "key_rack", "bag_clip", "cable_tie_mount", "sponge_holder", "nozzle_holder", "wing_nut"];
    let new: Vec<&String> = say.iter().filter(|s| !known.iter().any(|k| s.starts_with(k))).collect();
    assert!(new.is_empty(), "{new:#?}");
}

/// How much two parts of the shelf get into each other when one is moved to where it is used.
fn together(d: &Design, sizes: &[(&str, f64)], font: &Font, parts: [usize; 2], by: Vec3) -> f64 {
    let s = compute(d, sizes, font);
    let [a, b] = parts.map(|k| s.bodies[k].solid.clone());
    solidkit::combine::common(&a, &b.moved(by).unwrap(), &Job::new()).map_or(0.0, |c| c.solid.volume())
}
#[test]
fn what_belongs_together_fits() {
    let font = font();
    let of = |id: &str| all().into_iter().find(|x| x.0 == id).map(|x| x.2);
    // the lid slides in over the little rib that holds it, and lies between the lips
    if let Some(d) = of("week_box") {
        for (cell, deep, play) in [(22.0, 24.0, 0.25), (14.0, 16.0, 0.15), (27.0, 60.0, 0.4)] {
            let v = |slide: f64, up: f64| together(&d, &[("cell", cell), ("deep", deep), ("play", play)], &font, [0, 1], vec3(slide, deep + 12.0, 17.0 + 1.2 + up));
            assert!(v(0.0, play / 2.0) < 1e-3, "{cell} {deep} {play}: {}", v(0.0, play / 2.0));
            assert!(v(0.0, 2.5 * play) > 1.0, "nothing holds the lid down");
            assert!(v(30.0, play / 2.0) > 0.01, "nothing holds the lid in");
            assert!(v(30.0, 0.401) < 1e-3 || play < 0.4, "{}", v(30.0, 0.401));
        }
    }
    // a bin stands in the rim of the one below: it goes down 2 mm, and then can't go aside
    if let Some(d) = of("stacking_bin") {
        for h in [30.0, 60.0, 150.0] {
            let v = |aside: f64, down: f64| together(&d, &[("height", h)], &font, [0, 0], vec3(aside, 0.0, h - down));
            assert!(v(0.0, 2.0) < 1e-3 && v(0.0, 2.6) > 1.0 && v(0.6, 1.9) > 1.0, "{h}: {} {} {}", v(0.0, 2.0), v(0.0, 2.6), v(0.6, 1.9));
        }
    }
}

#[test]
fn wrong_values_are_said() {
    let Some((_, _, d)) = all().into_iter().next() else { return };
    let mut x = d.clone();
    assert!(objects::with_values(&mut x, [("nowhere", 3.0)], []).unwrap_err().to_string().contains("nowhere"));
    assert!(objects::with_values(&mut x, [("width", f64::NAN)], []).is_err());
    assert!(objects::with_values(&mut x, [], [(1, "word")]).is_ok() || !x.steps.is_empty());
    assert!(objects::with_values(&mut x, [], [(9999, "word")]).is_err());
}
