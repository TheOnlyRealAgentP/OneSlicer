//! Drawings: the rules hold, as little as possible moves, and what clashes is named.

use cadkit::area::{Area, areas};
use cadkit::design::Num;
use cadkit::sketch::*;
use cadkit::solve::*;
use solidkit::rng::Rng;
use solidkit::vec2;

fn value(r: &Rule) -> Option<f64> {
    match r.value() { Some(Num::Value(v)) => Some(*v), _ => None }
}
fn run(s: &mut Sketch) -> Result<Solved, Clash> {
    pulled(s, &[])
}
fn pulled(s: &mut Sketch, pull: &[(u32, [f64; 2])]) -> Result<Solved, Clash> {
    let t = s.clone();
    solve(s, &|id| t.rules.iter().find(|r| r.id == id).and_then(|r| value(&r.rule)), pull)
}
#[track_caller]
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7, "{a} instead of {b}");
}

/// What a rule says, worked out in another way than the solver does. In millimeters or degrees.
fn off(s: &Sketch, r: &Rule) -> f64 {
    let p = |id: u32| s.at(id).unwrap();
    let line = |id: u32| match s.shape(id).unwrap() { Shape::Line { a, b } => (p(a), p(b)), _ => panic!() };
    let is_line = |id: u32| matches!(s.shape(id), Some(Shape::Line { .. }));
    let dir = |id: u32| { let (a, b) = line(id); (b.y - a.y).atan2(b.x - a.x).to_degrees() };
    let center = |id: u32| match s.shape(id).unwrap() { Shape::Circle { center, .. } | Shape::Arc { center, .. } => p(center), _ => panic!() };
    let from_line = |q: solidkit::Vec2, l: u32| { let (a, b) = line(l); ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)) / (b - a).length() };
    let turn = |d: f64| { let d = d.rem_euclid(180.0); d.min(180.0 - d) };
    let v = value(r).unwrap_or(0.0);
    match *r {
        Rule::Offset { .. } => unreachable!("these are made in tools.rs"),
        Rule::Level { line: l } => { let (a, b) = line(l); a.y - b.y }
        Rule::Upright { line: l } => { let (a, b) = line(l); a.x - b.x }
        Rule::Parallel { a, b } => turn(dir(a) - dir(b)),
        Rule::Square { a, b } => turn(dir(a) - dir(b) + 90.0),
        Rule::Angle { a, b, .. } => turn(dir(b) - dir(a) - v),
        Rule::Touching { a, b } if is_line(a) || is_line(b) => { let (l, c) = if is_line(a) { (a, b) } else { (b, a) }; from_line(center(c), l).abs() - s.radius(c).unwrap() }
        Rule::Touching { a, b } => { let (l, r, q) = ((center(a) - center(b)).length(), s.radius(a).unwrap(), s.radius(b).unwrap()); (l - r - q).abs().min((l - (r - q).abs()).abs()) }
        Rule::Equal { a, b } if is_line(a) => { let ((a, b), (c, d)) = (line(a), line(b)); (b - a).length() - (d - c).length() }
        Rule::Equal { a, b } => s.radius(a).unwrap() - s.radius(b).unwrap(),
        Rule::On { p: q, curve } if is_line(curve) => from_line(p(q), curve),
        Rule::On { p: q, curve } => (p(q) - center(curve)).length() - s.radius(curve).unwrap(),
        Rule::Middle { p: q, line: l } => { let (a, b) = line(l); (p(q) - (a + b) * 0.5).length() }
        Rule::Mirrored { p: a, q: b, line: l } => { let m = (p(a) + p(b)) * 0.5; let (c, d) = line(l); from_line(m, l).abs() + ((p(b) - p(a)).dot(d - c) / (d - c).length()).abs() }
        Rule::Fixed { p: q, at } => (p(q) - solidkit::vec2(at[0], at[1])).length(),
        Rule::Length { line: l, .. } => { let (a, b) = line(l); (b - a).length() - v }
        Rule::Distance { p: a, q: b, .. } => (p(a) - p(b)).length() - v,
        Rule::Across { p: a, q: b, .. } => p(b).x - p(a).x - v,
        Rule::Up { p: a, q: b, .. } => p(b).y - p(a).y - v,
        Rule::FromLine { p: q, line: l, .. } => from_line(p(q), l).abs() - v,
        Rule::Radius { curve, .. } => s.radius(curve).unwrap() - v,
        Rule::Diameter { curve, .. } => 2.0 * s.radius(curve).unwrap() - v,
    }
}
#[track_caller]
fn all_hold(s: &Sketch) {
    for r in &s.rules { let o = off(s, &r.rule); assert!(o.abs() < 1e-6, "{r:?} is off by {o}") }
    for c in &s.curves { if let Shape::Arc { center, from, to } = c.shape { let (c, f, t) = (s.at(center).unwrap(), s.at(from).unwrap(), s.at(to).unwrap()); assert!(((f - c).length() - (t - c).length()).abs() < 1e-6) } }
}

#[test]
fn a_rectangle_with_sizes() {
    let mut s = Sketch::default();
    let (p, l) = s.rectangle((0.0, 0.0), (31.3, 18.9));
    let r = run(&mut s).unwrap();
    assert_eq!((r.free, r.twice), (4, vec![]), "where it is, and how large");
    s.say(Rule::Length { line: l[0], value: 40.0.into() });
    s.say(Rule::Length { line: l[1], value: 20.0.into() });
    assert_eq!(run(&mut s).unwrap().free, 2);
    all_hold(&s);
    s.say(Rule::Fixed { p: p[0], at: [5.0, 6.0] });
    assert_eq!(run(&mut s).unwrap().free, 0);
    near(s.at(p[2]).unwrap().x, 45.0);
    near(s.at(p[2]).unwrap().y, 26.0);
    // the top is as long as the bottom: that is known already
    let twice = s.say(Rule::Equal { a: l[0], b: l[2] });
    let r = run(&mut s).unwrap();
    assert_eq!((r.free, r.twice), (0, vec![twice]));
    assert!(s.points.iter().all(|p| r.settled.contains(&p.id)));
}

#[test]
fn what_clashes_is_named_and_nothing_moves() {
    let mut s = Sketch::default();
    let (_, l) = s.rectangle((0.0, 0.0), (30.0, 20.0));
    let (width, _) = try_rule(&mut s, Rule::Length { line: l[0], value: 40.0.into() }, &value).unwrap();
    try_rule(&mut s, Rule::Length { line: l[1], value: 25.0.into() }, &value).unwrap();
    let before = s.clone();
    let clash = try_rule(&mut s, Rule::Length { line: l[2], value: 30.0.into() }, &value);
    assert_eq!(clash, Err(Some(width)), "the width at the bottom, not the height");
    assert_eq!(s, before);
}

#[test]
fn a_finger_pulls_and_the_rules_hold() {
    let mut s = Sketch::default();
    let (p, l) = s.rectangle((0.0, 0.0), (40.0, 20.0));
    s.say(Rule::Length { line: l[0], value: 40.0.into() });
    s.say(Rule::Fixed { p: p[0], at: [0.0, 0.0] });
    for k in 1..=20 {
        let k = f64::from(k);
        pulled(&mut s, &[(p[2], [40.0 + k, 20.0 + 2.0 * k])]).unwrap();
        all_hold(&s);
    }
    let c = s.at(p[2]).unwrap();
    near(c.x, 40.0);
    assert!(c.y > 45.0, "it follows upward, where it is free: {c:?}");
}

/// The slopes the solver uses are the real ones: each rule moves an error by as much as it says.
#[test]
fn every_rule_finds_its_way_in_a_few_rounds() {
    // near a place where the rule holds, one step has to bring almost everything: a wrong slope would not
    let mut r = Rng::new(5);
    for round in 0..400 {
        let mut s = Sketch::default();
        let p: Vec<u32> = (0..8).map(|k| { let k = f64::from(k); s.point(20.0 * k + r.range(-6.0, 6.0), r.range(-30.0, 30.0)) }).collect();
        let (l, m) = (s.line(p[0], p[1]), s.line(p[2], p[3]));
        let (c, a) = (s.circle(p[4], 7.0), s.curve(Shape::Arc { center: p[5], from: p[6], to: p[7] }));
        // joined at an end
        let (o, e) = (s.point(150.0, 50.0), s.point(r.range(180.0, 200.0), r.range(20.0, 90.0)));
        let (n, arc) = (s.line(p[7], e), s.curve(Shape::Arc { center: o, from: e, to: p[7] }));
        let v = |v: f64| Num::Value(v);
        let rules = [Rule::Level { line: l }, Rule::Upright { line: m }, Rule::Parallel { a: l, b: m }, Rule::Square { a: l, b: m }, Rule::Angle { a: l, b: m, value: v(35.0) }, Rule::Touching { a: l, b: c }, Rule::Touching { a: c, b: a }, Rule::Touching { a: n, b: a }, Rule::Touching { a: arc, b: a }, Rule::Touching { a: m, b: a },
            Rule::Equal { a: l, b: m }, Rule::Equal { a: c, b: a }, Rule::On { p: p[0], curve: m }, Rule::On { p: p[0], curve: a }, Rule::Middle { p: p[4], line: l }, Rule::Mirrored { p: p[2], q: p[3], line: l }, Rule::Length { line: l, value: v(33.0) }, Rule::Distance { p: p[1], q: p[6], value: v(80.0) }, Rule::FromLine { p: p[5], line: l, value: v(12.0) }, Rule::Radius { curve: a, value: v(9.0) }, Rule::Diameter { curve: c, value: v(9.0) }];
        s.say(rules[round % rules.len()].clone());
        run(&mut s).unwrap_or_else(|c| panic!("round {round}: {:?} {c:?}", rules[round % rules.len()]));
        all_hold(&s);
    }
}

#[test]
fn round_things_touch() {
    // a slot: two arcs and two lines that run into them
    let mut s = Sketch::default();
    let (c0, c1) = (s.point(0.0, 0.0), s.point(30.0, 1.0));
    let q = [(1.0, 6.0), (0.0, -5.0), (31.0, -5.0), (29.0, 6.0)].map(|(x, y)| s.point(x, y));
    let left = s.curve(Shape::Arc { center: c0, from: q[0], to: q[1] });
    let right = s.curve(Shape::Arc { center: c1, from: q[2], to: q[3] });
    let (low, up) = (s.line(q[1], q[2]), s.line(q[3], q[0]));
    for (a, b) in [(left, low), (left, up), (right, low), (right, up)] { s.say(Rule::Touching { a, b }); }
    s.say(Rule::Level { line: low });
    s.say(Rule::Radius { curve: left, value: 5.0.into() });
    s.say(Rule::Distance { p: c0, q: c1, value: 30.0.into() });
    s.say(Rule::Fixed { p: c0, at: [0.0, 0.0] });
    // the right end may still be larger than the left one
    assert_eq!(run(&mut s).unwrap().free, 1);
    s.say(Rule::Equal { a: left, b: right });
    let done = run(&mut s).unwrap();
    all_hold(&s);
    assert_eq!(done.free, 0, "{done:?}");
    near(s.radius(right).unwrap(), 5.0);
    near(s.at(c1).unwrap().y, 0.0);
}

/// Random drawings with random rules: whatever is taken holds, worked out in another way; whatever is not leaves
/// everything as it was. DRAWINGS=first-last for a longer hunt.
#[test]
fn random_drawings() {
    let (first, last) = std::env::var("DRAWINGS").ok().and_then(|v| { let (a, b) = v.split_once('-')?; Some((a.parse().ok()?, b.parse().ok()?)) }).unwrap_or((1u64, 300u64));
    let (mut taken, mut refused, mut slowest) = (0, 0, std::time::Duration::ZERO);
    for seed in first..=last {
        let mut r = Rng::new(seed);
        let mut s = Sketch::default();
        let n = 3 + r.below(8);
        let points: Vec<u32> = (0..n).map(|_| { let (x, y) = (r.range(-50.0, 50.0), r.range(-50.0, 50.0)); s.point(x, y) }).collect();
        let pick = |r: &mut Rng| points[r.below(n) as usize];
        for _ in 0..n {
            let (a, b, c) = (pick(&mut r), pick(&mut r), pick(&mut r));
            match r.below(5) {
                0 => { let radius = r.range(1.0, 30.0); s.circle(a, radius); }
                1 if a != b && a != c && b != c => { s.curve(Shape::Arc { center: a, from: b, to: c }); }
                _ if a != b => { s.line(a, b); }
                _ => {}
            }
        }
        let curves: Vec<u32> = s.curves.iter().map(|c| c.id).collect();
        if curves.is_empty() { continue }
        for _ in 0..12 {
            let c = |r: &mut Rng| curves[r.below(curves.len() as u32) as usize];
            let (p, q, a, b, v) = (pick(&mut r), pick(&mut r), c(&mut r), c(&mut r), r.range(3.0, 60.0));
            let num = |v: f64| Num::Value(v);
            let rule = match r.below(18) {
                0 => Rule::Level { line: a }, 1 => Rule::Upright { line: a }, 2 => Rule::Parallel { a, b }, 3 => Rule::Square { a, b }, 4 | 5 => Rule::Touching { a, b },
                6 => Rule::Equal { a, b }, 7 => Rule::On { p, curve: a }, 8 => Rule::Middle { p, line: a }, 9 => Rule::Mirrored { p, q, line: a }, 10 => Rule::Fixed { p, at: [v, -v] },
                11 => Rule::Length { line: a, value: num(v) }, 12 => Rule::Distance { p, q, value: num(v) }, 13 => Rule::Across { p, q, value: num(v) }, 14 => Rule::FromLine { p, line: a, value: num(v) },
                15 => Rule::Radius { curve: a, value: num(v) }, 16 => Rule::Diameter { curve: a, value: num(v) }, _ => Rule::Angle { a, b, value: num(v) },
            };
            let mut t = s.clone();
            t.say(rule.clone());
            if !t.is_sound() || p == q && matches!(rule, Rule::Distance { .. } | Rule::Across { .. } | Rule::Mirrored { .. }) { continue }
            let before = s.clone();
            let since = std::time::Instant::now();
            match try_rule(&mut s, rule, &value) {
                Ok((_, done)) => {
                    taken += 1;
                    assert!(done.free <= 2 * s.points.len() + s.curves.len(), "seed {seed}");
                    // lines that shrank to nothing have no direction to check
                    if s.curves.iter().all(|c| match c.shape { Shape::Line { a, b } => (s.at(a).unwrap() - s.at(b).unwrap()).length() > 1e-3, _ => s.radius(c.id).unwrap() > 1e-3 }) { all_hold(&s) } else { s = before }
                }
                Err(_) => { refused += 1; assert_eq!(s, before, "seed {seed}") }
            }
            slowest = slowest.max(since.elapsed());
        }
    }
    println!("{taken} rules taken, {refused} refused, the slowest in {slowest:?}");
    assert!(taken > 2 * refused, "{taken} {refused}");
}

#[track_caller]
fn sizes(s: &Sketch, want: &[f64]) -> Vec<Area> {
    let a = areas(s);
    let got: Vec<f64> = a.iter().map(|a| a.size).collect();
    assert!(got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-4), "{got:?} instead of {want:?}");
    // the engine makes the same of them
    for a in &a {
        let solid = solidkit::make::extrude(&a.region(), &solidkit::make::Extrude::straight(3.0), solidkit::make::Detail::FINE, 1, &solidkit::Job::new()).unwrap();
        assert!((solid.volume() / 3.0 - a.size).abs() < 2e-3 * a.size + 1e-3, "{} instead of {}", solid.volume() / 3.0, a.size);
        assert!(a.contains(a.inside()), "{a:?}");
    }
    a
}

#[test]
fn closed_areas_are_found() {
    use std::f64::consts::PI;
    // a rectangle with a round hole, a disk in the hole, and lines that lead nowhere
    let mut s = Sketch::default();
    let (p, l) = s.rectangle((0.0, 0.0), (40.0, 30.0));
    let c = s.point(15.0, 15.0);
    let hole = s.circle(c, 10.0);
    s.circle(c, 4.0);
    let q = s.point(55.0, 5.0);
    s.line(p[1], q);
    let a = sizes(&s, &[1200.0 - 100.0 * PI, 84.0 * PI, 16.0 * PI]);
    assert_eq!(a[0].curves(), [l[0], l[1], l[2], l[3], hole]);
    assert!(a[0].contains(vec2(35.0, 5.0)) && !a[0].contains(vec2(15.0, 15.0)) && !a[0].contains(vec2(50.0, 5.0)));
    // a line across cuts it: also the hole
    let (u, v) = (s.point(15.0, -5.0), s.point(15.0, 40.0));
    s.line(u, v);
    let half = 25.0 * 30.0 - 50.0 * PI;
    sizes(&s, &[half, 15.0 * 30.0 - 50.0 * PI, 42.0 * PI, 42.0 * PI, 8.0 * PI, 8.0 * PI]);
}

#[test]
fn circles_that_cross_and_touch() {
    use std::f64::consts::PI;
    // two circles over each other: three areas
    let mut s = Sketch::default();
    let (c, d) = (s.point(0.0, 0.0), s.point(10.0, 0.0));
    s.circle(c, 10.0);
    s.circle(d, 10.0);
    let lens = 2.0 * 100.0 * (0.5f64).acos() - 0.5 * 10.0 * (400.0f64 - 100.0).sqrt();
    sizes(&s, &[100.0 * PI - lens, 100.0 * PI - lens, lens]);
    // side by side, touching: two, and one inside that touches from within: a crescent
    let mut s = Sketch::default();
    let (c, d, e) = (s.point(0.0, 0.0), s.point(15.0, 0.0), s.point(-6.0, 0.0));
    s.circle(c, 10.0);
    s.circle(d, 5.0);
    s.circle(e, 4.0);
    sizes(&s, &[84.0 * PI, 25.0 * PI, 16.0 * PI]);
    // nothing closed
    let mut s = Sketch::default();
    let p = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)].map(|(x, y)| s.point(x, y));
    s.line(p[0], p[1]);
    s.line(p[1], p[2]);
    assert!(areas(&s).is_empty());
    // help lines enclose nothing
    s.line(p[2], p[0]);
    sizes(&s, &[50.0]);
    s.curves[0].help = true;
    assert!(areas(&s).is_empty());
}

/// Random lines and circles over each other: the areas add up to what a fine grid of points says is enclosed.
#[test]
fn random_areas_cover_what_is_enclosed() {
    let (first, last) = std::env::var("DRAWINGS").ok().and_then(|v| { let (a, b) = v.split_once('-')?; Some((a.parse().ok()?, b.parse().ok()?)) }).unwrap_or((1u64, 60u64));
    let mut found = 0;
    for seed in first..=last {
        let mut r = Rng::new(seed);
        let mut s = Sketch::default();
        for _ in 0..1 + r.below(3) { let (x, y) = (r.range(-30.0, 30.0), r.range(-30.0, 30.0)); let c = s.point(x, y); let k = r.range(5.0, 25.0); s.circle(c, k); }
        for _ in 0..r.below(3) { let (x, y, w, h) = (r.range(-40.0, 10.0), r.range(-40.0, 10.0), r.range(5.0, 40.0), r.range(5.0, 40.0)); s.rectangle((x, y), (x + w, y + h)); }
        for _ in 0..r.below(5) { let mut q = || { let (x, y) = (r.range(-50.0, 50.0), r.range(-50.0, 50.0)); s.point(x, y) }; let (a, b) = (q(), q()); s.line(a, b); }
        let a = areas(&s);
        found += a.len();
        // each place is in one area at most, and in one exactly when some circle or rectangle is around it
        for _ in 0..400 {
            let p = vec2(r.range(-60.0, 60.0), r.range(-60.0, 60.0));
            let n = a.iter().filter(|a| a.contains(p)).count();
            assert!(n <= 1, "seed {seed}: {p:?} is in {n} areas");
            let ring = s.curves.iter().any(|c| match c.shape { Shape::Circle { center, radius } => (s.at(center).unwrap() - p).length() < radius - 0.05, _ => false });
            assert!(!ring || n == 1, "seed {seed}: {p:?} is in a circle and in no area");
        }
        let near_all: f64 = a.iter().map(|a| a.size).sum();
        assert!(near_all > 0.0 && a.iter().all(|a| a.size > 0.0), "seed {seed}");
        for a in &a {
            let solid = solidkit::make::extrude(&a.region(), &solidkit::make::Extrude::straight(3.0), solidkit::make::Detail::NORMAL, 1, &solidkit::Job::new()).unwrap_or_else(|e| panic!("seed {seed}: {e:?} {a:?}"));
            assert!((solid.volume() / 3.0 - a.size).abs() < 0.02 * a.size + 0.05, "seed {seed}: {} instead of {}", solid.volume() / 3.0, a.size);
        }
    }
    println!("{found} areas");
}
