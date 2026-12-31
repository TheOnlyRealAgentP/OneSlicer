//! Shapes given by a number at each place of a net: above zero is inside. Their outlines are the lines where the number is zero. So a picture becomes a
//! shape, a border around it of any width is only another number away, and outlines never cross themselves, whatever the picture is.
use solidkit::{Vec2, vec2};
use std::collections::HashMap;

/// Outlines with the inside on their left: around a shape against the clock, around a hole with it.
pub type Rings = Vec<Vec<Vec2>>;

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub w: usize,
    pub h: usize,
    /// millimeters from one place to the next
    pub step: f64,
    /// where the first place is; rows go up from there
    pub at: Vec2,
    pub v: Vec<f32>,
}

/// An outline never comes nearer to a place than this share of a step: so its points stay apart.
const NEAR: f64 = 0.04;

impl Field {
    /// A net of these places with what `f` says at each.
    pub fn new(at: Vec2, step: f64, w: usize, h: usize, f: impl Fn(Vec2) -> f64) -> Field {
        let mut v = Vec::with_capacity(w * h);
        for j in 0..h { for i in 0..w { v.push(f(vec2(at.x + i as f64 * step, at.y + j as f64 * step)) as f32) } }
        Field { w, h, step, at, v }
    }
    pub fn place(&self, i: usize, j: usize) -> Vec2 {
        vec2(self.at.x + i as f64 * self.step, self.at.y + j as f64 * self.step)
    }
    /// The same net with other numbers.
    pub fn with(&self, v: Vec<f32>) -> Field {
        assert_eq!(v.len(), self.v.len());
        Field { v, ..*self }
    }
    pub fn map(&self, f: impl Fn(f64) -> f64) -> Field {
        self.with(self.v.iter().map(|v| f(f64::from(*v)) as f32).collect())
    }
    /// Wider by so much on all sides, or narrower. Only for what `depth` gives.
    pub fn grown(&self, by: f64) -> Field {
        self.map(|v| v + by)
    }
    pub fn and(&self, o: &Field) -> Field {
        self.with(self.v.iter().zip(&o.v).map(|(a, b)| a.min(*b)).collect())
    }
    pub fn or(&self, o: &Field) -> Field {
        self.with(self.v.iter().zip(&o.v).map(|(a, b)| a.max(*b)).collect())
    }
    pub fn without(&self, o: &Field) -> Field {
        self.with(self.v.iter().zip(&o.v).map(|(a, b)| a.min(-*b)).collect())
    }
    /// The same shape at other places, with what `f` says there added to it: something round or straight that is known exactly.
    pub fn or_shape(&self, f: impl Fn(Vec2) -> f64) -> Field {
        self.or(&Field::new(self.at, self.step, self.w, self.h, f))
    }
    pub fn without_shape(&self, f: impl Fn(Vec2) -> f64) -> Field {
        self.without(&Field::new(self.at, self.step, self.w, self.h, f))
    }
    fn inside(&self, k: usize) -> bool {
        self.v[k] > 0.0
    }
    /// How much is inside, roughly: every place counts for its surroundings.
    pub fn area(&self) -> f64 {
        self.v.iter().filter(|v| **v > 0.0).count() as f64 * self.step * self.step
    }
    /// Left right of what is inside, and its lower and upper end.
    pub fn around(&self) -> Option<(Vec2, Vec2)> {
        let (mut l, mut h) = ((usize::MAX, usize::MAX), (0, 0));
        for j in 0..self.h { for i in 0..self.w { if self.inside(j * self.w + i) { l = (l.0.min(i), l.1.min(j)); h = (h.0.max(i), h.1.max(j)) } } }
        (l.0 != usize::MAX).then(|| (self.place(l.0, l.1), self.place(h.0, h.1)))
    }

    /// What hangs together: a number for each place, and for each number how many places it has, one of them, and whether they are inside.
    fn pieces(&self) -> (Vec<u32>, Vec<(usize, usize, bool)>) {
        let mut of = vec![u32::MAX; self.v.len()];
        let mut found = Vec::new();
        let mut next = Vec::new();
        for k in 0..self.v.len() {
            if of[k] != u32::MAX { continue }
            let (n, is) = (found.len() as u32, self.inside(k));
            let mut count = 0;
            of[k] = n;
            next.push(k);
            while let Some(k) = next.pop() {
                count += 1;
                let (i, j) = (k % self.w, k / self.w);
                for q in [(i > 0).then(|| k - 1), (i + 1 < self.w).then(|| k + 1), (j > 0).then(|| k - self.w), (j + 1 < self.h).then(|| k + self.w)].into_iter().flatten() {
                    if of[q] == u32::MAX && self.inside(q) == is { of[q] = n; next.push(q) }
                }
            }
            found.push((count, k, is));
        }
        (of, found)
    }
    /// Specks and holes smaller than this many square millimeters are gone.
    pub fn without_specks(mut self, least: f64) -> Field {
        let (of, found) = self.pieces();
        let least = least / (self.step * self.step);
        for (v, n) in self.v.iter_mut().zip(&of) { if (found[*n as usize].0 as f64) < least { *v = -*v } }
        self
    }
    /// What is enclosed belongs to it.
    pub fn filled(mut self) -> Field {
        let (of, found) = self.pieces();
        let w = self.w;
        // whatever lies at the border of the net is outside
        let mut out = vec![false; found.len()];
        for (k, n) in of.iter().enumerate() { if k < w || k >= of.len() - w || k % w == 0 || k % w == w - 1 { out[*n as usize] = true } }
        for (v, n) in self.v.iter_mut().zip(&of) { if !out[*n as usize] && !found[*n as usize].2 { *v = -*v } }
        self
    }
    /// Slits narrower than twice `r` are gone, everything else is where it was. For what `depth` gives.
    pub fn bridged(&self, r: f64) -> Field {
        self.grown(r).depth().grown(-r).or(self).depth()
    }
    /// How many shapes there are.
    pub fn shapes(&self) -> usize {
        self.pieces().1.iter().filter(|p| p.2).count()
    }

    /// A little softer: each number becomes the middle of those around it, as far as `radius` millimeters.
    pub fn softened(&self, radius: f64) -> Field {
        let r = radius / self.step;
        if r < 0.5 { return self.clone() }
        let n = r.ceil() as usize;
        let ws: Vec<f32> = (0..=n).map(|i| { let t = 1.0 - (i as f64 / (r + 1.0)).powi(2); (t * t) as f32 }).collect();
        let all: f32 = ws[0] + 2.0 * ws[1..].iter().sum::<f32>();
        let soften = |v: &[f32], w: usize, h: usize| -> Vec<f32> {
            // along the rows, and turned over, so that the next time it goes along the columns
            let mut out = vec![0.0; w * h];
            for j in 0..h {
                let row = &v[j * w..(j + 1) * w];
                for i in 0..w {
                    let mut s = row[i] * ws[0];
                    for (d, k) in ws.iter().enumerate().skip(1) { s += k * (row[i.saturating_sub(d)] + row[(i + d).min(w - 1)]) }
                    out[i * h + j] = s / all;
                }
            }
            out
        };
        self.with(soften(&soften(&self.v, self.w, self.h), self.h, self.w))
    }

    /// Is the crossing between two places, and how far from the first one?
    fn crossing(&self, a: usize, b: usize) -> f64 {
        let (p, q) = (f64::from(self.v[a]), f64::from(self.v[b]));
        (p / (p - q)).clamp(NEAR, 1.0 - NEAR)
    }
    /// The lines in each cell of the net: from one of its sides to another, given by the numbers of the sides.
    fn lines(&self) -> Vec<(u32, u32)> {
        let w = self.w;
        let mut out = Vec::new();
        for j in 0..self.h.saturating_sub(1) { for i in 0..w - 1 {
            let k = j * w + i;
            let c = [k, k + 1, k + w + 1, k + w];
            let is = c.map(|c| self.inside(c));
            if is == [true; 4] || is == [false; 4] { continue }
            // a side is known by its place and by whether it goes up
            let side = [2 * k, 2 * (k + 1) + 1, 2 * (k + w), 2 * k + 1].map(|s| s as u32);
            // two corners across from each other: does the middle belong to them?
            let two = is[0] == is[2] && is[1] == is[3];
            let joined = c.iter().map(|c| self.v[*c]).sum::<f32>() > 0.0;
            for e in 0..4 {
                if !(is[e] && !is[(e + 1) % 4]) { continue }
                let to = if two { if joined { (e + 1) % 4 } else { (e + 3) % 4 } } else { (1..4).map(|d| (e + d) % 4).find(|f| !is[*f] && is[(f + 1) % 4]).unwrap_or(e) };
                out.push((side[e], side[to]));
            }
        } }
        out
    }
    fn at_side(&self, s: u32) -> Vec2 {
        let k = s as usize / 2;
        let (i, j) = (k % self.w, k / self.w);
        let p = self.place(i, j);
        // (as the finished mesh will have it, so that a point is the same wherever it is used)
        let round = |v: f64| f64::from(v as f32);
        if s % 2 == 0 { vec2(round(p.x + self.crossing(k, k + 1) * self.step), round(p.y)) } else { vec2(round(p.x), round(p.y + self.crossing(k, k + self.w) * self.step)) }
    }
    /// The outlines, with no more points than they need: none is farther than `by` from where it was. What reaches the border of the net ends there.
    pub fn rings(&self, by: f64) -> Rings {
        let mut f = self.clone();
        for j in 0..f.h { for i in 0..f.w { if i == 0 || j == 0 || i + 1 == f.w || j + 1 == f.h { let k = j * f.w + i; f.v[k] = f.v[k].min(-1e-3) } } }
        let lines = f.lines();
        let next: HashMap<u32, u32> = lines.iter().copied().collect();
        let mut done = std::collections::HashSet::with_capacity(lines.len());
        let mut out = Vec::new();
        for (from, _) in &lines {
            if done.contains(from) { continue }
            let (mut ring, mut s) = (Vec::new(), *from);
            while done.insert(s) { ring.push(f.at_side(s)); s = next[&s]; }
            let ring = plainer(&ring, by);
            if ring.len() > 2 { out.push(ring) }
        }
        out
    }

    /// How deep each place lies inside: the distance in mm to the nearest outline, below zero outside of it.
    pub fn depth(&self) -> Field {
        let (w, h) = (self.w, self.h);
        let mut near: Vec<Option<Vec2>> = vec![None; w * h];
        // around the outline exactly
        for (from, to) in self.lines() {
            let (a, b) = (self.at_side(from), self.at_side(to));
            let k = from.min(to) as usize / 2;
            let (ci, cj) = (k % w, k / w);
            for j in cj.saturating_sub(2)..(cj + 4).min(h) { for i in ci.saturating_sub(2)..(ci + 4).min(w) {
                let p = self.place(i, j);
                let d = b - a;
                let t = ((p - a).dot(d) / d.dot(d).max(1e-18)).clamp(0.0, 1.0);
                let q = a + d * t;
                let n = &mut near[j * w + i];
                if n.is_none_or(|o| (p - q).length() < (p - o).length()) { *n = Some(q) }
            } }
        }
        // and from there on each place asks the ones beside it which point of the outline is nearest to them
        let ask = |near: &mut Vec<Option<Vec2>>, i: usize, j: usize, from: &[(i32, i32)]| {
            let p = self.place(i, j);
            let mut best = near[j * w + i].map(|q| ((p - q).length(), q));
            for (di, dj) in from {
                let (a, b) = (i as i32 + di, j as i32 + dj);
                if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 { continue }
                if let Some(q) = near[b as usize * w + a as usize] { let d = (p - q).length(); if best.is_none_or(|b| d < b.0) { best = Some((d, q)) } }
            }
            near[j * w + i] = best.map(|b| b.1);
        };
        for j in 0..h {
            for i in 0..w { ask(&mut near, i, j, &[(-1, 0), (-1, -1), (0, -1), (1, -1)]) }
            for i in (0..w).rev() { ask(&mut near, i, j, &[(1, 0)]) }
        }
        for j in (0..h).rev() {
            for i in (0..w).rev() { ask(&mut near, i, j, &[(1, 0), (1, 1), (0, 1), (-1, 1)]) }
            for i in 0..w { ask(&mut near, i, j, &[(-1, 0)]) }
        }
        let far = (w + h) as f64 * self.step;
        self.with((0..w * h).map(|k| {
            let d = near[k].map_or(far, |q| (self.place(k % w, k / w) - q).length());
            (if self.inside(k) { d } else { -d }) as f32
        }).collect())
    }
}

/// Fewer points along a closed line (after D. Douglas and T. Peucker, "Algorithms for the reduction of the number of points required to represent a
/// digitized line or its caricature", Cartographica 10, 1973). It begins at the same points whatever its first one is.
pub fn plainer(ring: &[Vec2], by: f64) -> Vec<Vec2> {
    let n = ring.len();
    if n < 5 || by <= 0.0 { return ring.to_vec() }
    let first = (0..n).min_by(|a, b| (ring[*a].x, ring[*a].y).partial_cmp(&(ring[*b].x, ring[*b].y)).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(0);
    let at = |i: usize| ring[(first + i) % n];
    let far = (1..n).max_by(|a, b| (at(*a) - at(0)).length().total_cmp(&(at(*b) - at(0)).length())).unwrap_or(n / 2);
    let mut keep = vec![false; n + 1];
    keep[0] = true;
    keep[far] = true;
    let mut todo = vec![(0, far), (far, n)];
    while let Some((a, b)) = todo.pop() {
        let (p, q) = (at(a), at(b));
        let d = q - p;
        let long = d.length();
        let mut most = (by, 0);
        for i in a + 1..b {
            let r = at(i) - p;
            let off = if long < 1e-9 { r.length() } else { let t = (r.dot(d) / (long * long)).clamp(0.0, 1.0); (r - d * t).length() };
            if off > most.0 { most = (off, i) }
        }
        if most.1 > 0 { keep[most.1] = true; todo.push((a, most.1)); todo.push((most.1, b)) }
    }
    (0..n).filter(|i| keep[*i]).map(at).collect()
}

/// What outlines enclose, holes taken off.
pub fn area(rings: &Rings) -> f64 {
    rings.iter().map(|r| (0..r.len()).map(|i| r[i].cross(r[(i + 1) % r.len()])).sum::<f64>() / 2.0).sum()
}
/// The same outlines the other way round: what was inside is outside.
pub fn turned_over(rings: &Rings) -> Rings {
    rings.iter().map(|r| r.iter().rev().copied().collect()).collect()
}
/// Seen in a mirror that stands along the y axis.
pub fn mirrored(rings: &Rings) -> Rings {
    rings.iter().map(|r| r.iter().rev().map(|p| vec2(-p.x, p.y)).collect()).collect()
}

/// Depth below the border of a rectangle with round corners, in the middle of which is `c`.
pub fn block(c: Vec2, half: Vec2, round: f64) -> impl Fn(Vec2) -> f64 {
    let r = round.min(half.x).min(half.y).max(0.0);
    move |p| {
        let (x, y) = ((p.x - c.x).abs() - half.x + r, (p.y - c.y).abs() - half.y + r);
        r - vec2(x.max(0.0), y.max(0.0)).length() - x.max(y).min(0.0)
    }
}
pub fn disk(c: Vec2, r: f64) -> impl Fn(Vec2) -> f64 {
    move |p| r - (p - c).length()
}
