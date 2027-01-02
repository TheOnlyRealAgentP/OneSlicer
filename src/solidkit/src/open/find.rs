//! What was this mesh made of? Finds flat faces, cylinders, cones, spheres and rings in a mesh of free-form triangles.
//!
//! The corners of a mesh that came from a design program lie on the exact surfaces, the triangles do not. So surfaces are
//! judged by corners: a triangle belongs to a surface if its three corners lie on it within the tolerance and it looks about
//! the same way. Round faces are looked for first, from small groups of neighbors: a guess from corners with their average
//! normals, then a fit to the corners alone, then growing as far as it goes, and fitting again. The rest is tried for planes.
//!
//! Rules, so that nothing silly is found:
//! - Round is only what has at least `ROUND` facets per full turn (a nut trap with 6 sides is a nut trap), shows at least
//!   three facets, and whose facets turn evenly.
//! - A flat face needs two triangles or more, unless nearly everything around was recognized as well, and a part of the
//!   surface that is worth it.
//! - Pieces of a sculpture are no faces: where many round and flat pieces hang together over slight kinks and zigzag borders, they
//!   become one free form again (`melt`). Large flat faces, holes and pins in it stay.
//! - If less than a third of the surface is recognized in the end, the model is a free form and stays one.
//!
//! Known methods that helped: growing from fitted seeds after P. Benko, R. Martin, T. Varady, "Algorithms for reverse
//! engineering boundary representation models", 2001; checking by consensus after R. Schnabel, R. Wahl, R. Klein,
//! "Efficient RANSAC for Point-Cloud Shape Detection", 2007.

use super::fit::{guesses, plane, refine};
use super::known::{Known, tables};
use super::{Reason, Report};
use crate::body::{Body, Patch, Raw, Solid, next, prev};
use crate::error::Result;
use crate::geom::{Vec3, vec3};
use crate::job::{Job, Stage};
use crate::surface::{Kind, Surface};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};

const NONE: u32 = u32::MAX;
/// Fewer sides than this per full turn are flat faces, not a circle.
const ROUND: f64 = 10.0;
/// Places tried at the same time.
const BATCH: usize = 128;
/// That many triangles are enough to compare guesses; only the winner grows to its full size.
const ENOUGH: usize = 400;
/// Guesses that reach this many go into a race, of which so many run the whole way.
const SOME: usize = 32;
const RACE: usize = 2;
/// How often a face is fitted again while it grows. A short arc of a fine circle tells its radius only roughly, so the first steps
/// are small.
const ROUNDS: usize = 40;
/// Flat faces and cylinders with a larger share of the surface are never taken for a piece of a sculpture.
const USEFUL: f64 = 0.002;
/// So many pieces with kinks between them make a sculpture.
const PIECES: usize = 32;
/// Models with more places to try than this are checked for sculptures on the way.
const LARGE: usize = 20_000;
/// With so many places to begin at it is a scan or a figure, unless real faces turn up.
const FIGURE: usize = 300_000;
/// A sculpture goes on over sides that turn by less: the cosine of 15 degrees.
const EVEN: f64 = 0.965_925_8;
/// A kink: the cosines of 25 and 1.5 degrees.
const KINK: (f64, f64) = (0.906_307_8, 0.999_657_3);
/// So many places are looked at ahead for flat faces.
const AHEAD: usize = 4096;
/// Surface, its triangles, largest distance of a corner.
type Found = (Surface, Vec<u32>, f64);
/// What a place gave before its turn came, and which triangles had a part in it for a while.
type Early = (Option<Found>, Vec<u32>);
/// How much it explains, how far the middles of its sides lie beside it, and the face.
type Best = (f64, f64, Surface, Vec<u32>, f64);

/// Simple shapes win over complicated ones that explain only a little more.
fn simple(s: &Surface) -> f64 {
    match s.kind() {
        Kind::Cylinder => 1.25,
        Kind::Sphere => 1.2,
        Kind::Cone => 1.1,
        _ => 1.0,
    }
}

struct Finder<'a> {
    b: &'a Body,
    normal: Vec<Vec3>,
    area: Vec<f64>,
    /// The longest side of each triangle.
    long: Vec<f64>,
    total: f64,
    /// Which found face each triangle belongs to.
    of: Vec<u32>,
    found: Vec<(Surface, Vec<u32>, f64)>,
    /// How far corners may lie from their surface.
    noise: f64,
    /// Axes of the round faces found so far, the latest ones.
    axes: Vec<(Vec3, Vec3)>,
    /// For triangles in large areas that are exactly flat: which one.
    level: Vec<u32>,
    /// The outermost corners of these areas in six directions, and six others from all over them.
    levels: Vec<[Vec3; 12]>,
    /// Triangles that were in pieces of a sculpture.
    sculpted: Vec<u32>,
}

impl Finder<'_> {
    /// Takes a face in, with the crumbs around it. Where a model was cut by a program that knows only triangles, the corners at
    /// the cut lie on the facets, not on the round surface: up to the height of a facet too far inside.
    fn take(&mut self, s: Surface, mut list: Vec<u32>, far: f64) {
        let k = self.found.len() as u32;
        let mid = |t: u32| {
            let c = self.b.corners(t);
            (c[0] + c[1] + c[2]) / 3.0
        };
        if !matches!(s, Surface::Plane { .. }) {
            let deep = list.iter().map(|&t| s.distance(mid(t))).fold(0.0, f64::max) * 1.6 + self.noise;
            let sign =
                list.first().and_then(|&t| Some(s.normal_at(mid(t))?.dot(self.normal[t as usize]).signum())).unwrap_or(1.0);
            let more = self.grow(&list, usize::MAX, |t| {
                let thin = self.area[t as usize] < 4.0 * deep * self.longest(t);
                self.b.corners(t).iter().all(|&p| s.distance(p) <= deep)
                    && !self.turns_far(&s, t)
                    && !self.is_level(&s, t)
                    && s.normal_at(mid(t)).is_some_and(|m| m.dot(self.normal[t as usize]) * sign > if thin { 0.5 } else { 0.9 })
            });
            list = more;
        }
        list.iter().for_each(|&t| self.of[t as usize] = k);
        if let Surface::Cylinder { origin: o, axis: a, .. }
        | Surface::Cone { apex: o, axis: a, .. }
        | Surface::Torus { center: o, axis: a, .. } = s
        {
            let new = |x: &(Vec3, Vec3)| {
                let d = o - x.0;
                x.1.cross(a).length() > 1e-3 || (d - x.1 * d.dot(x.1)).length() > 10.0 * self.noise
            };
            if self.axes.iter().all(new) {
                self.axes.push((o, a));
                if self.axes.len() > 6 {
                    self.axes.remove(0);
                }
            }
        }
        self.found.push((s, list, far));
    }

    /// Small round faces that were found first and really belong to a larger one next to them.
    fn swallow(&mut self) {
        let size = |f: &Self, k: usize| f.found[k].1.iter().map(|&t| f.area[t as usize]).sum::<f64>();
        let mut order: Vec<(f64, usize)> = (0..self.found.len()).map(|k| (size(self, k), k)).collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut sizes: Vec<f64> = (0..self.found.len()).map(|k| size(self, k)).collect();
        // Which small face was asked last by which large one: a pair needs a new answer only when the large one has grown.
        let mut asked = vec![usize::MAX; self.found.len()];
        let mut now = 0;
        for &(_, k) in &order {
            now += 1;
            let mut deep: Option<f64> = None;
            let mut j = 0;
            while j < self.found[k].1.len() {
                let t = self.found[k].1[j];
                j += 1;
                for u in self.neighbors(t) {
                    let o = self.of[u as usize] as usize;
                    if o == NONE as usize || o == k || asked[o] == now || self.found[o].1.is_empty() || sizes[o] > 0.5 * sizes[k]
                    {
                        continue;
                    }
                    asked[o] = now;
                    let s = &self.found[k].0;
                    let near = *deep.get_or_insert_with(|| {
                        let far = |&t: &u32| {
                            let c = self.b.corners(t);
                            s.distance((c[0] + c[1] + c[2]) / 3.0)
                        };
                        let deep = self.found[k].1.iter().take(500).map(far).fold(0.0, f64::max);
                        (1.6 * deep).min(20.0 * self.noise) + self.noise
                    });
                    let fits = self.found[o].1.iter().filter(|&&t| {
                        let c = self.b.corners(t);
                        c.iter().all(|&p| s.distance(p) <= near)
                            && !self.turns_far(s, t)
                            && !self.is_level(s, t)
                            && s.normal_at((c[0] + c[1] + c[2]) / 3.0).is_some_and(|m| m.dot(self.normal[t as usize]).abs() > 0.8)
                    });
                    if fits.count() * 10 >= self.found[o].1.len() * 9 {
                        let l = std::mem::take(&mut self.found[o].1);
                        l.iter().for_each(|&t| self.of[t as usize] = k as u32);
                        self.found[k].1.extend(l);
                        sizes[k] = size(self, k);
                        now += 1;
                        deep = None;
                    }
                }
            }
        }
    }

    /// Sculpted surfaces fall into many small pieces of rings, cylinders and planes. Each of them fits within the tolerance, but
    /// their borders give them away: two of them meet in a slight kink that nobody drew, or along a zigzag line, where the one
    /// just happened to stop fitting. Real faces meet at an edge, or go over into each other along a clean line. Where many such
    /// pieces hang together, they become one free form again.
    /// Large flat faces and cylinders stay if half of their border is sound: they can be worked with. Returns whether anything
    /// changed.
    fn melt(&mut self) -> bool {
        let size: Vec<f64> = self.found.iter().map(|x| x.1.iter().map(|&t| self.area[t as usize]).sum()).collect();
        let up = |f: &Self, t: u32, p: Vec3| {
            let own = f.normal[t as usize];
            match f.of[t as usize] {
                NONE => own,
                k => f.found[k as usize].0.normal_at(p).map_or(own, |n| if n.dot(own) < 0.0 { -n } else { n }),
            }
        };
        let place = |h: u32| (self.b.pos[self.b.from(h) as usize], self.b.pos[self.b.to(h) as usize]);
        // For each side of a triangle: 0 inside of a face, 1 at an edge, 2 where faces go over into each other, 3 a kink.
        let kind: Vec<u8> = (0..self.b.twin.len() as u32)
            .into_par_iter()
            .with_min_len(4096)
            .map(|h| {
                let (t, u) = (h / 3, self.b.twin[h as usize] / 3);
                let (k, o) = (self.of[t as usize], self.of[u as usize]);
                if k == o || k == NONE {
                    return 0;
                }
                let (p, q) = place(h);
                let c = up(self, t, p.lerp(q, 0.5)).dot(up(self, u, p.lerp(q, 0.5)));
                match c {
                    c if c < KINK.0 => 1,
                    // What was not recognized has only the directions of its triangles, which are never quite even.
                    c if o == NONE || c > KINK.1 => 2,
                    _ => 3,
                }
            })
            .collect();
        let n = self.found.len();
        // Length of the whole border, of what is odd about it, and the neighbors there.
        let mut all = vec![0.0; n];
        let mut odd: Vec<Vec<(u32, f64)>> = vec![Vec::new(); n];
        let mut zigzag = vec![false; kind.len()];
        let (mut ragged, mut turns) = (vec![0.0; n], vec![0u32; n]);
        for h in (0..kind.len() as u32).filter(|&h| kind[h as usize] > 1) {
            // The next side along the border.
            let k = self.of[h as usize / 3];
            let mut g = next(h);
            while self.of[self.b.twin[g as usize] as usize / 3] == k {
                g = next(self.b.twin[g as usize]);
            }
            let ((p, q), (r, s)) = (place(h), place(g));
            if kind[g as usize] > 1 && (q - p).unit().dot((s - r).unit()) < KINK.0 {
                (zigzag[h as usize], zigzag[g as usize]) = (true, true);
                turns[k as usize] += 1;
            }
        }
        for h in (0..kind.len()).filter(|&h| kind[h] > 0) {
            let k = self.of[h / 3] as usize;
            let (p, q) = place(h as u32);
            all[k] += p.distance(q);
            if zigzag[h] {
                ragged[k] += p.distance(q);
            }
            if kind[h] == 3 || zigzag[h] {
                odd[k].push((self.of[self.b.twin[h] as usize / 3], p.distance(q)));
            }
        }
        // What goes most of the way around an axis is a hole or a pin: its directions add up to nearly nothing.
        let around = |k: usize| {
            let sum = self.found[k].1.iter().fold(Vec3::ZERO, |s, &t| s + self.normal[t as usize] * self.area[t as usize]);
            sum.length() < 0.35 * size[k]
        };
        let flat = |k: usize| matches!(self.found[k].0, Surface::Plane { .. });
        // Specks in the middle of a sculpture belong to it, however their borders look, and so do round pieces that it
        // surrounds, alone or together with others of their kind. Many specks in a part of which little else was recognized are a sculpture, too.
        let small = |k: usize| size[k] < 0.15 * USEFUL * self.total;
        let mut lone = vec![0.0; n];
        for h in (0..kind.len()).filter(|&h| kind[h] > 1 && self.of[self.b.twin[h] as usize / 3] == NONE) {
            let (p, q) = place(h as u32);
            lone[self.of[h / 3] as usize] += p.distance(q);
        }
        let sculpture = !self.sculpted.is_empty()
            || ((0..n).filter(|&k| !small(k)).map(|k| size[k]).sum::<f64>() < 0.5 * self.total
                && (0..n).filter(|&k| small(k) && lone[k] > 0.6 * all[k]).count() >= PIECES);
        if sculpture {
            let round: Vec<bool> = (0..n).map(|k| size[k] < 5.0 * USEFUL * self.total && !flat(k) && !around(k)).collect();
            let mut inside = vec![0.0; n];
            let mut beside: Vec<Vec<(u32, f64)>> = vec![Vec::new(); n];
            for h in (0..kind.len()).filter(|&h| kind[h] > 1) {
                let (k, o) = (self.of[h / 3] as usize, self.of[self.b.twin[h] as usize / 3]);
                let (p, q) = place(h as u32);
                if o == NONE || (round[k] && round[o as usize]) {
                    inside[k] += p.distance(q);
                    beside[k].push((o, p.distance(q)));
                }
            }
            for (k, l) in beside.into_iter().enumerate() {
                let speck = small(k) && lone[k] > 0.6 * all[k];
                if speck || (round[k] && inside[k] > 0.9 * all[k]) {
                    odd[k] = l;
                }
            }
        }
        let piece: Vec<bool> = (0..n)
            .map(|k| {
                let odd = odd[k].iter().map(|x| x.1).sum::<f64>();
                let flat = flat(k);
                let straight = matches!(self.found[k].0, Surface::Cylinder { .. } | Surface::Cone { .. });
                let large = size[k] / self.total;
                let bad = match () {
                    _ if (flat && large > 3.0 * USEFUL) || (straight && around(k)) => false,
                    // Coarse roundings have kinks as well, but clean ones, and the flat faces between them are real.
                    // A few corners are no zigzag.
                    _ if flat && large > USEFUL => turns[k] > 12 && ragged[k] > 0.6 * all[k],
                    _ if straight && large > USEFUL => odd > 0.6 * all[k],
                    _ => odd > 0.3 * all[k],
                };
                !self.found[k].1.is_empty() && bad
            })
            .collect();
        let mut g = crate::par::Groups::new(n);
        let mut free = vec![false; n];
        for k in (0..n).filter(|&k| piece[k]) {
            for &(o, _) in &odd[k] {
                if o == NONE {
                    free[k] = true;
                } else if piece[o as usize] {
                    g.join(k as u32, o);
                }
            }
        }
        let mut count: HashMap<u32, (usize, bool, [f64; 6])> = HashMap::new();
        for k in (0..n).filter(|&k| piece[k]) {
            let c = count.entry(g.find(k as u32)).or_default();
            c.0 += 1;
            c.1 |= free[k];
            for &t in &self.found[k].1 {
                let (n, a) = (self.normal[t as usize], self.area[t as usize]);
                [n.x * n.x, n.y * n.y, n.z * n.z, n.x * n.y, n.y * n.z, n.z * n.x]
                    .iter()
                    .zip(&mut c.2)
                    .for_each(|(x, s)| *s += x * a);
            }
        }
        // Letters and vases are outlines pulled straight up: many narrow strips with kinks, but all of them look away from one axis.
        // Those stay, as they can be pulled and made hollow. The smallest eigenvalue of the sum of squares tells.
        let upright = |[xx, yy, zz, xy, yz, zx]: [f64; 6]| {
            let all = xx + yy + zz;
            let two = xx * yy + yy * zz + zz * xx - xy * xy - yz * yz - zx * zx;
            let three = xx * (yy * zz - yz * yz) - xy * (xy * zz - yz * zx) + zx * (xy * yz - yy * zx);
            three <= 1e-5 * two * all
        };
        let melts = |c: &(usize, bool, [f64; 6])| (c.0 >= PIECES && !upright(c.2)) || (c.1 && sculpture);
        let gone: Vec<usize> = (0..n).filter(|&k| piece[k] && count.get(&g.find(k as u32)).is_some_and(melts)).collect();
        for &k in &gone {
            for t in std::mem::take(&mut self.found[k].1) {
                self.of[t as usize] = NONE;
                self.sculpted.push(t);
            }
        }
        !gone.is_empty()
    }

    /// Of a sculpture only large flat faces, holes and pins.
    fn keep_useful(&mut self) {
        for k in 0..self.found.len() {
            let list = &self.found[k].1;
            let size: f64 = list.iter().map(|&t| self.area[t as usize]).sum();
            let sum = list.iter().fold(Vec3::ZERO, |s, &t| s + self.normal[t as usize] * self.area[t as usize]);
            let useful = match self.found[k].0 {
                Surface::Plane { .. } => {
                    size > 3.0 * USEFUL * self.total || list.first().is_some_and(|&t| self.level[t as usize] != NONE)
                }
                Surface::Cylinder { .. } => size > 0.5 * USEFUL * self.total && sum.length() < 0.35 * size,
                _ => false,
            };
            if !useful {
                for t in std::mem::take(&mut self.found[k].1) {
                    self.of[t as usize] = NONE;
                }
            }
        }
    }

    /// Marks what goes on smoothly around the melted pieces, up to edges and faces, as not worth another try. Not farther than to
    /// half as much again: a chimney can grow out of a roof without an edge.
    fn flood(&self, tried: &mut [u8]) {
        let mut list = self.sculpted.clone();
        let mut left: f64 = 0.5 * list.iter().map(|&t| self.area[t as usize]).sum::<f64>();
        list.iter().for_each(|&t| tried[t as usize] = u8::MAX);
        let mut i = 0;
        while i < list.len() && left > 0.0 {
            for u in self.neighbors(list[i]) {
                let even = self.normal[u as usize].dot(self.normal[list[i] as usize]) > EVEN;
                if even && self.of[u as usize] == NONE && tried[u as usize] != u8::MAX {
                    tried[u as usize] = u8::MAX;
                    left -= self.area[u as usize];
                    list.push(u);
                }
            }
            i += 1;
        }
    }

    fn neighbors(&self, t: u32) -> [u32; 3] {
        [0, 1, 2].map(|i| self.b.twin[3 * t as usize + i] / 3)
    }

    /// Triangles that hang together with t and pass `ok`.
    /// Stops when there are `most`.
    fn grow(&self, start: &[u32], most: usize, ok: impl Fn(u32) -> bool) -> Vec<u32> {
        tables(|seen, _| self.grow_in(seen, start, most, ok))
    }

    fn grow_in(&self, seen: &mut Known, start: &[u32], most: usize, mut ok: impl FnMut(u32) -> bool) -> Vec<u32> {
        let mut list = start.to_vec();
        list.iter().for_each(|&t| _ = seen.insert(t));
        let mut i = 0;
        while i < list.len() && list.len() < most {
            for u in self.neighbors(list[i]) {
                // Whoever was asked once is not asked again.
                if self.of[u as usize] == NONE && seen.insert(u) && ok(u) {
                    list.push(u);
                }
            }
            i += 1;
        }
        list
    }

    /// Triangles around t that are `near` the surface. Each corner belongs to about six triangles and is measured once.
    fn grow_on(&self, s: &Surface, sign: f64, t: u32, most: usize, noise: f64) -> Vec<u32> {
        tables(|seen, lie| {
            self.grow_in(seen, &[t], most, |u| {
                let mut on = |v: u32| lie.ask(v, || s.distance(self.b.pos[v as usize]) <= noise);
                self.b.tri[u as usize].iter().all(|&v| on(v)) && self.looks_like(s, sign, u)
            })
        })
    }

    fn flat_from(&self, t: u32) -> Option<Found> {
        self.flat_up_to(t, usize::MAX, &mut Vec::new()).unwrap_or(None)
    }

    /// A flat face with fewer than `most` triangles; an error when there are more. `also`: what was part of it for a while. As
    /// long as none of these belongs to another face, the answer stays the same.
    fn flat_up_to(&self, t: u32, most: usize, also: &mut Vec<u32>) -> std::result::Result<Option<Found>, ()> {
        let (mut o, mut n) = (self.b.corners(t)[0], self.normal[t as usize]);
        if n == Vec3::ZERO {
            return Ok(None);
        }
        let mut list = vec![t];
        // The plane of a small triangle is inexact; it is fitted again as the face grows.
        for round in 0..6 {
            let wide = self.noise * if round == 0 { 1.5 } else { 1.0 };
            let more = self.grow(&[t], most, |u| {
                let m = self.normal[u as usize];
                // Thin triangles have wild normals, rounding can even turn them over: their corners decide.
                let thin = self.area[u as usize] < 40.0 * self.noise * self.longest(u);
                (m.dot(n) > 0.9 || thin) && self.b.corners(u).iter().all(|&p| (p - o).dot(n).abs() <= wide)
            });
            if more.len() >= most {
                return Err(());
            }
            let done = more.len() == list.len() && round > 0;
            if round > 0 {
                also.append(&mut list);
            }
            list = more;
            if done || list.len() < 2 {
                break;
            }
            let c = self.corners(&list);
            let points: Vec<Vec3> = c.iter().map(|&v| self.b.pos[v as usize]).collect();
            let Some(new) = plane(&points, n) else { return Ok(None) };
            (o, n) = new;
        }
        let far = self.corners(&list).iter().map(|&v| (self.b.pos[v as usize] - o).dot(n).abs()).fold(0.0, f64::max);
        Ok(Some((Surface::Plane { origin: o, normal: n }, list, far)))
    }

    fn longest(&self, t: u32) -> f64 {
        self.long[t as usize]
    }

    fn corners(&self, list: &[u32]) -> Vec<u32> {
        let all = list.iter().flat_map(|&t| self.b.tri[t as usize]);
        // Each corner comes about six times: sorting the rest takes longer than asking for each whether it was there.
        let mut c: Vec<u32> = tables(|seen, _| all.filter(|&v| seen.insert(v)).collect());
        c.sort_unstable();
        c
    }

    /// A flat face can begin and end on a round one. Its triangles turn farther than those of a circle with ten sides; in a ball
    /// or ring, one that lies across turns in both ways.
    fn turns_far(&self, s: &Surface, t: u32) -> bool {
        // A chord of half the radius turns by 29 degrees.
        let radius = match s {
            Surface::Cylinder { radius, .. } | Surface::Sphere { radius, .. } => *radius,
            Surface::Torus { major, minor, .. } => minor.min((major - minor).abs()),
            _ => 0.0,
        };
        if self.longest(t) < 0.5 * radius {
            return false;
        }
        let c = self.b.corners(t);
        let (least, tip) = match s {
            // The tip of a cone has no direction.
            Surface::Cone { apex, axis, .. } => {
                let wide = c.map(|p| (p - *apex).cross(*axis).length());
                let most = wide.iter().fold(0.0f64, |a, x| a.max(*x));
                (0.766, wide.map(|x| x < 0.05 * most))
            }
            Surface::Cylinder { .. } => (0.766, [false; 3]),
            _ => (0.615, [false; 3]),
        };
        (0..3).any(|i| {
            let j = (i + 1) % 3;
            !tip[i] && !tip[j] && matches!((s.normal_at(c[i]), s.normal_at(c[j])), (Some(a), Some(b)) if a.dot(b) < least)
        })
    }

    /// Does the triangle lie on the round surface?
    fn on(&self, s: &Surface, sign: f64, t: u32) -> bool {
        self.near(s, sign, t, self.noise)
    }
    fn near(&self, s: &Surface, sign: f64, t: u32, noise: f64) -> bool {
        let c = self.b.corners(t);
        c.iter().all(|&p| s.distance(p) <= noise) && self.looks_like(s, sign, t)
    }
    /// A triangle whose corners lie on the surface: does it look the same way, too?
    fn looks_like(&self, s: &Surface, sign: f64, t: u32) -> bool {
        let c = self.b.corners(t);
        if self.turns_far(s, t) || self.is_level(s, t) {
            return false;
        }
        let mid = (c[0] + c[1] + c[2]) / 3.0;
        let n = self.normal[t as usize];
        // Half of the largest facet angle; thin triangles have wild normals.
        s.normal_at(mid).is_some_and(|m| {
            let same = m.dot(n) * sign;
            // But a thin triangle that looks along the axis belongs to the flat face at the end.
            same > 0.8 || (same.abs() > 0.3 && self.area[t as usize] < 40.0 * self.noise * self.longest(t))
        })
    }

    /// Around the foot of a rounding the corners of the flat face lie on the rounding, too, and look the same way. Triangles
    /// between them would count as round, if it were not for the rest of the flat face.
    fn find_levels(&mut self) {
        let b = self.b;
        let least = 0.5 * USEFUL * self.total;
        self.level = vec![NONE; b.tri.len()];
        let mut seeds: Vec<u32> = (0..b.tri.len() as u32).filter(|&t| self.area[t as usize] > 0.001 * least).collect();
        seeds.sort_by(|&x, &y| self.area[y as usize].total_cmp(&self.area[x as usize]).then(x.cmp(&y)));
        let mut seen = vec![false; b.tri.len()];
        let ways = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z];
        for s in seeds {
            if seen[s as usize] {
                continue;
            }
            let (p, n) = (b.corners(s)[0], self.normal[s as usize]);
            seen[s as usize] = true;
            let mut list = vec![s];
            let mut i = 0;
            while i < list.len() {
                for u in self.neighbors(list[i]) {
                    if !seen[u as usize]
                        && self.normal[u as usize].dot(n) > 0.9
                        && b.corners(u).iter().all(|q| (*q - p).dot(n).abs() < 0.1 * self.noise)
                    {
                        seen[u as usize] = true;
                        list.push(u);
                    }
                }
                i += 1;
            }
            if list.len() < 4 || list.iter().map(|&t| self.area[t as usize]).sum::<f64>() < least {
                continue;
            }
            let ends = ways.map(|w| {
                let far = |x: Vec3, y: Vec3| if y.dot(w) > x.dot(w) { y } else { x };
                list.iter().flat_map(|&t| b.corners(t)).fold(p, far)
            });
            list.iter().for_each(|&t| self.level[t as usize] = self.levels.len() as u32);
            let some = |i: usize| b.corners(list[(2 * i + 1) * list.len() / 12])[i % 3];
            self.levels.push(std::array::from_fn(|i| if i < 6 { ends[i] } else { some(i - 6) }));
        }
    }

    /// Does this triangle belong to a flat face that goes on far away from the round surface?
    fn is_level(&self, s: &Surface, t: u32) -> bool {
        let Some(l) = self.levels.get(self.level[t as usize] as usize) else { return false };
        // The facets of a coarse cylinder are flat, too, and holes in them have their corners below the round surface. But the
        // outermost corners of a facet lie on it.
        let own = if matches!(s, Surface::Cylinder { .. } | Surface::Cone { .. }) { &l[..6] } else { &l[..] };
        own.iter().filter(|p| s.distance(**p) > 2.0 * self.noise).count() * 3 > own.len()
    }

    /// Looks for a round face at t, in small groups of neighbors first: they are less likely to reach over the border of the
    /// face. Also returns the last group.
    fn around(&self, t: u32) -> (Option<Found>, Vec<u32>) {
        let mut group = vec![t];
        let mut hit: Option<Found> = None;
        let mut i = 0;
        crate::watch::lap("");
        for want in [8, 24, 60, 160] {
            // A group that lies within the face found so far would only find it again.
            if want < 160 && hit.as_ref().is_some_and(|h| h.1.len() > want) {
                continue;
            }
            while i < group.len() && group.len() < want {
                for u in self.neighbors(group[i]) {
                    let c = self.normal[group[i] as usize].dot(self.normal[u as usize]);
                    if self.of[u as usize] == NONE && c > 0.79 && !group.contains(&u) {
                        group.push(u);
                    }
                }
                i += 1;
            }
            let (r, go_on) = self.round_from(t, &group);
            // A larger group can still find a face that reaches further.
            if let Some(r) = r
                && hit.as_ref().is_none_or(|h| r.1.len() > h.1.len() * 5 / 4)
            {
                hit = Some(r);
            }
            if group.len() < want || !go_on {
                break;
            }
        }
        (hit, group)
    }

    /// Tries the surfaces that fit to the surroundings of t.
    /// The second answer: is it worth trying with a larger group? What does not fit a small group fits no larger one.
    fn round_from(&self, t: u32, around: &[u32]) -> (Option<(Surface, Vec<u32>, f64)>, bool) {
        // Corners with the average normal of the triangles of this group.
        let mut normals: HashMap<u32, Vec3> = HashMap::new();
        for &u in around {
            let v = self.b.tri[u as usize];
            for i in 0..3 {
                let p = v.map(|v| self.b.pos[v as usize]);
                let (x, y) = ((p[(i + 1) % 3] - p[i]).unit(), (p[(i + 2) % 3] - p[i]).unit());
                *normals.entry(v[i]).or_default() += self.normal[u as usize] * libm::acos(x.dot(y).clamp(-1.0, 1.0));
            }
        }
        let mut c: Vec<(u32, Vec3)> = normals.into_iter().collect();
        c.sort_unstable_by_key(|x| x.0);
        let points: Vec<(Vec3, Vec3)> =
            c.iter().map(|x| (self.b.pos[x.0 as usize], x.1.unit())).filter(|x| x.1 != Vec3::ZERO).collect();
        if points.len() < 6 {
            return (None, true);
        }
        let only: Vec<Vec3> = points.iter().map(|x| x.0).collect();
        let mut fitted = false;
        // Strips of flat facets: the side between two of them runs along the axis, and three lines give a circle.
        let mut strips = Vec::new();
        for h in 3 * t..3 * t + 3 {
            let g = self.b.twin[h as usize];
            let c = self.normal[t as usize].dot(self.normal[g as usize / 3]);
            if self.of[g as usize / 3] != NONE || !(0.79..0.999_999_5).contains(&c) {
                continue;
            }
            let p = self.b.pos[self.b.from(h) as usize];
            let a = (self.b.pos[self.b.to(h) as usize] - p).unit();
            let flat = |v: u32| {
                let d = self.b.pos[v as usize] - p;
                d - a * d.dot(a)
            };
            let (u, v) = (flat(self.b.from(prev(h))), flat(self.b.from(prev(g))));
            let n = u.cross(v);
            if n.length2() > 1e-12 * u.length2() * v.length2() {
                let c = (n.cross(u) * v.length2() + v.cross(n) * u.length2()) / (2.0 * n.length2());
                strips.push(Surface::Cylinder { origin: p + c, axis: a, radius: c.length() });
            }
        }
        let mut best: Option<Best> = None;
        let mut large: Vec<Found> = Vec::new();
        let thick = |u: u32| self.area[u as usize] > 10.0 * self.noise * self.longest(u);
        let facet = |&u: &u32| (self.b.corners(u)[0], self.normal[u as usize]);
        let mut facets: Vec<(Vec3, Vec3)> = around.iter().filter(|&&u| thick(u)).map(facet).collect();
        if facets.len() < 4 {
            facets = around.iter().map(facet).collect();
        }
        let n = strips.len();
        // Different guesses often end in the same surface.
        let mut had: Vec<Surface> = Vec::new();
        for (i, g) in strips.into_iter().chain(guesses(&points, &facets, &self.axes)).enumerate() {
            crate::watch::lap("round: other");
            let s = if i < n { Some(g) } else { refine(&g, &only, self.noise) };
            crate::watch::lap("round: refine");
            let Some(s) = s else { continue };
            if (i >= n && only.iter().any(|&p| s.distance(p) > self.noise))
                || self.size_of(&s) > 50.0 * self.b.bounds.0.size().length()
            {
                continue;
            }
            fitted |= i >= n;
            if had.iter().any(|x| nearly_same(x, &s, &only, 0.05 * self.noise)) {
                continue;
            }
            had.push(s.clone());
            crate::watch::lap("round: other");
            let r = self.spread(s, t, SOME);
            crate::watch::lap("round: spread");
            let Some(r) = r else { continue };
            if r.1.len() >= SOME { large.push(r) } else { self.better(self.straight(r), &mut best) }
        }
        // Several guesses go far on a smooth surface. The ones that fit best get to show how far.
        let deep = |x: &Found| {
            self.corners(&x.1).iter().map(|&v| x.0.distance(self.b.pos[v as usize])).sum::<f64>() / simple(&x.0).powi(3)
        };
        let mut order: Vec<(f64, Found)> = large.into_iter().map(|x| (deep(&x), x)).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, (s, ..)) in order.into_iter().take(RACE) {
            let r = self.spread(s, t, ENOUGH);
            crate::watch::lap("round: far");
            if let Some(r) = r {
                self.better(self.straight(r), &mut best);
            }
        }
        // A few corners do not tell yet.
        (best.map(|b| (b.2, b.3, b.4)), fitted || only.len() < 14)
    }

    /// A cone that hardly gets narrower is a cylinder.
    fn straight(&self, r: Found) -> Found {
        let Surface::Cone { apex, axis, half_angle } = r.0 else { return r };
        let heights = r.1.iter().flat_map(|&t| self.b.corners(t)).map(|p| (p - apex).dot(axis));
        let (lo, hi) = heights.fold((f64::INFINITY, f64::NEG_INFINITY), |x, h| (x.0.min(h), x.1.max(h)));
        let slope = libm::tan(half_angle);
        if (hi - lo) * slope > 2.0 * self.noise {
            return r;
        }
        let mid = 0.5 * (lo + hi);
        let s = Surface::Cylinder { origin: apex + axis * mid, axis, radius: (mid * slope).abs() };
        match self.spread(s, r.1[0], usize::MAX) {
            Some(x) if x.1.len() * 20 >= r.1.len() * 19 => x,
            _ => r,
        }
    }

    /// Keeps the better of two faces.
    fn better(&self, (s, list, far): Found, best: &mut Option<Best>) {
        let worth = list.iter().map(|&t| self.area[t as usize]).sum::<f64>() * simple(&s);
        // Two rings of corners lie on a cone, but also on a sphere and on many rings. The sides between them tell: those
        // of a cone lie on it.
        let bend = list
            .iter()
            .flat_map(|&t| {
                let c = self.b.corners(t);
                [(c[0] + c[1]) * 0.5, (c[1] + c[2]) * 0.5, (c[2] + c[0]) * 0.5]
            })
            .map(|p| s.distance(p))
            .sum::<f64>()
            / list.len() as f64;
        let better = match &best {
            None => true,
            Some(b)
                if (worth / b.0 - 1.0).abs() < 0.3
                    && (bend < 0.8 * b.1 - 0.1 * self.noise || b.1 < 0.8 * bend - 0.1 * self.noise) =>
            {
                bend < b.1
            }
            Some(b) => worth > b.0,
        };
        if better {
            *best = Some((worth, bend, s, list, far));
        }
    }

    fn size_of(&self, s: &Surface) -> f64 {
        match s {
            Surface::Cylinder { radius, .. } | Surface::Sphere { radius, .. } => *radius,
            Surface::Torus { major, minor, .. } => major + minor,
            Surface::Cone { apex, .. } => apex.distance(self.b.bounds.0.center()),
            _ => 0.0,
        }
    }

    /// Grows a round face from t, fitting again and again.
    fn spread(&self, mut s: Surface, t: u32, most: usize) -> Option<Found> {
        let mid = {
            let c = self.b.corners(t);
            (c[0] + c[1] + c[2]) / 3.0
        };
        let sign = s.normal_at(mid)?.dot(self.normal[t as usize]).signum();
        let fitted = |s: &Surface, list: &[u32]| {
            // Enough corners for a good fit, spread over the whole face.
            let c = self.corners(list);
            let step = (c.len() / 400).max(1);
            let points: Vec<Vec3> = c.iter().step_by(step).map(|&v| self.b.pos[v as usize]).collect();
            refine(s, &points, self.noise)
        };
        let mut list: Vec<u32> = Vec::new();
        // What lies on the surface as it is now, if that was found already.
        let mut last = None;
        for round in 0..ROUNDS {
            if !self.on(&s, sign, t) {
                return None;
            }
            let more = self.grow_on(&s, sign, t, most, self.noise);
            if more.len() > list.len() || round == 0 {
                list = more;
                s = fitted(&s, &list)?;
                continue;
            }
            // A short arc of a fine circle tells its radius only roughly, and then rounded corners a bit farther on seem to lie
            // beside it. With them the fit is better, and either they lie on the surface now, or they do not belong to it.
            last = Some(more);
            if list.len() >= most {
                break;
            }
            let wide = self.grow_on(&s, sign, t, most, 2.0 * self.noise);
            if wide.len() <= list.len() {
                break;
            }
            let Some(other) = fitted(&s, &wide).filter(|o| self.on(o, sign, t)) else { break };
            let more = self.grow_on(&other, sign, t, most, self.noise);
            if more.len() * 20 <= list.len() * 21 {
                break;
            }
            list = more;
            last = None;
            s = fitted(&other, &list)?;
        }
        // The last fit has the last word.
        list = last.unwrap_or_else(|| self.grow_on(&s, sign, t, most, self.noise));
        if !self.on(&s, sign, t) || !self.is_round(&s, &list) {
            return None;
        }
        let far = self.corners(&list).iter().map(|&v| s.distance(self.b.pos[v as usize])).fold(0.0, f64::max);
        Some((s, list, far))
    }

    /// Is this list of triangles really round, or a prism with few sides?
    fn is_round(&self, s: &Surface, list: &[u32]) -> bool {
        if list.len() < 3 {
            return false;
        }
        // Steps between facets: angles between the normals of neighbors.
        let mut steps: Vec<f64> = Vec::new();
        let mut kinks = 0;
        tables(|own, _| {
            list.iter().for_each(|&t| _ = own.insert(t));
            // The surface knows the normals better than thin triangles do.
            let at = |t: u32| {
                let c = self.b.corners(t);
                s.normal_at((c[0] + c[1] + c[2]) / 3.0)
            };
            for &t in list {
                let Some(m) = at(t) else { continue };
                for u in self.neighbors(t) {
                    if u > t
                        && own.has(u)
                        && let Some(n) = at(u)
                    {
                        let w = libm::atan2(m.cross(n).length(), m.dot(n));
                        if w > 1e-3 {
                            steps.push(w);
                            kinks += 1;
                        }
                    }
                }
            }
        });
        if kinks < 2 {
            return false;
        }
        steps.sort_by(f64::total_cmp);
        let typical = steps[steps.len() * 3 / 4];
        // A cone seen along its axis turns further than its normals tell.
        let slope = if let Surface::Cone { half_angle, .. } = s { libm::cos(*half_angle).max(0.05) } else { 1.0 };
        if typical / slope > std::f64::consts::TAU / ROUND * 1.02 {
            return false;
        }
        // Three facets can always be put on some cylinder; it takes a fourth to believe it, or a smooth start and end.
        if let Surface::Cylinder { origin, axis, .. } | Surface::Cone { apex: origin, axis, .. } = s {
            let u = axis.any_normal();
            let v = axis.cross(u);
            let mut turn: Vec<f64> = self
                .corners(list)
                .iter()
                .map(|&c| {
                    let d = self.b.pos[c as usize] - *origin;
                    libm::atan2(d.dot(v), d.dot(u))
                })
                .collect();
            turn.sort_by(f64::total_cmp);
            turn.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
            if turn.len() > 2 && turn[turn.len() - 1] - turn[0] > std::f64::consts::TAU - 1e-3 {
                turn.pop();
            }
            if turn.len() < 4 {
                return false;
            }
            // Evenness: the usual step must be the largest one by far, or this is a chance find.
            let mut gaps: Vec<f64> = turn.windows(2).map(|w| w[1] - w[0]).collect();
            gaps.push(std::f64::consts::TAU + turn[0] - turn[turn.len() - 1]);
            gaps.sort_by(f64::total_cmp);
            // The largest gap may be the open part of the face. The next one is a facet, and a circle has more than one of it.
            let inner = gaps[gaps.len() - 2];
            if inner > std::f64::consts::TAU / ROUND * 1.02 || gaps[gaps.len() - 3] < 0.9 * inner {
                return false;
            }
        }
        // So is a ball: two rings of corners alone could be a piece of a cylinder as well. It takes a corner in the middle.
        if let Surface::Sphere { .. } = s {
            let first = self.b.first_sides();
            let corners = self.corners(list);
            let inside = tables(|own, _| {
                list.iter().for_each(|&t| _ = own.insert(t));
                corners.iter().any(|&v| self.b.fan(first[v as usize]).all(|h| own.has(h / 3)))
            });
            if !inside {
                return false;
            }
        }
        // A ring is bent the other way as well, which takes three facets to see.
        if let Surface::Torus { center, axis, major, .. } = s {
            let mut turn: Vec<f64> = self
                .corners(list)
                .iter()
                .map(|&c| {
                    let d = self.b.pos[c as usize] - *center;
                    let h = d.dot(*axis);
                    libm::atan2(h, (d - *axis * h).length() - major)
                })
                .collect();
            turn.sort_by(f64::total_cmp);
            turn.dedup_by(|a, b| (*a - *b).abs() < 1e-2);
            if turn.len() < 4 {
                return false;
            }
        }
        true
    }
}

/// Do two surfaces of a kind run the same way past all of these points? Asked a little beside the points, where they would part.
fn nearly_same(a: &Surface, b: &Surface, points: &[Vec3], near: f64) -> bool {
    if a.kind() != b.kind() {
        return false;
    }
    let step = (points.len() / 6).max(1);
    let size = points.iter().map(|p| p.distance(points[0])).fold(0.0, f64::max);
    points.iter().step_by(step).all(|&p| {
        let beside = p + (p - points[0]) * 0.5 + vec3(0.3, -0.5, 0.4) * (0.2 * size);
        match (a.project(beside), b.project(beside)) {
            (Some(x), Some(y)) => x.distance(y) <= near,
            (None, None) => true,
            _ => false,
        }
    })
}

/// How exactly were the numbers written? Models rounded to 0.001 or 0.01 mm show it in every corner. Many were moved as a whole
/// later on, to the middle of a plate for example: so it is the steps between the corners that count.
fn grid(b: &Body) -> f64 {
    let step = (b.pos.len() / 2000).max(1);
    let list: Vec<&Vec3> = b.pos.iter().step_by(step).collect();
    let Some(&first) = list.first() else { return 0.0 };
    // Numbers with 24 bits can only be that close to a round one.
    let off = b.bounds.0.reach() * 1.5e-7 + 1e-9;
    for g in [0.01, 0.001, 0.0001] {
        let near = |x: f64, o: f64| (((x - o) / g).round() * g - (x - o)).abs() <= off;
        // A corner that is new since the file was written, or one that was not moved like the others, must not decide it.
        for o in [Vec3::ZERO, *first, *list[list.len() / 3], *list[list.len() / 2]] {
            let whole = |p: &&&Vec3| near(p.x, o.x) && near(p.y, o.y) && near(p.z, o.z);
            if list.len() > 20 && list.iter().filter(whole).count() * 100 >= list.len() * 98 {
                return g;
            }
        }
    }
    0.0
}

/// A round number near x, if one is closer than `by`.
fn nice(x: f64, by: f64) -> f64 {
    for g in [1.0, 0.5, 0.25, 0.1, 0.05, 0.01, 0.001] {
        let r = (x / g).round() * g;
        if (r - x).abs() <= by && by < 0.3 * g {
            return r;
        }
    }
    x
}

/// The longest side of each triangle.
fn longest(b: &Body) -> Vec<f64> {
    let one = |t: u32| {
        let [p, q, r] = b.corners(t);
        p.distance(q).max(q.distance(r)).max(r.distance(p))
    };
    (0..b.tri.len() as u32).into_par_iter().with_min_len(4096).map(one).collect()
}

/// Directions that are nearly along an axis of the world are meant to be.
fn straight(a: Vec3, by: f64) -> Vec3 {
    for e in [Vec3::X, Vec3::Y, Vec3::Z] {
        if a.cross(e).length() <= by {
            return e * a.dot(e).signum();
        }
    }
    a
}

/// Recognizes faces. Returns `None` if the solid is better left as it is, with the reason in the report.
pub(super) fn find(solid: &Solid, tolerance: Option<f64>, step: u32, report: &mut Report, job: &Job) -> Result<Option<Solid>> {
    job.stage(Stage::LookingForRoundFaces, 0.0);
    let b = solid.body();
    let n = b.tri.len();
    let size = b.bounds.0.size().length();
    let usual = (4.0 * b.tol()).max(1.3 * grid(b)).max(1e-6 * size);
    let noise = tolerance.filter(|t| *t > 0.0 && t.is_finite()).unwrap_or(usual).min(0.01 * size);
    report.tolerance = noise;
    let cross: Vec<Vec3> = (0..n as u32).map(|t| b.cross(t)).collect();
    let mut f = Finder {
        b,
        area: cross.iter().map(|c| c.length() * 0.5).collect(),
        normal: cross.iter().map(|c| c.unit()).collect(),
        long: longest(b),
        total: 0.0,
        of: vec![NONE; n],
        found: Vec::new(),
        noise,
        axes: Vec::new(),
        sculpted: Vec::new(),
        level: Vec::new(),
        levels: Vec::new(),
    };
    drop(cross);
    f.total = f.area.iter().sum();

    crate::watch::lap("");
    f.find_levels();
    crate::watch::lap("levels");

    // Round faces. Seeds: triangles with a slightly bent side, the largest first.
    let bent = |h: u32| {
        let (t, u) = (h as usize / 3, b.twin[h as usize] as usize / 3);
        let c = f.normal[t].dot(f.normal[u]);
        (0.79..0.999_999_5).contains(&c)
    };
    let mut seeds: Vec<u32> = (0..n as u32).filter(|&t| (3 * t..3 * t + 3).any(bent)).collect();
    seeds.sort_by(|&x, &y| f.area[y as usize].total_cmp(&f.area[x as usize]).then(x.cmp(&y)));
    let mut tried = vec![0u8; n];
    let mut misses = 0usize;
    // Many places are tried at the same time, always the same ones together, so that the answer does not depend on the
    // number of cores.
    let mut at = 0;
    // Neighbors mostly belong to one face: finding it from many places at once is lost work. They wait for the next round.
    let mut waiting: Vec<u32> = Vec::new();
    let mut close = vec![0u32; n];
    let mut round = 0;
    while at < seeds.len() || !waiting.is_empty() {
        job.check()?;
        job.stage(Stage::LookingForRoundFaces, at as f32 / seeds.len() as f32);
        round += 1;
        // In a large model with sculpted parts nearly all the time would go into pieces of those. So the parts are looked for
        // on the way, and nobody searches there any more.
        if seeds.len() > LARGE && round % 8 == 0 && f.melt() {
            f.flood(&mut tried);
            crate::watch::lap("flood");
        }
        let mut batch: Vec<u32> = Vec::with_capacity(BATCH);
        let mut again = std::mem::take(&mut waiting).into_iter();
        while batch.len() < BATCH {
            let t = match again.next() {
                Some(t) => t,
                None if at < seeds.len() => {
                    at += 1;
                    // Figures have no such faces: after many misses in a row, only few places more are tried.
                    if misses >= 400 && at % 64 != 0 {
                        continue;
                    }
                    seeds[at - 1]
                }
                None => break,
            };
            if f.of[t as usize] != NONE || tried[t as usize] > 7 {
                continue;
            }
            if close[t as usize] == round {
                waiting.push(t);
                if waiting.len() >= 4 * BATCH {
                    break;
                }
                continue;
            }
            batch.push(t);
            let mut list = vec![t];
            close[t as usize] = round;
            let mut i = 0;
            while i < list.len() && list.len() < 48 {
                for u in f.neighbors(list[i]) {
                    if close[u as usize] != round && f.normal[u as usize].dot(f.normal[t as usize]) > 0.5 {
                        close[u as usize] = round;
                        list.push(u);
                    }
                }
                i += 1;
            }
        }
        waiting.extend(again);
        crate::watch::lap("main: choosing");
        let this = &f;
        let results: Vec<(Option<Found>, Vec<u32>)> = batch.par_iter().with_max_len(1).map(|&t| this.around(t)).collect();
        crate::watch::lap("main: trying");
        for (&t, (mut hit, mut group)) in batch.iter().zip(results) {
            if f.of[t as usize] != NONE {
                continue;
            }
            // Another one of the same batch was faster with a part of it.
            if hit.as_ref().is_some_and(|h| h.1.iter().any(|&u| f.of[u as usize] != NONE)) {
                crate::watch::lap("main: other");
                (hit, group) = f.around(t);
                crate::watch::lap("main: again");
            }
            match hit {
                Some((s, list, far)) => {
                    // Specks are found everywhere on a smooth figure. In a large model only a real face says that it is worth going on.
                    if list.len() >= SOME || seeds.len() <= FIGURE {
                        misses = 0
                    } else {
                        misses += 1
                    }
                    let full = if list.len() >= ENOUGH { f.spread(s.clone(), t, usize::MAX) } else { None };
                    let (s, list, far) = full.unwrap_or((s, list, far));
                    crate::watch::lap("main: full");
                    job.check()?;
                    f.take(s, list, far);
                    job.check()?;
                    crate::watch::lap("main: take");
                }
                None => {
                    misses += 1;
                    group.iter().take(24).for_each(|&u| tried[u as usize] = tried[u as usize].saturating_add(1));
                    tried[t as usize] = tried[t as usize].max(9);
                }
            }
        }
    }
    crate::watch::lap("round");
    job.check()?;
    f.swallow();
    job.check()?;
    crate::watch::lap("swallow");

    // Flat faces.
    job.stage(Stage::LookingForFlatFaces, 0.0);
    // In sculpted parts only what is exactly flat.
    let mut open: Vec<bool> = f.of.iter().map(|&o| o == NONE).collect();
    f.sculpted.iter().filter(|&&t| f.level[t as usize] == NONE).for_each(|&t| open[t as usize] = false);
    let mut order: Vec<u32> = (0..n as u32).filter(|&t| open[t as usize]).collect();
    order.sort_by(|&x, &y| f.area[y as usize].total_cmp(&f.area[x as usize]).then(x.cmp(&y)));
    let mut single: Vec<Found> = Vec::new();
    // The small ones are looked for ahead, many at the same time. Then they are taken one after the other, and whatever has changed
    // since then is looked for again: so the answer is that of one after the other.
    let mut early: Vec<Option<Early>> = Vec::new();
    for (k, &t) in order.iter().enumerate() {
        if k % AHEAD == 0 {
            let this = &f;
            let look = |&t: &u32| {
                let mut also = Vec::new();
                let free = this.of[t as usize] == NONE;
                free.then(|| this.flat_up_to(t, 64, &mut also).ok()).flatten().map(|x| (x, also))
            };
            early = order[k..order.len().min(k + AHEAD)].par_iter().with_min_len(64).map(look).collect();
        }
        if k % 256 == 0 {
            job.check()?;
            job.stage(Stage::LookingForFlatFaces, k as f32 / order.len() as f32);
        }
        if f.of[t as usize] != NONE {
            continue;
        }
        let free = |l: &[u32]| l.iter().all(|&u| f.of[u as usize] == NONE);
        let known = early[k % AHEAD].take().filter(|(x, also)| free(also) && x.as_ref().is_none_or(|x| free(&x.1)));
        let Some((s, list, far)) = known.map_or_else(|| f.flat_from(t), |x| x.0) else { continue };
        let area: f64 = list.iter().map(|&t| f.area[t as usize]).sum();
        if list.len() > 1 && area > 1e-5 * f.total {
            let k = f.found.len() as u32;
            list.iter().for_each(|&t| f.of[t as usize] = k);
            f.found.push((s, list, far));
        } else {
            single.push((s, list, far));
        }
    }
    let share = |f: &Finder| f.found.iter().flat_map(|x| &x.1).map(|&t| f.area[t as usize]).sum::<f64>() / f.total.max(1e-300);
    // Single triangles are faces only in a model that is all faces.
    if share(&f) > 0.8 {
        for (s, list, far) in single {
            if list.iter().all(|&t| f.of[t as usize] == NONE) && f.area[list[0] as usize] > 1e-6 * f.total {
                let k = f.found.len() as u32;
                list.iter().for_each(|&t| f.of[t as usize] = k);
                f.found.push((s, list, far));
            }
        }
    }
    f.swallow();
    // One piece less gives its neighbors away; it is over long before that.
    for _ in 0..50 {
        if !f.melt() {
            break;
        }
    }
    if share(&f) < 1.0 / 3.0 {
        // The flat base of a figure and the hole through it are worth having, whatever the rest is, and so is the top of a vase.
        f.keep_useful();
    }
    if f.found.iter().all(|x| x.1.is_empty()) {
        report.kept_as_mesh = Some(Reason::NothingFound);
        return Ok(None);
    }
    job.check()?;
    f.swallow();
    crate::watch::lap("flat");
    tidy_numbers(&mut f, size);
    crate::watch::lap("numbers");
    let made = build(&f, step, HashSet::new(), 6)?;
    crate::watch::lap("build");
    let Some((made, largest)) = made else {
        report.kept_as_mesh = Some(Reason::TooFarOff);
        return Ok(None);
    };
    report.kept_as_mesh = None;
    report.share = [0.0; 8];
    let m = made.body();
    for t in 0..m.tri.len() {
        report.share[m.patches[m.patch[t] as usize].surface.kind() as usize] +=
            (m.cross(t as u32).length() * 0.5 / f.total) as f32;
    }
    report.largest_distance = largest.0;
    report.mean_distance = largest.1;
    Ok(Some(made))
}

/// Brings numbers together that are meant to be the same: axes of the world, round sizes, common axes and planes.
fn tidy_numbers(f: &mut Finder, size: f64) {
    // A face can only be turned as far as its corners allow.
    let reach: Vec<f64> = f
        .found
        .iter()
        .map(|(_, l, _)| {
            let b = crate::geom::Box3::of(f.corners(l).iter().map(|&v| f.b.pos[v as usize]));
            b.size().length().max(1e-9)
        })
        .collect();
    let noise = f.noise;
    let turn = |r: f64| (2.0 * noise / r).min(0.02);
    let mut axes: Vec<(Vec3, Vec3, f64)> = Vec::new();
    let mut order: Vec<usize> = (0..f.found.len()).collect();
    order.sort_by(|&x, &y| reach[y].total_cmp(&reach[x]).then(x.cmp(&y)));
    let mut directions: Vec<Vec3> = Vec::new();
    for i in order {
        let r = reach[i];
        let before = f.found[i].0.clone();
        // A direction that another, larger face has already.
        let mut same = |a: Vec3| -> Vec3 {
            let a = straight(a, turn(r));
            match directions.iter().find(|d| d.cross(a).length() <= turn(r)) {
                Some(d) => *d * d.dot(a).signum(),
                None => {
                    directions.push(a);
                    a
                }
            }
        };
        let middle = f.corners(&f.found[i].1).iter().fold(Vec3::ZERO, |s, &v| s + f.b.pos[v as usize])
            / f.corners(&f.found[i].1).len().max(1) as f64;
        let mut onto = |o: Vec3, a: Vec3| -> (Vec3, Vec3) {
            // The point of the axis next to the face; round numbers there; an axis that is there already.
            let p = o + a * (middle - o).dot(a);
            for (q, d, _) in &axes {
                let w = p - *q;
                if d.cross(a).length() < 1e-9 && (w - *d * w.dot(*d)).length() <= 1.5 * noise {
                    return (*q + *d * w.dot(*d), *d * d.dot(a).signum());
                }
            }
            let round = |p: Vec3| Vec3 { x: nice(p.x, noise), y: nice(p.y, noise), z: nice(p.z, noise) };
            let q = round(p);
            let q = p + {
                let w = q - p;
                w - a * w.dot(a)
            };
            axes.push((q, a, r));
            (q, a)
        };
        let new = match before {
            Surface::Plane { origin, normal } => {
                let n = same(normal);
                let h = nice(middle.dot(n) + (origin - middle).dot(normal), noise);
                Surface::Plane {
                    origin: n * h + {
                        let w = middle;
                        w - n * w.dot(n)
                    },
                    normal: n,
                }
            }
            Surface::Cylinder { origin, axis, radius } => {
                let (o, a) = onto(origin, same(axis));
                Surface::Cylinder { origin: o, axis: a, radius: nice(radius, noise) }
            }
            Surface::Cone { apex, axis, half_angle } => {
                let a = same(axis);
                let (o, a) = onto(apex, a);
                let deg = half_angle.to_degrees();
                let w = nice(deg, turn(r).to_degrees()).to_radians();
                // Same radius in the middle of the face as before.
                let h = (middle - apex).dot(axis);
                let q = o + a * (middle - o).dot(a);
                Surface::Cone { apex: q - a * (h * libm::tan(half_angle) / libm::tan(w)), axis: a, half_angle: w }
            }
            Surface::Sphere { center, radius } => {
                let c = Vec3 { x: nice(center.x, noise), y: nice(center.y, noise), z: nice(center.z, noise) };
                Surface::Sphere { center: c, radius: nice(radius, noise) }
            }
            Surface::Torus { center, axis, major, minor } => {
                let a = same(axis);
                let (o, a) = onto(center, a);
                let h = (center - o).dot(a);
                Surface::Torus { center: o + a * h, axis: a, major: nice(major, noise), minor: nice(minor, noise) }
            }
            ref s => s.clone(),
        };
        // Only if the corners still agree.
        let worst = |s: &Surface| f.corners(&f.found[i].1).iter().map(|&v| s.distance(f.b.pos[v as usize])).fold(0.0, f64::max);
        if new.is_finite() && worst(&new) <= (1.5 * noise).max(worst(&before)) {
            f.found[i].0 = new;
        }
    }
    let _ = size;
}

/// Puts the corners onto their surfaces and makes the solid. Largest and mean movement; `None` if it does not work out.
fn build(f: &Finder, step: u32, keep: HashSet<u32>, tries: u32) -> Result<Option<(Solid, (f64, f64))>> {
    let b = f.b;
    let first = b.first_sides();
    let most = 3.0 * f.noise;
    let mut worst = vec![0.0f64; b.pos.len()];
    let onto = |v: usize| -> Vec3 {
        let mut on: Vec<u32> = b.fan(first[v]).map(|h| f.of[h as usize / 3]).collect();
        on.sort_unstable();
        on.dedup();
        if on.contains(&NONE) || keep.contains(&(v as u32)) {
            // Next to a free form nothing is moved.
            return b.pos[v];
        }
        let p = b.pos[v];
        let mut q = p;
        for _ in 0..30 {
            // The shortest step onto all surfaces at once, from their tangent planes.
            let mut step = Vec3::ZERO;
            let mut normals: Vec<Vec3> = Vec::new();
            for &s in &on {
                let s = &f.found[s as usize].0;
                let Some(x) = s.project(q + step) else { continue };
                let gap = x - (q + step);
                let Some(m) = s.normal_at(x) else { continue };
                // The part of the normal that does not disturb those before.
                let e = normals.iter().fold(m, |e, o| e - *o * e.dot(*o));
                let l = e.length();
                if l > 0.02 {
                    step += e * (gap.dot(m) / (l * l));
                    normals.push(e / l);
                }
            }
            q += step;
            if step.length() < 1e-13 * (1.0 + q.length()) {
                break;
            }
        }
        if q.is_finite() && q.distance(p) <= most { q } else { p }
    };
    let mut pos: Vec<Vec3> = (0..b.pos.len()).into_par_iter().with_min_len(256).map(onto).collect();
    // Triangles that turned over or lost their height take their corners back.
    let tol = b.tol();
    for round in 0..20 {
        let mut back = Vec::new();
        for (t, v) in b.tri.iter().enumerate() {
            let [p, q, r] = v.map(|v| pos[v as usize]);
            let c = (q - p).cross(r - p);
            let long = p.distance(q).max(q.distance(r)).max(r.distance(p));
            let old = b.cross(t as u32);
            if (c.dot(old) <= 0.0 && old.length() > 0.0) || (c.length() < 0.5 * tol * long && c.length() < 0.9 * old.length()) {
                back.extend(v.iter().filter(|&&v| pos[v as usize] != b.pos[v as usize]));
            }
        }
        if back.is_empty() {
            break;
        }
        if round == 19 {
            return Ok(None);
        }
        back.into_iter().for_each(|&v: &u32| pos[v as usize] = b.pos[v as usize]);
    }
    for v in 0..pos.len() {
        worst[v] = pos[v].distance(b.pos[v]);
    }
    let sum: f64 = worst.iter().sum();
    let largest = worst.iter().copied().fold(0.0, f64::max);

    // Equal surfaces that touch are one face; all others are numbered by size.
    let mut group = crate::par::Groups::new(f.found.len());
    let size = b.bounds.0.size().length();
    for h in 0..b.twin.len() as u32 {
        let (x, y) = (f.of[h as usize / 3], f.of[b.twin[h as usize] as usize / 3]);
        if x < y && y != NONE {
            let p = b.pos[b.from(h) as usize];
            let (s, t) = (&f.found[x as usize].0, &f.found[y as usize].0);
            // The angle allowed is that of the smaller face, which `same` measures by the size it is given.
            if s.same(t, p, size.min(100.0 * f.noise.max(1e-9) + b.pos[b.to(prev(h)) as usize].distance(p)), f.noise) {
                group.join(x, y);
            }
        }
    }
    let mut area: HashMap<u32, f64> = HashMap::new();
    for t in 0..b.tri.len() {
        let g = if f.of[t] == NONE { NONE } else { group.find(f.of[t]) };
        *area.entry(g).or_default() += f.area[t];
    }
    let mut list: Vec<(u32, f64)> = area.into_iter().collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let number: HashMap<u32, u32> = list.iter().enumerate().map(|(i, x)| (x.0, i as u32)).collect();
    let patches = list
        .iter()
        .enumerate()
        .map(|(i, x)| Patch::new(step, i as u32, if x.0 == NONE { Surface::Free } else { f.found[x.0 as usize].0.clone() }))
        .collect();
    let patch = f.of.iter().map(|&x| number[&if x == NONE { NONE } else { group.leader(x) }]).collect();
    let raw = Raw {
        pos,
        tri: b.tri.clone(),
        twin: b.twin.clone(),
        patch,
        patches,
        grain: b.grain,
        proven: b.pos.len() as u32,
        fresh: None,
    };
    let s = Solid::from_raw(raw)?;
    let moved: Vec<u32> =
        (0..b.tri.len() as u32).filter(|&t| b.tri[t as usize].iter().any(|&v| worst[v as usize] > 0.2 * tol)).collect();
    let bad = s.body().running_into(&moved);
    if !bad.is_empty() && b.running_into(&bad).len() < bad.len() {
        // Rare: thin walls whose sides were moved through each other. There the corners stay as they were.
        if tries == 0 {
            return Ok(None);
        }
        let mut keep = keep;
        keep.extend(bad.iter().flat_map(|&t| b.tri[t as usize]));
        return build(f, step, keep, tries - 1);
    }
    Ok(Some((s, (largest, sum / b.pos.len() as f64))))
}
