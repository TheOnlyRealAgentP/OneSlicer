//! A part as it is drawn on paper: seen straight from one side, with the lines that are hidden.
//!
//! What is drawn: edges where the surface has a kink, and the outlines of round faces. Each line is cut wherever another one
//! crosses it in the picture, because only there something can come before it. Then each piece is looked at once.

use crate::prims::{Affine, Prim, Prims};
use serde::{Deserialize, Serialize};
use solidkit::{Curve3, Frame, Job, Ray, Solid, Surface, Vec2, Vec3, vec2, vec3};
use rayon::prelude::*;
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side { Front, Back, Left, Right, Top, Below, Slanted }
impl Side {
    /// To the right, up, and to the eye.
    pub fn frame(self) -> Frame {
        let (x, z) = match self {
            Side::Front => (vec3(1.0, 0.0, 0.0), vec3(0.0, -1.0, 0.0)),
            Side::Back => (vec3(-1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0)),
            Side::Right => (vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0)),
            Side::Left => (vec3(0.0, -1.0, 0.0), vec3(-1.0, 0.0, 0.0)),
            Side::Top => (vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0)),
            Side::Below => (vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, -1.0)),
            Side::Slanted => (vec3(1.0, 1.0, 0.0), vec3(1.0, -1.0, 1.0)),
        };
        Frame::with_x(vec3(0.0, 0.0, 0.0), z, x)
    }
}

/// What a side looks like, in millimeters, with the part's own zero.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub seen: Vec<Prim>,
    pub hidden: Vec<Prim>,
    /// what a size can hold on to: straight lines in their true length, and round things seen straight from above
    pub marks: Vec<Mark>,
}
/// A line of the part in the picture, whole, also where something is before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub of: Source,
    pub shape: MarkShape,
    /// some of it is to be seen
    pub seen: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MarkShape { Line { a: Vec2, b: Vec2 }, Round { center: Vec2, radius: f64, whole: bool }, /// a round face seen from its side: its middle
    Axis { a: Vec2, b: Vec2 } }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Edge(u32),
    /// where a round face turns away: the face, and which of its two sides (counted from left to right)
    Outline(u32, bool),
    Axis(u32),
}

/// Lines in the picture closer than this are one.
const SAME: f64 = 2e-3;
/// How far beside a line the eye looks past it.
const BESIDE: f64 = 1e-3;

/// A line in space. Its places go from 0 to 1 for each step of its points.
enum Wire {
    /// points in a row; straight when there are two
    Chain(Vec<Vec3>),
    /// around `center`, `x` and `y` are its half axes, from one angle to a larger one
    Round { center: Vec3, x: Vec3, y: Vec3, from: f64, to: f64, steps: usize },
}
impl Wire {
    fn steps(&self) -> usize {
        match self { Wire::Chain(p) => p.len() - 1, Wire::Round { steps, .. } => *steps }
    }
    fn at(&self, t: f64) -> Vec3 {
        match self {
            Wire::Chain(p) => { let k = (t.floor() as usize).min(p.len() - 2); p[k].lerp(p[k + 1], t - k as f64) }
            Wire::Round { center, x, y, from, to, steps } => { let (s, c) = (from + (to - from) * t / *steps as f64).sin_cos(); *center + *x * c + *y * s }
        }
    }
    /// Where the piece between two of its places comes closest to this place of the picture, and how close.
    fn beside(&self, from: f64, to: f64, x: Vec2, flat: &dyn Fn(Vec3) -> Vec2) -> (f64, f64) {
        let off = |t: f64| (flat(self.at(t)) - x).length();
        let on_line = |a: f64, b: f64| { let (p, q) = (flat(self.at(a)), flat(self.at(b))); let d = q - p; let t = ((x - p).dot(d) / d.dot(d).max(1e-300)).clamp(0.0, 1.0); (a + (b - a) * t, (p + d * t - x).length()) };
        let mut best = (from, f64::MAX);
        let mut a = from;
        while a < to { let b = (a.floor() + 1.0).min(to); let n = on_line(a, b); if n.1 < best.1 { best = n } a = b }
        if matches!(self, Wire::Chain(_)) || best.1 > 0.2 { return best }
        // on the curve itself, not on its chords
        let (mut l, mut h) = ((best.0 - 1.0).max(from), (best.0 + 1.0).min(to));
        for _ in 0..24 { let (a, b) = (l + (h - l) * 0.382, l + (h - l) * 0.618); if off(a) < off(b) { h = b } else { l = a } }
        let t = (l + h) / 2.0;
        let t = if t - from < 1e-4 && off(from) <= off(t) + 1e-9 { from } else if to - t < 1e-4 && off(to) <= off(t) + 1e-9 { to } else { t };
        (t, off(t))
    }
    fn round(center: Vec3, x: Vec3, y: Vec3, from: f64, to: f64) -> Wire {
        Wire::Round { center, x, y, from, to, steps: (((to - from) / (TAU / 144.0)).ceil() as usize).max(2) }
    }
}

/// A piece of a wire between two places where something crosses it.
#[derive(Clone, Copy)]
struct Bit { wire: usize, from: f64, to: f64, seen: bool, gone: bool }

/// None: it was canceled.
pub fn view(s: &Solid, side: Side, hidden: bool, job: &Job) -> Option<View> {
    view_with(s, side, hidden, job, &|_| {})
}
/// The same, and tells how far it is, from 0 to 1, from whatever thread is at work.
pub fn view_with(s: &Solid, side: Side, hidden: bool, job: &Job, progress: &(dyn Fn(f64) + Sync)) -> Option<View> {
    if s.is_empty() { return Some(View::default()) }
    progress(0.0);
    let f = side.frame();
    let eye = f.z;
    let flat = |p: Vec3| { let q = f.to_local(p); vec2(q.x, q.y) };
    let (mut wires, mut beside, mut from) = (Vec::new(), Vec::new(), Vec::new());
    for (w, faces, e) in edges(s, eye) { wires.push(w); beside.push(faces); from.push(Source::Edge(e)) }
    let of_edges = wires.len();
    for (w, face) in outlines(s, eye) { wires.push(w); beside.push([face, face]); from.push(Source::Outline(face, false)) }
    // the exact surfaces say where a face looks, better than its triangles. +1 or -1: their normal looks out of the part or into it
    let mut out_of = vec![0.0; s.faces().len()];
    for (t, face) in s.triangles().iter().zip(s.face_of_triangle()) {
        if out_of[*face as usize] != 0.0 { continue }
        let q = t.map(|k| s.positions()[k as usize]);
        if let Some(n) = s.faces()[*face as usize].surface.normal_at(q[0]).filter(|n| n.is_finite()) { out_of[*face as usize] = n.dot((q[1] - q[0]).cross(q[2] - q[0])).signum() }
    }
    let looks = |face: u32, p: Vec3| s.faces()[face as usize].surface.normal_at(p).filter(|n| n.is_finite() && out_of[face as usize] != 0.0).map(|n| n.dot(eye) * out_of[face as usize]);
    // the pictures of all steps
    struct Step { a: Vec2, b: Vec2, wire: usize, at: usize }
    let mut steps: Vec<Step> = Vec::new();
    for (w, wire) in wires.iter().enumerate() {
        let mut a = flat(wire.at(0.0));
        for k in 0..wire.steps() { let b = flat(wire.at((k + 1) as f64)); steps.push(Step { a, b, wire: w, at: k }); a = b }
    }
    // who crosses whom, from left to right
    let low = |s: &Step| vec2(s.a.x.min(s.b.x) - SAME, s.a.y.min(s.b.y) - SAME);
    let high = |s: &Step| vec2(s.a.x.max(s.b.x) + SAME, s.a.y.max(s.b.y) + SAME);
    let mut order: Vec<usize> = (0..steps.len()).collect();
    order.sort_by(|a, b| low(&steps[*a]).x.total_cmp(&low(&steps[*b]).x));
    let mut cuts: Vec<Vec<f64>> = wires.iter().map(|w| vec![0.0, w.steps() as f64]).collect();
    // where an outline turns back in the picture it goes behind its own face, without anything crossing it
    for (w, wire) in wires.iter().enumerate() { if let Wire::Chain(p) = wire { cuts[w].extend((1..p.len() - 1).filter(|k| (flat(p[*k]) - flat(p[k - 1])).unit().dot((flat(p[k + 1]) - flat(p[*k])).unit()) < 0.5).map(|k| k as f64)) } }
    // an edge of a round face touches the outline of that face where it goes behind, and does not cross it
    for (w, wire) in wires[..of_edges].iter().enumerate() {
        for f in beside[w] {
            if matches!(s.faces()[f as usize].surface, Surface::Plane { .. }) { continue }
            let to_eye = |t: f64| looks(f, wire.at(t)).map(|v| v > 0.0);
            let mut a = to_eye(0.0);
            for k in 0..wire.steps() {
                let b = to_eye((k + 1) as f64);
                if let (Some(x), Some(y)) = (a, b) && x != y {
                    let (mut l, mut h) = (k as f64, (k + 1) as f64);
                    for _ in 0..30 { let m = (l + h) / 2.0; if to_eye(m) == Some(x) { l = m } else { h = m } }
                    cuts[w].push(h);
                }
                a = b;
            }
        }
    }
    let mut open: Vec<usize> = Vec::new();
    for (n, i) in order.into_iter().enumerate() {
        if n % 1024 == 0 && job.is_canceled() { return None }
        let (l, h) = (low(&steps[i]), high(&steps[i]));
        open.retain(|j| high(&steps[*j]).x >= l.x);
        for j in &open {
            let (p, q) = (&steps[i], &steps[*j]);
            if low(q).y > h.y || high(q).y < l.y || p.wire == q.wire && p.at.abs_diff(q.at) < 2 { continue }
            let ends = |s: &Step| [s.at == 0, s.at + 1 == wires[s.wire].steps()];
            crossing([p.a, p.b], ends(p), [q.a, q.b], ends(q), &mut |t, u| { if let Some(t) = t { cuts[p.wire].push(p.at as f64 + t) } if let Some(u) = u { cuts[q.wire].push(q.at as f64 + u) } });
        }
        open.push(i);
    }
    // each piece is looked at from in front, a hair beside it on both sides
    let far = s.bounds().reach() * 2.0 + 10.0;
    let near = (4.0 * s.tolerance()).max(2e-3);
    let free = |p: Vec3, own: &[u32]| {
        let from = p + eye * (far - p.dot(eye));
        s.pick(Ray { from, dir: eye * -1.0, spread: 0.0 }).face.is_none_or(|h| {
            let before = far - p.dot(eye) - h.distance;
            before < near || before < 0.5 && own.contains(&h.face)
        })
    };
    // on parts with thousands of edges letters and the like collapse into strips no one could see on paper
    let fine = if wires.len() > 1200 { 0.02 } else { SAME / 2.0 };
    let ready = AtomicUsize::new(0);
    let of_wire = |(w, c): (usize, &mut Vec<f64>)| {
        let (wire, mut bits) = (&wires[w], Vec::<Bit>::new());
        if job.is_canceled() { return bits }
        let n = ready.fetch_add(1, Ordering::Relaxed);
        if n % 64 == 0 { progress(0.1 + 0.5 * n as f64 / wires.len() as f64) }
        c.sort_by(f64::total_cmp);
        let long = |a: f64, b: f64| (flat(wire.at(b)) - flat(wire.at(a))).length().max((flat(wire.at((a + b) / 2.0)) - flat(wire.at(a))).length());
        let mut from = c[0];
        for k in 1..c.len() {
            let last = k + 1 == c.len();
            if !last && long(from, c[k]) < fine { continue }
            let to = c[k];
            if to - from < 1e-12 { continue }
            let m = (from + to) / 2.0;
            let p = wire.at(m);
            let way = flat(wire.at(m + (to - from) * 1e-3)) - flat(wire.at(m - (to - from) * 1e-3));
            // a line that comes straight at the eye is a point
            if long(from, to) < SAME / 2.0 { if let Some(b) = bits.last_mut() && b.to == from { b.to = to } from = to; continue }
            let n = way.left().unit();
            let side = if n.is_finite() { (f.x * n.x + f.y * n.y) * BESIDE } else { f.x * BESIDE };
            let to_eye = beside[w].map(|f| looks(f, p));
            // where a face looks at the eye its own triangles can't be before it; an outline is where it just turns away
            let own: Vec<u32> = beside[w].iter().zip(to_eye).filter(|x| w >= of_edges || x.1.is_some_and(|v| v > 1e-9)).map(|x| *x.0).collect();
            let turned = w < of_edges && to_eye.iter().all(|v| v.is_some_and(|v| v < -1e-6));
            let seen = !turned && (free(p + side, &own) || free(p - side, &own));
            if seen || hidden { bits.push(Bit { wire: w, from, to, seen, gone: false }) }
            from = to;
        }
        bits
    };
    // each wire by itself, many at the same time
    let mut bits: Vec<Bit> = cuts.par_iter_mut().enumerate().map(of_wire).collect::<Vec<_>>().concat();
    if job.is_canceled() { return None }
    // what lies on top of each other in the picture is drawn once, and as seen when one of them is: long ones first
    let long: Vec<f64> = bits.iter().map(|b| { let w = &wires[b.wire]; (0..8).map(|k| { let g = |k: usize| flat(w.at(b.from + (b.to - b.from) * k as f64 / 8.0)); (g(k + 1) - g(k)).length() }).sum() }).collect();
    let mut first: Vec<usize> = (0..bits.len()).collect();
    first.sort_by(|a, b| bits[*b].seen.cmp(&bits[*a].seen).then(long[*b].total_cmp(&long[*a])));
    let mut grid = Grid::default();
    for (n, k) in first.into_iter().enumerate() {
        if n % 256 == 0 { if job.is_canceled() { return None } progress(0.6 + 0.3 * n as f64 / bits.len() as f64) }
        let b = bits[k];
        let w = &wires[b.wire];
        let g = |t: f64| flat(w.at(b.from + (b.to - b.from) * t));
        let covered = |x: Vec2| grid.near(x).any(|&(o, from, to)| { let o = bits[o as usize]; let (t, d) = wires[o.wire].beside(from, to, x, &flat); d < if t > o.from + 1e-9 && t < o.to - 1e-9 { 3.0 * SAME } else { SAME / 4.0 } });
        if [0.5, 0.03, 0.97, 0.25, 0.75].iter().all(|t| covered(g(*t))) { bits[k].gone = true; continue }
        let mut a = b.from;
        while a < b.to { let e = (a.floor() + 1.0).min(b.to); grid.put(flat(w.at(a)), flat(w.at(e)), (k as u32, a, e)); a = e }
    }
    // pieces that follow each other are one again
    let mut out = View::default();
    let mut k = 0;
    while k < bits.len() {
        let b = bits[k];
        let mut to = b.to;
        k += 1;
        if b.gone { continue }
        while k < bits.len() && bits[k].wire == b.wire && !bits[k].gone && bits[k].seen == b.seen && bits[k].from - to < 1e-9 { to = bits[k].to; k += 1 }
        let mut p = Prims::default();
        draw(&wires[b.wire], b.from, to, &flat, &mut p);
        if b.seen { out.seen.extend(p.all) } else { out.hidden.extend(p.all) }
    }
    progress(0.9);
    out.seen.extend(rim(s, &f, &out.seen, job)?);
    out.marks = marks(s, &f, &wires, &from, &bits);
    out.seen = straight(out.seen);
    out.hidden = straight(out.hidden);
    let (busy, size) = (is_busy(s), s.bounds().size().largest());
    if busy || wires.len() > 1200 { for all in [&mut out.seen, &mut out.hidden] { *all = without_crumbs(std::mem::take(all), 0.015 * size, if busy { 0.08 * size } else { 0.0 }) } }
    Some(out)
}

/// Short lines by where they are in the picture.
#[derive(Default)]
struct Grid(HashMap<(i32, i32), Vec<(u32, f64, f64)>>);
impl Grid {
    const CELL: f64 = 0.5;
    fn cell(p: Vec2) -> (i32, i32) {
        ((p.x / Self::CELL).floor() as i32, (p.y / Self::CELL).floor() as i32)
    }
    fn put(&mut self, a: Vec2, b: Vec2, what: (u32, f64, f64)) {
        let n = ((b - a).length() / (Self::CELL * 0.5)).ceil().max(1.0) as usize;
        let mut last = None;
        for i in 0..=n { let c = Self::cell(a.lerp(b, i as f64 / n as f64)); if last != Some(c) { self.0.entry(c).or_default().push(what); last = Some(c) } }
    }
    fn near(&self, x: Vec2) -> impl Iterator<Item = &(u32, f64, f64)> {
        let (i, j) = Self::cell(x);
        (-1..=1).flat_map(move |a| (-1..=1).map(move |b| (i + a, j + b))).filter_map(|c| self.0.get(&c)).flatten()
    }
}

/// Where two steps cross, as parts of their length; for two that lie on each other where one ends on the other.
fn crossing([a, b]: [Vec2; 2], first: [bool; 2], [c, d]: [Vec2; 2], second: [bool; 2], found: &mut dyn FnMut(Option<f64>, Option<f64>)) {
    let (u, v, w) = (b - a, d - c, c - a);
    let (l, m) = (u.length(), v.length());
    let k = u.cross(v);
    // (the shorter one leaves the other's line by less than a hair: they do not cross, they run along each other)
    if k.abs() > SAME / 4.0 * l.max(m) && k.abs() > 1e-6 * l * m {
        let (t, s) = (w.cross(v) / k, w.cross(u) / k);
        let (e, g) = (SAME / l, SAME / m);
        if t > -e && t < 1.0 + e && s > -g && s < 1.0 + g { found(Some(t.clamp(0.0, 1.0)), Some(s.clamp(0.0, 1.0))) }
        return;
    }
    let on = |p: Vec2, a: Vec2, d: Vec2, l: f64| { if l < SAME { return None } let t = (p - a).dot(d) / (l * l); (t > 0.0 && t < 1.0 && (p - a - d * t).length() < SAME).then_some(t) };
    // only where a line really ends, not where one of its steps does
    for (p, end) in [c, d].into_iter().zip(second) { if end && let Some(t) = on(p, a, u, l) { found(Some(t), None) } }
    for (p, end) in [a, b].into_iter().zip(first) { if end && let Some(t) = on(p, c, v, m) { found(None, Some(t)) } }
}

/// Freely shaped models are made of patches that meet at a few degrees where the real thing has no edge at all. (Benchy: 800 mm
/// of borders below 10 degrees, 30 mm between 10 and 50, 2200 mm above.)
struct Shallow(HashMap<(u32, u32), Vec3>);
const SHALLOW: f64 = 15.0;

impl Shallow {
    fn of(s: &Solid) -> Shallow {
        let p = s.positions();
        let mut m = HashMap::with_capacity(3 * s.triangles().len());
        for t in s.triangles() {
            let q = t.map(|k| p[k as usize]);
            let n = (q[1] - q[0]).cross(q[2] - q[0]).unit();
            for k in 0..3 { m.insert((t[k], t[(k + 1) % 3]), n); }
        }
        Shallow(m)
    }
    /// None for a real edge. Else the stretches of it, as numbers of corners, where one side looks at the eye and the other does not.
    fn outline(&self, corners: &[u32], closed: bool, at: &[Vec3], eye: Vec3) -> Option<Vec<std::ops::RangeInclusive<usize>>> {
        let (mut length, mut sum, mut runs) = (0.0, 0.0, Vec::<std::ops::RangeInclusive<usize>>::new());
        for k in 0..corners.len() - usize::from(!closed) {
            let (a, b) = (corners[k], corners[(k + 1) % corners.len()]);
            let (n, m) = (*self.0.get(&(a, b))?, *self.0.get(&(b, a))?);
            let l = (at[k + 1] - at[k]).length();
            length += l;
            sum += l * n.dot(m).clamp(-1.0, 1.0).acos().to_degrees();
            if (n.dot(eye) > 0.0) != (m.dot(eye) > 0.0) {
                match runs.last_mut() { Some(r) if *r.end() == k => *r = *r.start()..=k + 1, _ => runs.push(k..=k + 1) }
            }
        }
        (sum < SHALLOW * length).then_some(runs)
    }
}

/// With the faces on both sides.
fn edges(s: &Solid, eye: Vec3) -> Vec<(Wire, [u32; 2], u32)> {
    let p = s.positions();
    let shallow = is_busy(s).then(|| Shallow::of(s));
    let mut out = Vec::new();
    for (number, e) in s.edges().iter().enumerate() {
        let number = number as u32;
        if e.smooth || e.corners.len() < 2 { continue }
        let mut c: Vec<Vec3> = e.corners.iter().map(|k| p[*k as usize]).collect();
        if e.closed { c.push(c[0]) }
        if let Some(turns) = shallow.as_ref().and_then(|s| s.outline(&e.corners, e.closed, &c, eye)) {
            // no edge anybody would see on the part, but a surface may turn away from the eye right there
            for run in turns { out.push((Wire::Chain(c[run].to_vec()), e.faces, number)) }
            continue;
        }
        match e.curve {
            Curve3::Line => out.push((Wire::Chain(vec![c[0], c[c.len() - 1]]), e.faces, number)),
            Curve3::Circle { center, axis, radius } => {
                let x = (c[0] - center).unit() * radius;
                let y = axis.unit().cross(x);
                let angle = |q: Vec3| { let d = q - center; d.dot(y).atan2(d.dot(x)) };
                let to = if e.closed { TAU } else { let t = angle(c[c.len() - 1]).rem_euclid(TAU); if t < 1e-9 { TAU } else { t } };
                // seen from its edge a circle is a line: there and back
                if axis.unit().dot(eye).abs() < 1e-9 {
                    let turn = |d: Vec3| d.dot(y).atan2(d.dot(x));
                    let across = axis.cross(eye).unit();
                    let mut at: Vec<f64> = [turn(across), turn(across * -1.0)].iter().map(|t| t.rem_euclid(TAU)).filter(|t| *t > 1e-6 && *t < to - 1e-6).collect();
                    at.sort_by(f64::total_cmp);
                    at.insert(0, 0.0);
                    at.push(to);
                    for w in at.windows(2) { out.push((Wire::round(center, x, y, w[0], w[1]), e.faces, number)) }
                } else { out.push((Wire::round(center, x, y, 0.0, to), e.faces, number)) }
            }
            Curve3::Other => out.push((Wire::Chain(c), e.faces, number)),
        }
    }
    out
}

/// Everything in the picture a size can be taken from.
fn marks(s: &Solid, f: &Frame, wires: &[Wire], from: &[Source], bits: &[Bit]) -> Vec<Mark> {
    let flat = |p: Vec3| { let q = f.to_local(p); vec2(q.x, q.y) };
    let mut seen = vec![false; wires.len()];
    for b in bits { if b.seen { seen[b.wire] = true } }
    let mut out: Vec<Mark> = Vec::new();
    for (w, wire) in wires.iter().enumerate() {
        let shape = match wire {
            Wire::Chain(p) if p.len() == 2 && (p[1] - p[0]).unit().dot(f.z).abs() < 1e-6 && (p[1] - p[0]).length() > 0.05 => MarkShape::Line { a: flat(p[0]), b: flat(p[1]) },
            Wire::Round { center, x, y, from, to, .. } if x.unit().cross(y.unit()).dot(f.z).abs() > 1.0 - 1e-9 => MarkShape::Round { center: flat(*center), radius: x.length(), whole: to - from > TAU - 1e-6 },
            _ => continue,
        };
        out.push(Mark { of: from[w], shape, seen: seen[w] });
    }
    // which of the two outlines of a round face it is
    for k in 0..out.len() {
        let (Source::Outline(face, _), MarkShape::Line { a, b }) = (out[k].of, out[k].shape) else { continue };
        let m = (a + b) * 0.5;
        let second = out.iter().any(|o| match (o.of, o.shape) { (Source::Outline(g, _), MarkShape::Line { a, b }) if g == face => { let n = (a + b) * 0.5; (n - m).length() > 1e-6 && (n.x < m.x - 1e-9 || (n.x - m.x).abs() <= 1e-9 && n.y < m.y) } _ => false });
        out[k].of = Source::Outline(face, second);
    }
    // the middle of holes and pins that lie across the picture, as long as the face is
    // (not on parts with very many faces: there it would only be more lines)
    let few = s.faces().len() < 300;
    for (k, g) in s.faces().iter().enumerate().filter(|_| few) {
        let Surface::Cylinder { origin, axis, .. } = g.surface else { continue };
        let a = axis.unit();
        if a.dot(f.z).abs() > 1e-6 { continue }
        let p = s.positions();
        let (l, h) = g.loops.iter().flatten().flat_map(|e| s.edges()[e.0 as usize].corners.iter()).map(|c| (p[*c as usize] - origin).dot(a)).fold((f64::MAX, f64::MIN), |b, v| (b.0.min(v), b.1.max(v)));
        // a rounding is no hole: only where half of the way round is there
        let full = TAU * match g.surface { Surface::Cylinder { radius, .. } => radius, _ => 0.0 } * (h - l);
        let round = g.area > 0.48 * full;
        if h > l && round { out.push(Mark { of: Source::Axis(k as u32), shape: MarkShape::Axis { a: flat(origin + a * l), b: flat(origin + a * h) }, seen: !g.hollow || g.area < 0.75 * full }) }
    }
    out
}

/// Where a round face turns away from the eye.
fn outlines(s: &Solid, eye: Vec3) -> Vec<(Wire, u32)> {
    let mut all = Vec::new();
    let (p, t) = (s.positions(), s.triangles());
    let mut of: HashMap<u32, Vec<[Vec3; 2]>> = HashMap::new();
    // freely shaped faces have no surface to ask: at each corner the middle of the directions of its triangles in that face.
    // Where nearly all is freely shaped only the rim of the part is drawn: what lies within would come out in bits
    let area = |free: bool| s.faces().iter().filter(|f| !free || matches!(f.surface, Surface::Free)).map(|f| f.area).sum::<f64>();
    let only_rim = area(true) > 0.85 * area(false);
    let mut soft: HashMap<(u32, u32), Vec3> = HashMap::new();
    if !only_rim { for (c, f) in t.iter().zip(s.face_of_triangle()) {
        if !matches!(s.faces()[*f as usize].surface, Surface::Free) { continue }
        let q = c.map(|c| p[c as usize]);
        let n = (q[1] - q[0]).cross(q[2] - q[0]);
        for c in c { let v = soft.entry((*f, *c)).or_insert(vec3(0.0, 0.0, 0.0)); *v = *v + n }
    } }
    for (k, c) in t.iter().enumerate() {
        let face = s.face_of_triangle()[k];
        let surface = &s.faces()[face as usize].surface;
        let along = |a: Vec3| a.unit().dot(eye).abs() > 1.0 - 1e-9;
        let free = matches!(surface, Surface::Free);
        match surface { Surface::Plane { .. } => continue, Surface::Free if only_rim => continue, Surface::Cylinder { axis, .. } if along(*axis) => continue, _ => {} }
        let q = c.map(|c| p[c as usize]);
        // the tip of a cone looks in all directions: the outline runs from there straight to the other side of its triangle
        if let Surface::Cone { apex, .. } = surface && let Some(i) = (0..3).find(|i| (q[*i] - *apex).length() < 1e-6) {
            let (a, b) = (q[(i + 1) % 3], q[(i + 2) % 3]);
            if let (Some(m), Some(n)) = (surface.normal_at(a), surface.normal_at(b)) {
                let (m, n) = (m.dot(eye), n.dot(eye));
                if (m >= 1e-9) != (n >= 1e-9) { of.entry(face).or_default().push([q[i], a.lerp(b, ((1e-9 - m) / (n - m)).clamp(0.0, 1.0))]) }
            }
            continue;
        }
        let own = (q[1] - q[0]).cross(q[2] - q[0]).unit();
        let v: [f64; 3] = if free { c.map(|c| soft[&(face, c)].unit().dot(eye)) } else { q.map(|x| match surface.normal_at(x) { Some(n) if n.dot(own) < 0.0 => -n.dot(eye), Some(n) => n.dot(eye), None => own.dot(eye) }) };
        if v.iter().all(|v| v.abs() < 1e-7) { continue }
        let on = v.map(|v| v >= 1e-9);
        let mut ends = Vec::new();
        for i in 0..3 { let j = (i + 1) % 3; if on[i] != on[j] { ends.push(q[i].lerp(q[j], ((1e-9 - v[i]) / (v[j] - v[i])).clamp(0.0, 1.0))) } }
        if let [a, b] = ends[..] && (b - a).length() > 1e-9 { of.entry(face).or_default().push([a, b]) }
    }
    let mut faces: Vec<_> = of.into_iter().collect();
    faces.sort_by_key(|f| f.0);
    for (face, parts) in faces {
        let chains = chained(parts);
        let mut out: Vec<Wire> = Vec::new();
        match &s.faces()[face as usize].surface {
            // there the outline is known exactly
            Surface::Cylinder { origin, axis, radius } => {
                let a = axis.unit();
                let n = a.cross(eye).unit() * *radius;
                for c in chains {
                    let side = if (c[0] - *origin).dot(n) > 0.0 { n } else { n * -1.0 };
                    let h = c.iter().map(|q| (*q - *origin).dot(a));
                    let (l, h) = h.fold((f64::MAX, f64::MIN), |b, v| (b.0.min(v), b.1.max(v)));
                    if h - l > SAME { out.push(Wire::Chain(vec![*origin + side + a * l, *origin + side + a * h])) }
                }
            }
            // both sides of it meet in the tip
            Surface::Cone { apex, .. } => for c in chains.iter().flat_map(|c| { let tip = c.iter().position(|p| (*p - *apex).length() < 1e-6).filter(|k| *k > 0 && k + 1 < c.len()); match tip { Some(k) => vec![&c[..=k], &c[k..]], None => vec![&c[..]] } }) {
                // a straight line that ends in the tip or would
                let far = c.iter().copied().max_by(|a, b| (*a - *apex).length().total_cmp(&(*b - *apex).length())).expect("no chain is empty");
                let near = c.iter().copied().min_by(|a, b| (*a - *apex).length().total_cmp(&(*b - *apex).length())).expect("no chain is empty");
                if (far - near).length() > SAME { out.push(Wire::Chain(vec![near, far])) }
            },
            Surface::Sphere { center, radius } => for c in chains {
                let x = (c[0] - *center) - eye * (c[0] - *center).dot(eye);
                let x = x.unit() * *radius;
                let y = eye.cross(x);
                if !x.is_finite() { continue }
                let closed = (c[0] - c[c.len() - 1]).length() < 1e-6;
                // where a row of corners lies right on the outline, tiny loops come out besides the real one
                if c.windows(2).map(|w| (w[1] - w[0]).length()).sum::<f64>() < if closed { *radius * PI } else { SAME } { continue }
                let angle = |q: Vec3| { let d = q - *center; d.dot(y).atan2(d.dot(x)).rem_euclid(TAU) };
                let (m, e) = (angle(c[c.len() / 2]), angle(c[c.len() - 1]));
                out.push(if closed { Wire::round(*center, x, y, 0.0, TAU) } else if m <= e { Wire::round(*center, x, y, 0.0, e) } else { Wire::round(*center, x, y, e, TAU) });
            },
            _ => out.extend(chains.into_iter().map(Wire::Chain)),
        }
        all.extend(out.into_iter().map(|w| (w, face)));
    }
    all
}
/// Short lines that share their ends, one behind the other.
fn chained(parts: Vec<[Vec3; 2]>) -> Vec<Vec<Vec3>> {
    let key = |p: Vec3| [p.x, p.y, p.z].map(|v| (v * 1e6).round() as i64);
    let mut at: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    for (k, p) in parts.iter().enumerate() { for e in p { at.entry(key(*e)).or_default().push(k) } }
    let mut used = vec![false; parts.len()];
    let mut out = Vec::new();
    for k in 0..parts.len() {
        if used[k] { continue }
        used[k] = true;
        let mut chain = std::collections::VecDeque::from(parts[k]);
        for front in [false, true] {
            loop {
                let end = if front { chain[0] } else { chain[chain.len() - 1] };
                let Some(n) = at[&key(end)].iter().copied().find(|n| !used[*n]) else { break };
                used[n] = true;
                let [a, b] = parts[n];
                let next = if key(a) == key(end) { b } else { a };
                if front { chain.push_front(next) } else { chain.push_back(next) }
            }
        }
        out.push(chain.into());
    }
    out
}

fn draw(w: &Wire, from: f64, to: f64, flat: &dyn Fn(Vec3) -> Vec2, p: &mut Prims) {
    match w {
        Wire::Chain(c) => {
            let mut a = flat(w.at(from));
            for k in (from.floor() as usize + 1)..c.len() {
                let t = (k as f64).min(to);
                let b = flat(w.at(t));
                p.line(&Affine::ONE, a, b);
                a = b;
                if t >= to { break }
            }
        }
        Wire::Round { center, x, y, from: f, to: t, steps } => {
            let turn = |v: f64| f + (t - f) * v / *steps as f64;
            let o = flat(vec3(0.0, 0.0, 0.0));
            p.ellipse(&Affine::ONE, flat(*center), flat(*x) - o, flat(*y) - o, turn(from), turn(to));
        }
    }
}

/// The rim of the whole part, where nothing is behind it, as far as it is not drawn yet. The triangles always have a closed one;
/// where the exact outline of a face has a gap, because it runs from one small face to the next, this one fills it.
fn rim(s: &Solid, f: &Frame, seen: &[Prim], job: &Job) -> Option<Vec<Prim>> {
    let (p, eye) = (s.positions(), f.z);
    let flat = |k: u32| { let q = f.to_local(p[k as usize]); vec2(q.x, q.y) };
    let mut sides: HashMap<(u32, u32), i8> = HashMap::new();
    for c in s.triangles() {
        let q = c.map(|k| p[k as usize]);
        let to_eye = (q[1] - q[0]).cross(q[2] - q[0]).dot(eye) > 0.0;
        for i in 0..3 { let (a, b) = (c[i], c[(i + 1) % 3]); *sides.entry((a.min(b), a.max(b))).or_insert(0) += if to_eye { 1 } else { -1 } }
    }
    // (in an order of their own: a table gives them in another one each time, and where two lie on each other the first one is drawn)
    let mut sides: Vec<(u32, u32)> = sides.into_iter().filter(|x| x.1 == 0).map(|x| x.0).collect();
    sides.sort_unstable();
    let mut steps: Vec<(Vec2, Vec2, f64)> = sides.into_iter().map(|(a, b)| (flat(a), flat(b), (p[a as usize].dot(eye) + p[b as usize].dot(eye)) / 2.0)).filter(|x| (x.1 - x.0).length() > SAME / 2.0).collect();
    steps.sort_by(|a, b| a.0.x.min(a.1.x).total_cmp(&b.0.x.min(b.1.x)).then(a.0.y.total_cmp(&b.0.y)).then(a.1.y.total_cmp(&b.1.y)));
    let mut cuts: Vec<Vec<f64>> = vec![vec![0.0, 1.0]; steps.len()];
    let mut open: Vec<usize> = Vec::new();
    for i in 0..steps.len() {
        if i % 1024 == 0 && job.is_canceled() { return None }
        let (a, b, _) = steps[i];
        open.retain(|j| steps[*j].0.x.max(steps[*j].1.x) >= a.x.min(b.x));
        for &j in &open {
            let (c, d, _) = steps[j];
            if c.y.min(d.y) > a.y.max(b.y) || c.y.max(d.y) < a.y.min(b.y) { continue }
            crossing([a, b], [true; 2], [c, d], [true; 2], &mut |t, u| { if let Some(t) = t { cuts[i].push(t) } if let Some(u) = u { cuts[j].push(u) } });
        }
        open.push(i);
    }
    let far = s.bounds().reach() * 2.0 + 10.0;
    let empty = |q: Vec2| s.pick(Ray { from: f.to_world(vec3(q.x, q.y, far)), dir: eye * -1.0, spread: 0.0 }).face.is_none();
    // what is drawn already, a little beside it too: the triangles lie inside of round faces
    let mut drawn = Grid::default();
    let lines: Vec<(Vec2, Vec2)> = seen.iter().flat_map(points).collect();
    for (k, (a, b)) in lines.iter().enumerate() { drawn.put(*a, *b, (k as u32, 0.0, 1.0)) }
    let by = (3.0 * s.tolerance()).clamp(0.05, 0.2);
    let there = |q: Vec2| drawn.near(q).any(|x| { let (a, b) = lines[x.0 as usize]; let d = b - a; (a + d * ((q - a).dot(d) / d.dot(d).max(1e-300)).clamp(0.0, 1.0) - q).length() < by });
    let mut out = Vec::new();
    for (k, (a, b, _)) in steps.iter().enumerate() {
        if k % 1024 == 0 && job.is_canceled() { return None }
        let c = &mut cuts[k];
        c.sort_by(f64::total_cmp);
        let n = (*b - *a).left().unit() * (2.0 * BESIDE);
        for w in c.windows(2) {
            let (g, h) = (a.lerp(*b, w[0]), a.lerp(*b, w[1]));
            let m = (g + h) * 0.5;
            if (h - g).length() < SAME / 2.0 || there(m) && there(g) && there(h) || !(empty(m + n) || empty(m - n)) { continue }
            out.push(Prim::Line { a: g, b: h });
        }
    }
    Some(out)
}
/// Without what hangs on nothing and is shorter than `most`, and without strokes up to `loose` that begin and end in the air: a real
/// edge ends at another line, only the outline of a shallow dent does that.
fn without_crumbs(all: Vec<Prim>, most: f64, loose: f64) -> Vec<Prim> {
    let parts: Vec<Vec<(Vec2, Vec2)>> = all.iter().map(points).collect();
    let mut group: Vec<usize> = (0..all.len()).collect();
    fn root(g: &mut [usize], mut k: usize) -> usize { while g[k] != k { g[k] = g[g[k]]; k = g[k] } k }
    let cell = |p: Vec2| ((p.x / 0.05).floor() as i64, (p.y / 0.05).floor() as i64);
    let mut at: HashMap<(i64, i64), usize> = HashMap::new();
    for (k, l) in parts.iter().enumerate() {
        let (Some(a), Some(b)) = (l.first(), l.last()) else { continue };
        for e in [a.0, b.1] {
            let (x, y) = cell(e);
            for c in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (x + i, y + j))) { if let Some(o) = at.get(&c) { let (a, b) = (root(&mut group, *o), root(&mut group, k)); group[a] = b } }
            at.insert((x, y), k);
        }
    }
    // what ends at another line belongs to it; ends that touch nothing are counted
    let mut free = vec![0; all.len()];
    if loose > 0.0 {
        let mut grid = Grid::default();
        for (k, l) in parts.iter().enumerate() { for (n, (a, b)) in l.iter().enumerate() { grid.put(*a, *b, (k as u32, n as f64, 0.0)) } }
        let near = |p: Vec2, (a, b): (Vec2, Vec2)| { let d = b - a; let t = if d.length() > 0.0 { ((p - a).dot(d) / d.dot(d)).clamp(0.0, 1.0) } else { 0.0 }; (a + d * t - p).length() < 0.1 };
        let mut alone = vec![0; all.len()];
        for (k, l) in parts.iter().enumerate() {
            let (Some(a), Some(b)) = (l.first(), l.last()) else { continue };
            if (a.0 - b.1).length() < 0.1 { continue }
            for e in [a.0, b.1] {
                let mut touches = false;
                for &(o, n, _) in grid.near(e) { if o as usize != k && near(e, parts[o as usize][n as usize]) { touches = true; let (a, b) = (root(&mut group, o as usize), root(&mut group, k)); group[a] = b } }
                if !touches { alone[k] += 1 }
            }
        }
        for (k, n) in alone.into_iter().enumerate() { let g = root(&mut group, k); free[g] += n }
    }
    let mut long = vec![0.0; all.len()];
    for (k, l) in parts.iter().enumerate() { let g = root(&mut group, k); long[g] += l.iter().map(|(a, b)| (*b - *a).length()).sum::<f64>() }
    all.into_iter().enumerate().filter(|(k, _)| { let g = root(&mut group, *k); long[g] > if free[g] > 1 { loose.max(most) } else { most } }).map(|x| x.1).collect()
}
/// Freely shaped, or with very many edges: lines that are hidden would only confuse.
pub fn is_busy(s: &Solid) -> bool {
    let all: f64 = s.faces().iter().map(|f| f.area).sum();
    s.edges().iter().filter(|e| !e.smooth).count() > 400 || s.faces().iter().filter(|f| matches!(f.surface, Surface::Free)).map(|f| f.area).sum::<f64>() > 0.2 * all
}
/// A line or arc as short lines.
fn points(p: &Prim) -> Vec<(Vec2, Vec2)> {
    let round = |c: Vec2, from: Vec2, turn: f64| {
        let n = (turn / 0.1).ceil().max(1.0) as usize;
        let d = from - c;
        let at = |k: usize| { let (s, o) = (turn * k as f64 / n as f64).sin_cos(); c + vec2(d.x * o - d.y * s, d.x * s + d.y * o) };
        (0..n).map(|k| (at(k), at(k + 1))).collect()
    };
    match *p {
        Prim::Line { a, b } => vec![(a, b)],
        Prim::Circle { center, radius } => round(center, center + vec2(radius, 0.0), TAU),
        Prim::Arc { center, from, to } => { let (a, b) = (from - center, to - center); round(center, from, (b.y.atan2(b.x) - a.y.atan2(a.x)).rem_euclid(TAU)) }
    }
}

/// Lines that go straight on are one line, and arcs around the same middle that go on are one arc, in whatever order they came.
fn straight(all: Vec<Prim>) -> Vec<Prim> {
    let ends = |p: &Prim| match *p { Prim::Line { a, b } => Some([a, b]), Prim::Arc { from, to, .. } => Some([from, to]), Prim::Circle { .. } => None };
    let cell = |p: Vec2| ((p.x / (2.0 * SAME)).floor() as i64, (p.y / (2.0 * SAME)).floor() as i64);
    let mut out: Vec<Option<Prim>> = Vec::with_capacity(all.len());
    let mut at: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for mut p in all {
        // grows as long as something that is there goes on from one of its ends
        'grow: while let Some(e) = ends(&p) {
            for q in e {
                let (x, y) = cell(q);
                for c in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (x + i, y + j))) {
                    let Some(l) = at.get(&c) else { continue };
                    for k in l {
                        if let Some(o) = out[*k] && let Some(one) = joined(&p, &o) { out[*k] = None; p = one; continue 'grow }
                    }
                }
            }
            break;
        }
        if let Some(e) = ends(&p) { for q in e { at.entry(cell(q)).or_default().push(out.len()) } }
        out.push(Some(p));
    }
    out.into_iter().flatten().collect()
}
fn joined(p: &Prim, q: &Prim) -> Option<Prim> {
    let near = |a: Vec2, b: Vec2| (a - b).length() < SAME;
    match (*p, *q) {
        (Prim::Line { a, b }, Prim::Line { a: c, b: d }) => {
            let (a, m, e) = if near(b, c) { (a, b, d) } else if near(b, d) { (a, b, c) } else if near(a, c) { (b, a, d) } else if near(a, d) { (b, a, c) } else { return None };
            let w = e - a;
            ((m - a).dot(e - m) > 0.0 && (m - a).cross(w).abs() < SAME / 2.0 * w.length()).then_some(Prim::Line { a, b: e })
        }
        (Prim::Arc { center, from, to }, Prim::Arc { center: o, from: f, to: t }) => {
            if !near(center, o) || ((from - center).length() - (f - o).length()).abs() > SAME { return None }
            let turn = |c: Vec2, a: Vec2, b: Vec2| { let (a, b) = (a - c, b - c); (b.y.atan2(b.x) - a.y.atan2(a.x)).rem_euclid(TAU) };
            // they may lie on each other in part: once around is a circle, more would be a short arc again
            if (near(to, f) || near(t, from)) && turn(center, from, to) + turn(center, f, t) > TAU - 1e-6 { return Some(Prim::Circle { center, radius: (from - center).length() }) }
            match (near(to, f), near(t, from)) {
                (true, true) => Some(Prim::Circle { center, radius: (from - center).length() }),
                (true, false) => Some(Prim::Arc { center, from, to: t }),
                (false, true) => Some(Prim::Arc { center, from: f, to }),
                _ => None,
            }
        }
        _ => None,
    }
}
