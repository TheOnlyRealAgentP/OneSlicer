//! Cutters for drilled holes.

use super::Detail;
use super::region::{Path2, Region};
use super::revolve::revolve;
use crate::body::Solid;
use crate::error::{Error, Result};
use crate::geom::vec2;
use crate::job::Job;

/// A drilled hole that goes down (-z) from z = 0. All sizes in millimeters, angles are full angles in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub radius: f64,
    /// Down to the end of the straight wall; a pointed tip goes deeper.
    pub depth: f64,
    /// 0 or 180: a flat floor. 118 is a usual drill.
    pub tip_angle: f64,
    /// Radius at the top and angle, for a screw head with a cone.
    pub countersink: Option<(f64, f64)>,
    /// Radius and depth, for a screw head with a cylinder.
    pub counterbore: Option<(f64, f64)>,
}

/// The cutter. It sticks out `above` z = 0, so that it cuts through uneven surfaces as well. Roles: 0 wall, 1 floor or tip,
/// 2 countersink or wall of the counterbore, 3 floor of the counterbore, 4 and 5 the part above.
pub fn hole(h: &Hole, above: f64, detail: Detail, step: u32, job: &Job) -> Result<Solid> {
    let ok = h.radius > 1e-6 && h.depth > 1e-6 && above > 1e-6 && (0.0..=180.0).contains(&h.tip_angle);
    if !ok || !(h.radius + h.depth + above).is_finite() {
        return Err(Error::bad(format!("{h:?}")));
    }
    let r = h.radius;
    let flat = h.tip_angle == 0.0 || h.tip_angle == 180.0;
    let tip = if flat { 0.0 } else { r / libm::tan((h.tip_angle * 0.5).to_radians()) };
    // From the tip outward and up, then back to the axis.
    let mut p = Path2::new(vec2(0.0, -h.depth - tip)).line(vec2(r, -h.depth)).id(1);
    let mut top = r;
    if let Some((w, d)) = h.counterbore {
        if !(w > r && d > 0.0 && d < h.depth) {
            return Err(Error::bad(format!("counterbore {w} x {d}")));
        }
        p = p.line(vec2(r, -d)).id(0).line(vec2(w, -d)).id(3).line(vec2(w, 0.0)).id(2);
        top = w;
    } else if let Some((w, a)) = h.countersink {
        let d = (w - r) / libm::tan((a * 0.5).to_radians());
        if !(w > r && a > 1.0 && a < 179.0 && d < h.depth) {
            return Err(Error::bad(format!("countersink {w}, {a} degrees")));
        }
        p = p.line(vec2(r, -d)).id(0).line(vec2(w, 0.0)).id(2);
        top = w;
    }
    // The part above belongs to the wall if nothing else lies between.
    let last = if h.counterbore.is_some() {
        2
    } else if h.countersink.is_some() {
        5
    } else {
        0
    };
    p = p.line(vec2(top, above)).id(last).line(vec2(0.0, above)).id(4).line(vec2(0.0, -h.depth - tip)).id(6);
    revolve(&Region::new(vec![p]), 360.0, detail, step, job)
}
