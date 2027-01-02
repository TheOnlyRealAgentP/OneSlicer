//! Whole designs with known volumes, and what happens when something in them changes.

use cadkit::design::*;
use cadkit::letters::Font;
use cadkit::shapes::Kind;
use solidkit::{Job, Solid, Surface, Vec3, vec3};
use std::f64::consts::PI;
use std::sync::Arc;

fn sizes(list: &[(&str, f64)]) -> Vec<(String, Num)> {
    list.iter().map(|(k, v)| (k.to_string(), (*v).into())).collect()
}
fn shape(kind: Kind, list: &[(&str, f64)], place: Place, how: How, body: u32) -> What {
    What::Shape { kind, sizes: sizes(list), text: String::new(), place, how, body, drawn: None }
}
fn block(d: &mut Design, w: f64, h: f64) -> u32 {
    d.add(shape(Kind::Box, &[("width", w), ("depth", w), ("height", h)], Place::at(0.0, 0.0), How::New, 0))
}
fn run(d: &Design) -> State {
    Computer::default().compute(d, &Store::default(), &Job::new()).unwrap()
}
fn face(s: &Solid, step: u32, role: u32) -> FaceRef {
    let f = s.faces().iter().position(|f| f.name.step == step && f.name.role == role).expect("the face is there");
    FaceRef::of(s, f as u32).unwrap()
}
fn on(s: &Solid, step: u32, role: u32, x: f64, y: f64) -> Place {
    let r = face(s, step, role);
    let f = &s.faces()[r.find(s).unwrap() as usize];
    let Surface::Plane { normal, .. } = f.surface else { panic!("not flat") };
    Place { on: Some(r), plane: Plane { at: p3(f.center), out: p3(normal) }, ..Place::at(x, y) }
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-3 * b.abs().max(1.0), "{a} instead of {b}");
}
fn sound(s: &State) {
    for b in &s.bodies {
        assert!(b.solid.check(&Job::new()).unwrap().is_clean());
        assert_eq!(b.solid.slicer_mesh().bad, 0);
    }
}
const TOP: u32 = 1;

/// a block with a boss on top and a hole through both
fn bracket() -> (Design, u32, u32, u32) {
    let mut d = Design::default();
    let base = block(&mut d, 40.0, 10.0);
    let s = run(&d);
    let boss = d.add(shape(Kind::Cylinder, &[("diameter", 20.0), ("height", 15.0)], on(&s.bodies[0].solid, base, TOP, 5.0, 0.0), How::Adds, base));
    let s = run(&d);
    let hole = d.add(shape(Kind::Hole, &[("diameter", 8.0)], on(&s.bodies[0].solid, boss, TOP, 5.0, 0.0), How::Cuts, base));
    (d, base, boss, hole)
}

#[test]
fn a_part_from_shapes() {
    let (d, ..) = bracket();
    let s = run(&d);
    assert!(s.notes.is_empty(), "{:?}", s.notes);
    assert_eq!(s.bodies.len(), 1);
    near(s.bodies[0].solid.volume(), 16000.0 + PI * 100.0 * 15.0 - PI * 16.0 * 25.0);
    assert_eq!(s.bodies[0].solid.bounds().max, vec3(20.0, 20.0, 25.0));
    sound(&s);
}

#[test]
fn what_stands_on_a_face_goes_with_it() {
    let (mut d, base, boss, hole) = bracket();
    d.change(base, |w| if let What::Shape { sizes, .. } = w { sizes[2].1 = 30.0.into(); sizes[0].1 = 60.0.into() });
    let s = run(&d);
    assert!(s.notes.is_empty(), "{:?}", s.notes);
    near(s.bodies[0].solid.volume(), 60.0 * 40.0 * 30.0 + PI * 100.0 * 15.0 - PI * 16.0 * 45.0);
    assert_eq!(s.shapes[&boss].0.origin, vec3(5.0, 0.0, 30.0));
    assert_eq!(s.shapes[&hole].0.origin.z, 45.0);
    sound(&s);
}

#[test]
fn a_design_survives_losing_a_step() {
    let (mut d, base, boss, hole) = bracket();
    d.remove(boss);
    let s = run(&d);
    // the hole stood on the boss: it stays where it was and still goes through
    assert_eq!(s.notes, [Note { step: hole, text: cadkit::text::Text::new("The face it stood on is gone. It stays where it was."), left_out: false, most: None }]);
    near(s.bodies[0].solid.volume(), 16000.0 - PI * 16.0 * 10.0);
    d.remove(base);
    let s = run(&d);
    assert!(s.bodies.is_empty() && s.notes.len() == 1 && s.notes[0].left_out);
}

#[test]
fn a_step_that_fails_leaves_the_part_as_it_was() {
    let (mut d, base, ..) = bracket();
    let before = run(&d).bodies[0].solid.fingerprint();
    let big = d.add(shape(Kind::Box, &[("width", 500.0), ("depth", 500.0), ("height", 500.0)], Place { lift: 100.0.into(), ..Place::at(0.0, 0.0) }, How::Cuts, base));
    let far = d.add(shape(Kind::Hole, &[], Place::at(300.0, 0.0), How::Cuts, base));
    let bad = d.add(shape(Kind::Box, &[("width", f64::NAN)], Place::at(0.0, 0.0), How::Adds, base));
    let lost = d.add(What::Delete { body: 77 });
    let s = run(&d);
    assert_eq!(s.bodies[0].solid.fingerprint(), before);
    let said = |id| s.note(id).unwrap().text.to_string();
    assert_eq!(said(big), "This would remove the whole part.");
    assert_eq!(said(far), "It doesn't touch the part, so nothing is cut.");
    assert_eq!(said(bad), "This number can't be read.");
    assert_eq!(said(lost), "The part it belongs to is gone.");
}

#[test]
fn faces_and_features_change_directly() {
    let (mut d, base, _, hole) = bracket();
    let solid = run(&d).bodies[0].solid.clone();
    let v = solid.volume();
    d.add(What::Pull { body: base, face: face(&solid, base, 3), by: 5.0.into() });
    near(run(&d).bodies[0].solid.volume(), v + 40.0 * 10.0 * 5.0);
    let wall = face(&solid, hole, 0);
    d.add(What::Resize { body: base, face: wall, diameter: 10.0.into() });
    let s = run(&d);
    near(s.bodies[0].solid.volume(), v + 2000.0 - PI * (25.0 - 16.0) * 25.0);
    d.add(What::Remove { body: base, face: wall });
    let s = run(&d);
    assert!(s.notes.is_empty(), "{:?}", s.notes);
    near(s.bodies[0].solid.volume(), v + 2000.0 + PI * 16.0 * 25.0);
    d.add(What::Flatten { body: base, height: 2.0.into() });
    near(run(&d).bodies[0].solid.volume(), v + 2000.0 + PI * 16.0 * 25.0 - 45.0 * 40.0 * 2.0);
    sound(&run(&d));
}

#[test]
fn parts_are_moved_and_combined() {
    let mut d = Design::default();
    let a = block(&mut d, 20.0, 20.0);
    let b = block(&mut d, 20.0, 20.0);
    d.add(What::Move { body: b, by: [10.0.into(), 0.0.into(), 0.0.into()], turn: [0.0.into(), 0.0.into(), 90.0.into()] });
    assert_eq!(run(&d).bodies.len(), 2);
    for (op, volume) in [(Op::Join, 12000.0), (Op::Cut, 4000.0), (Op::Common, 4000.0)] {
        let mut d = d.clone();
        d.add(What::Combine { body: a, with: b, op });
        let s = run(&d);
        assert_eq!(s.bodies.len(), 1);
        near(s.bodies[0].solid.volume(), volume);
        sound(&s);
    }
}

#[test]
fn sizes_can_be_formulas() {
    let mut d = Design { names: vec![("Width".into(), "2 * Wall + 20".into()), ("Wall".into(), "5".into())], ..Design::default() };
    let a = block(&mut d, 1.0, 10.0);
    d.change(a, |w| if let What::Shape { sizes, .. } = w { sizes[0].1 = Num::Formula { f: "Width".into() }; sizes[1].1 = Num::Formula { f: "Width / 2".into() } });
    near(run(&d).bodies[0].solid.volume(), 30.0 * 15.0 * 10.0);
    d.names[1].1 = "10".into();
    near(run(&d).bodies[0].solid.volume(), 40.0 * 20.0 * 10.0);
    d.names[1].1 = "Width".into();
    assert_eq!(run(&d).notes[0].text.to_string(), "There is no value called \"Width\".");
}

#[test]
fn letters_become_solid() {
    let font = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/fonts/HarmonyOS_Sans_SC_Regular.ttf")).unwrap();
    let store = Store { font: Some(Font::new(font).unwrap()), ..Store::default() };
    let mut d = Design::default();
    let base = d.add(shape(Kind::Box, &[("width", 60.0), ("depth", 16.0), ("height", 3.0)], Place::at(0.0, 0.0), How::New, 0));
    let plate = run(&d).bodies[0].solid.clone();
    for (how, more) in [(How::Adds, true), (How::Cuts, false)] {
        for text in ["OneSlicer", "8 B & % @", "Äöß éç", "Straße\nzwei"] {
            let mut d = d.clone();
            let t = d.add(What::Shape { kind: Kind::Text, sizes: sizes(&[("letters", 6.0), ("height", 1.0)]), text: text.into(), place: on(&plate, base, TOP, 0.0, 0.0), how, body: base, drawn: None });
            let s = Computer::default().compute(&d, &store, &Job::new()).unwrap();
            assert!(s.notes.is_empty(), "{text}: {:?}", s.notes);
            let v = s.bodies[0].solid.volume();
            assert!(if more { v > 2880.0 + 5.0 } else { v < 2880.0 - 5.0 }, "{text}: {v}");
            let c = s.shapes[&t].1.bounds().center();
            assert!(c.x.abs() < 1.0 && c.y.abs() < 2.0, "{text} is not in the middle: {c:?}");
            sound(&s);
        }
    }
    for (text, said) in [("", "Type a text."), ("  ", "Type a text."), ("a\u{1F600}", "The font has no \"😀\"."), (&"a".repeat(201), "The text is too long. 200 letters is the limit.")] {
        let mut d = d.clone();
        d.add(What::Shape { kind: Kind::Text, sizes: vec![], text: text.into(), place: on(&plate, base, TOP, 0.0, 0.0), how: How::Adds, body: base, drawn: None });
        assert_eq!(Computer::default().compute(&d, &store, &Job::new()).unwrap().notes[0].text.to_string(), said);
    }
    assert!(Font::new(vec![1, 2, 3]).is_err());
}

#[test]
fn only_what_changed_is_computed_again() {
    let (mut d, _, _, hole) = bracket();
    let mut c = Computer::default();
    let store = Store::default();
    let a = c.compute(&d, &store, &Job::new()).unwrap();
    let b = c.compute(&d, &store, &Job::new()).unwrap();
    assert!(a.bodies[0].solid.is_same(&b.bodies[0].solid), "nothing changed, so nothing is made again");
    let old = Arc::new(d.clone());
    d.change(hole, |w| if let What::Shape { sizes, .. } = w { sizes[0].1 = 6.0.into() });
    assert!(!c.compute(&d, &store, &Job::new()).unwrap().bodies[0].solid.is_same(&a.bodies[0].solid));
    assert!(c.compute(&old, &store, &Job::new()).unwrap().bodies[0].solid.is_same(&a.bodies[0].solid), "going back takes the kept result");
    let stopped = Job::new();
    stopped.cancel();
    d.change(hole, |w| if let What::Shape { sizes, .. } = w { sizes[0].1 = 7.0.into() });
    assert!(c.compute(&d, &store, &stopped).is_none());
    assert!(c.compute(&d, &store, &Job::new()).unwrap().notes.is_empty(), "a canceled step is not kept as a failed one");
}

#[test]
fn a_file_keeps_every_step() {
    let (d, ..) = bracket();
    let text = serde_json::to_string(&d).unwrap();
    let back: Design = serde_json::from_str(&text).unwrap();
    assert_eq!(back, d);
    assert_eq!(run(&back).bodies[0].solid.fingerprint(), run(&d).bodies[0].solid.fingerprint());
}

#[test]
fn planes_give_calm_frames() {
    let f = Plane { at: [5.0, 7.0, 20.0], out: [0.0, 0.0, 1.0] }.frame();
    assert_eq!((f.origin, f.x, f.y), (vec3(0.0, 0.0, 20.0), Vec3::X, Vec3::Y));
    for out in [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.6, 0.8, 0.0], [0.0, 0.6, 0.8]] {
        let f = Plane { at: [3.0, 4.0, 5.0], out }.frame();
        assert!(f.y.z > 0.0 && (f.x.cross(f.y) - f.z).length() < 1e-12, "{out:?}");
    }
    assert_eq!(Plane { at: [f64::NAN; 3], out: [0.0; 3] }.frame().z, Vec3::Z);
}

#[test]
fn dragging_shows_the_same_part_as_letting_go() {
    let mut d = Design::default();
    let base = d.add(shape(Kind::Box, &[("width", 80.0), ("depth", 60.0), ("height", 10.0)], Place::at(0.0, 0.0), How::New, 0));
    let plate = run(&d).bodies[0].solid.clone();
    for k in 0..12 {
        // some overlap, one hits the edge, all stand on the same face
        let (x, y) = (-35.0 + 6.3 * f64::from(k), if k % 2 == 0 { 10.0 } else { 14.0 });
        d.add(shape(Kind::Hole, &[("diameter", 7.0), ("deep", if k % 3 == 0 { 4.0 } else { 0.0 })], on(&plate, base, TOP, x, y), How::Cuts, base));
    }
    let after = d.add(shape(Kind::Cylinder, &[("diameter", 9.0)], on(&plate, base, TOP, 0.0, -15.0), How::Adds, base));
    let mut c = Computer::default();
    let store = Store::default();
    let compare = |c: &mut Computer, d: &Design| {
        let live = c.compute_for(d, &store, &Job::new(), true).unwrap();
        let exact = Computer::default().compute(d, &store, &Job::new()).unwrap();
        assert_eq!(live.notes, exact.notes);
        let (a, b) = (&live.bodies[0].solid, &exact.bodies[0].solid);
        assert!((a.volume() - b.volume()).abs() < 1e-3, "{} {}", a.volume(), b.volume());
        assert!(a.deviation_from(b, &Job::new()).unwrap().largest < 0.02);
        let names = |s: &Solid| { let mut n: Vec<(u32, u32)> = s.faces().iter().map(|f| (f.name.step, f.name.role)).collect(); n.sort_unstable(); n.dedup(); n };
        assert_eq!(names(a), names(b));
        assert!(a.check(&Job::new()).unwrap().is_clean());
        assert!(live.shapes[&after].0.origin.distance(exact.shapes[&after].0.origin) < 1e-9);
        exact.bodies[0].solid.fingerprint()
    };
    compare(&mut c, &d);
    for h in [12.0, 25.0, 3.0] {
        d.change(base, |w| if let What::Shape { sizes, .. } = w { sizes[2].1 = h.into() });
        let exact = compare(&mut c, &d);
        assert_eq!(c.compute(&d, &store, &Job::new()).unwrap().bodies[0].solid.fingerprint(), exact, "what is kept does not depend on the dragging before");
    }
    // a large one swallows its neighbors
    d.add(shape(Kind::Hole, &[("diameter", 24.0)], Place::at(20.0, 12.0), How::Cuts, base));
    compare(&mut c, &d);
    // one that misses has to say so, also while dragging
    d.add(shape(Kind::Hole, &[], Place::at(300.0, 0.0), How::Cuts, base));
    compare(&mut c, &d);
}

/// The quick picture while a finger drags does everything in one go that it can: added, cut away, edges made round. It has to be the same part as step by
/// step, whatever lies on what, and the same words.
#[test]
fn the_quick_picture_is_the_same_part() {
    let mut r = solidkit::rng::Rng::new(5);
    let store = Store::default();
    let (mut together, mut looks, mut too_large) = (0, 0, 0);
    for round in 0..std::env::var("ROUNDS").map_or(40, |n| n.parse().unwrap()) {
        let mut d = Design::default();
        d.names.push(("thick".into(), "10 mm".into()));
        let thick = |f: &str| Num::Formula { f: f.into() };
        let base = d.add(shape(Kind::Box, &[("width", 90.0), ("depth", 70.0), ("height", 10.0)], Place::at(0.0, 0.0), How::New, 0));
        d.change(base, |w| if let What::Shape { sizes, .. } = w { sizes[2].1 = thick("thick") });
        let mut c = Computer::default();
        // on a grid of places: often apart, sometimes on each other; now and then something that misses or is swallowed
        for _ in 0..4 + r.below(14) {
            let (x, y) = (-36.0 + 12.0 * f64::from(r.below(7)) + 0.5 * f64::from(r.below(6)), -26.0 + 13.0 * f64::from(r.below(5)));
            let kind = r.below(7);
            let at = |lift: &str| Place { lift: thick(lift), ..Place::at(x, y) };
            match kind {
                0 | 1 => { d.add(shape(Kind::Hole, &[("diameter", 3.0 + f64::from(r.below(8)))], at("thick"), How::Cuts, base)); }
                2 => { d.add(shape(Kind::Box, &[("width", 6.0), ("depth", 5.0), ("height", 4.0)], at("thick"), How::Cuts, base)); }
                3 | 4 => { d.add(shape(Kind::Cylinder, &[("diameter", 5.0 + f64::from(r.below(5))), ("height", 9.0)], at("thick - 1"), How::Adds, base)); }
                5 => { d.add(shape(Kind::Box, &[("width", 7.0), ("depth", 7.0), ("height", if r.chance(0.2) { 1.0 } else { 6.0 })], at("thick - 1"), How::Adds, base)); }
                _ => {
                    let s = c.compute(&d, &store, &Job::new()).unwrap();
                    let s = &s.bodies[0].solid;
                    let all: Vec<u32> = (0..s.edges().len() as u32).filter(|e| !s.edges()[*e as usize].smooth).collect();
                    let edges = vec![EdgeRef::of(s, all[r.below(all.len() as u32) as usize]).unwrap()];
                    d.add(What::Blend { body: base, edges, bevel: r.chance(0.3), size: (0.5 + 0.5 * f64::from(r.below(3))).into(), other: 0.0.into() });
                }
            }
        }
        for t in ["12 mm", "7.5 mm"] {
            d.names[0].1 = t.into();
            let live = Computer::default().compute_for(&d, &store, &Job::new(), true).unwrap();
            let exact = Computer::default().compute(&d, &store, &Job::new()).unwrap();
            let first = Computer::default().first_look(&d, &store, &Job::new());
            looks += usize::from(first.is_some());
            // what is too large is shown as large as it fits while a finger pulls, and only then left out with a word
            if exact.notes.iter().any(|n| n.most.is_some()) {
                assert!(live.bodies[0].solid.check(&Job::new()).unwrap().is_clean(), "round {round}");
                too_large += 1;
                continue;
            }
            if let Some(f) = first {
                let (f, e) = (&f.bodies[0].solid, &exact.bodies[0].solid);
                assert!((f.volume() - e.volume()).abs() < 1e-6 * e.volume(), "round {round}: {} {}", f.volume(), e.volume());
            }
            assert_eq!(live.notes, exact.notes, "round {round}");
            let (a, b) = (&live.bodies[0].solid, &exact.bodies[0].solid);
            assert!((a.volume() - b.volume()).abs() < 1e-6 * b.volume(), "round {round}: {} {}", a.volume(), b.volume());
            assert!(a.deviation_from(b, &Job::new()).unwrap().largest < 0.02, "round {round}");
            assert_eq!((live.shapes.len(), live.extras.len()), (exact.shapes.len(), exact.extras.len()), "round {round}");
            together += usize::from(a.fingerprint() != b.fingerprint());
        }
    }
    println!("in one go {together}, first looks {looks}, too large {too_large}");
    assert!(together > 20 && looks > 10, "hardly anything was done in one go: {together}, {looks}");
}

/// A plate with things on a grid of places: often apart, sometimes on each other; now and then something that misses or is swallowed.
fn random_plate(r: &mut solidkit::rng::Rng, count: u32) -> Design {
    let mut d = Design::default();
    d.names.push(("thick".into(), "10 mm".into()));
    let thick = |f: &str| Num::Formula { f: f.into() };
    let base = d.add(shape(Kind::Box, &[("width", 90.0), ("depth", 70.0), ("height", 10.0)], Place::at(0.0, 0.0), How::New, 0));
    d.change(base, |w| if let What::Shape { sizes, .. } = w { sizes[2].1 = thick("thick") });
    let mut c = Computer::with_block(1);
    for _ in 0..count {
        let (x, y) = (-36.0 + 12.0 * f64::from(r.below(7)) + 0.5 * f64::from(r.below(6)), -26.0 + 13.0 * f64::from(r.below(5)));
        let at = |lift: &str| Place { lift: thick(lift), ..Place::at(x, y) };
        match r.below(7) {
            0 | 1 => { d.add(shape(Kind::Hole, &[("diameter", 3.0 + f64::from(r.below(8)))], at("thick"), How::Cuts, base)); }
            2 => { d.add(shape(Kind::Box, &[("width", 6.0), ("depth", 5.0), ("height", 4.0)], at("thick"), How::Cuts, base)); }
            3 | 4 => { d.add(shape(Kind::Cylinder, &[("diameter", 5.0 + f64::from(r.below(5))), ("height", 9.0)], at("thick - 1"), How::Adds, base)); }
            5 => { d.add(shape(Kind::Box, &[("width", 7.0), ("depth", 7.0), ("height", if r.chance(0.2) { 1.0 } else { 6.0 })], at("thick - 1"), How::Adds, base)); }
            _ => {
                let s = c.compute(&d, &Store::default(), &Job::new()).unwrap();
                let s = &s.bodies[0].solid;
                let all: Vec<u32> = (0..s.edges().len() as u32).filter(|e| !s.edges()[*e as usize].smooth).collect();
                let edges = vec![EdgeRef::of(s, all[r.below(all.len() as u32) as usize]).unwrap()];
                d.add(What::Blend { body: base, edges, bevel: r.chance(0.3), size: (0.5 + 0.5 * f64::from(r.below(3))).into(), other: 0.0.into() });
            }
        }
    }
    d
}
/// Everything that somebody can see of a result or refer to: words, sizes, and each face and edge by name and place.
fn seen(s: &State) -> (Vec<String>, String, Vec<String>, usize) {
    let b = &s.bodies[0].solid;
    let p = |v: Vec3| format!("{:.4} {:.4} {:.4}", v.x + 0.0, v.y + 0.0, v.z + 0.0).replace("-0.0000", "0.0000");
    let mut faces: Vec<String> = b.faces().iter().map(|f| format!("{}.{}.{} at {} area {:.3} {:?}", f.name.step, f.name.role, f.name.piece, p(f.center), f.area, f.surface.kind())).collect();
    faces.sort();
    (s.notes.iter().map(|n| format!("{}: {} {:?}", n.step, n.text, n.most.map(|m| (m * 20.0).round()))).collect(), format!("{:.4} {:.4}", b.volume(), b.area()), faces, b.edges().len())
}

/// The result that is kept is done in blocks of steps; it has to be the one of every step by itself: same words, same faces with the same names and places.
#[test]
fn a_block_of_steps_is_the_same_part() {
    let mut r = solidkit::rng::Rng::new(77);
    let store = Store::default();
    let (mut same, mut whole, mut broken) = (0, 0, 0);
    for round in 0..std::env::var("ROUNDS").map_or(30, |n| n.parse().unwrap()) {
        let count = 6 + r.below(14);
        let d = random_plate(&mut r, count);
        let apart = Computer::with_block(1).compute(&d, &store, &Job::new()).unwrap();
        for block in [4, 7] {
            let mut c = Computer::with_block(block);
            let s = c.compute(&d, &store, &Job::new()).unwrap();
            assert_eq!(seen(&s), seen(&apart), "round {round}, blocks of {block}");
            assert!(s.bodies[0].solid.check(&Job::new()).unwrap().is_clean(), "round {round}");
            assert_eq!((s.shapes.len(), s.extras.len()), (apart.shapes.len(), apart.extras.len()), "round {round}");
            same += usize::from(s.bodies[0].solid.fingerprint() == apart.bodies[0].solid.fingerprint());
            whole += 1;
            // whatever was there before, and step after step as somebody builds it: always the same triangles
            let mut grown = Computer::with_block(block);
            let mut part = d.clone();
            part.steps.clear();
            for step in &d.steps {
                part.steps.push(step.clone());
                // what happens in between: a size is pulled, somebody looks, and a computation is broken off at any place
                let mut other = part.clone();
                other.names[0].1 = ["11 mm", "8 mm"][r.below(2) as usize].into();
                match r.below(5) {
                    0 => { for t in ["9 mm", "9.5 mm"] { other.names[0].1 = t.into(); grown.compute_for(&other, &store, &Job::new(), true).unwrap(); } }
                    1 => { grown.first_look(&part, &store, &Job::new()); }
                    2 => { let stops = Job::new(); stops.cancel_after_checks(r.below(80) as usize); broken += usize::from(grown.compute(&part, &store, &stops).is_none()); }
                    3 => { grown.compute(&other, &store, &Job::new()).unwrap(); }
                    _ => {}
                }
                if r.chance(0.7) { grown.compute(&part, &store, &Job::new()).unwrap(); }
            }
            assert_eq!(grown.compute(&d, &store, &Job::new()).unwrap().bodies[0].solid.fingerprint(), s.bodies[0].solid.fingerprint(), "round {round}: it depends on how it came about");
        }
    }
    println!("{same} of {whole} have the same triangles, too; {broken} were broken off");
    assert!(same < whole / 2, "hardly anything was done in one go");
}
