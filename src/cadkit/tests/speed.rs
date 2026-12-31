//! Large drawings stay quick: a typed size, and one that contradicts.
use cadkit::design::Num;
use cadkit::sketch::{Rule, Sketch};
use cadkit::solve::try_rule;
use std::time::{Duration, Instant};

#[test]
fn a_typed_size_in_a_large_drawing() {
    // sixty rectangles, each one hanging on the one before it: the worst case, where everything has to follow
    let mut s = Sketch::default();
    let mut last = None;
    let mut width = (0, 0);
    for k in 0..60 {
        let x = f64::from(k) * 12.0;
        let (p, l) = s.rectangle((x, 0.0), (x + 10.0, 8.0));
        let id = s.say(Rule::Length { line: l[0], value: 10.0.into() });
        if k == 0 { width = (id, l[0]) }
        s.say(Rule::Length { line: l[1], value: 8.0.into() });
        if let Some(q) = last {
            s.say(Rule::Across { p: q, q: p[0], value: 2.0.into() });
            s.say(Rule::Up { p: q, q: p[0], value: 0.0.into() });
        }
        last = Some(p[1]);
    }
    let value = |r: &Rule| match r.value()? { Num::Value(v) => Some(*v), Num::Formula { .. } => None };
    s.rules.retain(|r| r.id != width.0);
    let t = Instant::now();
    try_rule(&mut s, Rule::Length { line: width.1, value: 14.0.into() }, &value).unwrap();
    let typed = t.elapsed();
    // the first one got wider to the right, and all others moved along
    let end = s.at(last.unwrap()).unwrap();
    assert!((end.x - (59.0 * 12.0 + 14.0)).abs() < 1e-6 && s.points[0].at == [0.0, 0.0], "{end:?} {:?}", s.points[0]);
    let t = Instant::now();
    let said = s.rules.iter().find(|r| matches!(r.rule, Rule::Length { line, .. } if line == width.1)).unwrap().id;
    assert_eq!(try_rule(&mut s, Rule::Length { line: width.1, value: 20.0.into() }, &value).unwrap_err(), Some(said));
    let refused = t.elapsed();
    println!("typed {typed:?}, refused {refused:?}");
    // with room for slow computers and test builds
    assert!(typed < Duration::from_secs(4) && refused < Duration::from_secs(8), "{typed:?} {refused:?}");
}

/// "Print this" with a downloaded model of 160,000 triangles must not make people wait.
#[test]
fn a_large_model_goes_to_the_plate_at_once() {
    use cadkit::design::Source;
    use cadkit::session::Session;
    // a ball of 160,000 triangles, as a file has it
    let (n, m) = (400u32, 200u32);
    let mut c = Vec::new();
    for i in 0..=m { for j in 0..n { let (a, b) = (f64::from(i) / f64::from(m) * std::f64::consts::PI, f64::from(j) / f64::from(n) * std::f64::consts::TAU); c.push([(20.0 * a.sin() * b.cos()) as f32, (20.0 * a.sin() * b.sin()) as f32, (-20.0 * a.cos()) as f32]) } }
    let mut t = Vec::new();
    for i in 0..m { for j in 0..n { let (p, q) = (i * n + j, i * n + (j + 1) % n); if i > 0 { t.push([p, q, q + n]) } if i + 1 < m { t.push([p, q + n, p + n]) } } }
    let s = Session::new(|| {});
    s.open(c, t, Source::default(), Default::default());
    assert!(s.settle(Duration::from_secs(120)));
    let start = Instant::now();
    let p = s.for_plate().unwrap();
    println!("to the plate in {:?}, {} triangles", start.elapsed(), p[0].mesh.triangles.len());
    assert!(p[0].mesh.bad == 0 && p[0].mesh.triangles.len() > 100_000 && start.elapsed() < Duration::from_secs(3));
}
