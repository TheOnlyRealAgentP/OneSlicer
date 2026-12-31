//! Distances between solids: the smallest gap, and how far two shapes differ.

use crate::body::{Body, Solid};
use crate::error::Result;
use crate::exact::orient3d;
use crate::geom::{Vec3, closest_on_triangle};
use crate::job::{Job, Stage};
use crate::par;
use rayon::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    /// 0 when the solids touch or overlap.
    pub distance: f64,
    /// The closest points on the first and on the second solid.
    pub points: [Vec3; 2],
}

/// How far the surface of one solid is from the surface of another.
#[derive(Clone, Debug, PartialEq)]
pub struct Deviation {
    pub largest: f64,
    /// Where the largest distance was found, on the first solid.
    pub at: Vec3,
    pub mean: f64,
    /// The true largest distance is at most this much larger.
    pub unsure: f64,
    /// Distance of each corner of the first solid, for coloring.
    pub corners: Vec<f64>,
}

/// Closest points of two pieces of line (Ericson, Real-Time Collision Detection, 5.1.9).
fn pieces(p: Vec3, q: Vec3, r: Vec3, s: Vec3) -> (Vec3, Vec3) {
    let (u, v, w) = (q - p, s - r, p - r);
    let (a, e, f) = (u.length2(), v.length2(), v.dot(w));
    let (b, c) = (u.dot(v), u.dot(w));
    let det = a * e - b * b;
    let mut x = if det > 1e-14 * a * e { ((b * f - c * e) / det).clamp(0.0, 1.0) } else { 0.0 };
    let mut y = if e > 0.0 { (b * x + f) / e } else { 0.0 };
    if !(0.0..=1.0).contains(&y) {
        y = y.clamp(0.0, 1.0);
        x = if a > 0.0 { ((b * y - c) / a).clamp(0.0, 1.0) } else { 0.0 };
    }
    (p + u * x, r + v * y)
}

/// Does the way from p to q go through the triangle?
fn pierces(p: Vec3, q: Vec3, t: &[Vec3; 3]) -> bool {
    let (x, y) = (orient3d(t[0], t[1], t[2], p), orient3d(t[0], t[1], t[2], q));
    if x * y > 0.0 || (x == 0.0 && y == 0.0) {
        return false;
    }
    let s = [orient3d(p, q, t[0], t[1]), orient3d(p, q, t[1], t[2]), orient3d(p, q, t[2], t[0])];
    s.iter().all(|&s| s >= 0.0) || s.iter().all(|&s| s <= 0.0)
}

fn triangles(a: &[Vec3; 3], b: &[Vec3; 3]) -> (f64, Vec3, Vec3) {
    for i in 0..3 {
        for (x, y, swap) in [(a, b, false), (b, a, true)] {
            let (p, q) = (x[i], x[(i + 1) % 3]);
            if pierces(p, q, y) {
                let n = (y[1] - y[0]).cross(y[2] - y[0]);
                let (u, v) = ((p - y[0]).dot(n).abs(), (q - y[0]).dot(n).abs());
                let m = p.lerp(q, if u + v > 0.0 { u / (u + v) } else { 0.5 });
                return if swap { (0.0, m, m) } else { (0.0, m, m) };
            }
        }
    }
    let mut best = (f64::INFINITY, a[0], b[0]);
    let mut take = |p: Vec3, q: Vec3| {
        let d = (p - q).length2();
        if d < best.0 {
            best = (d, p, q);
        }
    };
    for i in 0..3 {
        take(a[i], closest_on_triangle(a[i], b[0], b[1], b[2]));
        take(closest_on_triangle(b[i], a[0], a[1], a[2]), b[i]);
        for j in 0..3 {
            let (p, q) = pieces(a[i], a[(i + 1) % 3], b[j], b[(j + 1) % 3]);
            take(p, q);
        }
    }
    (best.0.sqrt(), best.1, best.2)
}

impl Solid {
    /// `None` if one of them is empty.
    pub fn distance_to(&self, other: &Solid) -> Option<Gap> {
        if self.is_empty() || other.is_empty() {
            return None;
        }
        let (a, b) = (self.body(), other.body());
        // One inside the other: they overlap without their surfaces meeting.
        for (x, y) in [(a, b), (b, a)] {
            if y.winding(x.pos[0]) > 0 {
                return Some(Gap { distance: 0.0, points: [x.pos[0]; 2] });
            }
        }
        let mut best = (f64::INFINITY, Vec3::ZERO, Vec3::ZERO);
        a.bvh().closest_pairs(b.bvh(), &mut |t, u, far| {
            let r = triangles(&a.corners(t), &b.corners(u));
            if r.0 < best.0 {
                best = r;
            }
            far.min(r.0)
        });
        Some(Gap { distance: best.0, points: [best.1, best.2] })
    }

    /// Distance of a point from the surface and the closest point there.
    pub fn distance_from_surface(&self, p: Vec3) -> Option<(f64, Vec3)> {
        let b = self.body();
        if !p.is_finite() {
            return None;
        }
        b.bvh().closest(&b.pos, &b.tri, p, f64::INFINITY).map(|x| (x.0, x.2))
    }

    /// How far this surface is from the other one. Call it both ways to see parts that are missing here.
    pub fn deviation_from(&self, other: &Solid, job: &Job) -> Result<Deviation> {
        job.stage(Stage::Measuring, 0.0);
        let (a, b) = (self.body(), other.body());
        if a.tri.is_empty() || b.tri.is_empty() {
            return Err(crate::Error::bad("nothing to compare"));
        }
        let near = |p: Vec3| b.bvh().closest(&b.pos, &b.tri, p, f64::INFINITY).map_or((0.0, 0), |x| (x.0, x.1));
        let step = 1024;
        let parts: Vec<Vec<(f64, u32)>> = (0..a.pos.len().div_ceil(step))
            .into_par_iter()
            .map(|c| {
                job.check()?;
                Ok(a.pos[c * step..((c + 1) * step).min(a.pos.len())].iter().map(|&p| near(p)).collect())
            })
            .collect::<Result<_>>()?;
        let at = par::concat(&parts);
        let corners: Vec<f64> = at.iter().map(|x| x.0).collect();
        let worst = corners.iter().enumerate().fold((0.0, 0), |m, (i, &d)| if d > m.0 { (d, i) } else { m });
        let tol = a.tol().max(b.tol());
        let floor = worst.0;
        // Inside a triangle the distance can be larger than at its corners. The distance from one triangle of the other
        // solid is largest at a corner, so if all three corners are close to the same one, nothing is hidden in between.
        let step = 512;
        let n = a.tri.len();
        let found: Vec<(f64, Vec3, f64, f64, f64)> = (0..n.div_ceil(step))
            .into_par_iter()
            .map(|c| {
                job.check()?;
                let (mut best, mut place, mut unsure) = (floor, a.pos[worst.1], 0.0f64);
                let (mut sum, mut area) = (0.0, 0.0);
                let mut stack: Vec<([Vec3; 3], [(f64, u32); 3], u32)> = Vec::new();
                for t in c * step..((c + 1) * step).min(n) {
                    let v = a.tri[t];
                    let w = a.cross(t as u32).length();
                    stack.push((a.corners(t as u32), v.map(|v| at[v as usize]), 0));
                    while let Some((p, d, depth)) = stack.pop() {
                        let share = w / 4f64.powi(depth as i32);
                        let on = |t: u32| {
                            let c = b.corners(t);
                            p.iter().map(|&q| closest_on_triangle(q, c[0], c[1], c[2]).distance(q)).fold(0.0, f64::max)
                        };
                        let most = d.iter().map(|x| on(x.1)).fold(f64::INFINITY, f64::min);
                        let slack = (0.05 * best).max(4.0 * tol);
                        if most <= best + slack || depth >= 7 {
                            unsure = unsure.max(most - best);
                            sum += share * (d[0].0 + d[1].0 + d[2].0) / 3.0;
                            area += share;
                            continue;
                        }
                        let m = [0, 1, 2].map(|i| (p[i] + p[(i + 1) % 3]) * 0.5);
                        let e = m.map(near);
                        for i in 0..3 {
                            if e[i].0 > best {
                                (best, place) = (e[i].0, m[i]);
                            }
                        }
                        stack.push((m, e, depth + 1));
                        for i in 0..3 {
                            stack.push(([p[i], m[i], m[(i + 2) % 3]], [d[i], e[i], e[(i + 2) % 3]], depth + 1));
                        }
                    }
                }
                // `unsure` was measured against a best that has grown since.
                Ok((best, place, unsure + best, sum, area))
            })
            .collect::<Result<_>>()?;
        let mut out = Deviation { largest: floor, at: a.pos[worst.1], mean: 0.0, unsure: 0.0, corners };
        let (mut most, mut sum, mut area) = (0.0f64, 0.0, 0.0);
        for (d, p, m, s, w) in found {
            if d > out.largest {
                (out.largest, out.at) = (d, p);
            }
            most = most.max(m);
            sum += s;
            area += w;
        }
        out.mean = if area > 0.0 { sum / area } else { 0.0 };
        out.unsure = (most - out.largest).max(0.0);
        Ok(out)
    }

    /// Places where the wall is thinner than `limit`: point on the surface, triangle, thickness. Thinnest first.
    pub fn thinnest(&self, limit: f64, job: &Job) -> Result<Vec<(Vec3, u32, f64)>> {
        job.stage(Stage::Measuring, 0.0);
        let b: &Body = self.body();
        let step = 512;
        let n = b.tri.len();
        let parts: Vec<Vec<(Vec3, u32, f64)>> = (0..n.div_ceil(step))
            .into_par_iter()
            .map(|c| {
                job.check()?;
                let mut out = Vec::new();
                for t in c * step..((c + 1) * step).min(n) {
                    let [p, q, r] = b.corners(t as u32);
                    let m = b.cross(t as u32);
                    let mid = (p + q + r) / 3.0;
                    if let Some(d) = self.wall_thickness(mid, m)
                        && d < limit
                    {
                        out.push((mid, t as u32, d));
                    }
                }
                Ok(out)
            })
            .collect::<Result<_>>()?;
        let mut all: Vec<(Vec3, u32, f64)> = parts.concat();
        all.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.1.cmp(&b.1)));
        Ok(all)
    }
}
