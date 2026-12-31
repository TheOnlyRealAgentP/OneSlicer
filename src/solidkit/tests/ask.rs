//! Faces, edges, names, picking, pictures, sections, distances.

use solidkit::combine::{cut, cut_all, join};
use solidkit::make::{Detail, ball, cone, cuboid, cylinder, ring, tube, wedge};
use solidkit::{Curve3, FaceName, Job, Kind, Solid, Transform, Vec3, changes, vec3};
use std::f64::consts::PI;

const D: Detail = Detail::NORMAL;

fn name(step: u32, role: u32, piece: u32) -> FaceName {
    FaceName { step, role, piece }
}
fn crooked() -> Transform {
    Transform::turned(vec3(1.0, 2.0, 3.0), vec3(1.0, -2.0, 0.7), 37.0).then(&Transform::moved(vec3(11.0, -7.0, 3.0)))
}
fn plate() -> Solid {
    let j = Job::new();
    let p = cuboid(vec3(40.0, 20.0, 5.0), 1).unwrap();
    cut(&p, &cylinder(3.0, 5.0, D, 2).unwrap().moved(vec3(10.0, 10.0, 0.0)).unwrap(), &j).unwrap().solid
}

#[test]
fn faces_and_edges_of_basic_shapes() {
    // Faces, edges, of these circles.
    for (s, f, e, c) in [
        (cuboid(vec3(1.0, 2.0, 3.0), 1).unwrap(), 6, 12, 0),
        (wedge(vec3(4.0, 2.0, 3.0), 0.0, 1).unwrap(), 5, 9, 0),
        (cylinder(5.0, 3.0, D, 1).unwrap(), 3, 2, 2),
        (cone(5.0, 0.0, 3.0, D, 1).unwrap(), 2, 1, 1),
        (tube(5.0, 3.0, 3.0, D, 1).unwrap(), 4, 4, 4),
        (ball(5.0, D, 1).unwrap(), 1, 0, 0),
        (ring(5.0, 1.0, D, 1).unwrap(), 1, 0, 0),
        (plate(), 7, 14, 2),
    ] {
        for s in [s.clone(), s.transformed(&crooked()).unwrap()] {
            let circles = s.edges().iter().filter(|e| matches!(e.curve, Curve3::Circle { .. })).count();
            assert_eq!((s.faces().len(), s.edges().len(), circles), (f, e, c));
            assert!(s.edges().iter().all(|e| !e.inner && !e.smooth && !matches!(e.curve, Curve3::Other)));
            let area: f64 = s.faces().iter().map(|f| f.area).sum();
            assert!((area - s.area()).abs() < 1e-9 * area);
            // Every edge is in exactly two loops, once in each direction.
            let mut n = vec![[0, 0]; e];
            s.faces().iter().flat_map(|f| f.loops.iter().flatten()).for_each(|l| n[l.0 as usize][l.1 as usize] += 1);
            assert!(n.iter().all(|x| *x == [1, 1]));
        }
    }
}

#[test]
fn a_hole_keeps_its_numbers() {
    let s = plate().transformed(&crooked()).unwrap();
    let f = &s.faces()[s.find_face(name(2, 2, 0), Vec3::ZERO).unwrap() as usize];
    assert!(f.hollow && f.surface.kind() == Kind::Cylinder && f.loops.len() == 2);
    assert!((f.area / (2.0 * PI * 3.0 * 5.0) - 1.0).abs() < 0.01);
    for &(e, _) in f.loops.iter().flatten() {
        let e = &s.edges()[e as usize];
        let Curve3::Circle { radius, center, .. } = e.curve else { panic!("{:?}", e.curve) };
        assert_eq!(radius, 3.0);
        assert!(e.closed && (e.length - 2.0 * PI * 3.0).abs() < 1e-6 && center.distance(e.center) < 1e-6);
    }
    let top = &s.faces()[s.find_face(name(1, 1, 0), Vec3::ZERO).unwrap() as usize];
    assert_eq!((top.loops.len(), top.loops[0].len(), top.loops[1].len()), (2, 4, 1));
    assert!(!cylinder(1.0, 1.0, D, 1).unwrap().faces()[2].hollow);
}

#[test]
fn split_faces_are_numbered_by_place() {
    let j = Job::new();
    let s = cuboid(vec3(40.0, 20.0, 5.0), 1).unwrap();
    let slot = |x: f64, step| cuboid(vec3(2.0, 30.0, 3.0), step).unwrap().moved(vec3(x, -5.0, 3.0)).unwrap();
    let one = cut(&s, &slot(10.0, 2), &j).unwrap().solid;
    let c = changes(&[&s], &one);
    assert_eq!(c.split.len(), 1);
    assert!(c.gone.is_empty() && c.changed.contains(&name(1, 1, 1)));
    let two = cut_all(&one, &[slot(20.0, 3), slot(30.0, 4)], &j).unwrap().solid;
    let tops: Vec<f64> = two.faces().iter().filter(|f| (f.name.step, f.name.role) == (1, 1)).map(|f| f.center.x).collect();
    assert_eq!(tops.iter().map(|x| x.round()).collect::<Vec<_>>(), [5.0, 16.0, 26.0, 36.0]);
    // The piece on the right had number 1, now it has 3; its place finds it again.
    let right = one.faces()[one.find_face(name(1, 1, 1), Vec3::ZERO).unwrap() as usize].center;
    let f = two.find_face(name(1, 1, 1), right + vec3(10.0, 0.0, 0.0)).unwrap();
    assert_eq!(two.faces()[f as usize].name, name(1, 1, 3));
    // Floors of the slots are inner edges.
    assert!(two.edges().iter().filter(|e| e.inner).count() == 6);
    let whole = join(&two, &cuboid(vec3(40.0, 20.0, 5.0), 9).unwrap(), &j).unwrap().solid;
    assert_eq!((whole.faces().len(), whole.edges().len()), (6, 12));
    assert!(whole.find_face(name(9, 1, 0), Vec3::ZERO).is_some());
}

#[test]
fn smooth_edges_are_told_apart() {
    let j = Job::new();
    // A box with a half round end: the round face runs smoothly into the flat ones.
    let b = cuboid(vec3(10.0, 6.0, 2.0), 1).unwrap();
    let s = join(&b, &cylinder(3.0, 2.0, D, 2).unwrap().moved(vec3(10.0, 3.0, 0.0)).unwrap(), &j).unwrap().solid;
    assert_eq!(s.faces().len(), 6);
    assert_eq!(s.edges().iter().filter(|e| e.smooth).count(), 2);
}

use solidkit::rng::Rng;
use solidkit::{Draw, ErrorKind, Ray};

/// Parts of all kinds, straight and crooked.
fn parts() -> Vec<Solid> {
    let j = Job::new();
    let m = |s: Solid, x: f64, y: f64, z: f64| s.moved(vec3(x, y, z)).unwrap();
    let mut all = vec![
        plate(),
        cone(5.0, 2.0, 6.0, D, 1).unwrap(),
        ring(8.0, 2.0, D, 1).unwrap(),
        tube(6.0, 4.0, 9.0, D, 1).unwrap(),
        cut(&ball(6.0, D, 1).unwrap(), &m(cuboid(vec3(20.0, 20.0, 20.0), 2).unwrap(), -10.0, -10.0, 1.0), &j).unwrap().solid,
        join(&cuboid(vec3(5.0, 5.0, 5.0), 1).unwrap(), &m(cuboid(vec3(5.0, 5.0, 5.0), 2).unwrap(), 5.0, 5.0, 0.0), &j)
            .unwrap()
            .solid,
        join(&plate(), &m(ball(4.0, D, 3).unwrap(), 30.0, 10.0, 5.0), &j).unwrap().solid,
    ];
    all.extend(all.clone().iter().map(|s| s.transformed(&crooked()).unwrap()));
    all
}

#[test]
fn picking_agrees_with_trying_every_triangle() {
    let mut r = Rng::new(31);
    let mut hits = 0;
    for s in parts() {
        let (p, b) = (s.positions(), s.bounds().grown(3.0));
        let any = |r: &mut Rng| vec3(r.range(b.min.x, b.max.x), r.range(b.min.y, b.max.y), r.range(b.min.z, b.max.z));
        for k in 0..400 {
            let from = any(&mut r);
            // Every other ray aims exactly at a corner or along an axis.
            let to = if k % 2 == 0 { p[r.below(p.len() as u32) as usize] } else { any(&mut r) };
            let dir = if k % 7 == 0 { Vec3::X } else { to - from };
            let got = s.pick(Ray { from, dir, spread: 0.0 }).face;
            // Moeller and Trumbore, with a little room at the sides.
            let d = dir.unit();
            let best = s
                .triangles()
                .iter()
                .filter_map(|t| {
                    let [a, b, c] = t.map(|v| p[v as usize]);
                    let (e, f, h) = (b - a, c - a, from - a);
                    let q = d.cross(f);
                    let det = e.dot(q);
                    if det.abs() < 1e-12 {
                        return None;
                    }
                    let (u, v) = (h.dot(q) / det, d.dot(h.cross(e)) / det);
                    let t = f.dot(h.cross(e)) / det;
                    (u > 1e-9 && v > 1e-9 && u + v < 1.0 - 1e-9 && t > 1e-9).then_some(t)
                })
                .fold(f64::INFINITY, f64::min);
            match got {
                Some(h) => {
                    hits += 1;
                    assert!(h.distance <= best + 1e-9, "{} {best}", h.distance);
                    assert!(s.distance_from_surface(h.point).unwrap().0 < 1e-9);
                    assert!((h.normal.length() - 1.0).abs() < 1e-9);
                }
                None => assert!(best == f64::INFINITY),
            }
            assert_eq!(s.contains(from), {
                let n = s.pick(Ray { from, dir: vec3(0.3, 0.5, 0.8), spread: 0.0 }).face;
                n.is_some_and(|h| {
                    let [a, b, c] = s.triangles()[h.triangle as usize].map(|v| p[v as usize]);
                    (b - a).cross(c - a).dot(vec3(0.3, 0.5, 0.8)) > 0.0
                })
            });
        }
        for bad in [Vec3::ZERO, vec3(f64::NAN, 0.0, 0.0), vec3(f64::INFINITY, 0.0, 0.0)] {
            assert!(s.pick(Ray { from: Vec3::ZERO, dir: bad, spread: 0.1 }).face.is_none());
        }
    }
    assert!(hits > 3000, "{hits}");
}

#[test]
fn a_finger_finds_edges_and_corners_but_not_hidden_ones() {
    let s = cuboid(vec3(10.0, 10.0, 10.0), 1).unwrap();
    let ray = |x: f64, y: f64| Ray { from: vec3(x, y, 60.0), dir: vec3(0.0, 0.0, -1.0), spread: 0.02 };
    let p = s.pick(ray(5.0, 9.5));
    assert_eq!(p.face.unwrap().normal, Vec3::Z);
    let e = p.edge.unwrap();
    assert!((e.off - 0.5).abs() < 1e-9 && e.point.distance(vec3(5.0, 10.0, 10.0)) < 1e-9 && p.corner.is_none());
    // Beside the box: no face, but the edge is still close.
    let p = s.pick(ray(5.0, 10.4));
    assert!(p.face.is_none() && p.edge.is_some());
    let p = s.pick(ray(9.6, 9.7));
    assert!(p.corner.unwrap().point.distance(vec3(10.0, 10.0, 10.0)) < 1e-9);
    // The bottom edge lies exactly behind the top one; from a bit inside it is hidden by the top face.
    assert!(s.pick(ray(5.0, 5.0)).edge.is_none());
    let top = &s.edges()[s.pick(ray(5.0, 9.9)).edge.unwrap().what as usize];
    assert!((top.center.z - 10.0).abs() < 1e-9);
}

#[test]
fn sections_have_the_right_area() {
    let area = |s: &Solid, o: Vec3, n: Vec3| -> f64 {
        s.section(o, n)
            .iter()
            .map(|l| {
                l.points
                    .iter()
                    .zip(l.points.iter().cycle().skip(1))
                    .map(|(a, b)| (*a - o).cross(*b - o).dot(n.unit()) * 0.5)
                    .sum::<f64>()
            })
            .sum()
    };
    let t = crooked();
    for turned in [false, true] {
        let place = |s: Solid| if turned { s.transformed(&t).unwrap() } else { s };
        let at = |p: Vec3| if turned { t.point(p) } else { p };
        let dir = |n: Vec3| if turned { t.vector(n) } else { n };
        let hole = PI * 9.0;
        let p = place(plate());
        // In the middle, exactly in the top face, exactly in the bottom face, along the axis of the hole.
        for (o, n, want) in [
            (vec3(0.0, 0.0, 2.0), Vec3::Z, 800.0 - hole),
            (vec3(0.0, 0.0, 2.0), -Vec3::Z, 800.0 - hole),
            (vec3(0.0, 0.0, 5.0), Vec3::Z, 800.0 - hole),
            (vec3(0.0, 0.0, 0.0), Vec3::Z, 0.0),
            (vec3(0.0, 0.0, 0.0), -Vec3::Z, 800.0 - hole),
            (vec3(10.0, 0.0, 0.0), Vec3::X, 100.0 - 30.0),
            (vec3(40.0, 0.0, 0.0), Vec3::X, 100.0),
            (vec3(50.0, 0.0, 0.0), Vec3::X, 0.0),
        ] {
            let a = area(&p, at(o), dir(n));
            assert!((a - want).abs() < 0.2, "{o:?} {n:?}: {a} {want}");
        }
        let l = p.section(at(vec3(0.0, 0.0, 2.0)), dir(Vec3::Z));
        assert_eq!(l.len(), 2);
        let wall = p.find_face(name(2, 2, 0), Vec3::ZERO).unwrap();
        assert!(
            l.iter().any(|l| l.points.len() == 4 && !l.faces.contains(&wall))
                && l.iter().any(|l| l.faces.iter().all(|&f| f == wall))
        );
    }
}

#[test]
fn gaps_and_deviations() {
    let j = Job::new();
    let t = crooked();
    let b = ball(5.0, Detail::FINE, 1).unwrap();
    for (s, want) in [
        (cuboid(vec3(4.0, 4.0, 4.0), 1).unwrap().moved(vec3(7.0, -2.0, -2.0)).unwrap(), 2.0),
        (ball(1.0, D, 1).unwrap(), 0.0),
        (ball(3.0, Detail::FINE, 1).unwrap().moved(vec3(0.0, 0.0, 9.0)).unwrap(), 1.0),
        (ball(3.0, D, 1).unwrap().moved(vec3(0.0, 0.0, 7.0)).unwrap(), 0.0),
        (cuboid(vec3(1.0, 1.0, 1.0), 1).unwrap().moved(vec3(20.0, 20.0, 20.0)).unwrap(), 20.0 * 3f64.sqrt() - 5.0),
    ] {
        for (x, y) in [(b.clone(), s.clone()), (s.transformed(&t).unwrap(), b.transformed(&t).unwrap())] {
            let g = x.distance_to(&y).unwrap();
            assert!((g.distance - want).abs() < 0.02, "{} {want}", g.distance);
            assert!((g.points[0].distance(g.points[1]) - g.distance).abs() < 1e-9);
        }
    }
    // The same box with a bump in the middle of a large face: no corner of the plain box is near it.
    let a = cuboid(vec3(100.0, 100.0, 10.0), 1).unwrap();
    let c = cut(&a, &cylinder(3.0, 4.0, D, 2).unwrap().moved(vec3(37.0, 61.0, 8.0)).unwrap(), &j).unwrap().solid;
    let d = c.deviation_from(&a, &j).unwrap();
    assert!((d.largest - 2.0).abs() < 1e-9);
    let d = a.deviation_from(&c, &j).unwrap();
    assert!(
        d.largest > 1.4 && d.largest + d.unsure >= 2.0 - 1e-9 && d.corners.iter().all(|x| *x < 1e-9),
        "{} {}",
        d.largest,
        d.unsure
    );
    let same = b.deviation_from(&b.clone(), &j).unwrap();
    assert!(same.largest < 1e-9 && same.mean < 1e-9);
    // Walls.
    let t = tube(6.0, 4.0, 9.0, Detail::FINE, 1).unwrap();
    let w = t.thinnest(3.0, &j).unwrap();
    assert!((w[0].2 - 2.0).abs() < 0.02 && t.thinnest(1.9, &j).unwrap().is_empty());
}

#[test]
fn finer_without_history() {
    let j = Job::new();
    let coarse = Detail { height: 0.5, angle: 40.0 };
    let m = |s: Solid| s.moved(vec3(10.0, 10.0, -1.0)).unwrap();
    let make = |d| {
        let p = cut(&cuboid(vec3(40.0, 20.0, 5.0), 1).unwrap(), &m(cylinder(3.0, 9.0, d, 2).unwrap()), &j).unwrap().solid;
        let p = join(&p, &ball(4.0, d, 3).unwrap().moved(vec3(30.0, 10.0, 5.0)).unwrap(), &j).unwrap().solid;
        p.transformed(&crooked()).unwrap()
    };
    let (rough, fine) = (make(coarse), make(Detail::FINE));
    let got = rough.refined(Detail::FINE, &j).unwrap();
    assert!((rough.volume() - fine.volume()).abs() > 1.0);
    assert!((got.volume() - fine.volume()).abs() < 0.1, "{} {} {}", rough.volume(), got.volume(), fine.volume());
    assert!(got.check(&j).unwrap().is_clean() && got.faces().len() == fine.faces().len());
    for (t, v) in got.triangles().iter().enumerate() {
        let s = &got.patches()[got.patch_of_triangle()[t] as usize].surface;
        let mid = v.iter().fold(Vec3::ZERO, |a, &v| a + got.positions()[v as usize]) / 3.0;
        assert!(s.distance(mid) < 0.03, "{s:?} {}", s.distance(mid));
    }
    assert!(got.refined(Detail::FINE, &j).unwrap().is_same(&got));
    let p = rough.picture(&Draw { detail: Some(Detail::NORMAL), crease: 30.0 }, &j).unwrap();
    assert!(p.triangles.len() > 2 * rough.triangles().len());
}

#[test]
fn pictures_shade_round_and_break_at_edges() {
    let j = Job::new();
    let s = cylinder(5.0, 3.0, D, 1).unwrap();
    let p = s.picture(&Draw::default(), &j).unwrap();
    let n = s.positions().len();
    // Every rim corner once for the flat face and once for the side.
    assert_eq!((p.positions.len(), p.strips.len(), p.lines.len()), (2 * n, 2, n + 2));
    for (t, c) in p.triangles.iter().enumerate() {
        for v in c {
            let (q, m) = (p.positions[*v as usize], p.normals[*v as usize]);
            let want = match p.face_of_triangle[t] {
                0 => [0.0, 0.0, -1.0],
                1 => [0.0, 0.0, 1.0],
                _ => [q[0] / 5.0, q[1] / 5.0, 0.0],
            };
            assert!((0..3).all(|i| (m[i] - want[i]).abs() < 1e-5));
        }
    }
    for s in parts() {
        let p = s.picture(&Draw::default(), &j).unwrap();
        assert!(p.normals.iter().all(|n| (n[0] * n[0] + n[1] * n[1] + n[2] * n[2] - 1.0).abs() < 1e-4));
        assert_eq!(p.strips.iter().filter(|x| x.edge != u32::MAX).count(), s.edges().len());
    }
}

#[test]
fn parts_are_clean_and_survive_rounding() {
    let j = Job::new();
    let mut r = Rng::new(33);
    let mut drawn = 0;
    for s in parts() {
        let c = s.check(&j).unwrap();
        assert!(c.is_clean(), "{c:?}");
        for far in [0.0, 100.0, 3000.0, 60_000.0] {
            let t = Transform::turned(Vec3::ZERO, vec3(r.unit(), r.unit(), 1.0), r.unit() * 360.0).then(&Transform::moved(vec3(
                far,
                -far,
                far * 0.5,
            )));
            let s = s
                .transformed(&Transform::scaled(Vec3::splat(if far > 5000.0 { 0.02 } else { 1.0 })))
                .unwrap()
                .transformed(&t)
                .unwrap();
            let m = s.slicer_mesh();
            assert_eq!(m.bad, 0, "at {far}");
            drawn += (m.triangles.len() < s.triangles().len()) as usize;
            // Closed by numbers.
            let mut sides: Vec<(u32, u32)> =
                m.triangles.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).collect();
            sides.sort_unstable();
            assert!(sides.windows(2).all(|w| w[0] != w[1]) && sides.iter().all(|s| sides.binary_search(&(s.1, s.0)).is_ok()));
        }
    }
    assert!(drawn > 0, "{drawn}");
    // A ball pushed into a box as separate shells: they run through each other.
    let two = [cuboid(vec3(5.0, 5.0, 5.0), 1).unwrap(), ball(3.0, D, 1).unwrap()];
    assert!(two[0].distance_to(&two[1]).unwrap().distance == 0.0);
}

#[test]
fn saved_solids_come_back_and_damaged_ones_do_not_hurt() {
    let j = Job::new();
    let mut all = parts();
    all.push(Solid::empty());
    all.push(plate().transformed(&Transform::scaled(vec3(1.0, 2.0, 3.0))).unwrap().transformed(&crooked()).unwrap());
    for s in &all {
        let b = s.to_bytes();
        let t = Solid::from_bytes(&b, &j).unwrap();
        assert_eq!((t.fingerprint(), t.patches()), (s.fingerprint(), s.patches()));
        assert!(Solid::from_bytes(&b[..b.len() - 1], &j).is_err());
    }
    let mut r = Rng::new(35);
    let base: Vec<Vec<u8>> = [all[0].clone(), all[1].clone(), all.last().unwrap().clone()].iter().map(Solid::to_bytes).collect();
    let mut fine = 0;
    for k in 0..60_000 {
        let mut b = base[k % 3].clone();
        for _ in 0..1 + r.below(3) {
            let i = if r.chance(0.5) { r.below(900) } else { r.below(b.len() as u32) } as usize % b.len();
            match r.below(4) {
                0 => b[i] ^= 1 << r.below(8),
                1 => b[i] = r.next() as u8,
                2 => b.truncate(i),
                _ => {
                    let x = [0, u32::MAX, 1 << 31, r.next() as u32][r.below(4) as usize].to_le_bytes();
                    b.iter_mut().skip(i / 4 * 4).zip(x).for_each(|(b, x)| *b = x);
                }
            }
            if b.is_empty() {
                break;
            }
        }
        match Solid::from_bytes_unsummed(&b, &j) {
            Ok(s) => {
                fine += 1;
                if k % 16 == 0 {
                    let _ = (s.faces().len(), s.volume());
                }
            }
            Err(e) => assert!(matches!(e.kind, ErrorKind::BadInput | ErrorKind::TooLarge), "{e}"),
        }
    }
    assert!(fine > 100);
}
