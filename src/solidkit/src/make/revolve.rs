//! An area turned around an axis.

use super::Detail;
use super::extrude::patches;
use super::region::Region;
use super::shapes::Builder;
use crate::body::Solid;
use crate::curve::Curve2;
use crate::error::{Error, Result};
use crate::geom::{Frame, Vec2, Vec3, sin_cos_deg, vec2, vec3};
use crate::job::{Job, Stage};
use crate::surface::{Revolved, Surface};
use std::sync::Arc;

/// Turns a region around its y axis; y becomes the z of the solid, and the region stands on the x axis of the solid at the start.
/// `angle` in degrees, up to 360. Roles: 0 start, 1 end (only for less than a full turn), then the names of the segments.
pub fn revolve(region: &Region, angle: f64, detail: Detail, step: u32, job: &Job) -> Result<Solid> {
    job.stage(Stage::Making, 0.0);
    if !(angle > 0.01 && angle <= 360.0) {
        return Err(Error::bad(format!("angle {angle}")));
    }
    let mut c = region.clean(detail, 0.0, job)?;
    let reach = c.pieces.iter().fold(0.0f64, |r, p| r.max(p.at.x.abs()).max(p.at.y.abs()));
    let tol = reach * crate::GRAIN;
    if let Some(p) = c.pieces.iter().find(|p| p.at.x < -2.0 * tol) {
        return Err(Error::bad("the outline crosses the axis").at(vec3(p.at.x, p.at.y, 0.0)));
    }
    for p in &mut c.pieces {
        if p.at.x < 2.0 * tol {
            p.at.x = 0.0;
        }
    }
    let radius = c.pieces.iter().fold(0.0f64, |r, p| r.max(p.at.x));
    let full = angle > 360.0 - 1e-9;
    let around = detail.around(radius);
    let n = if full {
        around
    } else {
        (around as f64 * angle / 360.0 - 1e-9).ceil().max(if angle >= 180.0 { 3.0 } else { 1.0 }) as usize
    };
    let m = c.pieces.len();
    job.triangles(2 * n * m + 2 * c.tris.len())?;
    job.room(2 * n * m, 64)?;

    let mut b = Builder::default();
    if !full {
        let (s, co) = sin_cos_deg(angle);
        b.patch(step, 0, Surface::Plane { origin: Vec3::ZERO, normal: -Vec3::Y });
        b.patch(step, 1, Surface::Plane { origin: Vec3::ZERO, normal: vec3(-s, co, 0.0) });
    }
    let up = |y: f64| vec3(0.0, 0.0, y);
    let free = |curve: Curve2| Surface::Revolved(Arc::new(Revolved { frame: Frame::WORLD, curve }));
    let surface = |x: &Curve2| match *x {
        Curve2::Line { a, b } => {
            let d = b - a;
            let small = 1e-12 * d.length();
            if a.x.abs() <= 2.0 * tol && b.x.abs() <= 2.0 * tol {
                None
            } else if d.x.abs() <= small {
                Some(Surface::Cylinder { origin: Vec3::ZERO, axis: Vec3::Z, radius: a.x })
            } else if d.y.abs() <= small {
                Some(Surface::Plane { origin: up(a.y), normal: vec3(0.0, 0.0, -d.x.signum()) })
            } else {
                let apex = a.y - a.x * d.y / d.x;
                let mid = (a.y + b.y) * 0.5;
                Some(Surface::Cone { apex: up(apex), axis: up((mid - apex).signum()), half_angle: libm::atan((d.x / d.y).abs()) })
            }
        }
        Curve2::Arc { center, radius, .. } if center.x.abs() <= tol => Some(Surface::Sphere { center: up(center.y), radius }),
        Curve2::Arc { center, radius, .. } if center.x > radius => {
            Some(Surface::Torus { center: up(center.y), axis: Vec3::Z, major: center.x, minor: radius })
        }
        curve => Some(free(curve)),
    };
    // Lines on the axis make no face; they get no patch.
    let side = patches(&mut b, &c, step, surface, reach * 2.0);

    // Corners: one per place on the axis (for a full turn one for each side that ends there), a row for every other one.
    let rows = if full { n } else { n + 1 };
    let turn: Vec<Vec2> = (0..rows)
        .map(|k| if !full && k == n { angle } else { angle * k as f64 / n as f64 })
        .map(|w| {
            let (s, c) = sin_cos_deg(w);
            vec2(c, s)
        })
        .collect();
    let on_axis = |i: usize| c.pieces[i].at.x == 0.0;
    let mut first = vec![0u32; m];
    let mut tip_before = vec![0u32; m];
    for i in 0..m {
        let p = c.pieces[i];
        first[i] = b.raw.pos.len() as u32;
        if on_axis(i) {
            b.corner(up(p.at.y));
            let (before, after) = (on_axis(p.prev as usize), on_axis(p.next as usize));
            // Two cones tip to tip: each has its own corner.
            tip_before[i] = if full && !before && !after { b.corner(up(p.at.y)) } else { first[i] };
        } else {
            b.raw.pos.extend(turn.iter().map(|t| vec3(t.x * p.at.x, t.y * p.at.x, p.at.y)));
        }
        if i % 256 == 0 {
            job.check()?;
        }
    }
    let at = |i: usize, k: usize| first[i] + if on_axis(i) { 0 } else { (k % rows) as u32 };
    for (i, p) in c.pieces.iter().enumerate() {
        let j = p.next as usize;
        let s = side[p.curve as usize];
        for k in 0..n {
            match (on_axis(i), on_axis(j)) {
                (true, true) => break,
                (true, false) => b.tri(first[i], at(j, k + 1), at(j, k), s),
                (false, true) => b.tri(at(i, k), at(i, k + 1), tip_before[j], s),
                _ => b.quad_short(at(i, k), at(i, k + 1), at(j, k + 1), at(j, k), s),
            }
        }
    }
    if !full {
        for t in &c.tris {
            b.tri(at(t[0] as usize, 0), at(t[1] as usize, 0), at(t[2] as usize, 0), 0);
            b.tri(at(t[2] as usize, n), at(t[1] as usize, n), at(t[0] as usize, n), 1);
        }
    }
    b.drop_unused();
    b.done()
}
