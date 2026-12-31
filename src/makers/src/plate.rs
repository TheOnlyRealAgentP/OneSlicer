//! Drawings with very many lines: a plate from their outlines, and how much work an outline is for a sweep.
//!
//! A drawing with tens of thousands of lines, a map or a piece of lace, is made into one closed plate here. What is inside follows the fill rule of the
//! drawing. Outlines may cross themselves and each other as often as they like: all crossings are looked up first, in a grid, because finding them a few
//! at a time takes a round for each.
use crate::{CANCELED, Result, Say};
use solidkit::make::{Detail, Extrude, FillRule, Path2, Region, extrude};
use solidkit::{ErrorKind, Job, SlicerMesh, Vec2, vec2};

pub const TOO_TANGLED: &str = "The lines of this drawing cross each other too often. That is too much to work with here.";
pub const TOO_LARGE: &str = "This drawing has too many lines to work with here.";
pub const TOO_WIDE: &str = "This drawing is too wide to work with here.";
pub const NO_NUMBER: &str = "A number in this drawing makes no sense.";

/// More crossings than this make more triangles than any printer or screen has a use for.
const MOST_CROSSINGS: usize = 1_000_000;
/// Pairs of lines that are looked at: a few seconds of work.
const MOST_PAIRS: u64 = 4_000_000_000;
/// Entries of the grid: 8 bytes each.
const MOST_ENTRIES: f64 = 12e6;

/// A plate from 0 up to `height`. Every ring is closed by itself. Without any area it is empty.
pub fn plate(rings: &[Vec<Vec2>], rule: FillRule, height: f64, job: &Job) -> Result<SlicerMesh> {
    if rings.iter().flatten().any(|p| !p.is_finite()) { return Err(Say::new(NO_NUMBER)) }
    if rings.iter().flatten().any(|p| p.x.abs().max(p.y.abs()) > solidkit::FARTHEST) { return Err(Say::new(TOO_WIDE)) }
    let rings: Vec<Vec<Vec2>> = rings.iter().map(|r| without_repeats(r)).filter(|r| r.len() > 2).collect();
    if rings.is_empty() { return Ok(SlicerMesh::default()) }
    let paths = cut_at_crossings(&rings, job)?.iter().map(|r| Path2::polygon(r)).collect();
    match extrude(&Region { paths, rule }, &Extrude::straight(height), Detail::NORMAL, 1, job) {
        Ok(s) => Ok(s.slicer_mesh()),
        Err(_) if job.is_canceled() => Err(Say::new(CANCELED)),
        // (an outline that only runs back and forth)
        Err(e) if e.kind == ErrorKind::BadInput => Ok(SlicerMesh::default()),
        Err(_) => Err(Say::new(TOO_LARGE)),
    }
}

fn without_repeats(r: &[Vec2]) -> Vec<Vec2> {
    let mut q: Vec<Vec2> = Vec::with_capacity(r.len());
    for &p in r { if q.last() != Some(&p) { q.push(p) } }
    while q.len() > 1 && q.first() == q.last() { q.pop(); }
    q
}

/// The same rings with a corner wherever two lines cross, the very same corner in both of them.
fn cut_at_crossings(rings: &[Vec<Vec2>], job: &Job) -> Result<Vec<Vec<Vec2>>> {
    let lines: Vec<(Vec2, Vec2)> = rings.iter().flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()]))).collect();
    let grid = Grid::over(&lines);
    let mut cells: Vec<(u32, u32)> = Vec::with_capacity(2 * lines.len());
    for (k, l) in lines.iter().enumerate() {
        if k % 4096 == 0 { go_on(job)? }
        grid.cells(l, |c| cells.push((c, k as u32)));
    }
    cells.sort_unstable();
    go_on(job)?;
    // which line, how far along it, and where
    let mut cuts: Vec<(u32, f64, Vec2)> = Vec::new();
    let mut pairs = 0u64;
    let mut looked = 0u64;
    for c in cells.chunk_by(|a, b| a.0 == b.0) {
        for (i, &(_, p)) in c.iter().enumerate() {
            let (a, b) = lines[p as usize];
            for &(_, q) in &c[i + 1..] {
                let (c, d) = lines[q as usize];
                let (u, v) = (b - a, d - c);
                let across = u.cross(v);
                if across == 0.0 { continue }
                let (s, t) = ((c - a).cross(v) / across, (c - a).cross(u) / across);
                if s > 0.0 && s < 1.0 && t > 0.0 && t < 1.0 {
                    let x = a + u * s;
                    cuts.extend([(p, s, x), (q, t, x)]);
                }
            }
            pairs += (c.len() - i - 1) as u64;
            if pairs - looked > 1_000_000 {
                looked = pairs;
                go_on(job)?;
                if pairs > MOST_PAIRS { return Err(Say::new(TOO_TANGLED)) }
            }
            // (two lines that share several cells are met once in each of them)
            if cuts.len() > 4 * MOST_CROSSINGS { tidy(&mut cuts); if cuts.len() > 2 * MOST_CROSSINGS { return Err(Say::new(TOO_TANGLED)) } }
        }
    }
    drop(cells);
    tidy(&mut cuts);
    if cuts.len() > 2 * MOST_CROSSINGS { return Err(Say::new(TOO_TANGLED)) }
    go_on(job)?;
    let mut cuts = cuts.into_iter().peekable();
    let mut k = 0;
    Ok(rings.iter().map(|r| {
        let mut q = Vec::with_capacity(r.len());
        for p in r {
            q.push(*p);
            while let Some(c) = cuts.next_if(|c| c.0 == k) { q.push(c.2) }
            k += 1;
        }
        without_repeats(&q)
    }).collect())
}
fn tidy(cuts: &mut Vec<(u32, f64, Vec2)>) {
    cuts.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.x.total_cmp(&b.2.x)).then(a.2.y.total_cmp(&b.2.y)));
    cuts.dedup();
}
fn go_on(job: &Job) -> Result<()> {
    if job.is_canceled() { Err(Say::new(CANCELED)) } else { Ok(()) }
}

/// About as many cells as there are lines, fewer when long lines would fill too many of them.
struct Grid { low: Vec2, size: Vec2, columns: usize, rows: usize }
impl Grid {
    fn over(lines: &[(Vec2, Vec2)]) -> Grid {
        let (low, high) = lines.iter().fold((lines[0].0, lines[0].0), |(l, h), (p, _)| (vec2(l.x.min(p.x), l.y.min(p.y)), vec2(h.x.max(p.x), h.y.max(p.y))));
        let size = vec2((high.x - low.x).max(1e-9), (high.y - low.y).max(1e-9));
        let far = lines.iter().fold(vec2(0.0, 0.0), |f, (a, b)| f + vec2((b.x - a.x).abs(), (b.y - a.y).abs()));
        let mut n = lines.len() as f64;
        loop {
            let (columns, rows) = ((n * size.x / size.y).sqrt().clamp(1.0, n), (n * size.y / size.x).sqrt().clamp(1.0, n));
            let entries = 2.0 * lines.len() as f64 + far.x / size.x * columns + far.y / size.y * rows;
            if n <= 1.0 || entries < MOST_ENTRIES.max(4.0 * lines.len() as f64) { return Grid { low, size, columns: columns as usize, rows: rows as usize } }
            n /= 4.0;
        }
    }
    fn column(&self, x: f64) -> usize { (((x - self.low.x) / self.size.x * self.columns as f64) as usize).min(self.columns - 1) }
    fn row(&self, y: f64) -> usize { (((y - self.low.y) / self.size.y * self.rows as f64) as usize).min(self.rows - 1) }
    fn cells(&self, &(a, b): &(Vec2, Vec2), mut into: impl FnMut(u32)) {
        let (a, b) = if a.x <= b.x { (a, b) } else { (b, a) };
        let edge = |i: usize| self.low.x + self.size.x * i as f64 / self.columns as f64;
        let y = |x: f64| a.y + (b.y - a.y) * ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0);
        for i in self.column(a.x)..=self.column(b.x) {
            // only the rows it goes through within this column
            let (p, q) = if b.x > a.x { (y(edge(i)), y(edge(i + 1))) } else { (a.y, b.y) };
            // (one row more where rounding could put the line on the other side)
            let slack = 1e-9 * self.size.y;
            for j in self.row(p.min(q) - slack)..=self.row(p.max(q) + slack) { into((i * self.rows + j) as u32) }
        }
    }
}

/// How many steps a sweep over these rings takes, from below to above and from left to right. It goes from height to height and passes along all lines it
/// crosses there, and once more for every place where a ring begins. That is nothing for an ordinary drawing, also a large one, and grows with the
/// square for many waves side by side.
pub fn sweep(rings: &[Vec<Vec2>]) -> [f64; 2] {
    [one_way(rings, |p| p.y), one_way(rings, |p| p.x)]
}
fn one_way(rings: &[Vec<Vec2>], along: impl Fn(&Vec2) -> f64) -> f64 {
    let (mut stops, mut low, mut high) = (Vec::new(), Vec::new(), Vec::new());
    for r in rings {
        let mut h: Vec<f64> = r.iter().map(&along).filter(|v| v.is_finite()).collect();
        h.dedup();
        while h.len() > 1 && h.first() == h.last() { h.pop(); }
        let n = h.len();
        if n < 2 { continue }
        for i in 0..n {
            let (before, here, after) = (h[(i + n - 1) % n], h[i], h[(i + 1) % n]);
            if here < before && here < after { low.push(here) }
            if here > before && here > after { high.push(here) }
        }
        stops.append(&mut h);
    }
    for v in [&mut stops, &mut low, &mut high] { v.sort_unstable_by(f64::total_cmp) }
    stops.dedup();
    // two sides go up from every low place, two end at every high one
    let (mut begun, mut ended, mut steps) = (0, 0, 0.0);
    for s in stops {
        let first = begun;
        while begun < low.len() && low[begun] <= s { begun += 1 }
        steps += 2.0 * (begun - ended) as f64 * (1 + begun - first) as f64;
        while ended < high.len() && high[ended] <= s { ended += 1 }
    }
    steps
}
