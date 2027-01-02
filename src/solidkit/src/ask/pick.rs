//! What does a ray hit? For fingers, pens and mice.

use crate::body::{Body, Solid};
use crate::error::{EdgeId, FaceId};
use crate::geom::Vec3;

/// `spread` is the opening of the ray in radians: the radius of a finger over the distance. 0 for an exact ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub from: Vec3,
    pub dir: Vec3,
    pub spread: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub face: FaceId,
    pub triangle: u32,
    pub point: Vec3,
    /// Out of the solid; exact on faces with a surface.
    pub normal: Vec3,
    pub distance: f64,
}

/// Something close to the ray, not hidden behind the surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near<T> {
    pub what: T,
    pub point: Vec3,
    /// Along the ray, and sideways from it.
    pub distance: f64,
    pub off: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Pick {
    pub face: Option<Hit>,
    pub edge: Option<Near<EdgeId>>,
    /// A corner where three or more faces meet, as its number in `positions`.
    pub corner: Option<Near<u32>>,
    /// Where the look begins it is inside the solid ([`Solid::pick_between`]): what is seen there is the cut, and nothing behind it.
    pub inside: bool,
}

/// Distance along the ray (not of length one) at which it goes through the triangle. Sides belong to the triangle, so a ray
/// cannot slip through between two of them (S. Woop, C. Benthin, I. Wald, "Watertight Ray/Triangle Intersection", 2013).
fn through(from: Vec3, dir: Vec3, c: &[Vec3; 3]) -> Option<f64> {
    let k = dir.main_axis();
    let (i, j) = ((k + 1) % 3, (k + 2) % 3);
    let (sx, sy, sz) = (dir[i] / dir[k], dir[j] / dir[k], 1.0 / dir[k]);
    let p = c.map(|p| p - from).map(|p| (p[i] - sx * p[k], p[j] - sy * p[k], sz * p[k]));
    let [a, b, c] = p;
    let (u, v, w) = (c.0 * b.1 - c.1 * b.0, a.0 * c.1 - a.1 * c.0, b.0 * a.1 - b.1 * a.0);
    if (u < 0.0 || v < 0.0 || w < 0.0) && (u > 0.0 || v > 0.0 || w > 0.0) {
        return None;
    }
    let det = u + v + w;
    (det != 0.0).then(|| (u * a.2 + v * b.2 + w * c.2) / det)
}

/// Where a ray enters and leaves a box grown by `by` plus `spread` times the distance; a quick, generous test.
#[inline]
fn meets(b: &[f32; 6], from: Vec3, inv: Vec3, spread: f64, most: f64) -> bool {
    let (mut lo, mut hi) = (0.0f64, most);
    let far = if spread > 0.0 {
        let c = (0..3).map(|i| (b[i] as f64 - from[i]).abs().max((b[i + 3] as f64 - from[i]).abs())).fold(0.0, f64::max);
        spread * c * 1.8
    } else {
        0.0
    };
    for i in 0..3 {
        let (l, h) = (b[i] as f64 - from[i] - far, b[i + 3] as f64 - from[i] + far);
        if inv[i].is_finite() {
            let (x, y) = (l * inv[i], h * inv[i]);
            lo = lo.max(x.min(y));
            hi = hi.min(x.max(y));
        } else if l > 0.0 || h < 0.0 {
            return false;
        }
    }
    // A hair of rounding must not lose a hit.
    lo <= hi * (1.0 + 1e-12) + 1e-12
}

impl Body {
    /// The first triangle on the way and the distance to it. `dir` has length one.
    pub fn first_hit(&self, from: Vec3, dir: Vec3) -> Option<(u32, f64)> {
        self.first_hit_after(from, dir, 0.0)
    }
    /// The first one that is at least this far.
    pub fn first_hit_after(&self, from: Vec3, dir: Vec3, near: f64) -> Option<(u32, f64)> {
        let inv = Vec3 { x: 1.0 / dir.x, y: 1.0 / dir.y, z: 1.0 / dir.z };
        let best = std::cell::Cell::new((u32::MAX, f64::INFINITY));
        self.bvh().visit(
            |b| meets(b, from, inv, 0.0, best.get().1),
            |t| {
                if let Some(d) = through(from, dir, &self.corners(t))
                    && d >= near
                    && (d < best.get().1 || (d == best.get().1 && t < best.get().0))
                {
                    best.set((t, d));
                }
            },
        );
        (best.get().0 != u32::MAX).then(|| best.get())
    }

    /// Outward normal at a point of triangle t.
    pub fn normal_at(&self, t: u32, p: Vec3) -> Vec3 {
        let m = self.cross(t).unit();
        match self.patches[self.patch[t as usize] as usize].surface.normal_at(p) {
            Some(n) if n.dot(m) < 0.0 => -n,
            Some(n) => n,
            None => m,
        }
    }
}

/// Points of a ray and a line piece that are closest: distance along the ray, share of the piece.
fn ray_piece(from: Vec3, dir: Vec3, a: Vec3, b: Vec3) -> (f64, f64) {
    let (u, w) = (b - a, a - from);
    let (uu, ud) = (u.length2(), u.dot(dir));
    let det = uu - ud * ud;
    let mut s = if det > 1e-14 * uu { ((w.dot(dir) * ud - w.dot(u)) / det).clamp(0.0, 1.0) } else { 0.0 };
    let mut t = (w + u * s).dot(dir);
    if t < 0.0 {
        t = 0.0;
        s = if uu > 0.0 { (-w.dot(u) / uu).clamp(0.0, 1.0) } else { 0.0 };
    }
    (t, s)
}

impl Solid {
    pub fn pick(&self, ray: Ray) -> Pick {
        self.pick_between(ray, 0.0, f64::INFINITY)
    }
    /// What the ray hits between these distances: for a solid that is shown cut open, where the rest is not there.
    pub fn pick_between(&self, ray: Ray, near: f64, far: f64) -> Pick {
        let dir = ray.dir.unit();
        if self.is_empty() || dir == Vec3::ZERO || !ray.from.is_finite() || !ray.dir.is_finite() || !ray.spread.is_finite() {
            return Pick::default();
        }
        let b = self.body();
        let top = b.topology();
        let first = b.first_hit_after(ray.from, dir, near);
        if near > 0.0 && first.is_some_and(|(t, _)| b.cross(t).dot(dir) > 0.0) {
            return Pick { inside: true, ..Pick::default() };
        }
        let first = first.filter(|h| h.1 <= far);
        let face = first.map(|(t, d)| {
            let point = ray.from + dir * d;
            Hit { face: top.face_of[t as usize], triangle: t, point, normal: b.normal_at(t, point), distance: d }
        });
        let spread = ray.spread.clamp(0.0, 0.5);
        if spread == 0.0 {
            return Pick { face, ..Pick::default() };
        }
        // Everything near the ray that is not clearly behind the hit.
        let most = first.map_or(f64::INFINITY, |h| h.1 * (1.0 + 4.0 * spread) + b.tol()).min(far);
        let there = |d: f64| d >= near && d <= far;
        let inv = Vec3 { x: 1.0 / dir.x, y: 1.0 / dir.y, z: 1.0 / dir.z };
        let mut edges: Vec<(f64, u32, Vec3, f64, f64)> = Vec::new();
        let mut corners: Vec<(f64, u32, Vec3, f64, f64)> = Vec::new();
        let f = &top.face_of;
        b.bvh().visit(
            |x| meets(x, ray.from, inv, spread, most),
            |t| {
                for h in 3 * t..3 * t + 3 {
                    let g = b.twin[h as usize];
                    let (x, y) = (f[t as usize], f[g as usize / 3]);
                    if x >= y {
                        continue;
                    }
                    let (p, q) = (b.pos[b.from(h) as usize], b.pos[b.to(h) as usize]);
                    let (d, s) = ray_piece(ray.from, dir, p, q);
                    let at = p + (q - p) * s;
                    let off = at.distance(ray.from + dir * d);
                    if off <= spread * d && there(d) {
                        edges.push((off / d, h, at, d, off));
                    }
                    for (v, p) in [(b.from(h), p), (b.to(h), q)] {
                        let d = (p - ray.from).dot(dir);
                        let off = p.distance(ray.from + dir * d);
                        if d > 0.0 && off <= spread * d && there(d) {
                            corners.push((off / d, v, p, d, off));
                        }
                    }
                }
            },
        );
        // Seen from the start of the ray, nothing may lie in front.
        let open = |p: Vec3| {
            let w = p - ray.from;
            let l = w.length();
            l < 1e-12 || b.first_hit(ray.from, w / l).is_none_or(|h| h.1 >= l * (1.0 - 1e-6) - 4.0 * b.tol())
        };
        let nearest = |list: &mut Vec<(f64, u32, Vec3, f64, f64)>, good: &dyn Fn(u32) -> bool| {
            list.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            list.dedup_by_key(|x| x.1);
            list.iter().filter(|x| good(x.1)).take(12).find(|x| open(x.2)).copied()
        };
        let edge = nearest(&mut edges, &|_| true).and_then(|x| {
            let e = top.edge_at(b, x.1)?;
            Some(Near { what: e, point: x.2, distance: x.3, off: x.4 })
        });
        let corner =
            nearest(&mut corners, &|v| top.is_corner(b, v)).map(|x| Near { what: x.1, point: x.2, distance: x.3, off: x.4 });
        Pick { face, edge, corner, inside: false }
    }

    /// Is the point inside? On the surface itself both answers are possible.
    pub fn contains(&self, p: Vec3) -> bool {
        p.is_finite() && self.body().winding(p) > 0
    }

    /// How thick is the wall behind this point of the surface, straight inward? `None` if there is nothing behind it.
    pub fn wall_thickness(&self, point: Vec3, normal: Vec3) -> Option<f64> {
        let n = normal.unit();
        if n == Vec3::ZERO || !point.is_finite() {
            return None;
        }
        // Start a little inside, so that the surface itself does not count.
        let skip = 8.0 * self.tolerance();
        self.body().first_hit(point - n * skip, -n).map(|h| h.1 + skip)
    }
}
