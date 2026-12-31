//! Lines for an overhang without support: arcs that grow out of what is already there.
//!
//! A straight line over the edge has nothing to lie on. An arc around a point on the edge has: the arc before it, over its whole length. So the
//! overhang is filled with arcs, each one line wider than the last; where they come to an end, new ones start at the rim of what is printed. The
//! method is the one of the open "arc overhang" scripts (stmcculloch on GitHub); this is written anew, on a grid, so that three things hold
//! by construction: no piece of a line starts or ends in the air, no line leaves the area, and the order is one in which it can be printed.

use std::collections::BinaryHeap;

pub type P = [f64; 2];
pub type Ring = Vec<P>;

#[derive(Clone, Copy, Debug)]
pub struct Rule {
    /// from line to line; less than the width of a line, so that they hold on to each other
    pub spacing: f64,
    /// the widest arc: beyond it lines get long and hang through
    pub widest: f64,
    /// the way straight lines of a bridge would go, in radians: where nearly all of them reach firm ground at both ends, a bridge is better
    pub bridge: Option<f64>,
}

/// A bridge carries itself when this share of what hangs lies between two firm ends.
const BRIDGED: f64 = 0.85;

pub struct Arcs {
    /// in the order in which they have to be printed
    pub lines: Vec<Vec<P>>,
    /// mm² of the overhang that no line reaches
    pub left: f64,
    /// mm² of the overhang
    pub area: f64,
}

/// More cells than this are not worked out: an overhang of 300 x 300 mm is a job for supports.
const MOST: usize = 40_000_000;
/// cells for one spacing
const FINE: f64 = 8.;

#[derive(Clone, Copy, PartialEq)]
enum Cell {
    Out,
    Free,
    Done,
}

struct Grid {
    at: P,
    h: f64,
    w: usize,
    n: usize,
    cells: Vec<Cell>,
}

impl Grid {
    fn index(&self, p: P) -> Option<usize> {
        let (x, y) = ((p[0] - self.at[0]) / self.h, (p[1] - self.at[1]) / self.h);
        (x >= 0. && y >= 0. && x < self.w as f64 && y < self.n as f64).then(|| y as usize * self.w + x as usize)
    }
    fn get(&self, p: P) -> Cell {
        self.index(p).map_or(Cell::Out, |i| self.cells[i])
    }
    fn middle(&self, i: usize) -> P {
        [self.at[0] + ((i % self.w) as f64 + 0.5) * self.h, self.at[1] + ((i / self.w) as f64 + 0.5) * self.h]
    }
    /// every cell whose middle is inside of the rings (even-odd: holes are rings too)
    fn paint(&mut self, rings: &[Ring], mut to: impl FnMut(&mut Cell)) {
        let mut cuts = Vec::new();
        for row in 0..self.n {
            let y = self.at[1] + (row as f64 + 0.5) * self.h;
            cuts.clear();
            for r in rings {
                for (a, b) in r.iter().zip(r.iter().cycle().skip(1)) {
                    if (a[1] <= y) != (b[1] <= y) { cuts.push(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0])) }
                }
            }
            cuts.sort_by(f64::total_cmp);
            for c in cuts.chunks_exact(2) {
                let cell = |x: f64| ((x - self.at[0]) / self.h - 0.5).ceil().max(0.) as usize;
                for x in cell(c[0])..cell(c[1]).min(self.w) { to(&mut self.cells[row * self.w + x]) }
            }
        }
    }
    /// how far every cell is from the next one that is not wanted, in mm: two passes over the grid, good to a few percent
    fn distance(&self, wanted: impl Fn(Cell) -> bool) -> Vec<f32> {
        let (w, n) = (self.w, self.n);
        let mut d: Vec<f32> = self.cells.iter().map(|c| if wanted(*c) { f32::MAX } else { 0. }).collect();
        let (one, across) = (self.h as f32, self.h as f32 * std::f32::consts::SQRT_2);
        for y in 0..n {
            for x in 0..w {
                let i = y * w + x;
                if d[i] == 0. { continue }
                let mut v = if x == 0 || y == 0 { one } else { (d[i - 1] + one).min(d[i - w] + one).min(d[i - w - 1] + across) };
                if y > 0 && x + 1 < w { v = v.min(d[i - w + 1] + across) }
                d[i] = d[i].min(v);
            }
        }
        for y in (0..n).rev() {
            for x in (0..w).rev() {
                let i = y * w + x;
                if d[i] == 0. { continue }
                let mut v = if x + 1 == w || y + 1 == n { one } else { (d[i + 1] + one).min(d[i + w] + one).min(d[i + w + 1] + across) };
                if y + 1 < n && x > 0 { v = v.min(d[i + w - 1] + across) }
                d[i] = d[i].min(v);
            }
        }
        d
    }
}

/// `area`: where the lines go, their middles; `firm`: what carries them, the layer below. Both as rings, holes included. The area may reach over
/// what is firm; only what hangs is filled.
pub fn arcs(area: &[Ring], firm: &[Ring], rule: Rule) -> Option<Arcs> {
    let Rule { spacing, widest, bridge } = rule;
    if !(spacing > 0.05 && spacing < 5. && widest > 2. * spacing) || area.iter().chain(firm).flatten().flatten().any(|v| !v.is_finite()) { return None }
    let h = spacing / FINE;
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in area.iter().flatten() { for k in 0..2 { low[k] = low[k].min(p[k]); high[k] = high[k].max(p[k]) } }
    if low[0] >= high[0] || low[1] >= high[1] { return None }
    // room around it, for the middles of the arcs lie in what is firm
    let edge = 8. * spacing;
    let (w, n) = (((high[0] - low[0] + 2. * edge) / h).ceil(), ((high[1] - low[1] + 2. * edge) / h).ceil());
    if w * n > MOST as f64 { return None }
    let mut g = Grid { at: [low[0] - edge, low[1] - edge], h, w: w as usize, n: n as usize, cells: vec![Cell::Out; w as usize * n as usize] };
    g.paint(area, |c| *c = Cell::Free);
    g.paint(firm, |c| *c = Cell::Done);
    let all = g.cells.iter().filter(|c| **c == Cell::Free).count();
    let mut out = Arcs { lines: vec![], left: 0., area: all as f64 * h * h };
    if all == 0 { return Some(out) }
    if bridge.is_some_and(|a| bridged(&g, a) >= BRIDGED) { return None }

    // An arc finds most room far from where the area ends.
    let room = g.distance(|c| c != Cell::Out);
    let near = |g: &Grid, i: usize| { let (x, y) = (i % g.w, i / g.w); x > 0 && y > 0 && x + 1 < g.w && y + 1 < g.n && [i - 1, i + 1, i - g.w, i + g.w].iter().any(|&k| g.cells[k] == Cell::Free) };
    let mut rims: BinaryHeap<(u32, usize)> = (0..g.cells.len()).filter(|&i| g.cells[i] == Cell::Done && near(&g, i)).map(|i| (rank(room[i]), i)).collect();

    // the first arc is not a dot: its middle lies this far back in what carries it
    let smallest = 1.5 * spacing;
    let mut there = None;
    while let Some((_, i)) = rims.pop() {
        if !near(&g, i) { continue }
        let rim = g.middle(i);
        // away from the air
        let (mut back, reach) = ([0.; 2], (smallest / h) as i64);
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                if dx * dx + dy * dy > reach * reach { continue }
                let s = match g.get([rim[0] + dx as f64 * h, rim[1] + dy as f64 * h]) { Cell::Done => 1., Cell::Free => -1., Cell::Out => 0. };
                back[0] += s * dx as f64;
                back[1] += s * dy as f64;
            }
        }
        let long = back[0].hypot(back[1]);
        let by = if long > 0. { smallest - spacing / 2. } else { 0. };
        let c = [rim[0] + back[0] / long.max(1e-9) * by, rim[1] + back[1] / long.max(1e-9) * by];
        let mut r = smallest;
        let mut quiet = 0;
        while r <= widest {
            let made = ring(&g, c, r, spacing);
            if made.is_empty() {
                quiet += 1;
                // the first ones may still lie in what is there already
                if quiet > 3 { break }
            } else { quiet = 0 }
            for mut l in made {
                // the head goes on where it is
                if let Some(t) = there { if far(t, l[0]) > far(t, l[l.len() - 1]) { l.reverse() } }
                there = l.last().copied();
                cover(&mut g, &l, spacing, &mut |g, i| if near(g, i) { rims.push((rank(room[i]), i)) });
                out.lines.push(l);
            }
            r += spacing;
        }
    }
    // Where the last arc ended nearly a line before the edge, one more line goes along the edge: the walls come next and want something beside them.
    for ring in area {
        for l in edge_of(&g, ring, spacing) {
            cover(&mut g, &l, spacing, &mut |_, _| {});
            out.lines.push(l);
        }
    }
    out.left = g.cells.iter().filter(|c| **c == Cell::Free).count() as f64 * h * h;
    Some(out)
}

/// The share of the free area on straight lines in this direction that begin and end on firm ground.
fn bridged(g: &Grid, angle: f64) -> f64 {
    let (s, c) = angle.sin_cos();
    let middle = [g.at[0] + g.w as f64 * g.h / 2., g.at[1] + g.n as f64 * g.h / 2.];
    let reach = (g.w as f64).hypot(g.n as f64) * g.h / 2.;
    let n = (reach / g.h).ceil() as i64;
    let (mut all, mut held) = (0usize, 0usize);
    // every third line is enough to tell
    for i in (-n..=n).step_by(3) {
        let (mut run, mut firm) = (0usize, false);
        for k in -n..=n {
            let (a, b) = (k as f64 * g.h, i as f64 * g.h);
            match g.get([middle[0] + a * c - b * s, middle[1] + a * s + b * c]) {
                Cell::Free => run += 1,
                there => {
                    all += run;
                    if firm && there == Cell::Done { held += run }
                    (run, firm) = (0, there == Cell::Done);
                }
            }
        }
        all += run;
    }
    if all == 0 { 0. } else { held as f64 / all as f64 }
}

fn rank(v: f32) -> u32 { (v * 1000.) as u32 }
fn far(a: P, b: P) -> f64 { (a[0] - b[0]).hypot(a[1] - b[1]) }

/// The pieces of one circle that go through free area and lie against something all along: half a spacing back there is firm ground, or the edge of
/// a line, which is at most a little more than half a spacing wide (cover). So the next line is never further away than 1.2 spacings.
fn ring(g: &Grid, c: P, r: f64, spacing: f64) -> Vec<Vec<P>> {
    let steps = ((std::f64::consts::TAU * r / (g.h * 2.)).ceil() as usize).max(12);
    let at = |i: usize| { let a = i as f64 / steps as f64 * std::f64::consts::TAU; [a.cos(), a.sin()] };
    let good: Vec<bool> = (0..steps).map(|i| {
        let d = at(i);
        g.get([c[0] + d[0] * r, c[1] + d[1] * r]) == Cell::Free && g.get([c[0] + d[0] * (r - 0.5 * spacing), c[1] + d[1] * (r - 0.5 * spacing)]) == Cell::Done
    }).collect();
    let point = |i: usize| { let d = at(i % steps); [c[0] + d[0] * r, c[1] + d[1] * r] };
    if good.iter().all(|g| *g) { return vec![(0..=steps).map(point).collect()] }
    let mut out = vec![];
    // begins behind a place where it is not good, so that no piece is cut at 0 degrees
    let first = good.iter().position(|g| !*g).unwrap_or(0);
    let mut now: Vec<P> = vec![];
    for i in first..=first + steps {
        if good[i % steps] && i < first + steps { now.push(point(i)); continue }
        // shorter than a line is wide: a dot that does more harm than good
        if now.len() > 1 && (now.len() - 1) as f64 * std::f64::consts::TAU * r / steps as f64 >= spacing { out.push(std::mem::take(&mut now)) }
        now.clear();
    }
    out
}

/// The pieces of the edge that are still free, with something that carries them less than a line further in.
fn edge_of(g: &Grid, ring: &Ring, spacing: f64) -> Vec<Vec<P>> {
    let carried = |p: P| (0..16).any(|k| { let a = k as f64 / 16. * std::f64::consts::TAU; [0.3, 0.5].iter().any(|r| g.get([p[0] + r * spacing * a.cos(), p[1] + r * spacing * a.sin()]) == Cell::Done) });
    let free = |p: P| g.get(p) == Cell::Free || [[1., 0.], [-1., 0.], [0., 1.], [0., -1.]].iter().any(|d| g.get([p[0] + d[0] * g.h, p[1] + d[1] * g.h]) == Cell::Free);
    let mut points: Vec<P> = vec![];
    for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        let n = (far(*a, *b) / (2. * g.h)).ceil().max(1.) as usize;
        points.extend((0..n).map(|i| { let t = i as f64 / n as f64; [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t] }));
    }
    let good: Vec<bool> = points.iter().map(|p| g.get(*p) != Cell::Done && free(*p) && carried(*p)).collect();
    let Some(first) = good.iter().position(|g| !*g) else { points.extend(points.first().copied()); return vec![points] };
    let (n, mut out, mut now) = (points.len(), vec![], Vec::<P>::new());
    for i in first..=first + n {
        if good[i % n] && i < first + n { now.push(points[i % n]); continue }
        if now.windows(2).map(|w| far(w[0], w[1])).sum::<f64>() >= spacing { out.push(std::mem::take(&mut now)) }
        now.clear();
    }
    out
}

/// What lies under a line is there from now on.
fn cover(g: &mut Grid, l: &[P], spacing: f64, new: &mut impl FnMut(&Grid, usize)) {
    // a little more than half, so that no seam of single cells stays between two lines
    let r = spacing / 2. + g.h;
    let k = (r / g.h).ceil() as i64;
    let mut fresh = vec![];
    for p in l {
        for dy in -k..=k {
            for dx in -k..=k {
                let q = [p[0] + dx as f64 * g.h, p[1] + dy as f64 * g.h];
                if let Some(i) = g.index(q) {
                    if g.cells[i] == Cell::Free && far(g.middle(i), *p) <= r { g.cells[i] = Cell::Done; fresh.push(i) }
                }
            }
        }
    }
    for i in fresh { new(g, i) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULE: Rule = Rule { spacing: 0.4, widest: 30., bridge: None };
    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Ring { vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]] }
    fn round(c: P, r: f64, n: usize) -> Ring { (0..n).map(|i| { let a = i as f64 / n as f64 * std::f64::consts::TAU; [c[0] + r * a.cos(), c[1] + r * a.sin()] }).collect() }
    fn inside(rings: &[Ring], p: P) -> bool {
        rings.iter().flat_map(|r| r.iter().zip(r.iter().cycle().skip(1))).filter(|(a, b)| (a[1] <= p[1]) != (b[1] <= p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])).count() % 2 == 1
    }
    fn to_edge(rings: &[Ring], p: P) -> f64 {
        rings.iter().flat_map(|r| r.iter().zip(r.iter().cycle().skip(1))).map(|(a, b)| {
            let (d, e) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
            let t = ((d[0] * e[0] + d[1] * e[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-12)).clamp(0., 1.);
            (e[0] - t * d[0]).hypot(e[1] - t * d[1])
        }).fold(f64::MAX, f64::min)
    }

    /// Printed again, line by line, without the grid: every point lies in the area, and beside something that is there already.
    fn check(name: &str, area: &[Ring], firm: &[Ring], most_left: f64) -> Arcs {
        let a = arcs(area, firm, RULE).unwrap();
        let cell = |p: P| ((p[0] / 0.5).floor() as i64, (p[1] / 0.5).floor() as i64);
        let mut there: std::collections::HashMap<(i64, i64), Vec<P>> = Default::default();
        for (n, l) in a.lines.iter().enumerate() {
            assert!(l.len() > 1);
            for p in l {
                assert!(inside(area, *p) || to_edge(area, *p) < 0.1, "{name}: line {n} leaves the area at {p:?}");
                let (x, y) = cell(*p);
                let beside = inside(firm, *p) || to_edge(firm, *p) <= 0.4 * 1.2 || (-1..=1).flat_map(|i| (-1..=1).map(move |j| (x + i, y + j))).filter_map(|k| there.get(&k)).flatten().any(|q| far(*p, *q) <= 0.4 * 1.2);
                assert!(beside, "{name}: line {n} of {} is in the air at {p:?}", a.lines.len());
            }
            for p in l { there.entry(cell(*p)).or_default().push(*p) }
        }
        // The walls: along the edge there is something within a line. Only in sharp corners it can be a little more.
        let mut gaps: Vec<f64> = area.iter().flat_map(|r| r.iter().zip(r.iter().cycle().skip(1))).flat_map(|(a, b)| (0..=40).map(move |i| [a[0] + (b[0] - a[0]) * i as f64 / 40., a[1] + (b[1] - a[1]) * i as f64 / 40.]))
            .map(|p| to_edge(firm, p).min(if inside(firm, p) { 0. } else { f64::MAX }).min((-2..=2).flat_map(|i| (-2..=2).map(move |j| (i, j))).filter_map(|(i, j)| { let c = cell(p); there.get(&(c.0 + i, c.1 + j)) }).flatten().map(|q| far(p, *q)).fold(f64::MAX, f64::min))).collect();
        gaps.sort_by(f64::total_cmp);
        let (most, usual) = (gaps[gaps.len() - 1], gaps[gaps.len() * 49 / 50]);
        if most_left < 0.05 { assert!(most < 0.65 && usual < 0.49, "{name}: a place at the edge is {most:.2} mm from everything, nearly all within {usual:.2}") }
        let left = a.left / a.area;
        println!("{name}: {} lines, {:.1} m, {:.1} of {:.0} mm² left", a.lines.len(), a.lines.iter().map(|l| l.windows(2).map(|w| far(w[0], w[1])).sum::<f64>()).sum::<f64>() / 1000., a.left, a.area);
        assert!(left <= most_left, "{name}: {:.1} % left", left * 100.);
        a
    }

    #[test]
    fn a_shelf() { check("shelf", &[rect(-5., 0., 25., 20.)], &[rect(-5., 0., 0., 20.)], 0.02); }
    #[test]
    fn a_long_shelf_is_filled_with_several() { check("long shelf", &[rect(-5., 0., 60., 90.)], &[rect(-5., 0., 0., 90.)], 0.02); }
    #[test]
    fn around_a_corner() { check("corner", &[vec![[-5., 0.], [40., 0.], [40., 40.], [30., 40.], [30., 10.], [-5., 10.]]], &[rect(-5., 0., 0., 10.)], 0.02); }
    #[test]
    fn a_mushroom_and_a_hole() {
        check("mushroom", &[round([0., 0.], 25., 180)], &[round([0., 0.], 6., 60)], 0.02);
        check("plate with a hole", &[rect(-5., -20., 40., 20.), round([20., 0.], 8., 80)], &[rect(-5., -20., 0., 20.)], 0.03);
    }
    #[test]
    fn narrow_and_small() {
        check("narrow", &[rect(-5., 0., 20., 2.)], &[rect(-5., 0., 0., 2.)], 0.1);
        let a = arcs(&[rect(0., 0., 0.3, 0.3)], &[rect(-5., -5., 0., 5.)], RULE).unwrap();
        assert!(a.lines.len() < 3);
    }

    #[test]
    fn without_anything_to_hold_on_to_there_is_no_line() {
        let a = arcs(&[rect(0., 0., 10., 10.)], &[rect(50., 50., 60., 60.)], RULE).unwrap();
        assert!(a.lines.is_empty() && a.left > 90.);
        // one island hangs on something, the other does not
        let a = check("two islands", &[rect(-5., 0., 10., 10.), rect(20., 0., 30., 10.)], &[rect(-5., 0., 0., 10.)], 0.6);
        assert!(a.lines.iter().flatten().all(|p| p[0] < 11.));
        assert!(arcs(&[rect(-5., 0., 0., 10.)], &[rect(-6., -1., 1., 11.)], RULE).unwrap().lines.is_empty());
    }

    #[test]
    fn a_bridge_stays_a_bridge() {
        let (area, two, one) = ([rect(-5., 0., 25., 20.)], [rect(-5., 0., 0., 20.), rect(20., 0., 25., 20.)], [rect(-5., 0., 0., 20.)]);
        let way = |degrees: f64| Rule { bridge: Some(degrees.to_radians()), ..RULE };
        assert!(arcs(&area, &two, way(0.)).is_none() && arcs(&area, &two, way(180.)).is_none());
        // the wrong way round, and with one end only
        assert!(arcs(&area, &two, way(90.)).is_some() && arcs(&area, &one, way(0.)).is_some());
        // a corner between two walls: straight lines across it hold
        let l = [vec![[-5., -5.], [20., -5.], [20., 0.], [0., 0.], [0., 20.], [-5., 20.]]];
        assert!(arcs(&[vec![[-5., -5.], [20., -5.], [20., 0.], [0., 20.], [-5., 20.]]], &l, way(135.)).is_none());
    }

    #[test]
    fn odd_numbers_are_refused() {
        let (a, f) = ([rect(-5., 0., 25., 20.)], [rect(-5., 0., 0., 20.)]);
        for rule in [Rule { spacing: 0., ..RULE }, Rule { spacing: f64::NAN, ..RULE }, Rule { widest: 0.5, ..RULE }, Rule { widest: f64::NAN, ..RULE }] { assert!(arcs(&a, &f, rule).is_none()) }
        assert!(arcs(&[], &f, RULE).is_none() && arcs(&[vec![[0., 0.], [f64::INFINITY, 0.], [1., 1.]]], &f, RULE).is_none());
        assert!(arcs(&[rect(0., 0., 900., 900.)], &f, RULE).is_none());
    }

    /// parts nobody thought of: star shapes with random rims on random anchors
    #[test]
    fn any_shape() {
        let mut seed = 7u64;
        let mut dice = || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) as f64 / (1u64 << 31) as f64 };
        for k in 0..12 {
            let n = 5 + (dice() * 20.) as usize;
            let area: Ring = (0..n).map(|i| { let (a, r) = (i as f64 / n as f64 * std::f64::consts::TAU, 6. + 14. * dice()); [r * a.cos(), r * a.sin()] }).collect();
            check(&format!("shape {k}"), &[area], &[round([4. * dice(), 4. * dice()], 3. + 2. * dice(), 40)], 0.15);
        }
    }
}
