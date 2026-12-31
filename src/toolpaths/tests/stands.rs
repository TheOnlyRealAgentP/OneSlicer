use toolpaths::{Stands, stands_add_up};

/// a box from lo to hi, corners and triangles with their normals outward
fn cube(lo: [f64; 3], hi: [f64; 3]) -> (Vec<[f64; 3]>, Vec<[usize; 3]>) {
    let p = (0..8).map(|i| [if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }]).collect();
    (p, vec![[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]])
}

fn check(boxes: &[([f64; 3], [f64; 3])], angle: f64) -> Stands {
    let mut s = Stands::default();
    for (lo, hi) in boxes {
        let (p, t) = cube(*lo, *hi);
        stands_add_up(&mut s, t.into_iter(), |i| p.get(i).copied(), angle);
    }
    s
}

#[test]
fn a_box_stands_and_nothing_hangs() {
    assert_eq!(check(&[([0., 0., 0.], [20., 10., 5.])], 30.), Stands { foot: 200., hangs: 0., from: 0. });
}

#[test]
fn an_arm_hangs_where_it_begins() {
    let s = check(&[([0., 0., 0.], [20., 10., 50.]), ([20., 0., 46.], [60., 10., 50.])], 30.);
    assert_eq!(s, Stands { foot: 200., hangs: 400., from: 46. });
}

#[test]
fn slopes_count_only_when_flatter_than_the_angle() {
    // an underside that rises 45 degrees
    let p = [[0., 0., 10.], [10., 0., 20.], [0., 10., 10.]];
    let run = |a| { let mut s = Stands::default(); stands_add_up(&mut s, [[0, 2, 1]].into_iter(), |i| p.get(i).copied(), a); s.hangs > 0. };
    assert!(!run(30.) && !run(44.) && run(46.) && run(90.));
}

#[test]
fn broken_meshes_do_no_harm() {
    let p = [[0., 0., 0.], [f64::NAN, 0., 0.], [0., 1., f64::INFINITY]];
    let mut s = Stands::default();
    stands_add_up(&mut s, [[0, 1, 2], [0, 0, 0], [0, 1, 99], [usize::MAX, 1, 2]].into_iter(), |i| p.get(i).copied(), 30.);
    assert_eq!(s, Stands::default());
}

/// Walls straight up from a line of points around an area, with a floor and a ceiling; `z` is their height.
/// Together they make solid parts with shared corners, as files have them.
struct Part {
    p: Vec<[f64; 3]>,
    t: Vec<[usize; 3]>,
}

impl Part {
    fn new() -> Self {
        Part { p: Vec::new(), t: Vec::new() }
    }
    fn at(&mut self, c: [f64; 3]) -> usize {
        self.p.iter().position(|q| *q == c).unwrap_or_else(|| {
            self.p.push(c);
            self.p.len() - 1
        })
    }
    /// four corners, seen from outside against the clock
    fn face(&mut self, c: [[f64; 3]; 4]) {
        let [a, b, c, d] = c.map(|c| self.at(c));
        self.t.extend([[a, b, c], [a, c, d]]);
    }
    /// a part 10 deep: its outline from the front, x and z, against the clock; `floors` are the pieces its undersides are made of
    fn stands(&self, angle: f64) -> Stands {
        let mut s = Stands::default();
        stands_add_up(&mut s, self.t.iter().copied(), |i| self.p.get(i).copied(), angle);
        s
    }
    fn outline(line: &[[f64; 2]], depth: f64) -> Self {
        let mut part = Part::new();
        for i in 0..line.len() {
            let ([x, z], [u, w]) = (line[i], line[(i + 1) % line.len()]);
            part.face([[x, 0., z], [u, 0., w], [u, depth, w], [x, depth, z]].map(|c| c).into_iter().rev().collect::<Vec<_>>().try_into().unwrap());
        }
        part
    }
}

/// two legs and a bar between them
fn gate(span: f64) -> Part {
    Part::outline(&[[0., 0.], [5., 0.], [5., 20.], [5. + span, 20.], [5. + span, 0.], [10. + span, 0.], [10. + span, 25.], [0., 25.]], 10.)
}

#[test]
fn a_bridge_between_two_legs_does_not_hang() {
    let s = gate(30.).stands(30.);
    assert_eq!((s.hangs, s.from), (0., 0.));
    assert!((s.foot - 100.).abs() < 1e-9);
}

#[test]
fn a_bridge_that_is_too_long_hangs() {
    let s = gate(80.).stands(30.);
    assert!(s.hangs > 700. && s.hangs <= 800. && s.from == 20., "{s:?}");
}

#[test]
fn the_arms_of_a_t_hang_but_a_narrow_ledge_does_not() {
    let t = |arm: f64| Part::outline(&[[0., 0.], [10., 0.], [10., 20.], [10. + arm, 20.], [10. + arm, 25.], [-arm, 25.], [-arm, 20.], [0., 20.]], 10.).stands(30.);
    let s = t(20.);
    assert!(s.hangs > 330. && s.hangs < 400. && s.from == 20., "{s:?}"); // two arms of 200 without 2 mm at the stem
    assert_eq!(t(1.5).hangs, 0.);
}

#[test]
fn a_lid_on_four_walls_does_not_hang_but_a_table_top_does() {
    // a ring of squares around (or in place of) the middle one, held at the inner or the outer edge
    let top = |held_inside: bool| {
        let mut part = Part::new();
        let (lo, hi) = (0., 40.);
        let (a, b) = if held_inside { (15., 25.) } else { (0., 40.) };
        // the underside, as a grid of 5 mm
        for x in 0..8 {
            for y in 0..8 {
                let (x, y) = (x as f64 * 5., y as f64 * 5.);
                if held_inside && x >= a && x < b && y >= a && y < b {
                    continue; // the leg
                }
                part.face([[x, y, 10.], [x, y + 5., 10.], [x + 5., y + 5., 10.], [x + 5., y, 10.]]);
            }
        }
        // what goes on from its edges: down where it is held, up where it is not
        let mut wall = |from: f64, to: f64, down: bool| {
            let z = if down { 0. } else { 15. };
            let mut k = from;
            while k < to {
                for (p, q) in [([k, from], [k + 5., from]), ([k, to], [k + 5., to]), ([from, k], [from, k + 5.]), ([to, k], [to, k + 5.])] {
                    part.face([[p[0], p[1], 10.], [q[0], q[1], 10.], [q[0], q[1], z], [p[0], p[1], z]]);
                }
                k += 5.;
            }
        };
        wall(a, b, true);
        if held_inside {
            wall(lo, hi, false);
        }
        part.stands(30.)
    };
    assert_eq!(top(false).hangs, 0.);
    let table = top(true);
    assert!(table.hangs > 1200. && table.hangs < 1500. && table.from == 10., "{table:?}");
}

#[test]
fn the_underside_of_a_ball_hangs() {
    // radius 20, resting on the plate; flatter than 30 degrees up to a ring of radius 10
    let (around, rings) = (96, 96);
    let p = |i: usize, k: usize| {
        let (a, b) = (std::f64::consts::PI * i as f64 / rings as f64, std::f64::consts::TAU * (k % around) as f64 / around as f64);
        [20. * a.sin() * b.cos(), 20. * a.sin() * b.sin(), 20. - 20. * a.cos()]
    };
    let mut part = Part::new();
    for i in 0..rings {
        for k in 0..around {
            part.face([p(i, k), p(i + 1, k), p(i + 1, k + 1), p(i, k + 1)].map(|c| c.map(|v| (v * 1e6).round() / 1e6)));
            let n = part.t.len();
            part.t[n - 2].reverse();
            part.t[n - 1].reverse();
        }
    }
    let s = part.stands(30.);
    assert!(s.hangs > 200. && s.hangs < 330. && s.from < 0.6, "{s:?}");
}

#[test]
fn a_huge_part_does_not_take_long() {
    // 180,000 undersides on a grid with holes in it
    let (n, mut p, mut t) = (300, Vec::new(), Vec::new());
    for y in 0..=n {
        for x in 0..=n {
            p.push([x as f64, y as f64, 10.]);
        }
    }
    for y in 0..n {
        for x in 0..n {
            if x % 3 == 1 && y % 3 == 1 {
                continue;
            }
            let a = y * (n + 1) + x;
            t.extend([[a, a + n + 1, a + n + 2], [a, a + n + 2, a + 1]]);
        }
    }
    let start = std::time::Instant::now();
    let mut s = Stands::default();
    stands_add_up(&mut s, t.iter().copied(), |i| p.get(i).copied(), 30.);
    let whole = t.len() as f64 / 2.;
    assert!((s.hangs - whole).abs() < whole * 0.01, "{s:?} of {whole}");
    assert!(start.elapsed().as_secs_f64() < 3., "{:?}", start.elapsed());
}
