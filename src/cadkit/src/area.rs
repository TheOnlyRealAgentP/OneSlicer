//! The closed areas of a drawing: everything lines and arcs enclose, also where they cross each other, with holes.
//!
//! Curves are cut where they meet. Pieces that lead nowhere are dropped, and what is left is walked around with the inside
//! to the left. Each walk is the border of an area, or the outer border of something that lies in another area.

use crate::sketch::{Shape, Sketch};
use serde::{Deserialize, Serialize};
use solidkit::make::{Path2, Region};
use solidkit::{Vec2, vec2};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// Places closer than this are one, in millimeters. The solver is a thousand times more exact.
const SAME: f64 = 1e-6;

/// An area thinner than this is none: no finger can touch it, no printer can make it, and it has no thickness for the engine.
const THIN: f64 = 0.05;

/// A piece of a curve between two places where something meets. For a line sweep is 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub curve: u32,
    pub from: Vec2,
    pub to: Vec2,
    pub center: Vec2,
    /// how far it turns, in radians, positive to the left
    pub sweep: f64,
}
impl Piece {
    pub(crate) fn back(self) -> Piece {
        Piece { from: self.to, to: self.from, sweep: -self.sweep, ..self }
    }
    fn radius(&self) -> f64 {
        (self.from - self.center).length()
    }
    /// The direction it leaves its start in.
    pub(crate) fn leaves(&self) -> Vec2 {
        if self.sweep == 0.0 { return self.to - self.from }
        let r = self.from - self.center;
        if self.sweep > 0.0 { vec2(-r.y, r.x) } else { vec2(r.y, -r.x) }
    }
    /// How much it bends to the left, 1 / mm.
    fn bend(&self) -> f64 {
        if self.sweep == 0.0 { 0.0 } else { self.sweep.signum() / self.radius() }
    }
    /// Its share of the area around the origin, twice.
    fn area(&self) -> f64 {
        let straight = self.from.x * self.to.y - self.from.y * self.to.x;
        let r = self.radius();
        if self.sweep == 0.0 { straight } else { straight + r * r * (self.sweep - self.sweep.sin()) }
    }
    /// Its points in a row, close enough together to look round.
    pub(crate) fn line(&self) -> Vec<Vec2> {
        let n = ((self.sweep.abs() / 0.07).ceil() as usize).max(1);
        (0..=n).map(|k| if k == n { self.to } else { self.at(k as f64 / n as f64) }).collect()
    }
    fn center_of(&self) -> Option<Vec2> {
        (self.sweep != 0.0).then_some(self.center)
    }
    fn long(&self) -> f64 {
        if self.sweep == 0.0 { (self.to - self.from).length() } else { self.radius() * self.sweep.abs() }
    }
    /// A box it lies in: exact for lines, for round ones the whole circle.
    fn around(&self) -> (Vec2, Vec2) {
        if self.sweep == 0.0 { return (vec2(self.from.x.min(self.to.x), self.from.y.min(self.to.y)), vec2(self.from.x.max(self.to.x), self.from.y.max(self.to.y))) }
        let r = self.radius();
        (self.center - vec2(r, r), self.center + vec2(r, r))
    }
    /// The place at this part of its length.
    pub(crate) fn at(&self, t: f64) -> Vec2 {
        if self.sweep == 0.0 { return self.from + (self.to - self.from) * t }
        let (s, c) = (self.sweep * t).sin_cos();
        let r = self.from - self.center;
        self.center + vec2(r.x * c - r.y * s, r.x * s + r.y * c)
    }
    /// How often a line to the right from p crosses it upward, less how often downward.
    fn winds(&self, p: Vec2) -> i32 {
        // in steps that turn less than a quarter each is as good as a line for this, when p is not right on it
        let n = if self.sweep == 0.0 { 1 } else { ((self.sweep.abs() / 0.05).ceil() as usize).max(2) };
        let mut w = 0;
        let mut a = self.from;
        for k in 1..=n {
            let b = if k == n { self.to } else { self.at(k as f64 / n as f64) };
            if (a.y <= p.y) != (b.y <= p.y) {
                let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
                if x > p.x { w += if b.y > a.y { 1 } else { -1 } }
            }
            a = b;
        }
        w
    }
}

/// A closed area: its border with the inside to the left, and its holes with the inside of the area to the left too.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub border: Vec<Piece>,
    pub holes: Vec<Vec<Piece>>,
    /// in square millimeters, the holes taken off
    pub size: f64,
}
impl Area {
    pub fn contains(&self, p: Vec2) -> bool {
        let w = |l: &[Piece]| l.iter().map(|q| q.winds(p)).sum::<i32>();
        w(&self.border) != 0 && self.holes.iter().all(|h| w(h) == 0)
    }
    /// The curves around it, each once: by them it is known again when sizes have changed.
    pub fn curves(&self) -> Vec<u32> {
        let mut all: Vec<u32> = self.border.iter().chain(self.holes.iter().flatten()).map(|p| p.curve).collect();
        all.sort_unstable();
        all.dedup();
        all
    }
    /// A place inside, away from the border.
    pub fn inside(&self) -> Vec2 {
        let (mut low, mut high) = (vec2(f64::MAX, f64::MAX), vec2(f64::MIN, f64::MIN));
        for p in &self.border { for k in 0..=8 { let q = p.at(f64::from(k) / 8.0); low = vec2(low.x.min(q.x), low.y.min(q.y)); high = vec2(high.x.max(q.x), high.y.max(q.y)) } }
        let mut best = (0.0, self.border[0].at(0.5));
        for n in [4, 9, 23, 61] {
            for i in 1..n { for j in 1..n {
                let p = vec2(low.x + (high.x - low.x) * f64::from(i) / f64::from(n), low.y + (high.y - low.y) * f64::from(j) / f64::from(n));
                if self.contains(p) {
                    let d = self.border.iter().chain(self.holes.iter().flatten()).flat_map(|q| (0..=8).map(move |k| (q.at(f64::from(k) / 8.0) - p).length())).fold(f64::MAX, f64::min);
                    if d > best.0 { best = (d, p) }
                }
            } }
            if best.0 > 0.0 { break }
        }
        best.1
    }
    /// As an outline for the geometry engine. Each curve names the side it makes.
    pub fn region(&self) -> Region {
        outline(std::iter::once(&self.border[..]).chain(self.holes.iter().map(|h| &h[..])))
    }
    /// Places along its border, dense enough to see on which side of a line it lies.
    pub fn places(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.border.iter().flat_map(|q| (0..=if q.sweep == 0.0 { 1 } else { 64 }).map(move |k| q.at(f64::from(k) / if q.sweep == 0.0 { 1.0 } else { 64.0 })))
    }
    /// Its border and its holes as closed lines.
    pub fn lines(&self) -> Vec<Vec<Vec2>> {
        std::iter::once(&self.border).chain(&self.holes).map(|l| l.iter().flat_map(Piece::line).collect()).collect()
    }
    /// How a design remembers it.
    pub fn name(&self) -> AreaRef {
        let p = self.inside();
        AreaRef { curves: self.curves(), near: [p.x, p.y] }
    }
}

fn outline<'a>(loops: impl Iterator<Item = &'a [Piece]>) -> Region {
    Region::new(loops.map(|l| {
        l.iter().fold(Path2::new(l[0].from), |p, q| {
            let id = 10 + q.curve;
            if q.sweep == 0.0 { return p.line(q.to).id(id) }
            // more than half a circle in two parts: the engine wants less than a full turn
            let n = if q.sweep.abs() > PI { 2 } else { 1 };
            (1..=n).fold(p, |p, k| p.arc(if k == n { q.to } else { q.at(0.5) }, (q.sweep / f64::from(n) / 4.0).tan()).id(id))
        })
    }).collect())
}

/// An area as a step remembers it: the curves around it, and a place in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AreaRef {
    pub curves: Vec<u32>,
    pub near: [f64; 2],
}
impl AreaRef {
    /// The area with the most curves in common; of several the one the place is in, or that is nearest to it.
    pub fn find(&self, all: &[Area]) -> Option<usize> {
        find_all(std::slice::from_ref(self), all)[0]
    }
}

/// The areas with these names, see [`AreaRef::find`].
pub fn find_all(names: &[AreaRef], all: &[Area]) -> Vec<Option<usize>> {
    let curves: Vec<Vec<u32>> = all.iter().map(Area::curves).collect();
    let mut by: HashMap<u32, Vec<usize>> = HashMap::new();
    for (k, c) in curves.iter().enumerate() { for c in c { by.entry(*c).or_default().push(k) } }
    names.iter().map(|n| {
        let mut maybe: Vec<usize> = n.curves.iter().filter_map(|c| by.get(c)).flatten().copied().collect();
        maybe.sort_unstable();
        maybe.dedup();
        let near = vec2(n.near[0], n.near[1]);
        // most of its curves around it, then the remembered place in it, then close to that place
        let share = |k: usize| { let both = curves[k].iter().filter(|c| n.curves.contains(c)).count(); both as f64 / (curves[k].len() + n.curves.len() - both).max(1) as f64 };
        let most = maybe.iter().map(|k| share(*k)).fold(0.0, f64::max);
        maybe.retain(|k| share(*k) == most);
        if maybe.len() < 2 { return maybe.pop() }
        maybe.into_iter().map(|k| (k, all[k].contains(near), -(all[k].inside() - near).length())).max_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2))).map(|x| x.0)
    }).collect()
}
/// What a beginner means by "this drawing": everything that is enclosed, without the holes, but with what stands in a hole.
pub fn filled(all: &[Area]) -> Vec<usize> {
    // each area once: a place in it, its size with its holes filled up, and the box around it
    let about: Vec<(Vec2, f64, (Vec2, Vec2))> = all.iter().map(|a| (a.inside(), a.size + a.holes.iter().flatten().map(Piece::area).sum::<f64>() / -2.0, boxed(&a.border))).collect();
    let within = |k: usize, j: usize| {
        let (p, (_, full, (l, h))) = (about[k].0, about[j]);
        full > all[k].size && l.x <= p.x && p.x <= h.x && l.y <= p.y && p.y <= h.y && all[j].border.iter().map(|q| q.winds(p)).sum::<i32>() != 0
    };
    (0..all.len()).filter(|k| (0..all.len()).filter(|j| j != k && within(*k, *j)).count() % 2 == 0).collect()
}

/// Several areas as one outline: lines between two of them are gone.
pub fn together(areas: &[&Area]) -> Region {
    let mut left: Vec<Piece> = areas.iter().flat_map(|a| a.border.iter().chain(a.holes.iter().flatten())).copied().collect();
    let same = |a: &Piece, b: &Piece| a.curve == b.curve && a.from == b.to && a.to == b.from && (a.sweep + b.sweep).abs() < 1e-9;
    let mut k = 0;
    while k < left.len() {
        match (k + 1..left.len()).find(|j| same(&left[k], &left[*j])) { Some(j) => { left.swap_remove(j); left.swap_remove(k); } None => k += 1 }
    }
    let mut loops: Vec<Vec<Piece>> = Vec::new();
    while let Some(first) = left.pop() {
        let mut l = vec![first];
        while l[l.len() - 1].to != l[0].from {
            let end = l[l.len() - 1].to;
            let Some(k) = left.iter().position(|q| q.from == end) else { break };
            l.push(left.swap_remove(k));
        }
        // a line that was cut where it met one that is gone is one line again
        let goes_on = |a: &Piece, b: &Piece| a.curve == b.curve && a.center_of() == b.center_of() && a.sweep.signum() == b.sweep.signum() && (a.sweep == 0.0) == (b.sweep == 0.0);
        let mut whole: Vec<Piece> = Vec::new();
        for q in l { match whole.last_mut() { Some(p) if goes_on(p, &q) => { p.to = q.to; p.sweep += q.sweep } _ => whole.push(q) } }
        if whole.len() > 2 && goes_on(&whole[whole.len() - 1], &whole[0]) { let q = whole.remove(0); let p = whole.last_mut().unwrap(); p.to = q.to; p.sweep += q.sweep }
        loops.push(whole);
    }
    outline(loops.iter().map(|l| &l[..]))
}

pub(crate) fn whole(s: &Sketch, curve: u32, shape: Shape) -> Option<Piece> {
    Some(match shape {
        Shape::Line { a, b } => { let (a, b) = (s.at(a)?, s.at(b)?); Piece { curve, from: a, to: b, center: a, sweep: 0.0 } }
        Shape::Circle { center, radius } => { let c = s.at(center)?; let p = c + vec2(radius, 0.0); Piece { curve, from: p, to: p, center: c, sweep: TAU } }
        Shape::Arc { center, from, to } => {
            let (c, f, t) = (s.at(center)?, s.at(from)?, s.at(to)?);
            let turn = ((t - c).y.atan2((t - c).x) - (f - c).y.atan2((f - c).x)).rem_euclid(TAU);
            Piece { curve, from: f, to: t, center: c, sweep: if turn < 1e-12 { TAU } else { turn } }
        }
    })
}

/// Where a place is on a piece: the part of its length, when it is on it.
pub(crate) fn part(q: &Piece, p: Vec2) -> Option<f64> {
    if q.sweep == 0.0 {
        let d = q.to - q.from;
        let l = d.length();
        let t = (p - q.from).dot(d) / (l * l);
        return ((q.from + d * t - p).length() < 2.0 * SAME && t > -SAME / l && t < 1.0 + SAME / l).then_some(t.clamp(0.0, 1.0));
    }
    let (r, f) = (p - q.center, q.from - q.center);
    if (r.length() - q.radius()).abs() > 2.0 * SAME { return None }
    let near = SAME / q.radius();
    let turn = if q.sweep > 0.0 { r.y.atan2(r.x) - f.y.atan2(f.x) } else { f.y.atan2(f.x) - r.y.atan2(r.x) }.rem_euclid(TAU);
    let all = q.sweep.abs();
    if turn > TAU - near { return Some(0.0) }
    (turn <= all + near).then_some((turn / all).min(1.0))
}

/// Where two curves meet.
pub(crate) fn meet(a: &Piece, b: &Piece) -> Vec<Vec2> {
    // ends that lie on the other one, also where they only touch
    let mut all: Vec<Vec2> = Vec::new();
    for (p, q) in [(a.from, b), (a.to, b), (b.from, a), (b.to, a)] { if part(q, p).is_some() { all.push(p) } }
    let mut cross: Vec<Vec2> = Vec::new();
    match (a.sweep == 0.0, b.sweep == 0.0) {
        (true, true) => {
            let (d, e, w) = (a.to - a.from, b.to - b.from, b.from - a.from);
            let k = d.x * e.y - d.y * e.x;
            if k.abs() > 1e-12 * d.length() * e.length() { cross.push(a.from + d * ((w.x * e.y - w.y * e.x) / k)) }
        }
        (true, false) | (false, true) => {
            let (l, c) = if a.sweep == 0.0 { (a, b) } else { (b, a) };
            let d = (l.to - l.from) * (1.0 / (l.to - l.from).length());
            let foot = l.from + d * (c.center - l.from).dot(d);
            let h = c.radius() * c.radius() - (foot - c.center).dot(foot - c.center);
            // touching: the foot itself, not two places a hair apart
            if h.abs() < 4.0 * SAME * c.radius() { cross.push(foot) } else if h > 0.0 { cross.extend([foot + d * h.sqrt(), foot - d * h.sqrt()]) }
        }
        (false, false) => {
            let (w, r, q) = (b.center - a.center, a.radius(), b.radius());
            let l = w.length();
            if l > SAME {
                let x = (l * l + r * r - q * q) / (2.0 * l);
                let h = r * r - x * x;
                let d = w * (1.0 / l);
                let foot = a.center + d * x;
                if h.abs() < 4.0 * SAME * r.min(q) { cross.push(foot) } else if h > 0.0 { let n = vec2(-d.y, d.x) * h.sqrt(); cross.extend([foot + n, foot - n]) }
            }
        }
    }
    for p in cross { if part(a, p).is_some() && part(b, p).is_some() && all.iter().all(|q| (*q - p).length() > 4.0 * SAME) { all.push(p) } }
    all
}

fn boxed(border: &[Piece]) -> (Vec2, Vec2) {
    border.iter().map(Piece::around).reduce(|a, b| (vec2(a.0.x.min(b.0.x), a.0.y.min(b.0.y)), vec2(a.1.x.max(b.1.x), a.1.y.max(b.1.y)))).unwrap_or_default()
}

/// Places with numbers; what lies within a hair of one that is there gets its number.
#[derive(Default)]
struct Places {
    all: Vec<Vec2>,
    grid: HashMap<(i64, i64), Vec<usize>>,
}
impl Places {
    fn number(&mut self, p: Vec2) -> usize {
        let cell = |v: f64| (v / (8.0 * SAME)).floor() as i64;
        let (x, y) = (cell(p.x), cell(p.y));
        let near = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (x + i, y + j))).filter_map(|c| self.grid.get(&c)).flatten().copied().filter(|k| (self.all[*k] - p).length() < 8.0 * SAME).min();
        near.unwrap_or_else(|| { self.all.push(p); self.grid.entry((x, y)).or_default().push(self.all.len() - 1); self.all.len() - 1 })
    }
}

/// All closed areas, larger ones first. Help lines don't count.
pub fn areas(s: &Sketch) -> Vec<Area> {
    let curves: Vec<Piece> = s.curves.iter().filter(|c| !c.help).filter_map(|c| whole(s, c.id, c.shape)).filter(|p| if p.sweep == 0.0 { (p.to - p.from).length() > SAME } else { p.radius() > SAME }).collect();
    // who could meet whom: only those with boxes that touch, looked for from left to right
    let boxes: Vec<(Vec2, Vec2)> = curves.iter().map(|c| { let (l, h) = c.around(); let m = vec2(32.0 * SAME, 32.0 * SAME); (l - m, h + m) }).collect();
    let mut order: Vec<usize> = (0..curves.len()).collect();
    order.sort_by(|a, b| boxes[*a].0.x.total_cmp(&boxes[*b].0.x));
    let mut near: Vec<Vec<usize>> = vec![Vec::new(); curves.len()];
    let mut open: Vec<usize> = Vec::new();
    for i in order {
        let (l, h) = boxes[i];
        open.retain(|j| boxes[*j].1.x >= l.x);
        for j in &open { if boxes[*j].0.y <= h.y && boxes[*j].1.y >= l.y { near[i].push(*j); near[*j].push(i) } }
        open.push(i);
    }
    // cut at every place where something meets
    let mut places = Places::default();
    let mut pieces: Vec<(Piece, usize, usize)> = Vec::new();
    let mut between: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (i, a) in curves.iter().enumerate() {
        let mut cuts = vec![0.0, 1.0];
        near[i].sort_unstable();
        for j in &near[i] { cuts.extend(meet(a, &curves[*j]).into_iter().filter_map(|p| part(a, p))) }
        // a full circle needs places of its own
        if a.sweep.abs() >= TAU - 1e-12 { cuts.push(0.5) }
        let long = a.long();
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() * long < 4.0 * SAME);
        if let Some(l) = cuts.last_mut() { if (1.0 - *l) * long < 4.0 * SAME { *l = 1.0 } }
        for w in cuts.windows(2) {
            let end = |t: f64| if t == 0.0 { a.from } else if t == 1.0 { a.to } else { a.at(t) };
            let (f, t) = (places.number(end(w[0])), places.number(end(w[1])));
            let piece = Piece { from: places.all[f], to: places.all[t], sweep: a.sweep * (w[1] - w[0]), ..*a };
            // the same way twice, drawn on top of each other, counts once
            let same = between.entry((f.min(t), f.max(t))).or_default();
            let twice = same.iter().any(|k| (pieces[*k].0.at(0.5) - piece.at(0.5)).length() < 16.0 * SAME);
            if (f != t || piece.sweep != 0.0) && !twice { same.push(pieces.len()); pieces.push((piece, f, t)) }
        }
    }
    let places = places.all;
    // what leads nowhere
    loop {
        let mut ends = vec![0; places.len()];
        for (_, f, t) in &pieces { ends[*f] += 1; ends[*t] += 1 }
        let before = pieces.len();
        pieces.retain(|(_, f, t)| f == t || ends[*f] > 1 && ends[*t] > 1);
        if pieces.len() == before { break }
    }
    // both ways of each piece; at every place they are sorted by the direction they leave in
    let ways: Vec<(Piece, usize, usize)> = pieces.iter().flat_map(|(p, f, t)| [(*p, *f, *t), (p.back(), *t, *f)]).collect();
    let turn = |k: usize| { let d = ways[k].0.leaves(); d.y.atan2(d.x) };
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); places.len()];
    for (k, w) in ways.iter().enumerate() { out[w.1].push(k) }
    for o in &mut out {
        // two that leave side by side: the one that bends more to the left comes later
        o.sort_by(|a, b| { let d = turn(*a) - turn(*b); if d.abs() < 1e-7 || d.abs() > TAU - 1e-7 { ways[*a].0.bend().total_cmp(&ways[*b].0.bend()) } else { d.total_cmp(&0.0) } });
    }
    // walk around with the inside to the left: at each place the next way to the right of the one that led there
    let mut used = vec![false; ways.len()];
    let (mut borders, mut holes): (Vec<(Vec<Piece>, f64)>, Vec<Vec<Piece>>) = (Vec::new(), Vec::new());
    for start in 0..ways.len() {
        if used[start] { continue }
        let (mut k, mut walk) = (start, Vec::new());
        while !used[k] {
            used[k] = true;
            walk.push(ways[k].0);
            let o = &out[ways[k].2];
            let at = o.iter().position(|x| *x == k ^ 1).unwrap_or(0);
            k = o[(at + o.len() - 1) % o.len()];
        }
        let size = walk.iter().map(Piece::area).sum::<f64>() / 2.0;
        if size > SAME { borders.push((walk, size)) } else if size < -SAME { holes.push(walk) }
    }
    borders.sort_by(|a, b| b.1.total_cmp(&a.1));
    let boxes: Vec<(Vec2, Vec2)> = borders.iter().map(|(b, _)| boxed(b)).collect();
    let mut all: Vec<Area> = borders.into_iter().map(|(border, size)| Area { border, holes: Vec::new(), size }).collect();
    // the outer border of something belongs to the smallest area around it
    for h in holes {
        let (p, size) = (h[0].at(0.5), h.iter().map(Piece::area).sum::<f64>() / 2.0);
        let mine: Vec<u32> = h.iter().map(|q| q.curve).collect();
        let around = |a: &Area| a.size > -size * (1.0 + 1e-9) && !(a.border.len() == h.len() && a.border.iter().all(|q| mine.contains(&q.curve)) && (a.size + size).abs() < 1e-6 * a.size) && a.border.iter().map(|q| q.winds(p)).sum::<i32>() != 0;
        let there = |k: usize| { let (l, h) = boxes[k]; l.x <= p.x && p.x <= h.x && l.y <= p.y && p.y <= h.y };
        if let Some(k) = (0..all.len()).rev().find(|k| there(*k) && around(&all[*k])) { all[k].holes.push(h); }
    }
    for a in &mut all { a.size += a.holes.iter().flatten().map(Piece::area).sum::<f64>() / 2.0 }
    all.retain(|a| 2.0 * a.size > THIN * a.border.iter().chain(a.holes.iter().flatten()).map(Piece::long).sum::<f64>());
    all
}
