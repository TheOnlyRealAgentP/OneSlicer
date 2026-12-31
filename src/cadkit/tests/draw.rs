//! Drawings as steps of a design, and what is made from them.
use cadkit::area::filled;
use cadkit::design::{Computer, Design, Drawn, FaceRef, How, Num, Place, Plane, State, Store, What};
use cadkit::shapes::Kind;
use cadkit::sketch::{Rule, Shape, Sketch};
use solidkit::rng::Rng;
use solidkit::{Job, Surface, vec2, vec3};
use std::f64::consts::PI;

fn run(d: &Design) -> State {
    Computer::default().compute(d, &Store::default(), &Job::new()).unwrap()
}
#[track_caller]
fn volume(s: &State, want: f64) {
    assert!(s.notes.is_empty(), "{:?}", s.notes);
    let v: f64 = s.bodies.iter().map(|b| b.solid.volume()).sum();
    // round things are made of flat pieces, 0.01 mm away from the circle at most
    assert!((v - want).abs() < 4e-3 * want, "{v} instead of {want}");
    for b in &s.bodies { assert!(b.solid.check(&Job::new()).unwrap().is_clean()) }
}
fn draw(d: &mut Design, on: Option<FaceRef>, sketch: Sketch) -> u32 {
    d.add(What::Draw { on, plane: Plane::default(), sketch })
}
fn made(kind: Kind, size: (&str, f64), draw: u32, how: How, body: u32, around: Option<u32>) -> What {
    What::Shape { kind, sizes: vec![(size.0.into(), size.1.into())], text: String::new(), place: Place::at(0.0, 0.0), how, body, drawn: Some(Drawn { draw, areas: vec![], around }) }
}
/// a plate with a hole, all sizes said
fn plate() -> (Sketch, u32, u32) {
    let mut s = Sketch::default();
    let (p, l) = s.rectangle((0.0, 0.0), (41.0, 29.0));
    let c = s.point(12.0, 14.0);
    let hole = s.circle(c, 4.0);
    let width = s.say(Rule::Length { line: l[0], value: 40.0.into() });
    s.say(Rule::Length { line: l[1], value: 30.0.into() });
    s.say(Rule::Across { p: p[0], q: c, value: 12.0.into() });
    s.say(Rule::Up { p: p[0], q: c, value: 15.0.into() });
    s.say(Rule::Fixed { p: p[0], at: [0.0, 0.0] });
    let across = s.say(Rule::Diameter { curve: hole, value: 10.0.into() });
    (s, width, across)
}

#[test]
fn a_drawing_alone_is_a_design() {
    let mut d = Design::default();
    let id = draw(&mut d, None, plate().0);
    let s = run(&d);
    assert!(s.bodies.is_empty() && s.notes.is_empty());
    let g = &s.drawings[&id];
    assert_eq!((g.free, g.twice.len(), g.areas.len()), (0, 0, 2));
    assert!((g.areas[0].size - (1200.0 - 25.0 * PI)).abs() < 1e-6);
    let text = serde_json::to_string(&d).unwrap();
    assert_eq!(serde_json::from_str::<Design>(&text).unwrap(), d);
}

#[test]
fn it_is_pulled_up_and_the_part_follows_the_drawing() {
    let mut d = Design::default();
    let (sketch, width, across) = plate();
    let id = draw(&mut d, None, sketch);
    let up = d.add(made(Kind::Raised, ("height", 5.0), id, How::New, 0, None));
    let s = run(&d);
    volume(&s, (1200.0 - 25.0 * PI) * 5.0);
    let faces = s.bodies[0].solid.faces().len();
    assert_eq!(faces, 7);
    let round = |s: &State| s.bodies[0].solid.faces().iter().find(|f| matches!(f.surface, Surface::Cylinder { .. })).unwrap().name;
    let name = round(&s);
    // other sizes: the part follows, its faces keep their names, and a value may be a formula
    d.names.push(("Width".into(), "2 * 30 mm".into()));
    d.change(id, |w| if let What::Draw { sketch, .. } = w {
        for r in &mut sketch.rules {
            if r.id == width { *r.rule.value_mut().unwrap() = Num::Formula { f: "Width".into() } }
            if r.id == across { *r.rule.value_mut().unwrap() = 6.0.into() }
        }
    });
    let s = run(&d);
    volume(&s, (1800.0 - 9.0 * PI) * 5.0);
    assert_eq!(round(&s), name);
    // taken off, the drawing is still there
    d.remove(up);
    assert!(run(&d).bodies.is_empty());
    d.remove(id);
    assert!(run(&d).notes.is_empty());
}

#[test]
fn drawn_on_a_face_it_adds_and_cuts() {
    let mut d = Design::default();
    let id = draw(&mut d, None, plate().0);
    let base = d.add(made(Kind::Raised, ("height", 5.0), id, How::New, 0, None));
    let s = run(&d);
    let solid = &s.bodies[0].solid;
    let top = (0..solid.faces().len() as u32).find(|f| matches!(solid.faces()[*f as usize].surface, Surface::Plane { normal, .. } if normal.z > 0.9)).unwrap();
    let on = FaceRef::of(solid, top);
    let mut k = Sketch::default();
    k.rectangle((25.0, 5.0), (35.0, 25.0));
    let second = draw(&mut d, on, k);
    let what = d.add(made(Kind::Raised, ("height", 3.0), second, How::Adds, base, None));
    volume(&run(&d), (1200.0 - 25.0 * PI) * 5.0 + 600.0);
    d.change(what, |w| if let What::Shape { how, .. } = w { *how = How::Cuts });
    volume(&run(&d), (1200.0 - 25.0 * PI) * 5.0 - 600.0);
    // the plate gets higher: the drawing goes up with its face
    d.change(base, |w| if let What::Shape { sizes, .. } = w { sizes[0].1 = 9.0.into() });
    let s = run(&d);
    volume(&s, (1200.0 - 25.0 * PI) * 9.0 - 600.0);
    assert!((s.drawings[&second].frame.origin.z - 9.0).abs() < 1e-9);
    // without its drawing a shape says so, and the rest stays
    d.remove(second);
    let s = run(&d);
    assert_eq!(s.notes[0].text.to_string(), "The drawing it was made from is gone.");
    assert_eq!(s.bodies.len(), 1);
}

#[test]
fn half_an_outline_is_turned_around_a_line() {
    // a ring with a square section, 10 to 14 from the axis, on both sides of a slanted axis
    for (turn, side) in [(0.0, 1.0), (0.0, -1.0), (37.0f64, 1.0), (217.0, -1.0), (90.0, 1.0)] {
        let mut d = Design::default();
        let mut s = Sketch::default();
        let (sn, cs) = turn.to_radians().sin_cos();
        let mut p = |x: f64, y: f64| s.point(5.0 + x * cs - y * sn, -3.0 + x * sn + y * cs);
        let (a, b) = (p(0.0, -10.0), p(0.0, 30.0));
        let q = [p(10.0 * side, 0.0), p(14.0 * side, 0.0), p(14.0 * side, 6.0), p(10.0 * side, 6.0)];
        for k in 0..4 { s.line(q[k], q[(k + 1) % 4]); }
        let axis = s.line(a, b);
        let id = draw(&mut d, None, s);
        d.add(made(Kind::Turned, ("angle", 360.0), id, How::New, 0, Some(axis)));
        let s = run(&d);
        volume(&s, PI * (196.0 - 100.0) * 6.0);
        // the middle is on the axis
        let m = s.bodies[0].solid.bounds().center();
        let want = vec3(5.0 - 3.0 * sn, -3.0 + 3.0 * cs, 0.0);
        assert!((m - want).length() < 0.05, "{m:?} instead of {want:?}");
        // a quarter of it
        let last = d.steps.last().unwrap().id;
        d.change(last, |w| if let What::Shape { sizes, .. } = w { sizes[0].1 = 90.0.into() });
        volume(&run(&d), PI * (196.0 - 100.0) * 1.5);
    }
    // across the line: a word, not a wrong part
    let mut d = Design::default();
    let mut s = Sketch::default();
    s.rectangle((-3.0, 0.0), (5.0, 6.0));
    let (a, b) = (s.point(0.0, -5.0), s.point(0.0, -1.0));
    let axis = s.line(a, b);
    let id = draw(&mut d, None, s);
    d.add(made(Kind::Turned, ("angle", 360.0), id, How::New, 0, Some(axis)));
    let s = run(&d);
    assert!(s.bodies.is_empty() && s.notes[0].text.to_string().starts_with("The outline lies on both sides"), "{:?}", s.notes);
    // a border on the line itself: a cylinder
    let mut d = Design::default();
    let mut s = Sketch::default();
    let (_, l) = s.rectangle((0.0, 0.0), (5.0, 6.0));
    let id = draw(&mut d, None, s);
    d.add(made(Kind::Turned, ("angle", 360.0), id, How::New, 0, Some(l[3])));
    volume(&run(&d), PI * 150.0);
}

#[test]
fn single_areas_are_chosen_and_found_again() {
    let mut s = Sketch::default();
    let (p, l) = s.rectangle((0.0, 0.0), (40.0, 30.0));
    let (u, v) = (s.point(20.0, -5.0), s.point(20.0, 35.0));
    let cut = s.line(u, v);
    s.say(Rule::Upright { line: cut });
    s.say(Rule::Fixed { p: p[0], at: [0.0, 0.0] });
    let at = s.say(Rule::Across { p: p[0], q: u, value: 10.0.into() });
    let w = s.say(Rule::Length { line: l[0], value: 40.0.into() });
    let mut d = Design::default();
    let id = draw(&mut d, None, s);
    let left = run(&d).drawings[&id].areas.iter().find(|a| a.contains(vec2(5.0, 5.0))).unwrap().name();
    let up = d.add(made(Kind::Raised, ("height", 2.0), id, How::New, 0, None));
    // all of it: one solid with one top, the line between is gone
    let s = run(&d);
    volume(&s, 2400.0);
    assert_eq!(s.bodies[0].solid.faces().len(), 6);
    d.change(up, |x| if let What::Shape { drawn: Some(a), .. } = x { a.areas = vec![left.clone()] });
    volume(&run(&d), 600.0);
    // the line moves far: still the left one
    d.change(id, |x| if let What::Draw { sketch, .. } = x { for r in &mut sketch.rules { if r.id == at { *r.rule.value_mut().unwrap() = 35.0.into() } } });
    volume(&run(&d), 35.0 * 60.0);
    // the size contradicts nothing, but a drawing that can't be is shown as it was, with a word
    d.change(id, |x| if let What::Draw { sketch, .. } = x {
        assert!(sketch.rules.iter().any(|r| r.id == w));
        sketch.say(Rule::Length { line: l[2], value: 50.0.into() });
    });
    let s = run(&d);
    assert_eq!(s.notes[0].text.to_string(), "The sizes in this drawing don't go together. It is shown as it was.");
    assert_eq!(s.bodies.len(), 1);
}

#[test]
fn nothing_closed_and_damaged_drawings_say_so() {
    let mut s = Sketch::default();
    let (a, b) = (s.point(0.0, 0.0), s.point(10.0, 0.0));
    s.line(a, b);
    let mut d = Design::default();
    let id = draw(&mut d, None, s.clone());
    d.add(made(Kind::Raised, ("height", 2.0), id, How::New, 0, None));
    assert_eq!(run(&d).notes[0].text.to_string(), "Nothing in the drawing is closed yet.");
    s.curves[0].shape = Shape::Line { a, b: 77 };
    let mut d = Design::default();
    draw(&mut d, None, s);
    let r = run(&d);
    assert!(r.notes[0].left_out && r.notes[0].text.to_string() == "This drawing is damaged.");
}

/// Random drawings pulled up, all of them or some areas: the volume is what the areas say.
#[test]
fn random_drawings_become_parts() {
    let (first, last) = std::env::var("DRAWINGS").ok().and_then(|v| { let (a, b) = v.split_once('-')?; Some((a.parse().ok()?, b.parse().ok()?)) }).unwrap_or((1u64, 60u64));
    for seed in first..=last {
        let mut r = Rng::new(seed);
        let mut s = Sketch::default();
        for _ in 0..1 + r.below(3) { let (x, y) = (r.range(-30.0, 30.0), r.range(-30.0, 30.0)); let c = s.point(x, y); let k = r.range(5.0, 25.0); s.circle(c, k); }
        for _ in 0..r.below(3) { let (x, y, w, h) = (r.range(-40.0, 10.0), r.range(-40.0, 10.0), r.range(5.0, 40.0), r.range(5.0, 40.0)); s.rectangle((x, y), (x + w, y + h)); }
        for _ in 0..r.below(3) { let mut q = || { let (x, y) = (r.range(-50.0, 50.0), r.range(-50.0, 50.0)); s.point(x, y) }; let (a, b) = (q(), q()); s.line(a, b); }
        let mut d = Design::default();
        let id = draw(&mut d, None, s);
        let g = run(&d).drawings[&id].clone();
        let mut which = filled(&g.areas);
        let some = r.below(2) == 1;
        if some { which = (0..g.areas.len()).filter(|_| r.below(2) == 1).collect(); }
        if which.is_empty() { continue }
        let want: f64 = which.iter().map(|k| g.areas[*k].size * 7.0).sum();
        let up = d.add(made(Kind::Raised, ("height", 7.0), id, How::New, 0, None));
        if some { d.change(up, |w| if let What::Shape { drawn: Some(a), .. } = w { a.areas = which.iter().map(|k| g.areas[*k].name()).collect() }); }
        let s = run(&d);
        assert!(s.notes.is_empty(), "seed {seed}: {:?}", s.notes);
        assert!(s.bodies[0].solid.check(&Job::new()).unwrap().is_clean(), "seed {seed}");
        let v = s.bodies[0].solid.volume();
        assert!((v - want).abs() < 0.01 * want + 1.0, "seed {seed}: {v} instead of {want}, areas {which:?} of {}", g.areas.len());
    }
}
