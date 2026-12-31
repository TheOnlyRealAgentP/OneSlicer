//! What the graphics card needs.

use crate::body::{Solid, next, prev};
use crate::error::{FaceId, Result};
use crate::geom::Vec3;
use crate::job::Job;
use crate::make::Detail;
use crate::surface::Surface;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draw {
    /// Draw round faces at least this fine; coarser solids are refined for the picture. `None`: as they are.
    pub detail: Option<Detail>,
    /// On free-form faces, kinks of more than this many degrees are drawn as lines and break the shading.
    pub crease: f64,
}

impl Default for Draw {
    fn default() -> Self {
        Draw { detail: None, crease: 30.0 }
    }
}

/// A line made of `count` points of `Picture::lines`, starting with number `first`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strip {
    pub first: u32,
    pub count: u32,
    /// Position in `Solid::edges`, or `u32::MAX` for a crease inside a free-form face.
    pub edge: u32,
    /// The faces run into each other smoothly: draw it thin or not at all.
    pub smooth: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub face_of_triangle: Vec<FaceId>,
    pub lines: Vec<[f32; 3]>,
    pub strips: Vec<Strip>,
}

fn small(p: Vec3) -> [f32; 3] {
    [p.x as f32, p.y as f32, p.z as f32]
}

impl Solid {
    pub fn picture(&self, draw: &Draw, job: &Job) -> Result<Picture> {
        if let Some(d) = draw.detail {
            let fine = self.refined_where(d, vec![true; self.patches().len()], false, job)?;
            if !fine.is_same(self) {
                return fine.picture(&Draw { detail: None, ..*draw }, job);
            }
        }
        job.check()?;
        let b = self.body();
        let mut out = Picture::default();
        if self.is_empty() {
            return Ok(out);
        }
        let top = b.topology();
        let cos = libm::cos(draw.crease.clamp(0.0, 180.0).to_radians());
        let n = b.tri.len();
        let flat: Vec<Vec3> = (0..n as u32).map(|t| b.cross(t)).collect();
        let free: Vec<bool> = b.patches.iter().map(|p| matches!(p.surface, Surface::Free | Surface::Stretched(_))).collect();
        // Does the shading go on across this side?
        let on = |h: u32| {
            let (t, u) = (h as usize / 3, b.twin[h as usize] as usize / 3);
            if top.face_of[t] != top.face_of[u] {
                return false;
            }
            let (m, n) = (flat[t], flat[u]);
            !free[b.patch[t] as usize] || m.dot(n) >= cos * (m.length2() * n.length2()).sqrt()
        };
        out.positions.reserve(b.pos.len() + b.pos.len() / 4);
        out.normals.reserve(b.pos.len() + b.pos.len() / 4);
        let mut tri = vec![[u32::MAX; 3]; n];
        for h0 in 0..3 * n as u32 {
            if tri[h0 as usize / 3][h0 as usize % 3] != u32::MAX {
                continue;
            }
            // Turn back to where the shading breaks, then forward through the whole sector.
            let mut start = h0;
            while on(start) {
                start = next(b.twin[start as usize]);
                if start == h0 {
                    break;
                }
            }
            let p = b.pos[b.from(h0) as usize];
            let v = out.positions.len() as u32;
            let mut sum = Vec3::ZERO;
            let mut h = start;
            loop {
                let t = h as usize / 3;
                tri[t][h as usize % 3] = v;
                let (x, y) = ((b.pos[b.to(h) as usize] - p).unit(), (b.pos[b.from(prev(h)) as usize] - p).unit());
                // Weighted by the angle at the corner: independent of how the face is cut into triangles.
                sum += flat[t].unit() * libm::acos(x.dot(y).clamp(-1.0, 1.0));
                if !on(prev(h)) {
                    break;
                }
                h = b.twin[prev(h) as usize];
                if h == start {
                    break;
                }
            }
            let m = sum.unit();
            let exact = b.patches[b.patch[h0 as usize / 3] as usize].surface.normal_at(p);
            // At the tip of a cone there is no normal; the average serves.
            let normal = match exact {
                Some(e) if !free[b.patch[h0 as usize / 3] as usize] && e.dot(m).abs() > 0.5 => e * e.dot(m).signum(),
                _ => m,
            };
            out.positions.push(small(p));
            out.normals.push(small(normal));
        }
        out.triangles = tri;
        out.face_of_triangle = top.face_of.clone();
        for (i, e) in top.edges.iter().enumerate() {
            let first = out.lines.len() as u32;
            out.lines.extend(e.corners.iter().chain(e.closed.then_some(&e.corners[0])).map(|&v| small(b.pos[v as usize])));
            out.strips.push(Strip { first, count: out.lines.len() as u32 - first, edge: i as u32, smooth: e.smooth });
        }
        for h in 0..3 * n as u32 {
            let g = b.twin[h as usize];
            if h < g && top.face_of[h as usize / 3] == top.face_of[g as usize / 3] && !on(h) {
                let first = out.lines.len() as u32;
                out.lines.extend([small(b.pos[b.from(h) as usize]), small(b.pos[b.to(h) as usize])]);
                out.strips.push(Strip { first, count: 2, edge: u32::MAX, smooth: false });
            }
        }
        Ok(out)
    }
}
