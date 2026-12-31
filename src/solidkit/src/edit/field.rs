//! Hollow parts of any form: the inside of the walls is where the closed faces are a bit farther away than the walls are thick.
//!
//! Space is filled with equal tetrahedra (a body-centered lattice: the corners and the middles of cubes). At its corners the
//! exact distance to the closed faces decides: far enough away is air, all else is wall. On each side between air and wall the
//! place is looked for where the distance is right, and these places are joined by triangles within each tetrahedron, as in
//! marching tetrahedra (A. Doi, A. Koide 1991; the lattice after S. Chan, E. Purisima 1998). Triangles of different tetrahedra
//! can only meet in common sides, so the surface is closed and never runs through itself, whatever the part looks like.
//!
//! **Walls are never too thin.** The square of a distance, less the square of the place, is a smallest value of flat functions
//! and so curves only downward. In a triangle whose corners are at least d away and whose sides are at most a long, every point
//! is therefore at least sqrt(d² - a²/3) away. With d = sqrt(t² + a²/3) that is t. As a is half of t, walls are 4 to 5 % thicker
//! than asked for, and up to a quarter in inner edges, which come out as small bevels.
//!
//! Distances change by at most as much as one walks. So one answer in the middle of a block of cells often tells about all of it,
//! and only a thin layer of the lattice is ever looked at.

use super::coarser::{Limit, coarser};
use crate::body::{Body, Patch, Raw, Solid, find_twins};
use crate::error::{Error, ErrorKind, FaceId, Result};
use crate::geom::{Vec3, closest_on_triangle, vec3};
use crate::job::{Job, Stage};
use crate::par::Groups;
use crate::surface::Surface;
use rayon::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Cells along a block, and blocks of so many cells that share an answer.
const BLOCK: usize = 8;
const PART: usize = 2;
/// To save triangles, walls may get so much thicker on average, and where the inside follows a dent of the outside, so that the
/// floor above engraved letters does not show them.
const DENTS: f64 = 0.08;
const THICKER: f64 = 0.004;
/// Half the width of the narrowest gap that becomes a cavity, in cells, and in wall thicknesses. The lattice cannot show narrower
/// ones, and two more walls for a gap that is thinner than one of them save nothing.
const ROOM: (f64, f64) = (0.6, 0.4);
/// So many triangles before the coarsening take four to six seconds on four cores. A coarser lattice is quicker, but gives thicker
/// walls, and those cost filament and hours of printing.
const QUICK: f64 = 7e5;
/// Triangles that come out for each cell size squared of surface, about.
const PER_AREA: f64 = 9.0;

pub(super) struct Field<'a> {
    s: &'a Body,
    of: &'a [FaceId],
    /// Sorted.
    open: &'a [FaceId],
    /// Wanted thickness, and the distance that guarantees it.
    pub thick: f64,
    pub far: f64,
    /// Lattice corners only count as air from here on, so that no triangle gets lost at a corner.
    sure: f64,
    /// Side of the cubes, and the first corner.
    a: f64,
    from: Vec3,
    cells: [usize; 3],
    /// How far a cavity reaches out through an open face.
    out: f64,
}

/// A corner of the lattice: whole numbers, and 1 for the middle of a cube.
type Node = [i32; 4];

#[derive(Clone, Copy)]
struct State {
    air: bool,
    /// Negative: not known exactly.
    far: f64,
}

#[derive(Default)]
struct Piece {
    points: Vec<(u64, Vec3)>,
    tri: Vec<[u64; 3]>,
}

impl<'a> Field<'a> {
    /// Is that quick, on the coarsest lattice?
    pub fn is_quick(s: &Solid, thick: f64) -> bool {
        PER_AREA * s.area() < QUICK * (0.95 * thick).powi(2)
    }

    /// `quick`: on the coarsest lattice, to see whether there is room.
    pub fn new(s: &'a Solid, open: &'a [FaceId], thick: f64, quick: bool, job: &Job) -> Result<Field<'a>> {
        let bounds = s.bounds();
        // Half the thickness. Coarser if that would take too long; then walls get a bit thicker, up to a sixth.
        let count = |a: f64| PER_AREA * s.area() / (a * a);
        let a = if quick { 0.95 * thick } else { (PER_AREA * s.area() / QUICK).sqrt().clamp(0.5 * thick, 0.95 * thick) };
        let most = (job.limits().triangles as f64).min(3e6);
        if count(a) > most {
            let least = (PER_AREA * s.area() / most).sqrt() / 0.95;
            return Err(Error::new(ErrorKind::DoesNotFit, "walls that thin would take too many triangles").number(least));
        }
        let far = (thick * thick + a * a / 3.0).sqrt();
        let from = bounds.min - vec3(2.63, 2.71, 2.58) * a;
        let size = bounds.size() + Vec3::splat(5.4 * a);
        let cells = [size.x, size.y, size.z].map(|x| (x / (a * BLOCK as f64)).ceil() as usize * BLOCK);
        if cells.iter().any(|c| *c >= 1 << 19) || cells.iter().map(|c| c / BLOCK).product::<usize>() > 50_000_000 {
            return Err(Error::new(ErrorKind::TooLarge, "the walls are too thin for a part of this size"));
        }
        Ok(Field { s: s.body(), of: s.face_of_triangle(), open, thick, far, sure: far + 0.004 * a, a, from, cells, out: 1.5 * a })
    }

    fn place(&self, n: Node) -> Vec3 {
        let half = 0.5 * n[3] as f64;
        self.from + vec3(n[0] as f64 + half, n[1] as f64 + half, n[2] as f64 + half) * self.a
    }
    /// To the closed faces; with some slack never more than it is. The hint is a triangle that is close.
    fn far(&self, p: Vec3, slack: f64, hint: &mut u32) -> f64 {
        let b = self.s;
        let closed = |t: u32| self.open.is_empty() || self.open.binary_search(&self.of[t as usize]).is_err();
        b.bvh().distance_near(&b.pos, &b.tri, p, slack, hint, closed)
    }
    fn to_opening(&self, p: Vec3, within: f64) -> f64 {
        let b = self.s;
        let open = |t: u32| self.open.binary_search(&self.of[t as usize]).is_ok();
        b.bvh().closest_if(&b.pos, &b.tri, p, within, open).map_or(f64::INFINITY, |x| x.0)
    }

    /// About how far one can get away from the closed faces. From points all over the part, always away from
    /// the nearest wall.
    pub fn deepest(&self, job: &Job) -> Result<f64> {
        let b = self.s;
        let n = b.tri.len();
        let bounds = b.bounds.0;
        let size = bounds.size();
        let long = size.length();
        let step = size.largest() / 24.0;
        let grid = [size.x, size.y, size.z].map(|x| (x / step).ceil() as usize + 1);
        let from_faces = (0..n).step_by(n.div_ceil(3000)).map(|t| {
            let [p, q, r] = b.corners(t as u32);
            // Not on the wall itself: there is no direction.
            (p + q + r) / 3.0 - b.cross(t as u32).unit() * (1e-3 * long)
        });
        let from_grid = (0..grid.iter().product::<usize>()).map(|i| {
            let k = [i % grid[0], i / grid[0] % grid[1], i / (grid[0] * grid[1])];
            bounds.min + vec3(k[0] as f64 + 0.37, k[1] as f64 + 0.41, k[2] as f64 + 0.43) * step
        });
        let starts: Vec<Vec3> = from_faces.chain(from_grid).collect();
        let done = AtomicUsize::new(0);
        let far = |x: Vec3| -> Result<f64> {
            job.check()?;
            job.stage(Stage::Making, 0.15 * done.fetch_add(1, Relaxed) as f32 / starts.len() as f32);
            if b.winding(x) < 1 {
                return Ok(0.0);
            }
            let (mut x, mut best, mut hint) = (x, 0.0f64, u32::MAX);
            for _ in 0..12 {
                let d = self.far(x, 0.0, &mut hint);
                best = best.max(d);
                let [p, q, r] = b.corners(hint.min(n as u32 - 1));
                x += (x - closest_on_triangle(x, p, q, r)) * 0.6;
                if !bounds.contains(x) {
                    break;
                }
            }
            Ok(best)
        };
        let all: Vec<f64> = starts.par_iter().with_min_len(32).map(|x| far(*x)).collect::<Result<_>>()?;
        Ok(all.into_iter().fold(0.0, f64::max))
    }

    /// The surface of all cavities, seen from inside: as solids of air. Empty if there is none.
    pub fn air(&self, step: u32, role: u32, job: &Job) -> Result<Solid> {
        let blocks = self.cells.map(|c| c / BLOCK);
        let n: usize = blocks.iter().product();
        let done = AtomicUsize::new(0);
        let pieces: Vec<Piece> = (0..n)
            .into_par_iter()
            .map(|i| {
                job.check()?;
                let k = done.fetch_add(1, Relaxed);
                if k.is_multiple_of(16) {
                    job.stage(Stage::Making, 0.15 + 0.35 * k as f32 / n as f32);
                }
                Ok(self.block([i % blocks[0], i / blocks[0] % blocks[1], i / (blocks[0] * blocks[1])], job))
            })
            .collect::<Result<_>>()?;
        job.check()?;
        let mut points: Vec<(u64, Vec3)> = pieces.iter().flat_map(|p| &p.points).copied().collect();
        // Two blocks can find the same place by different ways, a hair apart: always the same one of them counts.
        points.par_sort_unstable_by_key(|x| (x.0, x.1.x.to_bits(), x.1.y.to_bits(), x.1.z.to_bits()));
        points.dedup_by_key(|x| x.0);
        job.check()?;
        let number = |k: &u64| points.binary_search_by_key(k, |x| x.0).unwrap_or(0) as u32;
        let tri: Vec<[u32; 3]> =
            pieces.par_iter().flat_map_iter(|p| p.tri.iter().map(|t| [number(&t[0]), number(&t[1]), number(&t[2])])).collect();
        drop(pieces);
        job.check()?;
        job.triangles(self.s.tri.len() + tri.len())?;
        let mut pos: Vec<Vec3> = points.into_iter().map(|x| x.1).collect();
        let tri = self.without_small(&mut pos, tri);
        job.stage(Stage::Making, 0.5);
        job.check()?;
        if tri.is_empty() {
            return Ok(Solid::empty());
        }
        crate::watch::lap("air");
        let limit = Limit { all: THICKER * self.thick, dents: DENTS * self.thick };
        // In a narrow cavity a deep step could lead through the other side.
        let free =
            |p: Vec3, deep: f64| deep < 0.05 * self.thick || self.far(p, 0.0, &mut u32::MAX.clone()) > self.far * (1.0 - 1e-3);
        let look = |pos: &[Vec3], tri: &[[u32; 3]]| {
            let s = self.solid(pos, tri, step, role)?;
            job.check()?;
            let bad = s.body().running_into_or_stops(&(0..tri.len() as u32).collect::<Vec<_>>(), job)?;
            Ok((s, bad))
        };
        let twin = find_twins(&tri, pos.len())?;
        let made = coarser(pos, tri, twin, &limit, &free, self.a, look, job);
        crate::watch::lap("coarser");
        made
    }

    fn solid(&self, pos: &[Vec3], tri: &[[u32; 3]], step: u32, role: u32) -> Result<Solid> {
        let (number, n) = {
            let mut used = vec![false; pos.len()];
            tri.iter().flatten().for_each(|&v| used[v as usize] = true);
            crate::par::number(pos.len(), 0, |v| used[v])
        };
        let mut small = Vec::with_capacity(n as usize);
        small.extend(pos.iter().zip(&number).filter(|x| *x.1 != u32::MAX).map(|x| *x.0));
        Solid::from_raw(Raw {
            patch: vec![0; tri.len()],
            patches: vec![Patch::new(step, role, Surface::Free)],
            pos: small,
            tri: tri.iter().map(|t| t.map(|v| number[v as usize])).collect(),
            grain: self.s.grain,
            ..Raw::default()
        })
    }

    /// Bubbles that save nothing go.
    fn without_small(&self, pos: &mut Vec<Vec3>, tri: Vec<[u32; 3]>) -> Vec<[u32; 3]> {
        let mut g = Groups::new(pos.len());
        for t in &tri {
            g.join(t[0], t[1]);
            g.join(t[0], t[2]);
        }
        let mut volume = vec![0.0; pos.len()];
        let mid = self.place([self.cells[0] as i32 / 2, self.cells[1] as i32 / 2, self.cells[2] as i32 / 2, 0]);
        for t in &tri {
            let [p, q, r] = t.map(|v| pos[v as usize] - mid);
            volume[g.find(t[0]) as usize] += p.dot(q.cross(r)) / 6.0;
        }
        // Next to a large one also those that only a few drops would fit into.
        let cube = self.thick.powi(3);
        let most = volume.iter().fold(0.0f64, |a, v: &f64| a.max(v.abs()));
        let least = (0.5 * cube).max((0.02 * most).min(8.0 * cube));
        let of: Vec<u32> = (0..pos.len() as u32).map(|v| g.find(v)).collect();
        let mut good: Vec<bool> = volume.iter().map(|x| x.abs() > least).collect();
        if !self.open.is_empty() {
            // What goes less than half a wall deep into the opening is no cavity. That is so where a part gets an opening that is
            // hollow already: the wall there is as thick as wanted or a bit more, and scratches would be all that comes of it.
            let near = 0.5 * self.thick;
            let deep = |p: Vec3| self.to_opening(p, near).is_infinite() && self.s.winding(p) > 0;
            for k in (0..pos.len()).filter(|&k| of[k] == k as u32) {
                good[k] = good[k] && of.par_iter().zip(&*pos).any(|(&o, &p)| o == k as u32 && deep(p));
            }
        }
        let mut number = vec![u32::MAX; pos.len()];
        let mut n = 0;
        for v in 0..pos.len() {
            if good[of[v] as usize] {
                number[v] = n;
                pos[n as usize] = pos[v];
                n += 1;
            }
        }
        pos.truncate(n as usize);
        tri.into_iter().map(|t| t.map(|v| number[v as usize])).filter(|t| t[0] != u32::MAX).collect()
    }

    /// Whoever calls this asks afterwards whether to stop.
    fn block(&self, at: [usize; 3], job: &Job) -> Piece {
        let mut out = Piece::default();
        let a = self.a;
        let base = at.map(|x| (x * BLOCK) as i32);
        // All corners used here lie in a cube around this point.
        let middle = |n: [i32; 3], cells: usize| {
            self.from + (vec3(n[0] as f64, n[1] as f64, n[2] as f64) + Vec3::splat(0.5 * (cells as f64 - 0.5))) * a
        };
        let reach = |cells: usize| 3f64.sqrt() * 0.5 * (cells as f64 + 0.5) * a * (1.0 + 1e-9);
        let (mid, wide) = (middle(base, BLOCK), reach(BLOCK));
        let mut hint = u32::MAX;
        let far = self.far(mid, 0.0, &mut hint);
        let nearest = hint;
        if far + wide < self.far {
            return out;
        }
        let opening = !self.open.is_empty() && self.to_opening(mid, wide + self.out).is_finite();
        if !opening && (far - wide > self.sure || (far > wide && self.s.winding(mid) < 1)) {
            return out;
        }
        let slot = |n: Node| {
            // Middles begin one cell earlier.
            let i = |k: usize| (n[k] - base[k] + n[3]) as usize;
            ((n[3] as usize * LAYER + i(2)) * LAYER + i(1)) * LAYER + i(0)
        };
        let mut node = vec![State { air: false, far: -1.0 }; 2 * LAYER * LAYER * LAYER];
        // Whole small groups of corners at once, where that is possible.
        const P: usize = BLOCK / PART;
        for g in 0..P * P * P {
            if job.is_canceled() {
                return out;
            }
            let g = [g % P, g / P % P, g / (P * P)];
            let first = [0, 1, 2].map(|k| base[k] + (g[k] * PART) as i32);
            let (c, small) = (middle(first, PART), reach(PART));
            let away = c.distance(mid);
            // Wall for sure?
            if far + away + small < self.far {
                continue;
            }
            hint = nearest;
            let d = self.far(c, 0.0, &mut hint);
            if d + small < self.far {
                continue;
            }
            // Farther away than all of them: they are on the same side of the surface. Unless an open face runs through here.
            let inside = (d > small && !opening).then(|| self.s.winding(c) > 0);
            if inside == Some(false) {
                continue;
            }
            const Q: usize = PART + 1;
            for i in 0..2 * Q * Q * Q {
                let m = i / (Q * Q * Q);
                let w = [i % Q, i / Q % Q, i / (Q * Q) % Q];
                // The last layer belongs to the next group, unless this is the last one. The first layer of middles lies one
                // before the first cell and belongs to the group before.
                let other = |k: usize| if m == 1 { w[k] == 0 && g[k] > 0 } else { w[k] == PART && g[k] + 1 < P };
                if !(0..3).any(other) {
                    let n = [0, 1, 2].map(|k| first[k] + w[k] as i32 - m as i32);
                    let n = [n[0], n[1], n[2], m as i32];
                    node[slot(n)] = self.state(self.place(n), c, d, inside, opening, &mut hint);
                }
            }
        }
        // Four tetrahedra around each side that two cubes share.
        let mut known = vec![false; node.len() * WAYS];
        for i in 0..BLOCK * BLOCK * BLOCK {
            if i % 32 == 0 && job.is_canceled() {
                return out;
            }
            let c = [i % BLOCK, i / BLOCK % BLOCK, i / (BLOCK * BLOCK)];
            let c = [0, 1, 2].map(|k| base[k] + c[k] as i32);
            for e in 0..3 {
                // Outside of everything.
                if c[e] == 0 {
                    continue;
                }
                let mut before = [c[0], c[1], c[2], 1];
                before[e] -= 1;
                let here = [c[0], c[1], c[2], 1];
                let ring = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(x, y)| {
                    let mut n = [c[0], c[1], c[2], 0];
                    n[(e + 1) % 3] += x;
                    n[(e + 2) % 3] += y;
                    n
                });
                let air = [before, here, ring[0], ring[1], ring[2], ring[3]].map(|n| node[slot(n)].air);
                let count = air.iter().filter(|x| **x).count();
                if count == 0 || count == 6 {
                    continue;
                }
                for k in 0..4 {
                    let l = (k + 1) % 4;
                    let (sides, n) = cut([before, here, ring[k], ring[l]], [air[0], air[1], air[2 + k], air[2 + l]]);
                    if n == 0 {
                        continue;
                    }
                    let mut keys = [0; 4];
                    let mut at = [Vec3::ZERO; 4];
                    for (i, &(p, q)) in sides[..n].iter().enumerate() {
                        let (from, way) = name(p, q);
                        keys[i] = key(from, way);
                        let seen = &mut known[slot(from) * WAYS + way as usize];
                        if !std::mem::replace(seen, true) {
                            for n in [p, q] {
                                if node[slot(n)].far < 0.0 {
                                    node[slot(n)].far = self.far(self.place(n), 0.0, &mut hint);
                                }
                            }
                            at[i] = self.edge(self.place(p), self.place(q), node[slot(p)].far, node[slot(q)].far, &mut hint);
                            out.points.push((keys[i], at[i]));
                        }
                    }
                    out.tri.push([keys[0], keys[1], keys[2]]);
                    if n == 4 {
                        out.tri.push([keys[0], keys[2], keys[3]]);
                    }
                }
            }
        }
        out
    }

    /// Air or wall? `c` is a point nearby that is `d` away from the closed faces, and `inside` says on which side it is.
    fn state(&self, p: Vec3, c: Vec3, d: f64, inside: Option<bool>, opening: bool, hint: &mut u32) -> State {
        const HAIR: f64 = 1e-9;
        let away = p.distance(c);
        if d + away < self.sure * (1.0 - HAIR) {
            return State { air: false, far: -1.0 };
        }
        let sure = d - away > self.sure * (1.0 + HAIR);
        let far = if sure && !opening { -1.0 } else { self.far(p, 0.0, hint) };
        if !sure && far < self.sure {
            return State { air: false, far };
        }
        if !self.wide(p, if far < 0.0 { d - away } else { far }, hint) {
            return State { air: false, far };
        }
        let within = inside.unwrap_or_else(|| self.s.winding(p) > 0);
        // Outside, but right in front of an open face: there the cavity goes on, so that it surely comes out.
        let air = within || (opening && self.to_opening(p, self.out.min(far)).is_finite());
        State { air, far }
    }

    fn room(&self) -> f64 {
        (ROOM.0 * self.a).max(ROOM.1 * self.thick)
    }
    /// Is there room around p, or is it in a gap between two walls that is narrower than the lattice can show? Going away from the
    /// nearest wall, again and again, one comes to the middle. `far` is what is known about p, or less.
    fn wide(&self, p: Vec3, far: f64, hint: &mut u32) -> bool {
        let need = self.far + self.room();
        if far >= need {
            return true;
        }
        let (mut x, mut step, mut last) = (p, 0.8 * self.room(), Vec3::ZERO);
        for _ in 0..8 {
            let d = self.far(x, 0.0, hint);
            if d >= need {
                return true;
            }
            let [a, b, c] = self.s.corners(*hint);
            let away = (x - closest_on_triangle(x, a, b, c)) / d.max(1e-9);
            // Back again: the middle lies between, and all of a wall of the same thickness must get the same answer.
            if away.dot(last) < 0.0 {
                step *= 0.5;
            }
            (x, last) = (x + away * step, away);
        }
        false
    }

    /// Between air at p and wall at q: the place where the closed faces are as far away as they should be, never nearer.
    fn edge(&self, p: Vec3, q: Vec3, far_p: f64, far_q: f64, hint: &mut u32) -> Vec3 {
        let (long, good) = (p.distance(q), 0.002 * self.thick);
        let mut too_far = |s: f64| self.far(p.lerp(q, s / long), 0.5 * good, hint) - self.far;
        let last = 0.99 * long;
        // Places along the side, and by how much they are too far away.
        let mut lo = (0.0, (far_p - 0.5 * good - self.far).max(0.0));
        let mut hi = (long, far_q - self.far);
        if hi.1 >= 0.0 {
            // Wall for another reason: it is outside, or hardly too near.
            hi = (last, too_far(last));
            if hi.1 >= 0.0 {
                return p.lerp(q, 0.99);
            }
        }
        for _ in 0..8 {
            // By as much as a place is too far away, one can go on in any direction.
            let safe = lo.0 + lo.1 * (1.0 - 1e-6);
            let guess = lo.0 + (lo.1 - 0.4 * good) / (lo.1 - hi.1) * (hi.0 - lo.0);
            let s = guess.max(safe).min(last);
            let f = too_far(s);
            if f >= 0.0 {
                lo = (s, f);
                if f <= good || s >= last {
                    break;
                }
            } else {
                hi = (s, f);
            }
        }
        p.lerp(q, lo.0 / long)
    }
}

/// Corners of a block along one side.
const LAYER: usize = BLOCK + 1;
/// Sides that belong to a corner: along the axes, and to the eight middles around.
const WAYS: usize = 11;

/// A side between two corners, by one of them and a number.
fn name(p: Node, q: Node) -> (Node, u32) {
    if p[3] == q[3] {
        let e = (0..3).find(|&k| p[k] != q[k]).unwrap_or(0);
        return (if p[e] < q[e] { p } else { q }, e as u32);
    }
    let (corner, middle) = if p[3] == 0 { (p, q) } else { (q, p) };
    let bit = |k: usize| (corner[k] - middle[k]) as u32;
    (corner, 3 + bit(0) + 2 * bit(1) + 4 * bit(2))
}
fn key(n: Node, way: u32) -> u64 {
    // Middles can begin at -1, but those are never used.
    let [x, y, z, m] = n.map(|x| x as u64);
    (((((x << 19 | y) << 19) | z) << 1 | m) << 4) | way as u64
}

/// The sides of a tetrahedron between air (first) and wall, in the order of a polygon that is seen counter-clockwise from the
/// wall: none, three or four.
fn cut(four: [Node; 4], air: [bool; 4]) -> ([(Node, Node); 4], usize) {
    let none = [(four[0], four[0]); 4];
    let mut a = [0; 4];
    let mut w = [0; 4];
    let (mut na, mut nw) = (0, 0);
    for i in 0..4 {
        if air[i] {
            a[na] = i;
            na += 1;
        } else {
            w[nw] = i;
            nw += 1;
        }
    }
    // Twice the place, in whole numbers.
    let at = |i: usize| {
        let n = four[i];
        [0, 1, 2].map(|k| (2 * n[k] + n[3]) as i64)
    };
    let less = |x: [i64; 3], y: [i64; 3]| [x[0] - y[0], x[1] - y[1], x[2] - y[2]];
    // The volume of the four in this order.
    let turn = |p: usize, q: usize, r: usize, s: usize| {
        let (u, v, w) = (less(at(q), at(p)), less(at(r), at(p)), less(at(s), at(p)));
        u[0] * (v[1] * w[2] - v[2] * w[1]) - u[1] * (v[0] * w[2] - v[2] * w[0]) + u[2] * (v[0] * w[1] - v[1] * w[0]) > 0
    };
    let side = |p: usize, q: usize| (four[p], four[q]);
    match na {
        1 => {
            let (p, [x, y, z, _]) = (a[0], w);
            let (y, z) = if turn(p, x, y, z) { (y, z) } else { (z, y) };
            ([side(p, x), side(p, y), side(p, z), none[0]], 3)
        }
        3 => {
            let (q, [x, y, z, _]) = (w[0], a);
            let (y, z) = if turn(q, x, y, z) { (z, y) } else { (y, z) };
            ([side(x, q), side(y, q), side(z, q), none[0]], 3)
        }
        2 => {
            let (p, q) = (a[0], a[1]);
            let (x, y) = if turn(p, q, w[0], w[1]) { (w[0], w[1]) } else { (w[1], w[0]) };
            ([side(p, x), side(p, y), side(q, y), side(q, x)], 4)
        }
        _ => (none, 0),
    }
}
