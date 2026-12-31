use super::*;
use crate::combine::{common, cut, join};
use crate::rng::Rng;
use crate::{ErrorKind, Job, Solid, Surface, Transform, Vec2, Vec3, vec2, vec3};
use std::f64::consts::{PI, TAU};

const D: Detail = Detail { height: 0.02, angle: 15.0 };

/// Corners lie on the surface of their patch, and triangles look the same way as the surface.
/// Corners where curves cross may be off by the height that `Detail` allows if there is no room to move them. Returns how
/// many triangles have such a corner.
fn on_surfaces(s: &Solid, height: f64) -> usize {
    let mut off = 0;
    for (t, c) in s.triangles().iter().enumerate() {
        let f = &s.patches()[s.patch_of_triangle()[t] as usize].surface;
        let p = c.map(|v| s.positions()[v as usize]);
        let d = p.iter().map(|&p| f.distance(p)).fold(0.0, f64::max);
        assert!(d < height * 1.5 + 1e-6 + s.tolerance(), "{f:?} {p:?} {d}");
        off += (d > 1e-6 + s.tolerance()) as usize;
        let mid = (p[0] + p[1] + p[2]) * (1.0 / 3.0);
        // Surfaces bent both ways are missed twice.
        assert!(f.distance(mid) < height * 2.0 + 1e-6, "{f:?}: {}", f.distance(mid));
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        if n.length() > 1e-6
            && let Surface::Plane { normal, .. } = f
        {
            assert!(n.unit().dot(*normal) > 0.999, "{f:?} {n:?}");
        }
    }
    off
}

/// Is p inside, straight from the rule, with a fine polygon in place of the curves?
fn inside(r: &Region, p: Vec2) -> bool {
    let mut w = 0;
    for path in &r.paths {
        let mut at = path.start;
        for s in &path.segments {
            let c = match s.kind {
                SegmentKind::Line => crate::curve::Curve2::Line { a: at, b: s.to },
                SegmentKind::Arc { bulge } => crate::curve::Curve2::arc(at, s.to, bulge),
                SegmentKind::Quad { c } => crate::curve::Curve2::Quad { a: at, c, b: s.to },
                SegmentKind::Cubic { c1, c2 } => crate::curve::Curve2::Cubic { a: at, c1, c2, b: s.to },
            };
            let n = if s.kind == SegmentKind::Line { 1 } else { 64 };
            for k in 0..n {
                let (a, b) = (c.at(k as f64 / n as f64), c.at((k + 1) as f64 / n as f64));
                if (a.y > p.y) != (b.y > p.y) && (b - a).cross(p - a) * (b.y - a.y) > 0.0 {
                    w += if b.y > a.y { 1 } else { -1 };
                }
            }
            at = s.to;
        }
    }
    if r.rule == FillRule::EvenOdd { w % 2 != 0 } else { w != 0 }
}

fn wild(r: &mut Rng) -> Region {
    let grid = r.chance(0.6);
    let point =
        |r: &mut Rng| if grid { vec2(r.below(9) as f64, r.below(9) as f64) } else { vec2(r.range(0.0, 9.0), r.range(0.0, 9.0)) };
    let mut paths = Vec::new();
    for _ in 0..1 + r.below(4) {
        paths.push(match r.below(4) {
            0 => Path2::circle(point(r), 1.0 + r.below(3) as f64),
            1 => {
                let (a, b) = (point(r), point(r));
                Path2::rectangle(vec2(a.x.min(b.x), a.y.min(b.y)), vec2(a.x.max(b.x) + 1.0, a.y.max(b.y) + 1.0))
            }
            _ => {
                let start = point(r);
                let mut p = Path2::new(start);
                let n = 2 + r.below(5);
                for k in 0..=n {
                    let to = if k == n { start } else { point(r) };
                    let kind = match r.below(6) {
                        0 => SegmentKind::Arc { bulge: [1.0, -1.0, 0.5, -0.2][r.below(4) as usize] },
                        1 => SegmentKind::Quad { c: point(r) },
                        2 => SegmentKind::Cubic { c1: point(r), c2: point(r) },
                        _ => SegmentKind::Line,
                    };
                    p = p.to(to, kind);
                }
                p
            }
        });
    }
    Region { paths, rule: if r.chance(0.5) { FillRule::EvenOdd } else { FillRule::NonZero } }
}

#[test]
fn any_outline_becomes_the_area_of_its_rule() {
    let (mut made, mut checked, mut off, mut total) = (0, 0, 0, 0);
    for seed in 0..2000 {
        let mut r = Rng::new(seed);
        let g = wild(&mut r);
        let j = Job::new();
        let s = match extrude(&g, &Extrude::straight(2.0), D, 1, &j) {
            Ok(s) => s,
            Err(e) => {
                assert_eq!(e.kind, ErrorKind::BadInput, "seed {seed}: {e}");
                continue;
            }
        };
        made += 1;
        total += s.triangles().len();
        off += on_surfaces(&s, D.height);
        let area = g.area(D, &j).unwrap();
        assert!((s.volume() - 2.0 * area).abs() < 1e-6 * area.max(1.0), "seed {seed}");
        for _ in 0..40 {
            let p = vec2(r.range(-1.0, 12.0), r.range(-1.0, 12.0));
            // Not right at a border.
            let e = 0.03;
            let want = inside(&g, p);
            if (0..8).all(|k| inside(&g, p + vec2((k as f64 * PI / 4.0).cos(), (k as f64 * PI / 4.0).sin()) * e) == want) {
                checked += 1;
                assert_eq!(s.0.winding(vec3(p.x, p.y, 1.0)), want as i32, "seed {seed} at {p:?}");
            }
        }
    }
    assert!(made > 1800 && checked > 60_000, "{made} {checked}");
    assert!(off * 50 < total, "{off} of {total} triangles have a corner beside their surface");
}

#[test]
fn the_start_and_the_order_do_not_matter() {
    let a = [vec2(0.0, 0.0), vec2(10.0, 0.0), vec2(10.0, 10.0), vec2(0.0, 10.0)];
    let area = |r: Region| r.area(D, &Job::new()).unwrap();
    let c = Path2::circle(vec2(9.0, 9.0), 3.0);
    let want = area(Region { paths: vec![Path2::polygon(&a), c.clone()], rule: FillRule::NonZero });
    for k in 0..4 {
        let b: Vec<Vec2> = (0..4).map(|i| a[(i + k) % 4]).collect();
        let got = area(Region { paths: vec![c.clone(), Path2::polygon(&b)], rule: FillRule::NonZero });
        assert!((got - want).abs() < 1e-9);
    }
}

#[test]
fn faces_of_an_extrusion() {
    let j = Job::new();
    // A slot: two lines, two half circles.
    let p = Path2::new(vec2(0.0, 0.0))
        .line(vec2(10.0, 0.0))
        .id(7)
        .arc(vec2(10.0, 4.0), 1.0)
        .id(8)
        .line(vec2(0.0, 4.0))
        .id(9)
        .arc(vec2(0.0, 0.0), 1.0)
        .id(10);
    let s = extrude(&Region::new(vec![p]), &Extrude::straight(3.0), D, 5, &j).unwrap();
    let roles: Vec<u32> = s.patches().iter().map(|p| p.origin.role).collect();
    assert_eq!(roles, [0, 1, 7, 8, 9, 10]);
    assert_eq!(s.patches()[3].surface, Surface::Cylinder { origin: vec3(10.0, 2.0, 0.0), axis: Vec3::Z, radius: 2.0 });
    // A circle is one face, with the same facets as a cylinder.
    let c = extrude(&Region::new(vec![Path2::circle(vec2(0.0, 0.0), 5.0)]), &Extrude::straight(3.0), D, 5, &j).unwrap();
    assert_eq!(c.patches().len(), 3);
    let k = cylinder(5.0, 3.0, D, 1).unwrap();
    assert_eq!(c.triangles().len(), k.triangles().len());
    assert!((c.volume() - k.volume()).abs() < 1e-9 && cut(&c, &k, &j).unwrap().solid.is_empty());
    // Tapered: a cone, up to its tip and no further.
    let lean = 45f64;
    let t = |taper, height| {
        extrude(&Region::new(vec![Path2::circle(vec2(1.0, 2.0), 5.0)]), &Extrude { height, taper, twist: 0.0 }, D, 5, &j)
    };
    let tip = t(lean, 5.0).unwrap();
    assert!((tip.volume() / (PI * 125.0 / 3.0) - 1.0).abs() < 0.01 && tip.patches().len() == 2, "{}", tip.volume());
    on_surfaces(&tip, D.height);
    let e = t(lean, 7.0).unwrap_err();
    assert_eq!(e.kind, ErrorKind::DoesNotFit);
    assert!((e.place.number.unwrap() - (5.0f64 / 7.0).atan().to_degrees()).abs() < 0.01);
    on_surfaces(&t(-20.0, 7.0).unwrap(), D.height);
}

#[test]
fn taper_against_a_formula_and_twist_against_the_area() {
    let j = Job::new();
    let sq =
        Region::new(vec![Path2::rectangle(vec2(0.0, 0.0), vec2(20.0, 10.0)), Path2::rectangle(vec2(4.0, 4.0), vec2(8.0, 6.0))]);
    for taper in [-10.0, -5.0, 0.0, 5.0, 10.0] {
        let s = extrude(&sq, &Extrude { height: 4.0, taper, twist: 0.0 }, D, 1, &j).unwrap();
        on_surfaces(&s, 0.0);
        let k = f64::tan(f64::to_radians(taper));
        let f = |z: f64| (20.0 - 2.0 * k * z) * (10.0 - 2.0 * k * z) - (4.0 + 2.0 * k * z) * (2.0 + 2.0 * k * z);
        // Simpson's rule is exact for squares.
        let want = 4.0 / 6.0 * (f(0.0) + 4.0 * f(2.0) + f(4.0));
        assert!((s.volume() - want).abs() < 1e-6, "{taper}: {} {want}", s.volume());
    }
    for twist in [30.0, -90.0, 720.0] {
        let s = extrude(&sq, &Extrude { height: 40.0, taper: 0.0, twist }, Detail::FINE, 1, &j).unwrap();
        on_surfaces(&s, 0.02);
        assert!((s.volume() / (192.0 * 40.0) - 1.0).abs() < 2e-3, "{twist}: {}", s.volume());
    }
}

#[test]
fn revolving_follows_pappus() {
    let j = Job::new();
    let (mut made, mut off, mut total) = (0, 0, 0);
    for seed in 0..500 {
        let mut r = Rng::new(seed ^ 77);
        let mut g = wild(&mut r);
        g.rule = FillRule::NonZero;
        let s = match revolve(&g, 360.0, D, 1, &j) {
            Ok(s) => s,
            // Arcs can bulge over the axis.
            Err(e) => {
                assert_eq!(e.kind, ErrorKind::BadInput, "seed {seed}: {e}");
                continue;
            }
        };
        made += 1;
        total += s.triangles().len();
        off += on_surfaces(&s, D.height);
        // Volume = area times the way of its center; both from the flat solid.
        let flat = extrude(&g, &Extrude::straight(1.0), D, 1, &j).unwrap_or_else(|e| panic!("SEE seed {seed}: {e}"));
        let flat = flat.mass();
        let n = {
            let b = s.bounds();
            D.around(b.max.x) as f64
        };
        let want = flat.volume * flat.center.x * n * (TAU / n).sin();
        assert!((s.volume() - want).abs() < 1e-5 * want.max(1.0), "seed {seed}: {} {want}", s.volume());
        let part = [40.0, 90.0, 180.0, 300.0][r.below(4) as usize];
        let q = revolve(&g, part, D, 1, &j).unwrap_or_else(|e| {
            panic!(
                "seed {seed} {part}: {e} {:?}",
                g.clean(D, 0.0, &j).unwrap().pieces.iter().map(|p| (p.at, p.next)).collect::<Vec<_>>()
            )
        });
        on_surfaces(&q, D.height);
        assert!((q.volume() / s.volume() - part / 360.0).abs() < 2e-2, "seed {seed} {part}");
    }
    assert!(made > 300, "{made}");
    assert!(off * 50 < total, "{off} of {total} triangles have a corner beside their surface");
}

#[test]
fn kinds_of_revolved_faces() {
    let j = Job::new();
    let half = Path2::new(vec2(0.0, -5.0)).arc(vec2(0.0, 5.0), 1.0).line(vec2(0.0, -5.0));
    let s = revolve(&Region::new(vec![half]), 360.0, D, 1, &j).unwrap();
    assert!(matches!(s.patches(), [p] if matches!(p.surface, Surface::Sphere { radius, .. } if (radius - 5.0).abs() < 1e-12)));
    let s = revolve(&Region::new(vec![Path2::circle(vec2(9.0, 1.0), 2.0)]), 360.0, D, 1, &j).unwrap();
    assert!(
        matches!(s.patches(), [p] if matches!(p.surface, Surface::Torus { major, minor, .. } if major == 9.0 && minor == 2.0))
    );
    let s = revolve(
        &Region::new(vec![Path2::polygon(&[vec2(0.0, 0.0), vec2(4.0, 0.0), vec2(4.0, 3.0), vec2(0.0, 7.0)])]),
        360.0,
        D,
        1,
        &j,
    )
    .unwrap();
    let kinds: Vec<crate::Kind> = s.patches().iter().map(|p| p.surface.kind()).collect();
    assert_eq!(kinds, [crate::Kind::Plane, crate::Kind::Cylinder, crate::Kind::Cone]);
    assert!(revolve(&Region::new(vec![Path2::circle(vec2(1.0, 1.0), 2.0)]), 360.0, D, 1, &j).is_err());
}

#[test]
fn screw_holes() {
    let j = Job::new();
    let plate = cuboid(vec3(40.0, 40.0, 10.0), 1).unwrap().moved(vec3(-20.0, -20.0, -10.0)).unwrap();
    let base = Hole { radius: 2.0, depth: 6.0, tip_angle: 118.0, countersink: None, counterbore: None };
    let sink = Hole { countersink: Some((4.0, 90.0)), ..base };
    let bore = Hole { counterbore: Some((4.0, 3.0)), tip_angle: 0.0, ..base };
    for (h, want) in [
        (base, PI * 4.0 * (6.0 + 2.0 / 59f64.to_radians().tan() / 3.0)),
        (sink, PI * 4.0 * (4.0 + 2.0 / 59f64.to_radians().tan() / 3.0) + PI * 2.0 * (16.0 + 8.0 + 4.0) / 3.0),
        (bore, PI * (4.0 * 3.0 + 16.0 * 3.0)),
    ] {
        let c = hole(&h, 1.0, Detail::FINE, 2, &j).unwrap();
        let s = cut(&plate, &c, &j).unwrap().solid;
        let gone = plate.volume() - s.volume();
        assert!((gone / want - 1.0).abs() < 0.01, "{h:?}: {gone} {want}");
        let t = Transform::turned(vec3(3.0, 1.0, 2.0), vec3(1.0, 2.0, 3.0), 40.0);
        let turned = cut(&plate.transformed(&t).unwrap(), &c.transformed(&t).unwrap(), &j).unwrap().solid;
        assert_eq!(turned.triangles().len(), s.triangles().len());
    }
    assert!(hole(&Hole { counterbore: Some((1.0, 3.0)), ..base }, 1.0, D, 2, &j).is_err());
}

#[test]
fn letters_cut_into_a_plate() {
    let j = Job::new();
    // An "o", an "e"-like shape and an "x" of two crossing bars, with curves as in fonts.
    let o = |c: Vec2, r: f64, s: f64| {
        let k = |x: f64, y: f64| c + vec2(x * s, y) * r;
        Path2::new(k(1.0, 0.0))
            .to(k(0.0, 1.0), SegmentKind::Quad { c: k(1.0, 1.0) })
            .to(k(-1.0, 0.0), SegmentKind::Quad { c: k(-1.0, 1.0) })
            .to(k(0.0, -1.0), SegmentKind::Quad { c: k(-1.0, -1.0) })
            .to(k(1.0, 0.0), SegmentKind::Quad { c: k(1.0, -1.0) })
    };
    let mut paths = Vec::new();
    for i in 0..300 {
        let c = vec2((i % 30) as f64 * 6.0, (i / 30) as f64 * 8.0);
        if i % 2 == 0 {
            paths.extend([o(c, 2.5, 1.0), o(c, 1.8, -1.0)]);
        } else {
            let bar = |a: Vec2, b: Vec2| Path2::polygon(&[c + a, c + a + vec2(1.0, 0.0), c + b + vec2(1.0, 0.0), c + b]);
            paths.extend([bar(vec2(-2.0, -2.5), vec2(1.0, 2.5)), bar(vec2(1.0, -2.5), vec2(-2.0, 2.5))]);
        }
    }
    let r = Region { paths, rule: FillRule::NonZero };
    let t = std::time::Instant::now();
    let text = extrude(&r, &Extrude::straight(1.0), Detail::NORMAL, 3, &j).unwrap();
    println!("300 letters: {:?}, {} triangles", t.elapsed(), text.triangles().len());
    assert_eq!(text.pieces().len(), 300);
    let plate = cuboid(vec3(200.0, 100.0, 3.0), 1).unwrap().moved(vec3(-10.0, -10.0, -2.0)).unwrap();
    let s = cut(&plate, &text, &j).unwrap().solid;
    assert!((plate.volume() - s.volume() - text.volume()).abs() < 1e-3);
    assert!((join(&s, &text, &j).unwrap().solid.volume() - plate.volume()).abs() < 1e-3);
    assert!(common(&s, &text, &j).unwrap().solid.volume().abs() < 1e-3);
}

#[test]
fn nonsense_is_refused() {
    let j = Job::new();
    let e = |r: Region| extrude(&r, &Extrude::straight(1.0), D, 1, &j).unwrap_err().kind;
    assert_eq!(e(Region::default()), ErrorKind::BadInput);
    assert_eq!(e(Region::new(vec![Path2::polygon(&[vec2(0.0, 0.0), vec2(1.0, 0.0)])])), ErrorKind::BadInput);
    assert_eq!(e(Region::new(vec![Path2::new(vec2(0.0, 0.0)).line(vec2(5.0, 0.0)).line(vec2(5.0, 5.0))])), ErrorKind::BadInput);
    for bad in [f64::NAN, f64::INFINITY, 1e30] {
        assert_eq!(e(Region::new(vec![Path2::polygon(&[vec2(0.0, bad), vec2(1.0, 0.0), vec2(1.0, 1.0)])])), ErrorKind::BadInput);
        assert_eq!(
            e(Region::new(vec![Path2::new(vec2(0.0, 0.0)).arc(vec2(1.0, 0.0), bad).line(vec2(0.0, 0.0))])),
            ErrorKind::BadInput
        );
    }
    let ok = Region::new(vec![Path2::circle(vec2(0.0, 0.0), 1.0)]);
    for h in [0.0, -1.0, f64::NAN, 1e9] {
        assert!(extrude(&ok, &Extrude::straight(h), D, 1, &j).is_err());
    }
}

/// Corners between lines and curves move along the curve and swallow the points on it.
#[test]
fn tapered_half_disks_and_letters() {
    let j = Job::new();
    let half = Region::new(vec![Path2::new(vec2(5.0, 0.0)).arc(vec2(-5.0, 0.0), 1.0).line(vec2(5.0, 0.0))]);
    for (taper, twist) in [(3.0, 0.0), (12.0, 0.0), (-20.0, 0.0), (10.0, 45.0)] {
        let s = extrude(&half, &Extrude { height: 9.0, taper, twist }, Detail::FINE, 1, &j).unwrap();
        // Area between a chord at distance d from the middle and a circle of radius 5 - d.
        let k = f64::to_radians(taper).tan();
        let area = |z: f64| {
            let (d, r) = (k * z, 5.0 - k * z);
            r * r * (d / r).acos() - d * (r * r - d * d).sqrt()
        };
        let n = 2000;
        let want: f64 = (0..n).map(|i| area(9.0 * (i as f64 + 0.5) / n as f64) * 9.0 / n as f64).sum();
        assert!((s.volume() / want - 1.0).abs() < 3e-3, "{taper} {twist}: {} {want}", s.volume());
        assert_eq!(s.patches().len(), 4);
        on_surfaces(&s, 0.02);
    }
    // The largest circle in half a disk has half its radius.
    let e = extrude(&half, &Extrude { height: 9.0, taper: 60.0, twist: 0.0 }, D, 1, &j).unwrap_err();
    assert!((e.place.number.unwrap() - (2.5f64 / 9.0).atan().to_degrees()).abs() < 0.5, "{e:?}");
}
