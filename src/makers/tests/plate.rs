//! Plates from drawings with very many lines: the right area for every fill rule, closed whatever crosses, quick, and stopped within a second.
use makers::{CANCELED, plate::{NO_NUMBER, TOO_TANGLED, TOO_WIDE, plate, sweep}};
use solidkit::{Job, Limits, SlicerMesh, Vec2, make::FillRule, make::FillRule::{EvenOdd, NonZero}, rng::Rng, vec2};
use std::{collections::HashMap, f64::consts::TAU, time::{Duration, Instant}};

type Ring = Vec<Vec2>;

fn volume(m: &SlicerMesh) -> f64 {
    m.triangles.iter().map(|t| {
        let [a, b, c] = t.map(|i| m.positions[i as usize].map(f64::from));
        a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0])
    }).sum::<f64>() / 6.0
}
/// Every side has as many triangles one way as the other, by numbers and also when corners at the same place are one, as in a file.
fn sound(m: &SlicerMesh, what: &str) {
    assert_eq!(m.bad, 0, "{what}");
    let mut at = HashMap::new();
    let place: Vec<u32> = m.positions.iter().map(|p| { let n = at.len() as u32; *at.entry(p.map(|v| (v + 0.0).to_bits())).or_insert(n) }).collect();
    for by_place in [false, true] {
        let mut sides: HashMap<(u32, u32), i32> = HashMap::new();
        for t in &m.triangles {
            let t = if by_place { t.map(|c| place[c as usize]) } else { *t };
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] { if a != b { *sides.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 } } }
        }
        assert!(sides.values().all(|n| *n == 0), "{what} is open");
    }
}
fn made(rings: &[Ring], rule: FillRule) -> SlicerMesh {
    plate(rings, rule, 10.0, &Job::new()).unwrap()
}
fn boxed(x: f64, y: f64, w: f64, h: f64) -> Ring {
    vec![vec2(x, y), vec2(x + w, y), vec2(x + w, y + h), vec2(x, y + h)]
}
fn turned(mut r: Ring) -> Ring { r.reverse(); r }
fn ray(turn: f64) -> Vec2 { vec2(turn.cos(), turn.sin()) }

/// The area by the fill rule, worked out in another way: bands between all heights where something begins, ends or crosses. Slow and simple.
fn area(rings: &[Ring], rule: FillRule) -> f64 {
    let lines: Vec<(Vec2, Vec2)> = rings.iter().flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()]))).filter(|l| l.0.y != l.1.y).collect();
    let mut h: Vec<f64> = lines.iter().flat_map(|l| [l.0.y, l.1.y]).collect();
    for (i, &(a, b)) in lines.iter().enumerate() { for &(c, d) in &lines[i + 1..] {
        let k = (b - a).cross(d - c);
        if k != 0.0 { let (s, t) = ((c - a).cross(d - c) / k, (c - a).cross(b - a) / k); if (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t) { h.push(a.y + (b.y - a.y) * s) } }
    } }
    h.sort_by(f64::total_cmp);
    h.windows(2).map(|w| {
        let m = (w[0] + w[1]) / 2.0;
        let mut x: Vec<(f64, i32)> = lines.iter().filter(|l| l.0.y.min(l.1.y) < m && l.0.y.max(l.1.y) > m).map(|l| (l.0.x + (l.1.x - l.0.x) * (m - l.0.y) / (l.1.y - l.0.y), if l.1.y > l.0.y { 1 } else { -1 })).collect();
        x.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut wind = 0;
        x.windows(2).map(|p| { wind += p[0].1; if if rule == EvenOdd { wind % 2 != 0 } else { wind != 0 } { p[1].0 - p[0].0 } else { 0.0 } }).sum::<f64>() * (w[1] - w[0])
    }).sum()
}
fn right(rings: &[Ring], rule: FillRule, what: &str) {
    let (m, a) = (made(rings, rule), area(rings, rule));
    sound(&m, what);
    let v = volume(&m) / 10.0;
    assert!((v - a).abs() < 1e-4 * (1.0 + a), "{what}, {rule:?}: {v} is not {a}");
}

#[test]
fn what_is_inside_follows_the_fill_rule() {
    let (big, small, dot) = (boxed(0.0, 0.0, 40.0, 40.0), boxed(10.0, 10.0, 20.0, 20.0), boxed(15.0, 15.0, 10.0, 10.0));
    let v = |rings: &[Ring], rule| { let m = made(rings, rule); sound(&m, "a box"); volume(&m) };
    let near = |a: f64, b: f64| assert!((a - b).abs() < 0.01, "{a} is not {b}");
    for (hole, open, full) in [(small.clone(), 12_000.0, 16_000.0), (turned(small.clone()), 12_000.0, 12_000.0)] {
        near(v(&[big.clone(), hole.clone()], EvenOdd), open);
        near(v(&[big.clone(), hole], NonZero), full);
    }
    near(v(&[big.clone(), small.clone(), dot.clone()], EvenOdd), 13_000.0);
    near(v(&[big.clone(), turned(small.clone()), dot.clone()], NonZero), 13_000.0);
    // side by side, touching at a corner, along a side, the same twice
    near(v(&[boxed(0.0, 0.0, 5.0, 5.0), boxed(20.0, 0.0, 5.0, 5.0)], EvenOdd), 500.0);
    near(v(&[boxed(0.0, 0.0, 5.0, 5.0), boxed(5.0, 5.0, 5.0, 5.0)], EvenOdd), 500.0);
    near(v(&[boxed(0.0, 0.0, 5.0, 5.0), boxed(5.0, 0.0, 5.0, 5.0)], EvenOdd), 500.0);
    near(v(&[boxed(0.0, 0.0, 5.0, 5.0), boxed(5.0, 1.0, 5.0, 3.0)], NonZero), 400.0);
    near(v(&[dot.clone(), dot.clone()], NonZero), 1_000.0);
    assert!(made(&[dot.clone(), dot], EvenOdd).triangles.is_empty());
    // a bow and a star
    near(v(&[vec![vec2(0.0, 0.0), vec2(10.0, 10.0), vec2(10.0, 0.0), vec2(0.0, 10.0)]], NonZero), 500.0);
    let star: Ring = (0..5).map(|i| ray(TAU * 2.0 * i as f64 / 5.0) * 20.0).collect();
    right(&[star.clone()], EvenOdd, "a star");
    right(&[star], NonZero, "a star");
}

#[test]
fn nothing_and_nonsense() {
    let line = vec![vec2(0.0, 0.0), vec2(5.0, 0.0), vec2(9.0, 0.0), vec2(2.0, 0.0)];
    for r in [vec![], vec![vec![]], vec![vec![vec2(1.0, 1.0)]], vec![vec![vec2(1.0, 1.0); 9]], vec![line]] { assert!(made(&r, EvenOdd).triangles.is_empty(), "{r:?}") }
    let say = |p: Vec2| plate(&[vec![vec2(0.0, 0.0), vec2(1.0, 0.0), p]], EvenOdd, 10.0, &Job::new()).unwrap_err().msg;
    assert_eq!(say(vec2(f64::NAN, 1.0)), NO_NUMBER);
    assert_eq!(say(vec2(0.0, f64::INFINITY)), NO_NUMBER);
    assert_eq!(say(vec2(0.0, 1e12)), TOO_WIDE);
}

/// Outlines that cross as they like, half of them on whole numbers, where corners fall on lines and lines on each other.
#[test]
fn whatever_crosses_is_closed_and_has_the_right_area() {
    let mut r = Rng::new(20261231);
    let mut n = |to: usize| ((r.unit() * to as f64) as usize).min(to - 1);
    for round in 0..400 {
        let whole = round % 2 == 0;
        let rings: Vec<Ring> = (0..1 + n(4)).map(|_| (0..3 + n(14)).map(|_| if whole { vec2(n(12) as f64, n(12) as f64) } else { vec2(n(1 << 30) as f64, n(1 << 30) as f64) * (50.0 / (1u32 << 30) as f64) }).collect()).collect();
        for rule in [EvenOdd, NonZero] {
            if area(&rings, rule) < 1e-9 { assert!(made(&rings, rule).triangles.is_empty()); continue }
            right(&rings, rule, &format!("round {round}"));
        }
    }
}

/// `n` waves side by side, 3 wide each, in 9 pieces, closed by one long line through all of them.
fn waves(n: usize) -> Ring {
    let mut r = vec![vec2(0.0, 0.0)];
    for i in 0..n { for k in 1..=9 { let u = k as f64 / 9.0; let v = 1.0 - u; r.push(vec2(3.0 * (i as f64 + u), 3.0 * v * v * u - 6.0 * v * u * u) * 0.25) } }
    r
}
#[test]
fn tens_of_thousands_of_waves() {
    let r = waves(20_000);
    let want: f64 = r.windows(2).map(|w| { let (a, b) = (w[0], w[1]); let d = b.x - a.x; if a.y * b.y < 0.0 { d * (a.y * a.y + b.y * b.y) / (a.y - b.y).abs() / 2.0 } else { d * (a.y + b.y).abs() / 2.0 } }).sum();
    let at = Instant::now();
    for rule in [EvenOdd, NonZero] {
        let m = made(&[r.clone()], rule);
        sound(&m, "waves");
        assert!((volume(&m) / 10.0 - want).abs() < 1e-3 * want, "{} is not {want}", volume(&m) / 10.0);
    }
    assert!(at.elapsed() < Duration::from_secs(20), "{:?}", at.elapsed());
}

/// lines from everywhere to everywhere: `n` of them cross about n * n / 5 times
fn tangle(n: usize) -> Ring {
    let mut r = Rng::new(7);
    (0..n).map(|_| vec2(r.unit(), r.unit()) * 200.0).collect()
}
#[test]
fn a_tangle_is_refused_in_time() {
    let small = made(&[tangle(400)], EvenOdd);
    sound(&small, "a tangle");
    let at = Instant::now();
    for n in [4_000, 60_000] { assert_eq!(plate(&[tangle(n)], EvenOdd, 10.0, &Job::new()).unwrap_err().msg, TOO_TANGLED) }
    // all lines through one place
    let spokes: Vec<Ring> = (0..30_000).map(|i| { let d = ray(TAU * i as f64 / 60_000.0) * 90.0; vec![d, d * -1.0, vec2(-d.y, d.x) * 1e-4 - d] }).collect();
    let _ = plate(&spokes, EvenOdd, 10.0, &Job::with_limits(Limits { time: Some(Duration::from_secs(10)), ..Default::default() }));
    assert!(at.elapsed() < Duration::from_secs(40), "{:?}", at.elapsed());
}

#[test]
fn it_stops_within_a_second() {
    for (what, r) in [("waves", waves(50_000)), ("a tangle", tangle(60_000))] {
        for wait in [0, 30, 120, 400, 900] {
            let job = Job::new();
            let other = job.clone();
            let t = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(wait)); other.cancel(); Instant::now() });
            let answer = plate(std::slice::from_ref(&r), EvenOdd, 10.0, &job);
            let late = t.join().unwrap().elapsed();
            if let Err(e) = answer { assert!(e.msg == CANCELED || e.msg == TOO_TANGLED, "{e:?}") }
            assert!(late < Duration::from_secs(1), "{what} canceled after {wait} ms went on for {late:?}");
        }
    }
}

#[test]
fn the_work_of_a_sweep() {
    assert_eq!(sweep(&[]), [0.0, 0.0]);
    // two heights with two sides, and one beginning
    assert_eq!(sweep(&[boxed(0.0, 0.0, 5.0, 5.0)]), [6.0, 6.0]);
    assert_eq!(sweep(&[vec![vec2(1.0, 1.0); 5], vec![], vec![vec2(f64::NAN, 0.0), vec2(0.0, 0.0)]]), [0.0, 0.0]);
    let of = |n: usize| sweep(&[waves(n)]);
    // side by side it grows with the square, along them it does not
    let (a, b) = (of(5_000), of(10_000));
    assert!(b[0] / a[0] > 3.5 && b[0] / a[0] < 4.5, "{a:?} {b:?}");
    assert!(b[1] / a[1] < 2.5 && b[1] < 1e6, "{a:?} {b:?}");
    let back = sweep(&[waves(5_000).iter().map(|p| vec2(-p.y, p.x)).collect()]);
    assert_eq!([back[1], back[0]], a);
    // a sheet of 70 x 70 round holes with 48 corners each is little work
    let lace: Vec<Ring> = (0..4_900).map(|i| (0..48).map(|k| vec2((i % 70) as f64, (i / 70) as f64) * 2.0 + ray(TAU * k as f64 / 48.0) * 0.7).collect()).collect();
    assert!(sweep(&lace)[0] < 3e7, "{:?}", sweep(&lace));
}
