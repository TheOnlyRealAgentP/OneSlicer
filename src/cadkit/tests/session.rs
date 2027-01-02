//! Whole sessions with simulated fingers: what a person does on the screen, checked by volume and size.

use cadkit::design::*;
use cadkit::session::*;
use cadkit::shapes::Kind;
use solidkit::make::{Detail, Hole, cuboid, cylinder, hole};
use solidkit::open::OpenOptions;
use solidkit::{Job, Solid, Vec3, combine, vec3};
use std::f64::consts::PI;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(60);

/// A finger on this place of the part, seen from in front and above, 0.2 mm a dp.
fn finger(at: Vec3) -> Touch {
    finger_from(at, vec3(60.0, -200.0, 160.0))
}
fn finger_from(at: Vec3, eye: Vec3) -> Touch {
    Touch { from: at + eye, dir: eye * -1.0, mm: 0.2, far: eye.length() }
}
struct Hand(Session);
impl Hand {
    fn new() -> Self {
        Hand(Session::new(|| {}))
    }
    fn wait(&self) -> Shown {
        assert!(self.0.settle(WAIT), "the result never came");
        self.0.shown()
    }
    fn tap(&self, x: f64, y: f64, z: f64) -> Shown {
        self.0.tap(finger(vec3(x, y, z)));
        self.wait()
    }
    fn set(&self, key: &str, v: &str) -> Shown {
        self.0.set(key, v).unwrap();
        self.wait()
    }
    fn drag(&self, from: Vec3, to: Vec3) -> Shown {
        assert!(self.0.grab(finger(from)), "nothing to take at {from:?}");
        for k in 1..=6 {
            let at = from.lerp(to, f64::from(k) / 6.0);
            self.0.drag(finger(at));
        }
        self.0.drop(true);
        self.wait()
    }
    fn handle(&self, id: &str) -> (Vec3, Vec3) {
        let s = self.wait();
        let h = s.handles.iter().find(|h| h.id == id && v3(h.dir).dot(vec3(60.0, -200.0, 160.0)) > 0.0).unwrap_or_else(|| panic!("no handle {id} in {:?}", s.handles));
        (v3(h.at), v3(h.dir))
    }
    fn pull(&self, id: &str, by: f64) -> Shown {
        let (at, dir) = self.handle(id);
        self.drag(at, at + dir * by)
    }
    fn value(&self, key: &str) -> String {
        let s = self.0.shown();
        s.values.iter().find(|v| v.key == key).unwrap_or_else(|| panic!("no value {key} in {:?}", s.values)).value.clone()
    }
    fn solid(&self) -> Solid {
        self.wait();
        let s = self.0.state();
        assert_eq!(s.bodies.len(), 1, "{:?}", s.notes);
        s.bodies[0].solid.clone()
    }
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 2e-3 * b.abs().max(1.0), "{a} instead of {b}");
}

#[test]
fn from_nothing_to_a_part_for_the_plate() {
    let h = Hand::new();
    let s = h.0.shown();
    assert!(s.empty && !s.can_undo && s.hint.is_some());
    assert!(h.0.for_plate().is_err());
    h.0.arm(Kind::Hole);
    assert_eq!(h.0.shown().message.unwrap().to_string(), "A hole needs a part. Start with a shape.");

    h.0.arm(Kind::Box);
    let s = h.wait();
    assert_eq!((s.selected, s.parts), ("shape", 1));
    assert_eq!(s.message, None);
    // typed and dragged sizes
    h.set("width", "60");
    h.set("depth", "2 * 20");
    let s = h.pull("height", -10.0);
    assert_eq!(h.value("height"), "10");
    near(s.volume, 60.0 * 40.0 * 10.0);
    // the right side is pulled, the left one stays
    let s = h.pull("width", 10.0);
    assert_eq!(h.value("width"), "70");
    near(s.low[0], -30.0);
    near(s.high[0], 40.0);

    // a cylinder on top: the touch near the middle lands exactly in the middle of the face
    h.0.arm(Kind::Cylinder);
    assert!(h.0.shown().hint.is_some() && h.0.shown().armed.as_deref() == Some("cylinder"));
    let s = h.tap(6.0, 1.0, 10.0);
    assert_eq!((s.selected, s.name.as_str(), s.how), ("shape", "Cylinder", Some(How::Adds)));
    assert_eq!((h.value("left"), h.value("front")), ("35".into(), "20".into()));
    h.set("left", "15");
    let s = h.wait();
    near(s.volume, 70.0 * 40.0 * 10.0 + PI * 100.0 * 20.0);

    // a hole through it, on its top face
    h.0.arm(Kind::Hole);
    let s = h.tap(-15.0, 0.0, 30.0);
    assert_eq!((s.name.as_str(), h.value("left").as_str()), ("Hole", "10"));
    near(s.volume, 70.0 * 40.0 * 10.0 + PI * 100.0 * 20.0 - PI * 2.25 * 2.25 * 30.0);
    h.pull("diameter", 2.0);
    assert_eq!(h.value("diameter"), "9", "dragged in whole millimeters at this zoom");
    let v = h.solid().volume();
    near(v, 28000.0 + PI * 2000.0 - PI * 4.5 * 4.5 * 30.0);
    assert!(h.0.shown().settled);

    let plate = h.0.for_plate().unwrap();
    assert_eq!((plate.len(), plate[0].name.as_str(), plate[0].mesh.bad), (1, "Part", 0));
    assert!(plate[0].mesh.positions.iter().all(|p| p[2] >= 0.0));

    // all the way back and forth again
    let mut n = 0;
    while h.0.shown().can_undo { h.0.undo(); n += 1 }
    assert!(h.wait().empty && n > 7);
    while h.0.shown().can_redo { h.0.redo() }
    near(h.solid().volume(), v);
}

#[test]
fn the_first_shape_of_a_new_design_stands_at_once() {
    let h = Hand::new();
    for _ in 0..50 {
        h.0.arm(Kind::Box);
        assert_eq!(h.0.shown().selected, "shape", "not waiting for another touch");
        h.0.load(Design::default(), Models::new());
    }
}

#[test]
fn a_shape_slides_and_snaps_to_the_middle() {
    let h = Hand::new();
    h.0.arm(Kind::Box);
    h.set("width", "80");
    h.set("depth", "80");
    h.0.arm(Kind::Cylinder);
    h.tap(-25.0, -20.0, 20.0);
    let undo = h.0.design();
    // taken at its side, in one go to a place that is nearly the middle in x
    assert!(h.0.grab(finger(vec3(-25.0, -30.0, 24.0))));
    h.0.drag(finger(vec3(0.7, -14.3, 24.0)));
    let s = h.0.shown();
    assert_eq!(s.guides.len(), 1, "a line shows that it is in the middle");
    h.0.drop(true);
    h.wait();
    assert_eq!((h.value("left"), h.value("front")), ("40".into(), "36".into()));
    assert!(h.0.shown().guides.is_empty());
    h.0.undo();
    assert_eq!(h.0.design(), undo);
    // a touch that is taken away changes nothing
    h.wait();
    assert!(h.0.grab(finger(vec3(-25.0, -30.0, 24.0))));
    h.0.drag(finger(vec3(10.0, 10.0, 24.0)));
    h.0.drop(false);
    assert_eq!(h.0.design(), undo);
    // beside the part the view turns
    assert!(!h.0.grab(finger(vec3(300.0, 0.0, 0.0))));
}

#[test]
fn a_second_touch_means_the_face_and_pulling_it_is_one_step() {
    let h = Hand::new();
    h.0.arm(Kind::Cylinder);
    h.wait();
    h.0.disarm();
    let s = h.tap(0.0, 0.0, 20.0);
    assert_eq!(s.selected, "shape");
    let s = h.tap(0.0, 0.0, 20.0);
    assert_eq!((s.selected, s.actions.contains(&"part")), ("face", true));
    h.pull("pull", 5.0);
    h.pull("pull", 5.0);
    assert_eq!(h.0.design().steps.len(), 2, "both pulls are one step");
    assert_eq!(h.value("pull"), "10");
    near(h.solid().volume(), PI * 100.0 * 30.0);
    h.set("pull", "-5");
    near(h.solid().volume(), PI * 100.0 * 15.0);
    // a finger that is only laid down leaves no step
    let before = h.0.design();
    h.0.tap(finger(vec3(200.0, 0.0, 0.0)));
    assert_eq!(h.0.shown().selected, "none");
    assert_eq!(h.0.design(), before);
}

#[test]
fn a_grab_without_moving_leaves_no_step_behind() {
    let h = Hand::new();
    h.0.arm(Kind::Box);
    h.wait();
    h.0.act("part");
    assert_eq!(h.0.shown().selected, "body");
    let before = h.0.design();
    assert!(h.0.grab(finger(vec3(0.0, 0.0, 20.0))));
    h.0.drop(true);
    h.wait();
    assert_eq!(h.0.design().steps.len(), before.steps.len());
    // the whole part is moved
    h.drag(vec3(0.0, 0.0, 20.0), vec3(12.0, 6.0, 20.0));
    assert_eq!(h.solid().bounds().center(), vec3(12.0, 6.0, 10.0));
    h.set("turn", "45");
    near(h.solid().bounds().size().x, 800f64.sqrt());
}

/// A plate with four holes and a boss, as it comes from a model site: only triangles, somewhere in space.
fn site_file() -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let job = Job::new();
    let d = Detail::NORMAL;
    let plate = cuboid(vec3(80.0, 50.0, 8.0), 0).unwrap();
    let boss = cylinder(9.0, 14.0, d, 0).unwrap().moved(vec3(40.0, 25.0, 0.0)).unwrap();
    let part = combine::join(&plate, &boss, &job).unwrap().solid;
    let h = Hole { radius: 2.5, depth: 9.0, tip_angle: 0.0, countersink: None, counterbore: None };
    let drills: Vec<Solid> = [(10.0, 10.0), (70.0, 10.0), (10.0, 40.0), (70.0, 40.0)].iter().map(|(x, y)| hole(&h, 1.0, d, 0, &job).unwrap().moved(vec3(*x, *y, 8.0)).unwrap()).collect();
    let m = combine::cut_all(&part, &drills, &job).unwrap().solid.slicer_mesh();
    (m.positions, m.triangles)
}
fn open(h: &Hand) -> Shown {
    let (c, t) = site_file();
    h.0.open(c, t, Source { name: "Bracket".into(), page: "https://example.org/42".into(), license: "CC BY".into(), author: "Kim".into() }, OpenOptions::default());
    h.wait()
}
const PLATE: f64 = 80.0 * 50.0 * 8.0 + PI * 81.0 * 6.0 - 4.0 * PI * 6.25 * 8.0;

#[test]
fn a_downloaded_model_can_be_changed_right_away() {
    let h = Hand::new();
    let s = open(&h);
    assert_eq!(s.message, None);
    assert_eq!((s.title.as_str(), s.source.license.as_str(), s.parts), ("Bracket", "CC BY", 1));
    assert!(s.report.unwrap().largest_distance < 0.01);
    near(s.volume, PLATE);

    // a hole: touched, made wider by typing and by dragging
    let s = h.tap(12.5, 10.0, 8.0);
    assert_eq!((s.selected, s.name.as_str()), ("feature", "Hole"));
    assert_eq!(h.value("diameter"), "5");
    h.set("diameter", "6");
    near(h.solid().volume(), PLATE - PI * (9.0 - 6.25) * 8.0);
    h.pull("diameter", 1.0);
    assert_eq!(h.value("diameter"), "8");
    // it moves
    h.drag(vec3(14.0, 10.0, 8.0), vec3(22.0, 10.0, 8.0));
    let moved = h.solid();
    near(moved.volume(), PLATE - PI * (16.0 - 6.25) * 8.0);
    assert!(moved.contains(vec3(10.0, 10.0, 4.0)) && !moved.contains(vec3(18.0, 10.0, 4.0)));
    // and goes
    h.0.act("remove");
    near(h.solid().volume(), PLATE + PI * 6.25 * 8.0);

    // the side is pulled, with nothing drawn before
    let s = h.tap(30.0, 0.0, 4.0);
    assert_eq!(s.selected, "face");
    h.pull("pull", 10.0);
    near(h.solid().volume(), PLATE + PI * 6.25 * 8.0 + 80.0 * 8.0 * 10.0);

    // new shapes stand on the old model
    h.0.arm(Kind::Box);
    let s = h.tap(25.0, 40.0, 8.0);
    assert_eq!(s.how, Some(How::Adds));
    h.set("height", "5");
    near(h.solid().volume(), PLATE + PI * 6.25 * 8.0 + 6400.0 + 2000.0);
    assert!(h.solid().check(&Job::new()).unwrap().is_clean());

    while h.0.shown().can_undo { h.0.undo() }
    assert!(h.wait().empty);
}

#[test]
fn opening_can_be_canceled_and_refuses_politely() {
    if std::env::var_os("ALONE").is_some() { return }   // without threads nothing goes on beside it that could be left
    let h = Hand::new();
    let (c, t) = site_file();
    h.0.open(c, t, Source::default(), OpenOptions::default());
    h.0.cancel_open();
    std::thread::sleep(Duration::from_millis(300));
    let s = h.wait();
    assert!(s.empty && s.busy.is_none() && s.message.is_none());
    // garbage: no numbers, wrong indices, nothing at all, a flat sheet
    for (c, t) in [(vec![], vec![]), (vec![[f32::NAN; 3]; 3], vec![[0, 1, 2]]), (vec![[0.0; 3]; 3], vec![[0, 1, 9]]), (vec![[0.0, 0.0, 0.0], [9.0, 0.0, 0.0], [0.0, 9.0, 0.0]], vec![[0, 1, 2]])] {
        h.0.open(c, t, Source::default(), OpenOptions::default());
        let s = h.wait();
        assert!(s.empty, "nothing came of it");
        assert!(!s.message.unwrap().to_string().is_empty());
    }
}

#[test]
fn a_face_beside_a_rounding_says_so_before_it_is_pulled() {
    // a slot: its flat sides run smoothly into the round ends
    let h = Hand::new();
    h.0.arm(Kind::Slot);
    h.set("height", "20");
    h.0.disarm();
    let s = Hand::tap(&h, 0.0, -3.0, 10.0);
    assert_eq!((s.selected, s.hint), ("shape", None));
    let s = Hand::tap(&h, 0.0, -3.0, 10.0);
    assert_eq!(s.selected, "face");
    assert!(s.hint.unwrap().to_string().contains("leaves a step"));
    let s = Hand::tap(&h, 0.0, 0.0, 20.0);
    assert_eq!((s.selected, s.hint), ("shape", None));
}

#[test]
fn two_parts_become_one() {
    let h = Hand::new();
    h.0.arm(Kind::Box);
    h.wait();
    h.0.arm(Kind::Box);
    let s = h.tap(40.0, 0.0, 0.0);
    assert_eq!((s.parts, s.how), (2, Some(How::New)));
    h.set("x", "10");
    h.set("height", "30");
    for (op, volume) in [(Op::Join, 8000.0 + 6000.0 + 2000.0), (Op::Cut, 4000.0), (Op::Common, 4000.0)] {
        h.0.tap(finger(vec3(-6.0, -10.0, 10.0)));
        h.0.act("part");
        h.0.arm_combine(op);
        let s = h.tap(15.0, -10.0, 10.0);
        assert_eq!((s.parts, s.selected), (1, "body"), "{:?}", s.message);
        near(s.volume, volume);
        h.0.undo();
        assert_eq!(h.wait().parts, 2);
    }
    // the second box can also be made to cut the first one, and be alone again
    h.tap(15.0, -10.0, 25.0);
    h.0.set_how(How::Cuts);
    let s = h.wait();
    assert_eq!((s.parts, s.how), (1, Some(How::Cuts)));
    h.0.set_how(How::New);
    assert_eq!(h.wait().parts, 2);
}

#[test]
fn a_design_in_inches_shows_and_takes_inches() {
    let h = Hand::new();
    h.0.arm(Kind::Box);
    h.wait();
    h.0.set_inches(true);
    h.set("width", "1 1/2");
    h.set("depth", "25.4 mm");
    assert_eq!((h.value("width"), h.value("depth")), ("1.5".into(), "1".into()));
    near(h.solid().bounds().size().x, 38.1);
    assert_eq!(h.0.set("width", "abc").unwrap_err().to_string(), "There is no value called \"abc\".");
    assert_eq!(h.0.set("width", "0").unwrap_err().in_unit(true).to_string(), "Width has to be between 0.002 in and 78.74 in.");
    assert_eq!(h.value("width"), "1.5");
}

fn pick(r: &mut solidkit::rng::Rng, n: usize) -> usize {
    r.below(n as u32) as usize
}

/// Thousands of random touches, drags, values, undos: never a panic, never a broken part, and always a way back.
#[test]
fn random_hands() {
    // HANDS=first-last for a longer hunt
    // 9030: a face that is moved made the geometry engine stop in the middle; that costs this step and nothing else
    let (first, last) = std::env::var("HANDS").ok().and_then(|v| { let (a, b) = v.split_once('-')?; Some((a.parse().ok()?, b.parse().ok()?)) }).unwrap_or((1u64, 12u64));
    for seed in (first..=last).chain([9030]) {
        let mut r = solidkit::rng::Rng::new(seed);
        let h = Hand::new();
        if seed % 3 == 0 { open(&h); }
        for n in 0..60 {
            // a file that is opened beside what is there
            if seed % 3 == 1 && n == 30 { open(&h); }
            let mut p = |s: f64| vec3(r.range(-s, s), r.range(-s, s), r.range(0.0, s));
            let (a, b) = (p(40.0), p(40.0));
            match r.below(15) {
                0 | 1 => h.0.arm(Kind::ALL[pick(&mut r, 10)]),
                2..=4 => h.0.tap(finger(a)),
                5 | 6 => if h.0.grab(finger(a)) { h.0.drag(finger(b)); h.0.drag(finger(a)); h.0.drag(finger(b)); h.0.drop(r.below(4) > 0) },
                7 => {
                    let v = h.0.shown().values;
                    if !v.is_empty() { let _ = h.0.set(&v[pick(&mut r, v.len())].key, ["3", "12.5", "-4", "0", "2*7", "x"][pick(&mut r, 6)]); }
                }
                8 => h.0.act(["copy", "remove", "part", "flatten", "deselect"][pick(&mut r, 5)]),
                9 => h.0.arm_combine([Op::Join, Op::Cut, Op::Common][pick(&mut r, 3)]),
                10 => h.0.undo(),
                12 => match r.below(4) { 3 => h.0.compare(r.below(3) > 0), 0 => h.0.act(["fit", "drain", "to_bevel", "to_round", "closed"][pick(&mut r, 5)]), 1 => { h.0.arm_dress("hollow"); } _ => { h.0.arm_dress(["round", "bevel"][pick(&mut r, 2)]); } },
                13 => { h.0.arm_dress(["round", "bevel"][pick(&mut r, 2)]); h.0.tap(finger(a)); }
                11 => match r.below(3) { 0 => h.0.start_over(Design::default(), Models::new()), _ => h.0.redo() },
                _ => h.0.set_how([How::New, How::Adds, How::Cuts][pick(&mut r, 3)]),
            }
            if n % 10 == 9 {
                h.wait();
                for b in &h.0.state().bodies {
                    let c = b.solid.check(&Job::new()).unwrap();
                    assert!(c.is_clean(), "seed {seed}, step {n}: {c:?}\n{}", serde_json::to_string(&*h.0.design()).unwrap());
                }
            }
        }
        while h.0.shown().can_undo { h.0.undo() }
        // all the way back is the empty page; for a file that was opened as a design of its own it is that file, untouched
        let first = h.wait().empty || matches!(&h.0.design().steps[..], [s] if matches!(s.what, What::Open { .. }));
        assert!(first, "seed {seed}: {}", serde_json::to_string(&*h.0.design()).unwrap());
    }
}

#[test]
fn a_torn_file_in_inches_is_mended_and_says_what_was_done() {
    let (c, mut t) = cadkit::teach::sample().unwrap();
    t.swap_remove(40);
    t.swap_remove(7);
    let c = c.iter().map(|p| p.map(|v| v / 25.4)).collect();
    let h = Hand::new();
    h.0.open(c, t, Source { name: "Torn".into(), ..Source::default() }, OpenOptions::default());
    let s = h.wait();
    assert_eq!(s.message, None);
    let lines: Vec<String> = s.report.unwrap().lines.iter().map(|l| l.to_string()).collect();
    assert!(lines.iter().any(|l| l.starts_with("Holes in the surface closed: ")), "{lines:?}");
    // nobody can know from a few millimeters whether it is a small part or a file in inches: so it asks
    near(s.size.unwrap()[0], 75.0 / 25.4);
    assert_eq!((s.hint.unwrap().to_string().as_str(), s.actions), ("This model is only 2.953 mm large. Is the file in inches?", vec!["inches"]));
    h.0.act("inches");
    let s = h.wait();
    near(s.size.unwrap()[0], 75.0);
    near(s.volume, 75.0 * 50.0 * 8.0 + PI * 81.0 * 6.0 - 4.0 * PI * 6.25 * 8.0);
    assert!(s.hint.is_none() && s.actions.is_empty());
    // round holes are still round holes
    let s = h.tap(-27.5, -15.0, 8.0);
    assert_eq!((s.selected, h.value("diameter").as_str()), ("feature", "5"));
}

#[test]
fn a_part_is_not_called_after_its_file_ending() {
    for (file, title) in [("Bracket.stl", "Bracket"), ("v1.2 plate.STEP", "v1.2 plate"), ("v1.2 plate", "v1.2 plate"), (".stl", ""), ("Größe.3mf", "Größe"), ("", "")] {
        let h = Hand::new();
        let (c, t) = cadkit::teach::sample().unwrap();
        h.0.open(c, t, Source { name: file.into(), ..Source::default() }, OpenOptions::default());
        assert_eq!(h.wait().title, title, "{file}");
    }
}

#[test]
fn arrows_and_sizes_are_on_both_sides_and_only_the_near_one_is_taken() {
    let h = Hand::new();
    h.0.arm(Kind::Box);
    let s = h.wait();
    assert_eq!(s.handles.iter().filter(|h| h.id == "width").count(), 2);
    assert_eq!(s.marks.iter().filter(|m| m.key == "width" && m.side.is_some()).count(), 2);
    // from the left, the left side is pulled and the right one stays
    let eye = vec3(-200.0, -60.0, 120.0);
    let at = vec3(-10.0, 0.0, 10.0);
    assert!(h.0.grab(finger_from(at + vec3(-3.0, 0.0, 0.0), eye)));
    h.0.drag(finger_from(at + vec3(-13.0, 0.0, 0.0), eye));
    h.0.drop(true);
    let s = h.wait();
    assert_eq!((s.low[0], s.high[0]), (-20.0, 10.0));
}

fn one_box(size: f32) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let c = (0..8).map(|i| [if i & 1 != 0 { size } else { 0.0 }, if i & 2 != 0 { size } else { 0.0 }, if i & 4 != 0 { size } else { 0.0 }]).collect();
    (c, vec![[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]])
}

#[test]
fn a_second_model_is_not_mistaken_for_the_first() {
    let h = Hand::new();
    for size in [20.0f32, 30.0] {
        h.0.start_over(Design::default(), Models::new());
        let (c, t) = one_box(size);
        h.0.open(c, t, Source { name: format!("Box {size}"), ..Source::default() }, OpenOptions::default());
        let s = h.wait();
        assert!((s.volume - (size as f64).powi(3)).abs() < 1.0, "{size}: {}", s.volume);
    }
}

#[test]
fn a_new_design_can_be_undone_and_each_keeps_its_place_on_the_plate() {
    let h = Hand::new();
    h.0.arm(Kind::Box);
    h.set("width", "33");
    let (first, own) = (h.0.design(), h.0.link());
    h.0.start_over(Design::default(), Models::new());
    let s = h.wait();
    assert!(s.empty && s.can_undo && h.0.link() != own);
    // a model opened now: one step back leads to the design before, not to an empty page
    let (c, t) = one_box(20.0);
    h.0.open(c, t, Source { name: "Box".into(), ..Source::default() }, OpenOptions::default());
    let s = h.wait();
    assert!(s.source.name == "Box" && s.report.is_some(), "{s:?}");
    let (second, other) = (h.0.design(), h.0.link());
    h.0.undo();
    let s = h.wait();
    assert_eq!((h.0.design(), h.0.link()), (first.clone(), own));
    assert!(s.report.is_none() && s.size.unwrap()[0] == 33.0, "{s:?}");
    h.0.redo();
    let s = h.wait();
    assert_eq!((h.0.design(), h.0.link()), (second, other));
    assert!(s.report.is_some() && (s.volume - 8000.0).abs() < 1.0);
    // a shape after New: one step back is the empty page, the next one the design before
    h.0.undo();
    h.0.start_over(Design::default(), Models::new());
    h.0.arm(Kind::Sphere);
    h.wait();
    h.0.undo();
    assert!(h.wait().empty);
    h.0.undo();
    h.wait();
    assert_eq!((h.0.design(), h.0.link()), (first, own));
    // nothing to keep: New on an empty page leaves no trace
    let e = Hand::new();
    e.0.start_over(Design::default(), Models::new());
    assert!(!e.wait().can_undo);
}

#[test]
fn the_model_as_it_came_is_always_there() {
    let h = Hand::new();
    // torn: two triangles are missing
    let (c, mut t) = site_file();
    t.truncate(t.len() - 2);
    h.0.open(c.clone(), t.clone(), Source { name: "torn.stl".into(), ..Source::default() }, OpenOptions::default());
    let s = h.wait();
    assert!(s.original && s.report.is_some());
    h.0.arm(Kind::Box);
    h.tap(40.0, 25.0, 8.0);
    let same = |s: &Session| {
        let o = s.as_they_came().unwrap();
        assert!(o.len() == 1 && o[0].mesh.positions == c && o[0].mesh.triangles == t);
    };
    same(&h.0);
    // in a project file, and in the folder that is written after every change
    let (d, m) = cadkit::pack::from_bytes(&h.0.to_bytes(), &Job::new()).unwrap();
    let again = Hand::new();
    again.0.load(d.clone(), m.clone());
    same(&again.0);
    let dir = std::env::temp_dir().join(format!("cadkit-came-{}", std::process::id()));
    cadkit::pack::keep(&dir, &d, &m).unwrap();
    let (d, m) = cadkit::pack::kept(&dir, &Job::new()).unwrap();
    cadkit::pack::forget(&dir);
    again.0.load(d, m);
    same(&again.0);
    // a design that was made here has no such thing
    let own = Hand::new();
    own.0.arm(Kind::Box);
    assert!(!own.wait().original && own.0.as_they_came().is_err());
}

#[test]
fn a_model_opened_beside_a_part_can_be_seen_and_may_be_in_inches() {
    let h = Hand::new();
    h.0.arm(Kind::Box);
    h.wait();
    let (mut c, t) = site_file();
    c.iter_mut().flatten().for_each(|x| *x /= 25.4);
    h.0.open(c, t, Source { name: "Plate".into(), ..Source::default() }, OpenOptions::default());
    let s = h.wait();
    let apart = || {
        let state = h.0.state();
        let (a, b) = (state.bodies[0].solid.bounds(), state.bodies[1].solid.bounds());
        assert!(b.min.x >= a.max.x + 4.99 && b.min.x < a.max.x + 7.0, "{a:?} {b:?}");
        assert!(((a.min.y + a.max.y) - (b.min.y + b.max.y)).abs() < 1.5 && b.min.z.abs() < 1e-6, "{a:?} {b:?}");
    };
    apart();
    assert_eq!((s.parts, s.selected, s.actions[0]), (2, "body", "inches"));
    h.0.act("inches");
    let s = h.wait();
    assert!(s.actions[0] != "inches" && (h.0.state().bodies[1].solid.bounds().size().x - 80.0).abs() < 0.01);
    apart();
    h.0.undo();
    h.0.undo();
    assert_eq!(h.wait().parts, 1);
}

/// A page in a browser fetches the letters only when a design has some.
#[test]
fn letters_may_come_after_the_text() {
    let h = Hand::new();
    h.0.arm(Kind::Box);
    h.0.arm(Kind::Text);
    h.tap(0.0, 0.0, 20.0);
    let s = h.wait();
    let volume = s.volume;
    assert_eq!(s.steps[1].note.as_ref().map(|n| n.msg), Some("The letters are not there."));
    let font = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/fonts/HarmonyOS_Sans_SC_Regular.ttf")).unwrap();
    h.0.set_font(font.clone()).unwrap();
    let s = h.wait();
    assert!(s.steps[1].note.is_none() && (s.volume - volume).abs() > 1.0, "{} {volume}", s.volume);
    // the same ones again change nothing
    let scene = s.scene;
    h.0.set_font(font).unwrap();
    assert_eq!(h.wait().scene, scene);
    assert!(h.0.set_font(vec![1, 2, 3]).is_err());
}

#[test]
fn typing_a_text_is_one_step_back() {
    let h = Hand::new();
    h.0.arm(Kind::Box);
    h.0.arm(Kind::Text);
    h.tap(0.0, 0.0, 20.0);
    let before = h.0.design();
    for t in ["M", "M8", "M8 x", "M8 x 20"] { h.0.set_text(t) }
    assert_eq!(h.wait().text.as_deref(), Some("M8 x 20"));
    h.0.undo();
    assert_eq!(h.0.design(), before);
    h.0.redo();
    assert_eq!(h.wait().text.as_deref(), Some("M8 x 20"));
    // something else in between: a step of its own
    h.0.set_text("A");
    h.set("height", "2");
    h.0.set_text("AB");
    h.0.undo();
    assert_eq!(h.wait().text.as_deref(), Some("A"));
}

#[test]
fn the_kept_design_never_takes_the_place_of_what_is_being_opened() {
    let dir = std::env::temp_dir().join(format!("cadkit-late-{}", std::process::id()));
    cadkit::pack::forget(&dir);
    {
        let h = Hand::new();
        assert!(!h.0.keep_in(&dir));
        h.0.arm(Kind::Sphere);
        h.wait();
        // written right after the result is there
        for _ in 0..200 { if cadkit::pack::kept(&dir, &Job::new()).is_some_and(|k| !k.0.steps.is_empty()) { break } std::thread::sleep(Duration::from_millis(20)) }
    }
    let h = Hand::new();
    let (c, t) = site_file();
    h.0.open(c, t, Source { name: "Plate".into(), ..Source::default() }, OpenOptions::default());
    assert!(!h.0.keep_in(&dir));
    let s = h.wait();
    assert!(s.source.name == "Plate" && s.steps.len() == 1, "{s:?}");
    // and with nothing open it comes back
    let h = Hand::new();
    assert!(h.0.keep_in(&dir));
    cadkit::pack::forget(&dir);
}

fn named(name: &str) -> Source {
    Source { name: name.into(), ..Source::default() }
}

#[test]
fn a_file_opened_while_another_is_on_its_way_comes_too() {
    if std::env::var_os("ALONE").is_some() { return }   // without threads nothing goes on beside it that could be left
    let h = Hand::new();
    let (c, t) = site_file();
    h.0.open(c, t, named("Plate"), OpenOptions::default());
    let (c, t) = one_box(20.0);
    h.0.open(c.clone(), t.clone(), named("Box"), OpenOptions::default());
    let s = h.0.shown();
    assert!(!s.settled && s.busy.is_some(), "{s:?}");
    let s = h.wait();
    assert_eq!((s.parts, s.message.is_none()), (2, true));
    let state = h.0.state();
    let (a, b) = (state.bodies[0].solid.bounds(), state.bodies[1].solid.bounds());
    assert!((a.size().x - 80.0).abs() < 0.01 && b.min.x >= a.max.x + 4.99, "the first one first, the next one beside it: {a:?} {b:?}");
    // the first one is left: the other one comes all the same
    let h = Hand::new();
    let (pc, pt) = site_file();
    h.0.open(pc, pt, named("Plate"), OpenOptions::default());
    h.0.open(c, t, named("Box"), OpenOptions::default());
    h.0.cancel_open();
    let s = h.wait();
    assert_eq!((s.parts, s.source.name.as_str()), (1, "Box"));
}

#[test]
fn a_file_that_was_left_takes_nothing_from_the_next_one() {
    // the one that is left ends at some moment during the next one
    for n in 0..40u64 {
        let h = Hand::new();
        let (c, t) = site_file();
        h.0.open(c, t, named("Plate"), OpenOptions::default());
        std::thread::sleep(Duration::from_micros(n * 700));
        h.0.start_over(Design::default(), Models::new());
        let (c, t) = one_box(20.0);
        h.0.open(c, t, named("Box"), OpenOptions::default());
        let s = h.wait();
        assert!(s.source.name == "Box" && s.parts == 1 && (s.volume - 8000.0).abs() < 1.0, "round {n}: {s:?}");
    }
}

#[test]
fn asking_until_it_is_settled_is_enough() {
    // a slow computer: every call that something is new takes long, and nobody listens to it
    let s = Session::new(|| std::thread::sleep(Duration::from_millis(60)));
    let (c, t) = site_file();
    s.open(c, t, named("Plate"), OpenOptions::default());
    let ask = |s: &Session| {
        let end = std::time::Instant::now() + WAIT;
        loop {
            let now = s.shown();
            if now.settled { return now }
            assert!(std::time::Instant::now() < end, "never settled: {now:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let now = ask(&s);
    assert!(now.size.is_some() && now.parts == 1 && now.busy.is_none(), "{now:?}");
    let (number, scene) = s.scene();
    assert!(number == now.scene && scene.layers.len() == 1, "the scene is made, and it is the one that was told");
    // and again after a change
    s.start_over(Design::default(), Models::new());
    s.arm(Kind::Box);
    let now = ask(&s);
    let (number, scene) = s.scene();
    assert!(number == now.scene && scene.layers.len() == 1 && now.size.unwrap()[0] == 20.0, "{now:?}");
}

#[test]
fn the_difference_from_the_original_is_exact() {
    let h = Hand::new();
    assert_eq!(open(&h).allows.unwrap().to_string(), "You may print, change and sell it. Name the author.");
    // a hole wider: a ring is taken away. A block on top: added
    h.tap(10.0, 7.6, 8.0);
    h.set("diameter", "6");
    h.0.arm(Kind::Box);
    h.tap(60.0, 25.0, 8.0);
    h.set("width", "10");
    h.set("depth", "10");
    h.set("height", "5");
    let plain = h.0.scene().0;
    h.0.compare(true);
    let s = h.wait();
    let c = s.compared.expect("a comparison");
    near_by(c.added, 500.0, 0.5);
    near_by(c.removed, PI * (9.0 - 6.25) * 8.0, 1.0);
    near_by(c.volume, PLATE, 5.0);
    assert!((c.size[0] - 80.0).abs() < 1e-6 && s.selected == "none");
    let (number, scene) = h.0.scene();
    use cadkit::view::Tint;
    let of = |t: Tint| scene.layers.iter().filter(|l| l.tint == t).count();
    assert!(number > plain && of(Tint::Part) == 1 && of(Tint::Added) == 1 && of(Tint::Removed) == 1, "{}", scene.layers.len());
    // a touch ends it, and the part is there again
    let s = h.tap(40.0, 5.0, 8.0);
    assert!(s.compared.is_none() && h.0.scene().1.layers.iter().all(|l| l.tint == Tint::Part) && h.0.scene().1.layers.len() == 1);
    // so does undo, and nothing changed at all is no difference
    h.0.compare(true);
    h.0.undo();
    assert!(h.wait().compared.is_none());
    while h.0.design().steps.len() > 1 { h.0.undo() }
    h.0.compare(true);
    let c = h.wait().compared.unwrap();
    assert_eq!((c.added, c.removed), (0.0, 0.0));
    h.0.compare(false);
    assert!(h.wait().compared.is_none());
    // without an opened model there is nothing to compare with
    let own = Hand::new();
    own.0.arm(Kind::Box);
    own.0.compare(true);
    let s = own.wait();
    assert!(s.compared.is_none() && s.message.is_some());
}
#[track_caller]
fn near_by(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() < by, "{a} instead of {b}");
}

#[test]
fn the_parts_of_an_object_stay_parts() {
    let h = Hand::new();
    let moved = |by: [f32; 3]| { let (mut c, t) = one_box(20.0); c.iter_mut().for_each(|p| for k in 0..3 { p[k] += by[k] }); (c, t) };
    let object = || Source { name: "Lamp.3mf".into(), author: "Kim".into(), ..Source::default() };
    for (n, (name, by)) in [("Foot", [0.0, 0.0, 0.0]), ("Shade", [0.0, 0.0, 20.0]), ("Switch", [20.0, 0.0, 0.0])].into_iter().enumerate() {
        let (c, t) = moved(by);
        h.0.open_part(c, t, object(), OpenOptions::default(), Some((name.into(), n as u32 + 1)));
    }
    let s = h.wait();
    assert_eq!((s.parts, s.selected, s.title.as_str(), s.source.author.as_str()), (3, "none", "Lamp", "Kim"));
    // each where it was, though they touch
    let state = h.0.state();
    assert_eq!(state.bodies.iter().map(|b| p3(b.solid.bounds().min)).collect::<Vec<_>>(), [[0.0; 3], [0.0, 0.0, 20.0], [20.0, 0.0, 0.0]]);
    let parts = |h: &Hand| h.0.for_plate().unwrap().into_iter().map(|p| (p.name, p.key, p.same)).collect::<Vec<_>>();
    assert_eq!(parts(&h), [("Foot".into(), 1, true), ("Shade".into(), 2, true), ("Switch".into(), 3, true)]);
    // a hole in one of them: the others are as they were
    h.0.arm(Kind::Hole);
    h.tap(30.0, 10.0, 20.0);
    assert_eq!(parts(&h), [("Foot".into(), 1, true), ("Shade".into(), 2, true), ("Switch".into(), 3, false)]);
    // two become one; the third is still itself
    h.tap(3.0, 0.0, 5.0);
    h.0.act("part");
    h.wait();
    h.0.arm_combine(Op::Join);
    h.tap(3.0, 0.0, 30.0);
    assert_eq!(parts(&h), [("Foot".into(), 1, false), ("Switch".into(), 3, false)]);
    // all of them came in one step
    while h.0.design().steps.len() > 3 { h.0.undo() }
    h.0.undo();
    assert!(h.wait().empty);
}

/// Painting on a part goes along with it: `moved` leads from the model as it was opened to where it is now.
#[test]
fn it_is_known_how_a_part_was_moved_as_a_whole() {
    let h = Hand::new();
    let at = |t: &solidkit::Transform, p: [f64; 3], q: [f64; 3]| assert!((t.point(v3(p)) - v3(q)).length() < 1e-3, "{:?} instead of {q:?}", t.point(v3(p)));
    open(&h);
    let before = h.0.state().bodies[0].solid.positions().to_vec();
    let part = |h: &Hand| h.0.for_plate().unwrap().remove(0);
    at(&part(&h).moved, [1.0, 2.0, 3.0], [1.0, 2.0, 3.0]);
    let id = h.0.state().bodies[0].id;
    h.0.select_step(id);
    h.set("by_x", "30");
    h.set("turn", "90");
    // a hole in it changes nothing about that
    h.0.arm(Kind::Hole);
    h.0.tap(finger_from(vec3(30.0, 30.0, 8.0), vec3(0.0, 0.0, 200.0)));
    h.wait();
    h.0.select_step(id);
    h.set("by_z", "4");
    let p = part(&h);
    // every corner of the model is found again where `moved` says, but for those the hole took
    let now = h.0.state().bodies[0].solid.positions().to_vec();
    let there = before.iter().filter(|c| { let q = p.moved.point(**c); now.iter().any(|n| (*n - q).length() < 1e-4) }).count();
    assert!(there * 10 >= before.len() * 9, "{there} of {}", before.len());
    assert!((p.moved.det() - 1.0).abs() < 1e-9 && p.moved.shift.length() > 1.0);
    // as it came: not moved
    let back = h.0.as_they_came().unwrap().remove(0);
    at(&back.moved, [1.0, 2.0, 3.0], [1.0, 2.0, 3.0]);
    // a shape of one's own goes with its place
    let h = Hand::new();
    h.0.arm(Kind::Box);
    h.set("x", "12");
    at(&part(&h).moved, [0.0; 3], [12.0, 0.0, 0.0]);
}

/// Sizes and arrows stand on the part where it is now, and mean the same as before it was moved.
#[test]
fn sizes_go_along_when_the_whole_part_is_moved() {
    let h = Hand::new();
    h.0.arm(Kind::Box);
    h.set("width", "40");
    h.0.arm(Kind::Cylinder);
    h.tap(5.0, 0.0, 20.0);
    let before = h.set("diameter", "8");
    let left = h.value("left");
    let peg = h.0.design().steps[1].id;
    h.0.act("part");
    h.wait();
    h.set("by_x", "50");
    h.set("by_z", "7");
    h.0.select_step(peg);
    let s = h.wait();
    assert_eq!(h.value("left"), left);
    let top = |s: &Shown| s.handles.iter().find(|h| h.id == "height").unwrap().at;
    let (a, b) = (top(&before), top(&s));
    assert!((b[0] - a[0] - 50.0).abs() < 1e-6 && (b[2] - a[2] - 7.0).abs() < 1e-6, "{a:?} {b:?}");
    let mark = |s: &Shown| s.marks.iter().find(|m| m.key == "left").unwrap().a;
    assert!((mark(&s)[0] - mark(&before)[0] - 50.0).abs() < 1e-6, "{:?} {:?}", mark(&before), mark(&s));
    // dragged and typed they do what they say
    let v = h.pull("height", 5.0).volume;
    near(v, 40.0 * 20.0 * 20.0 + PI * 16.0 * 25.0);
    let (at, _) = h.handle("height");
    h.drag(at - vec3(0.0, 0.0, 10.0) + vec3(0.0, -4.0, 0.0), at - vec3(3.0, 0.0, 10.0) + vec3(0.0, -4.0, 0.0));
    let x = |h: &Hand| h.0.for_plate().unwrap()[0].mesh.positions.iter().filter(|p| p[2] > 27.5).map(|p| p[0]).fold(f32::MIN, f32::max);
    assert!((f64::from(x(&h)) - (50.0 + 5.0 - 3.0 + 4.0)).abs() < 0.6, "{}", x(&h));
    h.set("left", "10");
    assert!((f64::from(x(&h)) - (50.0 - 20.0 + 10.0 + 4.0)).abs() < 0.05, "{}", x(&h));
}

/// Two projects are put together: each part finds its own design again.
#[test]
fn designs_of_two_projects_keep_apart() {
    use cadkit::pack::{from_shelf, join, shelve};
    let one = shelve(&shelve(&[], 0, b"first", None).0, 0, b"second", None).0;
    let two = shelve(&shelve(&[], 7, b"third", None).0, 1, b"fourth", None).0;
    let (all, by) = join(&one, &two);
    assert_eq!(by, 2);
    for (n, text) in [(1, &b"first"[..]), (2, b"second"), (9, b"third"), (3, b"fourth")] { assert_eq!(from_shelf(&all, n), Some(text), "{n}"); }
    // the next one gets a free number
    assert_eq!(shelve(&all, 0, b"new", None).1, 10);
    // nothing, and no shelf at all
    assert_eq!(join(&one, &[]), (one.clone(), 2));
    assert_eq!(from_shelf(&join(b"x", &two).0, 7), Some(&b"third"[..]));
    // a number there is no room for is left out
    assert_eq!(from_shelf(&join(&one, &shelve(&[], u32::MAX, b"last", None).0).0, 1), Some(&b"first"[..]));
}

/// A part with many steps: a picture of it comes before the result that is kept, it shows the same part, and nobody takes it for the result.
#[test]
fn many_steps_are_seen_before_they_are_done() {
    use std::sync::{Arc, Mutex, OnceLock, Weak};
    type Seen = (bool, bool, f64);
    let (me, seen): (Arc<OnceLock<Weak<Session>>>, Arc<Mutex<Vec<Seen>>>) = Default::default();
    let (m, l) = (me.clone(), seen.clone());
    let s = Arc::new(Session::new(move || {
        let Some(s) = m.get().and_then(Weak::upgrade) else { return };
        let state = s.state();
        if let Some(b) = state.bodies.first() { let x = s.shown(); assert!(x.busy.is_none() || !x.looks, "nobody has to wait for what can be seen"); l.lock().unwrap().push((x.settled, x.looks, b.solid.volume())) }
    }));
    me.set(Arc::downgrade(&s)).unwrap();
    let mut d = Design::default();
    let size = |k: &str, v: f64| (k.to_string(), v.into());
    let plate = d.add(What::Shape { kind: Kind::Box, sizes: vec![size("width", 200.0), size("depth", 120.0), size("height", 8.0)], place: Place::at(0.0, 0.0), how: How::New, body: 0, drawn: None, text: String::new() });
    for n in 0..40 {
        let place = Place { lift: 8.0.into(), ..Place::at(-90.0 + 20.0 * f64::from(n % 10), -45.0 + 30.0 * f64::from(n / 10)) };
        let (kind, how) = if n % 4 == 3 { (Kind::Cylinder, How::Adds) } else { (Kind::Hole, How::Cuts) };
        d.add(What::Shape { kind, sizes: vec![size("diameter", 6.0)], place, how, body: plate, drawn: None, text: String::new() });
    }
    s.load(d, Models::default());
    assert!(s.settle(WAIT));
    for change in [None, Some("210"), Some("205")] {
        if let Some(width) = change {
            seen.lock().unwrap().clear();
            s.select_step(plate);
            s.set("width", width).unwrap();
            assert!(s.settle(WAIT));
        }
        let end = s.state().bodies[0].solid.volume();
        let fresh = Computer::default().compute(&s.design(), &Store::default(), &Job::new()).unwrap();
        assert_eq!(s.state().bodies[0].solid.fingerprint(), fresh.bodies[0].solid.fingerprint(), "what is kept is done step by step");
        let first = seen.lock().unwrap().iter().any(|(settled, looks, v)| !settled && *looks && (v - end).abs() < 1e-6 * end);
        assert!(first || std::env::var("ALONE").is_ok(), "{:?}, {end}", seen.lock().unwrap());
    }
    // undone while it is still at work
    let (before, design) = (s.state().bodies[0].solid.fingerprint(), s.design());
    for w in ["150", "160", "170"] { s.set("width", w).unwrap() }
    for _ in 0..3 { s.undo() }
    assert!(s.settle(WAIT));
    assert_eq!((s.design(), s.state().bodies[0].solid.fingerprint()), (design, before));
}

fn open_solid(h: &Hand, s: &Solid) {
    let m = s.slicer_mesh();
    h.0.open(m.positions, m.triangles, Source::default(), OpenOptions::default());
}

/// Cut open to look inside: what is in front of the plane can't be touched, what is behind it can, and the part stays as it is.
#[test]
fn a_part_that_is_cut_open_is_touched_inside() {
    let h = Hand::new();
    // a block of 60 x 40 x 30 standing on the ground with a room inside: 20 x 20 x 10
    let block = cuboid(vec3(60.0, 40.0, 30.0), 1).unwrap();
    let room = cuboid(vec3(20.0, 20.0, 10.0), 2).unwrap().moved(vec3(20.0, 10.0, 10.0)).unwrap();
    let all = combine::cut(&block, &room, &Job::new()).unwrap().solid;
    open_solid(&h, &all);
    let s = h.wait();
    let (volume, steps) = (s.volume, s.steps.len());
    let (low, high) = (v3(s.low), v3(s.high));
    let mid = (low + high) * 0.5;
    assert!(s.section.is_none() && h.0.section_plane().is_none());
    // from the front, in the middle: the room's floor is seen and touched
    h.0.section("front", None);
    let s = h.wait();
    let cut = s.section.unwrap();
    assert_eq!((cut.way, cut.value.as_str()), ("front", "20"));
    assert!((cut.whole - 40.0).abs() < 1e-9 && (cut.deep - 20.0).abs() < 1e-9);
    let [x, y, z, w] = h.0.section_plane().unwrap();
    assert!((vec3(x, y, z) - vec3(0.0, -1.0, 0.0)).length() < 1e-12 && (w + mid.y).abs() < 1e-9);
    let floor = vec3(mid.x, mid.y + 5.0, low.z + 10.0);
    h.tap(floor.x, floor.y, floor.z);
    let s = h.wait();
    assert_eq!(s.selected, "feature", "the room");
    // the cut itself is the part, and nothing behind it
    h.tap(low.x + 5.0, mid.y, low.z + 5.0);
    assert_eq!(h.wait().selected, "body");
    // the other half is not there: a finger on its front goes on to what is behind the plane
    h.0.section("flip", None);
    let s = h.wait();
    assert!((s.section.unwrap().deep - 20.0).abs() < 1e-9);
    h.0.tap(finger_from(vec3(mid.x, high.y, low.z + 5.0), vec3(0.0, 200.0, 20.0)));
    assert_eq!(h.wait().selected, "body", "the cut, 20 mm behind where the back was");
    h.0.tap(finger_from(vec3(low.x + 5.0, mid.y + 10.0, high.z), vec3(0.0, 0.0, 200.0)));
    assert_eq!(h.wait().selected, "none", "the top over the half that is left out");
    h.0.tap(finger_from(vec3(low.x + 5.0, mid.y - 10.0, high.z), vec3(0.0, 0.0, 200.0)));
    assert_ne!(h.wait().selected, "none", "the top that is still there");
    h.0.tap(finger_from(vec3(low.x + 5.0, mid.y - 10.0, high.z), vec3(0.0, 0.0, 200.0)));
    assert_eq!(h.wait().selected, "face");
    // seen from behind it is the half at the back that is left out, and from behind and in front the same place
    h.0.section("front", Some([mid.x, 500.0, 300.0]));
    assert!(h.0.section_plane().unwrap()[1] > 0.0 && h.wait().section.unwrap().way == "front");
    // along this face
    h.0.section("face", None);
    let c = h.wait().section.unwrap();
    assert_eq!((c.way, c.whole.round(), c.deep.round()), ("face", 30.0, 15.0));
    // typed, by the slider and by the arrow
    h.0.section_typed("12.5 mm").unwrap();
    assert_eq!(h.wait().section.unwrap().value, "12.5");
    h.0.section_to(8.04);
    assert_eq!(h.wait().section.unwrap().value, "8");
    h.0.section_to(1000.0);
    assert_eq!(h.wait().section.unwrap().value, "30");
    h.0.section_to(10.0);
    h.pull("section", -6.0);
    assert_eq!(h.wait().section.unwrap().value, "16");
    // the part knows nothing of it
    let s = h.wait();
    assert_eq!((s.volume, s.steps.len(), s.can_undo), (volume, steps, h.wait().can_undo));
    h.0.section("off", None);
    assert!(h.wait().section.is_none());
    h.0.section("on", None);
    assert_eq!(h.wait().section.unwrap().value, "16", "as it was last");
    h.0.load(Design::default(), Models::default());
    h.0.settle(WAIT);
    h.0.section("front", None);
    assert!(h.wait().section.is_none(), "nothing is there to be cut");
}

/// The plane goes through the middle of a hole that is near, where one sees how wide it is.
#[test]
fn the_cut_goes_through_the_middle_of_a_hole() {
    let h = Hand::new();
    let block = cuboid(vec3(60.0, 40.0, 30.0), 1).unwrap();
    let drill = cylinder(4.0, 60.0, Detail::NORMAL, 2).unwrap().moved(vec3(20.0, 17.3, -10.0)).unwrap();
    open_solid(&h, &combine::cut(&block, &drill, &Job::new()).unwrap().solid);
    h.wait();
    h.0.section("front", None);
    assert_eq!(h.wait().section.unwrap().value, "17.3");
    h.0.section_to(30.0);
    assert_eq!(h.wait().section.unwrap().value, "30");
    h.0.section_to(17.1);
    assert_eq!(h.wait().section.unwrap().value, "17.3");
    h.0.section_typed("17.1").unwrap();
    assert_eq!(h.wait().section.unwrap().value, "17.1", "what is typed is meant");
}

/// A model that is opened is seen as it is in the file, before it is repaired and its faces are found, and goes from sight when it is left.
#[test]
fn a_model_is_seen_while_it_is_opened() {
    use std::sync::{Arc, Mutex, OnceLock, Weak};
    type Seen = (usize, bool, [f64; 3], bool);
    if std::env::var_os("ALONE").is_some() { return }   // without threads there is nobody who could show it meanwhile
    let (me, seen): (Arc<OnceLock<Weak<Session>>>, Arc<Mutex<Vec<Seen>>>) = Default::default();
    let (m, l) = (me.clone(), seen.clone());
    let s = Arc::new(Session::new(move || {
        let Some(s) = m.get().and_then(Weak::upgrade) else { return };
        let x = s.shown();
        l.lock().unwrap().push((s.scene().1.layers.iter().filter(|l| l.body == 0).map(|l| l.picture.triangles.len()).sum(), x.looks && !x.settled, x.high, x.size.is_some()));
    }));
    me.set(Arc::downgrade(&s)).unwrap();
    // in inches, which has to be seen from the beginning
    let (mut c, t) = site_file();
    c.iter_mut().flatten().for_each(|x| *x /= 60.0);
    let many = t.len();
    s.open(c.clone(), t.clone(), Source::default(), OpenOptions::default());
    assert!(s.settle(WAIT));
    let x = s.shown();
    assert!(x.settled && x.looks && x.parts == 1 && s.scene().1.layers.iter().all(|l| l.body != 0), "the part has taken its place");
    let early: Vec<Seen> = seen.lock().unwrap().iter().filter(|s| s.0 > 0).copied().collect();
    assert!(!early.is_empty() && early.iter().all(|e| e.0 == many && e.1 && !e.3), "{early:?}");
    for k in 0..3 { assert!((early[0].2[k] - x.high[k]).abs() < 1e-3, "where it is, and as large: {:?} {:?}", early[0].2, x.high) }
    // left on the way
    let (big, tri) = { let n = 700u32; let (mut c, mut t) = (Vec::new(), Vec::new());
        for i in 0..=n { for j in 0..n { let (a, b) = (f64::from(i) / f64::from(n) * PI, f64::from(j) / f64::from(n) * 2.0 * PI); let r = 50.0 + (a * 20.0).sin() * (b * 24.0).sin(); c.push([(r * a.sin() * b.cos()) as f32, (r * a.sin() * b.sin()) as f32, (r * a.cos()) as f32]) } }
        for i in 0..n { for j in 0..n { let (p, q) = (i * n + j, i * n + (j + 1) % n); if i > 0 { t.push([p, q, q + n]) } if i + 1 < n { t.push([p, q + n, p + n]) } } }
        (c, t) };
    s.new_sheet(7, true);
    assert!(s.settle(WAIT));
    s.open(big, tri, Source::default(), OpenOptions::default());
    let end = std::time::Instant::now() + WAIT;
    while s.scene().1.layers.is_empty() { assert!(std::time::Instant::now() < end && !s.settle(Duration::ZERO)); std::thread::sleep(Duration::from_millis(1)) }
    assert!(s.shown().busy.is_some_and(|b| b.can_cancel && b.opens), "it says that it is at work, and can be left");
    s.cancel_open();
    assert!(s.scene().1.layers.is_empty(), "nothing is left of it");
    assert!(s.settle(WAIT) && s.shown().empty && s.scene().1.layers.is_empty());
}

/// A touch beside the part while a tool waits for one says again what it waits for. Who leaves the tool is not told that any more.
#[test]
fn what_a_tool_said_goes_with_it() {
    let h = Hand::new();
    h.0.arm(Kind::Box);
    h.wait();
    h.0.arm(Kind::Hole);
    let s = h.tap(300.0, 300.0, 0.0);
    assert!(s.message.is_some_and(|m| m.to_string().contains("hole goes into")));
    h.0.disarm();
    assert!(h.wait().message.is_none());
}
