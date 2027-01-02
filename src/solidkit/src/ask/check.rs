//! Is the solid as it should be? Closed, oriented and manifold it always is; here are the things that no proof can promise.

use crate::body::{Body, Solid};
use crate::bvh::Bvh;
use crate::error::Result;
use crate::geom::{Box3, Vec3};
use crate::job::{Job, Stage};
use rayon::prelude::*;
use std::borrow::Cow;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Check {
    /// Pairs of triangles that run through each other for more than the tolerance, and up to 100 of them with a place.
    pub crossings: usize,
    pub places: Vec<(u32, u32, Vec3)>,
    /// Pairs of triangles that lie on each other: a wall without thickness, or two parts that touch with their faces.
    pub contacts: usize,
    /// Triangles lower than half the tolerance.
    pub flat: usize,
    pub shortest_side: f64,
    pub shells: usize,
    /// Shells that are inside out: a cavity outside of everything, or a body inside a body.
    pub misplaced_shells: usize,
}

impl Check {
    pub fn is_clean(&self) -> bool {
        self.crossings == 0 && self.contacts == 0 && self.flat == 0 && self.misplaced_shells == 0
    }
}

/// The piece that two triangles share, if they really run through each other: longer than `tol`, with corners farther than
/// `tol` on both sides of each plane.
fn crossing(p: &[Vec3; 3], q: &[Vec3; 3], tol: f64) -> Option<Vec3> {
    let heights = |t: &[Vec3; 3], o: &[Vec3; 3]| {
        let n = (t[1] - t[0]).cross(t[2] - t[0]).unit();
        (n, o.map(|x| (x - t[0]).dot(n)))
    };
    let both = |h: &[f64; 3]| h.iter().any(|&x| x > tol) && h.iter().any(|&x| x < -tol);
    let (n, hq) = heights(p, q);
    if !both(&hq) {
        return None;
    }
    let (m, hp) = heights(q, p);
    if !both(&hp) {
        return None;
    }
    // Along the line that both planes share: from where to where is each triangle?
    let d = n.cross(m).unit();
    let span = |t: &[Vec3; 3], h: &[f64; 3]| {
        let mut s = (f64::INFINITY, f64::NEG_INFINITY, Vec3::ZERO);
        for i in 0..3 {
            let j = (i + 1) % 3;
            if (h[i] > 0.0) != (h[j] > 0.0) {
                let x = t[i].lerp(t[j], h[i] / (h[i] - h[j]));
                let a = x.dot(d);
                s = (s.0.min(a), s.1.max(a), if a <= s.0 { x } else { s.2 });
            }
        }
        s
    };
    let (a, b) = (span(p, &hp), span(q, &hq));
    let (lo, hi) = (a.0.max(b.0), a.1.min(b.1));
    (hi - lo > 2.0 * tol).then(|| a.2 + d * ((lo + hi) * 0.5 - a.0))
}

/// The box around the place where two triangles lie on each other: over more than `width`, and nowhere there farther apart
/// than `gap`. Neighbors with a sharp edge between them do not count, as they part quicker than that.
pub(crate) fn contact(p: &[Vec3; 3], q: &[Vec3; 3], gap: f64, width: f64) -> Option<Box3> {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let m = (q[1] - q[0]).cross(q[2] - q[0]);
    let both = n.length2() * m.length2();
    if !(n.cross(m).length2() * 64.0 <= both) || both <= 0.0 {
        return None;
    }
    let n = n.unit();
    let h = q.map(|x| (x - p[0]).dot(n));
    if h.iter().all(|&h| h > gap) || h.iter().all(|&h| h < -gap) {
        return None;
    }
    // The part of q that lies over p. Three cuts make at most six corners out of three.
    let (mut list, mut count) = ([Vec3::ZERO; 8], 3);
    list[..3].copy_from_slice(q);
    for i in 0..3 {
        let inward = n.cross(p[(i + 1) % 3] - p[i]).unit();
        let (old, k) = (list, count);
        count = 0;
        for j in 0..k {
            let (x, y) = (old[j], old[(j + 1) % k]);
            let (a, b) = ((x - p[i]).dot(inward), (y - p[i]).dot(inward));
            if a >= 0.0 {
                list[count] = x;
                count += 1;
            }
            if (a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0) {
                list[count] = x.lerp(y, a / (a - b));
                count += 1;
            }
        }
        if count < 3 {
            return None;
        }
    }
    let part = &list[..count];
    if part.iter().any(|x| (*x - p[0]).dot(n).abs() > gap) {
        return None;
    }
    let twice = part.windows(2).fold(Vec3::ZERO, |a, w| a + (w[0] - part[0]).cross(w[1] - part[0])).length();
    let long = part.iter().flat_map(|x| part.iter().map(|y| x.distance(*y))).fold(0.0, f64::max);
    (twice > 2.0 * width * long).then(|| Box3::of(part.iter().copied()))
}

/// Do two triangles of one solid with this number of common corners lie on each other? At a common corner there can be a
/// knife's edge, which is thin over a longer way without being wrong.
fn lie(p: &[Vec3; 3], q: &[Vec3; 3], shared: usize, tol: f64) -> Option<Box3> {
    contact(p, q, 0.5 * tol, if shared > 0 { 256.0 * tol } else { 8.0 * tol })
}

impl Body {
    /// How many corners do two triangles have in common?
    fn shared(&self, t: u32, u: u32) -> usize {
        self.tri[t as usize].iter().filter(|v| self.tri[u as usize].contains(v)).count()
    }
    /// Number of shells, and how many of them are bodies inside of bodies or cavities outside of any.
    pub fn misplaced_shells(&self) -> (usize, usize) {
        let (shell, n) = self.shells();
        let n = *n;
        if n < 2 {
            return (n, 0);
        }
        let mut some = vec![(0.0, 0); n];
        for (t, v) in self.tri.iter().enumerate() {
            let s = &mut some[shell[v[0] as usize] as usize];
            let a = self.cross(t as u32).length2();
            if a > s.0 {
                *s = (a, t as u32);
            }
        }
        // Right outside of a shell there must be nothing, right inside there must be solid, once.
        // Next to a thin wall a step can lead through it: then a smaller one has to do.
        let bad = |t: u32| {
            let [p, q, r] = self.corners(t);
            let n = self.cross(t).unit() * self.tol();
            // Another part of the surface can touch the shell in just this point or along a line through it: ask elsewhere, too.
            [(0.33, 0.35), (0.62, 0.17), (0.12, 0.21), (0.17, 0.68)].iter().all(|&(u, v)| {
                let m = p + (q - p) * u + (r - p) * v;
                [8.0, 2.0, 0.5].iter().all(|&s| self.winding(m + n * s) != 0 || self.winding(m - n * s) != 1)
            })
        };
        (n, some.iter().filter(|s| bad(s.1)).count())
    }

    /// What the questions about these triangles need: the tree of their neighborhood, or the one of everything when it is there or they are many.
    fn around(&self, list: &[u32], tol: f64) -> Cow<'_, Bvh> {
        if self.bvh.get().is_some() || list.len() > self.tri.len() / 4 {
            return Cow::Borrowed(self.bvh());
        }
        let region = list.iter().fold(Box3::EMPTY, |b, &t| b.union(Box3::of(self.corners(t))));
        Cow::Owned(self.near(&region.grown(2.0 * tol)))
    }
    /// Does one of these triangles run through any other, or lie on it?
    pub fn runs_into_itself(&self, list: &[u32]) -> bool {
        let tol = self.tol();
        let tree = self.around(list, tol);
        if list.len() < 1024 {
            return list.iter().any(|&t| self.runs(t, tol, &tree));
        }
        list.par_iter().with_min_len(256).any(|&t| self.runs(t, tol, &tree))
    }
    /// The same two questions, but they can be stopped.
    pub fn runs_into_itself_or_stops(&self, list: &[u32], job: &Job) -> Result<bool> {
        let tol = self.tol();
        let tree = self.around(list, tol);
        let found = list.par_iter().with_min_len(256).any(|&t| job.is_canceled() || self.runs(t, tol, &tree));
        job.check()?;
        Ok(found)
    }
    pub fn running_into_or_stops(&self, list: &[u32], job: &Job) -> Result<Vec<u32>> {
        let tol = self.tol();
        let tree = self.around(list, tol);
        let found = list.par_iter().with_min_len(256).copied().filter(|&t| !job.is_canceled() && self.runs(t, tol, &tree)).collect();
        job.check()?;
        Ok(found)
    }
    /// Do two triangles lie on each other in one of these boxes?
    pub fn has_contacts(&self, places: &[Box3], margin: f64) -> bool {
        let tol = self.tol();
        let mut list: Vec<u32> = Vec::new();
        let all = places.iter().fold(Box3::EMPTY, |a, b| a.union(*b)).grown(margin.max(tol));
        // (a triangle that reaches into one of the places can be long: others lie on it anywhere)
        let first = self.bvh.get().map_or_else(|| Cow::Owned(self.near(&all)), Cow::Borrowed);
        for b in places {
            let b = b.grown(margin.max(tol));
            first.near_box(&b, |t| list.extend(b.touches(&Box3::of(self.corners(t))).then_some(t)));
            if list.len() > 2 * self.tri.len() {
                list.sort_unstable();
                list.dedup();
            }
        }
        list.sort_unstable();
        list.dedup();
        let tree = self.around(&list, tol);
        let lies = |&t: &u32| {
            let p = self.corners(t);
            let around = Box3::of(p).grown(tol);
            let mut found = false;
            tree.near_box(&around, |u| {
                // Always in the same order, as the answer can depend on it. The other one need not be in the list.
                let (x, y) = (self.corners(t.min(u)), self.corners(t.max(u)));
                found |= !found && u != t && lie(&x, &y, self.shared(t, u), tol).is_some();
            });
            found
        };
        if list.len() < 1024 { list.iter().any(lies) } else { list.par_iter().with_min_len(256).any(lies) }
    }
    /// Those of these triangles that run through others.
    pub fn running_into(&self, list: &[u32]) -> Vec<u32> {
        let tol = self.tol();
        let tree = self.around(list, tol);
        list.par_iter().with_min_len(256).copied().filter(|&t| self.runs(t, tol, &tree)).collect()
    }
    fn runs(&self, t: u32, tol: f64, tree: &Bvh) -> bool {
        let p = self.corners(t);
        let around = Box3::of(p).grown(tol);
        let mut found = false;
        // What lies in one flat face and looks the same way can't run through itself or lie on itself; a large face with many holes has thousands of such
        // pairs for every one that counts.
        let patch = self.patch[t as usize];
        let flat = matches!(self.patches[patch as usize].surface, crate::Surface::Plane { .. }).then(|| self.cross(t));
        tree.near_box(&around, |u| {
            if self.patch[u as usize] == patch && u != t && flat.is_some_and(|n| n.dot(self.cross(u)) > 0.0) {
                return;
            }
            let q = self.corners(u);
            if found || u == t || !around.touches(&Box3::of(q)) {
                return;
            }
            let shared = self.shared(t, u);
            found = (shared < 2 && crossing(&p, &q, tol).is_some()) || lie(&p, &q, shared, tol).is_some();
        });
        found
    }
}

impl Solid {
    pub fn check(&self, job: &Job) -> Result<Check> {
        job.stage(Stage::Checking, 0.0);
        let mut c = Check { shortest_side: f64::INFINITY, ..Check::default() };
        let b = self.body();
        if self.is_empty() {
            return Ok(c);
        }
        let tol = b.tol();
        for (t, v) in b.tri.iter().enumerate() {
            let p = v.map(|v| b.pos[v as usize]);
            let s = [0, 1, 2].map(|i| p[i].distance(p[(i + 1) % 3]));
            let long = s[0].max(s[1]).max(s[2]);
            c.shortest_side = c.shortest_side.min(s[0]).min(s[1]).min(s[2]);
            c.flat += (b.cross(t as u32).length() < 0.5 * tol * long) as usize;
        }
        let tree = b.bvh();
        let most = job.limits().bytes / 64;
        let pairs = tree.own_pairs(0.0, most, job, |x, y, out: &mut Vec<(u32, u32, Vec3, bool)>| {
            for &t in tree.triangles(x) {
                let p = b.corners(t);
                let around = Box3::of(p).grown(tol);
                for &u in tree.triangles(y) {
                    let q = b.corners(u);
                    if (x == y && u <= t) || !around.touches(&Box3::of(q)) {
                        continue;
                    }
                    let shared = b.shared(t, u);
                    // Neighbors share a side: they can fold back onto each other, but not cross.
                    if shared < 2
                        && let Some(at) = crossing(&p, &q, tol)
                    {
                        out.push((t.min(u), t.max(u), at, true));
                    } else if let Some(at) = lie(&p, &q, shared, tol) {
                        out.push((t.min(u), t.max(u), at.center(), false));
                    }
                }
            }
        })?;
        c.crossings = pairs.iter().filter(|x| x.3).count();
        c.contacts = pairs.len() - c.crossings;
        c.places = pairs.into_iter().map(|x| (x.0, x.1, x.2)).collect();
        c.places.sort_by_key(|x| (x.0, x.1));
        c.places.truncate(100);
        (c.shells, c.misplaced_shells) = b.misplaced_shells();
        Ok(c)
    }
}
