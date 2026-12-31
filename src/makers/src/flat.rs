//! Flat shapes, and how they are pulled up.
use crate::Result;
use solidkit::{Job, Solid, Vec2, make::{Detail, Extrude, Path2, Region, extrude}, vec2};

/// A rectangle with round corners.
pub fn rounded(a: Vec2, b: Vec2, r: f64) -> Path2 {
    let r = r.min((b.x - a.x) / 2.0 - 1e-3).min((b.y - a.y) / 2.0 - 1e-3).max(0.0);
    if r < 0.01 { return Path2::rectangle(a, b) }
    // a quarter of a circle
    let q = (std::f64::consts::PI / 8.0).tan();
    Path2::new(vec2(a.x + r, a.y)).line(vec2(b.x - r, a.y)).arc(vec2(b.x, a.y + r), q).line(vec2(b.x, b.y - r)).arc(vec2(b.x - r, b.y), q).line(vec2(a.x + r, b.y)).arc(vec2(a.x, b.y - r), q).line(vec2(a.x, a.y + r)).arc(vec2(a.x + r, a.y), q)
}

pub fn solid(r: &Region, high: f64, job: &Job) -> Result<Solid> {
    Ok(extrude(r, &Extrude::straight(high), Detail::NORMAL, 1, job)?)
}
