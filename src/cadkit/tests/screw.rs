//! Screw threads on pins and in holes of real parts, chosen by touch: they keep the gap to a nut or screw, and what was made for
//! them follows.

use cadkit::design::{FaceRef, How, Source, What};
use cadkit::session::{Session, Shown, Touch};
use cadkit::shapes::Kind;
use cadkit::thread::{self, Spec};
use solidkit::make::{self, Detail};
use solidkit::open::OpenOptions;
use solidkit::rng::Rng;
use solidkit::{Job, Solid, Surface, Transform, Vec3, combine, vec3};
use std::time::Duration;

const EYE: Vec3 = Vec3 { x: 60.0, y: -200.0, z: 160.0 };
struct Hand(Session);
fn at(p: Vec3) -> Touch {
    let from = p + EYE;
    Touch { from, dir: p - from, mm: 0.1, far: EYE.length() }
}
impl Hand {
    fn new() -> Hand { Hand(Session::new(|| ())) }
    fn wait(&self) -> Shown {
        assert!(self.0.settle(Duration::from_secs(60)));
        for b in &self.0.state().bodies { let c = b.solid.check(&Job::new()).unwrap(); assert!(c.is_clean(), "{c:?}") }
        self.0.shown()
    }
    fn shape(&self, k: Kind, sizes: &[(&str, &str)]) -> Shown {
        self.0.arm(k);
        for (k, v) in sizes { self.0.set(k, v).unwrap(); }
        self.wait()
    }
    fn thread(&self, p: Vec3) -> Shown {
        assert!(self.0.arm_dress("thread"));
        self.0.tap(at(p));
        self.wait()
    }
    fn act(&self, a: &str) -> Shown { self.0.act(a); self.wait() }
    fn set(&self, k: &str, v: &str) -> Shown { self.0.set(k, v).unwrap(); self.wait() }
    fn body(&self, k: usize) -> Solid { self.0.state().bodies[k].solid.clone() }
}
fn left_out(s: &Shown) -> Vec<String> {
    s.steps.iter().filter(|s| s.left_out).map(|s| s.note.as_ref().unwrap().to_string()).collect()
}
fn value(s: &Shown, k: &str) -> Option<String> { s.values.iter().find(|v| v.key == k).map(|v| v.value.clone()) }
fn size(s: &Shown) -> &'static str { let p = s.pick.as_ref().unwrap(); p.options[p.now] }

/// The part with a thread and what is screwed onto or into it: nowhere closer than the gap, and not much farther away.
/// `at`: how far up on the pin or in the hole, 0 to 1
fn fits(plain: &Solid, done: &Solid, spec: &Spec, at: f64) -> f64 {
    let f = (0..plain.faces().len() as u32).find(|f| matches!(plain.faces()[*f as usize].surface, Surface::Cylinder { radius, .. } if (2.0 * radius - spec.d).abs() < 0.18 * spec.d) && thread::round(plain, *f).is_some_and(|r| (r.radius * 2.0 - spec.d).abs() < 0.05 || r.hole && spec.d < 40.0)).expect("round");
    let r = thread::round(plain, f).unwrap();
    let p = spec.profile(!r.hole);
    let k = (at * r.length() / spec.pitch).round() * spec.pitch;
    // two turns of the counterpart, in the phase of the thread
    let zero = (r.from / spec.pitch).ceil() * spec.pitch;
    let (from, to) = (zero + k - spec.pitch, zero + k + spec.pitch);
    let rod = p.solid(&p.free(from, to), 0, &Job::new()).unwrap();
    let other = if r.hole { rod } else {
        let tube = make::cylinder(0.75 * spec.d + 2.0, to - from - 0.2, Detail::NORMAL, 0).unwrap().moved(vec3(0.0, 0.0, from + 0.1)).unwrap();
        combine::cut(&tube, &rod, &Job::new()).unwrap().solid
    };
    let other = other.transformed(&Transform::from_frame(&r.frame)).unwrap();
    assert!(combine::common(&other, done, &Job::new()).unwrap().solid.is_empty(), "they run into each other");
    other.distance_to(done).unwrap().distance
}

#[test]
fn a_pin_gets_the_usual_size_and_a_nut_fits() {
    let h = Hand::new();
    h.shape(Kind::Cylinder, &[("diameter", "10"), ("height", "30")]);
    let plain = h.body(0);
    let s = h.thread(vec3(0.0, -5.0, 15.0));
    assert!(left_out(&s).is_empty() && s.kind.as_deref() == Some("thread"), "{:?} {:?}", s.steps, s.message);
    assert_eq!((size(&s), value(&s, "gap").as_deref(), value(&s, "diameter")), ("M10", Some("0.3"), None));
    assert_eq!(s.mates, ["nut", "cap"]);
    let spec = Spec { d: 10.0, pitch: 1.5, gap: 0.3 };
    for z in [0.2, 0.5, 0.8] { let g = fits(&plain, &h.body(0), &spec, z); assert!((g - 0.3).abs() < 0.02, "{g} at {z}") }
    // both ends begin with a slope
    let b = h.body(0);
    assert!((b.bounds().size().z - 30.0).abs() < 1e-6);
    let end: f64 = b.positions().iter().filter(|p| p.z > 30.0 - 1e-6).map(|p| p.x.hypot(p.y)).fold(0.0, f64::max);
    assert!(end < spec.profile(false).root, "{end}");
    assert!(s.filament[0].to_string() == "Prints well: with a 0.4 mm nozzle that is so from M8 on.", "{}", s.filament[0]);
    // the nut is a part of its own beside it, and follows the size
    let s = h.act("mate:nut");
    assert_eq!((s.parts, s.kind.as_deref(), size(&s)), (2, Some("nut"), "M10"));
    let nut = h.body(1);
    assert!(nut.bounds().min.x > b.bounds().max.x + 2.0 && (nut.bounds().size().z - 9.0).abs() < 1e-6);
    h.0.select_step(2);
    let s = h.act("pick:M12");
    assert_eq!((size(&s), left_out(&s).len()), ("M12", 0));
    // (the pin had to grow for that)
    assert!((h.body(0).bounds().size().x - 11.7).abs() < 0.05, "{:?}", h.body(0).bounds());
    assert!(h.body(1).bounds().size().y > 17.9 && h.body(1).bounds().size().y < 21.0);
    h.0.select_step(3);
    assert_eq!(size(&h.wait()), "M12");
    // a size of its own: from then on it stays as it is
    h.act("pick:M8");
    h.0.select_step(2);
    h.act("pick:M10");
    h.0.select_step(3);
    assert_eq!(size(&h.wait()), "M8");
    for _ in 0..20 { h.0.undo() }
    assert_eq!(h.wait().parts, 0);
}

#[test]
fn holes_through_and_blind_and_too_wide() {
    for (hole, deep, name) in [("6.8", "0", "M8"), ("8", "0", "M8"), ("8", "12", "M8"), ("20", "15", "M20"), ("5", "0", "M5")] {
        let h = Hand::new();
        h.shape(Kind::Box, &[("width", "50"), ("depth", "50"), ("height", "20")]);
        h.0.arm(Kind::Hole);
        h.0.tap(at(vec3(0.0, 0.0, 20.0)));
        h.set("diameter", hole);
        h.set("deep", deep);
        let plain = h.body(0);
        let r: f64 = hole.parse::<f64>().unwrap() / 2.0;
        // its far wall, seen from the front
        let s = h.thread(vec3(-0.5 * r, 0.866 * r, 19.0));
        assert!(left_out(&s).is_empty() && s.message.is_none(), "{hole} {deep}: {:?} {:?}", left_out(&s), s.message);
        assert_eq!((size(&s), s.mates.clone()), (name, vec!["bolt"]), "{hole} {deep}");
        let k = thread::named(name).unwrap();
        let spec = Spec { d: k.d, pitch: k.pitch, gap: Spec::usual_gap(k.d, k.pitch, 0.4) };
        let done = h.body(0);
        for z in [0.5, 0.7] { let g = fits(&plain, &done, &spec, z); assert!((g - spec.gap).abs() < 0.025, "{hole} {deep}: {g}") }
        assert!((done.bounds().size().z - 20.0).abs() < 1e-6 && done.volume() < plain.volume() * 1.05);
        // the bottom of a blind hole stays closed
        if deep != "0" { assert!(done.contains(vec3(0.0, 0.0, 1.0)) && !done.contains(vec3(0.0, 0.0, 19.0))) }
        let s = h.act("mate:bolt");
        assert_eq!((s.parts, s.kind.as_deref()), (2, Some("bolt")));
    }
}

#[test]
fn the_sheet_calls_a_thread_by_its_name() {
    let h = Hand::new();
    h.shape(Kind::Box, &[("width", "60"), ("depth", "40"), ("height", "8")]);
    for x in [-20.0, 0.0, 20.0] {
        h.0.arm(Kind::Hole);
        h.0.tap(at(vec3(x, 0.0, 8.0)));
        h.set("diameter", if x == 0.0 { "6" } else { "10" });
        if x != 0.0 { let s = h.thread(vec3(x - 2.5, 4.33, 7.0)); assert!(left_out(&s).is_empty() && size(&s) == "M10", "{:?}", s.message) }
        h.0.disarm();
    }
    // moved as a whole, the threads go along
    h.0.select_step(1);
    h.act("part");
    h.set("by_x", "15");
    h.0.open_sheet(cadkit::sheet::Paper::A4, "PLA", "2026-12-30");
    h.0.set_sheet("holes", "on").unwrap();
    h.wait();
    let words: Vec<String> = h.0.sheet_lines()["words"].as_array().unwrap().iter().map(|w| w["text"].as_str().unwrap().to_string()).collect();
    let round: Vec<&String> = words.iter().filter(|w| w.contains('Ø') || w.contains("M1")).collect();
    assert_eq!(round, ["Ø6", "2× M10"], "{words:?}");
}

#[test]
fn a_pin_on_a_plate_lying_and_slanted() {
    // on a plate: the thread runs out before the plate, and nothing of the plate is cut
    let h = Hand::new();
    h.shape(Kind::Box, &[("width", "60"), ("depth", "40"), ("height", "5")]);
    h.0.arm(Kind::Cylinder);
    h.0.tap(at(vec3(0.0, 0.0, 5.0)));
    h.set("diameter", "12");
    h.set("height", "25");
    let plain = h.body(0);
    let s = h.thread(vec3(0.0, -6.0, 20.0));
    assert!(left_out(&s).is_empty(), "{:?}", left_out(&s));
    let done = h.body(0);
    let spec = Spec { d: 12.0, pitch: 1.75, gap: 0.3 };
    for z in [0.3, 0.5, 0.75] { let g = fits(&plain, &done, &spec, z); assert!((g - 0.3).abs() < 0.02, "{g} at {z}") }
    let plate = combine::common(&done, &make::cuboid(vec3(80.0, 80.0, 5.0), 0).unwrap().moved(vec3(-40.0, -40.0, 0.0)).unwrap(), &Job::new()).unwrap().solid;
    assert!((plate.volume() - 60.0 * 40.0 * 5.0).abs() < 1e-3, "{}", plate.volume());
    // only the upper half, then the lower one
    let whole = done.volume();
    let s = h.set("length", "10");
    let half = h.body(0);
    assert!(left_out(&s).is_empty() && half.volume() > whole + 100.0);
    let thick = |s: &Solid, z: f64| s.section(vec3(0.0, 0.0, z), Vec3::Z).iter().map(|l| (0..l.points.len()).map(|k| { let (a, b) = (l.points[k], l.points[(k + 1) % l.points.len()]); (a.x * b.y - a.y * b.x) / 2.0 }).sum::<f64>()).sum::<f64>().abs();
    assert!((thick(&half, 10.0) - 36.0 * std::f64::consts::PI).abs() < 0.4 && thick(&half, 25.0) < 105.0, "{} {}", thick(&half, 10.0), thick(&half, 25.0));
    // too little for two turns
    let s = h.set("length", "2");
    assert_eq!(left_out(&s), ["Too short for this thread: it needs 3.5 mm at least."]);
    // the same lying on its side, and slanted in all directions
    for turn in [vec3(0.0, 90.0, 0.0), vec3(90.0, 0.0, 0.0), vec3(33.0, 21.0, 70.0)] {
        let pin = make::cylinder(5.0, 30.0, Detail::NORMAL, 1).unwrap();
        let t = Transform::turned(vec3(0.0, 0.0, 0.0), Vec3::X, turn.x).then(&Transform::turned(vec3(0.0, 0.0, 0.0), Vec3::Y, turn.y)).then(&Transform::moved(vec3(3.0, 7.0, 40.0)));
        let pin = pin.transformed(&t).unwrap();
        let f = pin.faces().iter().position(|f| matches!(f.surface, Surface::Cylinder { .. })).unwrap() as u32;
        let r = thread::round(&pin, f).unwrap();
        assert!(r.open == [true, true] && !r.hole && (r.wall - 10.0).abs() < 0.1, "{r:?}");
        let spec = Spec { d: 10.0, pitch: 1.5, gap: 0.3 };
        let (done, made) = r.cut(&pin, f, &spec, 0.0, false, 2, &Job::new()).unwrap();
        assert!(done.check(&Job::new()).unwrap().is_clean() && !made.stands);
        let g = fits(&pin, &done, &spec, 0.5);
        assert!((g - 0.3).abs() < 0.02, "{g}");
    }
}

#[test]
fn a_jar_and_its_lid() {
    let h = Hand::new();
    h.shape(Kind::Cylinder, &[("diameter", "60"), ("height", "50")]);
    h.0.arm_dress("hollow");
    h.0.tap(at(vec3(0.0, 0.0, 50.0)));
    h.set("wall", "3");
    let jar = h.body(0);
    let s = h.thread(vec3(0.0, -30.0, 45.0));
    assert!(left_out(&s).is_empty(), "{:?}", left_out(&s));
    // M60 would go through the wall: a finer one, and only at the top
    assert_eq!((size(&s), value(&s, "diameter").as_deref(), value(&s, "pitch").as_deref(), value(&s, "length").as_deref()), ("Own size", Some("60"), Some("3"), Some("10.5")));
    let done = h.body(0);
    let spec = Spec { d: 60.0, pitch: 3.0, gap: 0.3 };
    let g = fits(&jar, &done, &spec, 0.95);
    assert!((g - 0.3).abs() < 0.02, "{g}");
    // its wall is whole: as much air inside as before
    assert!(done.volume() < jar.volume() && done.volume() > 0.96 * jar.volume());
    let s = h.act("mate:cap");
    assert_eq!((s.parts, s.kind.as_deref(), value(&s, "deep").as_deref()), (2, Some("cap"), Some("9")));
    let cap = h.body(1).bounds();
    assert!(cap.min.z.abs() < 1e-6 && cap.size().x > 64.0 && cap.size().x < 72.0 && cap.size().z > 11.0, "{cap:?}");
    // turned over and put on: there is a turn at which it sits on the rim, free all around
    let cap = h.body(1);
    let b = cap.bounds();
    let c = b.center();
    let over = Transform::moved(vec3(-c.x, -c.y, 0.0)).then(&Transform::turned(Vec3::ZERO, Vec3::X, 180.0)).then(&Transform::moved(vec3(0.0, 0.0, 50.0 + 0.3 + b.size().z - 9.0)));
    let best = (0..60).map(|k| {
        let on = cap.transformed(&over.then(&Transform::turned(Vec3::ZERO, Vec3::Z, 6.0 * k as f64))).unwrap();
        if combine::common(&on, &done, &Job::new()).unwrap().solid.is_empty() { on.distance_to(&done).unwrap().distance } else { 0.0 }
    }).fold(0.0, f64::max);
    assert!(best > 0.2, "{best}");
    // by name it is refused, with the reason
    h.0.select_step(3);
    let s = h.act("pick:M60");
    assert_eq!(left_out(&s), ["The wall is too thin for this thread, it would be cut through. Take a finer one, or a thicker wall."]);
}

#[test]
fn what_can_not_have_a_thread_is_said() {
    let h = Hand::new();
    h.shape(Kind::Box, &[]);
    let s = h.thread(vec3(0.0, -10.0, 10.0));
    assert!(s.message.unwrap().to_string().starts_with("Threads go onto round pins"));
    h.0.disarm();
    // a gap that eats the thread: the most is offered and can be taken
    let h = Hand::new();
    h.shape(Kind::Cylinder, &[("diameter", "6"), ("height", "20")]);
    let s = h.thread(vec3(0.0, -3.0, 10.0));
    assert_eq!(size(&s), "M6");
    assert!(s.filament[0].to_string().starts_with("Just about printable"), "{}", s.filament[0]);
    let s = h.set("gap", "0.8");
    assert_eq!(left_out(&s).len(), 1);
    let s = h.act("fit");
    assert!(left_out(&s).is_empty() && value(&s, "gap").unwrap().parse::<f64>().unwrap() > 0.2, "{:?}", s.values);
    let s = h.act("pick:M3");
    assert!(s.filament[0].to_string().starts_with("Too fine"), "{}", s.filament[0]);
}

#[test]
fn a_hole_of_a_downloaded_model() {
    // a bracket as triangles only: its hole is found, and gets a thread
    let plate = make::cuboid(vec3(60.0, 40.0, 12.0), 0).unwrap();
    let drill = make::cylinder(5.0, 14.0, Detail::NORMAL, 0).unwrap().moved(vec3(20.0, 20.0, -1.0)).unwrap();
    let m = combine::cut(&plate, &drill, &Job::new()).unwrap().solid.slicer_mesh();
    let h = Hand::new();
    h.0.open(m.positions, m.triangles, Source::default(), OpenOptions::default());
    h.wait();
    let plain = h.body(0);
    let s = h.thread(vec3(17.5, 24.33, 11.0));
    assert!(left_out(&s).is_empty() && s.message.is_none(), "{:?} {:?}", left_out(&s), s.message);
    assert_eq!(size(&s), "M10");
    let g = fits(&plain, &h.body(0), &Spec { d: 10.0, pitch: 1.5, gap: 0.3 }, 0.5);
    assert!((g - 0.3).abs() < 0.03, "{g}");
    let d = h.0.design();
    assert!(d.steps.iter().any(|s| matches!(s.what, What::Thread { .. })) && !d.steps.iter().any(|s| matches!(&s.what, What::Shape { how: How::Adds, .. })));
    let _ = FaceRef::of(&plain, 0);
}

/// Pins and holes of all sizes in all directions: SCREWS=first-last.
#[test]
fn random_threads() {
    let (a, b) = std::env::var("SCREWS").ok().and_then(|s| s.split_once('-').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap()))).unwrap_or((1u64, 60));
    let (mut done, mut refused) = (0, 0);
    for seed in a..=b {
        let mut r = Rng::new(seed);
        let mut f = |l: f64, h: f64| l + (h - l) * r.unit();
        let hole = f(0.0, 1.0) < 0.5;
        let k = thread::all().nth(f(0.0, 39.0) as usize).unwrap();
        let named = f(0.0, 1.0) < 0.75;
        let (d, pitch) = if named { (k.d, k.pitch) } else { (f(8.0, 120.0), f(1.2, 6.0)) };
        let spec = Spec { d, pitch, gap: Spec::usual_gap(d, pitch, 0.4) * f(0.5, 1.2) };
        if !(spec.check().is_ok() && spec.gap < spec.most_gap()) { continue }
        let long = pitch * f(3.0, 14.0);
        let radius = if hole { d / 2.0 - f(0.0, 1.2) * spec.depth() } else { d / 2.0 * f(0.96, 1.1) };
        let (blind, side) = (f(0.0, 1.0) < 0.4, 2.0 * d + 10.0);
        let block = |h: f64| make::cuboid(vec3(side, side, h), 1).unwrap().moved(vec3(-side / 2.0, -side / 2.0, 0.0)).unwrap();
        let round = make::cylinder(radius, long + if blind || !hole { 0.0 } else { 2.0 }, Detail::NORMAL, 2).unwrap();
        // a block with a hole, or a pin that stands on a plate or on nothing
        let part = if hole { let h = long + if blind { 5.0 } else { 0.0 }; combine::cut(&block(h), &round.moved(vec3(0.0, 0.0, if blind { h - long } else { -1.0 })).unwrap(), &Job::new()).unwrap().solid }
            else if blind { combine::join(&block(4.0), &round.moved(vec3(0.0, 0.0, 4.0)).unwrap(), &Job::new()).unwrap().solid } else { round };
        let t = Transform::turned(Vec3::ZERO, vec3(f(-1.0, 1.0), f(-1.0, 1.0), f(-1.0, 1.0)), f(0.0, 360.0)).then(&Transform::moved(vec3(f(-50.0, 50.0), f(-50.0, 50.0), f(0.0, 50.0))));
        let t = if f(0.0, 1.0) < 0.3 { Transform::moved(vec3(1.0, 2.0, 3.0)) } else { t };
        let mut part = part.transformed(&t).unwrap();
        if f(0.0, 1.0) < 0.3 { let m = part.slicer_mesh(); part = solidkit::open::triangles(&m.positions, &m.triangles, &OpenOptions::default(), &Job::new()).unwrap().solid }
        let Some(face) = (0..part.faces().len() as u32).find(|f| thread::round(&part, *f).is_some_and(|r| r.hole == hole && (r.radius - radius).abs() < 0.05)) else { panic!("{seed}: no round face of {radius}") };
        let seen = thread::round(&part, face).unwrap();
        assert_eq!(seen.open.iter().filter(|o| !**o).count(), usize::from(blind), "{seed}: {seen:?}");
        let length = if f(0.0, 1.0) < 0.5 { 0.0 } else { long * f(0.4, 0.95) };
        let what = format!("{seed}: {} {d:.2} x {pitch:.2}, r {radius:.2}, {length:.1} of {long:.1}, blind {blind}", if hole { "hole" } else { "pin" });
        match seen.cut(&part, face, &spec, length, f(0.0, 1.0) < 0.5, 3, &Job::new()) {
            Ok((out, made)) => {
                { let c = out.check(&Job::new()).unwrap(); assert!(c.is_clean(), "{what}: {c:?}"); }
                assert!((made.length - if length > 0.0 { length } else { long }).abs() < 0.05, "{what}: {made:?}");
                // seen from outside nothing else has changed, and there is a thread of the right depth
                let (u, v) = (part.bounds(), out.bounds());
                let far = 2.0 * spec.depth() + 0.12 * d;
                assert!((u.min - v.min).length() < far && (u.max - v.max).length() < far, "{what}: {u:?} {v:?}");
                let p = spec.profile(hole);
                let ring = out.faces().iter().filter(|f| f.name.step == 3).filter_map(|f| match f.surface { Surface::Cylinder { radius, .. } => Some(radius), _ => None }).collect::<Vec<_>>();
                assert!(ring.iter().any(|r| (r - p.root).abs() < 1e-6) && ring.iter().any(|r| (r - p.crest).abs() < 1e-6), "{what}: {ring:?} {p:?}");
                done += 1;
            }
            Err(t) => { let t = t.to_string(); assert!(t.starts_with("Too short") || t.starts_with("This pin is too thin") || t.starts_with("This hole is too wide"), "{what}: {t}"); refused += 1 }
        }
    }
    println!("{done} cut, {refused} refused");
    assert!(done > 2 * refused, "{done} {refused}");
}
