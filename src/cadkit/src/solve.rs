//! Finds where the points of a drawing go so that all its rules hold, as near as possible to where they are.
//!
//! Each rule gives equations that are zero when it holds, in millimeters. A step solves them as if they were straight
//! (Newton) and takes the shortest way there; where they contradict or say things twice, a little damping keeps the step
//! finite (Levenberg, Marquardt). Which equations say something new is counted afterwards by taking them one by one and
//! subtracting what the others say already (Gram, Schmidt); what is left over of the unknowns can still move.

use crate::sketch::{Rule, Shape, Sketch};
use std::collections::HashMap;

/// All rules hold to within this, in millimeters.
pub const EXACT: f64 = 1e-9;
const MOST_ROUNDS: usize = 60;
/// Up to so many equations at once the matrix is simply written out.
const SMALL: usize = 48;

#[derive(Clone, Debug, PartialEq)]
pub struct Solved {
    /// how many ways things can still move, the whole drawing included
    pub free: usize,
    /// rules that say what others say already
    pub twice: Vec<u32>,
    /// points and circles that can't move or grow any more
    pub settled: Vec<u32>,
}

/// These rules can't all hold.
#[derive(Clone, Debug, PartialEq)]
pub struct Clash {
    /// the rules that do not hold, worst first
    pub open: Vec<u32>,
}

/// The unknowns: two for each point, one for each circle.
struct Unknowns {
    points: HashMap<u32, usize>,
    radii: HashMap<u32, usize>,
    x: Vec<f64>,
}
/// One equation: its value, and how it changes with the unknowns.
#[derive(Default)]
struct Equation {
    rule: u32,
    value: f64,
    by: Vec<(usize, f64)>,
}

type V = (f64, f64);

struct Writer<'a> {
    s: &'a Sketch,
    u: &'a Unknowns,
    out: Vec<Equation>,
    rule: u32,
}
impl Writer<'_> {
    fn p(&self, id: u32) -> Option<(usize, V)> {
        let i = *self.u.points.get(&id)?;
        Some((i, (self.u.x[i], self.u.x[i + 1])))
    }
    fn line(&self, id: u32) -> Option<((usize, V), (usize, V))> {
        match self.s.shape(id)? { Shape::Line { a, b } => Some((self.p(a)?, self.p(b)?)), _ => None }
    }
    /// Center and radius of a round thing: the radius with its derivatives.
    fn round(&self, id: u32) -> Option<((usize, V), f64, Vec<(usize, f64)>)> {
        match self.s.shape(id)? {
            Shape::Circle { center, .. } => { let r = *self.u.radii.get(&id)?; Some((self.p(center)?, self.u.x[r], vec![(r, 1.0)])) }
            Shape::Arc { center, from, .. } => {
                let (c, f) = (self.p(center)?, self.p(from)?);
                let (d, l) = far(c.1, f.1);
                Some((c, l, vec![(f.0, d.0), (f.0 + 1, d.1), (c.0, -d.0), (c.0 + 1, -d.1)]))
            }
            Shape::Line { .. } => None,
        }
    }
    fn say(&mut self, value: f64, by: Vec<(usize, f64)>) {
        self.out.push(Equation { rule: self.rule, value, by });
    }
}
/// The direction from a to b, and how far it is.
fn far(a: V, b: V) -> (V, f64) {
    let (x, y) = (b.0 - a.0, b.1 - a.1);
    let l = x.hypot(y);
    if l > 1e-12 { ((x / l, y / l), l) } else { ((1.0, 0.0), 0.0) }
}

/// What each rule says at the present place. `values`: the sizes as numbers, by rule. None for a rule about nothing.
fn equations(s: &Sketch, u: &Unknowns, values: &dyn Fn(u32) -> Option<f64>) -> Vec<Equation> {
    let mut w = Writer { s, u, out: Vec::new(), rule: 0 };
    // an arc keeps both ends at the same distance from its middle
    for c in &s.curves {
        if let Shape::Arc { center, from, to } = c.shape && let (Some(c), Some(f), Some(t)) = (w.p(center), w.p(from), w.p(to)) {
            let ((d, l), (e, m)) = (far(c.1, f.1), far(c.1, t.1));
            w.say(l - m, vec![(f.0, d.0), (f.0 + 1, d.1), (t.0, -e.0), (t.0 + 1, -e.1), (c.0, e.0 - d.0), (c.0 + 1, e.1 - d.1)]);
        }
    }
    for r in &s.rules {
        w.rule = r.id;
        let value = values(r.id);
        let _ = write(&mut w, &r.rule, value);
    }
    w.out
}
fn write(w: &mut Writer<'_>, rule: &Rule, value: Option<f64>) -> Option<()> {
    let diff = |w: &mut Writer<'_>, a: (usize, V), b: (usize, V), k: usize, v: f64| {
        let d = if k == 0 { b.1.0 - a.1.0 } else { b.1.1 - a.1.1 };
        w.say(d - v, vec![(b.0 + k, 1.0), (a.0 + k, -1.0)]);
    };
    // two directions: `turn` gives what has to be zero from the cross and the dot product of the unit vectors
    let two = |w: &mut Writer<'_>, a: u32, b: u32, (sin, cos): (f64, f64)| -> Option<()> {
        let ((a0, a1), (b0, b1)) = (w.line(a)?, w.line(b)?);
        let ((d, l), (e, m)) = (far(a0.1, a1.1), far(b0.1, b1.1));
        // the second direction turned back by the angle has to be the first one
        let f = (e.0 * cos + e.1 * sin, e.1 * cos - e.0 * sin);
        let cross = d.0 * f.1 - d.1 * f.0;
        let dot = d.0 * f.0 + d.1 * f.1;
        // in millimeters at the end of the longer line
        let size = l.max(m).max(1e-6);
        let mut by = Vec::with_capacity(8);
        if l > 1e-9 { let k = size * dot / l; by.extend([(a1.0, k * d.1), (a1.0 + 1, -k * d.0), (a0.0, -k * d.1), (a0.0 + 1, k * d.0)]); }
        if m > 1e-9 { let k = size * dot / m; by.extend([(b1.0, -k * e.1), (b1.0 + 1, k * e.0), (b0.0, k * e.1), (b0.0 + 1, -k * e.0)]); }
        w.say(size * cross, by);
        Some(())
    };
    // how far a point is from a line, to its left
    let beside = |w: &Writer<'_>, p: (usize, V), line: u32| -> Option<(f64, Vec<(usize, f64)>)> {
        let (a, b) = w.line(line)?;
        let (d, l) = far(a.1, b.1);
        let q = (p.1.0 - a.1.0, p.1.1 - a.1.1);
        let off = d.0 * q.1 - d.1 * q.0;
        let t = if l > 1e-9 { (d.0 * q.0 + d.1 * q.1) / l } else { 0.0 };
        let n = (-d.1, d.0);
        Some((off, vec![(p.0, n.0), (p.0 + 1, n.1), (a.0, -n.0 * (1.0 - t)), (a.0 + 1, -n.1 * (1.0 - t)), (b.0, -n.0 * t), (b.0 + 1, -n.1 * t)]))
    };
    let sign = |v: f64| if v < 0.0 { -1.0 } else { 1.0 };
    let scaled = |by: Vec<(usize, f64)>, k: f64| by.into_iter().map(|(i, v)| (i, v * k)).collect::<Vec<_>>();
    if let Rule::Offset { pairs, .. } = rule {
        let v = value?;
        for q in pairs {
            let side = f64::from(q.side);
            if let Some((a, b)) = w.line(q.copy) {
                for p in [a, b] { let (off, by) = beside(w, p, q.of)?; w.say(off - side * v, by) }
            } else {
                let ((_, r, by), (_, k, mut other)) = (w.round(q.of)?, w.round(q.copy)?);
                other.extend(scaled(by, -1.0));
                w.say(k - r - side * v, other);
            }
        }
        return Some(());
    }
    match *rule {
        Rule::Offset { .. } => {}
        Rule::Level { line } => { let (a, b) = w.line(line)?; diff(w, a, b, 1, 0.0) }
        Rule::Upright { line } => { let (a, b) = w.line(line)?; diff(w, a, b, 0, 0.0) }
        Rule::Parallel { a, b } => two(w, a, b, (0.0, 1.0))?,
        Rule::Square { a, b } => two(w, a, b, (1.0, 0.0))?,
        Rule::Angle { a, b, .. } => two(w, a, b, value?.to_radians().sin_cos())?,
        // joined at an end: there the line is square to the arc's radius, or both middles are in line with it. The distance
        // alone would say it too, but so softly that nobody could tell what is still free
        Rule::Touching { a, b } if joined(w.s, a, b).is_some() => {
            let q = joined(w.s, a, b)?;
            let q = w.p(q)?;
            match (w.line(a), w.line(b)) {
                (None, None) => {
                    let (c, d) = (w.round(a)?.0, w.round(b)?.0);
                    let ((e, l), v) = (far(c.1, q.1), (q.1.0 - d.1.0, q.1.1 - d.1.1));
                    let g = (v.1, -v.0);
                    let along = g.0 * e.0 + g.1 * e.1;
                    let u = if l > 1e-9 { ((g.0 - along * e.0) / l, (g.1 - along * e.1) / l) } else { (0.0, 0.0) };
                    let t = (-e.1, e.0);
                    w.say(e.0 * v.1 - e.1 * v.0, vec![(q.0, u.0 + t.0), (q.0 + 1, u.1 + t.1), (c.0, -u.0), (c.0 + 1, -u.1), (d.0, -t.0), (d.0 + 1, -t.1)]);
                }
                (l, m) => {
                    let (line, round) = if let Some(l) = l { (l, b) } else { (m?, a) };
                    let c = w.round(round)?.0;
                    let o = if line.0.0 == q.0 { line.1 } else { line.0 };
                    let ((d, l), v) = (far(q.1, o.1), (q.1.0 - c.1.0, q.1.1 - c.1.1));
                    let along = v.0 * d.0 + v.1 * d.1;
                    let u = if l > 1e-9 { ((v.0 - along * d.0) / l, (v.1 - along * d.1) / l) } else { (0.0, 0.0) };
                    w.say(along, vec![(q.0, d.0 - u.0), (q.0 + 1, d.1 - u.1), (o.0, u.0), (o.0 + 1, u.1), (c.0, -d.0), (c.0 + 1, -d.1)]);
                }
            }
        }
        Rule::Touching { a, b } => match (w.line(a).is_some(), w.line(b).is_some()) {
            (false, false) => {
                let ((c, r, mut dr), (d, q, dq)) = (w.round(a)?, w.round(b)?);
                let (n, l) = far(c.1, d.1);
                // from outside or from inside, whichever is nearer
                let outside = (l - r - q).abs() <= (l - (r - q).abs()).abs();
                let (kr, kq) = if outside { (-1.0, -1.0) } else if r > q { (-1.0, 1.0) } else { (1.0, -1.0) };
                dr = scaled(dr, kr);
                dr.extend(scaled(dq, kq));
                dr.extend([(d.0, n.0), (d.0 + 1, n.1), (c.0, -n.0), (c.0 + 1, -n.1)]);
                w.say(l + kr * r + kq * q, dr);
            }
            (l, _) => {
                let (line, other) = if l { (a, b) } else { (b, a) };
                let (c, r, dr) = w.round(other)?;
                let (off, by) = beside(w, c, line)?;
                let s = sign(off);
                let mut by = scaled(by, s);
                by.extend(scaled(dr, -1.0));
                w.say(off * s - r, by);
            }
        },
        Rule::Equal { a, b } => {
            if let (Some((a0, a1)), Some((b0, b1))) = (w.line(a), w.line(b)) {
                let ((d, l), (e, m)) = (far(a0.1, a1.1), far(b0.1, b1.1));
                w.say(l - m, vec![(a1.0, d.0), (a1.0 + 1, d.1), (a0.0, -d.0), (a0.0 + 1, -d.1), (b1.0, -e.0), (b1.0 + 1, -e.1), (b0.0, e.0), (b0.0 + 1, e.1)]);
            } else {
                let ((_, r, mut by), (_, q, other)) = (w.round(a)?, w.round(b)?);
                by.extend(scaled(other, -1.0));
                w.say(r - q, by);
            }
        }
        Rule::On { p, curve } => {
            let p = w.p(p)?;
            if w.line(curve).is_some() {
                let (off, by) = beside(w, p, curve)?;
                w.say(off, by);
            } else {
                let (c, r, dr) = w.round(curve)?;
                let (n, l) = far(c.1, p.1);
                let mut by = scaled(dr, -1.0);
                by.extend([(p.0, n.0), (p.0 + 1, n.1), (c.0, -n.0), (c.0 + 1, -n.1)]);
                w.say(l - r, by);
            }
        }
        Rule::Middle { p, line } => {
            let (p, (a, b)) = (w.p(p)?, w.line(line)?);
            for (k, v) in [(0, p.1.0 - (a.1.0 + b.1.0) / 2.0), (1, p.1.1 - (a.1.1 + b.1.1) / 2.0)] { w.say(v, vec![(p.0 + k, 1.0), (a.0 + k, -0.5), (b.0 + k, -0.5)]) }
        }
        Rule::Mirrored { p, q, line } => {
            let (p, q) = (w.p(p)?, w.p(q)?);
            // as far on one side as on the other, and straight across
            let ((x, mut by), (y, other)) = (beside(w, p, line)?, beside(w, q, line)?);
            by.extend(other);
            w.say(x + y, by);
            let (a, b) = w.line(line)?;
            let (d, l) = far(a.1, b.1);
            let g = (q.1.0 - p.1.0, q.1.1 - p.1.1);
            let along = g.0 * d.0 + g.1 * d.1;
            let k = |v: V| if l > 1e-9 { ((v.0 - along * d.0) / l, (v.1 - along * d.1) / l) } else { (0.0, 0.0) };
            let t = k(g);
            w.say(along, vec![(q.0, d.0), (q.0 + 1, d.1), (p.0, -d.0), (p.0 + 1, -d.1), (b.0, t.0), (b.0 + 1, t.1), (a.0, -t.0), (a.0 + 1, -t.1)]);
        }
        Rule::Fixed { p, at } => { let p = w.p(p)?; w.say(p.1.0 - at[0], vec![(p.0, 1.0)]); w.say(p.1.1 - at[1], vec![(p.0 + 1, 1.0)]) }
        Rule::Length { line, .. } => { let (a, b) = w.line(line)?; length(w, a, b, value?) }
        Rule::Distance { p, q, .. } => { let (a, b) = (w.p(p)?, w.p(q)?); length(w, a, b, value?) }
        Rule::Across { p, q, .. } => { let (a, b) = (w.p(p)?, w.p(q)?); diff(w, a, b, 0, value?) }
        Rule::Up { p, q, .. } => { let (a, b) = (w.p(p)?, w.p(q)?); diff(w, a, b, 1, value?) }
        Rule::FromLine { p, line, .. } => {
            let p = w.p(p)?;
            let (off, by) = beside(w, p, line)?;
            let s = sign(off);
            w.say(off * s - value?, scaled(by, s));
        }
        Rule::Radius { curve, .. } => { let (_, r, by) = w.round(curve)?; w.say(r - value?, by) }
        Rule::Diameter { curve, .. } => { let (_, r, by) = w.round(curve)?; w.say(2.0 * r - value?, scaled(by, 2.0)) }
    }
    Some(())
}
/// The end that two curves share, when at least one of them is an arc.
fn joined(s: &Sketch, a: u32, b: u32) -> Option<u32> {
    let ends = |c: u32| match s.shape(c) { Some(Shape::Line { a, b }) => vec![a, b], Some(Shape::Arc { from, to, .. }) => vec![from, to], _ => vec![] };
    let (e, f) = (ends(a), ends(b));
    e.into_iter().find(|p| f.contains(p))
}
fn length(w: &mut Writer<'_>, a: (usize, V), b: (usize, V), v: f64) {
    let (d, l) = far(a.1, b.1);
    w.say(l - v, vec![(b.0, d.0), (b.0 + 1, d.1), (a.0, -d.0), (a.0 + 1, -d.1)]);
}

/// Solves A x = b for a symmetric positive matrix, in place. False when it is not.
fn cholesky(a: &mut [f64], b: &mut [f64], n: usize) -> bool {
    for j in 0..n {
        for i in j..n {
            let mut v = a[i * n + j];
            for k in 0..j { v -= a[i * n + k] * a[j * n + k] }
            if i == j {
                if v <= 0.0 || !v.is_finite() { return false }
                a[j * n + j] = v.sqrt();
            } else {
                a[i * n + j] = v / a[j * n + j];
            }
        }
    }
    for i in 0..n {
        for k in 0..i { b[i] -= a[i * n + k] * b[k] }
        b[i] /= a[i * n + i];
    }
    for i in (0..n).rev() {
        for k in i + 1..n { b[i] -= a[k * n + i] * b[k] }
        b[i] /= a[i * n + i];
    }
    b.iter().all(|v| v.is_finite())
}

/// The lower half of a symmetric matrix whose rows begin where their first number is. With neighbors side by side (`side_by_side`) the rows of a large
/// drawing are short, and solving takes little more than writing them down.
struct Narrow {
    /// where each row begins: its first column, and its place in `at`
    first: Vec<usize>,
    start: Vec<usize>,
    at: Vec<f64>,
}
impl Narrow {
    fn new(first: Vec<usize>) -> Narrow {
        let mut start = Vec::with_capacity(first.len() + 1);
        let mut n = 0;
        for (i, f) in first.iter().enumerate() { start.push(n); n += i + 1 - f }
        start.push(n);
        Narrow { first, start, at: vec![0.0; n] }
    }
    /// Solves A x = b in place, as `cholesky` does.
    fn solve(&mut self, b: &mut [f64]) -> bool {
        let n = self.first.len();
        for i in 0..n {
            let (done, rest) = self.at.split_at_mut(self.start[i]);
            let f = self.first[i];
            let row = &mut rest[..i + 1 - f];
            for j in f..i {
                let from = f.max(self.first[j]);
                let other = &done[self.start[j]..self.start[j + 1]];
                let d: f64 = row[from - f..j - f].iter().zip(&other[from - self.first[j]..j - self.first[j]]).map(|(a, b)| a * b).sum();
                row[j - f] = (row[j - f] - d) / other[j - self.first[j]];
            }
            let (left, last) = row.split_at_mut(i - f);
            let v = last[0] - left.iter().map(|v| v * v).sum::<f64>();
            if v <= 0.0 || !v.is_finite() { return false }
            last[0] = v.sqrt();
        }
        for i in 0..n {
            let (f, row) = (self.first[i], &self.at[self.start[i]..self.start[i + 1]]);
            let d: f64 = row[..i - f].iter().zip(&b[f..i]).map(|(a, b)| a * b).sum();
            b[i] = (b[i] - d) / row[i - f];
        }
        for i in (0..n).rev() {
            let (f, row) = (self.first[i], &self.at[self.start[i]..self.start[i + 1]]);
            b[i] /= row[i - f];
            let v = b[i];
            for (b, a) in b[f..i].iter_mut().zip(row) { *b -= v * a }
        }
        b.iter().all(|v| v.is_finite())
    }
}
/// An order of the equations in which those that share an unknown are near each other (Cuthill, McKee), and for each equation the others it shares one with.
fn side_by_side(e: &[Equation], n: usize, ease: &[f64]) -> (Vec<usize>, Vec<Vec<usize>>) {
    let mut of: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (k, q) in e.iter().enumerate() { for (i, _) in &q.by { if ease[*i] > 0.0 && of[*i].last() != Some(&k) { of[*i].push(k) } } }
    let near: Vec<Vec<usize>> = e.iter().enumerate().map(|(k, q)| {
        let mut l: Vec<usize> = q.by.iter().filter(|(i, _)| ease[*i] > 0.0).flat_map(|(i, _)| of[*i].iter().copied()).filter(|o| *o != k).collect();
        l.sort_unstable();
        l.dedup();
        l
    }).collect();
    let walk = |from: usize, seen: &mut [bool]| -> Vec<usize> {
        let mut l = vec![from];
        seen[from] = true;
        let mut k = 0;
        while k < l.len() {
            let mut next: Vec<usize> = near[l[k]].iter().copied().filter(|o| !seen[*o]).collect();
            next.sort_by_key(|o| near[*o].len());
            for o in next { seen[o] = true; l.push(o) }
            k += 1;
        }
        l
    };
    let mut order = Vec::with_capacity(e.len());
    let mut seen = vec![false; e.len()];
    for b in 0..e.len() {
        if seen[b] { continue }
        // from one end to the other: what is reached last from anywhere is an end
        let group = walk(b, &mut seen);
        for k in &group { seen[*k] = false }
        order.extend(walk(group[group.len() - 1], &mut seen));
    }
    (order, near)
}

/// The same as `solve` for a finger that is still on its way: nobody asks yet what can still move, and counting that takes longer than all the rest.
pub fn place(s: &mut Sketch, values: &dyn Fn(u32) -> Option<f64>, pull: &[(u32, [f64; 2])]) -> bool {
    run(s, values, pull, None, false).is_ok()
}

/// Moves the points so that all rules hold. `pull`: points a finger draws to a place, as far as the rules allow.
/// When that is impossible nothing is changed.
pub fn solve(s: &mut Sketch, values: &dyn Fn(u32) -> Option<f64>, pull: &[(u32, [f64; 2])]) -> Result<Solved, Clash> {
    run(s, values, pull, None, true)
}

/// The same after one size or rule has changed: only what it is about moves, then what hangs on that, and everything only
/// when nothing else helps. A radius that is typed leaves the rest where it is, and a line gets longer at its end.
pub fn solve_after(s: &mut Sketch, values: &dyn Fn(u32) -> Option<f64>, rule: &Rule) -> Result<Solved, Clash> {
    let (mut free, anchor) = first(s, rule);
    let mut from = s.clone();
    turn(&mut from, rule, &|r| values(r));
    let points = |r: &Rule| -> Vec<u32> { let (p, c) = r.about(); p.into_iter().chain(c.into_iter().flat_map(|c| parts(s, c))).collect() };
    let groups: Vec<Vec<u32>> = s.rules.iter().map(|r| points(&r.rule)).chain(s.curves.iter().filter(|c| matches!(c.shape, Shape::Arc { .. })).map(|c| c.points())).collect();
    for layers in [1, 1, 2, 4, 8] {
        let mut t = from.clone();
        if let Ok(r) = run(&mut t, values, &[], Some(&free), true) {
            *s = t;
            return Ok(r);
        }
        let before = free.len();
        for _ in 0..layers {
            let more: std::collections::BTreeSet<u32> = groups.iter().filter(|g| g.iter().any(|p| free.contains(p))).flatten().copied().filter(|p| !free.contains(p) && !anchor.contains(p)).collect();
            free.extend(more);
        }
        if free.len() == before { break }
    }
    // all but what should stay, then all
    let rest: Vec<u32> = s.points.iter().map(|p| p.id).chain(s.curves.iter().map(|c| c.id)).filter(|p| !anchor.contains(p)).collect();
    let mut t = from.clone();
    if let Ok(r) = run(&mut t, values, &[], Some(&rest), true) {
        *s = t;
        return Ok(r);
    }
    let r = run(&mut from, values, &[], None, true);
    if r.is_ok() { *s = from }
    r
}
/// A line that gets another direction, far from the one it has, turns around its first end and keeps its length. The nearest
/// place that fits would be that first end itself.
fn turn(s: &mut Sketch, rule: &Rule, values: &dyn Fn(u32) -> Option<f64>) {
    let way = |s: &Sketch, l: u32| -> Option<V> { let Shape::Line { a, b } = s.shape(l)? else { return None }; let (a, b) = (s.at(a)?, s.at(b)?); let (d, l) = far((a.x, a.y), (b.x, b.y)); (l > 0.0).then_some(d) };
    let (line, to, both) = match *rule {
        Rule::Level { line } => (line, Some((1.0, 0.0)), true),
        Rule::Upright { line } => (line, Some((0.0, 1.0)), true),
        Rule::Parallel { a, b } => (b, way(s, a), true),
        Rule::Square { a, b } => (b, way(s, a).map(|d| (-d.1, d.0)), true),
        Rule::Angle { a, b, .. } => {
            let v = s.rules.iter().rev().find(|r| r.rule == *rule).and_then(|r| values(r.id));
            (b, way(s, a).zip(v).map(|(d, v)| { let (n, c) = v.to_radians().sin_cos(); (d.0 * c - d.1 * n, d.0 * n + d.1 * c) }), false)
        }
        _ => return,
    };
    let (Some(to), Some(d), Some(Shape::Line { a, b })) = (to, way(s, line), s.shape(line)) else { return };
    let dot = d.0 * to.0 + d.1 * to.1;
    let to = if both && dot < 0.0 { (-to.0, -to.1) } else { to };
    if (if both { dot.abs() } else { dot }) > std::f64::consts::FRAC_1_SQRT_2 { return }
    // how far it turns; lines that are tied to its direction turn along, each around its own first end
    let (sin, cos) = (d.0 * to.1 - d.1 * to.0, d.0 * to.0 + d.1 * to.1);
    let mut done = vec![line];
    let mut used = vec![a, b];
    let mut next = vec![(a, b)];
    while let Some((a, b)) = next.pop() {
        let (Some(p), Some(q)) = (s.at(a), s.at(b)) else { continue };
        let v = q - p;
        if let Some(e) = s.points.iter_mut().find(|p| p.id == b) { e.at = [p.x + v.x * cos - v.y * sin, p.y + v.x * sin + v.y * cos] }
        for k in 0..s.rules.len() {
            let (x, y) = match s.rules[k].rule { Rule::Parallel { a, b } | Rule::Square { a, b } | Rule::Angle { a, b, .. } => (a, b), _ => continue };
            let other = if done.contains(&x) && !done.contains(&y) { y } else if done.contains(&y) && !done.contains(&x) { x } else { continue };
            // the rule that is new says how the first of its two lines lies: that one stays
            if s.rules[k].rule == *rule { continue }
            let Some(Shape::Line { a, b }) = s.shape(other) else { continue };
            done.push(other);
            if used.contains(&a) || used.contains(&b) { continue }
            used.extend([a, b]);
            next.push((a, b));
        }
    }
}
/// The points of a curve, and for a circle its own number, which stands for its radius.
fn parts(s: &Sketch, curve: u32) -> Vec<u32> {
    match s.shape(curve) { Some(Shape::Line { a, b }) => vec![a, b], Some(Shape::Arc { center, from, to }) => vec![center, from, to], Some(Shape::Circle { center, .. }) => vec![center, curve], None => vec![] }
}
/// What a rule moves first, and what it leaves where it is as long as possible: the first of two things stays.
fn first(s: &Sketch, rule: &Rule) -> (Vec<u32>, Vec<u32>) {
    let ends = |l: u32| { let p = parts(s, l); (p.get(1).copied().into_iter().collect::<Vec<_>>(), p.first().copied().into_iter().collect::<Vec<_>>()) };
    match rule {
        Rule::Level { line } | Rule::Upright { line } | Rule::Length { line, .. } => ends(*line),
        Rule::Parallel { a, b } | Rule::Square { a, b } | Rule::Angle { a, b, .. } => (ends(*b).0, [parts(s, *a), ends(*b).1].concat()),
        Rule::Touching { a, b } | Rule::Equal { a, b } => (parts(s, *b), parts(s, *a)),
        Rule::On { p, curve } | Rule::Middle { p, line: curve } | Rule::FromLine { p, line: curve, .. } => (vec![*p], parts(s, *curve)),
        Rule::Mirrored { p, q, line } => (vec![*q], [vec![*p], parts(s, *line)].concat()),
        Rule::Distance { p, q, .. } | Rule::Across { p, q, .. } | Rule::Up { p, q, .. } => (vec![*q], vec![*p]),
        Rule::Fixed { p, .. } => (vec![*p], vec![]),
        Rule::Radius { curve, .. } | Rule::Diameter { curve, .. } => match s.shape(*curve) { Some(Shape::Circle { center, .. }) => (vec![*curve], vec![center]), _ => (parts(s, *curve), vec![]) },
        Rule::Offset { pairs, .. } => {
            let of: Vec<u32> = pairs.iter().flat_map(|p| parts(s, p.of)).collect();
            (pairs.iter().flat_map(|p| parts(s, p.copy)).filter(|p| !of.contains(p)).collect(), of)
        }
    }
}

fn run(s: &mut Sketch, values: &dyn Fn(u32) -> Option<f64>, pull: &[(u32, [f64; 2])], only: Option<&[u32]>, count: bool) -> Result<Solved, Clash> {
    let mut u = Unknowns { points: HashMap::new(), radii: HashMap::new(), x: Vec::new() };
    for p in &s.points { u.points.insert(p.id, u.x.len()); u.x.extend(p.at) }
    for c in &s.curves { if let Shape::Circle { radius, .. } = c.shape { u.radii.insert(c.id, u.x.len()); u.x.push(radius) } }
    let n = u.x.len();
    // the finger first: things start from where it wants them, and the rules draw them back as little as needed
    // the finger's own points only give way when nothing else can
    let mut ease = vec![if only.is_some() { 0.0 } else { 1.0 }; n];
    for id in only.unwrap_or_default() {
        if let Some(i) = u.points.get(id) { ease[*i] = 1.0; ease[*i + 1] = 1.0 }
        if let Some(i) = u.radii.get(id) { ease[*i] = 1.0 }
    }
    for (p, to) in pull {
        if let Some(i) = u.points.get(p) { for k in 0..2 { u.x[*i + k] = to[k]; ease[*i + k] = 1e-4 } }
    }
    let size = |e: &[Equation]| e.iter().fold(0.0f64, |m, e| m.max(e.value.abs()));
    let sum = |e: &[Equation]| e.iter().map(|e| e.value * e.value).sum::<f64>();
    // only what can move, and only what hangs on something that does not fit yet
    let part = |e: Vec<Equation>, x: &Option<Vec<bool>>| -> Vec<Equation> { match x { Some(x) => e.into_iter().filter(|e| e.by.iter().any(|(i, _)| x[*i] && ease[*i] > 0.0)).collect(), None => e } };
    let mut now = equations(s, &u, values);
    let mine = Some(touched(&now, n, &ease));
    now = part(now, &mine);
    let mut damp = 1e-9;
    let mut wide = vec![0.0; n];
    for _ in 0..MOST_ROUNDS {
        if size(&now) < EXACT * 0.1 { break }
        // the shortest step that brings all to zero: J' (J J' + damping)^-1 r. The rows are short, so they are never written out
        let m = now.len();
        let mut gram = vec![0.0; if m > SMALL { 0 } else { m * m }];
        let narrow = (m > SMALL).then(|| {
            let (order, near) = side_by_side(&now, n, &ease);
            let mut place = vec![0; m];
            for (k, o) in order.iter().enumerate() { place[*o] = k }
            let mut g = Narrow::new(order.iter().enumerate().map(|(k, o)| near[*o].iter().map(|j| place[*j]).fold(k, usize::min)).collect());
            for (k, &i) in order.iter().enumerate() {
                for (q, v) in &now[i].by { wide[*q] += v * ease[*q] }
                for &j in near[i].iter().filter(|j| place[**j] < k).chain([&i]) { let p = g.start[k] + place[j] - g.first[k]; g.at[p] = now[j].by.iter().map(|(q, v)| v * wide[*q]).sum() }
                for (q, _) in &now[i].by { wide[*q] = 0.0 }
            }
            (order, g)
        });
        if narrow.is_none() {
            for i in 0..m {
                for (k, v) in &now[i].by { wide[*k] += v * ease[*k] }
                for j in 0..=i { gram[i * m + j] = now[j].by.iter().map(|(k, v)| v * wide[*k]).sum() }
                for (k, _) in &now[i].by { wide[*k] = 0.0 }
            }
        }
        let mut better = false;
        while damp < 1e9 {
            let mut y: Vec<f64> = now.iter().map(|e| -e.value).collect();
            let solved = if let Some((order, g)) = &narrow {
                let mut a = Narrow { first: g.first.clone(), start: g.start.clone(), at: g.at.clone() };
                for i in 0..m { let p = a.start[i + 1] - 1; a.at[p] += damp }
                let mut z: Vec<f64> = order.iter().map(|i| y[*i]).collect();
                let ok = a.solve(&mut z);
                for (i, z) in order.iter().zip(z) { y[*i] = z }
                ok
            } else {
                let mut a = gram.clone();
                for i in 0..m { a[i * m + i] += damp }
                cholesky(&mut a, &mut y, m)
            };
            if solved {
                let mut x = u.x.clone();
                for (e, y) in now.iter().zip(&y) { for (k, v) in &e.by { x[*k] += v * y * ease[*k] } }
                for i in u.radii.values() { x[*i] = x[*i].max(1e-6) }
                let old = std::mem::replace(&mut u.x, x);
                let next = part(equations(s, &u, values), &mine);
                if sum(&next) < sum(&now) || size(&next) < EXACT * 0.1 {
                    now = next;
                    damp = (damp * 0.1).max(1e-12);
                    better = true;
                    break;
                }
                u.x = old;
            }
            damp = (damp * 10.0).max(1e-9);
        }
        if !better { break }
    }
    // in the end all of it counts
    let now = equations(s, &u, values);
    if size(&now) > EXACT || u.x.iter().any(|v| !v.is_finite()) {
        let mut open: Vec<(f64, u32)> = now.iter().filter(|e| e.value.abs() > EXACT && e.rule != 0).map(|e| (e.value.abs(), e.rule)).collect();
        open.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut ids = Vec::new();
        for (_, id) in open { if !ids.contains(&id) { ids.push(id) } }
        return Err(Clash { open: ids });
    }
    // a line that shrinks to a point is level and upright at once, but nobody means that
    let at = |p: u32, x: &dyn Fn(usize) -> f64| u.points.get(&p).map(|i| (x(*i), x(*i + 1)));
    let old: HashMap<u32, [f64; 2]> = s.points.iter().map(|p| (p.id, p.at)).collect();
    let gone = s.curves.iter().any(|c| {
        let (a, b) = match c.shape { Shape::Line { a, b } => (a, b), Shape::Arc { center, from, .. } => (center, from), Shape::Circle { .. } => return u.radii.get(&c.id).is_some_and(|i| u.x[*i] < 1e-5) };
        let (Some(p), Some(q), Some(v), Some(w)) = (at(a, &|i| u.x[i]), at(b, &|i| u.x[i]), old.get(&a), old.get(&b)) else { return false };
        (p.0 - q.0).hypot(p.1 - q.1) < 1e-5 && (v[0] - w[0]).hypot(v[1] - w[1]) > 1e-3
    });
    if gone { return Err(Clash { open: s.rules.iter().rev().map(|r| r.id).take(1).collect() }) }
    let (rank, twice, still) = if count { said_twice(&now, n) } else { (0, Vec::new(), vec![false; n]) };
    let settled = u.points.iter().filter(|(_, i)| still[**i] && still[**i + 1]).map(|p| *p.0).chain(u.radii.iter().filter(|(_, i)| still[**i]).map(|r| *r.0)).collect();
    for p in &mut s.points { let i = u.points[&p.id]; p.at = [u.x[i], u.x[i + 1]] }
    for c in &mut s.curves { if let Shape::Circle { radius, .. } = &mut c.shape { *radius = u.x[u.radii[&c.id]] } }
    Ok(Solved { free: n - rank, twice, settled })
}

/// The unknowns that hang together with an equation that does not hold: the rest of a drawing has nothing to do with it.
fn touched(e: &[Equation], n: usize, ease: &[f64]) -> Vec<bool> {
    let mut group: Vec<usize> = (0..n).collect();
    fn root(g: &mut [usize], mut i: usize) -> usize { while g[i] != i { g[i] = g[g[i]]; i = g[i] } i }
    for q in e {
        let mut free = q.by.iter().filter(|(i, _)| ease[*i] > 0.0).map(|b| b.0);
        if let Some(a) = free.next() { let a = root(&mut group, a); for b in free { let b = root(&mut group, b); group[b] = a } }
    }
    let mut open = vec![false; n];
    for q in e.iter().filter(|q| q.value.abs() > EXACT * 0.1) { for (i, _) in &q.by { if ease[*i] > 0.0 { let r = root(&mut group, *i); open[r] = true } } }
    (0..n).map(|i| { let r = root(&mut group, i); open[r] }).collect()
}

/// How many equations say something of their own, the rules of which nothing is new, and the unknowns that are settled.
fn said_twice(e: &[Equation], n: usize) -> (usize, Vec<u32>, Vec<bool>) {
    // Only what shares an unknown can say the same. So each direction is kept as the few numbers it has, and each unknown knows the directions it is part of.
    let mut base: Vec<Vec<(usize, f64)>> = Vec::new();
    let mut of: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut news: Vec<(u32, bool)> = Vec::new();
    let mut r = vec![0.0; n];
    for q in e {
        let mut used: Vec<usize> = q.by.iter().map(|b| b.0).collect();
        used.sort_unstable();
        used.dedup();
        for (i, v) in &q.by { r[*i] += v }
        let len = |r: &[f64], used: &[usize]| used.iter().map(|i| r[*i] * r[*i]).sum::<f64>().sqrt();
        let l = len(&r, &used);
        if l > 0.0 { for i in &used { r[*i] /= l } }
        // twice, for the rounding of the first time
        for _ in 0..2 {
            let mut others: Vec<usize> = used.iter().flat_map(|i| of[*i].iter().copied()).collect();
            others.sort_unstable();
            others.dedup();
            for b in others {
                let d: f64 = base[b].iter().map(|(i, v)| r[*i] * v).sum();
                if d.abs() < 1e-17 { continue }
                for (i, v) in &base[b] { r[*i] -= d * v }
                used.extend(base[b].iter().map(|x| x.0));
            }
            used.sort_unstable();
            used.dedup();
        }
        let l = len(&r, &used);
        let new = l > 1e-7;
        if new {
            let b: Vec<(usize, f64)> = used.iter().map(|i| (*i, r[*i] / l)).filter(|x| x.1.abs() > 1e-15).collect();
            for (i, _) in &b { of[*i].push(base.len()) }
            base.push(b);
        }
        for i in used { r[i] = 0.0 }
        match news.iter_mut().find(|x| x.0 == q.rule) { Some(x) => x.1 |= new, None => news.push((q.rule, new)) }
    }
    // an unknown is settled when the equations alone can tell it: its own direction lies in what they span
    let mut own = vec![0.0; n];
    for (i, v) in base.iter().flatten() { own[*i] += v * v }
    let still = own.iter().map(|v| *v > 1.0 - 1e-7).collect();
    (base.len(), news.into_iter().filter(|x| !x.1 && x.0 != 0).map(|x| x.0).collect(), still)
}

/// Adds a rule if it goes together with the others. If not, the drawing stays as it was, and the rule it clashes with is
/// named: the latest one without which it would work.
pub fn try_rule(s: &mut Sketch, rule: Rule, values: &dyn Fn(&Rule) -> Option<f64>) -> Result<(u32, Solved), Option<u32>> {
    let run = |t: &mut Sketch| {
        let v: HashMap<u32, f64> = t.rules.iter().filter_map(|r| Some((r.id, values(&r.rule)?))).collect();
        solve_after(t, &|id| v.get(&id).copied(), &rule)
    };
    let mut with = s.clone();
    let id = with.say(rule.clone());
    let mut done = with.clone();
    let open = match run(&mut done) {
        Ok(r) => { *s = done; return Ok((id, r)) }
        Err(c) => c.open,
    };
    // where rules pull against each other none of them holds quite: the one to blame is among those, the latest first
    let mut blame: Vec<u32> = open.into_iter().filter(|r| *r != id).take(12).collect();
    blame.sort_unstable_by(|a, b| b.cmp(a));
    if blame.is_empty() { blame = s.rules.iter().rev().map(|r| r.id).take(12).collect() }
    Err(blame.into_iter().find(|other| {
        let mut t = with.clone();
        t.rules.retain(|r| r.id != *other);
        run(&mut t).is_ok()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidkit::rng::Rng;

    /// Equations that hang together as those of a drawing do: most with neighbors, some with anything, some that say what others say.
    fn some(r: &mut Rng, m: usize, n: usize) -> Vec<Equation> {
        let mut e: Vec<Equation> = (0..m).map(|k| {
            let at = k * n / m;
            let by = (0..1 + r.below(5)).map(|_| (if r.chance(0.05) { r.below(n as u32) as usize } else { (at + r.below(8) as usize).min(n - 1) }, r.range(-1.0, 1.0))).collect();
            Equation { rule: 1 + k as u32, value: r.range(-1.0, 1.0), by }
        }).collect();
        for k in 0..m / 10 { let (a, b) = (r.below(m as u32) as usize, r.below(m as u32) as usize); let by = e[a].by.iter().chain(&e[b].by).map(|(i, v)| (*i, v * 2.0)).collect(); e.push(Equation { rule: (m + k + 1) as u32, value: 0.0, by }) }
        e
    }
    /// The same solution as with the whole matrix written out, in whatever order the equations come.
    #[test]
    fn a_narrow_matrix_gives_what_a_full_one_gives() {
        let mut r = Rng::new(1);
        for _ in 0..200 {
            let (m, n) = (2 + r.below(90) as usize, 10 + r.below(150) as usize);
            let (e, ease) = (some(&mut r, m, n), (0..n).map(|_| if r.chance(0.1) { 0.0 } else { 1.0 }).collect::<Vec<_>>());
            let m = e.len();
            let row = |q: &Equation| { let mut v = vec![0.0; n]; for (i, x) in &q.by { v[*i] += x } v };
            let full: Vec<Vec<f64>> = e.iter().map(row).collect();
            let gram = |i: usize, j: usize| (0..n).map(|k| full[i][k] * full[j][k] * ease[k]).sum::<f64>() + if i == j { 0.1 } else { 0.0 };
            let mut a: Vec<f64> = (0..m * m).map(|k| gram(k / m, k % m)).collect();
            let mut x: Vec<f64> = e.iter().map(|q| q.value).collect();
            assert!(cholesky(&mut a, &mut x, m));
            let (order, near) = side_by_side(&e, n, &ease);
            let mut place = vec![0; m];
            for (k, o) in order.iter().enumerate() { place[*o] = k }
            let mut g = Narrow::new(order.iter().enumerate().map(|(k, o)| near[*o].iter().map(|j| place[*j]).fold(k, usize::min)).collect());
            for k in 0..m { for j in g.first[k]..=k { let p = g.start[k] + j - g.first[k]; g.at[p] = gram(order[k], order[j]) } for j in 0..g.first[k] { assert!(gram(order[k], order[j]).abs() < 1e-15, "left out, but not nothing") } }
            let mut y: Vec<f64> = order.iter().map(|i| e[*i].value).collect();
            assert!(g.solve(&mut y));
            for (k, i) in order.iter().enumerate() { assert!((y[k] - x[*i]).abs() < 1e-9 * (1.0 + x[*i].abs()), "{} {}", y[k], x[*i]) }
        }
    }
    /// What is said twice, and what can't move any more, as it was counted with all numbers written out.
    #[test]
    fn counted_as_before() {
        fn written_out(e: &[Equation], n: usize) -> (usize, Vec<u32>, Vec<bool>) {
            let (mut base, mut news): (Vec<Vec<f64>>, Vec<(u32, bool)>) = (Vec::new(), Vec::new());
            for q in e {
                let mut r = vec![0.0; n];
                for (i, v) in &q.by { r[*i] += v }
                let len = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>().sqrt();
                let l = len(&r);
                if l > 0.0 { for v in &mut r { *v /= l } }
                for _ in 0..2 { for b in &base { let d: f64 = r.iter().zip(b).map(|(a, b)| a * b).sum(); for (a, b) in r.iter_mut().zip(b) { *a -= d * b } } }
                let l = len(&r);
                if l > 1e-7 { for v in &mut r { *v /= l } base.push(r) }
                news.push((q.rule, l > 1e-7));
            }
            let still = (0..n).map(|i| base.iter().map(|b| b[i] * b[i]).sum::<f64>() > 1.0 - 1e-7).collect();
            (base.len(), news.into_iter().filter(|x| !x.1).map(|x| x.0).collect(), still)
        }
        let mut r = Rng::new(2);
        for _ in 0..200 {
            let (m, n) = (1 + r.below(80) as usize, 8 + r.below(90) as usize);
            let e = some(&mut r, m, n);
            assert_eq!(said_twice(&e, n), written_out(&e, n));
        }
    }
}
