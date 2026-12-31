//! Supports as they are in the file: do they stay away from the part, does every line stand on something, and how wide are they where they end.
use crate::file::{File, Move};
use std::collections::{BTreeMap, HashMap};

type P = [f64; 2];
const CELL: f64 = 1.;
#[derive(Default)]
struct Points(HashMap<(i32, i32), Vec<P>>);

fn cell(p: P) -> (i32, i32) { ((p[0] / CELL).floor() as i32, (p[1] / CELL).floor() as i32) }
impl Points {
    fn add(&mut self, p: P) { self.0.entry(cell(p)).or_default().push(p) }
    /// how far the next one is; more than `most` counts as nothing
    fn near(&self, p: P, most: f64) -> Option<f64> {
        // most have one close by: the wide search only where the narrow one found nothing
        if most > 1. { if let Some(d) = self.near(p, 1.) { return Some(d) } }
        let (c, k) = (cell(p), (most / CELL).ceil() as i32);
        (-k..=k).flat_map(|x| (-k..=k).map(move |y| (c.0 + x, c.1 + y))).filter_map(|c| self.0.get(&c)).flatten().map(|q| (p[0] - q[0]).hypot(p[1] - q[1])).min_by(f64::total_cmp).filter(|d| *d <= most)
    }
}
fn along(m: &Move) -> Vec<P> {
    let n = (m.length / 0.3).ceil().max(1.) as usize;
    if let Some(c) = m.center {
        // around the middle, the way it is turned; back at the start is a whole circle
        let angle = |p: [f64; 3]| (p[1] - c[1]).atan2(p[0] - c[0]);
        let r = (m.from[0] - c[0]).hypot(m.from[1] - c[1]);
        let (a, mut by) = (angle(m.from), angle(m.to) - angle(m.from));
        if m.clockwise { while by >= -1e-9 { by -= std::f64::consts::TAU } } else { while by <= 1e-9 { by += std::f64::consts::TAU } }
        return (0..=n).map(|i| { let t = a + by * i as f64 / n as f64; [c[0] + r * t.cos(), c[1] + r * t.sin()] }).collect();
    }
    (0..=n).map(|i| { let t = i as f64 / n as f64; [m.from[0] + (m.to[0] - m.from[0]) * t, m.from[1] + (m.to[1] - m.from[1]) * t] }).collect()
}

#[derive(Default)]
pub struct Report {
    pub layers: usize,
    pub meters: f64,
    /// (line, mm): the closest a line of the supports comes to a line of the part on the same height
    pub closest: Option<(usize, f64)>,
    /// (line, mm): the farthest a line of the supports lies beside everything on the layer below
    pub hangs: Option<(usize, f64)>,
    /// where a support ends below the part: how wide it is there, in mm
    pub ends: Vec<f64>,
    pub kinds: BTreeMap<String, f64>,
}

pub fn look(f: &File) -> Report {
    let mut r = Report::default();
    let mut layers: BTreeMap<i64, (Points, Points, Vec<(usize, P)>)> = BTreeMap::new();
    for m in f.moves.iter().filter(|m| m.e > 0. && m.length > 0.) {
        let role = f.role(m);
        if ["Skirt", "Brim", "Prime tower", "Custom", "Undefined"].iter().any(|k| role.contains(k)) { continue }
        let l = layers.entry((m.layer * 1000.).round() as i64).or_default();
        let support = role.contains("Support");
        if support { r.meters += m.length / 1000.; *r.kinds.entry(role.to_string()).or_default() += m.length / 1000. }
        for p in along(m) { if support { l.1.add(p); l.2.push((m.line, p)) } else { l.0.add(p) } }
    }
    let heights: Vec<i64> = layers.keys().copied().collect();
    r.layers = layers.values().filter(|l| !l.2.is_empty()).count();
    for (n, z) in heights.iter().enumerate() {
        let (part, _, lines) = &layers[z];
        for (line, p) in lines {
            if let Some(d) = part.near(*p, 3.) { if r.closest.is_none_or(|c| d < c.1) { r.closest = Some((*line, d)) } }
        }
        // what is below: the layers down to 0.6 mm, for supports may be thicker than the part's layers
        if n > 0 {
            let below: Vec<_> = heights[..n].iter().rev().take_while(|b| z - **b <= 450).map(|b| &layers[b]).collect();
            for (line, p) in lines {
                let mut d = f64::MAX;
                for b in below.iter().flat_map(|b| [&b.1, &b.0]) { if d <= 1. { break } d = d.min(b.near(*p, 6.).unwrap_or(99.)) }
                if r.hangs.is_none_or(|c| d > c.1) { r.hangs = Some((*line, d)) }
            }
        }
        // the ends: pieces that hang together and have no support above them
        let above: Vec<_> = heights[n + 1..].iter().take_while(|a| **a - z <= 450).map(|a| &layers[a].1).collect();
        let mut left: Vec<P> = lines.iter().map(|l| l.1).collect();
        left.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        left.dedup();
        let mut at: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, p) in left.iter().enumerate() { at.entry(cell(*p)).or_default().push(i) }
        let mut seen = vec![false; left.len()];
        for i in 0..left.len() {
            if seen[i] { continue }
            seen[i] = true;
            let (mut open, mut b, mut goes_on) = (vec![i], [f64::MAX, f64::MAX, f64::MIN, f64::MIN], false);
            while let Some(k) = open.pop() {
                let p = left[k];
                b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
                goes_on |= above.iter().any(|a| a.near(p, 0.6).is_some());
                let c = cell(p);
                for c in (-1..=1).flat_map(|x| (-1..=1).map(move |y| (c.0 + x, c.1 + y))) {
                    for &q in at.get(&c).into_iter().flatten() { if !seen[q] && (left[q][0] - p[0]).hypot(left[q][1] - p[1]) < 0.7 { seen[q] = true; open.push(q) } }
                }
            }
            if !goes_on { r.ends.push((b[2] - b[0]).max(b[3] - b[1]) + 0.42) }
        }
    }
    r.ends.sort_by(f64::total_cmp);
    r
}

/// How far the lines of each kind lie beside everything that was printed before them, on the layer below or on their own: (line, mm) at the most, and
/// how many meters lie farther than one line away. Without the first layer; supports count as something below.
pub fn air(f: &File) -> BTreeMap<String, (usize, f64, f64)> {
    let mut out: BTreeMap<String, (usize, f64, f64)> = BTreeMap::new();
    let mut layers: BTreeMap<i64, Points> = BTreeMap::new();
    let (mut line, mut own): (Vec<P>, Option<(i64, u16)>) = (vec![], None);
    let mut end = [f64::NAN; 3];
    let first = f.moves.iter().filter(|m| m.e > 0. && m.length > 0.).map(|m| (m.layer * 1000.).round() as i64).min().unwrap_or(0);
    for m in f.moves.iter().filter(|m| m.e > 0. && m.length > 0.) {
        let z = (m.layer * 1000.).round() as i64;
        // a new line: what the last one printed is there now
        if m.from != end || own != Some((z, m.role)) {
            if let Some((z, _)) = own { let l = layers.entry(z).or_default(); for p in line.drain(..) { l.add(p) } }
            own = Some((z, m.role));
        }
        end = m.to;
        let points = along(m);
        if z > first {
            let there: Vec<&Points> = layers.range(z - 450..=z).map(|l| l.1).collect();
            let mut worst = 0f64;
            for p in &points {
                let mut d = f64::MAX;
                for l in &there { if d <= 0.5 { break } d = d.min(l.near(*p, 6.).unwrap_or(99.)) }
                worst = worst.max(d);
            }
            let r = out.entry(f.role(m).to_string()).or_insert((0, 0., 0.));
            if worst > r.1 { (r.0, r.1) = (m.line, worst) }
            if worst > 0.6 { r.2 += m.length / 1000. }
        }
        line.extend(points);
    }
    out
}
