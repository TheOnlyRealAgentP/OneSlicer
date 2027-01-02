//! Drawing by hand: strokes, snapping, typed sizes, taking away, and parts from it, checked by size and volume.
use cadkit::design::*;
use cadkit::session::*;
use cadkit::shapes::Kind;
use cadkit::sketch::{Rule, Shape as Line, Sketch};
use solidkit::rng::Rng;
use solidkit::{Job, vec3};
use std::f64::consts::PI;
use std::time::Duration;

/// Straight from above, 0.2 mm a dp.
fn above(x: f64, y: f64, z: f64) -> Touch {
    Touch { from: vec3(x, y, z + 300.0), dir: vec3(0.0, 0.0, -1.0), mm: 0.2, far: 300.0 }
}
struct Hand(Session, f64);
impl Hand {
    fn new() -> Hand {
        let h = Hand(Session::new(|| {}), 0.0);
        h.0.draw();
        h
    }
    fn wait(&self) -> Shown {
        assert!(self.0.settle(Duration::from_secs(60)), "the result never came");
        self.0.shown()
    }
    fn tool(&self, t: &str) -> &Hand {
        assert!(self.0.pen(t));
        self
    }
    fn stroke(&self, from: (f64, f64), to: (f64, f64)) -> Shown {
        assert!(self.0.grab(above(from.0, from.1, self.1)), "nothing to take at {from:?}");
        for k in 1..=5 { let t = f64::from(k) / 5.0; self.0.drag(above(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t, self.1)) }
        self.0.drop(true);
        self.wait()
    }
    fn tap(&self, x: f64, y: f64) -> Shown {
        self.0.tap(above(x, y, self.1));
        self.wait()
    }
    fn act(&self, a: &str) -> Shown {
        self.0.act(a);
        self.wait()
    }
    fn set(&self, name: &str, v: &str) -> Shown {
        let s = self.0.shown();
        let k = s.values.iter().rev().find(|x| x.name == name).unwrap_or_else(|| panic!("no {name} in {:?}", s.values)).key.clone();
        self.0.set(&k, v).unwrap();
        self.wait()
    }
    fn sketch(&self) -> Sketch {
        let d = self.0.design();
        d.steps.iter().rev().find_map(|s| match &s.what { What::Draw { sketch, .. } => Some(sketch.clone()), _ => None }).unwrap()
    }
    fn sizes(&self) -> Vec<f64> {
        let s = self.sketch();
        assert!(s.is_sound());
        cadkit::area::areas(&s).iter().map(|a| a.size).collect()
    }
}
#[track_caller]
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 4e-3 * b.abs().max(1.0), "{a} instead of {b}");
}
#[track_caller]
fn all_near(a: &[f64], b: &[f64]) {
    assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3 * b.max(1.0)), "{a:?} instead of {b:?}");
}

#[test]
fn a_plate_with_a_hole_from_nothing() {
    let h = Hand::new();
    let s = h.0.shown();
    let p = s.pen.unwrap();
    assert!(p.tool == PenTool::Line && !p.can_raise && p.curves.is_empty());
    assert_eq!(s.hint.unwrap().to_string(), "Draw a line, or touch its ends one after the other.");
    let s = h.tool("rectangle").stroke((-20.2, -15.1), (19.9, 15.3));
    all_near(&h.sizes(), &[1200.0]);
    let p = s.pen.unwrap();
    assert!(p.can_raise && p.areas[0].on && p.areas[0].loops[0].len() >= 8);
    // its size is there to be typed; the drawing follows
    let v: Vec<(&str, &str)> = s.values.iter().map(|v| (v.name, v.value.as_str())).collect();
    assert_eq!((v, s.marks.len()), (vec![("Width", "40"), ("Height", "30")], 2));
    h.set("Width", "50");
    all_near(&h.sizes(), &[1500.0]);
    let s = h.tool("circle").stroke((0.0, 0.0), (5.0, 0.0));
    assert_eq!((s.values.len(), s.values[1].name, s.values[1].value.as_str()), (2, "Diameter", "10"));
    h.set("Diameter", "12");
    all_near(&h.sizes(), &[1500.0 - 36.0 * PI, 36.0 * PI]);
    // without a word about it the hole is a hole
    let s = h.act("raise");
    assert_eq!((s.selected, s.kind.as_deref(), s.pen.is_none(), s.parts), ("shape", Some("raised"), true, 1));
    near(s.volume, (1500.0 - 36.0 * PI) * 10.0);
    assert_eq!((s.values[0].key.as_str(), s.values[0].value.as_str(), s.values.len(), s.handles.len()), ("height", "10", 1, 1));
    h.0.set("height", "4").unwrap();
    near(h.wait().volume, (1500.0 - 36.0 * PI) * 4.0);
    // back into the drawing: the part follows
    assert!(h.0.shown().actions.contains(&"drawing"));
    h.act("drawing");
    let s = h.set("Diameter", "20");
    assert_eq!(s.pen.unwrap().tool, PenTool::Move);
    near(s.volume, (1500.0 - 100.0 * PI) * 4.0);
    let s = h.act("done");
    assert!(s.pen.is_none());
    // and all the way back
    while h.0.shown().can_undo { h.0.undo() }
    assert!(h.wait().empty && h.0.shown().pen.is_none());
    while h.0.shown().can_redo { h.0.redo() }
    near(h.wait().volume, (1500.0 - 100.0 * PI) * 4.0);
}

#[test]
fn lines_by_touches_close_and_stay_joined() {
    let h = Hand::new();
    for (x, y) in [(0.0, 0.0), (30.0, 0.4), (30.3, 20.0)] { h.tap(x, y); }
    let s = h.tap(0.5, 0.3);
    assert_eq!(s.pen.unwrap().curves.len(), 3);
    all_near(&h.sizes(), &[300.0]);
    let k = h.sketch();
    assert_eq!(k.points.len(), 3);
    // level and upright were meant, and stay
    assert!(k.rules.iter().any(|r| matches!(r.rule, Rule::Level { .. })) && k.rules.iter().any(|r| matches!(r.rule, Rule::Upright { .. })), "{:?}", k.rules);
    // it is closed, so the next touch begins something new
    assert_eq!(h.0.shown().hint.unwrap().to_string(), "Draw a line, or touch its ends one after the other.");
    // a corner is dragged: joined, level and upright as before
    h.tool("move").stroke((30.0, 0.0), (40.0, -5.0));
    let k = h.sketch();
    let at = |n: usize| k.at(k.points[n].id).unwrap();
    assert!((at(0).y - at(1).y).abs() < 1e-6 && (at(1).x - at(2).x).abs() < 1e-6, "{k:?}");
    near(at(1).x, 40.0);
    // one step back for each stroke
    h.0.undo();
    all_near(&h.sizes(), &[300.0]);
    h.0.undo();
    assert_eq!(h.sketch().curves.len(), 2);
}

#[test]
fn an_arc_goes_on_from_a_line_without_a_kink() {
    // a slot by hand: line, half circle, line, half circle
    let h = Hand::new();
    h.stroke((0.0, 0.0), (30.0, 0.0));
    h.tool("arc").stroke((30.0, 0.0), (30.0, 10.0));
    h.tool("line").stroke((30.0, 10.0), (0.0, 10.0));
    h.tool("arc").stroke((0.0, 10.0), (0.0, 0.0));
    all_near(&h.sizes(), &[300.0 + 25.0 * PI]);
    assert_eq!(h.sketch().rules.iter().filter(|r| matches!(r.rule, Rule::Touching { .. })).count(), 2);
    near(h.act("raise").volume, (300.0 + 25.0 * PI) * 10.0);
    // an arc on its own can be bent, also to the other side
    let h = Hand::new();
    h.tool("arc").stroke((-10.0, 0.0), (10.0, 0.0));
    let s = h.tool("move").stroke((0.0, -5.0), (0.0, 10.0));
    assert_eq!((s.values[0].name, s.values[0].value.as_str()), ("Radius", "10"));
    let c = s.pen.unwrap().curves[0].points.clone();
    assert!(c[c.len() / 2][1] > 9.9, "{c:?}");
}

#[test]
fn what_is_too_much_is_taken_away() {
    // a circle and a line across it: half a disk
    let h = Hand::new();
    h.tool("circle").stroke((0.0, 0.0), (10.0, 0.0));
    h.tool("line").stroke((-15.0, 0.0), (15.0, 0.0));
    h.tool("erase").tap(0.0, -10.0);
    all_near(&h.sizes(), &[50.0 * PI]);
    h.tap(-13.0, 0.0);
    h.tap(13.0, 0.0);
    all_near(&h.sizes(), &[50.0 * PI]);
    let k = h.sketch();
    assert_eq!(k.curves.len(), 2, "{k:?}");
    near(h.act("raise").volume, 500.0 * PI);
    // the middle of a line between two others: two lines are left, both still level
    let h = Hand::new();
    h.stroke((-30.0, 0.0), (30.0, 0.0));
    h.stroke((-10.0, -10.0), (-10.0, 10.0));
    h.stroke((10.0, -10.0), (10.0, 10.0));
    h.tool("erase").tap(1.0, 0.0);
    let k = h.sketch();
    assert_eq!(k.curves.len(), 4);
    let lengths: Vec<f64> = k.curves.iter().filter_map(|c| match c.shape { Line::Line { a, b } => Some((k.at(a)? - k.at(b)?).length()), _ => None }).collect();
    all_near(&lengths, &[20.0; 4]);
    assert_eq!(k.rules.iter().filter(|r| matches!(r.rule, Rule::Level { .. })).count(), 2);
    // something that nothing crosses goes as a whole
    h.tap(-10.0, 5.0);
    h.0.undo();
    h.tap(-20.0, 0.0);
    assert_eq!(h.sketch().curves.len(), 3);
}

#[test]
fn a_size_that_contradicts_is_named_and_can_take_the_place_of_the_other() {
    let h = Hand::new();
    h.tool("rectangle").stroke((0.0, 0.0), (40.0, 30.0));
    h.set("Width", "40");
    // the opposite side
    h.tool("move").tap(12.0, 30.0);
    let s = h.0.shown();
    let key = s.values.last().unwrap().key.clone();
    let e = h.0.set(&key, "50").unwrap_err().to_string();
    assert_eq!(e, "This doesn't go together with the size of 40 mm.");
    let s = h.wait();
    let o = s.offer.unwrap();
    assert_eq!((o.label.to_string().as_str(), o.act), ("Take away the size of 40 mm", "unsay"));
    all_near(&h.sizes(), &[1200.0]);
    h.act("unsay");
    all_near(&h.sizes(), &[1500.0]);
    assert!(h.0.shown().offer.is_none());
    for bad in ["0", "-5", "9999", "abc"] { assert!(h.0.set(&h.0.shown().values[0].key.clone(), bad).is_err(), "{bad}") }
    all_near(&h.sizes(), &[1500.0]);
}

#[test]
fn half_an_outline_becomes_a_round_part() {
    let h = Hand::new();
    h.tool("rectangle").stroke((10.0, 0.0), (16.0, 20.0));
    h.tool("line").stroke((0.0, -5.0), (0.0, 25.0));
    // the line that was just drawn is still picked; let go of it, then the tool asks for one
    h.tool("move").tap(-20.0, -20.0);
    let s = h.act("turn_around");
    assert_eq!(s.hint.unwrap().to_string(), "Touch the line it turns around.");
    let s = h.tap(0.0, 3.0);
    assert_eq!(s.message.map(|m| m.to_string()), None);
    near(s.volume, PI * (256.0 - 100.0) * 20.0);
    h.0.set("angle", "180").unwrap();
    near(h.wait().volume, PI * (256.0 - 100.0) * 10.0);
}

/// Turned around a line on the ground a part lies on its side; one tap stands it up, whichever way the line went.
#[test]
fn a_turned_part_can_stand_up() {
    for (a, b) in [((0.0, -5.0), (0.0, 25.0)), ((0.0, 25.0), (0.0, -5.0))] {
        let h = Hand::new();
        // a cone-like half: wide at its lower end
        for (p, q) in [((0.0, 0.0), (15.0, 0.0)), ((15.0, 0.0), (5.0, 20.0)), ((5.0, 20.0), (0.0, 20.0)), ((0.0, 20.0), (0.0, 0.0))] { h.stroke(p, q); }
        h.stroke(a, b);
        h.act("help");
        let s = h.act("turn_around");
        let want = PI * 20.0 / 3.0 * (225.0 + 75.0 + 25.0);
        near(s.volume, want);
        assert!((s.low[2] + 15.0).abs() < 0.05, "{:?}", s.low);
        let o = s.offer.unwrap();
        assert_eq!((o.text.unwrap().to_string().as_str(), o.label.to_string().as_str(), o.act), ("It lies on its side.", "Stand it up", "stand"));
        let s = h.act("stand");
        assert!(s.offer.is_none());
        near(s.volume, want);
        assert!(s.low[2].abs() < 1e-5 && (s.high[2] - 20.0).abs() < 1e-3, "{:?} {:?}", s.low, s.high);
        // the wide end is below
        let low = h.0.state().bodies[0].solid.positions().iter().filter(|p| p.z < 0.01).map(|p| (p.x * p.x).max(p.y * p.y)).fold(0.0, f64::max).sqrt();
        assert!(low > 14.0, "{low}");
        // its drawing stands beside it now, and can still be changed
        let p = h.act("drawing").pen.unwrap();
        assert!(p.out[2].abs() < 1e-6 && (p.up[2] - 1.0).abs() < 1e-6, "{p:?}");
        h.act("done");
        h.0.undo();
        assert!((h.wait().low[2] + 15.0).abs() < 0.05);
    }
}

#[test]
fn drawn_on_a_face_it_snaps_to_its_corners_and_adds_to_the_part() {
    let s = Session::new(|| {});
    s.arm(Kind::Box);
    s.settle(Duration::from_secs(60));
    s.draw();
    assert_eq!(s.shown().armed.as_deref(), Some("draw"));
    s.tap(above(3.0, 3.0, 20.0));
    let h = Hand(s, 20.0);
    let f = h.wait().pen.unwrap();
    assert!((f.at[2] - 20.0).abs() < 1e-6 && f.out == [0.0, 0.0, 1.0]);
    // from one corner of the box to the middle of it
    h.tool("rectangle").stroke((-9.0, -9.2), (0.6, 0.4));
    all_near(&h.sizes(), &[100.0]);
    let s = h.act("raise");
    assert_eq!((s.how, s.parts), (Some(How::Adds), 1));
    near(s.volume, 8000.0 + 1000.0);
    h.0.set_how(How::Cuts);
    near(h.wait().volume, 7000.0);
    // the box gets higher: the drawing goes with its face
    let base = h.0.design().steps[0].id;
    h.0.select_step(base);
    h.0.set("height", "30").unwrap();
    near(h.wait().volume, 12000.0 - 1000.0);
}

#[test]
fn single_areas_and_help_lines() {
    let h = Hand::new();
    h.tool("rectangle").stroke((0.0, 0.0), (40.0, 20.0));
    h.tool("line").stroke((10.0, 0.0), (10.0, 20.0));
    all_near(&h.sizes(), &[600.0, 200.0]);
    // both at first; the left one is let go
    let s = h.tool("move").tap(5.0, 5.0);
    assert_eq!(s.pen.unwrap().areas.iter().map(|a| a.on).collect::<Vec<_>>(), [true, false]);
    near(h.act("raise").volume, 6000.0);
    h.0.undo();
    // as a help line it divides nothing
    let s = h.wait();
    assert!(s.pen.is_none() && s.parts == 0);
    let step = h.0.design().steps[0].id;
    h.0.select_step(step);
    h.tap(10.0, 10.0);
    let s = h.act("help");
    assert!(s.pen.unwrap().help);
    all_near(&h.sizes(), &[800.0]);
    h.act("take");
    assert_eq!(h.sketch().curves.len(), 4);
    // nothing chosen: a word, no part
    h.tap(20.0, 10.0);
    assert_eq!(h.act("raise").message.unwrap().to_string(), "Touch the area that becomes the part.");
}

fn more() -> Hand {
    let h = Hand::new();
    h.0.pen_more(true);
    h
}
fn offers(s: &Shown) -> Vec<String> {
    s.pen.as_ref().unwrap().offers.iter().map(|o| o.id.clone()).collect()
}

#[test]
fn corners_are_rounded_by_touch_and_by_pulling() {
    let h = Hand::new();
    h.tool("rectangle").stroke((0.0, 0.0), (40.0, 30.0));
    h.set("Width", "40");
    let s = h.tool("corner").tap(0.5, 0.4);
    let v: Vec<_> = s.values.iter().map(|v| (v.name, v.value.clone())).collect();
    assert_eq!(v, [("Distance", "40".to_string()), ("Radius", "2".to_string())]);
    all_near(&h.sizes(), &[1200.0 - (1.0 - PI / 4.0) * 4.0]);
    h.set("Radius", "5");
    all_near(&h.sizes(), &[1200.0 - (1.0 - PI / 4.0) * 25.0]);
    // pulled inwards the arc comes to the finger: 4.14 mm from the corner is a radius of 10
    let s = h.stroke((40.0, 30.0), (40.0 - 2.93, 30.0 - 2.93));
    assert_eq!(s.values.last().unwrap().value, "10");
    all_near(&h.sizes(), &[1200.0 - (1.0 - PI / 4.0) * 125.0]);
    // the next one is like the last, and the width is still 40
    h.tap(40.0, 0.0);
    all_near(&h.sizes(), &[1200.0 - (1.0 - PI / 4.0) * 225.0]);
    h.set("Distance", "50");
    all_near(&h.sizes(), &[1500.0 - (1.0 - PI / 4.0) * 225.0]);
    let s = h.tap(20.0, 15.0);
    assert_eq!(s.message.unwrap().to_string(), "Touch a corner where two straight lines meet.");
    near(h.act("raise").volume, (1500.0 - (1.0 - PI / 4.0) * 225.0) * 10.0);
}

#[test]
fn an_outline_is_copied_to_the_side() {
    let h = Hand::new();
    h.tool("rectangle").stroke((0.0, 0.0), (40.0, 30.0));
    let s = h.tool("offset").stroke((20.0, 0.0), (20.0, -4.0));
    assert_eq!((s.values.last().unwrap().name, s.values.last().unwrap().value.as_str()), ("Distance", "4"));
    all_near(&h.sizes(), &[48.0 * 38.0 - 1200.0, 1200.0]);
    h.set("Distance", "2");
    all_near(&h.sizes(), &[44.0 * 34.0 - 1200.0, 1200.0]);
    // inside, from the circle too
    h.tool("circle").stroke((20.0, 15.0), (30.0, 15.0));
    h.tool("offset").stroke((30.0, 15.0), (27.0, 15.0));
    all_near(&h.sizes(), &[44.0 * 34.0 - 1200.0, 1200.0 - 100.0 * PI, 51.0 * PI, 49.0 * PI]);
    // nowhere near a line, and further than there is room for: nothing
    let old = h.sketch();
    h.stroke((60.0, 60.0), (70.0, 60.0));
    h.stroke((27.0, 15.0), (20.0, 15.0));
    assert_eq!(h.sketch(), old);
}

#[test]
fn rules_for_what_is_picked() {
    let h = more();
    h.stroke((0.0, 0.0), (30.0, 3.0));
    h.stroke((0.0, 20.0), (30.0, 26.0));
    h.tool("move").tap(15.0, 1.5);
    let s = h.tap(15.0, 23.0);
    assert_eq!(offers(&s), ["parallel", "square", "equal", "angle", "apart", "mirror"]);
    let s = h.act("rule:parallel");
    assert_eq!(s.message.map(|m| m.to_string()), None);
    let way = |k: usize| { let s = h.sketch(); let Line::Line { a, b } = s.curves[k].shape else { panic!() }; let d = s.at(b).unwrap() - s.at(a).unwrap(); d.y.atan2(d.x) };
    assert!((way(0) - way(1)).abs() < 1e-9);
    // what was picked is let go; picked again it tells its rules, and one is taken back
    let at = |k: usize| { let s = h.sketch(); s.middle(s.curves[k].id).unwrap() };
    let s = h.tap(at(0).x, at(0).y);
    let p = s.pen.unwrap();
    assert_eq!(p.rules.iter().map(|r| r.name.to_string()).collect::<Vec<_>>(), ["Parallel"]);
    h.act(&format!("unsay:{}", p.rules[0].id));
    assert!(h.sketch().rules.is_empty());
    // level, and level again: that is so already
    let s = h.act("rule:level");
    assert!(s.message.is_none());
    h.tap(at(0).x, at(0).y);
    let s = h.act("rule:level");
    assert_eq!(s.message.unwrap().to_string(), "That is so already: it follows from the other sizes and rules.");
    assert_eq!(h.sketch().rules.len(), 1);
    // upright contradicts it: the rule in the way is named, and can go
    h.tap(at(0).x, at(0).y);
    let s = if offers(&h.0.shown()).is_empty() { h.tap(at(0).x, at(0).y) } else { h.0.shown() };
    assert!(offers(&s).contains(&"upright".to_string()));
    let s = h.act("rule:upright");
    assert_eq!(s.message.unwrap().to_string(), "This doesn't go together with a line that stays level.");
    let s = h.act("unsay");
    assert!(s.message.is_none() && s.offer.is_none());
    assert!((way(0).abs() - PI / 2.0).abs() < 1e-9);
}

/// Lines tied to each other turn together, and the rule in the way is named although a second line hangs on it.
#[test]
fn a_contradiction_is_named_when_other_lines_hang_on_it() {
    let h = more();
    h.stroke((-25.0, 10.0), (25.0, 5.0));
    h.stroke((-25.0, -25.0), (25.0, -17.0));
    h.tool("move").tap(0.0, 7.5);
    h.tap(0.0, -21.0);
    assert!(h.act("rule:parallel").message.is_none());
    h.tap(0.0, 7.5);
    assert!(h.act("rule:level").message.is_none());
    let k = h.sketch();
    let m = k.middle(k.curves[0].id).unwrap();
    h.tap(m.x, m.y);
    let s = h.act("rule:upright");
    assert_eq!(s.message.unwrap().to_string(), "This doesn't go together with a line that stays level.");
    let o = s.offer.unwrap();
    assert_eq!((o.label.to_string().as_str(), o.act), ("Take away \"Level\"", "unsay"));
    let s = h.act("unsay");
    assert!(s.message.is_none());
    // both stand now, as long as before
    let k = h.sketch();
    for c in &k.curves {
        let Line::Line { a, b } = c.shape else { panic!() };
        let d = k.at(b).unwrap() - k.at(a).unwrap();
        assert!(d.x.abs() < 1e-6 && d.y.abs() > 40.0, "{d:?}");
    }
}

#[test]
fn sizes_between_two_things() {
    let h = more();
    h.tool("rectangle").stroke((0.0, 0.0), (40.0, 30.0));
    h.tool("circle").stroke((12.0, 10.0), (15.0, 10.0));
    // from the left side to the hole
    h.tool("move").tap(0.0, 20.0);
    h.tap(9.0, 10.0);
    let s = h.act("rule:apart");
    let v = s.values.iter().find(|v| v.name == "Distance").unwrap();
    assert_eq!(v.value, "12");
    h.0.set(&v.key.clone(), "15").unwrap();
    let k = h.sketch();
    let (hole, side) = (k.curves[4], k.curves[3]);
    let Line::Circle { center, .. } = hole.shape else { panic!() };
    let c = k.at(center).unwrap();
    assert!(((k.foot(side.id, c).unwrap() - c).length() - 15.0).abs() < 1e-6);
    // two lines that are parallel already: the distance is new all the same, and only the second time it is not
    let h = more();
    h.stroke((-15.0, 0.0), (15.0, 3.0));
    h.stroke((-15.0, 15.0), (15.0, 21.0));
    h.tool("move").tap(0.0, 1.5);
    h.tap(0.0, 18.0);
    assert!(h.act("rule:parallel").message.is_none());
    let both = |h: &Hand| { h.tap(-7.0, 0.8); h.tap(-7.0, 15.8) };
    both(&h);
    let s = h.act("rule:apart");
    assert!(s.message.is_none() && s.values.len() == 1, "{:?}", s.message);
    both(&h);
    assert_eq!(h.act("rule:apart").message.unwrap().to_string(), "That is so already: it follows from the other sizes and rules.");
    // an angle, two points, and the middle of two circles
    let h = more();
    h.stroke((0.0, 0.0), (30.0, 0.0));
    h.stroke((0.0, 0.0), (20.0, 20.0));
    h.tool("move").tap(20.0, 0.0);
    h.tap(12.0, 12.0);
    let s = h.act("rule:angle");
    let v = s.values.iter().find(|v| v.name == "Angle").unwrap();
    assert_eq!((v.value.as_str(), v.unit), ("45", "°"));
    h.0.set(&v.key.clone(), "30").unwrap();
    let k = h.sketch();
    let d = |c: usize| { let Line::Line { a, b } = k.curves[c].shape else { panic!() }; k.at(b).unwrap() - k.at(a).unwrap() };
    assert!((d(0).x * d(1).y - d(0).y * d(1).x).atan2(d(0).dot(d(1))).to_degrees().abs() - 30.0 < 1e-6);
    let h = more();
    h.tool("circle").stroke((0.0, 0.0), (10.0, 0.0));
    h.tool("circle").stroke((30.0, 5.0), (34.0, 5.0));
    h.tool("move").tap(0.0, 0.0);
    let s = h.tap(30.0, 5.0);
    assert_eq!(offers(&s), ["distance", "across", "up", "join"]);
    let s = h.act("rule:up");
    assert_eq!(s.values.iter().map(|v| v.value.as_str()).collect::<Vec<_>>(), ["5"]);
    h.tap(10.0, 0.0);
    let s = h.tap(34.0, 5.0);
    assert!(offers(&s).contains(&"center".to_string()));
    h.act("rule:center");
    all_near(&h.sizes(), &[84.0 * PI, 16.0 * PI]);
}

#[test]
fn half_a_part_is_mirrored_and_it_says_when_nothing_can_move() {
    let h = more();
    for (a, b) in [((0.0, 0.0), (15.0, 0.0)), ((15.0, 0.0), (15.0, 10.0)), ((15.0, 10.0), (0.0, 20.0)), ((0.0, 20.0), (0.0, 0.0))] { h.stroke(a, b); }
    h.tool("move");
    for (x, y) in [(7.0, 0.0), (15.0, 5.0), (7.5, 15.0), (0.0, 10.0)] { h.tap(x, y); }
    h.act("rule:mirror");
    all_near(&h.sizes(), &[225.0, 225.0]);
    let s = h.act("done");
    assert!(s.pen.is_none());
    // the simplest mode: one thing at a time, no rules
    let h = Hand::new();
    h.tool("rectangle").stroke((0.0, 0.0), (40.0, 30.0));
    h.tool("move").tap(20.0, 0.0);
    let p = h.tap(40.0, 10.0).pen.unwrap();
    assert!(!p.many && p.offers.is_empty() && p.rules.is_empty() && p.curves.iter().filter(|c| c.picked).count() == 1);
    assert!(p.free == 4 && p.curves.iter().all(|c| !c.settled));
    // with both sizes and one corner that stays nothing can move
    h.0.pen_more(true);
    h.set("Height", "30");
    h.tap(40.0, 10.0);
    h.tap(20.0, 0.0);
    h.set("Width", "40");
    let s = h.0.shown();
    if s.pen.as_ref().unwrap().picked { h.tap(-20.0, -20.0); }
    h.tap(0.0, 0.0);
    let p = h.act("rule:fixed").pen.unwrap();
    assert!(p.free == 0 && p.curves.iter().all(|c| c.settled), "{p:?}");
}

#[test]
fn an_empty_drawing_leaves_no_trace() {
    let h = Hand::new();
    assert!(!h.0.shown().empty);
    let s = h.act("done");
    assert!(s.empty && !s.can_undo && s.pen.is_none());
    h.0.draw();
    h.stroke((0.0, 0.0), (10.0, 0.0));
    let s = h.act("raise");
    assert_eq!(s.message.unwrap().to_string(), "Nothing is closed yet. Lines have to meet at their ends.");
    let s = h.act("done");
    assert!(!s.empty && s.parts == 0 && s.steps[0].name == "Drawing");
}

/// Everything a hand can do in a drawing, in any order: it stays sound, all rules hold, and undo leads back to nothing.
#[test]
fn random_drawing() {
    let (first, last) = std::env::var("HANDS").ok().and_then(|v| { let (a, b) = v.split_once('-')?; Some((a.parse().ok()?, b.parse().ok()?)) }).unwrap_or((1u64, 25u64));
    let (mut curves, mut parts) = (0, 0);
    for seed in first..=last {
        let mut r = Rng::new(seed);
        let h = Hand::new();
        h.0.pen_more(seed % 2 == 0);
        for n in 0..50 {
            let mut p = || (r.range(-30.0, 30.0), r.range(-30.0, 30.0));
            let (a, b, c) = (p(), p(), p());
            let z = if h.0.shown().pen.is_some_and(|p| p.at[2] > 1.0) { 10.0 } else { 0.0 };
            match r.below(16) {
                0..=2 => { h.0.pen(["line", "rectangle", "circle", "arc", "erase", "move", "corner", "offset", "move"][r.below(9) as usize]); }
                3..=8 => if h.0.grab(above(a.0, a.1, z)) { h.0.drag(above(b.0, b.1, z)); h.0.drag(above(c.0, c.1, z)); h.0.drop(r.below(5) > 0) },
                9 | 10 => h.0.tap(above(a.0, a.1, z)),
                11 => { let v = h.0.shown().values; if !v.is_empty() { let _ = h.0.set(&v[r.below(v.len() as u32) as usize].key, ["3", "12.5", "40", "2*7", "x"][r.below(5) as usize]); } }
                12 => h.0.act(["take", "help", "unsay", "turn_around", "done", "drawing", "stand", "part"][r.below(8) as usize]),
                13 => match (r.below(4), h.0.shown().pen) {
                    (0, _) => h.0.act("raise"),
                    // something that is there: picked, and one of its rules given or taken
                    (_, Some(p)) if !p.curves.is_empty() => {
                        for _ in 0..1 + r.below(3) {
                            let c = &p.curves[r.below(p.curves.len() as u32) as usize].points;
                            let q = c[r.below(c.len() as u32) as usize];
                            h.0.tap(above(q[0], q[1], z));
                        }
                        let p = h.0.shown().pen;
                        let all: Vec<String> = p.iter().flat_map(|p| p.offers.iter().map(|o| format!("rule:{}", o.id)).chain(p.rules.iter().map(|o| format!("unsay:{}", o.id)))).collect();
                        if !all.is_empty() { h.0.act(&all[r.below(all.len() as u32) as usize]) }
                    }
                    _ => {}
                },
                14 => h.0.undo(),
                _ => match r.below(6) {
                    0 => h.0.redo(),
                    1 => h.0.draw(),
                    2 => { h.0.open_drawing(Default::default(), "a.svg", br#"<svg width="40mm" height="30mm" viewBox="0 0 40 30"><rect width="40" height="30" rx="4"/><circle cx="12" cy="15" r="5"/><path d="M20 5C30 5 30 25 20 25Z"/></svg>"#).unwrap(); }
                    3 => { h.0.open_drawing(Default::default(), "b.dxf", b"0\nSECTION\n2\nENTITIES\n0\nCIRCLE\n10\n0\n20\n0\n40\n1\n0\nENDSEC\n0\nEOF\n").unwrap(); h.0.act("inches"); }
                    4 => { let _ = h.0.drawing_file(["dxf", "svg", "pdf"][r.below(3) as usize], cadkit::sheet::Paper::A4); }
                    _ => h.0.act("drawing"),
                },
            }
            for s in &h.0.design().steps { if let What::Draw { sketch, .. } = &s.what {
                assert!(sketch.is_sound(), "seed {seed}, step {n}: {sketch:?}");
                curves = curves.max(sketch.curves.len());
            } }
            if n % 10 == 9 {
                let s = h.wait();
                parts = parts.max(s.parts);
                assert!(!h.0.state().notes.iter().any(|n| n.text.to_string().contains("don't go together")), "seed {seed}, step {n}: {}", serde_json::to_string(&*h.0.design()).unwrap());
                for b in &h.0.state().bodies { assert!(b.solid.check(&Job::new()).unwrap().is_clean(), "seed {seed}, step {n}: {}", serde_json::to_string(&*h.0.design()).unwrap()) }
            }
        }
        while h.0.shown().can_undo { h.0.undo() }
        assert!(h.wait().empty, "seed {seed}");
    }
    println!("up to {curves} curves, {parts} parts");
}

/// Four rounded corners have four sizes of the same name: a size that is typed anew keeps its place and its key, so the next one is where it was.
#[test]
fn a_size_typed_anew_stays_where_it_was() {
    let h = Hand::new();
    h.tool("rectangle").stroke((0.0, 0.0), (60.0, 40.0));
    h.tool("corner");
    for (x, y) in [(0.0, 0.0), (60.0, 0.0), (60.0, 40.0), (0.0, 40.0)] { h.tap(x, y); }
    h.tool("move");
    let radii = |s: &Shown| s.values.iter().filter(|v| v.name == "Radius").map(|v| (v.key.clone(), v.value.clone())).collect::<Vec<_>>();
    let first = radii(&h.wait());
    assert_eq!(first.len(), 4, "{first:?}");
    for (i, (key, _)) in first.iter().enumerate() { h.0.set(key, &(4 + i).to_string()).unwrap(); h.wait(); }
    let now = radii(&h.wait());
    assert_eq!(now.iter().map(|v| &v.0).collect::<Vec<_>>(), first.iter().map(|v| &v.0).collect::<Vec<_>>());
    assert_eq!(now.iter().map(|v| v.1.as_str()).collect::<Vec<_>>(), ["4", "5", "6", "7"]);
}

/// A design of 0.15.0, where every typed radius had gone to the end of the list: it opens as it was, and from then on its sizes stay in their places.
#[test]
fn a_design_with_four_radii_from_before() {
    let text = include_str!("four_radii_0_15_0.json");
    let old: Design = serde_json::from_str(text).unwrap();
    assert_eq!(serde_json::to_value(&old).unwrap(), serde_json::from_str::<serde_json::Value>(text).unwrap(), "nothing of it is read as something else");
    let h = Hand::new();
    h.0.load(old.clone(), Default::default());
    let volume = |r: [f64; 4]| (60.0 * 40.0 - (1.0 - PI / 4.0) * r.iter().map(|r| r * r).sum::<f64>()) * 10.0;
    near(h.wait().volume, volume([4.0, 5.0, 6.0, 7.0]));
    assert_eq!(*h.0.design(), old);
    h.0.select_step(old.steps[0].id);
    h.act("drawing");
    let radii = || h.0.shown().values.iter().filter(|v| v.name == "Radius").map(|v| (v.key.clone(), v.value.clone())).collect::<Vec<_>>();
    let was = radii();
    assert_eq!(was.iter().map(|v| v.1.as_str()).collect::<Vec<_>>(), ["4", "5", "6", "7"]);
    h.0.set(&was[1].0, "9").unwrap();
    h.wait();
    assert_eq!(radii().iter().map(|v| (v.0.as_str(), v.1.as_str())).collect::<Vec<_>>(), was.iter().map(|v| v.0.as_str()).zip(["4", "9", "6", "7"]).collect::<Vec<_>>());
    near(h.act("done").volume, volume([4.0, 9.0, 6.0, 7.0]));
}
