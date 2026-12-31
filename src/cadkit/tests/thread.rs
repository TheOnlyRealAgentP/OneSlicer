//! Threads: right in every size, with the promised gap on all sides, and they can be screwed together.

use cadkit::thread::{self, Spec};
use solidkit::{Job, Solid, Transform, Vec3, vec3};
use std::f64::consts::PI;

fn clean(s: &Solid, what: &str) {
    let c = s.check(&Job::new()).unwrap();
    assert!(c.is_clean(), "{what}: {c:?}");
}
fn spec(d: f64, pitch: f64) -> Spec {
    Spec { d, pitch, gap: Spec::usual_gap(d, pitch, 0.4) }
}
/// Sizes from the smallest to the largest, and some for lids: every third one, with SIZES=all all of them.
fn sizes() -> Vec<(f64, f64)> {
    let step = if std::env::var("SIZES").is_ok() { 1 } else { 3 };
    thread::all().step_by(step).map(|k| (k.d, k.pitch)).chain([(30.0, 2.0), (60.0, 3.0), (90.0, 4.0), (120.0, 6.0)]).collect()
}

#[test]
fn a_rod_has_the_volume_of_its_profile() {
    for (d, pitch) in sizes() {
        let s = spec(d, pitch);
        for nut in [false, true] {
            let p = s.profile(nut);
            let l = 5.0 * pitch;
            let rod = p.solid(&p.free(0.0, l), 1, &Job::new()).unwrap();
            clean(&rod, &format!("{d} x {pitch}"));
            // the middle of r squared over one pitch, by many places
            let n = 20_000;
            let depth = p.crest - p.root;
            let tan = if thread::known(d, pitch).is_some() { (PI / 6.0).tan() } else { 1.0 };
            let top = (pitch - 2.0 * depth * tan) - (pitch - 2.0 * depth * tan - flat(&s, nut)).max(0.0);
            let area: f64 = (0..n).map(|k| {
                let z = ((k as f64 + 0.5) / n as f64 - 0.5) * pitch;
                let r = (p.crest - (z.abs() - top / 2.0).max(0.0) / tan).max(p.root);
                PI * r * r
            }).sum::<f64>() / n as f64;
            // (36 corners and more instead of a circle: up to 0.51 % less, and a little on the flanks)
            assert!((-0.006..0.0003).contains(&(rod.volume() / (area * l) - 1.0)), "{d} x {pitch} nut {nut}: {} instead of {}", rod.volume(), area * l);
        }
    }
}
/// The width of the crest, as the profile has it: seen on a rod of one turn.
fn flat(s: &Spec, nut: bool) -> f64 {
    let p = s.profile(nut);
    let rod = p.solid(&p.free(0.0, 2.0 * s.pitch), 1, &Job::new()).unwrap();
    // the crest at angle 0: its corners at one height after the other
    let z: Vec<f64> = rod.positions().iter().filter(|q| q.y.abs() < 1e-9 && (q.x - p.crest).abs() < 1e-9).map(|q| q.z).filter(|z| *z > 0.3 * s.pitch && *z < 1.7 * s.pitch).collect();
    z.iter().copied().fold(f64::MIN, f64::max) - z.iter().copied().fold(f64::MAX, f64::min)
}

#[test]
fn screw_and_nut_keep_the_gap_wherever_they_are() {
    for (d, pitch) in sizes() {
        let s = spec(d, pitch);
        let (a, b) = (s.profile(false), s.profile(true));
        let rod = a.solid(&a.free(-3.0 * pitch, 6.0 * pitch), 1, &Job::new()).unwrap();
        // the space in the nut, and a block around it
        let hole = b.solid(&b.free(-pitch, 4.0 * pitch), 2, &Job::new()).unwrap();
        let block = solidkit::make::cylinder(0.7 * d + pitch, 3.0 * pitch, solidkit::make::Detail::NORMAL, 3).unwrap();
        let nut = solidkit::combine::cut(&block, &hole, &Job::new()).unwrap().solid;
        clean(&nut, &format!("{d} x {pitch}"));
        for turn in [0.0, 0.13, 0.5, 0.81] {
            let t = Transform::turned(vec3(0.0, 0.0, 0.0), Vec3::Z, 360.0 * turn).then(&Transform::moved(vec3(0.0, 0.0, pitch * turn)));
            let gap = rod.transformed(&t).unwrap().distance_to(&nut).unwrap();
            assert!((gap.distance - s.gap).abs() < 0.012 + 0.02 * s.gap, "{d} x {pitch}, turned by {turn}: {} instead of {}", gap.distance, s.gap);
        }
        // turned without going up it does not fit: the thread does hold
        let t = Transform::moved(vec3(0.0, 0.0, 0.5 * pitch));
        assert!(!solidkit::combine::common(&rod.transformed(&t).unwrap(), &nut, &Job::new()).unwrap().solid.is_empty(), "{d} x {pitch} does not hold");
        assert!(s.hold() > 0.36 * s.depth());
    }
}

#[test]
fn bolts_nuts_and_caps() {
    for (d, pitch) in sizes() {
        let s = spec(d, pitch);
        let bolt = thread::bolt(&s, 2.0 * d, 1, &Job::new()).unwrap();
        let nut = thread::nut(&s, thread::nut_height(d), 2, &Job::new()).unwrap();
        let cap = thread::cap(&s, 0.8 * d.min(30.0), 2.4, 3, &Job::new()).unwrap();
        for (what, b) in [("bolt", &bolt), ("nut", &nut), ("cap", &cap)] { clean(b, &format!("{what} {d} x {pitch}")); assert!(b.bounds().min.z.abs() < 1e-6, "{what}"); }
        assert!((bolt.bounds().max.z - 2.0 * d - thread::head_height(d)).abs() < 1e-6);
        // on the bolt, screwed up to under the head and at its tip: the nut is free all around
        let h = thread::head_height(d);
        for k in [1.0, 2.0] {
            // the thread of the bolt is at angle 0 where z is a whole number of pitches; so is that of the nut
            let up = ((h + d * k * 0.6) / pitch).round() * pitch;
            let gap = nut.moved(vec3(0.0, 0.0, up)).unwrap().distance_to(&bolt).unwrap();
            assert!(gap.distance > 0.8 * s.gap - 0.012, "{d} x {pitch}: {}", gap.distance);
        }
    }
}

#[test]
fn what_a_diameter_means() {
    for (d, hole, inches, name) in [(10.0, false, false, "M10"), (10.2, false, false, "M10"), (8.0, true, false, "M8"), (6.8, true, false, "M8"), (8.5, true, false, "M10"), (6.35, false, false, "1/4-20"), (12.0, false, true, "M12"), (13.0, false, true, "1/2-13"), (200.0, false, false, "M64")] {
        assert_eq!(thread::meant(d, hole, inches).name, name, "{d}");
    }
    assert_eq!(Spec::usual_gap(10.0, 1.5, 0.4), 0.3);
    for k in thread::all() { let g = Spec::usual_gap(k.d, k.pitch, 0.4); assert!((0.05..=0.3).contains(&g), "{} {g}", k.name) }
}

/// Sizes nobody sells: MATES=first-last.
#[test]
fn any_size_makes_a_screw_a_nut_and_a_cap() {
    let (a, b) = std::env::var("MATES").ok().and_then(|s| s.split_once('-').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap()))).unwrap_or((1u64, 40));
    for seed in a..=b {
        let mut r = solidkit::rng::Rng::new(seed);
        let (d, pitch) = (r.range(4.0, 150.0), r.range(0.8, 7.0));
        let s = Spec { d, pitch, gap: Spec::usual_gap(d, pitch, 0.4) * r.range(0.3, 1.2) };
        if s.check().is_err() || s.gap > s.most_gap() { continue }
        let h = pitch * r.range(1.0, 12.0);
        for (what, made) in [("bolt", thread::bolt(&s, h, 1, &Job::new())), ("nut", thread::nut(&s, h, 1, &Job::new())), ("cap", thread::cap(&s, h, r.range(0.8, 6.0), 1, &Job::new()))] {
            clean(&made.unwrap(), &format!("{seed}: {what} {d} x {pitch}, {h}"));
        }
    }
}
