//! About how much filament a part takes, without slicing it: its skin is solid, the rest is infill.

use crate::text::Text;
use serde::Deserialize;
use solidkit::rng::Rng;
use solidkit::{Job, Ray, Solid, Vec3, vec3};
use std::f64::consts::TAU;

/// What counts of the print settings. Lengths in millimeters.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Printing {
    /// all walls together, side by side
    pub walls: f64,
    pub top: f64,
    pub bottom: f64,
    /// 0 to 1
    pub infill: f64,
    /// g/cm³
    pub density: f64,
    #[serde(default = "usual_nozzle")]
    pub nozzle: f64,
    /// how many filaments are set up
    #[serde(default)]
    pub filaments: usize,
}
fn usual_nozzle() -> f64 {
    0.4
}
impl Printing {
    pub fn is_sound(&self) -> bool {
        [self.walls, self.top, self.bottom].iter().all(|v| v.is_finite() && (0.0..1000.0).contains(v)) && (0.0..=1.0).contains(&self.infill) && (0.01..30.0).contains(&self.density) && (0.05..5.0).contains(&self.nozzle)
    }
}

/// Looked at so many places inside.
const PLACES: usize = 2400;
/// Rays to the sides from each of them.
const AROUND: usize = 12;
/// The slicer leaves no sparse infill in spaces narrower than this between the walls, or smaller than this.
const NARROW: f64 = 1.6;
const SMALL: f64 = 15.0;

/// Grams. None: canceled.
///
/// From places spread evenly inside of the part: is a wall near on the same level, a ceiling close above or a floor close
/// below, or is the space too small for sparse infill? Then it is printed solid there.
pub fn grams(s: &Solid, p: &Printing, job: &Job) -> Option<f64> {
    let volume = s.volume();
    if s.is_empty() || volume <= 0.0 { return Some(0.0) }
    if p.infill >= 1.0 { return Some(volume * p.density / 1000.0) }
    let b = s.bounds();
    let size = b.size();
    let hit = |from: Vec3, dir: Vec3| s.pick(Ray { from, dir, spread: 0.0 }).face.map(|h| h.distance);
    let mut r = Rng::new(1);
    // straight up through the part, on a grid of columns: where such a line is inside
    let columns = |step: f64, r: &mut Rng| {
        let mut out: Vec<(f64, f64, f64, f64)> = Vec::new();
        let (nx, ny) = ((size.x / step).ceil().max(1.0) as usize, (size.y / step).ceil().max(1.0) as usize);
        for i in 0..nx { for j in 0..ny {
            if job.is_canceled() { return None }
            let (x, y) = (b.min.x + (i as f64 + r.range(0.0, 1.0)) * size.x / nx as f64, b.min.y + (j as f64 + r.range(0.0, 1.0)) * size.y / ny as f64);
            let mut z = b.min.z - 1.0;
            while let Some(d) = hit(vec3(x, y, z), Vec3::Z) {
                let from = z + d;
                let Some(d) = hit(vec3(x, y, from + 1e-4), Vec3::Z) else { break };
                let to = from + 1e-4 + d;
                out.push((x, y, from, to));
                z = to + 1e-4;
                if out.len() > 200_000 { break }
            }
        } }
        Some(out)
    };
    let lines = columns((size.x * size.y / 6000.0).sqrt().max(1e-3), &mut r)?;
    let long: f64 = lines.iter().map(|l| l.3 - l.2).sum();
    if long <= 0.0 { return Some(volume * p.density / 1000.0) }
    let (mut sum, mut line, mut solid) = (0.0, 0, 0usize);
    for k in 0..PLACES {
        if k % 64 == 0 && job.is_canceled() { return None }
        // evenly over the length of all lines together
        let at = (k as f64 + r.range(0.0, 1.0)) / PLACES as f64 * long;
        while line + 1 < lines.len() && sum + (lines[line].3 - lines[line].2) < at { sum += lines[line].3 - lines[line].2; line += 1 }
        let (x, y, from, to) = lines[line];
        let z = (from + at - sum).min(to);
        if to - z < p.top || z - from < p.bottom { solid += 1; continue }
        let turn = r.range(0.0, TAU);
        let side: Vec<f64> = (0..AROUND).map(|n| { let a = turn + TAU * n as f64 / AROUND as f64; hit(vec3(x, y, z), vec3(a.cos(), a.sin(), 0.0)).unwrap_or(f64::MAX) }).collect();
        // the nearest wall lies between two of the rays: a little closer than either of them says
        let near = side.iter().copied().fold(f64::MAX, f64::min) * 0.985;
        let wide = (0..AROUND / 2).map(|n| side[n] + side[n + AROUND / 2]).fold(f64::MAX, f64::min) - 2.0 * p.walls;
        let room = side.iter().map(|d| (d - p.walls).clamp(0.0, 1e3).powi(2)).sum::<f64>() * TAU / AROUND as f64 / 2.0;
        if near < p.walls || wide < NARROW || room < SMALL { solid += 1 }
    }
    let solid = solid as f64 / PLACES as f64;
    Some(volume * (solid + (1.0 - solid) * p.infill) * p.density / 1000.0)
}

/// What hollowing did to it, in one sentence.
pub fn compared(before: f64, after: f64, p: &Printing) -> Text {
    if !(before > 0.0 && after > 0.0) { return Text::new("How much filament it takes can't be said here.") }
    let n = |g: f64| if g < 10.0 { format!("{:.1}", g).trim_end_matches(".0").to_string() } else { format!("{g:.0}") };
    let infill = format!("{:.0}", p.infill * 100.0);
    if after < before * 0.95 { return Text::new("With %1% % infill this saves about %2% g: %3% g instead of %4% g.").with(infill).with(n(before - after)).with(n(after)).with(n(before)) }
    if after > before * 1.05 { return Text::new("With %1% % infill this needs about %2% g instead of %3% g, because infill is mostly air and the inside gets walls of its own. Hollowing pays off in large parts.").with(infill).with(n(after)).with(n(before)) }
    Text::new("With %1% % infill this makes hardly a difference: about %2% g either way.").with(infill).with(n(after))
}
