//! A second opinion on every result: rays through the old and the new solid. Along each of them it is counted anew where there
//! is material and where there should be. That shares nothing with the way the result was made, costs next to nothing, and
//! finds a missing or doubled piece even where its share of the volume is small: what counts is the shadow it throws.

use crate::FaceId;
use crate::body::{Body, Solid};
use crate::bvh::{Boxes, Bvh};
use crate::combine::meet::through;
use crate::geom::{Box3, Vec3};
use crate::rng::Rng;
use rayon::prelude::*;

/// A closed surface to be asked. Without a tree all triangles are looked at, which is quicker than building one.
#[derive(Clone, Copy)]
pub(crate) struct Part<'a> {
    pub pos: &'a [Vec3],
    pub tri: &'a [[u32; 3]],
    pub tree: Option<&'a Bvh>,
    /// A box around each triangle, where somebody has them.
    pub boxes: Option<&'a Boxes>,
    pub bounds: Box3,
}

impl<'a> Part<'a> {
    pub fn of(b: &'a Body) -> Part<'a> {
        Part { pos: &b.pos, tri: &b.tri, tree: b.bvh.get(), boxes: Some(b.boxes()), bounds: b.bounds.0 }
    }
}

/// A ray along an axis, by its other two coordinates in the order of the axes.
#[derive(Clone, Copy, Debug)]
struct Ray {
    axis: usize,
    at: [f64; 2],
}

/// Where a ray goes through the surface: how far along, whether it leaves (1) or enters (-1), and how steeply.
#[derive(Clone, Copy)]
struct Hit {
    far: f64,
    turn: i32,
    lean: f64,
}

fn along(p: Vec3, axis: usize) -> f64 {
    [p.x, p.y, p.z][axis]
}
fn others(axis: usize) -> [usize; 2] {
    [[1, 2], [0, 2], [0, 1]][axis]
}

impl Ray {
    fn point(&self, far: f64) -> Vec3 {
        let mut p = [0.0; 3];
        let [u, v] = others(self.axis);
        (p[self.axis], p[u], p[v]) = (far, self.at[0], self.at[1]);
        Vec3 { x: p[0], y: p[1], z: p[2] }
    }
}

/// All hits of these rays, sorted. `all` goes around every part.
fn hits(part: &Part, rays: &[Ray], all: &Box3) -> Vec<Vec<Hit>> {
    let ends: Vec<(Vec3, Vec3)> =
        rays.iter().map(|r| (r.point(along(all.min, r.axis) - 1.0), r.point(along(all.max, r.axis) + 1.0))).collect();
    let hit = |k: usize, c: [Vec3; 3]| -> Option<Hit> {
        let (p, q) = ends[k];
        let turn = through(p, q, &c, 1);
        if turn == 0 {
            return None;
        }
        let n = (c[1] - c[0]).cross(c[2] - c[0]);
        let up = along(n, rays[k].axis);
        let [a, b, d] = c.map(|x| along(x, rays[k].axis));
        // Never outside of the triangle, however flat it lies.
        let far = (along(p, rays[k].axis) + (c[0] - p).dot(n) / up).max(a.min(b).min(d)).min(a.max(b).max(d));
        Some(Hit { far: if far.is_nan() { a } else { far }, turn, lean: up.abs() / n.length().max(1e-300) })
    };
    let corners = |t: usize| part.tri[t].map(|v| part.pos[v as usize]);
    let mut out: Vec<Vec<Hit>> = vec![Vec::new(); rays.len()];
    // (a few rays through a small part are done before other threads are awake)
    let each = |f: &(dyn Fn(usize, &mut Vec<Hit>) + Sync), out: &mut Vec<Vec<Hit>>| {
        if part.tri.len() < crate::body::SMALL { out.iter_mut().enumerate().for_each(|(k, l)| f(k, l)) } else { out.par_iter_mut().enumerate().for_each(|(k, l)| f(k, l)) }
    };
    if let Some(tree) = part.tree {
        each(&|k, l| tree.near_box(&Box3::of([ends[k].0, ends[k].1]), |t| l.extend(hit(k, corners(t as usize)))), &mut out);
    } else if let Some(boxes) = part.boxes {
        each(&|k, l| boxes.on_line(others(rays[k].axis), ends[k].0, |t| l.extend(hit(k, corners(t as usize)))), &mut out);
    } else {
        let lines: Vec<(usize, usize, [f64; 2])> = rays.iter().map(|r| (others(r.axis)[0], others(r.axis)[1], r.at)).collect();
        let look = |range: std::ops::Range<usize>| {
            let mut l: Vec<(usize, Hit)> = Vec::new();
            for t in range {
                let c = corners(t);
                let (lo, hi) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
                let (lo, hi) = ([lo.x, lo.y, lo.z], [hi.x, hi.y, hi.z]);
                for (k, (u, v, at)) in lines.iter().enumerate() {
                    if (lo[*u] <= at[0]) & (at[0] <= hi[*u]) & (lo[*v] <= at[1]) & (at[1] <= hi[*v]) {
                        l.extend(hit(k, c).map(|h| (k, h)));
                    }
                }
            }
            l
        };
        let n = part.tri.len();
        const STEP: usize = 4096;
        let found: Vec<Vec<(usize, Hit)>> = if n <= STEP {
            vec![look(0..n)]
        } else {
            (0..n.div_ceil(STEP)).into_par_iter().map(|i| look(i * STEP..((i + 1) * STEP).min(n))).collect()
        };
        found.into_iter().flatten().for_each(|(k, h)| out[k].push(h));
    }
    // Ties in a fixed order, whatever the tree looks like: first out, then in.
    out.iter_mut().for_each(|l| l.sort_by(|a, b| a.far.total_cmp(&b.far).then(b.turn.cmp(&a.turn))));
    out
}

/// What the rays are to find out.
pub(crate) struct Question<'a> {
    pub parts: &'a [Part<'a>],
    /// Is there material where the parts have these windings?
    pub want: &'a (dyn Fn(&[i32]) -> bool + Sync),
    /// Surfaces may have moved by this much.
    pub slack: f64,
}

impl Question<'_> {
    /// The longest piece of each ray on which the result is wrong.
    fn wrong(&self, result: &Part, rays: &[Ray], all: &Box3) -> Vec<Option<(f64, f64)>> {
        let parts: Vec<Vec<Vec<Hit>>> = self.parts.iter().map(|p| hits(p, rays, all)).collect();
        let now = hits(result, rays, all);
        (0..rays.len())
            .map(|k| {
                let mut list: Vec<(Hit, usize)> = now[k].iter().map(|h| (*h, usize::MAX)).collect();
                for (i, p) in parts.iter().enumerate() {
                    list.extend(p[k].iter().map(|h| (*h, i)));
                }
                list.sort_by(|a, b| a.0.far.total_cmp(&b.0.far));
                let mut w = vec![0i32; self.parts.len()];
                let mut there = 0;
                let mut start: Option<(f64, f64)> = None;
                let mut worst: Option<(f64, f64)> = None;
                for (h, i) in list {
                    if i == usize::MAX {
                        there -= h.turn
                    } else {
                        w[i] -= h.turn
                    }
                    let right = there == (self.want)(&w) as i32;
                    match start {
                        None if !right => start = Some((h.far, h.lean)),
                        Some((from, lean)) if right => {
                            // Where a ray leaves slowly, a small step of the surface is a long way for the ray.
                            let far = h.far - from;
                            if far * lean.min(h.lean).max(1e-3) > self.slack && worst.is_none_or(|w| far > w.1 - w.0) {
                                worst = Some((from, h.far));
                            }
                            start = None;
                        }
                        _ => {}
                    }
                }
                // Not closed: `Body::checked` would have refused it.
                worst.or(start.map(|s| (s.0, s.0)))
            })
            .collect()
    }

    /// A place where the result is not what it should be. `count` rays go through the box `region`, `aimed` ones through any
    /// triangles of the parts, as small things have many, and one through each shell of the result, up to 32 of them.
    pub fn place(&self, result: &Body, region: &Box3, count: usize, aimed: usize) -> Option<Vec3> {
        let r = Part::of(result);
        let all = self.parts.iter().fold(result.bounds.0, |b, p| b.union(p.bounds));
        let mut rng = Rng::new(0x5ec0 + result.tri.len() as u64);
        let size = region.size();
        let mut rays: Vec<Ray> = Vec::with_capacity(count + 8);
        if size.x >= 0.0 && size.y >= 0.0 && size.z >= 0.0 {
            for i in 0..count {
                let axis = i % 3;
                let [u, v] = others(axis);
                let mut x = |i: usize| along(region.min, i) + along(size, i) * rng.range(0.02, 0.98);
                rays.push(Ray { axis, at: [x(u), x(v)] });
            }
        }
        for i in 0..aimed {
            let p = &self.parts[i % self.parts.len()];
            if !p.tri.is_empty() {
                let c = p.tri[rng.below(p.tri.len() as u32) as usize].map(|v| p.pos[v as usize]);
                let (x, y) = (rng.range(0.05, 0.45), rng.range(0.05, 0.45));
                let q = c[0] * x + c[1] * y + c[2] * (1.0 - x - y);
                let [u, v] = others(i % 3);
                rays.push(Ray { axis: i % 3, at: [along(q, u), along(q, v)] });
            }
        }
        rays.extend(self.shells(result));
        crate::watch::lap("look: shells");
        // A ray can run along a wall within the tolerance. One right beside it does not do the same.
        let bad = self.wrong(&r, &rays, &all);
        crate::watch::lap("look: rays");
        for (ray, w) in rays.iter().zip(bad) {
            let Some((from, to)) = w else { continue };
            let step = 64.0 * self.slack;
            let near =
                [[1.0, 0.61], [-0.83, 0.47]].map(|d| Ray { at: [ray.at[0] + d[0] * step, ray.at[1] + d[1] * step], ..*ray });
            if self.wrong(&r, &near, &all).iter().all(Option::is_some) {
                return Some(ray.point(0.5 * (from + to)));
            }
        }
        None
    }

    /// One ray through the largest triangle of each shell, if there are several.
    fn shells(&self, b: &Body) -> Vec<Ray> {
        let (shell, n) = b.shells();
        let n = *n;
        if n < 2 {
            return Vec::new();
        }
        let mut large = vec![(0.0, 0u32); n];
        for (t, v) in b.tri.iter().enumerate() {
            let a = b.cross(t as u32).length2();
            let l = &mut large[shell[v[0] as usize] as usize];
            if a > l.0 {
                *l = (a, t as u32);
            }
        }
        large
            .iter()
            .step_by(n.div_ceil(32))
            .map(|&(_, t)| {
                let (c, n) = (b.corners(t), b.cross(t));
                let axis = (0..3).max_by(|&i, &j| along(n, i).abs().total_cmp(&along(n, j).abs())).unwrap_or(0);
                let p = c[0] * 0.37 + c[1] * 0.34 + c[2] * 0.29;
                let [u, v] = others(axis);
                Ray { axis, at: [along(p, u), along(p, v)] }
            })
            .collect()
    }
}

/// Which way the volume has to go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Change {
    More,
    Less,
    Any,
}

/// A change of a single solid: the volume goes the right way, and nothing is inside out. A place, if not.
pub(crate) fn plausible(before: &Solid, after: &Solid, change: Change) -> Result<(), &'static str> {
    let (v, w) = (before.volume(), after.volume());
    let slack = 8.0 * before.tolerance().max(after.tolerance()) * (before.area() + after.area());
    let right = match change {
        Change::More => w >= v - slack,
        Change::Less => w <= v + slack,
        Change::Any => true,
    };
    if !right || !(w > 0.0) {
        return Err("the volume went the wrong way");
    }
    let b = after.body();
    let part = [Part::of(b)];
    let q = Question { parts: &part, want: &|w| w[0] > 0, slack: 8.0 * b.tol() };
    if q.place(b, &Box3::EMPTY, 0, 0).is_some() { Err("a part of it was inside out") } else { Ok(()) }
}

/// A hollow part: right under a closed face there is wall, far from all of them there is none.
pub(crate) fn walls(before: &Solid, open: &[FaceId], thickness: f64, after: &Solid) -> Result<(), &'static str> {
    plausible(before, after, Change::Less)?;
    let (b, r) = (before.body(), after.body());
    // Opened models can have corners a little beside their surfaces. Walls as thin as that cannot be printed anyway.
    if thickness < 2e-3 * before.bounds().size().length() {
        return Ok(());
    }
    let of = before.face_of_triangle();
    let closed = |t: u32| !open.contains(&of[t as usize]);
    let n = b.tri.len() as u32;
    let mut full = 0;
    for t in (0..n).step_by(n.div_ceil(64) as usize).filter(|&t| closed(t)) {
        let [p, q, x] = b.corners(t);
        let (mid, inward) = ((p + q + x) / 3.0, -b.cross(t).unit());
        for depth in [0.5, 6.0, 25.0] {
            let at = mid + inward * (depth * thickness);
            if b.winding(at) < 1 {
                break;
            }
            let Some((d, ..)) = b.bvh().closest_if(&b.pos, &b.tri, at, f64::INFINITY, closed) else { break };
            let there = r.winding(at) > 0;
            // A slope of facets lies a bit deeper than the true surface; between two walls the hollow ends in a sharp corner.
            // Beside an opening it is not so clear where a wall is meant.
            let open = b.bvh().closest_if(&b.pos, &b.tri, at, 2.0 * thickness, |t| !closed(t)).is_some();
            if !open && (0.3..0.6).contains(&(d / thickness)) && !there {
                return Err("a wall was missing");
            }
            full += (d > 4.0 * thickness && there) as u32;
        }
    }
    if full > 0 { Err("a part of it was not hollow") } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combine::{cut, join};
    use crate::make::{Detail, ball, cuboid};
    use crate::{Job, vec3};

    fn ask(a: &Solid, b: &Solid, want: &(dyn Fn(&[i32]) -> bool + Sync), r: &Solid) -> bool {
        let parts = [Part::of(a.body()), Part::of(b.body())];
        let q = Question { parts: &parts, want, slack: 1e-4 };
        q.place(r.body(), &a.bounds().shared(&b.bounds()), 6, 0).is_none()
    }

    #[test]
    fn wrong_answers_are_noticed() {
        let j = Job::new();
        let a = cuboid(vec3(20.0, 20.0, 10.0), 1).unwrap();
        let b = ball(4.0, Detail::DRAG, 2).unwrap().moved(vec3(9.0, 9.0, 8.0)).unwrap();
        let (sum, rest) = (join(&a, &b, &j).unwrap().solid, cut(&a, &b, &j).unwrap().solid);
        let both = crate::combine::common(&a, &b, &j).unwrap().solid;
        let (or, but, and) =
            (|w: &[i32]| w[0] > 0 || w[1] > 0, |w: &[i32]| w[0] > 0 && w[1] < 1, |w: &[i32]| w[0] > 0 && w[1] > 0);
        assert!(ask(&a, &b, &or, &sum) && ask(&a, &b, &but, &rest) && ask(&a, &b, &and, &both));
        for s in [&a, &b, &rest, &both] {
            assert!(!ask(&a, &b, &or, s));
        }
        for s in [&a, &b, &sum, &both] {
            assert!(!ask(&a, &b, &but, s));
        }
        for s in [&a, &b, &sum, &rest] {
            assert!(!ask(&a, &b, &and, s));
        }
    }
    #[test]
    fn walls_that_are_missing() {
        let j = Job::new();
        let a = cuboid(vec3(40.0, 40.0, 30.0), 1).unwrap();
        let good = crate::edit::hollow(&a, &[], 1.0, 2, &j).unwrap();
        assert!(walls(&a, &[], 1.0, &good).is_ok());
        assert!(walls(&a, &[], 1.0, &a).is_err());
        let hole = cuboid(vec3(36.0, 36.0, 10.0), 3).unwrap().moved(vec3(2.0, 2.0, -5.0)).unwrap();
        assert!(walls(&a, &[], 1.0, &cut(&good, &hole, &j).unwrap().solid).is_err());
    }
    #[test]
    fn volumes_and_shells() {
        let j = Job::new();
        let a = cuboid(vec3(20.0, 20.0, 10.0), 1).unwrap();
        let hole = cuboid(vec3(5.0, 5.0, 5.0), 2).unwrap().moved(vec3(4.0, 4.0, 3.0)).unwrap();
        let b = cut(&a, &hole, &j).unwrap().solid;
        assert!(plausible(&a, &b, Change::Less).is_ok() && plausible(&a, &b, Change::Any).is_ok());
        assert!(plausible(&a, &b, Change::More).is_err());
        // A cavity turned around is a body inside of a body.
        let mut raw = b.body().raw();
        let n = b.triangles().len();
        for t in 0..n {
            if raw.tri[t].iter().all(|&v| hole.bounds().grown(0.01).contains(raw.pos[v as usize])) {
                raw.tri[t].swap(1, 2);
            }
        }
        raw.twin.clear();
        let wrong = Solid::from_raw(raw).unwrap();
        assert!(wrong.volume() > a.volume());
        assert!(plausible(&a, &wrong, Change::Any).is_err());
    }
}
