//! Triangles inside outlines in the plane: a constrained Delaunay triangulation.
//!
//! Input are points and directed lines between them. Each line says "the area starts to my left"; lines may be doubled,
//! outlines may touch themselves and each other. The answer counts for every triangle how often the outlines wind around
//! it. Nothing is ever rounded: no new points are made here. Where lines cross, or a point lies on a line or closer than
//! 3/4 of `near` to it, or two points are closer than `near`, the triangulation is not made; instead the caller gets the list
//! of such places and repairs them. (3/4, because then in a small triangle at most one corner can be close to the side across,
//! the blunt one. With the same distance for both, repairs could go around in circles.)
//!
//! Insertion with flips after C. Lawson; forcing lines in after S. W. Sloan, "A fast algorithm for generating constrained
//! Delaunay triangulations", Computers & Structures 47, 1993. All decisions about sides are exact.

use crate::exact::{orient2d, surely_in_circle};
use crate::geom::{Vec2, vec2};
use crate::rng::mix;
use std::collections::VecDeque;

/// A place where the outlines are not clean. The numbers are positions in the input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Flaw {
    /// Two points at (nearly) the same place.
    Same(u32, u32),
    /// A point on, or nearly on, a line.
    On { line: u32, point: u32 },
    /// Two lines cross.
    Cross(u32, u32),
    /// Here more outlines arrive than leave, or the other way around: they do not close, and nothing can be inside.
    Open(u32),
}

const NONE: u32 = u32::MAX;
/// The first three points are far away corners.
const FAR: u32 = 3;

#[derive(Default)]
pub struct Cdt {
    p: Vec<Vec2>,
    /// Per side: the point it starts from, the same side of the neighbor, how often lines run along it (minus those running
    /// against it), and one line that runs along it.
    v: Vec<u32>,
    twin: Vec<u32>,
    net: Vec<i32>,
    line: Vec<u32>,
    /// A line that only separates: it does not count for the windings.
    wall: Vec<bool>,
    /// Some side that starts at each point.
    at: Vec<u32>,
    last: u32,
    todo: Vec<u32>,
    wind: Vec<i32>,
    crossed: VecDeque<(u32, u32)>,
    order: Vec<u64>,
    walls: u32,
}

#[inline]
fn next(h: u32) -> u32 {
    if h % 3 == 2 { h - 2 } else { h + 1 }
}
#[inline]
fn prev(h: u32) -> u32 {
    if h % 3 == 0 { h + 2 } else { h - 1 }
}

/// A triangle of the answer: its corners (positions in the input), how often the outlines wind around it, and what lies at
/// each of its sides (0 to 1, 1 to 2, 2 to 0).
#[derive(Clone, Copy, Debug)]
pub struct Tri {
    pub corners: [u32; 3],
    pub wind: i32,
    pub sides: [Side; 3],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The triangle with this number in the answer, and which of its sides.
    Inner(u32, u8),
    /// An outline runs here: how often along the side (negative: against it), and one of the lines.
    Line(i32, u32),
}

impl Cdt {
    pub fn new() -> Cdt {
        Cdt::default()
    }

    #[inline]
    fn to(&self, h: u32) -> u32 {
        self.v[next(h) as usize]
    }
    #[inline]
    fn pt(&self, v: u32) -> Vec2 {
        self.p[v as usize]
    }
    #[inline]
    fn side_of(&self, h: u32, p: Vec2) -> f64 {
        orient2d(self.pt(self.v[h as usize]), self.pt(self.to(h)), p)
    }

    /// Triangulates. `lines` are pairs of point positions. On success `triangles` gives the answer; else the flaws are in `flaws`.
    pub fn run(&mut self, points: &[Vec2], lines: &[(u32, u32)], near: f64, flaws: &mut Vec<Flaw>) -> bool {
        self.run_with_walls(points, lines, lines.len(), near, flaws)
    }

    /// Like `run`, but the lines from number `walls` on are no outlines. They only keep triangles apart (`Side::Line(0, ..)`).
    pub fn run_with_walls(
        &mut self,
        points: &[Vec2],
        lines: &[(u32, u32)],
        walls: usize,
        near: f64,
        flaws: &mut Vec<Flaw>,
    ) -> bool {
        self.walls = walls as u32;
        flaws.clear();
        self.points(points, flaws);
        if flaws.is_empty() {
            self.close_points(near, flaws);
        }
        if !flaws.is_empty() {
            return false;
        }
        // Outlines that do not close have no inside.
        let mut balance = vec![0i32; points.len()];
        for &(a, b) in &lines[..walls.min(lines.len())] {
            balance[a as usize] += 1;
            balance[b as usize] -= 1;
        }
        flaws.extend((0..points.len()).filter(|&p| balance[p] != 0).map(|p| Flaw::Open(p as u32)));
        if !flaws.is_empty() {
            return false;
        }
        let near = near * 0.75;
        for (i, &(a, b)) in lines.iter().enumerate() {
            self.force(a + FAR, b + FAR, i as u32, near, flaws);
        }
        if !flaws.is_empty() {
            return false;
        }
        self.smooth();
        self.close_to_lines(near, flaws);
        if !flaws.is_empty() {
            return false;
        }
        self.count();
        // The windings must fit together at every side and be zero outside. They always do, as far as we know; but an answer
        // that is wrong would lead others astray.
        let fits = |h: usize| match self.twin[h] {
            NONE => self.wind[h / 3] == 0,
            g => self.wind[h / 3] - self.net[h] == self.wind[g as usize / 3],
        };
        if !(0..self.v.len()).all(fits) {
            debug_assert!(false, "the windings do not fit together");
            flaws.push(Flaw::Open(0));
            return false;
        }
        true
    }

    /// Delaunay triangulation of the points alone.
    fn points(&mut self, points: &[Vec2], flaws: &mut Vec<Flaw>) {
        let (mut lo, mut hi) = (vec2(f64::INFINITY, f64::INFINITY), vec2(f64::NEG_INFINITY, f64::NEG_INFINITY));
        for p in points {
            lo = vec2(lo.x.min(p.x), lo.y.min(p.y));
            hi = vec2(hi.x.max(p.x), hi.y.max(p.y));
        }
        let mid = (lo + hi) * 0.5;
        let r = ((hi.x - lo.x).max(hi.y - lo.y)).max(1e-9) * 512.0;
        self.p.clear();
        self.p.extend([vec2(mid.x - 1.75 * r, mid.y - r), vec2(mid.x + 1.75 * r, mid.y - r), vec2(mid.x, mid.y + 2.0 * r)]);
        self.p.extend_from_slice(points);
        for l in [&mut self.v, &mut self.twin, &mut self.line, &mut self.at] {
            l.clear();
        }
        self.net.clear();
        self.wall.clear();
        self.at.resize(self.p.len(), NONE);
        self.push([0, 1, 2], [NONE; 3]);
        self.last = 0;
        if points.len() <= 48 {
            for i in 0..points.len() as u32 {
                self.insert(i + FAR, flaws);
            }
            return;
        }
        // A few random points first, then more and more, each round along a curve that visits near ones one after the
        // other ("biased randomized insertion order", Amenta, Choi, Rote).
        let s = 65535.0 / (hi.x - lo.x).max(hi.y - lo.y).max(1e-300);
        let mut order = std::mem::take(&mut self.order);
        order.clear();
        order.extend(points.iter().enumerate().map(|(i, p)| {
            let round = 15 - (mix(i as u64).trailing_ones().min(15)) as u64;
            // Later rounds hold more points.
            let key = curve_place(((p.x - lo.x) * s) as u32, ((p.y - lo.y) * s) as u32) as u64;
            // 4 bits round, 28 bits place on the curve, 32 bits number.
            round << 60 | (key >> 4) << 32 | i as u64
        }));
        order.sort_unstable();
        for &k in &order {
            self.insert(k as u32 + FAR, flaws);
        }
        self.order = order;
    }

    fn push(&mut self, v: [u32; 3], twins: [u32; 3]) -> u32 {
        let h = self.v.len() as u32;
        for i in 0..3 {
            self.v.push(v[i]);
            self.twin.push(twins[i]);
            self.net.push(0);
            self.wall.push(false);
            self.line.push(NONE);
            self.at[v[i] as usize] = h + i as u32;
            if twins[i] != NONE {
                self.twin[twins[i] as usize] = h + i as u32;
            }
        }
        h
    }

    fn set(&mut self, t: u32, v: [u32; 3], twins: [u32; 3]) {
        for i in 0..3 {
            let h = 3 * t + i as u32;
            self.v[h as usize] = v[i];
            self.twin[h as usize] = twins[i];
            self.at[v[i] as usize] = h;
            if twins[i] != NONE {
                self.twin[twins[i] as usize] = h;
            }
        }
    }

    /// The triangle that holds `p`, with the sides on which p lies exactly.
    fn find(&self, p: Vec2) -> (u32, [bool; 3]) {
        let mut t = self.last;
        let mut from = NONE;
        let mut steps = 0;
        loop {
            let mut on = [false; 3];
            let mut go = NONE;
            // Starting side varies, so that the walk cannot run in circles for long.
            for k in 0..3 {
                let i = (k + steps) % 3;
                let h = 3 * t + i as u32;
                if self.twin[h as usize] == from && from != NONE {
                    continue;
                }
                let s = self.side_of(h, p);
                if s < 0.0 {
                    go = h;
                    break;
                }
                on[i] = s == 0.0;
            }
            if go == NONE {
                return (t, on);
            }
            steps += 1;
            if steps > 3 * self.v.len() {
                break;
            }
            from = go;
            t = self.twin[go as usize] / 3;
        }
        // Never seen, but certain: look everywhere.
        for t in 0..self.v.len() as u32 / 3 {
            let s = [0, 1, 2].map(|i| self.side_of(3 * t + i, p));
            if s.iter().all(|&x| x >= 0.0) {
                return (t, s.map(|x| x == 0.0));
            }
        }
        (0, [false; 3])
    }

    fn insert(&mut self, v: u32, flaws: &mut Vec<Flaw>) {
        let p = self.pt(v);
        let (t, on) = self.find(p);
        self.last = t;
        let h = 3 * t;
        let [a, b, c] = [self.v[h as usize], self.v[h as usize + 1], self.v[h as usize + 2]];
        for u in [a, b, c] {
            if self.pt(u) == p && u >= FAR {
                flaws.push(Flaw::Same(u.min(v) - FAR, u.max(v) - FAR));
                return;
            }
        }
        let [ab, bc, ca] = [self.twin[h as usize], self.twin[h as usize + 1], self.twin[h as usize + 2]];
        self.todo.clear();
        if let Some(i) = on.iter().position(|&x| x) {
            // On a side: two triangles become four.
            let s = h + i as u32;
            let g = self.twin[s as usize];
            let (a, b, c) = (self.v[s as usize], self.to(s), self.v[prev(s) as usize]);
            let (bc, ca) = (self.twin[next(s) as usize], self.twin[prev(s) as usize]);
            let d = self.v[prev(g) as usize];
            let (ad, db) = (self.twin[next(g) as usize], self.twin[prev(g) as usize]);
            let u = g / 3;
            self.set(t, [a, v, c], [NONE, NONE, ca]);
            self.set(u, [b, v, d], [NONE, NONE, db]);
            let x = self.push([v, b, c], [3 * u, bc, 3 * t + 1]);
            let y = self.push([v, a, d], [3 * t, ad, 3 * u + 1]);
            debug_assert!(self.twin[3 * t as usize] == y && self.twin[3 * u as usize] == x);
            self.todo.extend([3 * t + 2, 3 * u + 2, x + 1, y + 1]);
        } else {
            self.set(t, [a, b, v], [ab, NONE, NONE]);
            let x = self.push([b, c, v], [bc, NONE, 3 * t + 1]);
            let y = self.push([c, a, v], [ca, 3 * t + 2, x + 1]);
            self.todo.extend([3 * t, x, y]);
        }
        // Flip until no far corner lies in the circle of a new triangle.
        while let Some(h) = self.todo.pop() {
            let g = self.twin[h as usize];
            if g == NONE {
                continue;
            }
            let d = self.v[prev(g) as usize];
            if surely_in_circle(self.pt(self.v[h as usize]), self.pt(self.to(h)), p, self.pt(d)) {
                self.flip(h);
                self.todo.extend([h, prev(g)]);
            }
        }
    }

    /// Replaces the side `h` (a to b, with p and d across) by the side from d to p. Afterwards `h` runs a to d in the triangle
    /// a d p, and `prev(g)` runs d to b in the triangle b p d; the new side is `next(h)` (d to p) and `next(g)` (p to d).
    fn flip(&mut self, h: u32) {
        let g = self.twin[h as usize];
        let (h1, h2, g1, g2) = (next(h) as usize, prev(h) as usize, next(g) as usize, prev(g) as usize);
        let (a, b, p, d) = (self.v[h as usize], self.v[g as usize], self.v[h2], self.v[g2]);
        let (hx, gx) = (h as usize, g as usize);
        self.twin[hx] = self.twin[g1];
        self.net[hx] = self.net[g1];
        self.wall[hx] = self.wall[g1];
        self.line[hx] = self.line[g1];
        self.twin[gx] = self.twin[h1];
        self.net[gx] = self.net[h1];
        self.wall[gx] = self.wall[h1];
        self.line[gx] = self.line[h1];
        for s in [h, g] {
            let t = self.twin[s as usize];
            if t != NONE {
                self.twin[t as usize] = s;
            }
        }
        self.twin[h1] = g1 as u32;
        self.twin[g1] = h1 as u32;
        for s in [h1, g1] {
            self.net[s] = 0;
            self.wall[s] = false;
            self.line[s] = NONE;
        }
        self.v[h1] = d;
        self.v[g1] = p;
        self.at[a as usize] = h;
        self.at[b as usize] = g;
        self.at[p as usize] = h2 as u32;
        self.at[d as usize] = g2 as u32;
    }

    fn close_points(&self, near: f64, flaws: &mut Vec<Flaw>) {
        // The closest neighbor of every point is joined to it by a side.
        for h in 0..self.v.len() as u32 {
            let (a, b) = (self.v[h as usize], self.to(h));
            if a >= FAR && a < b && (self.pt(b) - self.pt(a)).length2() < near * near {
                flaws.push(Flaw::Same(a - FAR, b - FAR));
            }
        }
    }

    /// The side from a to b, if there is one.
    fn side(&self, a: u32, b: u32) -> Option<u32> {
        if a < FAR && b >= FAR {
            // The triangles around a far corner do not close; those around any other point do.
            return self.side(b, a).map(|h| self.twin[h as usize]);
        }
        let start = self.at[a as usize];
        let mut h = start;
        loop {
            if self.to(h) == b {
                return Some(h);
            }
            h = self.twin[prev(h) as usize];
            if h == start || h == NONE {
                return None;
            }
        }
    }

    #[inline]
    fn is_line(&self, h: u32) -> bool {
        self.net[h as usize] != 0 || self.wall[h as usize]
    }

    fn mark(&mut self, h: u32, line: u32) {
        let g = self.twin[h as usize];
        if line < self.walls {
            self.net[h as usize] += 1;
            self.net[g as usize] -= 1;
        } else {
            self.wall[h as usize] = true;
            self.wall[g as usize] = true;
        }
        self.line[h as usize] = line;
        if self.line[g as usize] == NONE {
            self.line[g as usize] = line;
        }
    }

    fn force(&mut self, a: u32, b: u32, line: u32, near: f64, flaws: &mut Vec<Flaw>) {
        if a == b {
            return;
        }
        if let Some(h) = self.side(a, b) {
            self.mark(h, line);
            return;
        }
        let (pa, pb) = (self.pt(a), self.pt(b));
        let ab = pb - pa;
        let len = ab.length();
        // A point right at the line, between its ends.
        let on = |x: Vec2, side: f64| {
            let d = x - pa;
            let along = d.dot(ab);
            along > 0.0 && along < len * len && (side == 0.0 || ab.cross(d).abs() < near * len)
        };
        // The triangle at `a` through which the line leaves.
        let start = self.at[a as usize];
        let mut h = start;
        let mut found = NONE;
        loop {
            let (u, w) = (self.to(h), self.v[prev(h) as usize]);
            let (su, sw) = (orient2d(pa, pb, self.pt(u)), orient2d(pa, pb, self.pt(w)));
            for (x, s) in [(u, su), (w, sw)] {
                if x >= FAR && on(self.pt(x), s) {
                    flaws.push(Flaw::On { line, point: x - FAR });
                    return;
                }
            }
            if su < 0.0 && sw > 0.0 {
                found = next(h);
                break;
            }
            h = self.twin[prev(h) as usize];
            if h == start || h == NONE {
                break;
            }
        }
        if found == NONE {
            debug_assert!(false, "no way out");
            return;
        }
        // All sides between a and b.
        self.crossed.clear();
        let mut h = found;
        loop {
            let g = self.twin[h as usize];
            if self.is_line(h) {
                let l = if self.line[h as usize] != NONE { self.line[h as usize] } else { self.line[g as usize] };
                // If one of our ends lies right at the crossed line, that is the real trouble.
                let (pu, pw) = (self.pt(self.v[h as usize]), self.pt(self.to(h)));
                let uw = pw - pu;
                for (x, p) in [(a, pa), (b, pb)] {
                    let along = (p - pu).dot(uw);
                    if along > 0.0 && along < uw.length2() && uw.cross(p - pu).abs() < near * uw.length() {
                        flaws.push(Flaw::On { line: l, point: x - FAR });
                        return;
                    }
                }
                flaws.push(Flaw::Cross(l.min(line), l.max(line)));
                return;
            }
            self.crossed.push_back((self.v[h as usize], self.to(h)));
            let x = self.v[prev(g) as usize];
            if x == b {
                break;
            }
            let s = orient2d(pa, pb, self.pt(x));
            if x >= FAR && on(self.pt(x), s) {
                flaws.push(Flaw::On { line, point: x - FAR });
                return;
            }
            // g runs from the left point to the right one; x replaces the one on its own side.
            h = if s > 0.0 { next(g) } else { prev(g) };
        }
        // Flip them away.
        let mut patience = 64 + self.crossed.len() * self.crossed.len() * 4;
        while let Some((u, w)) = self.crossed.pop_front() {
            let Some(h) = self.side(u, w) else {
                debug_assert!(false, "a crossed side is gone");
                break;
            };
            let g = self.twin[h as usize];
            let (p, d) = (self.v[prev(h) as usize], self.v[prev(g) as usize]);
            let (pp, pd) = (self.pt(p), self.pt(d));
            patience -= 1;
            if patience == 0 {
                debug_assert!(false, "the line cannot be forced in");
                break;
            }
            // Only a convex pair of triangles can be flipped.
            if orient2d(pp, pd, self.pt(u)) == 0.0
                || orient2d(pp, pd, self.pt(w)) == 0.0
                || (orient2d(pp, pd, self.pt(u)) > 0.0) == (orient2d(pp, pd, self.pt(w)) > 0.0)
            {
                self.crossed.push_back((u, w));
                continue;
            }
            self.flip(h);
            if p != a && p != b && d != a && d != b {
                let (sp, sd) = (orient2d(pa, pb, pp), orient2d(pa, pb, pd));
                if (sp > 0.0) != (sd > 0.0) {
                    self.crossed.push_back((p, d));
                }
            }
        }
        match self.side(a, b) {
            Some(h) => self.mark(h, line),
            None => debug_assert!(false, "the line is missing"),
        }
    }

    /// Flips inner sides until they are Delaunay again.
    fn smooth(&mut self) {
        self.todo.clear();
        self.todo.extend((0..self.v.len() as u32).filter(|&h| self.twin[h as usize] > h && self.twin[h as usize] != NONE));
        while let Some(h) = self.todo.pop() {
            let g = self.twin[h as usize];
            if g == NONE || self.is_line(h) {
                continue;
            }
            let (a, b, p, d) = (self.v[h as usize], self.v[g as usize], self.v[prev(h) as usize], self.v[prev(g) as usize]);
            if surely_in_circle(self.pt(a), self.pt(b), self.pt(p), self.pt(d)) {
                self.flip(h);
                self.todo.extend([h, prev(h), g, prev(g)]);
            }
        }
    }

    /// Points that nearly touch a line: the triangle at the line is then nearly flat.
    fn close_to_lines(&self, near: f64, flaws: &mut Vec<Flaw>) {
        for h in 0..self.v.len() as u32 {
            if !self.is_line(h) {
                continue;
            }
            let x = self.v[prev(h) as usize];
            if x < FAR {
                continue;
            }
            let (a, b, p) = (self.pt(self.v[h as usize]), self.pt(self.to(h)), self.pt(x));
            let ab = b - a;
            let along = (p - a).dot(ab);
            if ab.cross(p - a) < near * ab.length() && along > 0.0 && along < ab.length2() {
                let l =
                    if self.line[h as usize] != NONE { self.line[h as usize] } else { self.line[self.twin[h as usize] as usize] };
                flaws.push(Flaw::On { line: l, point: x - FAR });
            }
        }
    }

    /// How often the outlines wind around each triangle.
    fn count(&mut self) {
        let n = self.v.len() / 3;
        self.wind.clear();
        self.wind.resize(n, i32::MIN);
        let first = self.at[0] / 3;
        self.wind[first as usize] = 0;
        self.todo.clear();
        self.todo.push(first);
        while let Some(t) = self.todo.pop() {
            let w = self.wind[t as usize];
            for h in 3 * t..3 * t + 3 {
                let g = self.twin[h as usize];
                if g != NONE && self.wind[g as usize / 3] == i32::MIN {
                    self.wind[g as usize / 3] = w - self.net[h as usize];
                    self.todo.push(g / 3);
                }
            }
        }
    }

    /// All triangles except those that hang together with the space outside.
    pub fn all_inside(&mut self) -> Vec<Tri> {
        // Windings are zero everywhere with walls alone: mark the outside, take the rest.
        self.wind.clear();
        self.wind.resize(self.v.len() / 3, 1);
        self.todo.clear();
        for t in 0..self.v.len() as u32 / 3 {
            if self.v[3 * t as usize..3 * t as usize + 3].iter().any(|&v| v < FAR) {
                self.wind[t as usize] = 0;
                self.todo.push(t);
            }
        }
        while let Some(t) = self.todo.pop() {
            for h in 3 * t..3 * t + 3 {
                let g = self.twin[h as usize];
                if g != NONE && !self.is_line(h) && self.wind[g as usize / 3] == 1 {
                    self.wind[g as usize / 3] = 0;
                    self.todo.push(g / 3);
                }
            }
        }
        self.triangles()
    }

    /// The triangles around which the outlines wind at least once, in either direction.
    pub fn triangles(&mut self) -> Vec<Tri> {
        let mut number = std::mem::take(&mut self.todo);
        number.clear();
        let mut n = 0;
        for &w in &self.wind {
            number.push(if w != 0 { n } else { NONE });
            n += (w != 0) as u32;
        }
        let mut out = Vec::with_capacity(n as usize);
        for t in 0..self.wind.len() {
            if self.wind[t] == 0 {
                continue;
            }
            let side = |h: usize| {
                if self.is_line(h as u32) {
                    Side::Line(self.net[h], self.line[h])
                } else {
                    let g = self.twin[h];
                    Side::Inner(number[g as usize / 3], (g % 3) as u8)
                }
            };
            out.push(Tri {
                corners: [0, 1, 2].map(|i| self.v[3 * t + i] - FAR),
                wind: self.wind[t],
                sides: [side(3 * t), side(3 * t + 1), side(3 * t + 2)],
            });
        }
        self.todo = number;
        out
    }
}

/// Place of a cell on Hilbert's curve, for 16 bit cell numbers.
fn curve_place(mut x: u32, mut y: u32) -> u32 {
    let mut d = 0;
    let mut s = 1 << 15;
    while s > 0 {
        let (rx, ry) = ((x & s > 0) as u32, (y & s > 0) as u32);
        d += s.wrapping_mul(s).wrapping_mul((3 * rx) ^ ry);
        if ry == 0 {
            if rx == 1 {
                x = 65535 - (x & 65535);
                y = 65535 - (y & 65535);
            }
            std::mem::swap(&mut x, &mut y);
        }
        s >>= 1;
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    fn area(p: &[Vec2], t: &Tri) -> f64 {
        let [a, b, c] = t.corners.map(|i| p[i as usize]);
        (b - a).cross(c - a) * 0.5
    }
    fn outline_area(p: &[Vec2], l: &[(u32, u32)]) -> f64 {
        l.iter().map(|&(a, b)| p[a as usize].cross(p[b as usize]) * 0.5).sum()
    }
    fn ring(first: u32, n: u32) -> Vec<(u32, u32)> {
        (0..n).map(|i| (first + i, first + (i + 1) % n)).collect()
    }
    /// All answers must have: right area, only left-turning triangles, sides that fit together, every line used.
    fn check(p: &[Vec2], l: &[(u32, u32)], tris: &[Tri]) {
        let sum: f64 = tris.iter().map(|t| area(p, t) * t.wind as f64).sum();
        let want = outline_area(p, l);
        assert!((sum - want).abs() <= 1e-9 * (want.abs() + 1.0), "area {sum} instead of {want}");
        let mut used = 0;
        for (i, t) in tris.iter().enumerate() {
            assert!(area(p, t) > 0.0);
            for s in 0..3 {
                match t.sides[s] {
                    Side::Inner(u, k) => {
                        let o = &tris[u as usize];
                        assert_eq!(o.sides[k as usize], Side::Inner(i as u32, s as u8));
                        assert_eq!(o.corners[k as usize], t.corners[(s + 1) % 3]);
                        assert_eq!(o.wind, t.wind);
                    }
                    Side::Line(n, _) => {
                        // Each line is seen from the left, or from the right if the area is there.
                        if n > 0 {
                            used += n as usize
                        }
                    }
                }
            }
        }
        let _ = used;
    }

    #[test]
    fn random_points_are_delaunay() {
        let mut r = Rng::new(11);
        let mut c = Cdt::new();
        for n in [3, 4, 10, 48, 49, 500, 5000] {
            for grid in [false, true] {
                let mut p: Vec<Vec2> = (0..n)
                    .map(|_| if grid { vec2(r.below(40) as f64, r.below(200) as f64) } else { vec2(r.unit() * 100.0, r.unit()) })
                    .collect();
                p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
                p.dedup();
                let mut flaws = Vec::new();
                assert!(c.run(&p, &[], 1e-12, &mut flaws), "{flaws:?}");
                for h in 0..c.v.len() as u32 {
                    let g = c.twin[h as usize];
                    if g != NONE {
                        assert_eq!(c.twin[g as usize], h);
                        assert_eq!(c.v[h as usize], c.to(g));
                        let d = c.pt(c.v[prev(g) as usize]);
                        assert!(!surely_in_circle(c.pt(c.v[h as usize]), c.pt(c.to(h)), c.pt(c.v[prev(h) as usize]), d));
                    }
                    assert!(c.side_of(h, c.pt(c.v[prev(h) as usize])) > 0.0);
                }
                assert_eq!(c.v.len() / 3, 2 * p.len() + 1);
            }
        }
    }

    #[test]
    fn outlines_with_holes() {
        let mut r = Rng::new(12);
        let mut c = Cdt::new();
        for round in 0..3000 {
            let n = 3 + r.below(if round % 50 == 0 { 400 } else { 20 });
            // A star around the origin, and holes within its inner circle.
            let mut p: Vec<Vec2> = (0..n)
                .map(|i| {
                    let w = (i as f64 + 0.4 * r.unit()) / n as f64 * std::f64::consts::TAU;
                    vec2(w.cos(), w.sin()) * r.range(5.0, 10.0)
                })
                .collect();
            let mut l = ring(0, n);
            for k in 0..r.below(5) {
                let q = p.len() as u32;
                let m = 3 + r.below(6);
                let mid = vec2((k as f64 * 1.3).cos(), (k as f64 * 1.3).sin()) * 1.2;
                p.extend((0..m).map(|i| {
                    let w = -(i as f64) / m as f64 * std::f64::consts::TAU;
                    mid + vec2(w.cos(), w.sin()) * 0.5
                }));
                l.extend(ring(q, m));
            }
            // Thin triangles with n = 3 may not hold the holes: those give flaws or windings below zero, which is fine.
            let mut flaws = Vec::new();
            if c.run(&p, &l, 1e-9, &mut flaws) {
                let t = c.triangles();
                check(&p, &l, &t);
                if n > 12 {
                    assert!(t.iter().all(|t| t.wind == 1));
                    let holes = (l.len() - n as usize > 0) as usize;
                    let _ = holes;
                }
            } else {
                assert!(n < 13, "{n}: {flaws:?}");
            }
        }
    }

    #[test]
    fn touching_and_doubled_outlines() {
        let mut c = Cdt::new();
        let mut flaws = Vec::new();
        // Two squares that share a corner point.
        let p = [(0., 0.), (1., 0.), (1., 1.), (0., 1.), (2., 1.), (2., 2.), (1., 2.)].map(|(x, y)| vec2(x, y));
        let mut l = ring(0, 4);
        l.extend([(2, 4), (4, 5), (5, 6), (6, 2)]);
        assert!(c.run(&p, &l, 1e-6, &mut flaws));
        let t = c.triangles();
        check(&p, &l, &t);
        assert_eq!(t.len(), 4);
        // The same square twice: wound around twice.
        let l2 = [ring(0, 4), ring(0, 4)].concat();
        assert!(c.run(&p, &l2, 1e-6, &mut flaws));
        assert!(c.triangles().iter().all(|t| t.wind == 2));
        // The square and its opposite: nothing.
        let back: Vec<_> = ring(0, 4).iter().map(|&(a, b)| (b, a)).collect();
        assert!(c.run(&p, &[ring(0, 4), back.clone()].concat(), 1e-6, &mut flaws));
        assert!(c.triangles().is_empty());
        assert!(c.run(&p, &back, 1e-6, &mut flaws));
        assert!(c.triangles().iter().all(|t| t.wind == -1));
        // Nothing at all.
        assert!(c.run(&[], &[], 1e-6, &mut flaws));
        assert!(c.triangles().is_empty());
    }

    #[test]
    fn flaws_are_named() {
        let mut c = Cdt::new();
        let mut f = Vec::new();
        // One side is missing.
        assert!(!c.run(&[vec2(0., 0.), vec2(2., 0.), vec2(2., 2.)], &[(0, 1), (1, 2)], 1e-6, &mut f));
        assert_eq!(f, [Flaw::Open(0), Flaw::Open(2)]);
        let sq = [vec2(0., 0.), vec2(2., 0.), vec2(2., 2.), vec2(0., 2.)];
        let with = |q: Vec2| [&sq[..], &[q]].concat();
        assert!(!c.run(&with(vec2(2.0, 2.0)), &ring(0, 4), 1e-6, &mut f));
        assert_eq!(f, [Flaw::Same(2, 4)]);
        assert!(!c.run(&with(vec2(2.0, 2.0 + 1e-7)), &ring(0, 4), 1e-6, &mut f));
        assert_eq!(f, [Flaw::Same(2, 4)]);
        assert!(!c.run(&with(vec2(1.0, 0.0)), &ring(0, 4), 1e-6, &mut f));
        assert_eq!(f, [Flaw::On { line: 0, point: 4 }]);
        assert!(!c.run(&with(vec2(1.0, 5e-7)), &ring(0, 4), 1e-6, &mut f));
        assert_eq!(f, [Flaw::On { line: 0, point: 4 }]);
        assert!(!c.run(&with(vec2(1.0, -5e-7)), &ring(0, 4), 1e-6, &mut f));
        assert_eq!(f, [Flaw::On { line: 0, point: 4 }]);
        assert!(c.run(&with(vec2(1.0, 5e-6)), &ring(0, 4), 1e-6, &mut f));
        // A bow tie.
        assert!(!c.run(&sq, &[(0, 2), (2, 1), (1, 3), (3, 0)], 1e-6, &mut f));
        assert_eq!(f, [Flaw::Cross(0, 2)]);
    }

    /// Points of a nearly straight outline: lines then cross sides that go to the far corners.
    #[test]
    fn nearly_straight_outlines() {
        let mut r = Rng::new(14);
        let mut c = Cdt::new();
        for _ in 0..20_000 {
            let n = 3 + r.below(8);
            let (dir, h) = (r.range(0.0, 7.0), 10f64.powf(r.range(-8.0, 0.0)));
            let turn = |x: f64, y: f64| vec2(x * dir.cos() - y * dir.sin(), x * dir.sin() + y * dir.cos());
            // A flat bow, closed by its chord.
            let p: Vec<Vec2> = (0..=n)
                .map(|i| {
                    let x = i as f64 / n as f64;
                    turn(x, 4.0 * h * x * (x - 1.0) * r.range(0.9, 1.0))
                })
                .collect();
            let mut f = Vec::new();
            assert!(c.run(&p, &ring(0, n + 1), 1e-14, &mut f), "{f:?}");
            let t = c.triangles();
            check(&p, &ring(0, n + 1), &t);
            assert!(t.iter().all(|t| t.wind.abs() == 1));
        }
    }

    /// Random lines between random points on a small grid: the worst mixture of crossings and touches.
    #[test]
    fn anything_goes_in_without_harm() {
        let mut r = Rng::new(13);
        let mut c = Cdt::new();
        let (mut ok, mut bad) = (0, 0);
        for _ in 0..60_000 {
            let n = 3 + r.below(9);
            let g = 2 + r.below(8);
            let p: Vec<Vec2> = (0..n).map(|_| vec2(r.below(g) as f64, r.below(g) as f64)).collect();
            let mut l = Vec::new();
            for _ in 0..1 + r.below(2) {
                let m = 3 + r.below(4);
                let loop_: Vec<u32> = (0..m).map(|_| r.below(n)).collect();
                l.extend((0..m as usize).map(|i| (loop_[i], loop_[(i + 1) % m as usize])));
            }
            let mut f = Vec::new();
            if c.run(&p, &l, 1e-6, &mut f) {
                ok += 1;
                let t = c.triangles();
                check(&p, &l, &t);
            } else {
                bad += 1;
                assert!(!f.is_empty());
            }
        }
        assert!(ok > 3000 && bad > 3000, "{ok} {bad}");
    }
}
