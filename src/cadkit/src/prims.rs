//! What files with flat drawings are made of, on its way into a drawing of ours: lines, arcs and circles in millimeters.
//! Everything else (splines, ellipses, Bezier curves) becomes arcs that run into each other and stay within a hundredth of a
//! millimeter.

use crate::sketch::{Shape, Sketch};
use solidkit::{Vec2, vec2};
use std::collections::HashMap;
use std::f64::consts::TAU;

/// How far an arc may be from the curve it stands for.
pub const CLOSE: f64 = 0.01;
/// Ends that are this close to each other are one point: files are written with three or four digits.
const SAME: f64 = 0.002;
/// Nothing rounder than this, in millimeters.
const LARGE: f64 = 1e5;
/// More curves than this can't be worked with by hand.
pub const MOST: usize = 5000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prim {
    Line { a: Vec2, b: Vec2 },
    /// counter-clockwise
    Arc { center: Vec2, from: Vec2, to: Vec2 },
    Circle { center: Vec2, radius: f64 },
}

/// x' = a x + c y + e, y' = b x + d y + f
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine(pub [f64; 6]);
impl Affine {
    pub const ONE: Affine = Affine([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    pub fn point(&self, p: Vec2) -> Vec2 {
        let m = &self.0;
        vec2(m[0] * p.x + m[2] * p.y + m[4], m[1] * p.x + m[3] * p.y + m[5])
    }
    pub fn way(&self, v: Vec2) -> Vec2 {
        let m = &self.0;
        vec2(m[0] * v.x + m[2] * v.y, m[1] * v.x + m[3] * v.y)
    }
    /// First `inner`, then this one.
    pub fn after(&self, inner: &Affine) -> Affine {
        let (x, y, o) = (self.way(vec2(inner.0[0], inner.0[1])), self.way(vec2(inner.0[2], inner.0[3])), self.point(vec2(inner.0[4], inner.0[5])));
        Affine([x.x, x.y, y.x, y.y, o.x, o.y])
    }
    pub fn moved(x: f64, y: f64) -> Affine {
        Affine([1.0, 0.0, 0.0, 1.0, x, y])
    }
    pub fn scaled(x: f64, y: f64) -> Affine {
        Affine([x, 0.0, 0.0, y, 0.0, 0.0])
    }
    pub fn turned(degrees: f64) -> Affine {
        let (s, c) = degrees.to_radians().sin_cos();
        Affine([c, s, -s, c, 0.0, 0.0])
    }
    /// How much larger it makes things when circles stay circles; negative when it mirrors too. None: circles get flat.
    pub fn even(&self) -> Option<f64> {
        let (x, y) = (vec2(self.0[0], self.0[1]), vec2(self.0[2], self.0[3]));
        let (l, m) = (x.length(), y.length());
        let k = x.x * y.y - x.y * y.x;
        (l > 0.0 && (l - m).abs() < 1e-6 * l && x.dot(y).abs() < 1e-6 * l * m).then_some(if k < 0.0 { -l } else { l })
    }
    pub fn is_usable(&self) -> bool {
        self.0.iter().all(|v| v.is_finite())
    }
}

/// Collects what a file holds.
#[derive(Default)]
pub struct Prims {
    pub all: Vec<Prim>,
    /// which of them are only there to hold on to (center lines and the like)
    help: Vec<bool>,
    /// what comes next is
    pub as_help: bool,
    /// the file has more than can be worked with
    pub too_many: bool,
}
impl Prims {
    fn add(&mut self, p: Prim) {
        // rounder than anything that could be printed: a line, or nothing at all
        let p = match p {
            Prim::Line { a, b } | Prim::Arc { from: a, to: b, .. } if !(in_reach(a) && in_reach(b)) => return,
            Prim::Circle { center, radius } if !in_reach(center) || radius > LARGE => return,
            Prim::Arc { center, from, to } if !((from - center).length() < 8.0 * LARGE) => if sweep(center, from, to) < 0.5 || !center.x.is_finite() { Prim::Line { a: from, b: to } } else { return },
            p => p,
        };
        if self.all.len() >= MOST { self.too_many = true } else { self.all.push(p); self.help.push(self.as_help) }
    }
    pub fn line(&mut self, t: &Affine, a: Vec2, b: Vec2) {
        let (a, b) = (t.point(a), t.point(b));
        if (b - a).length() > SAME / 2.0 && in_reach(a) && in_reach(b) { self.add(Prim::Line { a, b }) }
    }
    /// A part of an ellipse, from one angle to another (in radians, either way round). `x`, `y`: its half axes.
    pub fn ellipse(&mut self, t: &Affine, center: Vec2, x: Vec2, y: Vec2, from: f64, to: f64) {
        let turn = to - from;
        if !(turn.abs() > 1e-9) || !turn.is_finite() { return }
        let (c, u, v) = (t.point(center), t.way(x), t.way(y));
        let at = |a: f64| c + u * a.cos() + v * a.sin();
        if !in_reach(c) || !in_reach(at(from)) || u.length().max(v.length()) < SAME { return }
        let round = (u.length() - v.length()).abs() < 1e-6 * u.length() && u.dot(v).abs() < 1e-6 * u.length() * v.length();
        if round {
            let r = u.length();
            if turn.abs() > TAU - 1e-6 { return self.add(Prim::Circle { center: c, radius: r }) }
            let left = (u.x * v.y - u.y * v.x > 0.0) == (turn > 0.0);
            let (a, b) = (at(from), at(to));
            return self.add(if left { Prim::Arc { center: c, from: a, to: b } } else { Prim::Arc { center: c, from: b, to: a } });
        }
        let way = |a: f64| (u * -a.sin() + v * a.cos()) * turn.signum();
        let n = (turn.abs() / (TAU / 4.0)).ceil().max(1.0) as usize;
        for k in 0..n {
            let (a, b) = (from + turn * k as f64 / n as f64, from + turn * (k + 1) as f64 / n as f64);
            self.curve(&|s| (at(a + (b - a) * s), way(a + (b - a) * s)), 0.0, 1.0, 0);
        }
    }
    pub fn cubic(&mut self, t: &Affine, p: [Vec2; 4]) {
        let p = p.map(|p| t.point(p));
        if !p.iter().all(|p| in_reach(*p)) { return }
        let at = |s: f64| { let r = 1.0 - s; p[0] * (r * r * r) + p[1] * (3.0 * r * r * s) + p[2] * (3.0 * r * s * s) + p[3] * (s * s * s) };
        let way = |s: f64| {
            let r = 1.0 - s;
            let d = (p[1] - p[0]) * (r * r) + (p[2] - p[1]) * (2.0 * r * s) + (p[3] - p[2]) * (s * s);
            // where a control point lies on an end the direction comes from the next one
            if d.length() > 1e-9 * (p[3] - p[0]).length().max(1e-9) { d } else if s < 0.5 { let e = p[2] - p[0]; if e.length() > 1e-9 { e } else { p[3] - p[0] } } else { let e = p[3] - p[1]; if e.length() > 1e-9 { e } else { p[3] - p[0] } }
        };
        // in two halves at least, or a loop could look like nothing
        for k in 0..2 { self.curve(&|s| (at(s), way(s)), f64::from(k) / 2.0, f64::from(k + 1) / 2.0, 0) }
    }
    /// A smooth curve between two of its places as arcs: two that run into each other, halved until they are close enough.
    pub fn curve(&mut self, f: &dyn Fn(f64) -> (Vec2, Vec2), s: f64, e: f64, depth: u32) {
        let ((p, u), (q, v)) = (f(s), f(e));
        let l = (q - p).length();
        if l < SAME / 2.0 && depth > 3 { return }
        let samples: Vec<Vec2> = (1..8).map(|k| f(s + (e - s) * f64::from(k) / 8.0).0).collect();
        let off_line = |a: Vec2, b: Vec2, x: Vec2| { let d = b - a; let t = ((x - a).dot(d) / d.dot(d).max(1e-300)).clamp(0.0, 1.0); (a + d * t - x).length() };
        if l > SAME / 2.0 && samples.iter().all(|x| off_line(p, q, *x) < CLOSE / 4.0) { return self.add(Prim::Line { a: p, b: q }) }
        let two = biarc(p, u, q, v);
        if let Some(two) = two && samples.iter().all(|x| two.iter().map(|a| off(a, *x)).fold(f64::MAX, f64::min) < CLOSE) {
            for a in two { if size(&a) > SAME / 2.0 { self.add(a) } }
            return;
        }
        if depth > 14 || self.too_many { return self.add(Prim::Line { a: p, b: q }) }
        let m = (s + e) / 2.0;
        self.curve(f, s, m, depth + 1);
        self.curve(f, m, e, depth + 1);
    }
}

fn in_reach(p: Vec2) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.x.abs() < 1e5 && p.y.abs() < 1e5
}
/// The short way around this center is a line, as far as anyone could measure.
fn flat(a: Vec2, b: Vec2, center: Vec2) -> bool {
    let r = (a - center).length();
    r > LARGE && (b - a).length().powi(2) / (8.0 * r) < CLOSE / 20.0
}
fn left(v: Vec2) -> Vec2 {
    vec2(-v.y, v.x)
}
/// From p in the direction u to q along a circle.
fn arc(p: Vec2, u: Vec2, q: Vec2) -> Option<Prim> {
    let (w, n) = (q - p, left(u));
    let k = w.dot(n);
    let l = w.dot(w);
    if l < 1e-18 { return None }
    if k.abs() < 1e-7 * l.sqrt() { return (w.dot(u) > 0.0).then_some(Prim::Line { a: p, b: q }) }
    let center = p + n * (l / (2.0 * k));
    if w.dot(u) > 0.0 && flat(p, q, center) { return Some(Prim::Line { a: p, b: q }) }
    Some(if k > 0.0 { Prim::Arc { center, from: p, to: q } } else { Prim::Arc { center, from: q, to: p } })
}
/// Two arcs from p to q that begin and end in the given directions and run into each other.
fn biarc(p: Vec2, u: Vec2, q: Vec2, v: Vec2) -> Option<[Prim; 2]> {
    let (u, v) = (u * (1.0 / u.length()), v * (1.0 / v.length()));
    if !(u.x.is_finite() && v.x.is_finite()) { return None }
    let w = q - p;
    let t = u + v;
    let (a, b, c) = (2.0 * (1.0 - u.dot(v)), 2.0 * w.dot(t), w.dot(w));
    let d = if a.abs() < 1e-9 { if b.abs() < 1e-12 { return None } c / b } else { (-b + (b * b + 4.0 * a * c).sqrt()) / (2.0 * a) };
    if !(d.is_finite() && d > 0.0) { return None }
    let m = (p + q + (u - v) * d) * 0.5;
    let first = arc(p, u, m)?;
    // the second one is looked at from its end, going back
    let second = match arc(q, v * -1.0, m)? { Prim::Line { a, b } => Prim::Line { a: b, b: a }, x => x };
    Some([first, second])
}
fn sweep(center: Vec2, from: Vec2, to: Vec2) -> f64 {
    let (a, b) = (from - center, to - center);
    (b.y.atan2(b.x) - a.y.atan2(a.x)).rem_euclid(TAU)
}
fn off(p: &Prim, x: Vec2) -> f64 {
    match *p {
        Prim::Line { a, b } => { let d = b - a; let t = ((x - a).dot(d) / d.dot(d).max(1e-300)).clamp(0.0, 1.0); (a + d * t - x).length() }
        Prim::Circle { center, radius } => ((x - center).length() - radius).abs(),
        Prim::Arc { center, from, to } => if sweep(center, from, x) <= sweep(center, from, to) { ((x - center).length() - (from - center).length()).abs() } else { (x - from).length().min((x - to).length()) },
    }
}
fn size(p: &Prim) -> f64 {
    match *p { Prim::Line { a, b } => (b - a).length(), Prim::Circle { radius, .. } => radius, Prim::Arc { center, from, to } => sweep(center, from, to) * (from - center).length() }
}

impl Prims {
    /// The box around all of it.
    pub fn bounds(&self) -> Option<(Vec2, Vec2)> {
        let mut b: Option<(Vec2, Vec2)> = None;
        let mut take = |p: Vec2| b = Some(b.map_or((p, p), |(l, h)| (vec2(l.x.min(p.x), l.y.min(p.y)), vec2(h.x.max(p.x), h.y.max(p.y)))));
        for p in &self.all {
            match *p {
                Prim::Line { a, b } => { take(a); take(b) }
                Prim::Circle { center, radius } => { take(center - vec2(radius, radius)); take(center + vec2(radius, radius)) }
                Prim::Arc { center, from, to } => {
                    take(from);
                    take(to);
                    let r = (from - center).length();
                    for d in [vec2(r, 0.0), vec2(0.0, r), vec2(-r, 0.0), vec2(0.0, -r)] { if sweep(center, from, center + d) < sweep(center, from, to) { take(center + d) } }
                }
            }
        }
        b
    }
    /// Many programs write a circle as two or four arcs. It is one circle again, with a diameter one can type.
    fn close_circles(&mut self) {
        let key = |c: Vec2, r: f64| [c.x, c.y, r].map(|v| (v / (2.0 * SAME)).round() as i64);
        let mut round: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
        for (k, p) in self.all.iter().enumerate() { if let Prim::Arc { center, from, .. } = p { round.entry(key(*center, (*from - *center).length())).or_default().push(k) } }
        let mut gone = vec![false; self.all.len()];
        for l in round.values() {
            // one after the other, each beginning where the last one ended, all the way round
            let arc = |k: usize| match self.all[k] { Prim::Arc { center, from, to } => (center, from, to), _ => unreachable!("only arcs are in here") };
            for &first in l {
                if gone[first] { continue }
                let (center, start, mut end) = arc(first);
                let mut turn = sweep(center, start, end);
                let mut chain = vec![first];
                while (end - start).length() > SAME || turn < 6.0 {
                    let Some(&n) = l.iter().find(|n| !gone[**n] && !chain.contains(n) && self.help[**n] == self.help[first] && (arc(**n).1 - end).length() < SAME) else { break };
                    turn += sweep(center, arc(n).1, arc(n).2);
                    end = arc(n).2;
                    chain.push(n);
                }
                if (end - start).length() < SAME && (turn - TAU).abs() < 0.01 && chain.len() > 1 {
                    for k in &chain[1..] { gone[*k] = true }
                    let radius = (start - center).length();
                    self.all[first] = Prim::Circle { center, radius };
                    gone[first] = false;
                    break;
                }
            }
        }
        let mut k = 0;
        self.all.retain(|_| { k += 1; !gone[k - 1] });
        k = 0;
        self.help.retain(|_| { k += 1; !gone[k - 1] });
    }
    /// A drawing of it, moved by this. Ends that lie on each other are one point, and what is there twice is there once.
    pub fn into_sketch(mut self, by: Vec2) -> Sketch {
        self.close_circles();
        let mut s = Sketch::default();
        let mut grid: HashMap<(i64, i64), Vec<(u32, Vec2)>> = HashMap::new();
        let mut point = |s: &mut Sketch, p: Vec2, share: bool| -> u32 {
            let key = |v: f64| (v / SAME).floor() as i64;
            let (x, y) = (key(p.x), key(p.y));
            if share { for i in -1..=1 { for j in -1..=1 { if let Some((id, _)) = grid.get(&(x + i, y + j)).and_then(|l| l.iter().find(|q| (q.1 - p).length() < SAME)) { return *id } } } }
            let id = s.point(p.x, p.y);
            grid.entry((x, y)).or_default().push((id, p));
            id
        };
        let mut there: std::collections::HashSet<(u8, u32, u32, i64)> = std::collections::HashSet::new();
        for (p, help) in self.all.into_iter().zip(self.help) {
            let before = s.curves.len();
            match p {
                Prim::Line { a, b } => {
                    let (a, b) = (point(&mut s, a + by, true), point(&mut s, b + by, true));
                    if a != b && there.insert((0, a.min(b), a.max(b), 0)) { s.line(a, b); }
                }
                Prim::Circle { center, radius } => {
                    let c = point(&mut s, center + by, true);
                    if there.insert((1, c, c, (radius / SAME).round() as i64)) { s.circle(c, radius); }
                }
                Prim::Arc { center, from, to } => {
                    let r = (from - center).length();
                    let (a, b) = (point(&mut s, from + by, true), point(&mut s, to + by, true));
                    // the ends may have moved a hair: the middle goes to where both are equally far away again
                    let (Some(p), Some(q)) = (s.at(a), s.at(b)) else { continue };
                    let w = q - p;
                    let l = w.length();
                    if a == b { if l < SAME && sweep(center, from, to) > TAU / 2.0 { let c = point(&mut s, center + by, true); if there.insert((1, c, c, (r / SAME).round() as i64)) { s.circle(c, r); if let Some(c) = s.curves.last_mut() { c.help = help } } } continue }
                    let n = left(w) * (1.0 / l);
                    let m = (p + q) * 0.5;
                    let c = m + n * (center + by - m).dot(n);
                    if !there.insert((2, a, b, ((c - m).dot(n) / SAME).round() as i64)) { continue }
                    let c = point(&mut s, c, false);
                    s.curve(Shape::Arc { center: c, from: a, to: b });
                }
            }
            for c in &mut s.curves[before..] { c.help = help }
        }
        s
    }
}
