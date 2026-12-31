//! Rounding and beveling edges.

use solidkit::combine::{cut, join};
use solidkit::edit::{Blend, blend, pull, role_along, smooth_chain};
use solidkit::make::{Detail, Extrude, Path2, Region, cone, cuboid, cylinder, extrude};
use solidkit::{Curve3, EdgeId, ErrorKind, Job, Solid, Surface, Transform, Vec3, vec2, vec3};
use std::f64::consts::PI;

const FINE: Detail = Detail { height: 1e-4, angle: 2.0 };

fn crooked(s: &Solid) -> Solid {
    s.transformed(
        &Transform::turned(vec3(1.0, 2.0, 3.0), vec3(1.0, -2.0, 0.7), 37.0).then(&Transform::moved(vec3(11.0, -7.0, 3.0))),
    )
    .unwrap()
}
fn round(s: &Solid, e: &[EdgeId], r: f64) -> solidkit::Result<Solid> {
    blend(s, e, &Blend::Round { radius: r }, FINE, 50, &Job::new())
}
fn bevel(s: &Solid, e: &[EdgeId], d: f64) -> solidkit::Result<Solid> {
    blend(s, e, &Blend::Bevel { distance: d }, FINE, 50, &Job::new())
}
/// Sound, with the wanted volume, and with nothing but exact faces.
fn good(s: &Solid, volume: f64) {
    let c = s.check(&Job::new()).unwrap();
    assert!(c.is_clean(), "{c:?}");
    assert!((s.volume() - volume).abs() < 2e-4 * s.area() + 1e-6 * volume, "{} instead of {volume}", s.volume());
    for f in s.faces() {
        assert!(f.name.step != u32::MAX && f.also.iter().all(|o| o.step != u32::MAX));
    }
    for (t, p) in s.triangles().iter().zip(s.patch_of_triangle()) {
        let f = &s.patches()[*p as usize].surface;
        assert!(!matches!(f, Surface::Free));
        for v in t {
            let d = f.distance(s.positions()[*v as usize]);
            assert!(d < 4.0 * s.tolerance(), "{d} beside {f:?}");
        }
    }
}
fn sound(s: &Solid) -> bool {
    let c = s.check(&Job::new()).unwrap();
    c.crossings + c.contacts + c.misplaced_shells == 0
}
/// Edges for which something holds.
fn edges(s: &Solid, f: impl Fn(&solidkit::Edge) -> bool) -> Vec<EdgeId> {
    (0..s.edges().len() as u32).filter(|&e| f(&s.edges()[e as usize])).collect()
}
fn all(s: &Solid) -> Vec<EdgeId> {
    edges(s, |e| !e.smooth)
}
fn new_faces(s: &Solid) -> usize {
    s.faces().iter().filter(|f| f.name.step == 50).count()
}
fn block() -> Solid {
    cuboid(vec3(20.0, 12.0, 8.0), 1).unwrap()
}
/// An L from above.
fn angle() -> Solid {
    let j = Job::new();
    cut(
        &cuboid(vec3(20.0, 20.0, 8.0), 1).unwrap(),
        &cuboid(vec3(12.0, 12.0, 8.0), 2).unwrap().moved(vec3(8.0, 8.0, 0.0)).unwrap(),
        &j,
    )
    .unwrap()
    .solid
}

#[test]
fn one_edge_of_a_block() {
    for turned in [false, true] {
        let s = if turned { crooked(&block()) } else { block() };
        for e in all(&s) {
            let l = s.edges()[e as usize].length;
            let r = round(&s, &[e], 2.0).unwrap();
            good(&r, 1920.0 - (4.0 - PI) * l);
            assert_eq!((r.faces().len(), new_faces(&r)), (7, 1));
            let f = r.faces().iter().find(|f| f.name.step == 50).unwrap();
            assert!(matches!(f.surface, Surface::Cylinder { radius, .. } if (radius - 2.0).abs() < 1e-9) && !f.hollow);
            let [a, b] = s.edges()[e as usize].faces.map(|f| s.faces()[f as usize].name);
            let o = |n: solidkit::FaceName| solidkit::Origin { step: n.step, role: n.role };
            assert_eq!(f.name.role, role_along(o(b), o(a)));
            let r = bevel(&s, &[e], 2.0).unwrap();
            good(&r, 1920.0 - 2.0 * l);
            assert_eq!((r.faces().len(), r.triangles().len()), (7, 16));
        }
    }
}

#[test]
fn every_edge_of_a_block() {
    let (a, b, c) = (20.0, 12.0, 8.0);
    for turned in [false, true] {
        let s = if turned { crooked(&block()) } else { block() };
        for r in [0.01, 0.5, 2.0, 3.9] {
            let (x, y, z) = (a - 2.0 * r, b - 2.0 * r, c - 2.0 * r);
            let want = x * y * z + 2.0 * r * (x * y + y * z + z * x) + PI * r * r * (x + y + z) + 4.0 / 3.0 * PI * r * r * r;
            let t = round(&s, &all(&s), r).unwrap();
            good(&t, want);
            assert_eq!((t.faces().len(), new_faces(&t)), (26, 20));
            assert_eq!(t.faces().iter().filter(|f| matches!(f.surface, Surface::Sphere { .. })).count(), 8);
            assert!(t.edges().iter().all(|e| e.smooth));
        }
        // Slopes of 45 degrees meet in points.
        let t = bevel(&s, &all(&s), 1.0).unwrap();
        assert_eq!((t.faces().len(), new_faces(&t)), (18, 12));
        assert!(t.check(&Job::new()).unwrap().is_clean());
        let e = round(&s, &all(&s), 4.5).unwrap_err();
        assert!(e.kind == ErrorKind::DoesNotFit, "{e}");
        assert!(e.place.number.is_some_and(|n| n > 3.98 && n <= 4.0), "{e:?}");
    }
}

#[test]
fn round_edges() {
    let j = Job::new();
    let plate = cuboid(vec3(30.0, 30.0, 6.0), 1).unwrap();
    let at = |s: Solid, z: f64| s.moved(vec3(15.0, 15.0, z)).unwrap();
    let d = Detail { height: 1e-3, angle: 4.0 };
    let pin = join(&plate, &at(cylinder(5.0, 14.0, d, 2).unwrap(), 0.0), &j).unwrap().solid;
    let hole = cut(&plate, &at(cylinder(5.0, 14.0, d, 2).unwrap(), 2.0), &j).unwrap().solid;
    let through = cut(&plate, &at(cylinder(5.0, 14.0, d, 2).unwrap(), -2.0), &j).unwrap().solid;
    let r = 1.5;
    // Areas of the corner between square and circle, and how far its middle is from the edge.
    let area = r * r * (1.0 - PI / 4.0);
    let off = (10.0 - 3.0 * PI) / (3.0 * (4.0 - PI)) * r;
    let ring = |radius: f64| 2.0 * PI * radius * area;
    for turned in [false, true] {
        let t = |s: &Solid| if turned { crooked(s) } else { s.clone() };
        let of = |s: &Solid, inner: bool| {
            let l = edges(s, |e| matches!(e.curve, Curve3::Circle { .. }) && e.inner == inner);
            assert_eq!(l.len(), 1);
            l
        };
        let (p, h) = (t(&pin), t(&hole));
        good(&round(&p, &of(&p, false), r).unwrap(), p.volume() - ring(5.0 - off));
        good(&round(&p, &of(&p, true), r).unwrap(), p.volume() + ring(5.0 + off));
        good(&round(&h, &of(&h, false), r).unwrap(), h.volume() - ring(5.0 + off));
        good(&round(&h, &of(&h, true), r).unwrap(), h.volume() + ring(5.0 - off));
        let both = edges(&p, |e| matches!(e.curve, Curve3::Circle { .. }));
        let b = round(&p, &both, r).unwrap();
        good(&b, p.volume() + ring(5.0 + off) - ring(5.0 - off));
        assert!(b.faces().iter().filter(|f| matches!(f.surface, Surface::Torus { .. })).count() == 2);
        let x = t(&through);
        let l = edges(&x, |e| matches!(e.curve, Curve3::Circle { .. }));
        good(&bevel(&x, &l, 1.0).unwrap(), x.volume() - 2.0 * PI * (5.0 + 1.0 / 3.0));
        // Half a ball on top of the pin, and too much.
        let top = round(&p, &of(&p, false), 5.0).unwrap();
        good(&top, p.volume() - PI * 25.0 * 5.0 + 2.0 / 3.0 * PI * 125.0);
        let e = round(&p, &of(&p, false), 5.5).unwrap_err();
        assert!(e.kind == ErrorKind::DoesNotFit && e.place.number == Some(5.0), "{e:?}");
        let e = round(&h, &of(&h, false), 11.0).unwrap_err();
        assert!(e.kind == ErrorKind::DoesNotFit && e.place.number.is_some_and(|n| n > 3.99 && n <= 4.0), "{e:?}");
    }
}

#[test]
fn chains_run_around_corners() {
    let s = block();
    let up = edges(&s, |e| {
        let [a, z] = [e.corners[0], e.corners[1]].map(|v| s.positions()[v as usize]);
        (a - z).cross(Vec3::Z).length() < 1e-9
    });
    let s = round(&s, &up, 3.0).unwrap();
    good(&s, 1920.0 - (4.0 - PI) * 9.0 * 8.0);
    let rim = edges(&s, |e| !e.smooth && e.center.z > 7.9);
    assert_eq!(rim.len(), 8);
    // One is enough: the others follow.
    assert_eq!(smooth_chain(&s, &rim[..1]), rim);
    let e = round(&s, &rim[3..4], 3.5).unwrap_err();
    assert!(e.kind == ErrorKind::DoesNotFit && e.place.number == Some(3.0), "{e:?}");
    for r in [1.0, 2.5, 3.0] {
        let t = round(&s, &rim[3..4], r).unwrap();
        // Slices of a rounded rectangle, from the top of the rounding.
        let n = 20000;
        let cap: f64 = (0..n)
            .map(|i| {
                let z = (i as f64 + 0.5) / n as f64 * r;
                let off = r - (r * r - z * z).sqrt();
                // Moved inward by `off`; the corner radius shrinks and stays zero.
                let (x, y, c) = (20.0 - 2.0 * off, 12.0 - 2.0 * off, (3.0 - off).max(0.0));
                (x * y - (4.0 - PI) * c * c) * r / n as f64
            })
            .sum();
        let full = (240.0 - (4.0 - PI) * 9.0) * r;
        good(&t, s.volume() - full + cap);
    }
}

#[test]
fn inner_corners() {
    let (r, len) = (2.0, 80.0);
    for turned in [false, true] {
        let s = if turned { crooked(&angle()) } else { angle() };
        let area = r * r * (1.0 - PI / 4.0);
        let base = s.edges().iter().map(|e| e.length).sum::<f64>();
        assert!((base - 2.0 * len - 6.0 * 8.0).abs() < 1e-9);
        // The rim of one side: five outer corners and an inner one.
        let f = s.faces().iter().position(|f| f.loops[0].len() == 6).unwrap() as u32;
        let rim = edges(&s, |e| e.faces.contains(&f));
        assert_eq!(rim.len(), 6);
        // A frame of slices, cut at 45 degrees: shorter by the way of the middle of the slice at outer corners.
        let off = (10.0 - 3.0 * PI) / (3.0 * (4.0 - PI)) * r;
        let t = round(&s, &rim, r).unwrap();
        good(&t, s.volume() - area * (len - (5.0 - 1.0) * 2.0 * off));
        assert_eq!(new_faces(&t), 6);
        let t = bevel(&s, &rim, r).unwrap();
        good(&t, s.volume() - r * r / 2.0 * (len - 4.0 * 2.0 * r / 3.0));
        // All edges beveled: the slope goes on around the one in the inner corner.
        let t = bevel(&s, &all(&s), 1.0).unwrap();
        assert!(sound(&t));
        assert_eq!(new_faces(&t), 18 + 2);
        // Everything at once: first the inner edge, then what goes around it.
        let t = round(&s, &all(&s), r).unwrap();
        assert!(t.edges().iter().all(|e| e.smooth) && t.check(&Job::new()).unwrap().is_clean());
        assert_eq!(t.faces().iter().filter(|f| matches!(f.surface, Surface::Torus { .. })).count(), 2);
        assert_eq!(t.faces().iter().filter(|f| matches!(f.surface, Surface::Sphere { .. })).count(), 10);
    }
}

#[test]
fn a_block_on_a_plate() {
    let j = Job::new();
    let s = cuboid(vec3(40.0, 40.0, 6.0), 1).unwrap();
    let t = cuboid(vec3(16.0, 12.0, 10.0), 2).unwrap().moved(vec3(10.0, 10.0, 6.0)).unwrap();
    let s = join(&s, &t, &j).unwrap().solid;
    let foot = edges(&s, |e| e.inner);
    assert_eq!(foot.len(), 4);
    for turned in [false, true] {
        let s = if turned { crooked(&s) } else { s.clone() };
        let foot = edges(&s, |e| e.inner);
        let r = 2.0;
        let area = r * r * (1.0 - PI / 4.0);
        let off = (10.0 - 3.0 * PI) / (3.0 * (4.0 - PI)) * r;
        good(&round(&s, &foot, r).unwrap(), s.volume() + area * (56.0 + 4.0 * 2.0 * off));
        let t = round(&s, &all(&s), r).unwrap();
        assert!(t.edges().iter().all(|e| e.smooth) && t.check(&j).unwrap().is_clean());
        // The foot reaches to the edge of the plate at 10 mm.
        let e = round(&s, &foot, 11.0).unwrap_err();
        assert!(e.kind == ErrorKind::DoesNotFit && e.place.number.is_some_and(|n| n > 9.95 && n <= 10.0), "{e:?}");
    }
}

#[test]
fn ends_and_crossings() {
    let j = Job::new();
    // A step that ends at a wall.
    let s = join(
        &cuboid(vec3(30.0, 10.0, 5.0), 1).unwrap(),
        &cuboid(vec3(8.0, 20.0, 15.0), 2).unwrap().moved(vec3(-8.0, -5.0, 0.0)).unwrap(),
        &j,
    )
    .unwrap()
    .solid;
    let e = edges(&s, |e| (e.center - vec3(15.0, 0.0, 5.0)).length() < 1e-9);
    good(&round(&s, &e, 2.0).unwrap(), s.volume() - (4.0 - PI) * 30.0);
    // A hole through the edge of a block, and one beside it that is cut.
    let s = block();
    let pin = |x: f64, y: f64| cylinder(1.5, 20.0, FINE, 3).unwrap().moved(vec3(x, y, -5.0)).unwrap();
    let s = cut(&cut(&s, &pin(6.0, 1.0), &j).unwrap().solid, &pin(14.0, 3.0), &j).unwrap().solid;
    let e = edges(&s, |e| matches!(e.curve, Curve3::Line) && e.center.z > 7.9 && e.center.y < 1e-9);
    assert_eq!(e.len(), 2);
    let t = round(&s, &e, 2.5).unwrap();
    assert!(t.volume() < s.volume() - 10.0, "{} {}", t.volume(), s.volume());
    assert!(sound(&t));
    // A pin beside the edge is in the way.
    let s = join(&block(), &pin(14.0, 3.0).moved(vec3(0.0, 0.0, 7.0)).unwrap(), &j).unwrap().solid;
    let e = edges(&s, |e| (e.center - vec3(10.0, 0.0, 8.0)).length() < 1e-9);
    let x = round(&s, &e, 2.5).unwrap_err();
    assert!(x.kind == ErrorKind::DoesNotFit && x.place.number.is_some_and(|n| n > 1.49 && n <= 1.5), "{x:?}");
}

#[test]
fn slanted_walls_and_uneven_bevels() {
    let j = Job::new();
    let l = [vec2(0.0, 0.0), vec2(20.0, 0.0), vec2(26.0, 9.0), vec2(8.0, 14.0), vec2(-3.0, 6.0)];
    let region = Region::new(vec![Path2::polygon(&l)]);
    let s = extrude(&region, &Extrude { height: 7.0, taper: 0.0, twist: 0.0 }, FINE, 1, &j).unwrap();
    for r in [0.3, 1.5] {
        let t = round(&s, &all(&s), r).unwrap();
        assert!(t.edges().iter().all(|e| e.smooth) && t.check(&j).unwrap().is_clean());
        assert_eq!(new_faces(&t), 15 + 10);
    }
    let top = s.faces().iter().position(|f| f.center.z > 6.9).unwrap() as u32;
    let rim = edges(&s, |e| e.faces.contains(&top));
    let how = Blend::BevelUneven { face: top, distance: 2.0, other: 1.0 };
    let t = blend(&s, &rim, &how, FINE, 50, &j).unwrap();
    assert!(t.check(&j).unwrap().is_clean());
    let n = t.faces().iter().find(|f| f.center.z > 6.99).unwrap();
    // The top has become smaller by 2 mm on each side.
    assert!(n.loops[0].iter().all(|e| {
        let c = t.edges()[e.0 as usize].center;
        s.distance_from_surface(c).is_some_and(|d| d.0 < 1e-9)
    }));
}

/// Pulling a face beside roundings gives the same as rounding the pulled part.
#[test]
fn roundings_come_along() {
    let j = Job::new();
    let same = |a: &Solid, b: &Solid| {
        assert!(sound(a) && (a.volume() - b.volume()).abs() < 1e-7 * b.volume(), "{} {}", a.volume(), b.volume());
        assert_eq!((a.faces().len(), a.edges().len()), (b.faces().len(), b.edges().len()));
        let c = a.center_of_mass() - b.center_of_mass();
        assert!(c.length() < 1e-6);
        for (t, p) in a.triangles().iter().zip(a.patch_of_triangle()) {
            let f = &a.patches()[*p as usize].surface;
            assert!(t.iter().all(|&v| f.distance(a.positions()[v as usize]) < 4.0 * a.tolerance()));
        }
    };
    let top = |s: &Solid| s.faces().iter().position(|f| f.name.step == 1 && f.name.role == 1).unwrap() as u32;
    let right = |s: &Solid| s.faces().iter().position(|f| f.name.step == 1 && f.name.role == 3).unwrap() as u32;
    // A block with all, some, or one of its edges round.
    for part in 0..4 {
        let of = |s: &Solid| {
            edges(s, |e| match part {
                0 => true,
                1 => e.center.z > s.bounds().max.z - 1e-9,
                2 => e.center.z > s.bounds().max.z - 1e-9 && e.center.y < 1e-9,
                _ => e.center.x > 19.9 || e.center.z > s.bounds().max.z - 1e-9,
            })
        };
        let s = block();
        let r = round(&s, &of(&s), 2.0).unwrap();
        for by in [3.0, 0.25, -1.0, -3.5] {
            let want = {
                let t = cuboid(vec3(20.0, 12.0, 8.0 + by), 1).unwrap();
                round(&t, &of(&t), 2.0).unwrap()
            };
            let is = pull(&r, top(&r), by, 9, &j).unwrap();
            same(&is, &want);
            // Back again: as if nothing had happened.
            same(&pull(&is, top(&is), -by, 9, &j).unwrap(), &r);
            let turned = crooked(&r);
            same(&pull(&turned, top(&turned), by, 9, &j).unwrap(), &crooked(&want));
        }
        if part == 0 {
            let t = cuboid(vec3(27.0, 12.0, 8.0), 1).unwrap();
            same(&pull(&r, right(&r), 7.0, 9, &j).unwrap(), &round(&t, &all(&t), 2.0).unwrap());
        }
    }
    // Slanted walls: the roundings move along them.
    let l = [vec2(0.0, 0.0), vec2(20.0, 0.0), vec2(26.0, 9.0), vec2(8.0, 14.0), vec2(-3.0, 6.0)];
    let make = |h: f64, taper: f64| {
        let base = Region::new(vec![Path2::polygon(&l)]);
        extrude(&base, &Extrude { height: h, taper, twist: 0.0 }, FINE, 1, &j).unwrap()
    };
    let (s, t) = (make(7.0, 8.0), make(9.0, 8.0));
    let rim = |s: &Solid| {
        let f = top(s);
        edges(s, |e| e.faces.contains(&f))
    };
    same(&pull(&round(&s, &rim(&s), 1.5).unwrap(), 1, 2.0, 9, &j).unwrap(), &round(&t, &rim(&t), 1.5).unwrap());
    // A pin with a round rim and a round foot, longer and shorter; and its plate thicker.
    let d = Detail { height: 1e-3, angle: 5.0 };
    let make = |high: f64, plate: f64| {
        let p = cuboid(vec3(30.0, 30.0, plate), 1).unwrap().moved(vec3(0.0, 0.0, 6.0 - plate)).unwrap();
        let c = cylinder(5.0, high + plate, d, 2).unwrap().moved(vec3(15.0, 15.0, 6.0 - plate)).unwrap();
        let s = join(&p, &c, &j).unwrap().solid;
        let e = edges(&s, |e| matches!(e.curve, Curve3::Circle { .. }) && e.center.z > 5.0);
        assert_eq!(e.len(), 2);
        blend(&s, &e, &Blend::Round { radius: 1.5 }, d, 50, &j).unwrap()
    };
    let s = make(8.0, 6.0);
    let pin = s.faces().iter().position(|f| f.name.step == 2 && f.center.z > 13.9).unwrap() as u32;
    same(&pull(&s, pin, 3.0, 9, &j).unwrap(), &make(11.0, 6.0));
    same(&pull(&s, pin, -4.5, 9, &j).unwrap(), &make(3.5, 6.0));
    let plate = s
        .faces()
        .iter()
        .position(|f| f.name.step == 1 && matches!(f.surface, Surface::Plane { normal, .. } if normal.z > 0.5))
        .unwrap();
    let up = pull(&s, plate as u32, 2.0, 9, &j).unwrap();
    let want = make(6.0, 8.0).moved(vec3(0.0, 0.0, 2.0)).unwrap();
    assert!(sound(&up) && (up.volume() - want.volume()).abs() < 1e-6 * want.volume(), "{} {}", up.volume(), want.volume());
}

/// Exactly half of a narrow side on both of its edges, and right below.
#[test]
fn both_edges_of_a_narrow_side() {
    let s = cuboid(vec3(30.0, 20.0, 6.0), 1).unwrap();
    let e = edges(&s, |e| e.center.x > 29.9 && (e.center.y - 10.0).abs() < 1e-9);
    assert_eq!(e.len(), 2);
    good(&round(&s, &e, 2.99).unwrap(), 3600.0 - 2.0 * (1.0 - PI / 4.0) * 2.99 * 2.99 * 20.0);
    let t = round(&s, &e, 3.0).unwrap();
    good(&t, 3600.0 - 2.0 * (1.0 - PI / 4.0) * 9.0 * 20.0);
    assert_eq!((t.faces().len(), new_faces(&t)), (6, 1));
    let x = round(&s, &e, 3.2).unwrap_err();
    assert!(x.kind == ErrorKind::DoesNotFit && x.place.number == Some(3.0), "{x:?}");
    // All edges, up to a stadium, a pebble and a ball.
    let flat = edges(&s, |e| (e.center.z - 3.0).abs() > 1.0);
    let (x, y) = (24.0, 14.0);
    good(&round(&s, &all(&s), 3.0).unwrap(), 6.0 * x * y + PI * 9.0 * (x + y) + 4.0 / 3.0 * PI * 27.0);
    assert_eq!(round(&s, &flat, 3.0).unwrap().faces().len(), 6);
    let cube = cuboid(vec3(10.0, 10.0, 10.0), 1).unwrap();
    for c in [cube.clone(), crooked(&cube)] {
        let t = round(&c, &all(&c), 5.0).unwrap();
        good(&t, 4.0 / 3.0 * PI * 125.0);
        assert!(t.faces().iter().all(|f| matches!(f.surface, Surface::Sphere { .. })));
    }
}

/// Step by step, in any order: upright edges first or last, a bevel beside a rounding, a rounding after a cut.
#[test]
fn one_after_the_other() {
    let j = Job::new();
    let s = block();
    let up = |s: &Solid| {
        edges(s, |e| {
            let [a, z] = [e.corners[0], e.corners[e.corners.len() - 1]].map(|v| s.positions()[v as usize]);
            !e.smooth && matches!(e.curve, Curve3::Line) && (a - z).cross(Vec3::Z).length() < 1e-9
        })
    };
    let top = |s: &Solid| edges(s, |e| !e.smooth && e.corners.iter().all(|&v| s.positions()[v as usize].z > 7.999));
    for (a, b) in [(2.0, 1.0), (1.0, 2.0), (1.5, 1.5)] {
        let first = round(&s, &up(&s), a).unwrap();
        for how in [round, bevel] {
            match how(&first, &top(&first), b) {
                Ok(t) => assert!(b <= a && sound(&t) && t.volume() < first.volume()),
                // It cannot go around a corner that is rounder than itself.
                Err(e) => assert!(b > a && e.kind == ErrorKind::DoesNotFit && e.place.number == Some(a), "{e:?}"),
            }
        }
        // The other way around the upright edges end in the mitre of two roundings.
        let first = round(&s, &top(&s), b).unwrap();
        assert_eq!(up(&first).len(), 4);
        let t = round(&first, &up(&first), a).unwrap_or_else(|e| panic!("{a} {b}: {e:?}"));
        assert!(sound(&t) && t.volume() < first.volume());
    }
    // Cut through a rounded edge: the rest of it is still a rounding, and the new edges can be beveled where they are straight.
    let r = round(&s, &all(&s), 2.0).unwrap();
    let t = cut(&r, &cuboid(vec3(6.0, 30.0, 4.0), 5).unwrap().moved(vec3(7.0, -5.0, 5.0)).unwrap(), &j).unwrap().solid;
    let inner = edges(&t, |e| e.inner && matches!(e.curve, Curve3::Line));
    assert_eq!(inner.len(), 2);
    let t = round(&t, &inner, 1.0).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(sound(&t));
}
/// The radius that reaches just to the middle of the bottom: what is left of it is a speck or nothing, never triangles without
/// area.
#[test]
fn the_foot_of_a_cone() {
    let j = Job::new();
    for at in [vec3(0.0, 0.0, 0.0), vec3(125.0, 125.0, 0.0)] {
        let s = cone(10.0, 0.0, 20.0, Detail::DRAG, 1).unwrap().moved(at).unwrap();
        for r in [6.0, 6.178, 6.179, 6.18, 6.1802, 6.1803, 6.18033, 6.18034] {
            let x = round(&s, &all(&s), r).unwrap();
            let c = x.check(&j).unwrap();
            assert!(c.is_clean(), "radius {r}: {c:?}");
            // Rounded, the bottom keeps this radius.
            let left = 10.0 - r / 0.618_033_988_75;
            assert_eq!(
                x.faces().len(),
                if left > 0.002 {
                    3
                } else if left > 2e-4 {
                    x.faces().len()
                } else {
                    2
                },
                "radius {r}"
            );
        }
        assert_eq!(round(&s, &all(&s), 6.2).unwrap_err().kind, ErrorKind::DoesNotFit);
    }
}
