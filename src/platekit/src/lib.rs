//! Finds places on the build plate, and says what is printed on it.

pub mod bed;
mod ffi;

/// A rectangle along the axes, in millimeters.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Area {
    fn is_sound(&self) -> bool {
        [self.min_x, self.min_y, self.max_x, self.max_y].iter().all(|v| v.is_finite())
            && self.min_x <= self.max_x
            && self.min_y <= self.max_y
    }
}

/// The middle of the free place nearest to `wanted` for something of `size`, or `None` when the bed has no room for it.
///
/// Exact, not a search on a grid. The middle must stay out of every taken box grown by half the size and the gap. If the best
/// middle is not straight above or below the wanted one, it could move closer sideways until it meets the side of such a
/// grown box, so only those few x have to be looked at, each with its nearest free y.
pub fn free_place(bed: Area, taken: &[Area], size: (f64, f64), gap: f64, wanted: (f64, f64)) -> Option<(f64, f64)> {
    let numbers = [size.0, size.1, gap, wanted.0, wanted.1];
    if !bed.is_sound() || numbers.iter().any(|v| !v.is_finite()) || size.0 < 0.0 || size.1 < 0.0 || gap < 0.0 {
        return None;
    }
    let (half_w, half_d) = (size.0 / 2.0, size.1 / 2.0);
    let room = Area { min_x: bed.min_x + half_w, min_y: bed.min_y + half_d, max_x: bed.max_x - half_w, max_y: bed.max_y - half_d };
    if room.min_x > room.max_x || room.min_y > room.max_y {
        return None;
    }
    let grown: Vec<Area> = taken
        .iter()
        .filter(|t| t.is_sound())
        .map(|t| Area {
            min_x: t.min_x - half_w - gap,
            min_y: t.min_y - half_d - gap,
            max_x: t.max_x + half_w + gap,
            max_y: t.max_y + half_d + gap,
        })
        .collect();
    let from = (wanted.0.clamp(room.min_x, room.max_x), wanted.1.clamp(room.min_y, room.max_y));
    let mut columns: Vec<f64> = grown.iter().flat_map(|g| [g.min_x, g.max_x]).filter(|x| (room.min_x..=room.max_x).contains(x)).collect();
    columns.push(from.0);
    columns.sort_by(|a, b| (a - from.0).abs().total_cmp(&(b - from.0).abs()).then(a.total_cmp(b)));
    columns.dedup();

    let mut best: Option<(f64, (f64, f64))> = None;
    for x in columns {
        let aside = (x - from.0).powi(2);
        if best.is_some_and(|(d, _)| aside >= d) {
            break; // every column after this one is further away still
        }
        if let Some(y) = nearest_free(&grown, x, (room.min_y, room.max_y), from.1) {
            let distance = aside + (y - from.1).powi(2);
            if best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, (x, y)));
            }
        }
    }
    best.map(|(_, place)| place)
}

/// The free y nearest to `from` on the line at `x`.
fn nearest_free(grown: &[Area], x: f64, (low, high): (f64, f64), from: f64) -> Option<f64> {
    let mut blocked: Vec<(f64, f64)> = grown.iter().filter(|g| g.min_x < x && x < g.max_x).map(|g| (g.min_y, g.max_y)).collect();
    blocked.sort_by(|a, b| a.0.total_cmp(&b.0));
    // the one run of blocked stretches around `from`; its ends are the nearest free places on each side
    let (mut below, mut above) = (from, from);
    let mut run: Option<(f64, f64)> = None;
    for (start, end) in blocked {
        match &mut run {
            Some(r) if start < r.1 => r.1 = r.1.max(end),
            _ => {
                if run.is_some_and(|r| r.0 < from && from < r.1) {
                    break;
                }
                run = Some((start, end));
            }
        }
    }
    if let Some(r) = run.filter(|r| r.0 < from && from < r.1) {
        (below, above) = r;
    }
    let down = (below >= low).then_some(below);
    let up = (above <= high).then_some(above);
    match (down, up) {
        (Some(d), Some(u)) => Some(if from - d < u - from { d } else { u }),
        (d, u) => d.or(u),
    }
}
