//! Parts as they are drawn on paper: which lines there are, how long, and which of them are hidden.

use cadkit::prims::Prim;
use cadkit::views::{Side, View, view};
use solidkit::make::{self, Detail};
use solidkit::rng::Rng;
use solidkit::{Curve3, Job, Ray, Solid, Transform, Vec2, combine, vec2, vec3};
use std::f64::consts::{PI, TAU};

const STRAIGHT: [Side; 6] = [Side::Front, Side::Back, Side::Left, Side::Right, Side::Top, Side::Below];

fn see(s: &Solid, side: Side) -> View {
    view(s, side, true, &Job::new()).unwrap()
}
fn sweep(center: Vec2, from: Vec2, to: Vec2) -> f64 {
    let a = |p: Vec2| (p - center).y.atan2((p - center).x);
    (a(to) - a(from)).rem_euclid(TAU)
}
fn long(all: &[Prim]) -> f64 {
    all.iter().map(|p| match *p { Prim::Line { a, b } => (b - a).length(), Prim::Circle { radius, .. } => TAU * radius, Prim::Arc { center, from, to } => sweep(center, from, to) * (from - center).length() }).sum()
}
fn off(p: &Prim, x: Vec2) -> f64 {
    match *p {
        Prim::Line { a, b } => { let d = b - a; (a + d * ((x - a).dot(d) / d.dot(d)).clamp(0.0, 1.0) - x).length() }
        Prim::Circle { center, radius } => ((x - center).length() - radius).abs(),
        Prim::Arc { center, from, to } => if sweep(center, from, x) <= sweep(center, from, to) { ((x - center).length() - (from - center).length()).abs() } else { (x - from).length().min((x - to).length()) },
    }
}
fn away(all: &[Prim], x: Vec2) -> f64 {
    all.iter().map(|p| off(p, x)).fold(f64::MAX, f64::min)
}
#[track_caller]
fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() < by, "{a} instead of {b}");
}
fn cut(a: &Solid, b: &Solid) -> Solid {
    combine::cut(a, b, &Job::new()).unwrap().solid
}
/// a box around the middle, standing on the ground
fn block(x: f64, y: f64, z: f64, step: u32) -> Solid {
    at(make::cuboid(vec3(x, y, z), step).unwrap(), -x / 2.0, -y / 2.0, 0.0)
}
fn at(s: Solid, x: f64, y: f64, z: f64) -> Solid {
    s.moved(vec3(x, y, z)).unwrap()
}

#[test]
fn boxes() {
    let s = make::cuboid(vec3(40.0, 30.0, 20.0), 1).unwrap();
    for (side, w, h) in [(Side::Front, 40.0, 20.0), (Side::Back, 40.0, 20.0), (Side::Left, 30.0, 20.0), (Side::Right, 30.0, 20.0), (Side::Top, 40.0, 30.0), (Side::Below, 40.0, 30.0)] {
        let v = see(&s, side);
        assert_eq!((v.seen.len(), v.hidden.len()), (4, 0), "{side:?}: {v:?}");
        near(long(&v.seen), 2.0 * (w + h), 1e-6);
    }
    // nine of the twelve edges are to be seen from a corner
    let v = see(&s, Side::Slanted);
    assert_eq!((v.seen.len(), v.hidden.len()), (9, 3));
    near(long(&v.seen), 3.0 * (40.0 + 30.0 + 20.0) * (2.0f64 / 3.0).sqrt(), 1e-6);
}

#[test]
fn holes_and_pockets() {
    let plate = block(40.0, 30.0, 10.0, 1);
    let hole = at(make::cylinder(5.0, 30.0, Detail::NORMAL, 2).unwrap(), 0.0, 0.0, -10.0);
    let s = cut(&plate, &hole);
    let v = see(&s, Side::Top);
    assert_eq!((v.seen.len(), v.hidden.len()), (5, 0), "{v:?}");
    assert!(v.seen.iter().any(|p| matches!(p, Prim::Circle { radius, .. } if (radius - 5.0).abs() < 1e-9)));
    for side in [Side::Front, Side::Left] {
        let v = see(&s, side);
        assert_eq!((v.seen.len(), v.hidden.len()), (4, 2), "{v:?}");
        near(long(&v.hidden), 20.0, 1e-3);
        for p in &v.hidden { let Prim::Line { a, b } = p else { panic!() }; near(a.x.abs(), 5.0, 1e-9); near(b.x.abs(), 5.0, 1e-9) }
    }
    // a pocket from above, 4 deep: from the front its walls and its floor are hidden
    let pocket = at(block(20.0, 10.0, 8.0, 3), 0.0, 0.0, 6.0);
    let s = cut(&plate, &pocket);
    let v = see(&s, Side::Front);
    near(long(&v.seen), 100.0, 1e-6);
    near(long(&v.hidden), 20.0 + 4.0 + 4.0, 1e-6);
    let v = see(&s, Side::Top);
    near(long(&v.seen), 140.0 + 60.0, 1e-6);
    assert!(v.hidden.is_empty());
    let v = see(&s, Side::Below);
    near(long(&v.hidden), 60.0, 1e-6);
}

#[test]
fn round_parts() {
    let s = make::cylinder(10.0, 25.0, Detail::NORMAL, 1).unwrap();
    for side in [Side::Front, Side::Right] {
        let v = see(&s, side);
        assert_eq!((v.seen.len(), v.hidden.len()), (4, 0), "{v:?}");
        near(long(&v.seen), 2.0 * (20.0 + 25.0), 1e-3);
    }
    assert!(matches!(see(&s, Side::Top).seen[..], [Prim::Circle { .. }]));
    let v = see(&make::tube(10.0, 6.0, 25.0, Detail::NORMAL, 1).unwrap(), Side::Front);
    assert_eq!((v.seen.len(), v.hidden.len()), (4, 2), "{v:?}");
    for side in STRAIGHT.into_iter().chain([Side::Slanted]) {
        let v = see(&make::ball(12.0, Detail::NORMAL, 1).unwrap(), side);
        near(long(&v.seen), TAU * 12.0, 0.05);
        near(long(&v.hidden), 0.0, 0.05);
    }
    let v = see(&make::cone(10.0, 0.0, 20.0, Detail::NORMAL, 1).unwrap(), Side::Front);
    near(long(&v.seen), 20.0 + 2.0 * 500f64.sqrt(), 0.02);
    let v = see(&make::ring(20.0, 5.0, Detail::NORMAL, 1).unwrap(), Side::Top);
    near(long(&v.seen), TAU * 25.0 + TAU * 15.0, 0.5);
}

/// Shapes put together at random: whatever a dense look at the edges finds is drawn, and as what it is.
#[test]
fn random_parts() {
    let (first, last) = std::env::var("VIEWS").ok().and_then(|v| { let (a, b) = v.split_once('-')?; Some((a.parse().ok()?, b.parse().ok()?)) }).unwrap_or((1u64, 60u64));
    let (mut looked, mut lines) = (0, 0);
    for seed in first..=last {
        let mut r = Rng::new(seed);
        let grid = r.below(2) == 0;
        let mut v = |a: f64, b: f64| { let v = r.range(a, b); if grid { v.round() } else { v } };
        let mut s = block(v(20.0, 60.0), v(20.0, 60.0), v(8.0, 30.0), 1);
        for k in 0..4 {
            let t = match k % 4 { 0 => make::cylinder(v(2.0, 12.0), v(10.0, 50.0), Detail::NORMAL, 2 + k), 1 => make::cuboid(vec3(v(5.0, 30.0), v(5.0, 30.0), v(5.0, 30.0)), 2 + k), 2 => make::cone(v(5.0, 12.0), v(2.0, 4.0), v(10.0, 30.0), Detail::NORMAL, 2 + k), _ => make::ball(v(5.0, 14.0), Detail::NORMAL, 2 + k) }.unwrap();
            let turn = Transform::turned(vec3(0.0, 0.0, 0.0), [vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), vec3(0.0, 0.0, 1.0)][(v(0.0, 2.99) as usize).min(2)], if grid { 90.0 } else { v(0.0, 90.0) });
            let t = at(t.transformed(&turn).unwrap(), v(-20.0, 20.0), v(-20.0, 20.0), v(-10.0, 10.0));
            let o = if v(0.0, 1.0) > 0.4 { combine::cut(&s, &t, &Job::new()) } else { combine::join(&s, &t, &Job::new()) };
            if let Ok(o) = o { if !o.solid.is_empty() { s = o.solid } }
        }
        for side in STRAIGHT.into_iter().chain([Side::Slanted]) {
            let v = see(&s, side);
            lines += v.seen.len() + v.hidden.len();
            let f = side.frame();
            let far = 500.0;
            let p = s.positions();
            for e in s.edges().iter().filter(|e| !e.smooth) {
                // places on the exact line where it is known, away from its ends
                let n = e.corners.len();
                for k in 0..if e.closed { n } else { n - 1 } {
                    let (a, b) = (p[e.corners[k] as usize], p[e.corners[(k + 1) % n] as usize]);
                    if (b - a).length() < 0.2 || n > 20 && (k as u64 + seed) % 7 != 0 { continue }
                    let mut q = a.lerp(b, 0.37);
                    if let Curve3::Circle { center, axis, radius } = e.curve { let d = q - center; let d = d - axis.unit() * d.dot(axis.unit()); q = center + d.unit() * radius }
                    let x = f.to_local(q);
                    let x = vec2(x.x, x.y);
                    // clearly free, or clearly behind something: looked at from places around it, with room for the triangles
                    let before = |by: f64, more: f64| (0..8).map(|k| { let w = f64::from(k) * PI / 4.0; f.x * (w.cos() * by) + f.y * (w.sin() * by) }).filter(|o| {
                        let from = q + *o + f.z * (far - q.dot(f.z));
                        s.pick(Ray { from, dir: f.z * -1.0, spread: 0.0 }).face.is_some_and(|h| far - q.dot(f.z) - h.distance > more)
                    }).count();
                    // nothing at all before it on three of eight sides; or something clearly before it on all of them
                    let (open, shut) = (before(0.004, 1.5e-3) <= 5 && before(0.05, 1.5e-3) <= 5, before(0.004, 0.05) == 8 && before(0.05, 0.05) == 8);
                    // a round face that looks right past the eye: whether its edge is seen is a matter of a hair
                    let past = e.faces.iter().map(|g| &s.faces()[*g as usize].surface).any(|g| !matches!(g, solidkit::Surface::Plane { .. }) && g.normal_at(q).is_some_and(|n| n.dot(f.z).abs() < 0.03));
                    if past { continue }
                    looked += 1;
                    if open { assert!(away(&v.seen, x) < 0.03, "seed {seed}, {side:?}: {q:?} is to be seen and not drawn: {}\n{:?}\nhidden {:?}\nedge {:?} {:?} {:?}", away(&v.seen, x), v.seen.iter().filter(|p| off(p, x) < 1.0).collect::<Vec<_>>(), v.hidden.iter().filter(|p| off(p, x) < 1.0).collect::<Vec<_>>(), e.curve, e.closed, x) }
                    if shut { assert!(away(&v.hidden, x).min(away(&v.seen, x)) < 0.03, "seed {seed}, {side:?}: {q:?} is hidden and not drawn") }
                    // nothing that is hidden is drawn as seen, unless something else is there
                    if shut && away(&v.hidden, x) > 0.03 {
                        let there = s.edges().iter().filter(|o| !std::ptr::eq(*o, e)).any(|o| { let m = o.corners.len(); (0..if o.closed { m } else { m - 1 }).any(|k| { let g = |i: usize| { let l = f.to_local(p[o.corners[i % m] as usize]); vec2(l.x, l.y) }; off(&Prim::Line { a: g(k), b: g(k + 1) }, x) < 0.1 }) });
                        let round = s.faces().iter().any(|f| !matches!(f.surface, solidkit::Surface::Plane { .. }));
                        assert!(there || round, "seed {seed}, {side:?}: {q:?} is hidden and drawn as seen");
                    }
                }
            }
        }
    }
    println!("{looked} places looked at, {lines} lines");
}
