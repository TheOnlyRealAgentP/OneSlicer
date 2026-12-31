//! Pulling faces, resizing, moving and removing features.

use solidkit::combine::{cut, cut_all, join};
use solidkit::edit::{FeatureKind, feature, features, flatten_bottom, move_faces, pull, remove, resize_round};
use solidkit::make::{Detail, Hole, ball, cuboid, cylinder, hole, wedge};
use solidkit::rng::Rng;
use solidkit::{ErrorKind, FaceId, FaceName, Job, Solid, Surface, Transform, Vec3, vec3};
use std::f64::consts::PI;

const D: Detail = Detail::NORMAL;

fn at(s: &Solid, step: u32, role: u32) -> FaceId {
    s.find_face(FaceName { step, role, piece: 0 }, Vec3::ZERO).unwrap_or_else(|| panic!("no face {step}/{role}"))
}
fn crooked(s: &Solid) -> Solid {
    s.transformed(
        &Transform::turned(vec3(1.0, 2.0, 3.0), vec3(1.0, -2.0, 0.7), 37.0).then(&Transform::moved(vec3(11.0, -7.0, 3.0))),
    )
    .unwrap()
}
fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} instead of {b}");
}
fn clean(s: &Solid) {
    let c = s.check(&Job::new()).unwrap();
    assert!(c.is_clean(), "{c:?}");
}
fn moved(s: Solid, x: f64, y: f64, z: f64) -> Solid {
    s.moved(vec3(x, y, z)).unwrap()
}
fn plate() -> Solid {
    let j = Job::new();
    let s = cuboid(vec3(40.0, 20.0, 6.0), 1).unwrap();
    let h = Hole { radius: 2.0, depth: 4.0, tip_angle: 0.0, countersink: None, counterbore: None };
    let sink = Hole { depth: 20.0, countersink: Some((4.0, 90.0)), ..h };
    cut_all(
        &s,
        &[
            moved(cylinder(3.0, 6.0, D, 2).unwrap(), 8.0, 10.0, 0.0),
            moved(hole(&h, 1.0, D, 3, &j).unwrap(), 20.0, 10.0, 6.0),
            moved(hole(&sink, 1.0, D, 4, &j).unwrap(), 32.0, 10.0, 6.0),
        ],
        &j,
    )
    .unwrap()
    .solid
}

#[test]
fn pulling_a_box() {
    let j = Job::new();
    for turn in [false, true] {
        let b = cuboid(vec3(4.0, 5.0, 6.0), 1).unwrap();
        let b = if turn { crooked(&b) } else { b };
        for (role, area, long) in [(1, 20.0, 6.0), (0, 20.0, 6.0), (3, 30.0, 4.0), (4, 24.0, 5.0)] {
            for d in [2.0, -1.5, 0.001, 40.0] {
                let s = pull(&b, at(&b, 1, role), d, 7, &j).unwrap();
                near(s.volume(), 120.0 + area * d, 1e-4);
                assert_eq!((s.positions().len(), s.faces().len()), (8, 6));
                assert!(s.faces().iter().all(|f| f.name.step == 1));
            }
            assert_eq!(pull(&b, at(&b, 1, role), -long, 7, &j).unwrap_err().kind, ErrorKind::DoesNotFit);
        }
    }
}

#[test]
fn walls_follow_a_pulled_face() {
    let j = Job::new();
    // The hole goes on through the thicker plate.
    let p = plate();
    for s in [p.clone(), crooked(&p)] {
        for d in [3.0, -1.0] {
            let t = pull(&s, at(&s, 1, 0), d, 7, &j).unwrap();
            clean(&t);
            assert_eq!(t.faces().len(), s.faces().len());
            near(t.volume() - s.volume(), (800.0 - PI * 13.0) * d, 0.2 * d.abs());
        }
        // Deeper than the blind hole's floor: it becomes a through hole or vanishes, but the part stays sound.
        let t = pull(&s, at(&s, 1, 0), -3.0, 7, &j).unwrap();
        clean(&t);
        assert!(t.volume() < s.volume() - 2000.0);
    }
    // A slope is extended.
    let w = wedge(vec3(10.0, 4.0, 5.0), 5.0, 1).unwrap();
    let t = pull(&w, at(&w, 1, 1), 2.0, 7, &j).unwrap();
    near(t.volume(), (10.0 + 3.0) * 0.5 * 7.0 * 4.0, 1e-9);
    // Up to the tip and over it.
    let t = pull(&w, at(&w, 1, 1), 6.0, 7, &j).unwrap();
    clean(&t);
    // A pin on a plate: its top goes up, or down into the plate.
    let q = join(&cuboid(vec3(20.0, 20.0, 5.0), 1).unwrap(), &moved(cylinder(3.0, 9.0, D, 2).unwrap(), 10.0, 10.0, 0.0), &j)
        .unwrap()
        .solid;
    let up = pull(&q, at(&q, 2, 1), 5.0, 7, &j).unwrap();
    near(up.volume() - q.volume(), PI * 45.0, 0.6);
    let down = pull(&q, at(&q, 2, 1), -6.0, 7, &j).unwrap();
    clean(&down);
    near(down.volume(), 2000.0 - PI * 18.0, 0.6);
    // Into another part of the same body.
    let u =
        cut(&cuboid(vec3(30.0, 10.0, 10.0), 1).unwrap(), &moved(cuboid(vec3(10.0, 20.0, 8.0), 2).unwrap(), 10.0, -5.0, 2.0), &j)
            .unwrap()
            .solid;
    let shut = pull(&u, at(&u, 2, 5), 10.0, 7, &j).unwrap();
    near(shut.volume(), 3000.0, 1e-3);
    assert_eq!(shut.faces().len(), 6);
    let past = pull(&u, at(&u, 2, 5), 15.0, 7, &j).unwrap();
    near(past.volume(), 3000.0, 1e-3);
}

#[test]
fn holes_are_found_and_resized() {
    let j = Job::new();
    for (turn, s) in [plate(), crooked(&plate())].into_iter().enumerate() {
        let f = features(&s);
        assert_eq!(f.len(), 3, "{f:?}");
        let get = |k: FeatureKind, r: f64, w: Option<f64>| {
            f.iter()
                .find(|f| f.kind == k && f.radius == Some(r) && f.wide_radius.is_some() == w.is_some())
                .unwrap_or_else(|| panic!("{k:?} {r} in {f:?}"))
        };
        let through = get(FeatureKind::ThroughHole, 3.0, None);
        near(through.depth, 6.0, 1e-9);
        let blind = get(FeatureKind::BlindHole, 2.0, None);
        near(blind.depth, 4.0, 1e-9);
        assert_eq!(blind.faces.len(), 2);
        let sink = get(FeatureKind::ThroughHole, 2.0, Some(4.0));
        near(sink.wide_radius.unwrap(), 4.0, 1e-6);
        if turn == 0 {
            assert!(
                blind.axis.unwrap().1.distance(-Vec3::Z) < 1e-9
                    && through.axis.unwrap().0.distance(vec3(8.0, 10.0, through.axis.unwrap().0.z)) < 1e-9
            );
        }
        for (r, detail) in [(4.0, D), (1.0, D), (3.01, D), (3.0001, Detail::FINE), (6.0, Detail::FINE)] {
            let t = resize_round(&s, at(&s, 2, 2), r, detail, &j).unwrap();
            clean(&t);
            assert_eq!(t.faces().len(), s.faces().len());
            near(s.volume() - t.volume(), PI * 6.0 * (r * r - 9.0), 0.02 * PI * 6.0 * (r * r + 9.0));
            let w = &t.faces()[at(&t, 2, 2) as usize].surface;
            assert!(matches!(w, solidkit::Surface::Cylinder { radius, .. } if *radius == r), "{w:?}");
        }
        // Blind, and with a cone above it.
        for step in [3, 4] {
            for r in [1.5, 2.5, 3.5] {
                let t = resize_round(&s, at(&s, step, 0), r, D, &j).unwrap();
                clean(&t);
                assert_eq!(t.faces().len(), s.faces().len());
            }
        }
        // So large that it breaks through the side of the plate and into its neighbor.
        let t = resize_round(&s, at(&s, 2, 2), 11.0, D, &j).unwrap();
        clean(&t);
    }
}

#[test]
fn features_go_away_without_a_trace() {
    let j = Job::new();
    for s in [plate(), crooked(&plate())] {
        let mut t = s.clone();
        for (step, role) in [(2, 2), (3, 0), (4, 2)] {
            let f = feature(&t, at(&t, step, role));
            t = remove(&t, &f, &j).unwrap();
            clean(&t);
        }
        near(t.volume(), 4800.0, 1e-3);
        assert_eq!((t.faces().len(), t.positions().len()), (6, 8));
    }
    // Pins, pockets, slots across an edge, a bevel, a notch in a corner.
    let b = cuboid(vec3(20.0, 20.0, 10.0), 1).unwrap();
    let slope = {
        let w = wedge(vec3(2.0, 30.0, 2.0), 0.0, 2).unwrap().transformed(&Transform::turned(Vec3::ZERO, Vec3::Y, 180.0)).unwrap();
        moved(w, 20.0, -5.0, 10.0)
    };
    let pin = join(&b, &moved(cylinder(3.0, 5.0, D, 2).unwrap(), 10.0, 10.0, 8.0), &j).unwrap().solid;
    for (name, s) in [
        ("pin", pin),
        ("pocket", cut(&b, &moved(cuboid(vec3(5.0, 6.0, 7.0), 2).unwrap(), 4.0, 4.0, 5.0), &j).unwrap().solid),
        ("slot", cut(&b, &moved(cuboid(vec3(5.0, 40.0, 7.0), 2).unwrap(), 4.0, -4.0, 5.0), &j).unwrap().solid),
        ("notch", cut(&b, &moved(cuboid(vec3(5.0, 5.0, 5.0), 2).unwrap(), 17.0, 17.0, 7.0), &j).unwrap().solid),
        ("bevel", cut(&b, &slope, &j).unwrap().solid),
    ] {
        for s in [s.clone(), crooked(&s)] {
            let new: Vec<FaceId> = (0..s.faces().len() as u32).filter(|&f| s.faces()[f as usize].name.step == 2).collect();
            let t = remove(&s, &new, &j).unwrap_or_else(|e| panic!("{name}: {e}"));
            clean(&t);
            near(t.volume(), 4000.0, 1e-3);
            assert_eq!((t.faces().len(), t.positions().len()), (6, 8), "{name}");
        }
    }
    // A hole into the side of a cylinder: the round face closes again.
    let c = cylinder(10.0, 30.0, D, 1).unwrap();
    let q = cylinder(3.0, 30.0, D, 2).unwrap().transformed(&Transform::turned(Vec3::ZERO, Vec3::X, 90.0)).unwrap();
    let s = cut(&c, &moved(q, 0.0, 0.0, 15.0), &j).unwrap().solid;
    let f = feature(&s, at(&s, 2, 2));
    assert_eq!(f.len(), 2, "{f:?}");
    let t = remove(&s, &f, &j).unwrap();
    clean(&t);
    near(t.volume(), c.volume(), 2.0);
    assert_eq!(t.faces().len(), 3);
    assert!(remove(&b, &[0, 1, 2, 3, 4, 5], &j).is_err() && remove(&b, &[77], &j).is_err());
}

#[test]
fn holes_and_pins_move() {
    let j = Job::new();
    for turn in [false, true] {
        let s = if turn { crooked(&plate()) } else { plate() };
        let x = if turn {
            crooked(&cuboid(Vec3::splat(1.0), 0).unwrap()).patches()[3].surface.normal_at(Vec3::ZERO).unwrap()
        } else {
            Vec3::X
        };
        for (step, role) in [(2, 2), (3, 0), (4, 0)] {
            let f = feature(&s, at(&s, step, role));
            let t = move_faces(&s, &f, &Transform::moved(x * 1.3), &j).unwrap();
            clean(&t);
            near(t.volume(), s.volume(), 1e-3);
            assert_eq!(t.faces().len(), s.faces().len());
            let g = &t.faces()[at(&t, step, role) as usize];
            assert!((g.center - s.faces()[at(&s, step, role) as usize].center).distance(x * 1.3) < 1e-6);
        }
    }
}

#[test]
fn a_ball_gets_a_flat_foot() {
    let j = Job::new();
    let b = ball(10.0, D, 1).unwrap();
    let s = flatten_bottom(&b, 0.5, 9, &j).unwrap().solid;
    near(s.bounds().min.z, b.bounds().min.z + 0.5, 1e-9);
    assert_eq!(s.faces().len(), 2);
}

/// Any flat face of any part, any distance: the result is sound, and pulling back gives the volume again.
#[test]
fn random_pulls() {
    let j = Job::new();
    let mut back = 0;
    for seed in 0..600 {
        let mut r = Rng::new(seed);
        let mut s = cuboid(vec3(20.0, 16.0, 10.0), 1).unwrap();
        for k in 0..4 {
            let p = vec3(r.below(20) as f64, r.below(16) as f64, r.below(10) as f64);
            let tool = if r.chance(0.5) {
                cylinder(1.0 + r.below(4) as f64, 4.0 + r.below(9) as f64, D, k + 2)
            } else {
                cuboid(vec3(2.0 + r.below(8) as f64, 3.0, 4.0), k + 2)
            };
            let tool = tool.unwrap().moved(p).unwrap();
            s = if r.chance(0.6) { cut(&s, &tool, &j) } else { join(&s, &tool, &j) }.unwrap().solid;
        }
        if seed % 3 == 0 {
            s = crooked(&s);
        }
        let flat: Vec<u32> = (0..s.faces().len() as u32)
            .filter(|&f| matches!(s.faces()[f as usize].surface, solidkit::Surface::Plane { .. }))
            .collect();
        let f = flat[r.below(flat.len() as u32) as usize];
        let d = [0.5, 1.0, 3.0, -0.5, -1.0, -3.0][r.below(6) as usize];
        let t = match pull(&s, f, d, 9, &j) {
            Ok(t) => t,
            Err(e) => {
                assert_eq!(e.kind, ErrorKind::DoesNotFit, "seed {seed}: {e}");
                continue;
            }
        };
        let c = t.check(&j).unwrap();
        assert!(c.is_clean(), "seed {seed}: {c:?}");
        let change = t.volume() - s.volume();
        assert!(change * d > -1e-6, "seed {seed}: {change} for {d}");
        // Where nothing was run into, the change is area times distance.
        back += ((change / (s.faces()[f as usize].area * d) - 1.0).abs() < 1e-6) as usize;
    }
    assert!(back > 250, "{back}");
}

/// Found by the design tool: the top of a plate, with a boss, holes and a box on it, moved far past the edge. The outline of
/// that face does not close without its walls, so there is nothing that could be moved.
#[test]
fn faces_that_are_no_feature_do_not_move() {
    let j = Job::new();
    let plate = cuboid(vec3(80.0, 50.0, 8.0), 1).unwrap();
    let part = join(&plate, &moved(cylinder(9.0, 14.0, D, 2).unwrap(), 40.0, 25.0, 0.0), &j).unwrap().solid;
    let drill = |x, y| moved(cylinder(2.5, 10.0, D, 3).unwrap(), x, y, -1.0);
    let part = cut_all(&part, &[drill(10.0, 10.0), drill(70.0, 10.0), drill(10.0, 40.0), drill(70.0, 40.0)], &j).unwrap().solid;
    let part = join(&part, &moved(cuboid(Vec3::splat(20.0), 4).unwrap(), 13.41, 41.40, 8.0), &j).unwrap().solid;
    for f in 0..part.faces().len() as u32 {
        for faces in [vec![f], feature(&part, f)] {
            for by in
                [vec3(-64.0, 16.0, 0.0), vec3(1e-6, 0.0, 0.0), vec3(3.0, 1.0, 0.0), vec3(0.0, 0.0, -500.0), vec3(1e4, 0.0, 0.0)]
            {
                match move_faces(&part, &faces, &Transform::moved(by), &j) {
                    Ok(s) => clean(&s),
                    Err(e) => assert!(
                        matches!(e.kind, ErrorKind::NotPossible | ErrorKind::DoesNotFit) && !e.place.faces.is_empty(),
                        "{e}"
                    ),
                }
            }
        }
    }
    let top = at(&part, 1, 1);
    assert_eq!(
        move_faces(&part, &[top], &Transform::moved(vec3(-64.0, 16.0, 0.0)), &j).unwrap_err().kind,
        ErrorKind::NotPossible
    );
    // The boss beside the plate, inside of it, and at a place where it fits.
    let boss = feature(&part, at(&part, 2, 2));
    let go =
        |x, y, z| move_faces(&part, &boss, &Transform::moved(vec3(x, y, z)), &j).map_err(|e| (e.kind, e.place.point.is_some()));
    assert_eq!(go(100.0, 0.0, 0.0).unwrap_err(), (ErrorKind::DoesNotFit, true));
    assert_eq!(go(0.0, 0.0, -7.0).unwrap_err(), (ErrorKind::DoesNotFit, true));
    near(go(25.0, 0.0, 0.0).unwrap().volume(), part.volume(), 1e-3);
    let hole = feature(&part, at(&part, 3, 2));
    assert_eq!(move_faces(&part, &hole, &Transform::moved(vec3(0.0, 200.0, 0.0)), &j).unwrap_err().kind, ErrorKind::DoesNotFit);
}

#[test]
fn holes_stay_open_and_pins_stay_on() {
    let j = Job::new();
    for turn in [false, true] {
        let b = cuboid(vec3(30.0, 20.0, 12.0), 1).unwrap();
        let b = join(&b, &moved(cuboid(vec3(10.0, 20.0, 4.0), 4).unwrap(), 20.0, 0.0, 12.0), &j).unwrap().solid;
        let h = Hole { radius: 2.0, depth: 4.0, tip_angle: 0.0, countersink: None, counterbore: None };
        let s = cut(&b, &moved(hole(&h, 1.0, D, 2, &j).unwrap(), 8.0, 10.0, 12.0), &j).unwrap().solid;
        let s = join(&s, &moved(cylinder(1.5, 5.0, D, 3).unwrap(), 15.0, 10.0, 11.0), &j).unwrap().solid;
        let t = if turn { Transform::turned(Vec3::ZERO, vec3(1.0, 2.0, 3.0), 50.0) } else { Transform::IDENTITY };
        let s = s.transformed(&t).unwrap();
        let go =
            |step, role, by: Vec3| move_faces(&s, &feature(&s, at(&s, step, role)), &Transform::moved(t.vector(by)), &j).unwrap();
        let area = |r: f64| {
            let c = cylinder(r, 1.0, D, 0).unwrap();
            c.volume()
        };
        for d in [0.00002, 0.5, 3.0, -3.0] {
            // Deeper or shallower; higher or lower.
            near(go(2, 0, vec3(0.0, 0.0, -d)).volume() - s.volume(), -area(2.0) * d, 1e-3);
            near(go(3, 2, vec3(0.0, 0.0, d)).volume() - s.volume(), area(1.5) * d, 1e-3);
        }
        // Under the step: still open, so 4 mm longer.
        let under = go(2, 0, vec3(17.0, 0.0, 0.0));
        near(under.volume() - s.volume(), -area(2.0) * 4.0, 1e-3);
        for s in [&under, &go(2, 0, vec3(1.0, 1.0, -3.0)), &go(3, 2, vec3(1.0, 1.0, 3.0))] {
            clean(s);
            assert_eq!(s.faces().len(), 12);
        }
        // Through the bottom.
        assert_eq!(features(&go(2, 0, vec3(0.0, 0.0, -20.0))).iter().filter(|f| f.kind == FeatureKind::ThroughHole).count(), 1);
    }
}

/// Faces that arrive exactly on others, moves below the tolerance, sizes that are next to nothing: no walls without thickness,
/// no flakes, no solids without volume.
#[test]
fn nothing_without_thickness_is_left() {
    let j = Job::new();
    let sound = |s: &Solid, v: f64| {
        let c = s.check(&j).unwrap();
        assert!(c.is_clean() && c.shells == 1, "{c:?}");
        assert!((s.volume() - v).abs() < 1e-3 * v, "{} is not {v}", s.volume());
    };
    // A slot of 4 mm that closes when one wall is pulled over to the other.
    let block = cuboid(vec3(20.0, 10.0, 8.0), 1).unwrap();
    let tool = cuboid(vec3(4.0, 10.0, 5.0), 2).unwrap().moved(vec3(6.0, 0.0, 3.0)).unwrap();
    let slot = cut(&block, &tool, &j).unwrap().solid;
    let wall = |x: f64, n: f64| {
        let on = |f: &solidkit::Face| match f.surface {
            Surface::Plane { origin, normal } => normal.x == n && (origin.x - x).abs() < 1e-9,
            _ => false,
        };
        slot.faces().iter().position(on).unwrap() as u32
    };
    for by in [1.0, 3.9999, 4.0, 4.0 - 1e-7, 4.0 + 1e-7, 4.0001, 7.0] {
        for f in [wall(6.0, 1.0), wall(10.0, -1.0)] {
            sound(&pull(&slot, f, by, 9, &j).unwrap(), 1600.0 - (200.0 - 50.0 * by).max(0.0));
        }
    }
    // Far in: the part ends where it ends.
    let e = pull(&block, 0, -1e5, 9, &j).unwrap_err();
    assert_eq!(e.kind, ErrorKind::DoesNotFit);
    // A hole that moves by nearly nothing along its axis stays open.
    let pin = cylinder(3.0, 30.0, Detail::NORMAL, 3).unwrap().moved(vec3(10.0, 5.0, -10.0)).unwrap();
    let holed = cut(&block, &pin, &j).unwrap().solid;
    let round = holed.faces().iter().position(|f| f.hollow).unwrap() as u32;
    for by in [1e-9, 1e-7, 5e-7, 1e-6, 3e-6, 1e-5, 1e-4] {
        for d in [vec3(0.0, 0.0, by), vec3(0.0, 0.0, -by), vec3(by, by, by)] {
            sound(&move_faces(&holed, &[round], &Transform::moved(d), &j).unwrap(), holed.volume());
        }
    }
    let e = resize_round(&holed, round, 2e-6, Detail::NORMAL, &j).unwrap_err();
    assert!(e.kind == ErrorKind::DoesNotFit && e.place.number.is_some_and(|n| n > 2e-6 && n < 1e-2), "{e:?}");
    // All faces but one: whatever is left has a volume, or it is refused.
    for keep in 0..holed.faces().len() as u32 {
        let l: Vec<u32> = (0..holed.faces().len() as u32).filter(|f| *f != keep).collect();
        if let Ok(s) = remove(&holed, &l, &j) {
            assert!(s.check(&j).unwrap().is_clean() && s.volume() > 1.0);
        }
    }
}

/// A pin that stands in a pocket and touches its wall in one line: what goes around with it is partly pin and partly hole.
#[test]
fn a_pin_in_a_pocket_moves_with_it() {
    let j = Job::new();
    let plate = cuboid(vec3(26.0, 13.0, 2.0), 1).unwrap();
    let pocket = moved(cuboid(vec3(6.0, 2.0, 2.0), 2).unwrap(), 16.0, 5.0, 1.0);
    let d = Detail { height: 0.05, angle: 20.0 };
    let pin = moved(cylinder(3.0, 5.0, d, 3).unwrap(), 19.0, 6.0, 0.0);
    let s = join(&cut(&plate, &pocket, &j).unwrap().solid, &pin, &j).unwrap().solid;
    let (mut done, list) = (0, feature(&s, at(&s, 3, 2)));
    for s in [s.clone(), crooked(&s)] {
        let turn = |by: Vec3| if s.bounds().min.length() < 1e-9 { by } else { crooked_way(by) };
        for by in [vec3(-4.0, -1.5, 0.0), vec3(-9.3, 1.1, 0.0), vec3(2.0, 0.7, 0.0), vec3(-3.9, -1.7, -0.3)] {
            let t = move_faces(&s, &list, &Transform::moved(turn(by)), &j).unwrap();
            clean(&t);
            if by.z == 0.0 {
                near(t.volume(), s.volume(), 1e-3);
            }
            let back = move_faces(&t, &feature(&t, at(&t, 3, 2)), &Transform::moved(-turn(by)), &j).unwrap();
            clean(&back);
            if by.z == 0.0 {
                near(back.volume(), s.volume(), 1e-3);
            }
            done += 1;
        }
    }
    assert_eq!(done, 8);
}
fn crooked_way(by: Vec3) -> Vec3 {
    Transform::turned(vec3(1.0, 2.0, 3.0), vec3(1.0, -2.0, 0.7), 37.0).vector(by)
}
