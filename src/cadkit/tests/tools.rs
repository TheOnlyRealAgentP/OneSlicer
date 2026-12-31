//! Rounding corners, copies beside and mirrored, and the rules that fit to what is picked: checked by areas.
use cadkit::area::areas;
use cadkit::design::Num;
use cadkit::sketch::{Rule, Shape, Sketch};
use cadkit::solve::{Solved, solve, try_rule};
use cadkit::tools::Pick;
use solidkit::rng::Rng;
use solidkit::{Vec2, vec2};
use std::f64::consts::PI;

fn value(r: &Rule) -> Option<f64> {
    match r.value()? { Num::Value(v) => Some(*v), Num::Formula { .. } => None }
}
#[track_caller]
fn settle(s: &mut Sketch) -> Solved {
    assert!(s.is_sound(), "{s:?}");
    let v: std::collections::HashMap<u32, f64> = s.rules.iter().filter_map(|r| Some((r.id, value(&r.rule)?))).collect();
    solve(s, &|id| v.get(&id).copied(), &[]).unwrap_or_else(|e| panic!("{e:?} {s:?}"))
}
#[track_caller]
fn say(s: &mut Sketch, r: Rule) -> u32 {
    try_rule(s, r, &value).unwrap().0
}
fn set(s: &mut Sketch, id: u32, v: f64) {
    *s.rules.iter_mut().find(|r| r.id == id).unwrap().rule.value_mut().unwrap() = v.into();
    settle(s);
}
#[track_caller]
fn sizes(s: &Sketch, want: &[f64]) {
    let sorted = |mut v: Vec<f64>| { v.sort_by(f64::total_cmp); v };
    let (a, want) = (sorted(areas(s).iter().map(|a| a.size).collect()), sorted(want.to_vec()));
    assert!(a.len() == want.len() && a.iter().zip(&want).all(|(a, b)| (a - b).abs() < 1e-5), "{a:?} instead of {want:?}");
}
fn plate() -> (Sketch, [u32; 4], [u32; 4], u32) {
    let mut s = Sketch::default();
    let (p, l) = s.rectangle((0.0, 0.0), (40.0, 30.0));
    let w = say(&mut s, Rule::Length { line: l[0], value: 40.0.into() });
    say(&mut s, Rule::Length { line: l[1], value: 30.0.into() });
    (s, p, l, w)
}

#[test]
fn round_corners_leave_the_outer_size_alone() {
    let (mut s, p, _, w) = plate();
    let first = s.round_corner(p[0], 5.0).unwrap();
    settle(&mut s);
    sizes(&s, &[1200.0 - (1.0 - PI / 4.0) * 25.0]);
    for q in &p[1..] { s.round_corner(*q, 5.0).unwrap(); settle(&mut s); }
    sizes(&s, &[1200.0 - (4.0 - PI) * 25.0]);
    // wider, and one of them larger
    set(&mut s, w, 60.0);
    sizes(&s, &[1800.0 - (4.0 - PI) * 25.0]);
    let r = s.rules.iter().find(|r| matches!(r.rule, Rule::Radius { curve, .. } if curve == first)).unwrap().id;
    set(&mut s, r, 12.0);
    sizes(&s, &[1800.0 - (1.0 - PI / 4.0) * (75.0 + 144.0)]);
    // all can be moved as a whole and nothing else
    assert_eq!(settle(&mut s).free, 2);
    // no room: nothing happens
    let (mut s, p, ..) = plate();
    assert!((s.room_at(p[0]).unwrap() - 30.0).abs() < 1e-9);
    let old = s.clone();
    for r in [30.0, 80.0, 0.0, -1.0, f64::NAN] { assert!(s.round_corner(p[0], r).is_none()); }
    assert_eq!(s, old);
    // a slanted corner, and one where three lines meet is none
    let mut s = Sketch::default();
    let q = [(0.0, 0.0), (40.0, 0.0), (10.0, 30.0)].map(|(x, y)| s.point(x, y));
    for k in 0..3 { s.line(q[k], q[(k + 1) % 3]); }
    let whole = areas(&s)[0].size;
    s.round_corner(q[1], 4.0).unwrap();
    settle(&mut s);
    let half = 45f64.to_radians() / 2.0;
    sizes(&s, &[whole - (16.0 / half.tan() - 16.0 * (PI / 2.0 - half))]);
    s.line(q[0], q[2]);
    assert!(s.round_corner(q[0], 2.0).is_none());
}

#[test]
fn a_copy_beside_an_outline() {
    let (mut s, _, l, w) = plate();
    let (made, rule) = s.beside(l[0], -3.0).unwrap();
    assert_eq!(made.len(), 4);
    settle(&mut s);
    // the outline runs counter-clockwise, so the right side is outside: a frame 3 mm wide around it
    sizes(&s, &[1200.0, 46.0 * 36.0 - 1200.0]);
    set(&mut s, rule, 5.0);
    sizes(&s, &[1200.0, 50.0 * 40.0 - 1200.0]);
    set(&mut s, w, 50.0);
    sizes(&s, &[1500.0, 60.0 * 40.0 - 1500.0]);
    assert_eq!(settle(&mut s).free, 2);
    // inside, around round corners: lines and arcs keep the distance
    let (mut s, p, l, _) = plate();
    for q in p { s.round_corner(q, 8.0).unwrap(); settle(&mut s); }
    let (_, rule) = s.beside(l[2], 3.0).unwrap();
    settle(&mut s);
    let inner = 34.0 * 24.0 - (4.0 - PI) * 25.0;
    sizes(&s, &[inner, 1200.0 - (4.0 - PI) * 64.0 - inner]);
    set(&mut s, rule, 2.0);
    let inner = 36.0 * 26.0 - (4.0 - PI) * 36.0;
    sizes(&s, &[inner, 1200.0 - (4.0 - PI) * 64.0 - inner]);
    // a circle, and one with no room for it
    let mut s = Sketch::default();
    let c = s.point(3.0, 4.0);
    let k = s.circle(c, 10.0);
    s.beside(k, 2.0).unwrap();
    settle(&mut s);
    sizes(&s, &[64.0 * PI, 36.0 * PI]);
    assert!(s.beside(k, 10.0).is_none());
    // an open line of three pieces
    let mut s = Sketch::default();
    let q = [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (40.0, 20.0)].map(|(x, y)| s.point(x, y));
    let m: Vec<u32> = (0..3).map(|k| s.line(q[k], q[k + 1])).collect();
    let (made, _) = s.beside(m[1], 2.0).unwrap();
    settle(&mut s);
    let ends: Vec<Vec2> = made.iter().filter_map(|c| match s.shape(*c)? { Shape::Line { a, .. } => s.at(a), _ => None }).collect();
    for (e, want) in ends.iter().zip([vec2(0.0, 2.0), vec2(18.0, 2.0), vec2(18.0, 22.0)]) { assert!((*e - want).length() < 1e-6, "{ends:?}"); }
}

#[test]
fn half_an_outline_is_mirrored() {
    let mut s = Sketch::default();
    let q = [(0.0, 0.0), (15.0, 0.0), (15.0, 10.0), (0.0, 25.0)].map(|(x, y)| s.point(x, y));
    let half: Vec<u32> = (0..3).map(|k| s.line(q[k], q[k + 1])).collect();
    let axis = s.line(q[0], q[3]);
    let c = s.point(8.0, 6.0);
    let hole = s.circle(c, 2.0);
    let mut picks = half.clone();
    picks.push(hole);
    let made = s.mirrored(&picks, axis).unwrap();
    assert_eq!(made.len(), 4);
    settle(&mut s);
    s.curves.iter_mut().find(|c| c.id == axis).unwrap().help = true;
    let body = 2.0 * (15.0 * 10.0 + 15.0 * 15.0 / 2.0);
    sizes(&s, &[body - 8.0 * PI, 4.0 * PI, 4.0 * PI]);
    // one half changes, the other one follows
    let v = say(&mut s, Rule::Diameter { curve: hole, value: 4.0.into() });
    set(&mut s, v, 6.0);
    sizes(&s, &[body - 18.0 * PI, 9.0 * PI, 9.0 * PI]);
    // round things too, and the mirror line itself is left out
    let mut s = Sketch::default();
    let (a, b, c) = (s.point(5.0, 0.0), s.point(5.0, 10.0), s.point(5.0, 5.0));
    let (arc, side) = (s.curve(Shape::Arc { center: c, from: a, to: b }), s.line(b, a));
    let (u, v) = (s.point(0.0, -5.0), s.point(0.0, 20.0));
    let axis = s.line(u, v);
    let made = s.mirrored(&[arc, side, axis], axis).unwrap();
    assert_eq!(made.len(), 2);
    settle(&mut s);
    sizes(&s, &[12.5 * PI, 12.5 * PI]);
    assert!(areas(&s).iter().any(|a| a.contains(vec2(-8.0, 5.0))));
}

#[test]
fn it_is_known_what_can_still_move() {
    let (mut s, p, l, _) = plate();
    let r = settle(&mut s);
    assert!(r.free == 2 && r.settled.is_empty());
    let c = s.point(10.0, 10.0);
    let hole = s.circle(c, 3.0);
    for r in s.rule_for("fixed", &[Pick::Point(p[0])]) { say(&mut s, r); }
    let r = settle(&mut s);
    assert_eq!(r.free, 3);
    assert!(p.iter().all(|p| r.settled.contains(p)) && !r.settled.contains(&c) && !r.settled.contains(&hole));
    say(&mut s, Rule::Diameter { curve: hole, value: 6.0.into() });
    for line in [l[0], l[3]] { for r in s.rule_for("apart", &[Pick::Curve(line), Pick::Curve(hole)]) { say(&mut s, r); } }
    let r = settle(&mut s);
    assert!(r.free == 0 && r.settled.contains(&c) && r.settled.contains(&hole), "{r:?}");
}

/// Whatever is picked: everything that is offered can be read, is sound, and mostly works. A size is what it is now, so it
/// changes nothing.
#[test]
fn everything_that_is_offered_can_be_done() {
    let (mut done, mut refused) = (0, 0);
    for seed in 1..=400 {
        let mut r = Rng::new(seed);
        let mut s = Sketch::default();
        let mut at = |s: &mut Sketch| { let (x, y) = (r.range(-30.0, 30.0), r.range(-30.0, 30.0)); s.point(x, y) };
        let q: Vec<u32> = (0..9).map(|_| at(&mut s)).collect();
        s.line(q[0], q[1]);
        s.line(q[1], q[2]);
        s.line(q[3], q[4]);
        let k = r.range(3.0, 12.0);
        s.circle(q[5], k);
        s.circle(q[6], 5.0);
        let (c, f) = (s.at(q[7]).unwrap(), s.at(q[8]).unwrap());
        let e = c + vec2(-(f - c).y, (f - c).x);
        let e = s.point(e.x, e.y);
        s.curve(Shape::Arc { center: q[7], from: q[8], to: e });
        settle(&mut s);
        let mut picks: Vec<Pick> = Vec::new();
        for _ in 0..1 + r.below(3) {
            let p = if r.below(3) == 0 { Pick::Point(q[r.below(9) as usize]) } else { Pick::Curve(s.curves[r.below(6) as usize].id) };
            if !picks.contains(&p) { picks.push(p) }
        }
        for (id, name) in s.offers(&picks) {
            assert!(!name.is_empty());
            if ["mirror", "join", "center"].contains(&id) { continue }
            let rules = s.rule_for(id, &picks);
            assert!(!rules.is_empty(), "seed {seed}: {id} for {picks:?}");
            let mut t = s.clone();
            for rule in rules {
                let size = rule.value().is_some() && id != "apart";
                assert!(!Sketch::name_of(&rule).is_empty());
                let mut u = t.clone();
                u.say(rule.clone());
                assert!(u.is_sound(), "seed {seed}: {rule:?}");
                match try_rule(&mut t, rule, &value) {
                    Ok(_) => { done += 1; if size { for (a, b) in s.points.iter().zip(&t.points) { assert!((a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1]) < 2e-3, "seed {seed}: {id} moved something") } } }
                    Err(_) => refused += 1,
                }
            }
        }
    }
    assert!(done > 700 && refused * 20 < done, "{done} done, {refused} refused");
}

/// Outlines with many corners, rounded, with a copy beside them, mirrored: always sound, all rules hold.
#[test]
fn random_outlines_with_all_tools() {
    let mut count = [0; 3];
    for seed in 1..=300 {
        let mut r = Rng::new(seed);
        let mut s = Sketch::default();
        let n = 3 + r.below(6);
        let q: Vec<u32> = (0..n).map(|k| { let t = (f64::from(k) + r.range(-0.3, 0.3)) / f64::from(n) * 2.0 * PI; let l = r.range(12.0, 40.0); s.point(l * t.cos(), l * t.sin()) }).collect();
        let l: Vec<u32> = (0..q.len()).map(|k| s.line(q[k], q[(k + 1) % q.len()])).collect();
        for p in &q {
            if r.below(2) == 0 { continue }
            let radius = s.room_at(*p).unwrap_or(0.0) * r.range(0.05, 0.4);
            if s.round_corner(*p, radius).is_some() { count[0] += 1; settle(&mut s); }
        }
        let before = areas(&s);
        assert_eq!(before.len(), 1, "seed {seed}");
        let mut t = s.clone();
        // outside there is always room; corners that point inwards need some care, so not too far
        if t.beside(l[0], -r.range(0.2, 1.0)).is_some() {
            count[1] += 1;
            settle(&mut t);
            let a = areas(&t);
            assert!(a.iter().map(|a| a.size).sum::<f64>() > before[0].size, "seed {seed}");
        }
        let (a, b) = (s.point(60.0, -50.0), s.point(70.0, 50.0));
        let axis = s.line(a, b);
        let all: Vec<u32> = s.curves.iter().map(|c| c.id).filter(|c| *c != axis).collect();
        s.mirrored(&all, axis).unwrap();
        count[2] += 1;
        settle(&mut s);
        let a = areas(&s);
        assert!(a.len() == 2 && (a[0].size - a[1].size).abs() < 1e-5 * a[0].size && (a[0].size - before[0].size).abs() < 1e-4 * a[0].size, "seed {seed}");
    }
    assert!(count.iter().all(|c| *c > 250), "{count:?}");
}
