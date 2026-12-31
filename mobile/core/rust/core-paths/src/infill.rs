//! What lies inside the walls: how dense it is at which distance from them, ends that hang loose, and lines that leave the part.
use crate::file::{File, Move};
use std::collections::{BTreeMap, HashMap};

type P = [f64; 2];
#[derive(Clone, Copy)]
pub struct Seg {
    a: P,
    b: P,
    half: f64,
    /// which line it belongs to, and how far along it lies: from, to
    of: usize,
    along: [f64; 2],
}

/// Segments found by place.
pub struct Grid {
    cells: HashMap<(i32, i32), Vec<u32>>,
    segs: Vec<Seg>,
}
const CELL: f64 = 2.;
/// width of a band of equal distance from the walls
pub const BAND: f64 = 4.;
fn cell(v: f64) -> i32 { (v / CELL).floor() as i32 }
pub fn away(p: P, s: &Seg) -> f64 {
    let (d, e) = ([s.b[0] - s.a[0], s.b[1] - s.a[1]], [p[0] - s.a[0], p[1] - s.a[1]]);
    let l = d[0] * d[0] + d[1] * d[1];
    let t = if l > 0. { ((e[0] * d[0] + e[1] * d[1]) / l).clamp(0., 1.) } else { 0. };
    (e[0] - t * d[0]).hypot(e[1] - t * d[1])
}
impl Grid {
    pub fn new(segs: Vec<Seg>) -> Grid {
        let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, s) in segs.iter().enumerate() {
            for x in cell(s.a[0].min(s.b[0]))..=cell(s.a[0].max(s.b[0])) { for y in cell(s.a[1].min(s.b[1]))..=cell(s.a[1].max(s.b[1])) { cells.entry((x, y)).or_default().push(i as u32) } }
        }
        Grid { cells, segs }
    }
    /// distance from the edge of the nearest line that `ok` allows, looked for up to `most`
    pub fn nearest(&self, p: P, most: f64, ok: impl Fn(&Seg) -> bool) -> f64 {
        let mut best = most;
        let mut r = 0;
        while (r as f64 - 1.) * CELL < best {
            for x in -r..=r { for y in -r..=r {
                if i32::abs(x).max(i32::abs(y)) != r { continue }
                for i in self.cells.get(&(cell(p[0]) + x, cell(p[1]) + y)).into_iter().flatten() { let s = &self.segs[*i as usize]; if ok(s) { best = best.min(away(p, s) - s.half) } }
            } }
            r += 1;
        }
        best
    }
}

#[derive(Default)]
pub struct Report {
    /// band -> (material mm³, room mm³)
    pub by_distance: BTreeMap<i64, (f64, f64)>,
    pub ends: usize,
    /// line of the file where it begins, how far from anything, where
    pub loose: Vec<(usize, f64, [f64; 3])>,
    pub outside: Vec<usize>,
    /// lines of infill, their length, and moves without printing between them
    pub lines: usize,
    pub length: f64,
    pub layers: usize,
}

fn is_infill(role: &str) -> bool { role == "Sparse infill" }
fn is_solid(role: &str) -> bool { role.contains("solid") || role.contains("surface") || role.contains("ridge") || role.contains("Gap") }

/// Every `every`th layer of the file.
pub fn look(f: &File, every: usize) -> Report {
    let mut layers: BTreeMap<i64, Vec<&Move>> = BTreeMap::new();
    for m in f.moves.iter().filter(|m| m.e > 0. && m.length > 0.) { layers.entry((m.layer * 1000.).round() as i64).or_default().push(m) }
    let mut r = Report::default();
    let d = f.number("filament_diameter").unwrap_or(1.75);
    for (_, moves) in layers.iter().step_by(every.max(1)) {
        let (mut walls, mut all, mut outer) = (vec![], vec![], vec![]);
        // the lines of infill: pieces that follow each other without a gap
        let mut lines: Vec<(P, P, usize, f64)> = vec![];
        let mut last: Option<(P, bool)> = None;
        for m in moves {
            let role = f.role(m);
            let (a, b) = ([m.from[0], m.from[1]], [m.to[0], m.to[1]]);
            let fill = is_infill(role);
            if fill {
                if last.is_some_and(|(p, was)| was && p == a) { lines.last_mut().unwrap().1 = b } else { lines.push((a, b, m.line, 0.)) }
                lines.last_mut().unwrap().3 += m.length;
                r.length += m.length;
            }
            last = Some((b, fill));
            let s = Seg { a, b, half: m.width / 2., of: if fill { lines.len() } else { 0 }, along: lines.last().filter(|_| fill).map_or([0.; 2], |l| [l.3 - m.length, l.3]) };
            if role.contains("wall") { walls.push(s) }
            if role.contains("Outer wall") || role.contains("verhang") { outer.push(s) }
            if !role.contains("upport") && role != "Skirt" && role != "Brim" && role != "Custom" && !role.contains("tower") { all.push((s, is_solid(role))) }
        }
        if lines.is_empty() || outer.is_empty() { continue }
        r.layers += 1;
        let solid = Grid::new(all.iter().filter(|s| s.1).map(|s| s.0).collect());
        let (walls, all) = (Grid::new(walls), Grid::new(all.into_iter().map(|s| s.0).collect()));
        // an outline has a small gap at its seam, so a place is outside only when looking right and looking up agree
        let odd = |p: P, (x, y): (usize, usize)| outer.iter().filter(|s| (s.a[y] > p[y]) != (s.b[y] > p[y]) && p[x] < s.a[x] + (p[y] - s.a[y]) / (s.b[y] - s.a[y]) * (s.b[x] - s.a[x])).count() % 2 == 1;
        let inside = |p: P| odd(p, (0, 1)) || odd(p, (1, 0));
        for (i, (a, b, line, long)) in lines.iter().enumerate() {
            if a == b { continue }
            // a line may also end at itself, further back
            for (p, at) in [(a, 0.), (b, *long)] {
                r.ends += 1;
                // half of a line; what is less than another half away still touches it when it is pressed flat
                let half = 0.2;
                let gap = all.nearest(*p, 5., |s| s.of != i + 1 || (s.along[0] - at).abs().min((s.along[1] - at).abs()) > 0.6) - half;
                if gap > 0.21 { r.loose.push((*line, gap, [p[0], p[1], moves[0].layer])) }
                if !inside(*p) { r.outside.push(*line) }
            }
        }
        r.lines += lines.len();
        // material by distance: along each line, in steps of about 0.5 mm
        let height = moves.iter().map(|m| m.height).fold(0., f64::max);
        for m in moves.iter().filter(|m| is_infill(f.role(m))) {
            let n = (m.length / 0.5).ceil().max(1.) as usize;
            let v = m.e * std::f64::consts::PI * d * d / 4. / n as f64;
            for k in 0..n {
                let t = (k as f64 + 0.5) / n as f64;
                let p = [m.from[0] + (m.to[0] - m.from[0]) * t, m.from[1] + (m.to[1] - m.from[1]) * t];
                r.by_distance.entry((walls.nearest(p, 60., |_| true).max(0.) / BAND) as i64).or_default().0 += v;
            }
        }
        let bounds = outer.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, s| [b[0].min(s.a[0]), b[1].min(s.a[1]), b[2].max(s.a[0]), b[3].max(s.a[1])]);
        let step = ((bounds[2] - bounds[0]).max(bounds[3] - bounds[1]) / 80.).max(0.4);
        let mut y = bounds[1] + step / 2.;
        while y < bounds[3] {
            let mut x = bounds[0] + step / 2.;
            while x < bounds[2] {
                let p = [x, y];
                if inside(p) {
                    let w = walls.nearest(p, 60., |_| true);
                    if w > 0. && solid.nearest(p, 1., |_| true) > 0.05 { r.by_distance.entry((w / BAND) as i64).or_default().1 += step * step * height }
                }
                x += step;
            }
            y += step;
        }
    }
    r
}
