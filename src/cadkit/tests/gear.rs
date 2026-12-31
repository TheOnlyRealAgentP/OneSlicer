//! Gears: the right size, sound at any number of teeth, and two of them turn without running into each other.

use cadkit::gear::Gear;
use solidkit::make::{self, Detail, Extrude};
use solidkit::{Job, Solid, Transform, Vec3, combine, vec3};

fn solid(g: &Gear, h: f64) -> Solid {
    make::extrude(&g.outline(4.0), &Extrude::straight(h), Detail::NORMAL, 1, &Job::new()).unwrap()
}

#[test]
fn every_gear_is_sound_and_as_large_as_it_says() {
    for teeth in (8..60).chain([80, 127, 200]) {
        for module in [0.8, 2.0, 5.0] {
            let g = Gear { module, teeth, gap: 0.2 };
            let s = solid(&g, 5.0);
            assert!(s.check(&Job::new()).unwrap().is_clean(), "{g:?}");
            let r = s.positions().iter().map(|p| p.x.hypot(p.y)).fold(0.0, f64::max);
            assert!((2.0 * r - module * (teeth as f64 + 2.0)).abs() < 1e-6, "{g:?} {r}");
            // half of the ring between root and tip is tooth, more or less
            let ring = std::f64::consts::PI * (g.outside().powi(2) - g.root().powi(2)) / 4.0 * 5.0;
            let core = std::f64::consts::PI * (g.root().powi(2) - 16.0) / 4.0 * 5.0;
            let part = (s.volume() - core) / ring;
            assert!((0.36..0.6).contains(&part), "{g:?} {part}");
        }
    }
}

#[test]
fn two_gears_run_together() {
    for (a, b, module, gap) in [(12, 12, 2.0, 0.2), (12, 40, 2.0, 0.3), (20, 20, 1.5, 0.2), (17, 31, 3.0, 0.4), (24, 60, 1.0, 0.15), (13, 200, 1.0, 0.2)] {
        let (g, h) = (Gear { module, teeth: a, gap }, Gear { module, teeth: b, gap });
        let (s, t) = (solid(&g, 4.0), solid(&h, 4.0));
        let far = (g.pitch() + h.pitch()) / 2.0;
        // a tooth of the first in a space of the second
        let turn = if b % 2 == 0 { 180.0 / b as f64 } else { 0.0 };
        let mut closest = f64::MAX;
        for k in 0..12 {
            let w = 360.0 / a as f64 * k as f64 / 12.0;
            let one = s.transformed(&Transform::turned(Vec3::ZERO, Vec3::Z, w)).unwrap();
            let two = t.transformed(&Transform::turned(Vec3::ZERO, Vec3::Z, turn - w * a as f64 / b as f64).then(&Transform::moved(vec3(far, 0.0, 0.0)))).unwrap();
            let over = combine::common(&one, &two, &Job::new()).unwrap().solid;
            assert!(over.is_empty() || over.volume() < 1e-3, "{a} and {b}, module {module}, step {k}: {} mm3 inside of each other", over.volume());
            closest = closest.min(one.distance_to(&two).map_or(0.0, |d| d.distance));
        }
        assert!(closest > 0.15 * gap && closest < 0.75 * gap, "{a} and {b}: {closest} with a gap of {gap}");
    }
}
