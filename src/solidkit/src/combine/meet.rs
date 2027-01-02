//! Where do the surfaces of two solids cross, and which corners lie inside the other solid?
//!
//! All answers here are exact and fit together, for any input. Ties cannot happen:
//! 1. One of the solids is grown or shrunk by a hair (`hair`). Faces that touch then clearly overlap or clearly do not.
//! 2. What still coincides by accident is decided as if that solid were moved by an endlessly small step along x, an even
//!    smaller one along y, and an even smaller one along z. That is a real (tiny) movement, so all decisions together
//!    describe a possible situation, and the crossing lines always close.
//!
//! The idea to make degenerate cases disappear with an endlessly small change is from H. Edelsbrunner and E. P. Mücke,
//! "Simulation of Simplicity", ACM Transactions on Graphics 9, 1990. Growing one solid for joining and shrinking it for
//! cutting is known from J. M. Smith, "Towards robust inexact geometric computation", University of Cambridge, 2009, and
//! from the Manifold library by E. Lalish, which do it with endlessly small steps along the corner normals. Doing it with a
//! real, small distance and exact arithmetic, so that touching faces with rounding errors work as well, is our own.

use crate::ask::check::contact;
use crate::body::Body;
use crate::error::{Error, Result};
use crate::exact::{cross2, orient3d};
use crate::geom::{Box3, Vec3, vec2, vec3};
use crate::job::Job;
use crate::par::{self, Groups, SharedGroups};
use crate::watch::lap;
use rayon::prelude::*;
use std::borrow::Cow;
use std::collections::HashMap;

/// The largest movement of a corner, in units of `hair`.
pub const LONGEST: f64 = 4.0;

/// Moves a corner outward (or inward for a negative `by`), so that every face around it moves by at least about `by`.
fn hair(b: &Body, h: u32, by: f64) -> Vec3 {
    {
        let v = b.from(h) as usize;
        let mut n: [Vec3; 24] = [Vec3::ZERO; 24];
        let mut k = 0;
        let mut sum = Vec3::ZERO;
        for h in b.fan(h) {
            let m = b.cross(h / 3).unit();
            if m == Vec3::ZERO {
                continue;
            }
            sum += m;
            // Faces that look the same way count once.
            if k < n.len() && !n[..k].iter().any(|o| o.dot(m) > 0.999_999_9) {
                n[k] = m;
                k += 1;
            }
        }
        let n = &n[..k];
        if k == 0 {
            return b.pos[v];
        }
        let worst =
            |u: Vec3| n.iter().map(|m| (m.dot(u), *m)).fold((f64::INFINITY, Vec3::ZERO), |a, b| if b.0 < a.0 { b } else { a });
        let mut u = n.iter().fold(Vec3::ZERO, |a, &m| a + m).unit();
        if u == Vec3::ZERO {
            u = sum.unit();
        }
        let mut best = (worst(u).0, u);
        if best.0 < 0.5 && k > 1 {
            // Turn towards the face that moves least, with smaller and smaller steps.
            let mut step = 0.7;
            for _ in 0..40 {
                let (_, m) = worst(u);
                u = (u + m * step).unit();
                let w = worst(u).0;
                if w > best.0 {
                    best = (w, u);
                }
                step *= 0.88;
            }
        }
        b.pos[v] + best.1 * (by / best.0.max(1.0 / LONGEST))
    }
}

#[inline]
fn sign(x: f64) -> i32 {
    (x > 0.0) as i32 - (x < 0.0) as i32
}

/// Signs of the parts of (b - a) x (d - c), the first one that is not zero.
#[cold]
fn first_part(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> i32 {
    let yz = |p: Vec3| vec2(p.y, p.z);
    let zx = |p: Vec3| vec2(p.z, p.x);
    let xy = |p: Vec3| vec2(p.x, p.y);
    let s = sign(cross2(yz(a), yz(b), yz(c), yz(d)));
    if s != 0 {
        return s;
    }
    let s = sign(cross2(zx(a), zx(b), zx(c), zx(d)));
    if s != 0 {
        return s;
    }
    sign(cross2(xy(a), xy(b), xy(c), xy(d)))
}

/// Is p above the triangle (1) or below (-1)? `moved` is 1 if p takes the endlessly small step, -1 if the triangle does.
/// 0 only for a triangle without area.
#[inline]
pub fn above(t: &[Vec3; 3], p: Vec3, moved: i32) -> i32 {
    let s = sign(orient3d(t[0], t[1], t[2], p));
    if s != 0 { s } else { moved * first_part(t[0], t[1], t[0], t[2]) }
}

/// Does the line c d pass the line a b on one side (1) or the other (-1)? `moved` is 1 if a b takes the small step.
#[inline]
fn passes(a: Vec3, b: Vec3, c: Vec3, d: Vec3, moved: i32) -> i32 {
    let s = sign(orient3d(a, b, c, d));
    if s != 0 { s } else { moved * first_part(a, b, c, d) }
}

/// A side of one solid that goes through a triangle of the other: which solid the side is from (0 or 1), the side (the lower
/// one of the two twins), and the triangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Hit(u64);

impl Hit {
    #[inline]
    fn new(of: usize, side: u32, triangle: u32) -> Hit {
        Hit((of as u64) << 62 | (side as u64) << 30 | triangle as u64)
    }
    #[inline]
    pub fn of(self) -> usize {
        (self.0 >> 62) as usize
    }
    #[inline]
    pub fn side(self) -> u32 {
        (self.0 >> 30) as u32
    }
    #[inline]
    pub fn triangle(self) -> u32 {
        self.0 as u32 & 0x3fff_ffff
    }
}

/// The piece of crossing line of triangle a (solid 0) and triangle b (solid 1). Seen along `normal a x normal b` it runs from
/// `start` to `end`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Seam {
    pub a: u32,
    pub b: u32,
    pub start: Hit,
    pub end: Hit,
}

/// Everything about how two solids lie to each other.
pub struct Meeting<'a> {
    pub solids: [&'a Body; 2],
    /// Positions on which all decisions are based: one solid is grown or shrunk by a hair.
    pub pos: [Cow<'a, [Vec3]>; 2],
    moved: usize,
    pub seams: Vec<Seam>,
    /// All hits, sorted: solid 0 first, then by side.
    pub hits: Vec<Hit>,
    /// Per hit: does the side go into the other solid (1) or out of it (-1)?
    pub into: Vec<i8>,
    /// Per hit: how far along the side, 0 to 1.
    pub along: Vec<f64>,
    winding: [Windings; 2],
    pub hair: f64,
    /// Where triangles of both solids lie on each other or nearly so. A wall without thickness could stay there.
    pub touching: Vec<Box3>,
}

/// How often the other solid winds around each corner.
#[derive(Default)]
struct Windings {
    /// Empty if all corners have the same number.
    each: Vec<i32>,
    all: i32,
    simple: bool,
}

impl Body {
    /// How often the surface winds around p: 0 outside, 1 inside. Exact; on the surface itself it is one of the two.
    pub fn winding(&self, p: Vec3) -> i32 {
        ray(self.bounds.0, p).map_or(0, |q| {
            let mut w = 0;
            self.bvh().near_box(&Box3 { min: p.min(q), max: p.max(q) }, |t| w += through(p, q, &self.corners(t), 1));
            w
        })
    }
}

/// From p straight out of the box, the shortest way. `None` if p is outside already.
fn ray(b: Box3, p: Vec3) -> Option<Vec3> {
    if !b.contains(p) {
        return None;
    }
    let far = b.size().largest() + 1.0;
    let ways = [
        (p.x - b.min.x, vec3(b.min.x - far, p.y, p.z)),
        (b.max.x - p.x, vec3(b.max.x + far, p.y, p.z)),
        (p.y - b.min.y, vec3(p.x, b.min.y - far, p.z)),
        (b.max.y - p.y, vec3(p.x, b.max.y + far, p.z)),
        (p.z - b.min.z, vec3(p.x, p.y, b.min.z - far)),
        (b.max.z - p.z, vec3(p.x, p.y, b.max.z + far)),
    ];
    Some(ways.iter().fold(ways[0], |a, b| if b.0 < a.0 { *b } else { a }).1)
}

/// 1 if the way from p to q leaves through this triangle, -1 if it enters, 0 if it misses.
pub fn through(p: Vec3, q: Vec3, c: &[Vec3; 3], moved: i32) -> i32 {
    let (s, e) = (above(c, p, moved), above(c, q, moved));
    if s == e {
        return 0;
    }
    let w = passes(p, q, c[0], c[1], moved);
    if w != 0 && w == passes(p, q, c[1], c[2], moved) && w == passes(p, q, c[2], c[0], moved) { e } else { 0 }
}

impl<'a> Meeting<'a> {
    /// `grow`: 1 to grow solid `moved`, -1 to shrink it. `hair` must be larger than the rounding errors in both solids.
    pub fn new(a: &'a Body, b: &'a Body, moved: usize, grow: f64, hair_size: f64, job: &Job) -> Result<Meeting<'a>> {
        let mut m = Meeting {
            solids: [a, b],
            pos: [Cow::Borrowed(&a.pos), Cow::Borrowed(&b.pos)],
            moved,
            seams: Vec::new(),
            hits: Vec::new(),
            into: Vec::new(),
            along: Vec::new(),
            winding: [Windings::default(), Windings::default()],
            hair: hair_size,
            touching: Vec::new(),
        };
        job.check()?;
        m.find_seams(grow, job)?;
        lap("seams");
        m.sort_hits()?;
        job.check()?;
        lap("hits");
        let (w0, w1) = rayon::join(|| m.windings(0), || m.windings(1));
        m.winding = [w0, w1];
        lap("windings");
        Ok(m)
    }

    #[inline]
    pub fn corners(&self, of: usize, t: u32) -> [Vec3; 3] {
        self.solids[of].tri[t as usize].map(|v| self.pos[of][v as usize])
    }
    /// 1 if things of solid `of` take the endlessly small step, seen from the other solid; else -1.
    #[inline]
    fn step(&self, of: usize) -> i32 {
        if self.moved == of { 1 } else { -1 }
    }

    fn find_seams(&mut self, grow: f64, job: &Job) -> Result<()> {
        let [a, b] = self.solids;
        if a.tri.is_empty() || b.tri.is_empty() {
            return Ok(());
        }
        // Wide enough to see faces that are nearly on each other: 1.5 times the tolerance, a hair is 1/16 of it.
        let reach = 24.0 * self.hair;
        let margin = self.margin().max(reach);
        if !a.bounds.0.grown(margin).touches(&b.bounds.0) {
            return Ok(());
        }
        let most = (job.limits().bytes / 64).min(job.limits().triangles.saturating_mul(4));
        // Always the trees of the space both share, never one that happens to be there: which corners are moved by a hair depends on their leaves.
        let shared = a.bounds.0.grown(2.0 * margin).shared(&b.bounds.0.grown(2.0 * margin));
        let (ta, tb) = (&a.near(&shared), &b.near(&shared));
        let near = ta.pairs(tb, margin, most, job, |x, y, out| out.push((x, y)))?;
        lap("near");
        // Only corners near the other solid are moved. The others stay; that is a closed mesh as well.
        let of = self.moved;
        let (body, tree) = if of == 0 { (a, ta) } else { (b, tb) };
        let first = body.first_sides();
        let mut seen = (vec![false; body.tri.len().div_ceil(4)], vec![false; body.pos.len()]);
        let mut corners: Vec<u32> = Vec::new();
        for p in &near {
            let leaf = if of == 0 { p.0 } else { p.1 };
            if std::mem::replace(&mut seen.0[leaf as usize], true) {
                continue;
            }
            for &v in tree.triangles(leaf).iter().flat_map(|&t| &body.tri[t as usize]) {
                if !std::mem::replace(&mut seen.1[v as usize], true) {
                    corners.push(v);
                }
            }
        }
        lap("near corners");
        let by = self.hair * grow;
        let places = par::make_slow(corners.len(), |i| hair(body, first[corners[i] as usize], by));
        lap("hair");
        let mut pos = body.pos.clone();
        for (&v, p) in corners.iter().zip(places) {
            pos[v as usize] = p;
        }
        self.pos[of] = Cow::Owned(pos);
        lap("hair places");
        job.check()?;
        let this = &*self;
        let step = 256;
        let some = |c: usize| {
            let (mut out, mut touching) = (Vec::new(), Vec::new());
            for &(x, y) in &near[c * step..((c + 1) * step).min(near.len())] {
                // Only triangles that reach into the space both leaves share can meet.
                let both = ta.shared(x, tb, y, margin);
                let inside = |of: usize, t: u32| {
                    let c = this.corners(of, t);
                    let b = Box3::of(c).grown(margin);
                    b.touches(&both).then_some((t, c, b))
                };
                for (t, p, pb) in ta.triangles(x).iter().filter_map(|&t| inside(0, t)) {
                    for (u, q, qb) in tb.triangles(y).iter().filter_map(|&u| inside(1, u)) {
                        if !pb.touches(&qb) {
                            continue;
                        }
                        out.extend(this.cross(t, u, &p, &q));
                        touching.extend(contact(&p, &q, reach, 3.0 * reach));
                    }
                }
            }
            (out, touching)
        };
        let (parts, touching): (Vec<Vec<Seam>>, Vec<Vec<Box3>>) = if near.len() < 4 * step {
            (0..near.len().div_ceil(step)).map(some).unzip()
        } else {
            (0..near.len().div_ceil(step)).into_par_iter().map(some).unzip()
        };
        self.touching = touching.concat();
        let mut seams = par::concat(&parts);
        // The tree gives them in its own order; by triangles is better for everything that follows.
        par::sort(&mut seams);
        self.seams = seams;
        Ok(())
    }

    #[inline]
    fn margin(&self) -> f64 {
        self.hair * LONGEST * 1.001
    }

    /// The crossing of two triangles.
    #[inline]
    fn cross(&self, t: u32, u: u32, p: &[Vec3; 3], q: &[Vec3; 3]) -> Option<Seam> {
        let (sa, sb) = (self.step(0), self.step(1));
        let p_side = [above(q, p[0], sa), above(q, p[1], sa), above(q, p[2], sa)];
        if p_side[0] != 0 && p_side[0] == p_side[1] && p_side[1] == p_side[2] {
            return None;
        }
        let q_side = [above(p, q[0], sb), above(p, q[1], sb), above(p, q[2], sb)];
        if q_side[0] != 0 && q_side[0] == q_side[1] && q_side[1] == q_side[2] {
            return None;
        }
        let mut known = [[0i32; 3]; 3];
        let mut lines = |i: usize, j: usize| {
            if known[i][j] == 0 {
                known[i][j] = passes(p[i], p[(i + 1) % 3], q[j], q[(j + 1) % 3], sa);
            }
            known[i][j]
        };
        let (mut start, mut end) = (None, None);
        for i in 0..3 {
            let (s0, s1) = (p_side[i], p_side[(i + 1) % 3]);
            if s0 != s1 {
                let w = lines(i, 0);
                if w != 0 && w == lines(i, 1) && w == lines(i, 2) {
                    let h = 3 * t + i as u32;
                    let hit = Hit::new(0, h.min(self.solids[0].twin[h as usize]), u);
                    // From inside to outside: here the seam starts.
                    if s0 < 0 { start = Some(hit) } else { end = Some(hit) }
                }
            }
        }
        for j in 0..3 {
            let (s0, s1) = (q_side[j], q_side[(j + 1) % 3]);
            if s0 != s1 {
                let w = lines(0, j);
                if w != 0 && w == lines(1, j) && w == lines(2, j) {
                    let h = 3 * u + j as u32;
                    let hit = Hit::new(1, h.min(self.solids[1].twin[h as usize]), t);
                    if s0 > 0 { start = Some(hit) } else { end = Some(hit) }
                }
            }
        }
        match (start, end) {
            (Some(start), Some(end)) => Some(Seam { a: t, b: u, start, end }),
            (None, None) => None,
            _ => {
                debug_assert!(false, "a seam with one end: {p:?} {q:?} {p_side:?} {q_side:?}");
                None
            }
        }
    }

    fn sort_hits(&mut self) -> Result<()> {
        let n = self.seams.len();
        let mut hits: Vec<Hit> = par::make(2 * n, |i| if i % 2 == 0 { self.seams[i / 2].start } else { self.seams[i / 2].end });
        par::sort(&mut hits);
        // Every hit is seen from both triangles at its side, so it must be there exactly twice.
        if hits.chunks(2).any(|c| c.len() != 2 || c[0] != c[1]) {
            return Err(Error::internal("the crossing lines do not close"));
        }
        self.hits = hits.into_iter().step_by(2).collect();
        let (mut into, mut along) = (Vec::with_capacity(n), Vec::with_capacity(n));
        let both: Vec<(i8, f64)> = par::make(self.hits.len(), |i| {
            let h = self.hits[i];
            let of = h.of();
            let b = self.solids[of];
            let (p, q) = (self.pos[of][b.from(h.side()) as usize], self.pos[of][b.to(h.side()) as usize]);
            let t = self.corners(1 - of, h.triangle());
            let s = above(&t, p, self.step(of));
            let (d0, d1) = (orient3d(t[0], t[1], t[2], p).abs(), orient3d(t[0], t[1], t[2], q).abs());
            (s as i8, if d0 + d1 > 0.0 { d0 / (d0 + d1) } else { 0.5 })
        });
        for (s, x) in both {
            into.push(s);
            along.push(x);
        }
        self.into = into;
        self.along = along;
        Ok(())
    }

    /// Positions in `hits` of the hits on this side (given as the lower one of the twins).
    pub fn on_side(&self, of: usize, side: u32) -> std::ops::Range<usize> {
        let lo = self.hits.partition_point(|h| *h < Hit::new(of, side, 0));
        let hi = lo + self.hits[lo..].partition_point(|h| *h < Hit::new(of, side + 1, 0));
        lo..hi
    }
    pub fn number(&self, h: Hit) -> u32 {
        self.hits.partition_point(|x| *x < h) as u32
    }

    /// How often the other solid winds around the corner `v` of solid `of`.
    fn winding_at(&self, of: usize, v: u32) -> i32 {
        let other = self.solids[1 - of];
        let p = self.pos[of][v as usize];
        let margin = self.margin();
        let Some(q) = ray(other.bounds.0.grown(margin), p) else { return 0 };
        let mut w = 0;
        let way = Box3 { min: p.min(q), max: p.max(q) }.grown(margin);
        let mut count = |t: u32| w += through(p, q, &self.corners(1 - of, t), self.step(of));
        // A sum, in any order the same: without a tree all are looked through, which is quicker than making one for a few questions.
        if let Some(tree) = other.bvh.get() {
            tree.near_box(&way, count);
        } else {
            other.reaching_into(&way).into_iter().for_each(&mut count);
        }
        w
    }

    /// How often the other solid winds around the corner v of solid `of`: 0 outside, 1 inside.
    #[inline]
    pub fn winding(&self, of: usize, v: u32) -> i32 {
        let w = &self.winding[of];
        if w.each.is_empty() { w.all } else { w.each[v as usize] }
    }
    /// If the winding is 0 or 1 everywhere, as it should be for a solid that does not run into itself.
    pub fn is_simple(&self, of: usize) -> bool {
        self.winding[of].simple
    }

    fn windings(&self, of: usize) -> Windings {
        let b = self.solids[of];
        let range =
            self.hits.partition_point(|h| *h < Hit::new(of, 0, 0))..self.hits.partition_point(|h| *h < Hit::new(of + 1, 0, 0));
        // Sides with hits, and the change along them.
        let mut change: Vec<(u32, i32)> = Vec::new();
        for i in range {
            let side = self.hits[i].side();
            match change.last_mut() {
                Some(l) if l.0 == side => l.1 += self.into[i] as i32,
                _ => change.push((side, self.into[i] as i32)),
            }
        }
        let mut crossed: Vec<u32> = change.iter().flat_map(|c| [c.0 / 3, b.twin[c.0 as usize] / 3]).collect();
        crossed.sort_unstable();
        crossed.dedup();
        // Corners joined by sides without hits.
        let whole = |t: usize, join: &mut dyn FnMut(u32, u32)| {
            let [p, q, r] = b.tri[t];
            join(p, q);
            join(p, r);
        };
        let parts = |t: usize, join: &mut dyn FnMut(u32, u32)| {
            for h in 3 * t as u32..3 * t as u32 + 3 {
                if change.binary_search_by_key(&h.min(b.twin[h as usize]), |c| c.0).is_err() {
                    join(b.from(h), b.to(h));
                }
            }
        };
        // The triangles from one crossed one to the next.
        let run = |from: usize, to: usize, join: &mut dyn FnMut(u32, u32)| {
            let mut next = crossed.partition_point(|&t| (t as usize) < from);
            let mut t = from;
            while t < to {
                let stop = crossed.get(next).map_or(to, |&c| (c as usize).min(to));
                (t..stop).for_each(|t| whole(t, join));
                if stop < to {
                    parts(stop, join);
                    next += 1;
                }
                t = stop + 1;
            }
        };
        let n = b.tri.len();
        let leader = if n < 4 * par::SMALL {
            let mut g = Groups::new(b.pos.len());
            run(0, n, &mut |a, b| {
                g.join(a, b);
            });
            (0..b.pos.len() as u32).map(|v| g.find(v)).collect()
        } else {
            let g = SharedGroups::new(b.pos.len());
            let step = 16_384;
            (0..n.div_ceil(step)).into_par_iter().for_each(|c| run(c * step, ((c + 1) * step).min(n), &mut |a, b| g.join(a, b)));
            g.settled()
        };
        // One group is asked with a ray; from it, the changes along the sides with hits lead to the others.
        let groups = par::which(leader.len(), |v| leader[v] == v as u32);
        if let [v] = groups[..] {
            let all = self.winding_at(of, v);
            return Windings { each: Vec::new(), all, simple: (0..=1).contains(&all) };
        }
        if groups.len() > 16 {
            self.solids[1 - of].bvh();
        }
        let mut steps: HashMap<u32, Vec<(u32, i32)>> = HashMap::new();
        for &(h, d) in &change {
            let (p, q) = (leader[b.from(h) as usize], leader[b.to(h) as usize]);
            if p != q {
                steps.entry(p).or_default().push((q, d));
                steps.entry(q).or_default().push((p, -d));
            }
        }
        let mut value: HashMap<u32, i32> = HashMap::with_capacity(groups.len());
        let mut stack = Vec::new();
        for &g in &groups {
            if value.contains_key(&g) {
                continue;
            }
            value.insert(g, self.winding_at(of, g));
            stack.push(g);
            while let Some(p) = stack.pop() {
                let w = value[&p];
                for &(q, d) in steps.get(&p).map_or(&[][..], Vec::as_slice) {
                    if let std::collections::hash_map::Entry::Vacant(e) = value.entry(q) {
                        e.insert(w + d);
                        stack.push(q);
                    } else {
                        debug_assert_eq!(value[&q], w + d, "windings do not fit together");
                    }
                }
            }
        }
        let mut each = vec![0; leader.len()];
        for (&g, &w) in &value {
            each[g as usize] = w;
        }
        // Leaders first, then everybody from their leader.
        let of_leader = each;
        let each = par::make(leader.len(), |v| of_leader[leader[v] as usize]);
        Windings { each, all: 0, simple: value.values().all(|w| (0..=1).contains(w)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    /// The decisions for exact ties must be those of a real, tiny step.
    #[test]
    fn ties_are_decided_like_a_real_step() {
        let mut r = Rng::new(21);
        // Powers of two, so that the moved corners are exact.
        let step = vec3(1.0 / 1024.0, 1.0 / 1048576.0, 1.0 / 1073741824.0);
        let mut ties = 0;
        for _ in 0..300_000 {
            let mut p = || vec3(r.below(3) as f64, r.below(3) as f64, r.below(3) as f64);
            let (a, b, c, d) = (p(), p(), p(), p());
            if orient3d(a, b, c, d) != 0.0 {
                continue;
            }
            ties += 1;
            let t = [a, b, c];
            assert_eq!(above(&t, d, 1), sign(orient3d(a, b, c, d + step)));
            assert_eq!(above(&t, d, -1), sign(orient3d(a + step, b + step, c + step, d)));
            assert_eq!(passes(a, b, c, d, 1), sign(orient3d(a + step, b + step, c, d)));
            assert_eq!(passes(a, b, c, d, -1), sign(orient3d(a, b, c + step, d + step)));
        }
        assert!(ties > 30_000);
    }
}
