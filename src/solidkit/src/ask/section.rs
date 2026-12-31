//! Cut by a plane, as closed loops.

use crate::body::Solid;
use crate::error::FaceId;
use crate::geom::Vec3;

/// A closed loop, the solid to its left when seen from the tip of the normal: outer loops run counter-clockwise, holes
/// clockwise.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SectionLoop {
    pub points: Vec<Vec3>,
    /// The face that each piece (from point i to the next) lies on.
    pub faces: Vec<FaceId>,
}

impl Solid {
    /// Corners exactly in the plane (or within the tolerance) count as above it. So a face that lies in the plane belongs to
    /// the section if the solid is below it, and not if the solid is above.
    pub fn section(&self, origin: Vec3, normal: Vec3) -> Vec<SectionLoop> {
        let n = normal.unit();
        if self.is_empty() || n == Vec3::ZERO || !origin.is_finite() || !normal.is_finite() {
            return Vec::new();
        }
        let b = self.body();
        let tol = b.tol();
        let high = |v: u32| (b.pos[v as usize] - origin).dot(n);
        let above = |v: u32| high(v) >= -tol;
        // The side of a triangle that goes down through the plane, if there is one.
        let down = |t: u32| (3 * t..3 * t + 3).find(|&h| above(b.from(h)) && !above(b.to(h)));
        let up = |t: u32| (3 * t..3 * t + 3).find(|&h| !above(b.from(h)) && above(b.to(h)));
        let mut cut: Vec<u32> = Vec::new();
        let (size, mid) = (n.abs(), origin.dot(n));
        b.bvh().visit(
            |x| {
                let c = |i: usize| (x[i] as f64 + x[i + 3] as f64) * 0.5;
                let e = |i: usize| (x[i + 3] as f64 - x[i] as f64) * 0.5;
                (c(0) * n.x + c(1) * n.y + c(2) * n.z - mid).abs() <= e(0) * size.x + e(1) * size.y + e(2) * size.z + 2.0 * tol
            },
            |t| cut.extend(down(t).map(|_| t)),
        );
        cut.sort_unstable();
        let mut done = vec![false; cut.len()];
        let mut out = Vec::new();
        let faces = &b.topology().face_of;
        for i in 0..cut.len() {
            if done[i] {
                continue;
            }
            let mut l = SectionLoop::default();
            let mut t = cut[i];
            while let Ok(k) = cut.binary_search(&t) {
                if std::mem::replace(&mut done[k], true) {
                    break;
                }
                let (Some(h), Some(g)) = (down(t), up(t)) else { break };
                let (p, q) = (b.from(h), b.to(h));
                let (x, y) = (high(p).max(0.0), -high(q));
                let at = b.pos[p as usize].lerp(b.pos[q as usize], x / (x + y));
                let face = faces[t as usize];
                match l.points.last() {
                    // Tiny pieces are left out.
                    Some(&z) if at.distance(z) <= tol => {
                        l.faces.pop();
                        l.faces.push(face);
                    }
                    _ => {
                        l.points.push(at);
                        l.faces.push(face);
                    }
                }
                t = b.twin[g as usize] / 3;
            }
            if l.points.len() > 1 && l.points[0].distance(l.points[l.points.len() - 1]) <= tol {
                l.points.pop();
                l.faces.pop();
            }
            // Straight pieces of the same face are one.
            let m = l.points.len();
            let keep: Vec<usize> = (0..m)
                .filter(|&k| {
                    let (a, p, z) = (l.points[(k + m - 1) % m], l.points[k], l.points[(k + 1) % m]);
                    l.faces[(k + m - 1) % m] != l.faces[k] || crate::geom::point_segment(p, a, z).0 > tol
                })
                .collect();
            if keep.len() >= 3 {
                out.push(SectionLoop {
                    points: keep.iter().map(|&k| l.points[k]).collect(),
                    faces: keep.iter().map(|&k| l.faces[k]).collect(),
                });
            }
        }
        out
    }
}
