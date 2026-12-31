//! Faces and triangles smaller than anybody can see, as they are left where a rounding just reaches the middle of a face. They
//! are drawn into one corner, as long as every surface stays where it is.

use crate::body::{Body, Raw, Solid, next, prev};
use crate::geom::{Box3, Vec3};
use crate::mend::Mend;
use crate::surface::Surface;
use std::collections::HashSet;

/// A face that fits into a box of this many tolerances is a speck.
const SPECK: f64 = 64.0;

struct Work<'a> {
    b: &'a Body,
    m: Mend,
    pos: Vec<Vec3>,
    patch: Vec<u32>,
    touched: Vec<bool>,
    tol: f64,
}

/// Without height: what `Check::flat` counts.
fn flat(c: [Vec3; 3], tol: f64) -> bool {
    way(c).length() < 0.5 * tol * longest(c)
}

fn longest(c: [Vec3; 3]) -> f64 {
    c[0].distance(c[1]).max(c[1].distance(c[2])).max(c[2].distance(c[0]))
}

fn way(c: [Vec3; 3]) -> Vec3 {
    (c[1] - c[0]).cross(c[2] - c[0])
}

/// The same solid without them. If that is not possible without damage, or if there are none, it comes back as it was.
pub(crate) fn without_specks(s: Solid) -> Solid {
    let thin = thin(s.body());
    without(s, thin, true)
}

/// Only without the triangles that have no height and were in none of the `old` ones: what a file brought along is not touched.
pub(crate) fn without_new_flats(s: Solid, old: &[&Solid]) -> Solid {
    let key = |b: &Body, t: u32| {
        let mut c = b.corners(t).map(|p| [p.x, p.y, p.z].map(f64::to_bits));
        c.sort_unstable();
        c
    };
    let mut new = thin(s.body());
    if !new.is_empty() {
        let known: HashSet<_> = old.iter().flat_map(|o| thin(o.body()).into_iter().map(|t| key(o.body(), t))).collect();
        new.retain(|&t| !known.contains(&key(s.body(), t)));
    }
    without(s, new, false)
}

fn thin(b: &Body) -> Vec<u32> {
    crate::par::which(b.tri.len(), |t| flat(b.corners(t as u32), b.tol()))
}

fn without(s: Solid, thin: Vec<u32>, look_at_faces: bool) -> Solid {
    if thin.is_empty() && !look_at_faces {
        return s;
    }
    let b = s.body();
    let tol = b.tol();
    let faces = s.faces();
    let mut around = vec![Box3::EMPTY; faces.len()];
    for (t, &f) in s.face_of_triangle().iter().enumerate() {
        let a = &mut around[f as usize];
        *a = a.union(Box3::of(b.corners(t as u32)));
    }
    let small: Vec<u32> =
        (0..faces.len() as u32).filter(|&f| look_at_faces && around[f as usize].size().length() <= SPECK * tol).collect();
    if thin.is_empty() && small.is_empty() {
        return s;
    }
    let m = Mend::new(b.tri.clone(), b.twin.clone(), b.pos.len());
    let mut w = Work { b, m, pos: b.pos.clone(), patch: b.patch.clone(), touched: vec![false; b.tri.len()], tol };
    let mut changed = false;
    if !small.is_empty() {
        let mut corners: Vec<Vec<u32>> = vec![Vec::new(); faces.len()];
        for (t, &f) in s.face_of_triangle().iter().enumerate() {
            if around[f as usize].size().length() <= SPECK * tol {
                corners[f as usize].extend(b.tri[t]);
            }
        }
        for f in small {
            let mut l = std::mem::take(&mut corners[f as usize]);
            l.sort_unstable();
            l.dedup();
            changed |= w.draw_together(&l, &[around[f as usize].center()]);
        }
    }
    let mut left = thin;
    for _ in 0..16 {
        let mut next = Vec::new();
        for t in left {
            if w.m.dead[t as usize] || !flat(w.corners(t), tol) {
                continue;
            }
            // One around it can be without height afterwards.
            let around: Vec<u32> = w.m.tri[t as usize].iter().flat_map(|&v| w.m.fan(v)).map(|h| h / 3).collect();
            if w.without(t) {
                changed = true;
                next.extend(around);
            }
            next.push(t);
        }
        next.sort_unstable();
        next.dedup();
        left = next;
        if left.is_empty() {
            break;
        }
    }
    if !changed {
        return s;
    }
    w.solid().unwrap_or(s)
}

impl Work<'_> {
    fn corners(&self, t: u32) -> [Vec3; 3] {
        self.m.tri[t as usize].map(|v| self.pos[v as usize])
    }
    /// Can this corner be at p without leaving its surfaces? Some corners are a bit beside them already; no farther, then. A free
    /// form is what its triangles are: along them a corner can go.
    fn fits(&self, v: u32, p: Vec3) -> bool {
        let old = self.pos[v as usize];
        self.m.fan(v).iter().all(|&h| match &self.b.patches[self.patch[h as usize / 3] as usize].surface {
            Surface::Free => {
                self.b.pos[v as usize].distance(p) <= self.tol
                    || (p - old).dot(way(self.corners(h / 3)).unit()).abs() <= 0.5 * self.tol
            }
            s => s.distance(p) <= (2.0 * self.tol).max(s.distance(old) + 0.01 * self.tol),
        })
    }
    /// Draws these corners into one, at the first of the places where that does no harm.
    fn draw_together(&mut self, list: &[u32], places: &[Vec3]) -> bool {
        let all = |v: u32| list.binary_search(&v).is_ok();
        if list.len() < 2 || list.iter().any(|&v| self.m.start[v as usize] == u32::MAX) {
            return false;
        }
        for &p in places {
            if !list.iter().all(|&v| self.fits(v, p)) {
                continue;
            }
            // The triangles around must keep their direction, and no more than before may be without height. There are fewer
            // triangles each time, so this comes to an end.
            let (mut before, mut after, mut harm) = (0, 0, false);
            let mut fans: Vec<u32> = list.iter().flat_map(|&v| self.m.fan(v)).map(|h| h / 3).collect();
            fans.sort_unstable();
            fans.dedup();
            for t in fans {
                let c = self.m.tri[t as usize];
                let (old, new) = (c.map(|v| self.pos[v as usize]), c.map(|v| if all(v) { p } else { self.pos[v as usize] }));
                let thin = flat(old, self.tol);
                before += thin as u32;
                if c.iter().filter(|v| all(**v)).count() < 2 {
                    after += flat(new, self.tol) as u32;
                    harm |= !thin && way(old).dot(way(new)) <= 0.0;
                }
            }
            harm |= after > before;
            if harm {
                continue;
            }
            let before =
                (self.m.tri.clone(), self.m.twin.clone(), self.m.dead.clone(), self.m.start.clone(), self.touched.clone());
            list.iter().flat_map(|&v| self.m.fan(v)).for_each(|h| self.touched[h as usize / 3] = true);
            // Side by side, until one corner is left.
            let mut left = list.to_vec();
            while left.len() > 1 {
                let side = left.iter().find_map(|&v| {
                    let ok = |h: &u32| all(self.m.to(*h)) && self.m.can_collapse(*h);
                    self.m.fan(v).into_iter().find(ok)
                });
                let Some(h) = side else { break };
                let gone = self.m.from(h);
                self.m.collapse(h);
                left.retain(|&v| v != gone);
            }
            if left.len() == 1 {
                self.pos[left[0] as usize] = p;
                return true;
            }
            (self.m.tri, self.m.twin, self.m.dead, self.m.start, self.touched) = before;
        }
        false
    }
    /// Gets rid of a triangle without height: by its shortest side, or by swapping its longest one.
    fn without(&mut self, t: u32) -> bool {
        let long = |w: &Self, h: u32| w.pos[w.m.from(h) as usize].distance(w.pos[w.m.to(h) as usize]);
        let mut sides = [3 * t, 3 * t + 1, 3 * t + 2];
        sides.sort_by(|&x, &y| long(self, x).total_cmp(&long(self, y)));
        let (u, v) = (self.m.from(sides[0]), self.m.to(sides[0]));
        let (p, q) = (self.pos[u as usize], self.pos[v as usize]);
        if p.distance(q) <= SPECK * self.tol && self.draw_together(&[u.min(v), u.max(v)], &[p, q, p.lerp(q, 0.5)]) {
            return true;
        }
        let h = sides[2];
        let g = self.m.twin[h as usize];
        let (w, n) = (h as usize / 3, g as usize / 3);
        // The tip lies on the longest side, so the neighbor there can have it.
        let tip = self.m.from(prev(h));
        if !self.m.can_flip(h) || !self.fits(tip, self.pos[tip as usize]) || self.m.from(next(h)) == tip {
            return false;
        }
        // Along a border that is nearly straight it takes several swaps in a row until a triangle comes out that has height, so each
        // one has to be better than before, but not yet good.
        let old = way(self.corners(n as u32));
        let high = |c: [Vec3; 3]| way(c).length() / longest(c).max(1e-300);
        let least = high(self.corners(t)).min(high(self.corners(n as u32)));
        let good = |c: [u32; 3]| {
            let c = c.map(|v| self.pos[v as usize]);
            high(c) > least && way(c).dot(old) > 0.0
        };
        if !self.m.flipped(h).into_iter().all(good) {
            return false;
        }
        self.m.flip(h);
        self.patch[w] = self.patch[n];
        (self.touched[w], self.touched[n]) = (true, true);
        true
    }
    fn solid(self) -> Option<Solid> {
        let mut raw = Raw { patches: self.b.patches.clone(), grain: self.b.grain, ..Raw::default() };
        let mut corner = vec![u32::MAX; self.pos.len()];
        let mut patch = vec![u32::MAX; raw.patches.len()];
        let mut touched = Vec::new();
        for t in (0..self.m.tri.len()).filter(|&t| !self.m.dead[t]) {
            if self.touched[t] {
                touched.push(raw.tri.len() as u32);
            }
            raw.tri.push(self.m.tri[t].map(|v| {
                let n = &mut corner[v as usize];
                if *n == u32::MAX {
                    *n = raw.pos.len() as u32;
                    raw.pos.push(self.pos[v as usize]);
                }
                *n
            }));
            patch[self.patch[t] as usize] = 0;
            raw.patch.push(self.patch[t]);
        }
        let mut n = 0;
        let mut keep = patch.iter_mut().map(|p| {
            let used = *p == 0;
            if used {
                *p = n;
                n += 1;
            }
            used
        });
        raw.patches.retain(|_| keep.next().unwrap_or(false));
        raw.patch.iter_mut().for_each(|p| *p = patch[*p as usize]);
        let s = Solid::from_raw(raw).ok()?;
        // A corner that goes a little way along its surface may not come to lie on another wall by it.
        let around: Vec<Box3> = touched.iter().map(|&t| Box3::of(s.body().corners(t))).collect();
        let sound = s.body().running_into(&touched).is_empty() && !s.body().has_contacts(&around, 0.0);
        sound.then_some(s)
    }
}
