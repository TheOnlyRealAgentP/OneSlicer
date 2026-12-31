//! Rounding, bevel and hollowing with a simulated finger.

use cadkit::design::*;
use cadkit::session::{Session, Shown, Touch};
use cadkit::shapes::Kind;
use solidkit::open::OpenOptions;
use solidkit::{Job, Solid, Vec3, vec3};
use std::f64::consts::PI;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(60);
/// where one looks from: in front, on the right, from above
const EYE: Vec3 = Vec3 { x: 60.0, y: -200.0, z: 160.0 };

struct Hand(Session);
fn at(p: Vec3) -> Touch {
    let from = p + EYE;
    Touch { from, dir: p - from, mm: 0.1, far: EYE.length() }
}
impl Hand {
    fn new() -> Hand {
        Hand(Session::new(|| ()))
    }
    fn wait(&self) -> Shown {
        assert!(self.0.settle(WAIT), "the result never came");
        for b in &self.0.state().bodies {
            assert!(b.solid.check(&Job::new()).unwrap().is_clean());
        }
        self.0.shown()
    }
    fn a_box(w: &str, d: &str, h: &str) -> Hand {
        let s = Hand::new();
        s.0.arm(Kind::Box);
        for (k, v) in [("width", w), ("depth", d), ("height", h)] { s.set(k, v); }
        s
    }
    fn set(&self, key: &str, v: &str) -> Shown {
        self.0.set(key, v).unwrap();
        self.wait()
    }
    fn tap(&self, x: f64, y: f64, z: f64) -> Shown {
        self.0.tap(at(vec3(x, y, z)));
        self.wait()
    }
    fn dress(&self, tool: &str, x: f64, y: f64, z: f64) -> Shown {
        assert!(self.0.arm_dress(tool));
        assert!(self.0.shown().hint.is_some());
        self.tap(x, y, z)
    }
    fn act(&self, what: &str) -> Shown {
        self.0.act(what);
        self.wait()
    }
}
#[track_caller]
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-3 * b.abs().max(1.0), "{a} instead of {b}");
}
fn value(s: &Shown, key: &str) -> String {
    s.values.iter().find(|v| v.key == key).unwrap_or_else(|| panic!("no {key}: {s:?}")).value.clone()
}
/// what a rounding takes from a straight edge, for each mm
fn off(r: f64) -> f64 {
    (1.0 - PI / 4.0) * r * r
}

#[test]
fn an_edge_gets_round_and_the_size_can_be_pulled_and_typed() {
    let h = Hand::a_box("20", "20", "20");
    let s = h.dress("round", 0.0, -10.0, 20.0);
    assert_eq!((s.selected, s.kind.as_deref(), s.name.as_str(), value(&s, "size").as_str()), ("shape", Some("round"), "Rounding", "2"));
    near(s.volume, 8000.0 - 20.0 * off(2.0));
    // the arrow stands on the edge and points out of the part, between the two faces
    let a = &s.handles[0];
    assert!(a.id == "size" && (v3(a.at) - vec3(0.0, -10.0, 20.0)).length() < 1e-6 && (v3(a.dir) - vec3(0.0, -1.0, 1.0).unit()).length() < 1e-6, "{a:?}");
    let on = |mm: f64| at(v3(a.at) + v3(a.dir) * mm);
    assert!(h.0.grab(on(2.0)));
    h.0.drag(on(5.0));
    h.0.drop(true);
    let s = h.wait();
    assert_eq!(value(&s, "size"), "5");
    near(s.volume, 8000.0 - 20.0 * off(5.0));
    // one step back is the size before, the next one the sharp edge
    h.0.undo();
    assert_eq!(value(&h.wait(), "size"), "2");
    h.0.undo();
    near(h.wait().volume, 8000.0);
    h.0.redo();
    h.0.select_step(2);
    let s = h.set("size", "3.5");
    near(s.volume, 8000.0 - 20.0 * off(3.5));
}

#[test]
fn too_large_says_what_fits_and_offers_it() {
    let h = Hand::a_box("20", "20", "8");
    h.dress("round", 0.0, -10.0, 8.0);
    let s = h.set("size", "30");
    let (said, o) = (s.message.unwrap().to_string(), s.offer.unwrap());
    assert!(said.starts_with("30 mm is too much here. ") && o.act == "fit" && said.contains(o.label.to_string().trim_start_matches("Use ")), "{said} {o:?}");
    assert!(s.steps[1].left_out && s.volume == 3200.0, "the part stays as it was");
    // what was picked is still to be seen
    assert!(!h.0.scene().1.ghost.is_empty());
    let s = h.act("fit");
    let most: f64 = value(&s, "size").parse().unwrap();
    assert!(s.offer.is_none() && s.message.is_none() && (7.0..=8.0).contains(&most), "{most}");
    near(s.volume, 3200.0 - 20.0 * off(most));
    // pulled too far: it stops where there is no more room, and the number says so
    h.0.undo();
    h.0.undo();
    let s = h.wait();
    let a = s.handles[0].clone();
    let on = |mm: f64| at(v3(a.at) + v3(a.dir) * mm);
    assert!(h.0.grab(on(2.0)));
    for mm in [6.0, 20.0, 60.0] {
        h.0.drag(on(mm));
        assert!(h.0.settle(WAIT));
        assert!(!h.0.shown().steps[1].left_out, "the last good picture stays while the finger is down");
    }
    h.0.drop(true);
    let s = h.wait();
    assert!((value(&s, "size").parse::<f64>().unwrap() - most).abs() < 1e-6 && s.message.is_none(), "{s:?}");
}

#[test]
fn a_first_size_that_is_too_large_gets_smaller_by_itself() {
    let h = Hand::a_box("40", "40", "1.5");
    let s = h.dress("round", 0.0, -20.0, 1.5);
    let r: f64 = value(&s, "size").parse().unwrap();
    assert!((1.0..=1.5).contains(&r) && s.message.is_none() && s.offer.is_none(), "{r} {:?}", s.message);
    // and it is one step back, not two
    h.0.undo();
    near(h.wait().volume, 2400.0);
}

#[test]
fn more_edges_a_whole_face_and_taking_one_back() {
    let h = Hand::a_box("20", "20", "20");
    h.dress("round", 0.0, -10.0, 20.0);
    let two = h.tap(10.0, 0.0, 20.0);
    assert_eq!(two.steps.len(), 2, "the same step");
    let State { bodies, .. } = &*h.0.state();
    assert_eq!(bodies[0].solid.faces().iter().filter(|f| f.name.step == 2).count(), 2);
    // the first one again, on its round face
    let s = h.tap(0.0, -10.0 + 2.0 * (1.0 - 0.5f64.sqrt()), 20.0 - 2.0 * (1.0 - 0.5f64.sqrt()));
    near(s.volume, 8000.0 - 20.0 * off(2.0));
    // a face: all four edges around the top
    let h = Hand::a_box("20", "20", "20");
    let s = h.dress("round", 0.0, 0.0, 20.0);
    let What::Blend { edges, .. } = &h.0.design().steps[1].what else { panic!() };
    assert_eq!((edges.len(), s.kind.as_deref()), (4, Some("round")));
    assert!(s.volume < 8000.0 - 70.0 * off(2.0));
    // the edge at the back can't be seen: a touch there means the top
    let h = Hand::a_box("20", "20", "20");
    h.dress("bevel", 0.0, 9.9, 0.0);
    assert!(h.0.design().steps.len() <= 2);
}

#[test]
fn edges_that_go_on_without_a_kink_come_along() {
    let h = Hand::a_box("30", "20", "10");
    // the four upright edges first
    h.dress("round", -15.0, -10.0, 5.0);
    h.tap(15.0, -10.0, 5.0);
    h.set("size", "4");
    // one edge of the top: it runs around both rounded corners
    let s = h.dress("round", 0.0, -10.0, 10.0);
    assert_eq!(s.steps.len(), 3);
    let state = h.0.state();
    let made = state.bodies[0].solid.faces().iter().filter(|f| f.name.step == 3).count();
    assert!(made >= 5, "three sides and two corners in between: {made}");
    // the size of the part still can be changed, and everything follows
    h.0.select_step(1);
    h.wait();
    let s = h.set("width", "50");
    assert!(s.steps.iter().all(|s| !s.left_out) && (s.size.unwrap()[0] - 50.0).abs() < 1e-6, "{:?}", s.steps);
}

#[test]
fn bevels_even_and_uneven() {
    let h = Hand::a_box("20", "20", "20");
    let s = h.dress("bevel", 0.0, -10.0, 20.0);
    assert_eq!((s.kind.as_deref(), s.name.as_str(), value(&s, "other").as_str()), (Some("bevel"), "Bevel", "0"));
    near(s.volume, 8000.0 - 20.0 * 2.0);
    let s = h.set("other", "5");
    near(s.volume, 8000.0 - 20.0 * 5.0);
    // edges without a common face can't have two sizes
    h.tap(10.0, -10.0, 10.0);
    let s = h.tap(10.0, 0.0, 20.0);
    assert!(s.message.unwrap().to_string().starts_with("Two different sizes"), "{:?}", s.steps);
    let s = h.set("other", "0");
    assert!(s.message.is_none() && s.steps.iter().all(|s| !s.left_out));
    // the other kind, with the same edges
    let s = h.act("to_round");
    assert_eq!(s.kind.as_deref(), Some("round"));
    let s = h.act("to_bevel");
    assert_eq!(s.kind.as_deref(), Some("bevel"));
}

#[test]
fn a_box_gets_hollow_open_and_closed() {
    let h = Hand::a_box("20", "20", "20");
    let s = h.dress("hollow", 0.0, 0.0, 20.0);
    assert_eq!((s.kind.as_deref(), value(&s, "wall").as_str()), (Some("hollow"), "2"));
    near(s.volume, 8000.0 - 16.0 * 16.0 * 18.0);
    let s = h.set("wall", "1.2");
    near(s.volume, 8000.0 - 17.6 * 17.6 * 18.8);
    // the front too, then the front again to close it
    let s = h.tap(0.0, -10.0, 5.0);
    near(s.volume, 8000.0 - 17.6 * 18.8 * 18.8);
    let s = h.tap(9.5, -10.0, 5.0);
    near(s.volume, 8000.0 - 17.6 * 17.6 * 18.8);
    // walls that leave nothing
    let s = h.set("wall", "10");
    assert!(s.steps[1].left_out && s.message.is_some(), "{s:?}");
    // closed from the start: it says so, and offers a way out for what is inside
    let h = Hand::a_box("20", "20", "20");
    h.0.arm_dress("hollow");
    assert_eq!(h.0.shown().offer.unwrap().act, "closed");
    let s = h.act("closed");
    near(s.volume, 8000.0 - 16.0f64.powi(3));
    let o = s.offer.unwrap();
    assert!(o.act == "drain" && o.text.is_some());
    assert!(!h.0.scene().1.ghost.is_empty(), "the inside is drawn, one could not know about it otherwise");
    let s = h.act("drain");
    assert_eq!((s.kind.as_deref(), s.steps.len(), s.steps[2].left_out), (Some("hole"), 3, false));
    let round = PI * 4.0 * 2.0;
    assert!((8000.0 - 4096.0 - s.volume - round).abs() < 0.3, "only the floor: {}", s.volume);
    h.0.select_step(2);
    assert!(h.wait().offer.is_none(), "there is a way out now");
}

/// Wavy walls, 36 mm high, from this many points around and this many rings.
fn vase(n: u32, rings: u32) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let ring = |z: f32, k: f32| (0..n).map(move |i| { let a = i as f32 / n as f32 * std::f32::consts::TAU; let r = 20.0 + 5.0 * (3.0 * a + k).sin(); [r * a.cos(), r * a.sin(), z] });
    let mut c: Vec<[f32; 3]> = (0..=rings).flat_map(|k| ring(k as f32 * 36.0 / rings as f32, k as f32 * 2.4 / rings as f32)).collect();
    let mut t = Vec::new();
    for k in 0..rings { for i in 0..n { let (a, b) = (k * n + i, k * n + (i + 1) % n); t.extend([[a, b, a + n], [b, b + n, a + n]]) } }
    c.extend([[0.0, 0.0, 0.0], [0.0, 0.0, 36.0]]);
    let last = (rings + 1) * n;
    for i in 0..n { let j = (i + 1) % n; t.extend([[last, j, i], [last + 1, rings * n + i, rings * n + j]]) }
    (c, t)
}

/// A step that takes long says what it does and how far it is, and can be left: then it was never there.
#[test]
fn a_long_step_can_be_left() {
    if std::env::var_os("ALONE").is_some() { return }   // without threads nothing goes on beside it that could be left
    let (c, t) = vase(420, 220);
    let h = Hand::new();
    h.0.open(c, t, Source { name: "Vase".into(), ..Source::default() }, OpenOptions::default());
    let whole = h.wait().volume;
    let sleep = || std::thread::sleep(std::time::Duration::from_millis(10));
    let start = std::time::Instant::now();
    h.0.arm_dress("hollow");
    h.0.tap(at(vec3(0.0, 0.0, 36.0)));
    let (mut said, mut last) = (Vec::new(), 0);
    loop {
        let s = h.0.shown();
        if let Some(b) = s.busy {
            assert!(b.what.to_string() == "Hollowing out" && b.can_cancel && !b.opens && b.percent >= last, "{b:?} after {last}");
            if b.percent > last { last = b.percent; said.push(last) }
        }
        if s.settled { break }
        sleep();
    }
    println!("{:?}: {said:?}", start.elapsed());
    let hollow = h.wait().volume;
    assert!(hollow < 0.6 * whole && said.len() > 1, "{hollow} of {whole}");
    // the same again, left in the middle
    h.0.undo();
    near(h.wait().volume, whole);
    h.0.arm_dress("hollow");
    h.0.tap(at(vec3(0.0, 0.0, 36.0)));
    let _ = h.0.set("wall", "2.5");
    while h.0.shown().busy.is_none() && !h.0.shown().settled { sleep() }
    assert!(h.0.shown().busy.is_some(), "too quick to be left");
    let left = std::time::Instant::now();
    h.0.cancel_open();
    let s = h.wait();
    println!("left in {:?}", left.elapsed());
    assert!(left.elapsed().as_millis() < 1500 && s.message.is_none() && s.can_redo, "{:?} {:?}", left.elapsed(), s.message);
    // what was there before the last change: hollow with 2 mm, or not yet hollow
    assert!((s.volume - hollow).abs() < 1.0 || (s.volume - whole).abs() < 1.0, "{}", s.volume);
}

#[test]
fn cancel_that_comes_a_moment_too_late_still_takes_the_step_back() {
    let (c, t) = vase(420, 220);
    let h = Hand::new();
    h.0.open(c, t, Source { name: "Vase".into(), ..Source::default() }, OpenOptions::default());
    let whole = h.wait().volume;
    h.0.arm_dress("hollow");
    h.0.tap(at(vec3(0.0, 0.0, 36.0)));
    assert!(h.0.settle(WAIT));
    h.0.cancel_open();
    near(h.wait().volume, whole);
    // much later it means nothing, and a short step was never offered to be left
    h.0.redo();
    let hollow = h.wait().volume;
    std::thread::sleep(std::time::Duration::from_millis(1600));
    h.0.cancel_open();
    near(h.wait().volume, hollow);
    let h = Hand::a_box("40", "30", "20");
    let s = h.dress("hollow", 0.0, 0.0, 20.0);
    h.0.cancel_open();
    near(h.wait().volume, s.volume);
}

#[test]
fn a_freely_shaped_model_gets_hollow() {
    let (c, t) = vase(48, 12);
    let h = Hand::new();
    h.0.open(c, t, Source { name: "Vase".into(), ..Source::default() }, OpenOptions::default());
    let before = h.wait().volume;
    let s = h.dress("hollow", 0.0, 0.0, 36.0);
    assert!(s.message.is_none() && !s.steps[1].left_out, "{:?} {:?}", s.message, s.steps);
    // open at the top, 2 mm of wall and floor: never less than that, and not half as much again
    let side: f64 = (0..720).map(|i| { let a = i as f64 / 720.0 * std::f64::consts::TAU; let (r, d) = (20.0 + 5.0 * (3.0 * a).sin(), 15.0 * (3.0 * a).cos()); r.hypot(d) * std::f64::consts::TAU / 720.0 }).sum();
    let (floor, wall) = (before / 36.0 * 2.0, side * 34.0 * 2.0);
    assert!(s.volume > 0.93 * (floor + wall) && s.volume < 1.4 * (floor + wall), "{} of {before}, about {}", s.volume, floor + wall);
    // thicker walls leave more, and back again gives the same part
    let thick = h.set("wall", "4").volume;
    assert!(thick > 1.5 * s.volume && thick < before, "{thick}");
    near(h.set("wall", "2").volume, s.volume);
}

#[test]
fn what_does_not_work_is_said_in_one_sentence() {
    // no part at all, and beside the part
    let h = Hand::new();
    h.0.arm_dress("round");
    assert!(h.0.shown().message.unwrap().to_string().contains("no part yet"));
    let h = Hand::a_box("20", "20", "20");
    let s = h.dress("round", 80.0, 80.0, 0.0);
    assert!(s.message.is_some() && s.steps.len() == 1 && s.armed.as_deref() == Some("round"), "the tool goes on waiting");
    assert!(!h.0.arm_dress("polish"));
}

#[test]
fn a_rounding_comes_along_when_the_face_is_pulled() {
    let h = Hand::a_box("20", "20", "20");
    h.dress("round", 0.0, -10.0, 20.0);
    h.act("deselect");
    // the top, twice: the shape first, then its face
    h.tap(0.0, 3.0, 20.0);
    let s = h.tap(0.0, 3.0, 20.0);
    assert!(s.selected == "face" && s.hint.is_none(), "nothing to warn about: {:?}", s.hint);
    let s = h.set("pull", "5");
    near(s.volume, 20.0 * 20.0 * 25.0 - 20.0 * off(2.0));
}

/// What hollowing means for the filament: said with the settings that are on, and again when they change.
#[test]
fn hollow_and_filament() {
    let p = |infill: f64| cadkit::weigh::Printing { walls: 0.82, top: 1.0, bottom: 0.6, infill, density: 1.24, nozzle: 0.4, filaments: 1 };
    let grams = |s: &Solid, infill: f64| cadkit::weigh::grams(s, &p(infill), &Job::new()).unwrap();
    // a cube of 20: its skin worked out by hand
    let cube = solidkit::make::cuboid(vec3(20.0, 20.0, 20.0), 1).unwrap();
    let inner = (20.0 - 1.64) * (20.0 - 1.64) * (20.0 - 1.6);
    let by_hand = (8000.0 - inner * 0.85) * 1.24 / 1000.0;
    assert!((grams(&cube, 0.15) / by_hand - 1.0).abs() < 0.04, "{} instead of {by_hand}", grams(&cube, 0.15));
    assert!((grams(&cube, 1.0) - 9.92).abs() < 1e-6);
    let h = Hand::new();
    h.0.arm(Kind::Box);
    for (k, v) in [("width", "40"), ("depth", "40"), ("height", "40")] { h.0.set(k, v).unwrap() }
    h.wait();
    assert!(h.dress("hollow", 0.0, 0.0, 40.0).filament.is_empty());
    h.0.set_printing(p(0.15));
    let s = h.wait();
    let said = |s: &Shown| s.filament.iter().map(|t| t.to_string()).collect::<Vec<_>>();
    assert!(said(&s).len() == 1 && said(&s)[0].starts_with("With 15 % infill"), "{:?}", said(&s));
    // solid, hollow is less for sure
    h.0.set_printing(p(1.0));
    let s = h.wait();
    assert!(said(&s)[0].contains("saves about"), "{:?}", said(&s));
    // closed all around it says what that means for the ceiling
    h.act("closed");
    h.0.undo();
    h.0.undo();
    h.wait();
    h.0.arm_dress("hollow");
    h.0.act("closed");
    let s = h.wait();
    assert!(said(&s).iter().any(|t| t.contains("in the air")), "{:?}", said(&s));
    h.0.act("deselect");
    assert!(h.wait().filament.is_empty());
}

#[test]
fn hollow_again_goes_on_with_the_same_step() {
    let h = Hand::a_box("40", "30", "20");
    let s = h.dress("hollow", 0.0, 0.0, 20.0);
    let (steps, volume) = (s.steps.len(), s.volume);
    // the tool again: the step itself is there to be changed, and its inside is no face to open
    let s = h.dress("hollow", 0.0, 0.0, 20.0);
    assert!(s.steps.len() == steps && s.selected == "shape", "{:?} {}", s.steps, s.selected);
    near(s.volume, volume);
    // a side as well, and the same side again
    let s = h.dress("hollow", 0.0, -15.0, 15.0);
    assert!(s.steps.len() == steps && s.volume < volume - 100.0, "{:?} {}", s.steps, s.volume);
    // with something after it, a touch inside still means the cavity that is there
    h.0.disarm();
    h.0.arm(Kind::Hole);
    h.tap(-20.0, 0.0, 10.0);
    let s = h.0.shown();
    let steps = s.steps.len();
    let s = h.dress("hollow", 0.0, 0.0, 2.0);
    assert!(s.steps.len() == steps && s.selected == "shape", "{:?} {}", s.steps, s.selected);
}
