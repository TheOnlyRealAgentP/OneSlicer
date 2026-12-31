#![forbid(unsafe_code)]
//! The light picture of a print, for the time while somebody turns it or pulls a slider: ribbons along the lines that can be seen from outside,
//! straightened a little. A line is seen from one side at a time, so two corners a point are enough; the shader puts them where the line looks widest.
//!
//! The ribbons come in three lists, each one strip of triangles in the order of the print: the walls, what else is always seen, and what is only seen
//! when the print is cut open. The part of a list that belongs to a part of the print is again one piece.

use crate::store::{BLOCK, Store};

/// Which columns of the store hold what.
#[derive(Clone, Copy, Debug)]
pub struct Columns {
    pub position: [usize; 3],
    pub height: usize,
    pub width: usize,
    pub look: usize,
    pub layer: usize,
}

/// What to do with a line, by the lower 16 bits of its look.
pub const HIDDEN: u8 = 0;
pub const WALL: u8 = 1;
pub const SURFACE: u8 = 2;
pub const INNER: u8 = 3;
/// Seen like a surface, but it is no material: as thick as `Wanted::thin`, and right at its height.
pub const THIN: u8 = 4;
pub const LISTS: usize = 3;

#[derive(Clone, Copy, Debug)]
pub struct Wanted<'a> {
    pub columns: Columns,
    /// one of the kinds above for each of 65536 values
    pub kinds: &'a [u8],
    /// lines of the inside that are seen all the same, one bit for each row where one begins (exposure.rs); none: they are all hidden
    pub seen: &'a [u64],
    /// how far a ribbon may be from its line, mm
    pub tolerance: f32,
    /// half the thickness of the thin ones, mm
    pub thin: f32,
    /// Walls only in every so many layers, that much higher; with more than 1 the other lists stay empty.
    pub merge: u32,
    pub layers: u32,
    /// The lowest place of the print, and how many mm one step of a corner's numbers is: 65535 of them have to reach over the whole print.
    pub low: [f32; 3],
    pub step: f32,
}

/// Where a corner is, in as few bytes as possible: small graphics chips sort all of them into the parts of the picture before they draw anything.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Corner {
    /// steps from the lowest place of the print
    pub position: [u16; 3],
    pub layer: u16,
    /// across the line, level, longer where the line turns; 1.0 is 8192
    pub across: [i16; 2],
    /// Half the width and half the height, 1.0 mm is 4096. The height is negative for the second corner of a point.
    pub half: [i16; 2],
}

/// Where a line begins in the print and in its list.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Start {
    pub id: u32,
    pub corner: u32,
}

#[derive(Debug, Default)]
pub struct Ribbons {
    pub corners: [Vec<Corner>; LISTS],
    /// for each corner the vertex it comes from: whoever draws puts its color there instead
    pub ids: [Vec<u32>; LISTS],
    pub starts: [Vec<Start>; LISTS],
    /// how many corners there are, also when they are dropped
    pub ends: [usize; LISTS],
}

#[derive(Clone, Copy, Debug, Default)]
struct Point {
    at: [f32; 3],
    width: f32,
    height: f32,
    look: u32,
    layer: u32,
    id: u32,
}

/// Reads the rows one after the other, a block at a time.
struct Rows<'a> {
    store: &'a Store,
    columns: Columns,
    first: usize,
    count: usize,
    values: Vec<u32>,
}
impl<'a> Rows<'a> {
    fn new(store: &'a Store, columns: Columns) -> Self {
        Rows { store, columns, first: 0, count: 0, values: vec![0; 7 * BLOCK] }
    }
    fn at(&mut self, row: usize) -> Option<Point> {
        if row >= self.store.len() {
            return None;
        }
        if row < self.first || row >= self.first + self.count {
            self.first = row / BLOCK * BLOCK;
            self.count = BLOCK.min(self.store.len() - self.first);
            let c = self.columns;
            for (k, column) in [c.position[0], c.position[1], c.position[2], c.height, c.width, c.look, c.layer].into_iter().enumerate() {
                self.store.read_column(column, self.first, &mut self.values[k * BLOCK..k * BLOCK + self.count]);
            }
        }
        let v = |k: usize| self.values[k * BLOCK + row - self.first];
        let f = |k: usize| f32::from_bits(v(k));
        Some(Point { at: [f(0), f(1), f(2)], height: f(3), width: f(4), look: v(5), layer: v(6), id: row as u32 })
    }
}

/// The points of a line that are needed so that none of the others is farther than the tolerance from what is drawn.
/// From the last one that was kept, every point allows some directions; the line goes on as long as one direction suits them all.
struct Straightener {
    tolerance: f32,
    from: [f32; 2],
    /// the allowed directions, as the vectors at both ends; none yet
    fan: Option<([f32; 2], [f32; 2])>,
    reach: f32,
}
fn cross(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}
fn dot(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
impl Straightener {
    fn new(tolerance: f32, from: &Point) -> Self {
        Straightener { tolerance, from: [from.at[0], from.at[1]], fan: None, reach: 0. }
    }
    /// May the ribbon go straight from the last kept point to this one?
    fn takes(&mut self, p: &Point) -> bool {
        let d = [p.at[0] - self.from[0], p.at[1] - self.from[1]];
        let far = dot(d, d).sqrt();
        if far <= self.tolerance {
            // it is near the beginning; when the line had been farther away it came back
            return self.reach <= self.tolerance;
        }
        // farther back than a point before it: the line has turned round
        if far < self.reach - self.tolerance {
            return false;
        }
        if let Some((low, high)) = self.fan {
            if cross(low, d) < 0. || cross(d, high) < 0. {
                return false;
            }
        }
        // the directions that pass this point closely enough, a little to the left and to the right of it
        let (sin, cos) = (self.tolerance / far, (1. - (self.tolerance / far).powi(2)).sqrt());
        let turn = |s: f32| [(d[0] * cos - d[1] * s) / far, (d[1] * cos + d[0] * s) / far];
        let (low, high) = (turn(-sin), turn(sin));
        self.fan = Some(match self.fan {
            None => (low, high),
            Some((l, h)) => (if cross(l, low) > 0. { low } else { l }, if cross(high, h) > 0. { high } else { h }),
        });
        self.reach = self.reach.max(far);
        true
    }
}

fn unit(a: &Point, b: &Point) -> [f32; 2] {
    let d = [b.at[0] - a.at[0], b.at[1] - a.at[1]];
    let l = dot(d, d).sqrt();
    if l > 1e-6 { [d[0] / l, d[1] / l] } else { [0., 0.] }
}

/// The vector to the right of the line at a point where it comes along `a` and goes on along `b`, so long that the edges of both ribbons meet.
fn right_of(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    let sum = [a[0] + b[0], a[1] + b[1]];
    let l = dot(sum, sum).sqrt();
    if l < 1e-3 {
        // a dead end or straight back
        let d = if dot(a, a) > 0. { a } else { b };
        return if dot(d, d) > 0. { [d[1], -d[0]] } else { [1., 0.] };
    }
    // 1 / cos(half the angle), but not endlessly long in a sharp corner
    let long = (2. / l).min(2.);
    [sum[1] / l * long, -sum[0] / l * long]
}

impl Ribbons {
    /// The ribbons of the lines that begin at one of the rows `first..last`. Several threads can each take a part.
    pub fn of(store: &Store, wanted: &Wanted, first: usize, last: usize) -> Ribbons {
        let mut out = Ribbons::default();
        let mut rows = Rows::new(store, wanted.columns);
        let mut ahead = Rows::new(store, wanted.columns);
        // does a line go from one row to the next, and is it the same kind of line?
        let goes_on = |a: &Point, b: &Point| a.look & 0xff00 == b.look & 0xff00 && a.at != b.at;
        let same = |a: &Point, b: &Point| a.look == b.look;
        let is_seen = |row: usize| wanted.seen.get(row / 64).is_some_and(|w| w >> (row % 64) & 1 == 1);
        let mut row = first;
        // the line that is under way here began in the part before
        if first > 0 && let Some(mut a) = rows.at(first - 1) {
            while let Some(b) = rows.at(row) {
                if !same(&a, &b) || !(goes_on(&a, &b) || a.at == b.at) {
                    break;
                }
                a = b;
                row += 1;
            }
        }
        let (mut kept, mut line): (Vec<Point>, Vec<Point>) = (vec![], vec![]);
        while row < last {
            let Some(start) = rows.at(row) else { break };
            let kind = wanted.kinds[(start.look & 0xffff) as usize];
            line.clear();
            line.push(start);
            let mut seen = is_seen(row);
            row += 1;
            let mut a = start;
            while let Some(b) = ahead.at(row) {
                let on = goes_on(&a, &b);
                if !on && !(a.at == b.at && same(&a, &b)) {
                    break;
                }
                if on && kind != HIDDEN {
                    line.push(b);
                    seen |= is_seen(row);
                }
                // the end of this line is the beginning of one of another kind
                if !same(&a, &b) {
                    break;
                }
                a = b;
                row += 1;
            }
            if kind == HIDDEN || line.len() < 2 {
                continue;
            }
            let list = match kind {
                WALL => 0,
                SURFACE | THIN => 1,
                _ if seen => 1,
                _ => 2,
            };
            let merge = wanted.merge.max(1);
            let mut layers = 1;
            if merge > 1 {
                if list != 0 {
                    continue;
                }
                let up = start.layer % merge + 1;
                if up != merge && start.layer + 1 != wanted.layers {
                    continue;
                }
                layers = up;
            }
            straighten(&line, wanted.tolerance, &mut kept);
            out.add(list, &kept, kind == THIN, wanted, layers as f32);
        }
        out.ends = out.corners.each_ref().map(Vec::len);
        out
    }

    fn add(&mut self, list: usize, line: &[Point], thin: bool, wanted: &Wanted, layers: f32) {
        let (corners, ids) = (&mut self.corners[list], &mut self.ids[list]);
        // the strip goes on from the line before with triangles that have no area
        let bridge = corners.last().copied();
        if let Some(last) = bridge {
            corners.push(last);
            ids.push(line[0].id);
        }
        let first = corners.len();
        let n = line.len();
        let round = n > 3 && line[0].at == line[n - 1].at;
        for (i, p) in line.iter().enumerate() {
            let before = if i > 0 { unit(&line[i - 1], p) } else if round { unit(&line[n - 2], p) } else { [0., 0.] };
            let after = if i + 1 < n { unit(p, &line[i + 1]) } else if round { unit(p, &line[1]) } else { [0., 0.] };
            let across = right_of(before, after).map(|v| (v * 8192.).round() as i16);
            let (width, height) = if thin { (wanted.thin, wanted.thin) } else { (0.5 * p.width, 0.5 * p.height * layers) };
            let at = [p.at[0], p.at[1], if thin { p.at[2] } else { p.at[2] - height }];
            // what is no number becomes 0
            let position = [0, 1, 2].map(|k| ((at[k] - wanted.low[k]) / wanted.step).round() as u16);
            let size = |v: f32| (v * 4096.).round().clamp(1., 32767.) as i16;
            let half = [size(width), size(height)];
            let corner = Corner { position, layer: p.layer.min(65535) as u16, across, half };
            let twice = usize::from(i == 0 && bridge.is_some()) + 2;
            corners.extend((2..twice).map(|_| corner));
            corners.push(corner);
            corners.push(Corner { half: [half[0], -half[1]], ..corner });
            ids.extend((0..twice).map(|_| p.id));
        }
        self.starts[list].push(Start { id: line[0].id, corner: if bridge.is_some() { first as u32 + 1 } else { first as u32 } });
    }

    /// One after the other, the parts in the order of the print.
    pub fn join(parts: Vec<Ribbons>) -> Ribbons {
        let mut out = Ribbons::default();
        for part in parts {
            for (list, ((corners, ids), starts)) in part.corners.into_iter().zip(part.ids).zip(part.starts).enumerate() {
                if corners.is_empty() {
                    continue;
                }
                let (to, to_ids) = (&mut out.corners[list], &mut out.ids[list]);
                if let Some(&last) = to.last() {
                    to.extend([last, corners[0]]);
                    to_ids.extend([ids[0]; 2]);
                }
                let moved = to.len() as u32;
                to.extend_from_slice(&corners);
                to_ids.extend_from_slice(&ids);
                out.starts[list].extend(starts.into_iter().map(|s| Start { corner: s.corner + moved, ..s }));
            }
        }
        out.ends = out.corners.each_ref().map(Vec::len);
        out
    }

    /// Where the part of a list begins that belongs to the vertices from `id` on.
    pub fn before(&self, list: usize, id: u32) -> usize {
        let starts = &self.starts[list];
        starts.get(starts.partition_point(|s| s.id < id)).map_or(self.ends[list], |s| s.corner as usize)
    }

    /// Once they are on the graphics chip only the starts are needed here.
    pub fn drop_corners(&mut self) {
        self.corners = Default::default();
        self.ids = Default::default();
    }
}

fn straighten(line: &[Point], tolerance: f32, kept: &mut Vec<Point>) {
    kept.clear();
    kept.push(line[0]);
    let mut way = Straightener::new(tolerance, &line[0]);
    let mut last = line[0];
    for p in &line[1..] {
        // a wider or thinner place stays one
        let even = (p.width - last.width).abs() < 0.25 * last.width.max(0.05);
        if !(way.takes(p) && even) {
            if last.id != kept.last().map_or(u32::MAX, |k| k.id) {
                kept.push(last);
            }
            way = Straightener::new(tolerance, &last);
            way.takes(p);
        }
        last = *p;
    }
    kept.push(last);
}
