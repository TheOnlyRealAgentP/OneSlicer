//! From the crossing lines to a new closed mesh.
//!
//! Triangles that are not touched are kept or dropped as they are. All others are taken apart: flat groups of them become
//! `Region`s, and a region is nothing but a list of directed sides ("halves"), each saying "the area lies to my left".
//! Every half has a partner that runs the other way in the neighbor region. This never changes, whatever is done:
//! - for each region, the halves start and end equally often at every corner (they are the outline of an area), and
//! - partners belong together.
//! So sides can be split, corners drawn together, opposite sides canceled and flat neighbors united in any order, and what
//! comes out is still closed. Only when all regions are clean, triangles are made. That is why no thin leftovers appear
//! where faces touch: they vanish as sums of outlines before there is any triangle.

use super::Op;
use super::meet::Meeting;
use crate::body::{Body, Patch, Raw, next, prev};
use crate::cdt::{Cdt, Flaw, Side, Tri};
use crate::error::{Error, Result};
use crate::geom::{Vec2, Vec3, vec2};
use crate::job::Job;
use crate::par::{self, Groups};
use crate::surface::Surface;
use crate::watch::lap;
use rayon::prelude::*;
use std::collections::HashMap;

const NONE: u32 = u32::MAX;
/// The other side of this half is a triangle that is kept as it is.
const OUT: u32 = u32::MAX;
const DEAD: u32 = u32::MAX - 1;
/// What happens to an old triangle: kept, dropped, or the number of its region.
const KEEP: u32 = u32::MAX;
const DROP: u32 = u32::MAX - 1;

#[derive(Clone, Copy, Debug)]
struct Half {
    from: u32,
    to: u32,
    /// Region to the left, or OUT, or DEAD.
    region: u32,
    /// For OUT: the side of the kept triangle (sides of the second solid are counted on after those of the first).
    old: u32,
}

#[derive(Default)]
struct Region {
    normal: Vec3,
    origin: Vec3,
    /// Patch of triangles that look along the normal, and of those that look the other way (only when a thin fin was folded
    /// into one region).
    front: u32,
    back: u32,
    halves: Vec<u32>,
    dirty: bool,
    // The answer, valid while the region is not dirty.
    tris: Vec<Tri>,
    points: Vec<u32>,
    lines: Vec<u32>,
}

struct Weave<'a> {
    m: &'a Meeting<'a>,
    op: Op,
    tol: f64,
    state: [Vec<u32>; 2],
    /// The triangles taken apart, of each solid.
    apart: [Vec<u32>; 2],
    halves: Vec<Half>,
    /// When two halves are joined to new partners, one of them moves to another number.
    moved: Vec<u32>,
    regions: Vec<Region>,
    region: Groups,
    /// Corners in use: position, rank (0 old corner, 1 crossing, 2 made later), old number (or NONE).
    pos: Vec<Vec3>,
    rank: Vec<u8>,
    old: Vec<u32>,
    class: Groups,
    /// Corners whose place or number changed since the regions looked last.
    stirred: Vec<u32>,
    local: [Vec<u32>; 2],
    /// OUT halves by the side of the kept triangle.
    out: HashMap<u32, u32, Quick>,
    patch: Groups,
    /// Patches of both solids. Flat ones of a cutter are turned around, because their faces look the other way in the result.
    patches: Vec<Patch>,
    size: f64,
}

#[derive(Default, Clone, Copy)]
pub(crate) struct Quick;
pub(crate) struct QuickHash(u64);
impl std::hash::BuildHasher for Quick {
    type Hasher = QuickHash;
    fn build_hasher(&self) -> QuickHash {
        QuickHash(0)
    }
}
impl std::hash::Hasher for QuickHash {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = crate::rng::mix(self.0 ^ b as u64);
        }
    }
    fn write_u32(&mut self, x: u32) {
        self.0 = crate::rng::mix(self.0 ^ x as u64);
    }
}

/// How often a piece of solid `of`, around which the other solid winds `w` times, appears in the result; negative: turned
/// inside out. The sum of all pieces is closed for any windings.
#[inline]
fn count(op: Op, of: usize, w: i32) -> i32 {
    match (op, of) {
        (Op::Join, _) | (Op::Cut, 0) => 1 - w,
        (Op::Cut, _) => -w,
        (Op::Common, _) => w,
    }
}

/// Is the mesh flat across side h? Both triangles must be from the same patch and look the same way.
pub(crate) fn flat_across(b: &Body, h: u32, tol: f64) -> bool {
    let g = b.twin[h as usize];
    let (t, u) = (h / 3, g / 3);
    if b.patch[t as usize] != b.patch[u as usize] {
        return false;
    }
    let (m, n) = (b.cross(t), b.cross(u));
    let (lm, ln) = (m.length(), n.length());
    let a = b.pos[b.from(h) as usize];
    let c = b.pos[b.from(prev(h)) as usize] - a;
    let d = b.pos[b.from(prev(g)) as usize] - a;
    let tiny = |l: f64, x: f64| l <= tol * x * 0.5;
    let side = (b.pos[b.to(h) as usize] - a).length();
    match (tiny(lm, side), tiny(ln, side)) {
        (true, true) => true,
        (true, false) => (c.dot(n) / ln).abs() <= tol,
        (false, true) => (d.dot(m) / lm).abs() <= tol,
        (false, false) => m.dot(n) > 0.0 && (d.dot(m) / lm).abs() <= tol && (c.dot(n) / ln).abs() <= tol,
    }
}

/// Makes the mesh for one operation. `None` when the result is exactly the first solid.
pub fn weave(m: &Meeting, op: Op, tol: f64, job: &Job) -> Result<Option<Raw>> {
    let mut w = Weave::start(m, op, tol)?;
    let all = |s: &[u32], x: u32| par::which(s.len(), |t| s[t] != x).is_empty();
    if w.regions.is_empty() && all(&w.state[0], KEEP) && all(&w.state[1], DROP) {
        return Ok(None);
    }
    lap("take apart");
    w.settle(job)?;
    lap("settle");
    let r = w.finish(job);
    lap("finish");
    r.map(Some)
}

impl<'a> Weave<'a> {
    fn start(m: &'a Meeting<'a>, op: Op, tol: f64) -> Result<Weave<'a>> {
        let [a, b] = m.solids;
        let mut w = Weave {
            m,
            op,
            tol,
            state: [Vec::new(), Vec::new()],
            apart: [Vec::new(), Vec::new()],
            halves: Vec::with_capacity(m.seams.len() * 6),
            moved: Vec::new(),
            regions: Vec::new(),
            region: Groups::default(),
            pos: Vec::new(),
            rank: Vec::new(),
            old: Vec::new(),
            class: Groups::default(),
            stirred: Vec::new(),
            local: [vec![NONE; a.pos.len()], vec![NONE; b.pos.len()]],
            out: HashMap::default(),
            patch: Groups::new(a.patches.len() + b.patches.len()),
            patches: a
                .patches
                .iter()
                .cloned()
                .chain(b.patches.iter().map(|p| if op == Op::Cut { p.turned() } else { p.clone() }))
                .collect(),
            size: a.bounds.0.union(b.bounds.0).size().length(),
        };
        // Crossings first in the list of corners: hit i is corner i.
        let hits = par::make(m.hits.len(), |i| w.place(i));
        w.pos = hits;
        w.rank = vec![1; w.pos.len()];
        w.old = vec![NONE; w.pos.len()];
        let mut soft = vec![false; m.hits.len()];
        for of in 0..2 {
            w.take_apart(of, &mut soft);
        }
        w.seams(&soft);
        w.class = Groups::new(w.pos.len());
        w.moved = (0..w.halves.len() as u32).collect();
        Ok(w)
    }

    fn sense(&self, of: usize) -> i32 {
        if self.op == Op::Cut && of == 1 { -1 } else { 1 }
    }

    /// Where hit i lies, computed from the original positions, not from those grown by a hair.
    fn place(&self, i: usize) -> Vec3 {
        let m = self.m;
        let h = m.hits[i];
        let of = h.of();
        let b = m.solids[of];
        let (p, q) = (b.pos[b.from(h.side()) as usize], b.pos[b.to(h.side()) as usize]);
        let o = m.solids[1 - of];
        let c = o.corners(h.triangle());
        let n = o.cross(h.triangle()).unit();
        let (hp, hq) = (n.dot(p - c[0]), n.dot(q - c[0]));
        let near = 0.25 * self.tol;
        let t = if hp.abs() <= near && hq.abs() <= near {
            // The side lies in the plane as far as anybody can tell.
            m.along[i]
        } else if (hp > 0.0) != (hq > 0.0) {
            hp / (hp - hq)
        } else if hp.abs() < hq.abs() {
            0.0
        } else {
            1.0
        };
        if t <= 0.5 { p + (q - p) * t } else { q + (p - q) * (1.0 - t) }
    }

    fn corner(&mut self, of: usize, v: u32) -> u32 {
        let l = self.local[of][v as usize];
        if l != NONE {
            return l;
        }
        let l = self.pos.len() as u32;
        self.local[of][v as usize] = l;
        self.pos.push(self.m.solids[of].pos[v as usize]);
        self.rank.push(0);
        self.old.push(v + if of == 1 { self.m.solids[0].pos.len() as u32 } else { 0 });
        l
    }
    fn side_number(&self, of: usize, h: u32) -> u32 {
        h + if of == 1 { self.m.solids[0].twin.len() as u32 } else { 0 }
    }
    fn side_from_number(&self, n: u32) -> (usize, u32) {
        let first = self.m.solids[0].twin.len() as u32;
        if n < first { (0, n) } else { (1, n - first) }
    }

    fn pair(&mut self, a: Half, b: Half) -> u32 {
        let i = self.halves.len() as u32;
        for (k, h) in [(i, a), (i + 1, b)] {
            match h.region {
                OUT => {
                    self.out.insert(h.old, k);
                }
                r => self.regions[r as usize].halves.push(k),
            }
            self.halves.push(h);
        }
        i
    }

    /// Decides about every triangle of one solid, groups the touched ones into regions, and lists their outer sides.
    fn take_apart(&mut self, of: usize, soft: &mut [bool]) {
        let m = self.m;
        let b = m.solids[of];
        let sense = self.sense(of);
        let op = self.op;
        const WORK: u32 = 0;
        let mut state = par::make(b.tri.len(), |t| {
            let c = count(op, of, m.winding(of, b.tri[t][0]));
            if c == 0 {
                DROP
            } else if c == sense {
                KEEP
            } else {
                WORK
            }
        });
        let mut list: Vec<u32> = m.seams.iter().map(|s| if of == 0 { s.a } else { s.b }).collect();
        par::sort(&mut list);
        list.dedup();
        for &t in &list {
            state[t as usize] = WORK;
        }
        // Around cuts, flat neighbors join in, so that small faces are made new as a whole.
        let flat = self.tol / 64.0;
        let mut i = 0;
        let room = list.len() * 3 + 64;
        while i < list.len() && i < room {
            for h in 3 * list[i]..3 * list[i] + 3 {
                let u = b.twin[h as usize] / 3;
                if state[u as usize] == KEEP && flat_across(b, h, flat) {
                    state[u as usize] = WORK;
                    list.push(u);
                }
            }
            i += 1;
        }
        // Only near solids that wind around themselves: pieces that appear more than once, or inside out.
        if !m.is_simple(of) {
            list = par::which(b.tri.len(), |t| state[t] == WORK);
        }
        let mut place: HashMap<u32, u32, Quick> = HashMap::with_capacity_and_hasher(list.len(), Quick);
        for (i, &t) in list.iter().enumerate() {
            place.insert(t, i as u32);
        }
        let mut group = Groups::new(list.len());
        for (i, &t) in list.iter().enumerate() {
            for h in 3 * t..3 * t + 3 {
                let g = b.twin[h as usize];
                if h < g
                    && let Some(&j) = place.get(&(g / 3))
                    && flat_across(b, h, flat)
                {
                    group.join(i as u32, j);
                }
            }
        }
        let base = self.regions.len() as u32;
        let offset = if of == 1 { m.solids[0].patches.len() as u32 } else { 0 };
        let mut number = vec![NONE; list.len()];
        let mut sums: Vec<(Vec3, f64)> = Vec::new();
        for i in 0..list.len() {
            let g = group.find(i as u32) as usize;
            if number[g] == NONE {
                number[g] = self.regions.len() as u32;
                self.regions.push(Region {
                    front: offset + b.patch[list[g] as usize],
                    back: NONE,
                    dirty: true,
                    ..Region::default()
                });
                sums.push((Vec3::ZERO, 0.0));
            }
            let r = number[g] as usize;
            let c = b.cross(list[i]);
            let s = &mut sums[r - base as usize];
            s.0 += c;
            if c.length() >= s.1 {
                s.1 = c.length();
                self.regions[r].origin = b.pos[b.tri[list[i] as usize][0] as usize];
            }
            state[list[i] as usize] = number[g];
        }
        for (i, s) in sums.iter().enumerate() {
            self.regions[base as usize + i].normal = s.0.unit() * sense as f64;
        }
        // A chain of nearly flat neighbors could bend: then every triangle for itself.
        let mut bent = vec![false; sums.len()];
        for &t in &list {
            let r = &self.regions[state[t as usize] as usize];
            if r.normal != Vec3::ZERO && b.corners(t).iter().any(|&p| (p - r.origin).dot(r.normal).abs() > self.tol / 8.0) {
                bent[(state[t as usize] - base) as usize] = true;
            }
        }
        if bent.contains(&true) {
            for &t in &list {
                if bent[(state[t as usize] - base) as usize] {
                    state[t as usize] = self.regions.len() as u32;
                    let c = b.corners(t);
                    self.regions.push(Region {
                        front: offset + b.patch[t as usize],
                        back: NONE,
                        dirty: true,
                        normal: b.cross(t).unit() * sense as f64,
                        origin: c[0],
                        ..Region::default()
                    });
                }
            }
        }
        // Triangles without area have no normal: take one that shows their line at full length.
        for &t in &list {
            let r = state[t as usize] as usize;
            if self.regions[r].normal == Vec3::ZERO {
                let [p, q, s] = b.corners(t);
                let d = [q - p, s - q, p - s].into_iter().fold(Vec3::ZERO, |a, d| if d.length2() > a.length2() { d } else { a });
                self.regions[r].normal = if d == Vec3::ZERO { Vec3::Z } else { d.any_normal() };
                self.regions[r].origin = p;
            }
        }

        // The outer sides, cut into pieces at the hits.
        for &t in &list {
            let r = state[t as usize];
            for h in 3 * t..3 * t + 3 {
                let g = b.twin[h as usize];
                let r2 = state[g as usize / 3];
                let hits = m.on_side(of, h.min(g));
                if r2 == r {
                    soft[hits].fill(true);
                    continue;
                }
                let w0 = m.winding(of, b.from(h));
                let (p, q) = (self.corner(of, b.from(h)), self.corner(of, b.to(h)));
                if r2 == KEEP {
                    let (x, y) = if sense > 0 { (p, q) } else { (q, p) };
                    let old = self.side_number(of, g);
                    self.pair(Half { from: x, to: y, region: r, old: NONE }, Half { from: y, to: x, region: OUT, old });
                } else if r2 != DROP && h < g {
                    let mut order: Vec<usize> = hits.collect();
                    order.sort_by(|&i, &j| m.along[i].total_cmp(&m.along[j]).then(i.cmp(&j)));
                    // Of hits at nearly the same place, first the one that keeps the winding between 0 and 1.
                    let mut wind = w0;
                    for k in 0..order.len() {
                        let x = wind + m.into[order[k]] as i32;
                        if !(0..=1).contains(&x)
                            && let Some(&j) = order.get(k + 1)
                            && m.into[j] != m.into[order[k]]
                            && m.along[j] - m.along[order[k]] < 1e-9
                        {
                            order.swap(k, k + 1);
                        }
                        wind += m.into[order[k]] as i32;
                    }
                    let mut wind = w0;
                    let mut from = p;
                    for k in 0..=order.len() {
                        let to = if k < order.len() { order[k] as u32 } else { q };
                        let c = count(op, of, wind);
                        let (x, y) = if c > 0 { (from, to) } else { (to, from) };
                        for _ in 0..c.abs() {
                            self.pair(
                                Half { from: x, to: y, region: r, old: NONE },
                                Half { from: y, to: x, region: r2, old: NONE },
                            );
                        }
                        if k < order.len() {
                            wind += m.into[order[k]] as i32;
                        }
                        from = to;
                    }
                }
            }
        }
        self.state[of] = state;
        self.apart[of] = list;
        self.region.grow(self.regions.len());
    }

    /// The crossing lines: a half in the region of each of the two triangles. Hits on sides that were dissolved are passed over.
    fn seams(&mut self, soft: &[bool]) {
        let m = self.m;
        let n = m.seams.len();
        let ends: Vec<(u32, u32)> = par::make(n, |i| (m.number(m.seams[i].start), m.number(m.seams[i].end)));
        // For each dissolved hit the seam that starts there.
        let mut starts = vec![NONE; m.hits.len()];
        for (i, e) in ends.iter().enumerate() {
            if soft[e.0 as usize] {
                starts[e.0 as usize] = i as u32;
            }
        }
        let mut done = vec![false; n];
        // Chains that begin at a hit that stays; then rings without any such hit, which keep all of theirs.
        for ring in [false, true] {
            for i in 0..n {
                if done[i] || (!ring && soft[ends[i].0 as usize]) {
                    continue;
                }
                done[i] = true;
                let start = ends[i].0;
                let mut end = ends[i].1;
                while !ring && soft[end as usize] {
                    let j = starts[end as usize] as usize;
                    if done[j] {
                        break;
                    }
                    done[j] = true;
                    end = ends[j].1;
                }
                let (ra, rb) = (self.state[0][m.seams[i].a as usize], self.state[1][m.seams[i].b as usize]);
                let (x, y) = if self.op == Op::Common { (start, end) } else { (end, start) };
                self.pair(Half { from: x, to: y, region: ra, old: NONE }, Half { from: y, to: x, region: rb, old: NONE });
            }
        }
    }

    fn region_of(&mut self, half: u32) -> u32 {
        match self.halves[half as usize].region {
            r @ (OUT | DEAD) => r,
            r => self.region.find(r),
        }
    }
    fn kill(&mut self, i: u32) {
        for k in [i, i ^ 1] {
            if self.halves[k as usize].region == OUT {
                self.out.remove(&self.halves[k as usize].old);
            }
            self.halves[k as usize].region = DEAD;
        }
    }
    fn dirty(&mut self, r: u32) {
        if r != OUT && r != DEAD {
            let r = self.region.find(r);
            self.regions[r as usize].dirty = true;
        }
    }

    /// Splits a half and its partner at corner x.
    fn split(&mut self, i: u32, x: u32) {
        let j = i ^ 1;
        if self.halves[j as usize].region == OUT {
            self.pull(self.halves[j as usize].old);
        }
        if self.halves[i as usize].region == OUT {
            self.pull(self.halves[i as usize].old);
        }
        let (r, s) = (self.region_of(i), self.region_of(j));
        if r == DEAD {
            return;
        }
        let b = self.halves[i as usize].to;
        self.halves[i as usize].to = x;
        self.halves[j as usize].from = x;
        self.pair(Half { from: x, to: b, region: r, old: NONE }, Half { from: b, to: x, region: s, old: NONE });
        self.moved.extend([self.halves.len() as u32 - 2, self.halves.len() as u32 - 1]);
        self.dirty(r);
        self.dirty(s);
    }

    /// Takes a kept triangle apart as well, given by one of its sides, and its flat neighbors with it, so that a small face
    /// is made new as a whole.
    fn pull(&mut self, side: u32) {
        let (of, h) = self.side_from_number(side);
        let b = self.m.solids[of];
        if self.state[of][h as usize / 3] != KEEP {
            return;
        }
        let mut list = vec![h / 3];
        let mut i = 0;
        while i < list.len() && list.len() < 64 {
            for h in 3 * list[i]..3 * list[i] + 3 {
                let u = b.twin[h as usize] / 3;
                if self.state[of][u as usize] == KEEP && !list.contains(&u) && flat_across(b, h, self.tol / 64.0) {
                    list.push(u);
                }
            }
            i += 1;
        }
        for t in list {
            self.pull_one(of, t);
        }
    }

    fn pull_one(&mut self, of: usize, t: u32) {
        let b = self.m.solids[of];
        let r = self.regions.len() as u32;
        let sense = self.sense(of);
        let offset = if of == 1 { self.m.solids[0].patches.len() as u32 } else { 0 };
        let c = b.corners(t);
        let mut normal = b.cross(t).unit() * sense as f64;
        if normal == Vec3::ZERO {
            let d = [c[1] - c[0], c[2] - c[1], c[0] - c[2]]
                .into_iter()
                .fold(Vec3::ZERO, |a, d| if d.length2() > a.length2() { d } else { a });
            normal = if d == Vec3::ZERO { Vec3::Z } else { d.any_normal() };
        }
        self.regions.push(Region {
            front: offset + b.patch[t as usize],
            back: NONE,
            dirty: true,
            normal,
            origin: c[0],
            ..Region::default()
        });
        self.region.grow(self.regions.len());
        self.state[of][t as usize] = r;
        self.apart[of].push(t);
        for h in 3 * t..3 * t + 3 {
            let n = self.side_number(of, h);
            if let Some(i) = self.out.remove(&n) {
                self.halves[i as usize].region = r;
                self.halves[i as usize].old = NONE;
                self.regions[r as usize].halves.push(i);
            } else {
                let (p, q) = (self.corner(of, b.from(h)), self.corner(of, b.to(h)));
                self.class.grow(self.pos.len());
                let (x, y) = if sense > 0 { (p, q) } else { (q, p) };
                let g = self.side_number(of, b.twin[h as usize]);
                self.pair(Half { from: x, to: y, region: r, old: NONE }, Half { from: y, to: x, region: OUT, old: g });
                self.moved.extend([self.halves.len() as u32 - 2, self.halves.len() as u32 - 1]);
            }
        }
    }

    /// Draws two corners together. The older one keeps its place.
    fn unite(&mut self, a: u32, b: u32) {
        let (a, b) = (self.class.find(a), self.class.find(b));
        if a == b {
            return;
        }
        let best = if (self.rank[b as usize], b) < (self.rank[a as usize], a) { b } else { a };
        let (p, r) = (self.pos[best as usize], self.rank[best as usize]);
        self.class.join(a, b);
        let l = self.class.find(a) as usize;
        self.pos[l] = p;
        self.rank[l] = r;
        self.stirred.push(l as u32);
    }

    /// Every region that uses a stirred corner has to look again.
    fn look_again(&mut self) {
        if self.stirred.is_empty() {
            return;
        }
        let mut hot = vec![false; self.pos.len()];
        for v in std::mem::take(&mut self.stirred) {
            hot[self.class.find(v) as usize] = true;
        }
        for i in 0..self.halves.len() {
            let h = self.halves[i];
            if h.region != DEAD
                && h.region != OUT
                && (hot[self.class.find(h.from) as usize] || hot[self.class.find(h.to) as usize])
            {
                self.dirty(h.region);
            }
        }
    }

    /// Repeats until every region can be cut into triangles.
    fn settle(&mut self, job: &Job) -> Result<()> {
        // Sides without length are drawn together at once.
        for i in (0..self.halves.len()).step_by(2) {
            let h = self.halves[i];
            if h.region != DEAD && self.pos[h.from as usize].distance(self.pos[h.to as usize]) < self.tol {
                self.unite(h.from, h.to);
            }
        }
        let mut fresh = 0;
        for _ in 0..60 {
            job.check()?;
            self.look_again();
            self.pull_folded();
            // Clean up, unite what lies in one plane, and again, until nothing changes.
            loop {
                for r in 0..self.regions.len() as u32 {
                    if self.regions[r as usize].dirty && self.region.find(r) == r {
                        self.clean(r);
                    }
                }
                let more = self.unite_flat(&mut fresh);
                let less = self.straighten();
                if !more && !less {
                    break;
                }
            }
            let todo: Vec<u32> =
                (0..self.regions.len() as u32).filter(|&r| self.regions[r as usize].dirty && self.region.find(r) == r).collect();
            if todo.is_empty() {
                return Ok(());
            }
            let this = &*self;
            let make = |c: &mut Cdt, &r: &u32| this.triangles(c, r);
            let done: Vec<(Vec<Tri>, Vec<u32>, Vec<u32>, Vec<Flaw>)> = if todo.len() < 64 {
                let mut c = Cdt::new();
                todo.iter().map(|r| make(&mut c, r)).collect()
            } else {
                todo.par_iter().with_min_len(16).map_init(Cdt::new, make).collect()
            };
            let mut flaws: Vec<(Flaw, u32)> = Vec::new();
            for (&r, (tris, points, lines, f)) in todo.iter().zip(done) {
                let reg = &mut self.regions[r as usize];
                reg.dirty = false;
                if f.is_empty() {
                    (reg.tris, reg.points, reg.lines) = (tris, points, lines);
                } else {
                    reg.dirty = true;
                    // From positions in the region to corners and halves.
                    flaws.extend(f.iter().map(|f| {
                        let f = match *f {
                            Flaw::Same(a, b) => Flaw::Same(points[a as usize], points[b as usize]),
                            Flaw::On { line, point } => Flaw::On { line: lines[line as usize], point: points[point as usize] },
                            Flaw::Open(p) => Flaw::Open(points[p as usize]),
                            Flaw::Cross(a, b) => Flaw::Cross(lines[a as usize], lines[b as usize]),
                        };
                        (f, r)
                    }));
                }
            }
            if flaws.is_empty() {
                return Ok(());
            }
            self.repair(flaws);
        }
        Err(Error::internal("the faces do not settle"))
    }

    fn repair(&mut self, flaws: Vec<(Flaw, u32)>) {
        for (f, _) in &flaws {
            if let Flaw::Same(a, b) = *f {
                self.unite(a, b);
            }
        }
        for (f, r) in &flaws {
            match *f {
                // Regions are closed whatever happens; if not, the rounds run out and the operation says so.
                Flaw::Same(..) | Flaw::Open(_) => {}
                Flaw::On { line, point } => {
                    let h = self.halves[line as usize];
                    let x = self.class.find(point);
                    let (a, b) = (self.class.find(h.from), self.class.find(h.to));
                    if h.region != DEAD && x != a && x != b {
                        // A line can have several corners on it. After the first split, look which half the next one lies on.
                        let (p, q, y) = (self.pos[a as usize], self.pos[b as usize], self.pos[x as usize]);
                        let t = (y - p).dot(q - p) / (q - p).length2().max(1e-300);
                        if t > 0.0 && t < 1.0 {
                            self.split(line, x);
                        }
                    }
                }
                Flaw::Cross(i, j) => {
                    let (g, h) = (self.halves[i as usize], self.halves[j as usize]);
                    if g.region == DEAD || h.region == DEAD {
                        continue;
                    }
                    let n = self.regions[*r as usize].normal;
                    let at = |s: &Self, v: u32| s.pos[s.class.leader(v) as usize];
                    let (a, b, c, d) = (at(self, g.from), at(self, g.to), at(self, h.from), at(self, h.to));
                    // Where on each of the two; after an earlier split it can be on neither of them any more.
                    let share = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| {
                        let across = n.cross(d - c);
                        let (x, y) = ((a - c).dot(across), (b - c).dot(across));
                        x / (x - y)
                    };
                    let (t, u) = (share(a, b, c, d), share(c, d, a, b));
                    if !(t > 0.0 && t < 1.0 && u > 0.0 && u < 1.0) {
                        continue;
                    }
                    let p = a + (b - a) * t;
                    let v = self.pos.len() as u32;
                    self.pos.push(p);
                    self.rank.push(2);
                    self.old.push(NONE);
                    self.class.grow(self.pos.len());
                    self.split(i, v);
                    self.split(j, v);
                }
            }
        }
    }

    /// Kept triangles of which two corners were drawn together cannot stay.
    fn pull_folded(&mut self) {
        let mut todo: Vec<u32> = Vec::new();
        for i in 0..self.halves.len() {
            let h = self.halves[i];
            if h.region == OUT && self.class.find(h.from) == self.class.find(h.to) {
                todo.push(h.old);
            }
        }
        // Also those that touch the regions only with corners.
        let first = self.m.solids[0].pos.len() as u32;
        let mut old: Vec<(u32, bool, u32)> = Vec::new();
        for l in 0..self.old.len() as u32 {
            if self.old[l as usize] != NONE {
                old.push((self.class.find(l), self.old[l as usize] >= first, self.old[l as usize]));
            }
        }
        old.sort_unstable();
        for w in old.windows(2) {
            if (w[0].0, w[0].1) != (w[1].0, w[1].1) {
                continue;
            }
            let of = w[0].1 as usize;
            let b = self.m.solids[of];
            for v in [w[0].2, w[1].2] {
                let v = if of == 1 { v - first } else { v };
                for h in b.fan(b.first_sides()[v as usize]) {
                    if self.state[of][h as usize / 3] == KEEP {
                        let c = b.tri[h as usize / 3]
                            .map(|v| self.local[of][v as usize])
                            .map(|l| if l == NONE { NONE } else { self.class.find(l) });
                        if (0..3).any(|i| c[i] != NONE && c[i] == c[(i + 1) % 3]) {
                            todo.push(self.side_number(of, h));
                        }
                    }
                }
            }
        }
        for s in todo {
            self.pull(s);
        }
    }

    /// Drops sides without length and pairs of opposite sides.
    fn clean(&mut self, r: u32) {
        let mut keys: Vec<(u32, u32, bool, u32)> = Vec::new();
        loop {
            let mut list = std::mem::take(&mut self.regions[r as usize].halves);
            list.sort_unstable();
            list.dedup();
            keys.clear();
            list.retain(|&i| {
                let h = self.halves[i as usize];
                if h.region == DEAD || h.region == OUT || self.region.find(h.region) != r {
                    return false;
                }
                let (a, b) = (self.class.find(h.from), self.class.find(h.to));
                if a == b {
                    self.kill(i);
                    return false;
                }
                let j = i as usize;
                (self.halves[j].from, self.halves[j].to) = (a, b);
                let p = j ^ 1;
                if self.halves[p].region == OUT {
                    (self.halves[p].from, self.halves[p].to) = (b, a);
                }
                keys.push((a.min(b), a.max(b), a > b, i));
                true
            });
            self.regions[r as usize].halves = list;
            keys.sort_unstable();
            let mut lost = false;
            let mut s = 0;
            while s < keys.len() {
                let e = s + keys[s..].iter().take_while(|k| (k.0, k.1) == (keys[s].0, keys[s].1)).count();
                let m = s + keys[s..e].iter().take_while(|k| !k.2).count();
                for k in 0..(m - s).min(e - m) {
                    self.cancel(keys[s + k].3, keys[m + k].3);
                    lost = true;
                }
                s = e;
            }
            if !lost {
                return;
            }
        }
    }

    /// Two opposite sides in the same region: their partners become partners of each other.
    fn cancel(&mut self, i: u32, j: u32) {
        if self.halves[i as usize].region == DEAD || self.halves[j as usize].region == DEAD {
            return;
        }
        if i ^ 1 == j {
            self.kill(i);
            return;
        }
        let q = j ^ 1;
        let h = self.halves[q as usize];
        self.halves[i as usize] = h;
        self.halves[j as usize].region = DEAD;
        self.halves[q as usize].region = DEAD;
        self.moved[q as usize] = i;
        match h.region {
            OUT => {
                self.out.insert(h.old, i);
            }
            DEAD => {}
            s => {
                let s = self.region.find(s);
                self.regions[s as usize].halves.push(i);
            }
        }
    }

    fn surface(&self, patch: u32) -> &Surface {
        &self.patches[patch as usize].surface
    }

    /// Do all corners of region r lie in the plane of region q?
    fn in_plane(&self, r: u32, q: u32) -> bool {
        let (r, q) = (&self.regions[r as usize], &self.regions[q as usize]);
        r.halves.iter().all(|&i| {
            let h = self.halves[i as usize];
            h.region == DEAD || (self.pos[self.class.leader(h.from) as usize] - q.origin).dot(q.normal).abs() <= self.tol
        })
    }

    /// Unites neighbor regions that lie in one plane, and patches that lie on one surface.
    fn unite_flat(&mut self, fresh: &mut usize) -> bool {
        let mut changed = false;
        let _ = fresh;
        let mut i = 0;
        while i < self.halves.len() {
            let (g, h) = (self.halves[i], self.halves[i + 1]);
            i += 2;
            if g.region == DEAD {
                continue;
            }
            if g.region == OUT || h.region == OUT {
                // A kept triangle on the same surface, but from another face: it has to join in.
                let (r, out) = if g.region == OUT { (h.region, g.old) } else { (g.region, h.old) };
                if r == OUT {
                    continue;
                }
                let r = self.region.find(r);
                let (of, s) = self.side_from_number(out);
                let offset = if of == 1 { self.m.solids[0].patches.len() as u32 } else { 0 };
                let p = self.patch.find(offset + self.m.solids[of].patch[s as usize / 3]);
                let q = self.regions[r as usize].front;
                if q == NONE || self.patch.find(q) == p {
                    continue;
                }
                let near = self.pos[self.class.find(g.from) as usize];
                if self.surface(p).same(self.surface(q), near, self.size, self.tol) {
                    self.patch.join(p, q);
                    self.pull(out);
                    changed = true;
                }
                continue;
            }
            let (r, s) = (self.region.find(g.region), self.region.find(h.region));
            if r == s {
                self.kill(i as u32 - 2);
                changed = true;
                continue;
            }
            let (x, y) = (&self.regions[r as usize], &self.regions[s as usize]);
            let turn = x.normal.dot(y.normal);
            let (p, q) = (x.front, y.front);
            if turn > 0.0 && p != NONE && q != NONE {
                let (p, q) = (self.patch.find(p), self.patch.find(q));
                if p != q {
                    let near = self.pos[self.class.find(g.from) as usize];
                    if self.surface(p).same(self.surface(q), near, self.size, self.tol) {
                        self.patch.join(p, q);
                    } else {
                        continue;
                    }
                }
            }
            if turn.abs() < 0.999_999 {
                continue;
            }
            if self.in_plane(r, s) && self.in_plane(s, r) {
                let (keep, gone) =
                    if self.regions[r as usize].halves.len() >= self.regions[s as usize].halves.len() { (r, s) } else { (s, r) };
                self.region.join(keep, gone);
                let lead = self.region.find(keep);
                let taken = std::mem::take(&mut self.regions[gone as usize]);
                let mut base = std::mem::take(&mut self.regions[keep as usize]);
                base.halves.extend(taken.halves);
                let (f, b) = if turn > 0.0 { (taken.front, taken.back) } else { (taken.back, taken.front) };
                if base.front == NONE {
                    base.front = f;
                }
                if base.back == NONE {
                    base.back = b;
                }
                base.dirty = true;
                self.regions[lead as usize] = base;
                changed = true;
            }
        }
        if changed {
            // Sides between united regions are gone now.
            for i in (0..self.halves.len() as u32).step_by(2) {
                let (r, s) = (self.region_of(i), self.region_of(i + 1));
                if r == s && r != DEAD && r != OUT {
                    self.kill(i);
                }
            }
        }
        changed
    }

    /// Takes out corners in the middle of a straight edge between two regions.
    fn straighten(&mut self) -> bool {
        // For each corner the halves that start there, as long as there are only two.
        let n = self.pos.len();
        let mut starts: Vec<[u32; 2]> = vec![[NONE; 2]; n];
        let mut many = vec![false; n];
        for i in 0..self.halves.len() as u32 {
            let h = self.halves[i as usize];
            if h.region == DEAD {
                continue;
            }
            let v = self.class.find(h.from) as usize;
            let s = &mut starts[v];
            if h.region == OUT || self.halves[i as usize ^ 1].region == OUT {
                many[v] = true;
            } else if s[0] == NONE {
                s[0] = i;
            } else if s[1] == NONE {
                s[1] = i;
            } else {
                many[v] = true;
            }
        }
        let mut changed = false;
        for v in 0..n {
            let [i, j] = starts[v];
            if many[v] || j == NONE || i ^ 1 == j {
                continue;
            }
            // i: v to u, j: v to w. Their partners arrive at v.
            let (hi, hj) = (self.halves[i as usize], self.halves[j as usize]);
            if hi.region == DEAD
                || hj.region == DEAD
                || self.class.find(hi.from) as usize != v
                || self.class.find(hj.from) as usize != v
            {
                continue;
            }
            let (u, w) = (self.class.find(hi.to), self.class.find(hj.to));
            if u == w || u as usize == v || w as usize == v {
                continue;
            }
            let (ri, rj) = (self.region_of(i), self.region_of(j));
            let (pi, pj) = (self.region_of(i ^ 1), self.region_of(j ^ 1));
            if ri != pj || rj != pi || ri == rj {
                continue;
            }
            let (p, a, b) = (self.pos[v], self.pos[u as usize], self.pos[w as usize]);
            let (d, t) = crate::geom::point_segment(p, a, b);
            if d > self.tol * 0.5 || t <= 0.0 || t >= 1.0 {
                continue;
            }
            // w -> v -> u becomes w -> u.
            self.halves[i as usize].from = w;
            self.halves[i as usize ^ 1].to = w;
            self.kill(j);
            self.dirty(ri);
            self.dirty(rj);
            // The neighbors' lists may name the dead half; look at them again in the next round.
            for x in [u, w] {
                many[x as usize] = true;
            }
            changed = true;
        }
        changed
    }

    /// Cuts one region into triangles, or says why not.
    fn triangles(&self, c: &mut Cdt, r: u32) -> (Vec<Tri>, Vec<u32>, Vec<u32>, Vec<Flaw>) {
        let reg = &self.regions[r as usize];
        let mut lines: Vec<u32> = Vec::with_capacity(reg.halves.len());
        let mut points: Vec<u32> = Vec::with_capacity(reg.halves.len());
        for &i in &reg.halves {
            let h = self.halves[i as usize];
            if h.region != DEAD && h.region != OUT {
                lines.push(i);
                points.push(h.from);
                points.push(h.to);
            }
        }
        points.sort_unstable();
        points.dedup();
        let find = |v: u32| points.binary_search(&v).unwrap_or(0) as u32;
        let ends: Vec<(u32, u32)> =
            lines.iter().map(|&i| (find(self.halves[i as usize].from), find(self.halves[i as usize].to))).collect();
        let plane = flat_view(reg.normal);
        let flat: Vec<Vec2> = points.iter().map(|&v| plane(self.pos[v as usize])).collect();
        let mut flaws = Vec::new();
        let tris = if c.run(&flat, &ends, self.tol, &mut flaws) { c.triangles() } else { Vec::new() };
        (tris, points, lines, flaws)
    }

    /// Puts the kept triangles and the new ones together.
    fn finish(mut self, job: &Job) -> Result<Raw> {
        let m = self.m;
        // Kept triangles get their new numbers in order.
        let mut number: [Vec<u32>; 2] = [Vec::new(), Vec::new()];
        let mut kept = 0u32;
        for of in 0..2 {
            let state = &self.state[of];
            (number[of], kept) = par::number(state.len(), kept, |t| state[t] == KEEP);
        }
        // New triangles: how many copies of each (one, unless a solid wound around itself).
        let live: Vec<u32> = (0..self.regions.len() as u32)
            .filter(|&r| self.region.leader(r) == r && !self.regions[r as usize].tris.is_empty())
            .collect();
        let mut total = kept as usize;
        let mut first_of: Vec<Vec<u32>> = Vec::with_capacity(live.len());
        for &r in &live {
            first_of.push(
                self.regions[r as usize]
                    .tris
                    .iter()
                    .map(|t| {
                        let f = total as u32;
                        total += t.wind.unsigned_abs() as usize;
                        f
                    })
                    .collect(),
            );
            job.triangles(total)?;
        }
        job.room(total, 60)?;

        lap("numbers");
        // Corners that no touched triangle uses keep their order. All triangles around such a corner are kept, or none is.
        let mut marked: [Vec<bool>; 2] = [vec![false; m.solids[0].pos.len()], vec![false; m.solids[1].pos.len()]];
        let mut touched: Vec<(usize, u32)> = Vec::new();
        for of in 0..2 {
            for &t in &self.apart[of] {
                for h in 3 * t..3 * t + 3 {
                    marked[of][m.solids[of].from(h) as usize] = true;
                    touched.push((of, h));
                }
            }
        }
        let mut corner: [Vec<u32>; 2] = [Vec::new(), Vec::new()];
        let mut quiet = 0;
        for of in 0..2 {
            let (marked, sense, op) = (&marked[of], self.sense(of), self.op);
            (corner[of], quiet) =
                par::number(marked.len(), quiet, |v| !marked[v] && count(op, of, m.winding(of, v as u32)) == sense);
        }
        let mut pos: Vec<Vec3> = vec![Vec3::ZERO; quiet as usize];
        {
            let mut rest = pos.as_mut_slice();
            for of in 0..2 {
                let from = &m.solids[of].pos;
                rest = copy_kept(&corner[of], (rest, &mut [][..], &mut [][..]), |v| (from[v], (), ())).0;
            }
            debug_assert!(rest.is_empty());
        }

        // Zeros cost nothing until they are touched, and that happens on all threads.
        let mut tri = vec![[0; 3]; total];
        let mut twin = vec![[0; 3]; total];
        let mut patch = vec![0; total];
        // Where each half ended up.
        let mut place = vec![NONE; self.halves.len()];
        {
            let lead: Vec<u32> = (0..self.patch.len() as u32).map(|p| self.patch.leader(p)).collect();
            let (mut rest_tri, mut rest_twin, mut rest_patch) = (tri.as_mut_slice(), twin.as_mut_slice(), patch.as_mut_slice());
            for of in 0..2 {
                let b = m.solids[of];
                let turned = self.sense(of) < 0;
                let offset = if of == 1 { m.solids[0].patches.len() } else { 0 };
                let (number, corner) = (&number[of], &corner[of]);
                let new_side = |h: u32| {
                    let n = number[h as usize / 3];
                    if n == NONE { NONE } else { 3 * n + if turned { 2 - h % 3 } else { h % 3 } }
                };
                (rest_tri, rest_twin, rest_patch) = copy_kept(number, (rest_tri, rest_twin, rest_patch), |t| {
                    let c = b.tri[t].map(|v| corner[v as usize]);
                    let g = [b.twin[3 * t], b.twin[3 * t + 1], b.twin[3 * t + 2]].map(new_side);
                    let p = lead[offset + b.patch[t] as usize];
                    if turned { ([c[0], c[2], c[1]], [g[2], g[1], g[0]], p) } else { (c, g, p) }
                });
                for (&old, &i) in &self.out {
                    let (o, h) = self.side_from_number(old);
                    if o == of {
                        place[i as usize] = new_side(h);
                    }
                }
            }
            rest_tri.fill([NONE; 3]);
            rest_twin.fill([NONE; 3]);
            rest_patch.fill(NONE);
        }
        lap("copy");
        let mut twin = twin.into_flattened();
        // The corner of each new triangle, as a class, until the fans are known.
        let mut class_at: Vec<u32> = vec![NONE; 3 * (total - kept as usize)];
        for (k, &r) in live.iter().enumerate() {
            let reg = &self.regions[r as usize];
            let first = &first_of[k];
            let resolve = |i: u32| {
                let mut i = i;
                while self.moved[i as usize] != i {
                    i = self.moved[i as usize];
                }
                i
            };
            let simple =
                reg.tris.iter().all(|t| t.wind == 1 && t.sides.iter().all(|s| !matches!(s, Side::Line(n, _) if *n != 1)));
            for (j, t) in reg.tris.iter().enumerate() {
                let copies = t.wind.unsigned_abs();
                for c in 0..copies {
                    let n = first[j] + c;
                    let v = t.corners.map(|i| reg.points[i as usize]);
                    let back = t.wind < 0;
                    let v = if back { [v[0], v[2], v[1]] } else { v };
                    for i in 0..3 {
                        class_at[3 * (n - kept) as usize + i] = v[i];
                    }
                    let p = if back {
                        if reg.back != NONE { reg.back } else { reg.front }
                    } else if reg.front != NONE {
                        reg.front
                    } else {
                        reg.back
                    };
                    patch[n as usize] = self.patch.leader(p);
                }
                if simple {
                    for s in 0..3 {
                        let h = 3 * first[j] + s as u32;
                        match t.sides[s] {
                            Side::Inner(u, e) => twin[h as usize] = 3 * first[u as usize] + e as u32,
                            Side::Line(_, l) => place[resolve(reg.lines[l as usize]) as usize] = h,
                        }
                    }
                }
            }
            if !simple {
                self.layers(reg, first, &mut twin, &mut place, &resolve);
            }
        }
        for i in (0..self.halves.len()).step_by(2) {
            if self.halves[i].region == DEAD {
                continue;
            }
            let (g, h) = (place[i], place[i + 1]);
            if g == NONE || h == NONE {
                return Err(Error::internal("a side was lost"));
            }
            twin[g as usize] = h;
            twin[h as usize] = g;
        }
        if let Some(h) = par::which(twin.len(), |h| twin[h] == NONE).first() {
            return Err(Error::internal(format!("side {h} has no partner")));
        }

        lap("new triangles");
        // Corners at the seams: one for every fan of triangles.
        let mut starts: Vec<u32> = Vec::new();
        let base = 3 * kept;
        for h0 in base..3 * total as u32 {
            if tri[h0 as usize / 3][h0 as usize % 3] != NONE {
                continue;
            }
            let v = pos.len() as u32;
            pos.push(self.pos[self.class.leader(class_at[(h0 - base) as usize]) as usize]);
            starts.push(h0);
            give(&mut tri, &twin, h0, v)?;
        }
        // Kept triangles beside the seams: a corner of theirs may have moved a little.
        let mut beside: Vec<u32> = Vec::new();
        for (of, h) in touched {
            let b = m.solids[of];
            let turned = self.sense(of) < 0;
            for g in b.fan(h) {
                let n = number[of][g as usize / 3];
                if n == NONE {
                    continue;
                }
                beside.push(n);
                let i = g % 3;
                let c = 3 * n + if turned { (3 - i) % 3 } else { i };
                if tri[n as usize][c as usize % 3] == NONE {
                    let v = pos.len() as u32;
                    let l = self.local[of][b.from(h) as usize];
                    pos.push(if l == NONE { b.pos[b.from(h) as usize] } else { self.pos[self.class.leader(l) as usize] });
                    starts.push(c);
                    give(&mut tri, &twin, c, v)?;
                }
            }
        }
        part_double_edges(&mut pos, &mut tri, &mut twin, &mut patch, quiet, &mut starts);
        let patches = self.patches(&mut patch);
        let fresh = m.solids[0].unseen_as(&number[0]).zip(m.solids[1].unseen_as(&number[1])).map(|(a, b)| {
            let mut l: Vec<u32> = a.into_iter().chain(b).chain(beside).chain(kept..tri.len() as u32).collect();
            l.sort_unstable();
            l.dedup();
            l
        });
        Ok(Raw { pos, tri, twin, patch, patches, grain: m.solids[0].grain.max(m.solids[1].grain), proven: quiet, fresh })
    }

    /// Regions where outlines wind more than once, or backwards: the copies of the triangles are joined layer by layer.
    fn layers(&self, reg: &Region, first: &[u32], twin: &mut [u32], place: &mut [u32], resolve: &dyn Fn(u32) -> u32) {
        // Halves by their ends.
        let mut by_ends: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
        for &i in &reg.lines {
            let i = resolve(i);
            let h = self.halves[i as usize];
            by_ends.entry((h.from, h.to)).or_default().push(i);
        }
        // Free sides of the triangles by their ends.
        let mut free: Vec<(u32, u32, u32)> = Vec::new();
        for (j, t) in reg.tris.iter().enumerate() {
            for c in 0..t.wind.unsigned_abs() {
                let n = first[j] + c;
                for s in 0..3u32 {
                    let (a, b) =
                        (reg.points[t.corners[s as usize] as usize], reg.points[t.corners[(s as usize + 1) % 3] as usize]);
                    if t.wind > 0 { free.push((a, b, 3 * n + s)) } else { free.push((b, a, 3 * n + 2 - s)) }
                }
            }
        }
        let mut open: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
        for (a, b, h) in free {
            // First the halves from outside, then the sides that lie at the same place in the other direction.
            if let Some(i) = by_ends.get_mut(&(a, b)).and_then(Vec::pop) {
                place[i as usize] = h;
            } else if let Some(g) = open.get_mut(&(b, a)).and_then(Vec::pop) {
                twin[g as usize] = h;
                twin[h as usize] = g;
            } else {
                open.entry((a, b)).or_default().push(h);
            }
        }
    }

    /// The patches still in use, with the names of those they swallowed.
    fn patches(&mut self, of: &mut [u32]) -> Vec<Patch> {
        let all = std::mem::take(&mut self.patches);
        let mut number = vec![NONE; all.len()];
        let mut used = vec![false; all.len()];
        for &p in of.iter() {
            used[p as usize] = true;
        }
        let mut out: Vec<Patch> = Vec::new();
        for p in 0..all.len() {
            if used[p] {
                number[p] = out.len() as u32;
                out.push(all[p].clone());
            }
        }
        for p in 0..all.len() as u32 {
            let l = self.patch.find(p);
            if l != p && used[l as usize] {
                let into = &mut out[number[l as usize] as usize];
                for o in std::iter::once(&all[p as usize].origin).chain(&all[p as usize].also) {
                    if *o != into.origin && !into.also.contains(o) {
                        into.also.push(*o);
                    }
                }
            }
        }
        for p in of.iter_mut() {
            *p = number[*p as usize];
        }
        out
    }
}

/// The plane with this normal, seen from the tip of the normal, in true lengths.
pub(crate) fn flat_view(normal: Vec3) -> impl Fn(Vec3) -> Vec2 {
    let x = normal.any_normal();
    let y = normal.cross(x);
    move |p: Vec3| vec2(p.dot(x), p.dot(y))
}

type Rest<'a, A, B, C> = (&'a mut [A], &'a mut [B], &'a mut [C]);

/// Fills the front of three lists with the parts of `f(i)` for every i that has a number, in order, and returns what is left.
fn copy_kept<'a, A: Send, B: Send, C: Send>(
    number: &[u32],
    to: Rest<'a, A, B, C>,
    f: impl Fn(usize) -> (A, B, C) + Sync,
) -> Rest<'a, A, B, C> {
    const STEP: usize = 16_384;
    let count = |c: &[u32]| c.iter().filter(|&&n| n != NONE).count();
    let fill = |first: usize, c: &[u32], (a, b, p): Rest<A, B, C>| {
        let mut k = 0;
        for (i, &n) in c.iter().enumerate() {
            if n != NONE {
                let (x, y, z) = f(first + i);
                a[k] = x;
                if let Some(b) = b.get_mut(k) {
                    *b = y;
                }
                if let Some(p) = p.get_mut(k) {
                    *p = z;
                }
                k += 1;
            }
        }
    };
    let cut = |(a, b, p): Rest<'a, A, B, C>, n: usize| -> (Rest<'a, A, B, C>, Rest<'a, A, B, C>) {
        let (a0, a1) = a.split_at_mut(n);
        let (b0, b1) = b.split_at_mut(n.min(b.len()));
        let (p0, p1) = p.split_at_mut(n.min(p.len()));
        ((a0, b0, p0), (a1, b1, p1))
    };
    if number.len() < par::SMALL {
        let (here, rest) = cut(to, count(number));
        fill(0, number, here);
        return rest;
    }
    let counts: Vec<usize> = number.par_chunks(STEP).map(count).collect();
    let mut rest = to;
    let mut jobs = Vec::with_capacity(counts.len());
    for (i, (c, n)) in number.chunks(STEP).zip(counts).enumerate() {
        let (here, r) = cut(rest, n);
        rest = r;
        jobs.push((i * STEP, c, here));
    }
    jobs.into_par_iter().for_each(|(first, c, here)| fill(first, c, here));
    rest
}

/// Gives the corner number v to all triangles of the fan of side h.
pub(crate) fn give(tri: &mut [[u32; 3]], twin: &[u32], h: u32, v: u32) -> Result<()> {
    let mut g = h;
    let mut n = 0;
    loop {
        tri[g as usize / 3][g as usize % 3] = v;
        g = twin[prev(g) as usize];
        n += 1;
        if g == h {
            return Ok(());
        }
        if n > twin.len() {
            return Err(Error::internal("a fan does not close"));
        }
    }
}

/// Where two edges run between the same two corners (parts that touch along a line), one of them gets a corner in its middle.
/// `starts` holds one side for each corner from number `quiet` on; the corners before that were not touched.
pub(crate) fn part_double_edges(
    pos: &mut Vec<Vec3>,
    tri: &mut Vec<[u32; 3]>,
    twin: &mut Vec<u32>,
    patch: &mut Vec<u32>,
    quiet: u32,
    starts: &mut Vec<u32>,
) {
    let mut todo: Vec<u32> = (quiet..pos.len() as u32).collect();
    let mut fan: Vec<(u32, u32)> = Vec::new();
    let mut all = true;
    // Every split takes one double edge away and can make at most a few new ones, all at its new corner.
    while let Some(v) = todo.pop() {
        let start = starts[(v - quiet) as usize];
        fan.clear();
        let mut g = start;
        loop {
            fan.push((tri[g as usize / 3][next(g) as usize % 3], g));
            g = twin[prev(g) as usize];
            if g == start {
                break;
            }
        }
        fan.sort_unstable();
        if let Some(w) = fan.windows(2).find(|w| w[0].0 == w[1].0) {
            let h = w[1].1;
            let g = twin[h as usize];
            let n = 3 * tri.len() as u32;
            split_side(pos, tri, twin, patch, h);
            // The sides that started at the ends of h have moved on.
            for (old, new) in [(next(h), n + 1), (next(g), n + 4)] {
                let c = tri[new as usize / 3][new as usize % 3];
                if c >= quiet && starts[(c - quiet) as usize] == old {
                    starts[(c - quiet) as usize] = new;
                }
            }
            starts.push(n);
            todo.push(v);
            todo.push(pos.len() as u32 - 1);
            if pos.len() > 1 << 30 {
                all = false;
                break;
            }
        }
    }
    debug_assert!(all);
}

/// Puts a corner in the middle of side h; the two triangles become four.
fn split_side(pos: &mut Vec<Vec3>, tri: &mut Vec<[u32; 3]>, twin: &mut Vec<u32>, patch: &mut Vec<u32>, h: u32) {
    let g = twin[h as usize];
    let at = |tri: &Vec<[u32; 3]>, h: u32| tri[h as usize / 3][h as usize % 3];
    let (a, b, c, d) = (at(tri, h), at(tri, g), at(tri, prev(h)), at(tri, prev(g)));
    let m = pos.len() as u32;
    pos.push((pos[a as usize] + pos[b as usize]) * 0.5);
    // h: a m c, new: m b c. g: b m d, new: m a d.
    let (t, u) = (h / 3, g / 3);
    let (x, y) = (3 * tri.len() as u32, 3 * tri.len() as u32 + 3);
    // The outer sides b c and a d move to the new triangles.
    let (bc, ad) = (twin[next(h) as usize], twin[next(g) as usize]);
    tri[t as usize][next(h) as usize % 3] = m;
    tri[u as usize][next(g) as usize % 3] = m;
    tri.push([m, b, c]);
    tri.push([m, a, d]);
    patch.push(patch[t as usize]);
    patch.push(patch[u as usize]);
    twin.resize(twin.len() + 6, NONE);
    for (a, b) in [(h, y), (g, x), (next(h), x + 2), (next(g), y + 2), (x + 1, bc), (y + 1, ad)] {
        twin[a as usize] = b;
        twin[b as usize] = a;
    }
}
