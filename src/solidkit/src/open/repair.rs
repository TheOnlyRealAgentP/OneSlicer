//! From loose triangles to a closed surface.

use super::arrange;
use super::shells::{Mender, stop};
use super::{Repair, Report};
use crate::body::{Patch, Raw, next};
use crate::bvh::Bvh;
use crate::cdt::Cdt;
use crate::combine::meet::through;
use crate::combine::weave::flat_view;
use crate::error::{Error, ErrorKind, Result};
use crate::geom::{Box3, Vec2, Vec3, point_segment};
use crate::job::Job;
use crate::par::Groups;
use std::collections::{HashMap, HashSet};

const NONE: u32 = u32::MAX;

/// Triangles with their patches, on the way to becoming a solid.
#[derive(Clone, Default)]
pub(super) struct Soup {
    pub pos: Vec<Vec3>,
    pub tri: Vec<[u32; 3]>,
    pub patch: Vec<u32>,
}

impl Soup {
    fn keep(&mut self, f: impl Fn(&[u32; 3]) -> bool) -> usize {
        let before = self.tri.len();
        let mut k = 0;
        for t in 0..before {
            if f(&self.tri[t]) {
                (self.tri[k], self.patch[k]) = (self.tri[t], self.patch[t]);
                k += 1;
            }
        }
        self.tri.truncate(k);
        self.patch.truncate(k);
        before - k
    }
    fn renumber(&mut self, to: &[u32]) {
        self.tri.iter_mut().flatten().for_each(|v| *v = to[*v as usize]);
    }

    /// Bad numbers go, equal corners become one.
    pub fn weld(&mut self, report: &mut Report) {
        let n = self.pos.len() as u32;
        let good: Vec<bool> = self.pos.iter().map(|p| p.abs().largest() <= crate::FARTHEST && p.is_finite()).collect();
        report.add(Repair::BadNumbers, self.keep(|t| t.iter().all(|&v| v < n && good[v as usize])));
        self.pos.iter_mut().for_each(|p| *p = *p + Vec3::ZERO);
        let mut order: Vec<([u64; 3], u32)> =
            (0..n).filter(|&v| good[v as usize]).map(|v| { let p = self.pos[v as usize]; ([p.x.to_bits(), p.y.to_bits(), p.z.to_bits()], v) }).collect();
        crate::par::sort(&mut order);
        let mut to = vec![0; n as usize];
        for g in order.chunk_by(|a, b| a.0 == b.0) {
            g.iter().for_each(|v| to[v.1 as usize] = g[0].1);
        }
        drop(order);
        self.renumber(&to);
        // Only corners in use are left: a stray one would falsify the size of the model.
        let mut used = vec![NONE; n as usize];
        self.tri.iter().flatten().for_each(|&v| used[v as usize] = 0);
        let mut k = 0;
        for v in 0..n as usize {
            if used[v] == 0 {
                self.pos[k] = self.pos[v];
                used[v] = k as u32;
                k += 1;
            }
        }
        self.pos.truncate(k);
        self.renumber(&used);
        self.tidy(true, report);
    }

    /// Triangles without three different corners, and triangles on top of each other.
    /// `once`: of several equal ones only one stays, unless the surface is closed as it is: two shells that lie on each other in
    /// parts need all of theirs. Not after holes were filled, because that would open them again.
    fn tidy(&mut self, once: bool, report: &mut Report) {
        report.add(Repair::ZeroTriangles, self.keep(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]));
        if !once {
            report.add(Repair::DoubleTriangles, self.single(false));
            return;
        }
        let (tri, patch) = (self.tri.clone(), self.patch.clone());
        let mut gone = self.single(true);
        if gone > 0 {
            let now = self.open_sides().len();
            let single = (std::mem::replace(&mut self.tri, tri), std::mem::replace(&mut self.patch, patch));
            let before = self.open_sides().len();
            // A model that is there twice as a whole needs only one of the two.
            let whole = !single.0.is_empty() && self.tri.len().is_multiple_of(single.0.len());
            if now > before || (before == 0 && !whole) {
                gone = self.single(false);
            } else {
                (self.tri, self.patch) = single;
            }
        }
        report.add(Repair::DoubleTriangles, gone);
    }

    /// Removes what `tidy` says and returns how many.
    fn single(&mut self, once: bool) -> usize {
        let mut seen: HashMap<[u32; 3], (u32, u32)> = HashMap::new();
        let turn = |t: &[u32; 3]| {
            // Sorted corners, and whether that was an even change.
            let i = (0..3).min_by_key(|&i| t[i]).unwrap_or(0);
            let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
            if b < c { ([a, b, c], true) } else { ([a, c, b], false) }
        };
        // Nearly always there are none.
        let mut all = crate::par::make(self.tri.len(), |t| turn(&self.tri[t]).0);
        crate::par::sort(&mut all);
        if all.windows(2).all(|w| w[0] != w[1]) {
            return 0;
        }
        drop(all);
        for t in &self.tri {
            let (k, even) = turn(t);
            let e = seen.entry(k).or_default();
            if even { e.0 += 1 } else { e.1 += 1 }
        }
        if seen.len() == self.tri.len() {
            return 0;
        }
        // Equal ones: one stays. Opposite ones vanish both, unless the surface around them needs one of them: then one of the
        // two was only turned around by mistake.
        let mut around: HashMap<(u32, u32), u32> = HashMap::new();
        if once {
            for t in &self.tri {
                (0..3).for_each(|i| *around.entry((t[i].min(t[(i + 1) % 3]), t[i].max(t[(i + 1) % 3]))).or_default() += 1);
            }
        }
        let needed = |k: &[u32; 3], n: u32| {
            [(k[0], k[1]), (k[1], k[2]), (k[0], k[2])]
                .iter()
                .filter(|s| (around.get(s).copied().unwrap_or(0) - n) % 2 == 1)
                .count()
                > 1
        };
        let mut left: HashMap<[u32; 3], (u32, u32)> = seen
            .into_iter()
            .map(|(k, (a, b))| {
                (
                    k,
                    if once {
                        if a == b { (needed(&k, a + b) as u32, 0) } else { ((a > b) as u32, (b > a) as u32) }
                    } else {
                        (a - a.min(b), b - a.min(b))
                    },
                )
            })
            .collect();
        let mut stay = vec![false; self.tri.len()];
        for (s, t) in stay.iter_mut().zip(&self.tri) {
            let (k, even) = turn(t);
            if let Some(l) = left.get_mut(&k) {
                let l = if even { &mut l.0 } else { &mut l.1 };
                *s = *l > 0;
                *l = l.saturating_sub(1);
            }
        }
        let mut i = 0;
        let mut gone = 0;
        self.tri.retain(|_| {
            i += 1;
            gone += !stay[i - 1] as usize;
            stay[i - 1]
        });
        let mut i = 0;
        self.patch.retain(|_| {
            i += 1;
            stay[i - 1]
        });
        gone
    }

    /// A closed surface in closed pieces that hang together over their sides. Where more than two triangles meet, a piece
    /// continues in itself if it can, so shells that share some sides come apart.
    pub fn pieces(&self) -> Vec<Soup> {
        let side = |h: u32| (self.tri[h as usize / 3][h as usize % 3], self.tri[h as usize / 3][next(h) as usize % 3]);
        let mut all: Vec<(u32, u32, u32)> = (0..3 * self.tri.len() as u32)
            .map(|h| {
                let (a, b) = side(h);
                (a.min(b), a.max(b), h)
            })
            .collect();
        crate::par::sort(&mut all);
        let mut g = Groups::new(self.tri.len());
        let around = || all.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1));
        around().filter(|l| l.len() == 2).for_each(|l| {
            g.join(l[0].2 / 3, l[1].2 / 3);
        });
        let mut sum: Vec<(u32, i32, u32)> = Vec::new();
        for l in around().filter(|l| l.len() != 2) {
            sum.clear();
            sum.extend(l.iter().map(|x| (g.find(x.2 / 3), if side(x.2).0 == x.0 { 1 } else { -1 }, x.2)));
            sum.sort_unstable();
            // The pieces that would be open here need each other: in the order of the file, as shells are rarely mixed there.
            let (mut forth, mut back) = (Vec::new(), Vec::new());
            for p in sum.chunk_by(|a, b| a.0 == b.0) {
                let open = p.iter().map(|x| x.1).sum::<i32>();
                let list = if open > 0 { &mut forth } else { &mut back };
                (0..open.abs()).for_each(|_| list.push((p[0].2, p[0].0)));
            }
            forth.sort_unstable();
            back.sort_unstable();
            for (a, b) in forth.iter().zip(&back) {
                g.join(a.1, b.1);
            }
        }
        let mut number = vec![NONE; self.tri.len()];
        let mut out: Vec<Soup> = Vec::new();
        let mut order: Vec<(u32, u32)> = Vec::with_capacity(self.tri.len());
        for t in 0..self.tri.len() as u32 {
            let k = &mut number[g.find(t) as usize];
            if *k == NONE {
                *k = out.len() as u32;
                out.push(Soup::default());
            }
            order.push((*k, t));
        }
        order.sort_unstable();
        // For each corner the piece that used it last, and its number there.
        let mut last = vec![(NONE, NONE); self.pos.len()];
        for (k, t) in order {
            let s = &mut out[k as usize];
            s.tri.push(self.tri[t as usize].map(|v| {
                let x = &mut last[v as usize];
                if x.0 != k {
                    *x = (k, s.pos.len() as u32);
                    s.pos.push(self.pos[v as usize]);
                }
                x.1
            }));
            s.patch.push(self.patch[t as usize]);
        }
        out
    }

    /// The other way around.
    pub fn turn(&mut self) {
        self.tri.iter_mut().for_each(|t| t.swap(1, 2));
    }

    pub fn add(&mut self, o: &Soup) {
        let n = self.pos.len() as u32;
        self.pos.extend(&o.pos);
        self.tri.extend(o.tri.iter().map(|t| t.map(|v| v + n)));
        self.patch.extend(&o.patch);
    }

    pub fn volume(&self) -> f64 {
        let Some(&from) = self.pos.first() else { return 0.0 };
        let six: f64 = self
            .tri
            .iter()
            .map(|t| {
                let [p, q, r] = t.map(|v| self.pos[v as usize] - from);
                p.dot(q.cross(r))
            })
            .sum();
        six / 6.0
    }

    fn side(&self, h: u32) -> (u32, u32) {
        let t = self.tri[h as usize / 3];
        (t[h as usize % 3], t[next(h) as usize % 3])
    }
    /// All sides, those between the same corners next to each other: smaller corner, larger corner, whether it runs backward, side number.
    fn sides(&self) -> Vec<(u32, u32, bool, u32)> {
        let mut all = crate::par::make(3 * self.tri.len(), |h| {
            let (a, b) = self.side(h as u32);
            (a.min(b), a.max(b), a > b, h as u32)
        });
        crate::par::sort(&mut all);
        all
    }

    /// Sides without a partner: (from, to, side number).
    pub fn open_sides(&self) -> Vec<(u32, u32, u32)> {
        let all = self.sides();
        let mut out = Vec::new();
        for g in all.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
            if let [a, b] = g && a.2 != b.2 {
                continue;
            }
            let back = g.iter().filter(|x| x.2).count();
            let forth = g.len() - back;
            let (many, extra) = if back > forth { (true, back - forth) } else { (false, forth - back) };
            out.extend(g.iter().filter(|x| x.2 == many).take(extra).map(|x| {
                let (a, b) = self.side(x.3);
                (a, b, x.3)
            }));
        }
        out
    }

    /// Makes neighbors look the same way, as far as sides with exactly two triangles tell. Returns how many were turned.
    pub fn agree(&mut self) -> usize {
        // The other side, where exactly two triangles meet.
        let mut other = vec![NONE; 3 * self.tri.len()];
        for g in self.sides().chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
            if let [x, y] = g {
                (other[x.3 as usize], other[y.3 as usize]) = (y.3, x.3);
            }
        }
        let n = self.tri.len();
        let mut state = vec![0u8; n];
        let mut turned = 0;
        let mut stack = Vec::new();
        for s in 0..n {
            if state[s] != 0 {
                continue;
            }
            state[s] = 1;
            stack.push(s as u32);
            let mut group = vec![s as u32];
            while let Some(t) = stack.pop() {
                for h in 3 * t..3 * t + 3 {
                    let a = self.tri[t as usize][h as usize % 3];
                    let g = other[h as usize];
                    if g == NONE {
                        continue;
                    }
                    let u = g as usize / 3;
                    if u == t as usize || state[u] != 0 {
                        continue;
                    }
                    let same = self.tri[u][g as usize % 3] == a;
                    state[u] = if same { 3 - state[t as usize] } else { state[t as usize] };
                    stack.push(u as u32);
                    group.push(u as u32);
                }
            }
            // The smaller part is turned.
            let two = group.iter().filter(|&&t| state[t as usize] == 2).count();
            let wrong = if two * 2 > group.len() { 1 } else { 2 };
            for t in group {
                if state[t as usize] == wrong {
                    self.tri[t as usize].swap(1, 2);
                    turned += 1;
                }
            }
        }
        turned
    }

    /// Draws open borders together that are closer than `tol`.
    fn zip(&mut self, tol: f64) -> usize {
        let open = self.open_sides();
        let mut ends: Vec<u32> = open.iter().flat_map(|s| [s.0, s.1]).collect();
        ends.sort_unstable();
        ends.dedup();
        let mut cells: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
        let cell = |p: Vec3| [p.x, p.y, p.z].map(|x| (x / tol).floor() as i64);
        for &v in &ends {
            cells.entry(cell(self.pos[v as usize])).or_default().push(v);
        }
        let mut pairs: Vec<(f64, u32, u32)> = Vec::new();
        for &v in &ends {
            let c = cell(self.pos[v as usize]);
            for i in 0..27 {
                let k = [c[0] + i % 3 - 1, c[1] + i / 3 % 3 - 1, c[2] + i / 9 - 1];
                for &w in cells.get(&k).map_or(&[][..], Vec::as_slice) {
                    let d = self.pos[v as usize].distance(self.pos[w as usize]);
                    if v < w && d < tol {
                        pairs.push((d, v, w));
                    }
                }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
        let mut g = Groups::new(self.pos.len());
        // Neighbors along one border stay apart, or small holes would eat their surroundings.
        let mut joined: HashSet<(u32, u32)> = HashSet::new();
        if ends.len() < 4000 {
            let mut end = vec![false; self.pos.len()];
            ends.iter().for_each(|&v| end[v as usize] = true);
            for t in &self.tri {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    if end[a as usize] && end[b as usize] {
                        joined.insert((a.min(b), a.max(b)));
                    }
                }
            }
        }
        let mut n = 0;
        for (_, v, w) in pairs {
            // v is the smaller number.
            if joined.contains(&(v, w)) {
                continue;
            }
            n += g.join(v, w) as usize;
        }
        let to: Vec<u32> = (0..self.pos.len() as u32).map(|v| g.find(v)).collect();
        self.renumber(&to);
        n
    }

    /// Corners of a border that lie in the middle of another border side: the side is split there.
    fn split_at_corners(&mut self, tol: f64) -> usize {
        let mut n = 0;
        for _ in 0..6 {
            let open = self.open_sides();
            if open.is_empty() {
                break;
            }
            let thin: Vec<[u32; 3]> = open.iter().map(|s| [s.0, s.1, s.1]).collect();
            let tree = Bvh::new(&self.pos, &thin);
            let mut ends: Vec<u32> = open.iter().map(|s| s.0).collect();
            ends.sort_unstable();
            ends.dedup();
            let mut cuts: Vec<(u32, f64, u32)> = Vec::new();
            for &v in &ends {
                let p = self.pos[v as usize];
                tree.near_box(&Box3::of([p]).grown(tol), |i| {
                    let (a, b, h) = open[i as usize];
                    if v != a && v != b && !self.tri[h as usize / 3].contains(&v) {
                        let (d, t) = point_segment(p, self.pos[a as usize], self.pos[b as usize]);
                        let l = self.pos[a as usize].distance(self.pos[b as usize]);
                        if d < tol && t * l > tol && (1.0 - t) * l > tol {
                            cuts.push((h, t, v));
                        }
                    }
                });
            }
            cuts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            // One side per triangle and round.
            cuts.dedup_by(|b, a| a.0 / 3 == b.0 / 3 && a.0 != b.0);
            if cuts.is_empty() {
                break;
            }
            let there: HashSet<(u32, u32)> = open.iter().map(|s| (s.0, s.1)).collect();
            let before = n;
            for c in cuts.chunk_by(|a, b| a.0 == b.0) {
                // Only if at least one of the pieces finds its partner.
                let (a, b) = (
                    self.tri[c[0].0 as usize / 3][c[0].0 as usize % 3],
                    self.tri[c[0].0 as usize / 3][next(c[0].0) as usize % 3],
                );
                let stops: Vec<u32> = std::iter::once(a).chain(c.iter().map(|x| x.2)).chain([b]).collect();
                if !stops.windows(2).any(|w| there.contains(&(w[1], w[0]))) {
                    continue;
                }
                let (t, i) = (c[0].0 as usize / 3, c[0].0 as usize % 3);
                let (b, x) = (self.tri[t][(i + 1) % 3], self.tri[t][(i + 2) % 3]);
                self.tri[t][(i + 1) % 3] = c[0].2;
                for (k, y) in c.iter().enumerate() {
                    let to = c.get(k + 1).map_or(b, |z| z.2);
                    if y.2 != to {
                        self.tri.push([y.2, to, x]);
                        self.patch.push(self.patch[t]);
                    }
                }
                n += c.len();
            }
            if n == before {
                break;
            }
        }
        n
    }

    /// Closes all borders with new triangles in patch `patch`. Returns the number of holes and the length of the longest.
    fn fill(&mut self, tol: f64, patch: u32, job: &Job) -> Result<(usize, f64)> {
        let open = self.open_sides();
        // The missing sides run the other way.
        let mut from: HashMap<u32, Vec<u32>> = HashMap::new();
        for s in &open {
            from.entry(s.1).or_default().push(s.0);
        }
        let mut starts: Vec<u32> = from.keys().copied().collect();
        starts.sort_unstable();
        let (mut n, mut longest) = (0, 0.0f64);
        for s in starts {
            while from.get(&s).is_some_and(|l| !l.is_empty()) {
                job.check()?;
                // Walk; whenever a corner comes back, a ring is complete.
                let mut path = vec![s];
                let mut place: HashMap<u32, usize> = HashMap::from([(s, 0)]);
                while let Some(&v) = path.last() {
                    let Some(w) = from.get_mut(&v).and_then(Vec::pop) else { break };
                    if let Some(&i) = place.get(&w) {
                        let ring: Vec<u32> = path.drain(i + 1..).collect();
                        ring.iter().for_each(|v| {
                            place.remove(v);
                        });
                        let ring: Vec<u32> = std::iter::once(w).chain(ring).collect();
                        let l = (0..ring.len())
                            .map(|k| self.pos[ring[k] as usize].distance(self.pos[ring[(k + 1) % ring.len()] as usize]))
                            .sum();
                        longest = longest.max(l);
                        n += 1;
                        for t in lid(&self.pos, &ring, tol) {
                            self.tri.push(t);
                            self.patch.push(patch);
                        }
                    } else {
                        place.insert(w, path.len());
                        path.push(w);
                    }
                }
            }
        }
        Ok((n, longest))
    }
}

/// Triangles for a ring of corners: flat rings by triangulating their plane, others with the smallest area.
pub(super) fn lid(pos: &[Vec3], ring: &[u32], tol: f64) -> Vec<[u32; 3]> {
    let n = ring.len();
    if n < 3 {
        return Vec::new();
    }
    if n == 3 {
        return vec![[ring[0], ring[1], ring[2]]];
    }
    let p: Vec<Vec3> = ring.iter().map(|&v| pos[v as usize]).collect();
    let normal = (1..n - 1).fold(Vec3::ZERO, |s, i| s + (p[i] - p[0]).cross(p[i + 1] - p[0])).unit();
    let size = Box3::of(p.iter().copied()).size().length();
    if normal != Vec3::ZERO && (n > 100 || p.iter().all(|&q| (q - p[0]).dot(normal).abs() < (1e-3 * size).max(4.0 * tol))) {
        let view = flat_view(normal);
        let flat: Vec<Vec2> = p.iter().map(|&q| view(q)).collect();
        let lines: Vec<(u32, u32)> = (0..n as u32).map(|i| (i, (i + 1) % n as u32)).collect();
        let (mut c, mut flaws) = (Cdt::new(), Vec::new());
        if c.run(&flat, &lines, 1e-3 * tol, &mut flaws) {
            let t = c.triangles();
            if t.len() == n - 2 && t.iter().all(|t| t.wind == 1) {
                return t.iter().map(|t| t.corners.map(|i| ring[i as usize])).collect();
            }
        }
    }
    if n > 100 {
        // Too long for the exact answer: cut at the narrowest place.
        let mut best = (f64::INFINITY, 0, n / 2);
        let step = (n / 400).max(1);
        for i in (0..n).step_by(step) {
            for j in (i + n / 5..(i + n - n / 5).min(n)).step_by(step) {
                let d = p[i].distance(p[j]);
                if d < best.0 {
                    best = (d, i, j);
                }
            }
        }
        let (i, j) = (best.1, best.2);
        let a: Vec<u32> = ring[i..=j].to_vec();
        let b: Vec<u32> = ring[j..].iter().chain(&ring[..=i]).copied().collect();
        if a.len() < n && b.len() < n {
            return [lid(pos, &a, tol), lid(pos, &b, tol)].concat();
        }
    }
    // Smallest area by dynamic programming (G. Barequet, M. Sharir, "Filling gaps in the boundary of a polyhedron", 1995).
    let mut cost = vec![0.0; n * n];
    let mut via = vec![0usize; n * n];
    for w in 2..n {
        for i in 0..n - w {
            let k = i + w;
            let (mut best, mut at) = (f64::INFINITY, i + 1);
            for j in i + 1..k {
                let c = cost[i * n + j] + cost[j * n + k] + (p[j] - p[i]).cross(p[k] - p[i]).length();
                if c < best {
                    (best, at) = (c, j);
                }
            }
            (cost[i * n + k], via[i * n + k]) = (best, at);
        }
    }
    let mut out = Vec::with_capacity(n - 2);
    let mut stack = vec![(0, n - 1)];
    while let Some((i, k)) = stack.pop() {
        if k - i >= 2 {
            let j = via[i * n + k];
            out.push([ring[i], ring[j], ring[k]]);
            stack.extend([(i, j), (j, k)]);
        }
    }
    out
}

/// Shells that are inside out are turned, together with everything inside of them. Cavities stay.
fn orient(s: &mut Soup) -> usize {
    let mut g = Groups::new(s.pos.len());
    for t in &s.tri {
        g.join(t[0], t[1]);
        g.join(t[0], t[2]);
    }
    let mut number: HashMap<u32, usize> = HashMap::new();
    let mut shells: Vec<(f64, u32)> = Vec::new();
    let mid = Box3::of(s.pos.iter().copied()).center();
    let of: Vec<usize> = s
        .tri
        .iter()
        .map(|t| {
            let k = *number.entry(g.find(t[0])).or_insert_with(|| {
                shells.push((0.0, t[0]));
                shells.len() - 1
            });
            let [p, q, r] = t.map(|v| s.pos[v as usize] - mid);
            shells[k].0 += p.dot(q.cross(r));
            k
        })
        .collect();
    if shells.iter().all(|x| x.0 >= 0.0) {
        return 0;
    }
    // The outermost shell around each shell decides.
    let mut turn: Vec<bool> = shells.iter().map(|x| x.0 < 0.0).collect();
    if shells.len() > 1 {
        let tree = Bvh::new(&s.pos, &s.tri);
        let far = Box3::of(s.pos.iter().copied()).size().largest() + 1.0;
        for (k, sh) in shells.iter().enumerate() {
            let p = s.pos[sh.1 as usize];
            let q = p + Vec3 { x: far, y: far * 0.0123, z: far * 0.0217 };
            let mut w: HashMap<usize, i32> = HashMap::new();
            tree.near_box(&Box3::of([p, q]), |t| {
                if of[t as usize] != k {
                    *w.entry(of[t as usize]).or_default() += through(p, q, &s.tri[t as usize].map(|v| s.pos[v as usize]), 1);
                }
            });
            let outer =
                w.iter().filter(|x| *x.1 != 0).map(|x| *x.0).max_by(|&a, &b| shells[a].0.abs().total_cmp(&shells[b].0.abs()));
            if let Some(o) = outer
                && shells[o].0.abs() > sh.0.abs()
            {
                turn[k] = shells[o].0 < 0.0;
            }
        }
    }
    for (t, k) in s.tri.iter_mut().zip(&of) {
        if turn[*k] {
            t.swap(1, 2);
        }
    }
    turn.iter().filter(|x| **x).count()
}

/// The whole way; if the surface had to be cut at its own crossings, also what it was before that. `patches[last]` is used for triangles that close holes.
pub(super) fn repair(
    mut s: Soup,
    patches: &[Patch],
    grain: f64,
    allowed: bool,
    report: &mut Report,
    job: &Job,
) -> Result<(Raw, Option<Soup>)> {
    let no = |why: &str| Error::new(ErrorKind::NotPossible, why);
    s.weld(report);
    crate::watch::lap("repair: weld");
    if s.tri.is_empty() {
        return Err(no("no triangles are left"));
    }
    job.check()?;
    let mut open = s.open_sides().len();
    job.check()?;
    // Turning is only right if it brings more sides together.
    let agree = |s: &mut Soup, open: &mut usize, report: &mut Report| {
        *open = s.open_sides().len();
        if *open == 0 {
            return;
        }
        let before = s.tri.clone();
        let turned = s.agree();
        let now = s.open_sides().len();
        if now < *open {
            *open = now;
            report.add(Repair::Flipped, turned);
        } else {
            s.tri = before;
        }
    };
    agree(&mut s, &mut open, report);
    crate::watch::lap("repair: open sides");
    job.check()?;
    report.open_before = open;
    if open > 0 && !allowed {
        return Err(no("the surface is open, and repairs are not allowed"));
    }
    let size = Box3::of(s.pos.iter().copied()).size().length();
    // First corner to corner, then corners to sides: a corner that has not found its partner yet must not cut a side.
    for (cut, by) in [(false, 2.0), (false, 16.0), (true, 2.0), (true, 16.0), (false, 128.0), (true, 128.0)] {
        if open == 0 {
            break;
        }
        job.check()?;
        // Never wider than a thousandth of the part.
        let tol = (grain * by).min(1e-3 * size);
        if cut {
            report.add(Repair::SidesSplit, s.split_at_corners(tol));
        }
        job.check()?;
        report.add(Repair::GapsClosed, s.zip(tol));
        job.check()?;
        s.tidy(true, report);
        job.check()?;
        agree(&mut s, &mut open, report);
    }
    for _ in 0..3 {
        if s.open_sides().is_empty() {
            break;
        }
        let (n, longest) = s.fill(grain, patches.len() as u32 - 1, job)?;
        report.add(Repair::HolesFilled, n);
        report.largest_hole = report.largest_hole.max(longest);
        s.tidy(false, report);
        agree(&mut s, &mut open, report);
    }
    if s.tri.is_empty() || !s.open_sides().is_empty() {
        return Err(no("the surface cannot be closed"));
    }
    crate::watch::lap("repair: closing");
    report.add(Repair::ShellsTurned, orient(&mut s));
    crate::watch::lap("repair: orient");
    job.check()?;
    let m = Mender { patches, grain, size, job };
    // It closes, but runs through itself: known already, and not asked again below.
    let mut crossed = false;
    match m.whole(&s) {
        // Most models are fine now.
        Ok(b) if b.misplaced_shells().1 == 0 => {
            if arrange::is_simple(&b, job)? {
                crate::watch::lap("repair: simple, yes");
                return Ok((b.raw(), None));
            }
            crossed = true;
        }
        Err(e) if stop(&e) => return Err(e),
        // Shells in each other, crossings, triangles without height.
        _ => {}
    }
    crate::watch::lap("repair: simple, no");
    if !allowed {
        return Err(no("the surface runs through itself, and repairs are not allowed"));
    }
    let raw = m.solid(&s, crossed, report)?;
    crate::watch::lap("repair: crossings");
    Ok((raw, Some(s)))
}
