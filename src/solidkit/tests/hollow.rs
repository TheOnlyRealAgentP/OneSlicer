//! Hollow parts.

use solidkit::combine::{cut, cut_all, join};
use solidkit::edit::{Blend, blend, hollow, role_inside};
use solidkit::make::{Detail, Hole, ball, cone, cuboid, cylinder, hole};
use solidkit::rng::Rng;
use solidkit::{ErrorKind, FaceId, Job, Origin, Solid, Surface, Transform, Vec3, open, vec3};
use std::f64::consts::PI;

const FINE: Detail = Detail { height: 5e-4, angle: 3.0 };

fn crooked(s: &Solid) -> Solid {
    s.transformed(
        &Transform::turned(vec3(1.0, 2.0, 3.0), vec3(1.0, -2.0, 0.7), 37.0).then(&Transform::moved(vec3(11.0, -7.0, 3.0))),
    )
    .unwrap()
}
fn good(s: &Solid, volume: f64) {
    let c = s.check(&Job::new()).unwrap();
    assert!(c.crossings + c.contacts + c.misplaced_shells == 0, "{c:?}");
    assert!((s.volume() - volume).abs() < 1e-3 * s.area() + 1e-6 * volume, "{} instead of {volume}", s.volume());
    assert!(s.faces().iter().all(|f| f.name.step != u32::MAX && f.also.iter().all(|o| o.step != u32::MAX)));
    for (t, p) in s.triangles().iter().zip(s.patch_of_triangle()) {
        let f = &s.patches()[*p as usize].surface;
        for v in t {
            let d = f.distance(s.positions()[*v as usize]);
            assert!(d < 8.0 * s.tolerance(), "{d} beside {f:?}");
        }
    }
}
fn face(s: &Solid, step: u32, role: u32) -> FaceId {
    s.faces().iter().position(|f| (f.name.step, f.name.role) == (step, role)).unwrap() as u32
}
/// The part as it is, and turned.
fn both(s: &Solid, f: impl Fn(&Solid)) {
    f(s);
    f(&crooked(s));
}
fn block() -> Solid {
    cuboid(vec3(20.0, 12.0, 8.0), 1).unwrap()
}

#[test]
fn a_block() {
    let j = Job::new();
    both(&block(), |s| {
        // Roles: 0 bottom, 1 top, 2 front, 3 right, 4 back, 5 left.
        let top = face(s, 1, 1);
        let t = hollow(s, &[top], 1.0, 60, &j).unwrap();
        good(&t, 1920.0 - 18.0 * 10.0 * 7.0);
        assert_eq!((t.faces().len(), t.triangles().len()), (11, 28));
        for r in [0, 2, 3, 4, 5] {
            assert!(t.faces().iter().any(|f| f.name.step == 60 && f.name.role == role_inside(Origin { step: 1, role: r })));
        }
        let t = hollow(s, &[], 1.0, 60, &j).unwrap();
        good(&t, 1920.0 - 18.0 * 10.0 * 6.0);
        assert_eq!((t.check(&j).unwrap().shells, t.pieces().len()), (2, 1));
        good(&hollow(s, &[top, face(s, 1, 0)], 2.0, 60, &j).unwrap(), 1920.0 - 16.0 * 8.0 * 8.0);
        good(&hollow(s, &[top, face(s, 1, 3)], 2.0, 60, &j).unwrap(), 1920.0 - 18.0 * 8.0 * 6.0);
        // Half of the shortest side is too much; with the top open there is more room.
        let e = hollow(s, &[], 4.0, 60, &j).unwrap_err();
        assert!(e.kind == ErrorKind::DoesNotFit && e.place.number.is_some_and(|n| n > 3.98 && n < 4.0), "{e:?}");
        let e = hollow(s, &[top], 6.5, 60, &j).unwrap_err();
        assert!(e.kind == ErrorKind::DoesNotFit && e.place.number.is_some_and(|n| n > 5.97 && n < 6.0), "{e:?}");
        assert_eq!(hollow(s, &[0, 1, 2, 3, 4, 5], 1.0, 60, &j).unwrap_err().kind, ErrorKind::NotPossible);
    });
    // Turned inside out in two directions, a bar must not come back.
    for w in [1.6, 2.0, 2.9, 4.0] {
        let e = hollow(&cuboid(vec3(50.0, 3.0, 3.0), 1).unwrap(), &[], w, 60, &j).unwrap_err();
        assert!(e.kind == ErrorKind::DoesNotFit && e.place.number.is_some_and(|n| n > 1.49 && n < 1.5), "{w} {e:?}");
    }
}

#[test]
fn round_parts() {
    let j = Job::new();
    both(&cylinder(6.0, 10.0, FINE, 1).unwrap(), |s| {
        let t = hollow(s, &[face(s, 1, 1)], 1.0, 60, &j).unwrap();
        good(&t, PI * (360.0 - 25.0 * 9.0));
        assert_eq!(t.faces().iter().filter(|f| matches!(f.surface, Surface::Cylinder { .. })).count(), 2);
        // Without its round side, two plates and nothing between them.
        let side = s.faces().iter().position(|f| matches!(f.surface, Surface::Cylinder { .. })).unwrap() as u32;
        let t = hollow(s, &[side], 1.0, 60, &j).unwrap();
        good(&t, PI * 36.0 * 2.0);
        assert_eq!(t.pieces().len(), 2);
    });
    both(&ball(5.0, FINE, 1).unwrap(), |s| {
        good(&hollow(s, &[], 1.5, 60, &j).unwrap(), 4.0 / 3.0 * PI * (125.0 - 42.875));
    });
    // A funnel: 3 to 8 mm over 5 mm, sides of 45 degrees; their insides are moved by the root of 2.
    both(&cone(3.0, 8.0, 5.0, FINE, 1).unwrap(), |s| {
        let q = 1.0 * 2f64.sqrt();
        let cone = |a: f64, b: f64| PI * 5.0 / 3.0 * (a * a + a * b + b * b);
        let t = hollow(s, &[face(s, 1, 0), face(s, 1, 1)], 1.0, 60, &j).unwrap();
        good(&t, cone(3.0, 8.0) - cone(3.0 - q, 8.0 - q));
    });
}

#[test]
fn roundings_smaller_and_larger_than_the_wall() {
    let j = Job::new();
    let round = |s: &Solid, r: f64, f: &dyn Fn(Vec3) -> bool| {
        let l: Vec<u32> = (0..s.edges().len() as u32).filter(|&e| f(s.edges()[e as usize].center)).collect();
        blend(s, &l, &Blend::Round { radius: r }, FINE, 50, &j).unwrap()
    };
    let area = |x: f64, y: f64, r: f64| x * y - (4.0 - PI) * r * r;
    // Upright edges.
    let s = round(&block(), 2.0, &|c| c.z > 3.9 && c.z < 4.1);
    both(&s, |s| {
        for w in [0.5, 1.5, 2.0, 3.0] {
            let t = hollow(s, &[face(s, 1, 1)], w, 60, &j).unwrap();
            let r = f64::max(2.0 - w, 0.0);
            good(&t, 8.0 * area(20.0, 12.0, 2.0) - (8.0 - w) * area(20.0 - 2.0 * w, 12.0 - 2.0 * w, r));
        }
    });
    // Everything round.
    let s = round(&block(), 2.0, &|_| true);
    let full = |x: f64, y: f64, z: f64, r: f64| {
        let (a, b, c) = (x - 2.0 * r, y - 2.0 * r, z - 2.0 * r);
        a * b * c + 2.0 * r * (a * b + b * c + c * a) + PI * r * r * (a + b + c) + 4.0 / 3.0 * PI * r * r * r
    };
    both(&s, |s| {
        for w in [0.5, 1.5, 2.5] {
            let r = f64::max(2.0 - w, 0.0);
            let t = hollow(s, &[], w, 60, &j).unwrap();
            good(&t, s.volume() - full(20.0 - 2.0 * w, 12.0 - 2.0 * w, 8.0 - 2.0 * w, r));
        }
        // Open at the top, whose rim runs smoothly into the roundings: straight through the flat part, 16 x 8 mm.
        let t = hollow(s, &[face(s, 1, 1)], 1.0, 60, &j).unwrap();
        good(&t, s.volume() - full(18.0, 10.0, 6.0, 1.0) - 16.0 * 8.0);
    });
}

#[test]
fn holes_ribs_and_steps() {
    let j = Job::new();
    // A hole gets a wall of its own.
    let pin = cylinder(2.0, 20.0, FINE, 2).unwrap().moved(vec3(10.0, 6.0, -5.0)).unwrap();
    let s = cut(&block(), &pin, &j).unwrap().solid;
    both(&s, |s| {
        let t = hollow(s, &[face(s, 1, 1)], 1.0, 60, &j).unwrap();
        good(&t, s.volume() - 7.0 * (180.0 - PI * 9.0));
    });
    // A step, and a fin on top that is thinner than two walls and stays solid.
    let s = join(&block(), &cuboid(vec3(10.0, 12.0, 6.0), 2).unwrap().moved(vec3(0.0, 0.0, 8.0)).unwrap(), &j).unwrap().solid;
    let fin = cuboid(vec3(1.5, 6.0, 5.0), 3).unwrap().moved(vec3(14.0, 3.0, 8.0)).unwrap();
    let s = join(&s, &fin, &j).unwrap().solid;
    both(&s, |s| {
        let t = hollow(s, &[face(s, 1, 0)], 1.0, 60, &j).unwrap();
        good(&t, s.volume() - 18.0 * 10.0 * 7.0 - 8.0 * 10.0 * 6.0);
    });
}

/// Where a block stands over the edge of another, four faces meet in a corner, two of them looking up and down.
#[test]
fn corners_with_four_faces() {
    let j = Job::new();
    let s = cuboid(vec3(10.0, 10.0, 10.0), 1).unwrap();
    let s = join(&s, &cuboid(vec3(10.0, 10.0, 10.0), 2).unwrap().moved(vec3(5.0, 5.0, 10.0)).unwrap(), &j).unwrap().solid;
    both(&s, |s| {
        good(&hollow(s, &[], 1.0, 60, &j).unwrap(), 2000.0 - 2.0 * 512.0 - 3.0 * 3.0 * 2.0);
        good(&hollow(s, &[], 2.0, 60, &j).unwrap(), 2000.0 - 2.0 * 216.0 - 4.0);
        // No way from one block to the other any more.
        let t = hollow(s, &[], 2.6, 60, &j).unwrap();
        good(&t, 2000.0 - 2.0 * 4.8f64.powi(3));
        assert_eq!(t.check(&j).unwrap().shells, 3);
        good(&hollow(s, &[face(s, 1, 0), face(s, 2, 1)], 1.0, 60, &j).unwrap(), 2000.0 - 2.0 * 576.0 - 18.0);
    });
    // Two blocks that share only half an edge and a face.
    let s = cuboid(vec3(10.0, 10.0, 10.0), 1).unwrap();
    let s = join(&s, &cuboid(vec3(10.0, 10.0, 6.0), 2).unwrap().moved(vec3(5.0, 10.0, 0.0)).unwrap(), &j).unwrap().solid;
    both(&s, |s| {
        good(&hollow(s, &[], 1.0, 60, &j).unwrap(), 1600.0 - 512.0 - 8.0 * 8.0 * 4.0 - 3.0 * 2.0 * 4.0);
    });
}

/// What people print: blind holes with a drill's tip, screw posts, sunk holes, slots, bosses with a rounded foot.
#[test]
fn everyday_parts() {
    let j = Job::new();
    let d = Detail::NORMAL;
    let plate = cuboid(vec3(60.0, 40.0, 14.0), 1).unwrap();
    let h = Hole { radius: 2.0, depth: 6.0, tip_angle: 118.0, countersink: None, counterbore: None };
    let at = |s: Solid, x: f64, y: f64, z: f64| s.moved(vec3(x, y, z)).unwrap();
    let blind = at(hole(&h, 1.0, d, 2, &j).unwrap(), 12.0, 12.0, 14.0);
    let sunk = Hole { depth: 30.0, countersink: Some((4.0, 90.0)), ..h };
    let sunk = at(hole(&sunk, 1.0, d, 3, &j).unwrap(), 45.0, 12.0, 14.0);
    let bore = Hole { depth: 30.0, tip_angle: 0.0, counterbore: Some((4.0, 3.0)), ..h };
    let bore = at(hole(&bore, 1.0, d, 4, &j).unwrap(), 12.0, 28.0, 14.0);
    let slot = at(cuboid(vec3(20.0, 5.0, 6.0), 5).unwrap(), 25.0, 22.0, 9.0);
    let s = cut_all(&plate, &[blind, sunk, bore, slot], &j).unwrap().solid;
    let post = at(cylinder(3.0, 10.0, d, 6).unwrap(), 51.0, 30.0, 14.0);
    let s = join(&s, &post, &j).unwrap().solid;
    let foot: Vec<u32> = (0..s.edges().len() as u32)
        .filter(|&e| {
            let e = &s.edges()[e as usize];
            e.inner && (e.center - vec3(51.0, 30.0, 14.0)).length() < 1e-6
        })
        .collect();
    assert_eq!(foot.len(), 1);
    let s = blend(&s, &foot, &Blend::Round { radius: 1.5 }, d, 7, &j).unwrap();
    both(&s, |s| {
        // Below is open, or nothing. The post is solid with walls of 3 mm and more.
        for (open, w) in [(vec![], 1.2), (vec![face(s, 1, 0)], 1.2), (vec![face(s, 1, 0)], 2.0), (vec![face(s, 1, 0)], 3.2)] {
            let t = hollow(s, &open, w, 60, &j).unwrap_or_else(|e| panic!("{open:?} {w}: {e:?}"));
            let c = t.check(&j).unwrap();
            assert!(c.crossings + c.contacts + c.misplaced_shells == 0, "{w} {c:?}");
            assert!(t.volume() < 0.85 * s.volume() && t.volume() > s.area() * w * 0.4, "{w}: {} of {}", t.volume(), s.volume());
        }
    });
}

/// A download: 32 bit numbers, found faces, tips of holes that are not exactly on their axis. The walls are as thick all the same.
#[test]
fn opened_files() {
    let j = Job::new();
    let d = Detail::NORMAL;
    let plate = cuboid(vec3(30.0, 24.0, 9.0), 1).unwrap();
    let h = Hole { radius: 2.0, depth: 4.0, tip_angle: 118.0, countersink: None, counterbore: None };
    let tool = |x: f64, y: f64| hole(&h, 1.0, d, 2, &j).unwrap().moved(vec3(x, y, 9.0)).unwrap();
    let s = cut_all(&plate, &[tool(8.0, 9.0), tool(20.3, 13.7)], &j).unwrap().solid;
    both(&s, |s| {
        let m = s.slicer_mesh();
        let o = open::triangles(&m.positions, &m.triangles, &open::OpenOptions { step: 1, ..Default::default() }, &j).unwrap();
        assert_eq!(o.solid.faces().iter().filter(|f| matches!(f.surface, Surface::Cone { .. })).count(), 2);
        for w in [0.8, 1.7] {
            let t = hollow(&o.solid, &[], w, 60, &j).unwrap();
            let c = t.check(&j).unwrap();
            assert!(c.crossings + c.contacts + c.misplaced_shells == 0 && c.shells == 2, "{c:?}");
            let mut r = Rng::new(7);
            let b = s.bounds();
            for _ in 0..4000 {
                let q = vec3(r.range(b.min.x, b.max.x), r.range(b.min.y, b.max.y), r.range(b.min.z, b.max.z));
                if s.contains(q) {
                    let far = s.distance_from_surface(q).unwrap().0;
                    assert!(far > 0.96 * w || t.contains(q), "{q:?} is {far} inside and empty, walls {w}");
                    assert!(far < 1.6 * w || !t.contains(q), "{q:?} is {far} inside and full, walls {w}");
                }
            }
        }
    });
}

/// A lumpy figure without any face that could be named, with a flat base if wanted.
fn figure(base: bool, detail: Detail) -> Solid {
    let j = Job::new();
    let s = ball(20.0, detail, 1).unwrap();
    let c: Vec<[f32; 3]> = s
        .positions()
        .iter()
        .map(|p| *p * (1.0 + 0.16 * (p.x * 0.27).sin() + 0.12 * (p.y * 0.31 + 1.0).cos() + 0.1 * (p.z * 0.23 + p.x * 0.2).sin()))
        .map(|p| [p.x as f32, p.y as f32, p.z as f32])
        .collect();
    let o = open::OpenOptions { find_faces: false, ..Default::default() };
    let s = open::triangles(&c, s.triangles(), &o, &j).unwrap().solid;
    if !base {
        return s;
    }
    cut(&s, &cuboid(vec3(100.0, 100.0, 30.0), 2).unwrap().moved(vec3(-50.0, -50.0, -44.0)).unwrap(), &j).unwrap().solid
}
/// Nowhere on the new faces is a closed face nearer than the wall is thick; on average it is hardly farther.
fn walls(s: &Solid, open: &[FaceId], thick: f64, t: &Solid, step: u32) {
    let c = t.check(&Job::new()).unwrap();
    assert!(c.crossings + c.contacts + c.misplaced_shells == 0, "{c:?}");
    let at = |s: &Solid, i: usize| s.triangles()[i].map(|v| s.positions()[v as usize]);
    let closed: Vec<_> =
        (0..s.triangles().len()).filter(|&i| !open.contains(&s.face_of_triangle()[i])).map(|i| at(s, i)).collect();
    let new: Vec<usize> =
        (0..t.triangles().len()).filter(|&i| t.patches()[t.patch_of_triangle()[i] as usize].origin.step == step).collect();
    let (mut r, mut sum) = (Rng::new(9), 0.0);
    for _ in 0..1500 {
        let c = at(t, new[r.below(new.len() as u32) as usize]);
        let (x, y) = (r.range(0.0, 1.0), r.range(0.0, 1.0));
        let (x, y) = if x + y > 1.0 { (1.0 - x, 1.0 - y) } else { (x, y) };
        let p = c[0] + (c[1] - c[0]) * x + (c[2] - c[0]) * y;
        let far = |c: &[Vec3; 3]| solidkit::geom::closest_on_triangle(p, c[0], c[1], c[2]).distance(p);
        let d = closed.iter().map(far).fold(f64::INFINITY, f64::min) / thick;
        assert!(d > 1.0 - 1e-9, "a wall of {d} times the thickness at {p:?}");
        sum += d / 1500.0;
    }
    assert!(sum < 1.2, "walls are {sum} times as thick as wanted");
}

#[test]
fn figures_get_hollow() {
    let j = Job::new();
    let d = Detail { height: 0.03, angle: 6.0 };
    let s = figure(true, d);
    for thick in [0.8, 2.0, 5.0] {
        let t = hollow(&s, &[], thick, 9, &j).unwrap();
        walls(&s, &[], thick, &t, 9);
        assert!(
            t.volume() < s.volume() - 0.5 * (s.volume() - 1.3 * thick * s.area()).max(0.0) && t.check(&j).unwrap().shells == 2
        );
        // A drain hole is a hole like any other.
        let drain = cylinder(1.5, 3.0 * thick, Detail::DRAG, 4).unwrap().moved(vec3(0.0, 0.0, -14.0 - thick)).unwrap();
        let o = cut(&t, &drain, &j).unwrap().solid;
        assert!(o.volume() < t.volume() && o.check(&j).unwrap().shells == 1);
        // Open at the bottom.
        let base = face(&s, 2, 1);
        let t = hollow(&s, &[base], thick, 9, &j).unwrap();
        walls(&s, &[base], thick, &t, 9);
        assert_eq!(t.check(&j).unwrap().shells, 1);
    }
    let e = hollow(&s, &[], 15.0, 9, &j).unwrap_err();
    assert_eq!(e.kind, ErrorKind::DoesNotFit);
    let fits = e.place.number.unwrap();
    assert!(fits > 5.0 && hollow(&s, &[], fits, 9, &j).is_ok());
}

/// Two lumps and a thin rod between them: the rod stays solid.
#[test]
fn narrow_places_stay_solid() {
    let j = Job::new();
    let s = figure(false, Detail { height: 0.05, angle: 8.0 });
    let rod = cylinder(1.5, 60.0, Detail::DRAG, 3).unwrap();
    let two = join(&join(&s, &rod, &j).unwrap().solid, &s.moved(vec3(0.0, 0.0, 60.0)).unwrap(), &j).unwrap().solid;
    let t = hollow(&two, &[], 2.0, 9, &j).unwrap();
    walls(&two, &[], 2.0, &t, 9);
    assert_eq!(t.check(&j).unwrap().shells, 3);
    assert!(t.contains(vec3(0.0, 0.0, 30.0)) && !t.contains(vec3(5.0, 0.0, 0.0)) && !t.contains(vec3(5.0, 0.0, 60.0)));
}

#[test]
fn hollow_figures_are_the_same_on_any_number_of_cores_and_can_be_stopped() {
    let s = figure(true, Detail { height: 0.05, angle: 8.0 });
    let run = |n: usize| {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(n).build().unwrap();
        pool.install(|| hollow(&s, &[], 1.5, 9, &Job::new()).unwrap().fingerprint())
    };
    assert_eq!(run(1), run(4));
    let j = Job::new();
    hollow(&s, &[], 1.5, 9, &j).unwrap();
    let all = j.checks();
    assert!(all > 100, "{all}");
    for n in (0..all).step_by(all / 25) {
        let j = Job::new();
        j.cancel_after_checks(n);
        assert_eq!(hollow(&s, &[], 1.5, 9, &j).unwrap_err().kind, ErrorKind::Canceled, "at {n} of {all}");
        assert!((0.0..=1.0).contains(&j.progress().part));
    }
}

/// All the way to the slicer: small and large, at zero and somewhere on the plate, the mesh with 32 bit numbers has nothing bad.
#[test]
fn hollow_figures_reach_the_slicer() {
    let j = Job::new();
    let s = figure(true, Detail { height: 0.03, angle: 6.0 });
    for (i, big) in [0.5, 1.0, 2.0, 3.0, 5.0].into_iter().enumerate() {
        for (k, by) in [0.0, 175.0].into_iter().enumerate() {
            // Rounded where it stands, like a file or an object on the plate.
            let c: Vec<[f32; 3]> = s
                .positions()
                .iter()
                .map(|p| *p * big + vec3(by, by, 14.0 * big))
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect();
            let o = open::triangles(&c, s.triangles(), &open::OpenOptions::default(), &j).unwrap().solid;
            {
                // Each wall at small and large sizes.
                let thick = [1.2, 2.0, 3.0][(i + k) % 3];
                let t = hollow(&o, &[], thick, 9, &j).unwrap();
                for s in [&o, &t] {
                    let m = s.slicer_mesh();
                    assert_eq!(m.bad, 0, "{big} times as large, at {by}, walls of {thick}");
                    // Closed: every side has one other the other way around, and no corner is there twice in a triangle.
                    let mut sides = std::collections::HashMap::new();
                    for t in &m.triangles {
                        let p = t.map(|v| m.positions[v as usize]);
                        assert!(p[0] != p[1] && p[1] != p[2] && p[2] != p[0]);
                        for i in 0..3 {
                            *sides.entry((t[i].min(t[(i + 1) % 3]), t[i].max(t[(i + 1) % 3]))).or_insert(0) +=
                                if t[i] < t[(i + 1) % 3] { 1 } else { -1 };
                        }
                    }
                    assert!(sides.values().all(|n| *n == 0));
                }
            }
        }
    }
}

/// A wavy vase, twisted, as from a model site. `lobes`: fine waves on top of the large ones.
fn vase(around: u32, up: u32, high: f64, wide: impl Fn(f64, f64) -> f64) -> Solid {
    let ring = |k: u32| {
        let z = high * k as f64 / up as f64;
        let wide = &wide;
        (0..around).map(move |i| {
            let a = i as f64 / around as f64 * 2.0 * PI;
            [(wide(a, z) * a.cos()) as f32, (wide(a, z) * a.sin()) as f32, z as f32]
        })
    };
    let mut c: Vec<[f32; 3]> = (0..=up).flat_map(ring).collect();
    let mut t: Vec<[u32; 3]> = Vec::new();
    for i in 0..around {
        let j = (i + 1) % around;
        let n = c.len() as u32;
        t.extend([[n, j, i], [n + 1, up * around + i, up * around + j]]);
        for k in (0..up).map(|k| k * around) {
            t.extend([[k + i, k + j, k + i + around], [k + j, k + j + around, k + i + around]]);
        }
    }
    c.extend([[0.0; 3], [0.0, 0.0, high as f32]]);
    open::triangles(&c, &t, &open::OpenOptions::default(), &Job::new()).unwrap().solid
}
fn top(s: &Solid) -> FaceId {
    let flat = |f: &&solidkit::Face| matches!(f.surface, Surface::Plane { .. });
    let high = s.faces().iter().filter(flat).map(|f| f.center.z).fold(f64::MIN, f64::max);
    s.faces().iter().position(|f| f.center.z == high && flat(&f)).unwrap() as u32
}

#[test]
fn vases_with_an_open_top() {
    let j = Job::new();
    let wavy = |a: f64, z: f64| 20.0 + 5.0 * (3.0 * a + z / 15.0).sin();
    // Under a third of the surface is recognized here, but the top can still be opened.
    let rich = |a: f64, z: f64| {
        34.0 + 9.0 * (z / 17.0).sin() + (2.0 + z / 40.0) * (7.0 * a + z / 14.0).sin() + 0.6 * (23.0 * a - z / 5.0).sin()
    };
    for (s, thick) in [
        (vase(380, 200, 36.0, wavy), 2.0),
        (vase(150, 80, 36.0, wavy), 0.8),
        (vase(211, 133, 36.0, wavy), 1.2),
        (vase(240, 180, 110.0, rich), 2.0),
    ] {
        assert_eq!(s.faces().len(), 3);
        let t = hollow(&s, &[top(&s)], thick, 9, &j).unwrap();
        let c = t.check(&j).unwrap();
        assert!(c.is_clean() && c.shells == 1, "{c:?}");
        assert_eq!(t.slicer_mesh().bad, 0);
        walls(&s, &[top(&s)], thick, &t, 9);
    }
}

/// Where the walls are as thick as wanted already, nothing comes out: no second cavity and no scratches.
#[test]
fn hollow_twice() {
    let j = Job::new();
    let free = vase(150, 80, 36.0, |a, z| 20.0 + 5.0 * (3.0 * a + z / 15.0).sin());
    let b = block();
    let all: Vec<u32> = (0..b.edges().len() as u32).collect();
    let round = blend(&b, &all, &Blend::Round { radius: 1.5 }, FINE, 5, &j).unwrap();
    for (s, thick) in [(&free, 2.0), (&b, 1.0), (&round, 1.0)] {
        for first in [vec![], vec![top(s)]] {
            let once = hollow(s, &first, thick, 9, &j).unwrap();
            for then in [vec![], vec![top(&once)]] {
                let e = hollow(&once, &then, thick, 10, &j).unwrap_err();
                assert_eq!(e.kind, ErrorKind::DoesNotFit, "{first:?} {then:?} {e:?}");
            }
        }
    }
}

/// From another thread, in the middle of it: with one large round face, and with walls of any form. The part that is done grows.
#[test]
fn hollowing_large_faces_can_be_stopped() {
    let round = ball(20.0, Detail { height: 1e-3, angle: 1.2 }, 1).unwrap();
    let free = figure(true, Detail { height: 0.003, angle: 2.0 });
    for (s, thick) in [(&round, 3.0), (&free, 1.0)] {
        for part in [0.12, 0.3, 0.6] {
            let j = Job::new();
            std::thread::scope(|x| {
                let run = x.spawn(|| hollow(s, &[], thick, 9, &j));
                while j.progress().stage != solidkit::Stage::Making || j.progress().part < part {
                    assert!(!run.is_finished(), "over before {part}");
                    std::thread::yield_now();
                }
                j.cancel();
                assert_eq!(run.join().unwrap().unwrap_err().kind, ErrorKind::Canceled);
            });
        }
    }
}
