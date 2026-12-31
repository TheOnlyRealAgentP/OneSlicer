//! Infill of straight lines that is dense near the walls and under the top of a part, and lighter further inside.
//!
//! The pattern is made as usual, with the density it has near the walls. Its lines are numbered; further in every second line ends, then
//! every second of what is left, so each step halves the density and the lines that go on are never cut. Where a line ends it goes on
//! until it meets one that stays; in a pattern whose lines all run the same way it turns to its neighbor. No end hangs loose.
//!
//! How deep a place lies is measured along each line, without a grid: near the wall is what lies within a distance of the outline of the
//! layer, under the top is what is no longer inside of the part that much higher up.

use crate::tall::Section;

/// The object, once for all layers.
pub struct Object {
    layers: Vec<Layer>,
}
struct Layer {
    top: f64,
    sides: Vec<[[f64; 2]; 2]>,
}

/// Parallel lines: `normal` · place = `first` + number · `spacing`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Family {
    pub normal: [f64; 2],
    pub first: f64,
    pub spacing: f64,
}

/// One piece of a line of the family.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub family: u32,
}

/// How the density falls: in `steps` halves; the lightest begins `depth` below the inside of the walls and of the top layers.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Grading {
    pub steps: u32,
    pub depth: f64,
    /// how thick the walls are, and the closed layers on top; no wall: only the top counts
    pub walls: f64,
    pub top: f64,
    pub near_walls: bool,
    /// how far before the middle of the other line an end stops
    pub short: f64,
}

/// Halvings that keep the inside at least as dense as wanted.
pub fn steps(outside: f64, inside: f64) -> u32 {
    if !(outside > 0.) || !(inside > 0.) { return 0 }
    ((outside / inside * (1. + 1e-6)).log2().floor().max(0.) as u32).min(6)
}

/// Pieces of a line, sorted and apart from each other.
type Pieces = Vec<[f64; 2]>;

impl Object {
    pub fn new(sections: &[Section]) -> Object {
        let layers = sections.iter().map(|s| {
            let mut sides = vec![];
            for ring in s.islands.iter().flatten() {
                for (i, p) in ring.iter().enumerate() {
                    let q = ring[(i + 1) % ring.len()];
                    if *p != q && p.iter().chain(&q).all(|v| v.is_finite()) { sides.push([*p, q]) }
                }
            }
            Layer { top: s.top, sides }
        });
        Object { layers: layers.collect() }
    }

    /// The lines of this layer as they are printed: each a few corners.
    pub fn grade(&self, layer: usize, families: &[Family], lines: &[Line], g: &Grading) -> Vec<Vec<[f64; 2]>> {
        let whole = |l: &Line| vec![l.from, l.to];
        if g.steps == 0 || layer >= self.layers.len() || lines.iter().any(|l| l.family as usize >= families.len()) {
            return lines.iter().map(whole).collect();
        }
        let all: Vec<Drawn> = lines.iter().map(|l| Drawn::new(l, &families[l.family as usize], g.steps)).collect();
        let there: Vec<Pieces> = all.iter().map(|l| if l.level >= g.steps { vec![[0., l.length]] } else { self.present(layer, l, g, families) }).collect();
        let find = Finder::new(families.len(), &all);
        let mut out = Vec::with_capacity(lines.len());
        for (i, l) in all.iter().enumerate() {
            if l.level >= g.steps {
                out.push(whole(&lines[i]));
                continue;
            }
            // both ends move outward to something that stays; pieces that run into each other by that are one
            let mut pieces: Vec<([f64; 2], [Option<[f64; 2]>; 2])> = vec![];
            for p in &there[i] {
                let (a, turn_a) = if p[0] <= 0. { (0., None) } else { find.anchor(i, p[0], -1., families, &all, &there, g) };
                let (b, turn_b) = if p[1] >= l.length { (l.length, None) } else { find.anchor(i, p[1], 1., families, &all, &there, g) };
                match pieces.last_mut() {
                    Some((last, turns)) if a <= last[1] => {
                        if b > last[1] { (last[1], turns[1]) = (b, turn_b) }
                    }
                    _ => pieces.push(([a, b], [turn_a, turn_b])),
                }
            }
            for ([a, b], [turn_a, turn_b]) in pieces {
                if b - a < 1e-3 { continue }
                let mut c = Vec::with_capacity(4);
                c.extend(turn_a);
                c.extend([l.at(a), l.at(b)]);
                c.extend(turn_b);
                out.push(c);
            }
        }
        out
    }

    /// Where a line of this level is printed at all.
    fn present(&self, layer: usize, l: &Drawn, g: &Grading, families: &[Family]) -> Pieces {
        let reach = g.depth * (l.level + 1) as f64 / g.steps as f64;
        let mut p: Pieces = vec![];
        if g.near_walls {
            let r = g.walls + reach;
            for s in &self.layers[layer].sides {
                if let Some([a, b]) = within(l, s, r) && b > 0. && a < l.length { p.push([a.max(0.), b.min(l.length)]) }
            }
        }
        // what is no longer inside of the part further up; looked at about every half millimeter, which is less than any closed top
        let (here, high) = (self.layers[layer].top, self.layers[layer].top + g.top + reach);
        let mut seen = here;
        let above = &self.layers[layer + 1..];
        if above.last().is_none_or(|t| t.top < high - 1e-6) { return vec![[0., l.length]] }
        for (k, u) in above.iter().enumerate() {
            if u.top > high + 1e-6 { break }
            let last = above.get(k + 1).is_none_or(|n| n.top > high + 1e-6);
            if u.top - seen < 0.5 && !last { continue }
            seen = u.top;
            outside(l, &u.sides, &mut p);
        }
        // holes that are shorter than the lines there are apart are not worth two ends
        joined(p, 2f64.powi(l.level as i32 + 1) * families[l.family].spacing)
    }
}

struct Drawn {
    from: [f64; 2],
    way: [f64; 2],
    length: f64,
    family: usize,
    number: i64,
    /// how often its number can be halved: it stays that many steps
    level: u32,
}

impl Drawn {
    fn new(l: &Line, f: &Family, steps: u32) -> Drawn {
        let d = [l.to[0] - l.from[0], l.to[1] - l.from[1]];
        let length = d[0].hypot(d[1]);
        let way = if length > 0. { [d[0] / length, d[1] / length] } else { [1., 0.] };
        let mid = [(l.from[0] + l.to[0]) / 2., (l.from[1] + l.to[1]) / 2.];
        let number = ((mid[0] * f.normal[0] + mid[1] * f.normal[1] - f.first) / f.spacing).round() as i64;
        Drawn { from: l.from, way, length, family: l.family as usize, number, level: number.trailing_zeros().min(steps) }
    }
    fn at(&self, t: f64) -> [f64; 2] {
        [self.from[0] + self.way[0] * t, self.from[1] + self.way[1] * t]
    }
}

/// Where the line is within r of a side: always one piece, as the side with its surroundings has no dents.
fn within(l: &Drawn, [p, q]: &[[f64; 2]; 2], r: f64) -> Option<[f64; 2]> {
    let along = |c: &[f64; 2]| { let d = [c[0] - l.from[0], c[1] - l.from[1]]; (d[0] * l.way[0] + d[1] * l.way[1], d[0] * l.way[1] - d[1] * l.way[0]) };
    let ((tp, dp), (tq, dq)) = (along(p), along(q));
    // the whole side lies too far on one side of the line
    if dp.min(dq) > r || dp.max(dq) < -r { return None }
    let mut out = [f64::INFINITY, f64::NEG_INFINITY];
    let mut add = |a: f64, b: f64| if a <= b { out = [out[0].min(a), out[1].max(b)] };
    for (t, d) in [(tp, dp), (tq, dq)] {
        if d.abs() <= r { let h = (r * r - d * d).sqrt(); add(t - h, t + h) }
    }
    // the band beside it: the place along the side lies between its ends, and the distance from it is small enough
    let (st, sd) = (tq - tp, dq - dp);
    let long = st.hypot(sd);
    if long > 0. {
        let (ut, ud) = (st / long, sd / long);
        // along the side: (t - tp) ut - dp ud, from 0 to long; across it: (t - tp) ud + dp ut, from -r to r
        let (mut a, mut b) = (f64::NEG_INFINITY, f64::INFINITY);
        for (slope, value, low, high) in [(ut, -dp * ud, 0., long), (ud, dp * ut, -r, r)] {
            if slope.abs() < 1e-12 {
                if value < low || value > high { (a, b) = (1., 0.) }
            } else {
                let (x, y) = ((low - value) / slope + tp, (high - value) / slope + tp);
                (a, b) = (a.max(x.min(y)), b.min(x.max(y)));
            }
        }
        add(a, b);
    }
    (out[0] <= out[1]).then_some(out)
}

/// Adds where the line is not inside of the outlines.
fn outside(l: &Drawn, sides: &[[[f64; 2]; 2]], p: &mut Pieces) {
    let mut cuts: Vec<f64> = vec![];
    for [a, b] in sides {
        let d = |c: &[f64; 2]| (c[0] - l.from[0]) * l.way[1] - (c[1] - l.from[1]) * l.way[0];
        let (da, db) = (d(a), d(b));
        if (da > 0.) != (db > 0.) {
            let s = da / (da - db);
            let c = [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s];
            cuts.push((c[0] - l.from[0]) * l.way[0] + (c[1] - l.from[1]) * l.way[1]);
        }
    }
    cuts.sort_unstable_by(f64::total_cmp);
    let mut start = 0f64;
    for c in cuts.chunks_exact(2) {
        if c[0] > start && start < l.length { p.push([start, c[0].min(l.length)]) }
        start = start.max(c[1]);
    }
    if start < l.length { p.push([start, l.length]) }
}

/// Sorted, and one where they touch or nearly do.
fn joined(mut p: Pieces, gap: f64) -> Pieces {
    p.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
    let mut out: Pieces = vec![];
    for x in p {
        match out.last_mut() {
            Some(l) if x[0] <= l[1] + gap => l[1] = l[1].max(x[1]),
            _ => out.push(x),
        }
    }
    out
}

/// The pieces with a number in each family.
struct Finder(Vec<std::collections::HashMap<i64, Vec<usize>>>);

impl Finder {
    fn new(families: usize, all: &[Drawn]) -> Finder {
        let mut f = Finder(vec![Default::default(); families]);
        for (i, l) in all.iter().enumerate() { f.0[l.family].entry(l.number).or_default().push(i) }
        f
    }

    /// Where a line that would end at t, going on in direction `out`, ends instead: at one that stays. With a turn if that is its neighbor.
    #[allow(clippy::too_many_arguments)]
    fn anchor(&self, i: usize, t: f64, out: f64, families: &[Family], all: &[Drawn], there: &[Pieces], g: &Grading) -> (f64, Option<[f64; 2]>) {
        let l = &all[i];
        let end = if out > 0. { l.length } else { 0. };
        // the line `k` is printed where it passes this place
        let stays = |k: usize, p: [f64; 2]| {
            let o = &all[k];
            let s = (p[0] - o.from[0]) * o.way[0] + (p[1] - o.from[1]) * o.way[1];
            o.level > l.level && s >= -1e-6 && s <= o.length + 1e-6 && there[k].iter().any(|x| s >= x[0] - 1e-6 && s <= x[1] + 1e-6)
        };
        let mut best: Option<f64> = None;
        for (f, family) in families.iter().enumerate().filter(|f| f.0 != l.family) {
            let slope = l.way[0] * family.normal[0] + l.way[1] * family.normal[1];
            if slope.abs() < 1e-6 { continue }
            // numbers of that family from here on
            let at = |t: f64| { let p = l.at(t); (p[0] * family.normal[0] + p[1] * family.normal[1] - family.first) / family.spacing };
            let (from, to, up) = (at(t), at(end), slope * out > 0.);
            let mut n = if up { from.ceil() } else { from.floor() };
            while if up { n <= to } else { n >= to } {
                let x = t + (n - from) * family.spacing / slope;
                if best.is_some_and(|b| (x - t).abs() >= (b - t).abs()) { break }
                if self.0[f].get(&(n as i64)).into_iter().flatten().any(|&k| stays(k, l.at(x))) {
                    best = Some(x);
                    break;
                }
                n += if up { 1. } else { -1. };
            }
        }
        if let Some(x) = best {
            // up to the line, not over it
            return ((x - out * g.short).clamp(0., l.length), None);
        }
        // the neighbor that stays, on one side or the other
        let step = 1i64 << l.level;
        let f = &families[l.family];
        if families.iter().enumerate().all(|(k, o)| k == l.family || (o.normal[0] * f.normal[1] - o.normal[1] * f.normal[0]).abs() < 1e-6) {
            for side in [step, -step] {
                let far = side as f64 * f.spacing;
                let p = l.at(t);
                let q = [p[0] + f.normal[0] * far, p[1] + f.normal[1] * far];
                if self.0[l.family].get(&(l.number + side)).into_iter().flatten().any(|&k| stays(k, q)) {
                    let short = far - g.short.min(far.abs() / 2.) * far.signum();
                    return (t, Some([p[0] + f.normal[0] * short, p[1] + f.normal[1] * short]));
                }
            }
        }
        // nothing to hold on to: up to the wall
        (end, None)
    }
}
