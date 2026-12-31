//! More of the same: rows, grids, circles, mirrored shapes and parts. All follow the first one.

use cadkit::design::{Design, What};
use cadkit::session::{Session, Shown, Touch};
use cadkit::shapes::Kind;
use solidkit::{Job, Solid, Vec3, vec3};
use std::f64::consts::PI;
use std::time::Duration;

const EYE: Vec3 = Vec3 { x: 60.0, y: -200.0, z: 160.0 };
struct Hand(Session);
fn at(p: Vec3) -> Touch {
    let from = p + EYE;
    Touch { from, dir: p - from, mm: 0.1, far: EYE.length() }
}
impl Hand {
    fn wait(&self) -> Shown {
        assert!(self.0.settle(Duration::from_secs(60)));
        for b in &self.0.state().bodies { let c = b.solid.check(&Job::new()).unwrap(); assert!(c.is_clean(), "{c:?}") }
        self.0.shown()
    }
    /// A plate with its corner sizes, standing around the origin.
    fn plate(w: f64, d: f64, h: f64) -> Hand {
        let s = Hand(Session::new(|| ()));
        s.0.arm(Kind::Box);
        for (k, v) in [("width", w), ("depth", d), ("height", h)] { s.0.set(k, &v.to_string()).unwrap(); }
        s.0.disarm();
        s.wait();
        s
    }
    fn shape(&self, k: Kind, x: f64, y: f64, z: f64, sizes: &[(&str, &str)]) -> Shown {
        self.0.arm(k);
        self.0.tap(at(vec3(x, y, z)));
        for (k, v) in sizes { self.0.set(k, v).unwrap(); }
        self.wait()
    }
    fn act(&self, a: &str) -> Shown { self.0.act(a); self.wait() }
    fn set(&self, k: &str, v: &str) -> Shown { self.0.set(k, v).unwrap(); self.wait() }
    fn body(&self, k: usize) -> Solid { self.0.state().bodies[k].solid.clone() }
    fn step(&self, id: u32) -> Shown { self.0.select_step(id); self.wait() }
}
fn value(s: &Shown, k: &str) -> f64 { s.values.iter().find(|v| v.key == k).unwrap_or_else(|| panic!("no {k} in {:?}", s.values)).value.parse().unwrap() }
fn notes(s: &Shown) -> Vec<String> { s.steps.iter().filter_map(|s| s.note.as_ref().map(|n| n.to_string())).collect() }
#[track_caller]
fn near(a: f64, b: f64, by: f64) { assert!((a - b).abs() <= by, "{a} instead of {b}") }
/// How many holes of this diameter go down through the height z at these places.
#[track_caller]
fn holes(s: &Solid, z: f64, at: &[(f64, f64)]) {
    for (x, y) in at { assert!(!s.contains(vec3(*x, *y, z)), "no hole at {x} {y}") }
    let n = s.section(vec3(0.0, 0.0, z), Vec3::Z).len();
    assert_eq!(n, at.len() + 1, "holes at this height");
}

#[test]
fn a_row_a_grid_and_a_circle_of_holes() {
    let h = Hand::plate(80.0, 50.0, 6.0);
    h.shape(Kind::Hole, -30.0, -15.0, 6.0, &[("diameter", "6")]);
    // three in a row, as far from the right edge as from the left
    let s = h.act("repeat");
    assert_eq!((s.again, value(&s, "count"), value(&s, "size"), value(&s, "turn")), (Some("row"), 3.0, 30.0, 0.0));
    holes(&h.body(0), 3.0, &[(-30.0, -15.0), (0.0, -15.0), (30.0, -15.0)]);
    near(h.body(0).volume(), 80.0 * 50.0 * 6.0 - 3.0 * 9.0 * PI * 6.0, 6.0);
    // the first one changes, and so do the others
    h.step(2);
    h.set("diameter", "8");
    near(h.body(0).volume(), 80.0 * 50.0 * 6.0 - 3.0 * 16.0 * PI * 6.0, 8.0);
    h.set("left", "15");
    h.step(3);
    holes(&h.body(0), 3.0, &[(-25.0, -15.0), (5.0, -15.0), (35.0, -15.0)]);
    let s = h.set("count", "2");
    assert!(notes(&s).is_empty());
    // two rows of them: as far from the back as from the front
    let s = h.act("many:grid");
    assert_eq!((s.again, value(&s, "rows"), value(&s, "apart")), (Some("grid"), 2.0, 30.0));
    holes(&h.body(0), 3.0, &[(-25.0, -15.0), (5.0, -15.0), (-25.0, 15.0), (5.0, 15.0)]);
    // around the middle of the face, which stays the middle when the plate grows
    let s = h.act("many:round");
    assert_eq!((s.again, value(&s, "count"), value(&s, "angle"), value(&s, "cx")), (Some("round"), 2.0, 360.0, 0.0));
    assert!(notes(&s).is_empty());
    let s = h.set("count", "6");
    let ring = |x: f64, y: f64, n: usize| (0..n).map(|k| { let a = std::f64::consts::TAU * k as f64 / n as f64; (x * a.cos() - y * a.sin(), x * a.sin() + y * a.cos()) }).collect::<Vec<_>>();
    assert_eq!(notes(&s), ["2 of them don't touch the part."]);
    h.set("count", "2");
    holes(&h.body(0), 3.0, &ring(-25.0, -15.0, 2));
    h.set("count", "3");
    h.step(1);
    h.set("width", "100");
    h.set("depth", "100");
    h.step(2);
    // (it keeps its place from the left and the front)
    let s = h.wait();
    let (x, y) = (value(&s, "left") - 50.0, value(&s, "front") - 50.0);
    holes(&h.body(0), 3.0, &ring(x, y, 3));
    // a middle of its own, and half of the way around
    h.step(3);
    h.set("cx", "10");
    let s = h.set("angle", "90");
    assert_eq!((value(&s, "cx"), value(&s, "cy")), (10.0, 0.0));
    let turned = |a: f64| { let (s, c) = a.to_radians().sin_cos(); (10.0 + (x - 10.0) * c - y * s, (x - 10.0) * s + y * c) };
    holes(&h.body(0), 3.0, &[(x, y), turned(45.0), turned(90.0)]);
    // saved and read again
    let d = h.0.design();
    let back: Design = serde_json::from_str(&serde_json::to_string(&*d).unwrap()).unwrap();
    assert_eq!(back, *d);
    while h.0.shown().can_undo { h.0.undo() }
    assert_eq!(h.wait().parts, 0);
}

#[test]
fn copies_of_copies_and_mirrored_shapes() {
    let h = Hand::plate(80.0, 60.0, 6.0);
    h.shape(Kind::Cylinder, -30.0, -20.0, 6.0, &[("diameter", "8"), ("height", "10")]);
    let s = h.act("mirror");
    assert_eq!((s.again, value(&s, "at")), (Some("mirror"), 0.0));
    let peg = 16.0 * PI * 10.0;
    near(h.body(0).volume(), 80.0 * 60.0 * 6.0 + 2.0 * peg, 4.0);
    assert!(h.body(0).contains(vec3(30.0, -20.0, 12.0)));
    // both of them once more at the back
    let s = h.act("mirror");
    assert_eq!(s.steps.len(), 4);
    let s = h.act("across");
    assert_eq!(s.again, Some("across"));
    for (x, y) in [(-30.0, -20.0), (30.0, -20.0), (-30.0, 20.0), (30.0, 20.0)] { assert!(h.body(0).contains(vec3(x, y, 12.0)), "{x} {y}") }
    near(h.body(0).volume(), 80.0 * 60.0 * 6.0 + 4.0 * peg, 8.0);
    // the first one is moved, all follow
    h.step(2);
    h.set("left", "20");
    for (x, y) in [(-20.0, -20.0), (20.0, -20.0), (-20.0, 20.0), (20.0, 20.0)] { assert!(h.body(0).contains(vec3(x, y, 12.0)), "{x} {y}") }
    // and without it nothing is left of them, with a word
    let s = h.act("remove");
    assert_eq!(notes(&s), ["What it repeats is gone.", "What it repeats is gone."]);
    near(h.body(0).volume(), 80.0 * 60.0 * 6.0, 1e-3);
}

#[test]
fn threads_come_along() {
    let h = Hand::plate(80.0, 40.0, 10.0);
    h.shape(Kind::Hole, -30.0, 0.0, 10.0, &[("diameter", "10")]);
    // repeated first, the thread afterwards: it gets into all of them
    h.act("repeat");
    let plain = h.body(0).volume();
    h.0.arm_dress("thread");
    h.0.tap(at(vec3(-32.5, 4.33, 9.0)));
    let s = h.wait();
    assert_eq!((s.kind.as_deref(), notes(&s).len()), (Some("thread"), 0), "{:?} {:?}", s.message, notes(&s));
    let order: Vec<&str> = s.steps.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(order, ["Box", "Hole", "Screw thread", "Repeated"]);
    // the holes got narrower (M10 in a hole of 10), the same amount each
    let one = |x: f64| { let s = h.body(0); s.section(vec3(0.0, 0.0, 5.0), Vec3::Z).into_iter().filter(|l| l.points.iter().all(|p| (p.x - x).abs() < 8.0)).map(|l| (0..l.points.len()).map(|k| { let (a, b) = (l.points[k], l.points[(k + 1) % l.points.len()]); (a.x * b.y - a.y * b.x) / 2.0 }).sum::<f64>().abs()).sum::<f64>() };
    let (a, b, c) = (one(-30.0), one(0.0), one(30.0));
    assert!(a < 75.0 && a > 55.0, "{a}");
    near(b, a, 0.5);
    near(c, a, 0.5);
    assert!(h.body(0).volume() > plain);
    // another size: all of them
    let s = h.act("pick:M12");
    assert!(notes(&s).is_empty(), "{:?}", notes(&s));
    near(one(30.0), one(-30.0), 0.5);
    assert!(one(30.0) > a + 20.0);
    // the thread was selected: repeating it means the hole with its thread
    h.step(3);
    h.act("remove");
    h.step(4);
    let s = h.act("repeat");
    assert!(s.again == Some("row") && notes(&s).is_empty(), "{:?} {:?} {:?}", s.again, notes(&s), s.values);
    near(one(0.0), one(-30.0), 0.5);
}

#[test]
fn a_part_becomes_whole_at_its_flat_side() {
    // half of a bracket: a box with a cylinder standing on it, and a hole
    let h = Hand::plate(40.0, 30.0, 8.0);
    h.shape(Kind::Hole, 8.0, 0.0, 8.0, &[("diameter", "6")]);
    let half = h.body(0).volume();
    h.0.arm_dress("mirror");
    h.0.tap(at(vec3(0.0, -15.0, 4.0)));
    let s = h.wait();
    assert_eq!((s.kind.as_deref(), s.again, s.parts), (Some("mirror"), Some("both"), 1), "{:?}", s.message);
    let b = h.body(0);
    near(b.volume(), 2.0 * half, 1e-3 * half);
    near(b.bounds().size().y, 60.0, 1e-6);
    assert!(!b.contains(vec3(8.0, -30.0, 4.0)) && b.contains(vec3(-8.0, -30.0, 4.0)));
    // no seam is left where both halves meet
    assert!(b.edges().iter().all(|e| e.smooth || e.corners.iter().any(|c| (b.positions()[*c as usize].y + 15.0).abs() > 1e-6)), "a seam");
    let s = h.act("keep:apart");
    assert_eq!((s.parts, s.again), (2, Some("apart")));
    near(h.body(1).volume(), half, 1e-6 * half);
    let s = h.act("keep:only");
    assert_eq!(s.parts, 1);
    near(h.body(0).bounds().max.y, -15.0, 1e-6);
    // the hole is still a hole that can be changed, on the other side now
    h.step(2);
    h.set("diameter", "10");
    near(h.body(0).volume(), 40.0 * 30.0 * 8.0 - 25.0 * PI * 8.0, 5.0);
}

#[test]
fn a_thin_side_is_hit_from_beside_it() {
    // seen as on a phone: the left side of a board 6 mm high is a few pixels wide
    let look = |p: Vec3| { let eye = vec3(-70.0, -200.0, 160.0); Touch { from: p + eye, dir: -eye, mm: 0.1, far: eye.length() } };
    let h = Hand::plate(100.0, 60.0, 6.0);
    h.0.arm_dress("mirror");
    h.0.tap(look(vec3(-60.0, -5.0, 2.0)));
    let s = h.wait();
    assert!(s.parts == 1 && s.steps.len() == 1 && s.message.as_ref().is_some_and(|m| m.to_string() == "Touch a face of the part."), "too far away: {:?}", s.message);
    // one millimeter beside it, where nothing is
    h.0.tap(look(vec3(-51.0, -5.0, 2.0)));
    let s = h.wait();
    assert_eq!((s.kind.as_deref(), s.message.map(|m| m.to_string())), (Some("mirror"), None));
    let b = h.body(0).bounds();
    assert!((b.min.x + 150.0).abs() < 1e-6 && (b.max.x - 50.0).abs() < 1e-6 && (b.size().z - 6.0).abs() < 1e-6, "{b:?}");
}

#[test]
fn one_of_them_and_two_of_them() {
    let h = Hand::plate(40.0, 30.0, 8.0);
    h.shape(Kind::Hole, -15.0, 0.0, 8.0, &[("diameter", "6")]);
    h.act("repeat");
    h.set("count", "3");
    assert_eq!(notes(&h.set("size", "30")), ["One of them doesn't touch the part."]);
    assert_eq!(notes(&h.set("size", "50")), ["2 of them don't touch the part."]);
    assert_eq!(notes(&h.set("size", "15")), Vec::<String>::new());
}

#[test]
fn parts_of_their_own_and_what_is_wrong() {
    let h = Hand::plate(10.0, 10.0, 10.0);
    // the first shape on the ground: more of it beside it, as one more part
    h.step(1);
    let s = h.act("repeat");
    assert_eq!((s.parts, value(&s, "count"), value(&s, "size")), (2, 3.0, 15.0));
    near(h.body(1).volume(), 2000.0, 1e-6);
    let said = |k: &str, v: &str, what: &str| { let s = h.set(k, v); assert_eq!(notes(&s), [what], "{k} {v}"); h.0.undo(); h.wait(); };
    said("count", "0", "Between 1 and 200 of them are possible.");
    said("count", "201", "Between 1 and 200 of them are possible.");
    said("size", "0", "They need some distance from each other.");
    said("size", "11000", "This is too far away.");
    h.act("many:round");
    said("angle", "0", "The angle has to be between 1 and 360 degrees.");
    h.set("cx", "0");
    let s = h.wait();
    assert_eq!(notes(&s), ["It stands in the middle already. Move it away from there, or give another middle."]);
    h.0.undo();
    h.act("many:grid");
    h.set("rows", "100");
    let s = h.set("count", "100");
    assert_eq!(notes(&s), ["These would be more than 500."]);
    // formulas and names work here too
    h.set("rows", "2");
    let s = h.set("count", "2 * 2");
    assert!(notes(&s).is_empty());
    near(h.body(1).volume(), 7000.0, 1e-6);
    let d = h.0.design();
    assert!(d.steps.iter().any(|s| matches!(&s.what, What::Repeat { .. })));
}
