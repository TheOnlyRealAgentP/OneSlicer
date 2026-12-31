//! Graded infill: what stays where, and that no end hangs loose.
use toolpaths::{GradedFamily as Family, GradedLine as Line, GradedObject as Object, Grading, TallSection as Section, graded_steps as steps};

type P = [f64; 2];
fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<P> { vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]] }
fn layers(n: usize, at: impl Fn(usize) -> Vec<Vec<Vec<P>>>) -> Object {
    Object::new(&(0..n).map(|i| Section { top: 0.2 * (i + 1) as f64, height: 0.2, islands: at(i) }).collect::<Vec<_>>())
}
fn family(degrees: f64, first: f64, spacing: f64) -> Family {
    let (s, c) = degrees.to_radians().sin_cos();
    Family { normal: [c, s], first, spacing }
}
/// all lines of the families within a box, cut to it
fn pattern(families: &[Family], [x0, y0, x1, y1]: [f64; 4]) -> Vec<Line> {
    let mut out = vec![];
    for (k, f) in families.iter().enumerate() {
        let way = [-f.normal[1], f.normal[0]];
        for n in -600..600 {
            let o = f.first + n as f64 * f.spacing;
            let p = [f.normal[0] * o, f.normal[1] * o];
            let (mut a, mut b) = (-1e4f64, 1e4f64);
            for (v, d, lo, hi) in [(p[0], way[0], x0, x1), (p[1], way[1], y0, y1)] {
                if d.abs() < 1e-9 { if v < lo || v > hi { (a, b) = (1., 0.) } } else { let (s, t) = ((lo - v) / d, (hi - v) / d); (a, b) = (a.max(s.min(t)), b.min(s.max(t))) }
            }
            if b - a > 0.1 { out.push(Line { from: [p[0] + way[0] * a, p[1] + way[1] * a], to: [p[0] + way[0] * b, p[1] + way[1] * b], family: k as u32 }) }
        }
    }
    out
}
fn away(p: P, a: P, b: P) -> f64 {
    let (d, e) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let t = ((d[0] * e[0] + d[1] * e[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0., 1.);
    (e[0] - t * d[0]).hypot(e[1] - t * d[1])
}
fn length(l: &[Vec<P>]) -> f64 { l.iter().flat_map(|l| l.windows(2)).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum() }
/// the farthest any end is from another line and from the box
fn loosest(l: &[Vec<P>], b: [f64; 4]) -> f64 {
    let mut worst = 0f64;
    for (i, a) in l.iter().enumerate() {
        for p in [a[0], a[a.len() - 1]] {
            let wall = (p[0] - b[0]).abs().min((p[0] - b[2]).abs()).min((p[1] - b[1]).abs()).min((p[1] - b[3]).abs());
            let line = l.iter().enumerate().filter(|x| x.0 != i).flat_map(|x| x.1.windows(2)).map(|w| away(p, w[0], w[1])).fold(1e9, f64::min);
            worst = worst.max(wall.min(line));
        }
    }
    worst
}
fn in_ring(l: &[Vec<P>], b: [f64; 4], from: f64, to: f64) -> f64 {
    // length of what lies between two distances from the box, in small pieces
    let mut sum = 0.;
    for w in l.iter().flat_map(|l| l.windows(2)) {
        let n = 200;
        let part = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) / n as f64;
        for k in 0..n { let t = (k as f64 + 0.5) / n as f64; let p = [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t]; let d = (p[0] - b[0]).min(b[2] - p[0]).min(p[1] - b[1]).min(b[3] - p[1]); if d >= from && d < to { sum += part } }
    }
    sum
}
const BOX: [f64; 4] = [1., 1., 99., 99.];
fn grading(steps: u32, depth: f64) -> Grading { Grading { steps, depth, walls: 1., top: 1., near_walls: true, short: 0.1 } }

#[test]
fn halvings_never_go_below_what_is_wanted() {
    assert_eq!((steps(15., 5.), steps(20., 5.), steps(40., 5.), steps(10., 10.), steps(5., 20.)), (1, 2, 3, 0, 0));
    assert_eq!((steps(0., 5.), steps(20., 0.), steps(f64::NAN, 5.), steps(100., 0.001)), (0, 0, 0, 6));
}

#[test]
fn each_zone_has_half_the_lines_and_no_end_is_loose() {
    let o = layers(500, |_| vec![vec![rect(0., 0., 100., 100.)]]);
    for (what, families) in [
        ("grid", vec![family(45., 0.3, 1.), family(135., -0.4, 1.)]),
        ("grid along the walls", vec![family(0., 0.3, 1.), family(90., 0.7, 1.)]),
        ("triangles", vec![family(0., 0., 1.), family(60., 0., 1.), family(120., 0., 1.)]),
        ("cubic somewhere", vec![family(10., 1.1, 1.), family(70., -1.1, 1.), family(130., 1.1, 1.)]),
        ("lines", vec![family(45., 0.3, 0.7)]),
        ("lines along the walls", vec![family(90., 0.3, 0.7)]),
    ] {
        let lines = pattern(&families, BOX);
        let all: f64 = length(&lines.iter().map(|l| vec![l.from, l.to]).collect::<Vec<_>>());
        // A zone is only a few lines wide. Where a line along the walls falls into it by chance counts too much, so the share is
        // taken over all places the lines can lie in.
        let moved: Vec<Vec<Family>> = (0..8).map(|k| families.iter().map(|f| Family { first: f.first + k as f64 * f.spacing, ..*f }).collect()).collect();
        for steps in 1..4 {
            let of_all: Vec<(Vec<Vec<P>>, Vec<Vec<P>>)> = moved.iter().map(|f| { let l = pattern(f, BOX); (o.grade(100, f, &l, &grading(steps, 18.)), l.iter().map(|l| vec![l.from, l.to]).collect()) }).collect();
            let got = o.grade(100, &families, &lines, &grading(steps, 18.));
            assert!(loosest(&got, BOX) <= 0.1 + 1e-6, "{what} {steps}: an end is {} mm from anything", loosest(&got, BOX));
            assert!(length(&got) < all, "{what}");
            // well inside of each zone; ends reach further than their zone, up to the next line that stays
            for zone in 0..=steps {
                let wide = 18. / steps as f64;
                let (from, to) = if zone == steps { (30., 50.) } else { (zone as f64 * wide + wide * 0.7, (zone + 1) as f64 * wide * 0.98) };
                let share = of_all.iter().map(|x| in_ring(&x.0, BOX, from, to)).sum::<f64>() / of_all.iter().map(|x| in_ring(&x.1, BOX, from, to)).sum::<f64>();
                let want = 0.5f64.powi(zone as i32);
                assert!(share > want * if zone == steps { 0.93 } else { 0.7 } && share < want * if zone == steps { 1.08 } else { 1.9 }, "{what}, {steps} steps, zone {zone}: {share:.3} instead of {want}");
            }
        }
        // without steps nothing changes
        let same = o.grade(100, &families, &lines, &grading(0, 18.));
        assert!(same.len() == lines.len() && same.iter().zip(&lines).all(|(a, b)| a[..] == [b.from, b.to]));
    }
}

#[test]
fn dense_under_the_top_and_under_a_ledge() {
    // 20 mm high; from 12 mm on only the left half goes on
    let o = layers(100, |i| vec![vec![if i < 60 { rect(0., 0., 100., 100.) } else { rect(0., 0., 50., 100.) }]]);
    let families = [family(45., 0., 3.), family(135., 0., 3.)];
    let lines = pattern(&families, BOX);
    let only_top = Grading { near_walls: false, ..grading(1, 4.) };
    let part = |l: &[Vec<P>], left: bool| -> f64 { l.iter().flat_map(|l| l.windows(2)).filter(|w| ((w[0][0] + w[1][0]) / 2. < 50.) == left).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum() };
    let full: Vec<Vec<P>> = lines.iter().map(|l| vec![l.from, l.to]).collect();
    let all = length(&full);
    // far below everything: half of it
    let low = o.grade(10, &families, &lines, &only_top);
    assert!((length(&low) / all - 0.5).abs() < 0.03 && loosest(&low, BOX) < 0.11, "{}", length(&low) / all);
    // 1 + 4 mm under the ledge: dense on the right, light on the left
    let mid = o.grade(40, &families, &lines, &only_top);
    assert!(part(&mid, false) > 0.9 * part(&full, false) && part(&mid, true) < 0.65 * part(&full, true), "{} {}", part(&mid, false) / part(&full, false), part(&mid, true) / part(&full, true));
    assert!(loosest(&mid, BOX) <= 0.1 + 1e-6);
    // under the very top: all of it
    let left = pattern(&families, [1., 1., 49., 99.]);
    assert_eq!(length(&o.grade(80, &families, &left, &only_top)), length(&left.iter().map(|l| vec![l.from, l.to]).collect::<Vec<_>>()));
}

#[test]
fn a_plane_of_the_cubic_keeps_its_number_on_the_way_up() {
    // as in the engine: the lines move sideways with the height, by more than their distance in the end
    let o = layers(400, |_| vec![vec![rect(0., 0., 100., 100.)]]);
    let mut last: Option<Vec<f64>> = None;
    for i in 100..200 {
        let dx = 0.5f64.sqrt() * 0.2 * i as f64;
        let f = [family(0., -dx, 3.), family(60., dx, 3.), family(120., -dx, 3.)];
        let got = o.grade(i, &f, &pattern(&f, BOX), &grading(1, 10.));
        // the lines of the first family that go through the middle
        let mut x: Vec<f64> = got.iter().filter(|l| (l[0][0] - l[1][0]).abs() < 1e-6 && l[0][1].min(l[1][1]) < 45. && l[0][1].max(l[1][1]) > 55. && (35.0..65.).contains(&l[0][0])).map(|l| l[0][0]).collect();
        x.sort_by(f64::total_cmp);
        assert!(x.windows(2).all(|w| (w[1] - w[0] - 6.).abs() < 1e-6) && x.len() >= 4, "{x:?}");
        if let Some(l) = &last { assert!(x[1..x.len() - 1].iter().all(|x| l.iter().any(|y| (x - y).abs() < 0.2)), "jumped at {i}: {l:?} {x:?}") }
        last = Some(x);
    }
}

#[test]
fn holes_islands_and_nonsense() {
    // a hole in the middle: dense around it as well
    let ring = |_: usize| vec![vec![rect(0., 0., 100., 100.), rect(45., 45., 10., 10.)], vec![rect(200., 0., 8., 8.)]];
    let o = layers(300, ring);
    let f = [family(0., 0., 2.), family(90., 0., 2.)];
    let mut lines = pattern(&f, [1., 1., 44., 99.]);
    lines.extend(pattern(&f, [56., 1., 99., 99.]));
    let got = o.grade(50, &f, &lines, &grading(2, 8.));
    let near = got.iter().flat_map(|l| l.windows(2)).filter(|w| away([42., 50.], w[0], w[1]) < 1.05).count();
    let far = got.iter().flat_map(|l| l.windows(2)).filter(|w| away([22., 30.], w[0], w[1]) < 1.05).count();
    assert!(near >= 2 && far <= 1, "{near} {far}");
    for l in [&lines[..], &[], &[Line { from: [5., 5.], to: [5., 5.], family: 0 }], &[Line { from: [f64::NAN, 5.], to: [5., 9.], family: 0 }]] {
        for at in [0, 299, 300, 100_000] { o.grade(at, &f, l, &grading(3, 5.)); }
    }
    // a family that is not there: as it was
    assert_eq!(o.grade(5, &f, &[Line { from: [1., 1.], to: [9., 1.], family: 7 }], &grading(1, 5.)), vec![vec![[1., 1.], [9., 1.]]]);
    assert!(Object::new(&[]).grade(0, &f, &lines, &grading(1, 5.)).len() == lines.len());
}
