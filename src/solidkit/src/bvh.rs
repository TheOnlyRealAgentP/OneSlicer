//! A tree of boxes over the triangles, for "what is near" and "what does this ray hit".
//!
//! The triangles are put in the order of a space-filling curve; every four of them share a box, every four boxes share a
//! bigger one, and so on. No pointers, quick to build on many cores, 8 bytes per triangle for the order and the boxes.

use crate::error::{Error, ErrorKind, Result};
use crate::geom::{Box3, Vec3, closest_on_triangle};
use crate::job::Job;
use crate::par;
use rayon::prelude::*;

const WIDE: usize = 4;

/// Low corner, then high corner, rounded outward.
#[derive(Clone, Copy, Debug)]
struct Small([f32; 6]);

impl Default for Small {
    fn default() -> Self {
        Small([f32::INFINITY, f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY])
    }
}

#[inline]
fn low(v: f64) -> f32 {
    let f = v as f32;
    if f as f64 > v { f.next_down() } else { f }
}
#[inline]
fn high(v: f64) -> f32 {
    let f = v as f32;
    if (f as f64) < v { f.next_up() } else { f }
}

impl Small {
    #[inline]
    fn of(b: &Box3) -> Small {
        Small([low(b.min.x), low(b.min.y), low(b.min.z), high(b.max.x), high(b.max.y), high(b.max.z)])
    }
    #[inline]
    fn union(self, o: Small) -> Small {
        let (a, b) = (self.0, o.0);
        Small([a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2]), a[3].max(b[3]), a[4].max(b[4]), a[5].max(b[5])])
    }
    #[inline]
    fn touches(&self, o: &Small) -> bool {
        let (a, b) = (&self.0, &o.0);
        a[0] <= b[3] && b[0] <= a[3] && a[1] <= b[4] && b[1] <= a[4] && a[2] <= b[5] && b[2] <= a[5]
    }
    #[inline]
    fn half_area(&self) -> f32 {
        let a = &self.0;
        let (x, y, z) = (a[3] - a[0], a[4] - a[1], a[5] - a[2]);
        x * y + y * z + z * x
    }
    /// Squared distance of a point from the box.
    #[inline]
    fn far(&self, p: Vec3) -> f64 {
        let a = &self.0;
        let d = |v: f64, lo: f32, hi: f32| (lo as f64 - v).max(v - hi as f64).max(0.0);
        let (x, y, z) = (d(p.x, a[0], a[3]), d(p.y, a[1], a[4]), d(p.z, a[2], a[5]));
        x * x + y * y + z * z
    }
}

/// Many boxes, each of their six numbers in a list of its own: so the processor compares several at a time, and going through all of a part takes less than
/// making a tree of it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Boxes([Vec<f32>; 6]);

impl Boxes {
    pub fn new(n: usize, f: impl Fn(usize) -> Box3 + Sync + Send) -> Boxes {
        let all: Vec<Small> = par::make(n, |i| Small::of(&f(i)));
        Boxes(std::array::from_fn(|k| all.iter().map(|b| b.0[k]).collect()))
    }
    /// Calls `f` for all boxes, in order, for which each of these holds: number `k` is at most `v` (or at least, for the upper corner).
    #[inline]
    fn each<const N: usize>(&self, tests: [(usize, f32); N], f: &mut impl FnMut(u32)) {
        const GROUP: usize = 32;
        let n = self.0[0].len();
        let lists = tests.map(|t| &self.0[t.0][..n]);
        let good = |i: usize| (0..N).all(|k| if tests[k].0 < 3 { lists[k][i] <= tests[k].1 } else { lists[k][i] >= tests[k].1 });
        let mut first = 0;
        while first + GROUP <= n {
            let mut all = [true; GROUP];
            for k in 0..N {
                let l: &[f32; GROUP] = lists[k][first..first + GROUP].try_into().unwrap_or(&[0.0; GROUP]);
                let v = tests[k].1;
                if tests[k].0 < 3 { for i in 0..GROUP { all[i] &= l[i] <= v } } else { for i in 0..GROUP { all[i] &= l[i] >= v } }
            }
            if all.iter().fold(false, |a, b| a | b) {
                (0..GROUP).filter(|i| all[*i]).for_each(|i| f((first + i) as u32));
            }
            first += GROUP;
        }
        (first..n).filter(|i| good(*i)).for_each(|i| f(i as u32));
    }
    /// Those that touch this box.
    pub fn touching(&self, b: &Box3) -> Vec<u32> {
        let b = Small::of(b).0;
        let mut out = Vec::new();
        self.each([(0, b[3]), (3, b[0]), (1, b[4]), (4, b[1]), (2, b[5]), (5, b[2])], &mut |i| out.push(i));
        out
    }
    /// Those that a line along an axis can go through: `u` and `v` are the other two axes, `p` a point of it.
    pub fn on_line(&self, [u, v]: [usize; 2], p: Vec3, mut f: impl FnMut(u32)) {
        let p = Small::of(&Box3::of([p])).0;
        self.each([(u, p[u + 3]), (u + 3, p[u]), (v, p[v + 3]), (v + 3, p[v])], &mut f);
    }
}

#[derive(Clone, Debug, Default)]
pub struct Bvh {
    /// Triangle numbers in the order of the leaves.
    order: Vec<u32>,
    /// Boxes level by level, the leaves (four triangles each) first, the root last.
    boxes: Vec<Small>,
    /// Where each level starts in `boxes`; one more entry for the end.
    levels: Vec<u32>,
}

#[derive(Clone, Copy, Debug)]
struct Node {
    level: u32,
    at: u32,
}

/// Place on Hilbert's curve through a cube of 1024 cells in each direction. The curve never jumps, so neighbors in the order
/// are neighbors in space (J. Skilling, "Programming the Hilbert curve", AIP Conference Proceedings 707, 2004).
#[inline]
fn curve_place(p: [u32; 3]) -> u32 {
    let mut x = p;
    let mut q = 512;
    while q > 1 {
        let low = q - 1;
        for i in 0..3 {
            if x[i] & q != 0 {
                x[0] ^= low;
            } else {
                let t = (x[0] ^ x[i]) & low;
                x[0] ^= t;
                x[i] ^= t;
            }
        }
        q >>= 1;
    }
    x[1] ^= x[0];
    x[2] ^= x[1];
    let mut t = 0;
    let mut q = 512;
    while q > 1 {
        if x[2] & q != 0 {
            t ^= q - 1;
        }
        q >>= 1;
    }
    let x = x.map(|v| v ^ t);
    spread(x[0]) << 2 | spread(x[1]) << 1 | spread(x[2])
}

/// Spreads 10 bits so that two empty bits follow each.
#[inline]
fn spread(mut x: u32) -> u32 {
    x &= 0x3ff;
    x = (x | x << 16) & 0x0300_00ff;
    x = (x | x << 8) & 0x0300_f00f;
    x = (x | x << 4) & 0x030c_30c3;
    (x | x << 2) & 0x0924_9249
}

impl Bvh {
    pub fn new(pos: &[Vec3], tri: &[[u32; 3]]) -> Bvh {
        Bvh::of(pos, tri, None, crate::body::bounds_of(pos))
    }
    /// Only these triangles, by their own numbers. Looking through all of a part once is far quicker than putting them in order, and what changes it is
    /// mostly small. What is asked of it must not reach out of the region these were chosen for.
    pub fn some(pos: &[Vec3], tri: &[[u32; 3]], near: Vec<u32>) -> Bvh {
        let around = near.iter().fold(Box3::EMPTY, |b, &t| tri[t as usize].iter().fold(b, |b, &v| b.with(pos[v as usize])));
        Bvh::of(pos, tri, Some(near), around)
    }
    fn of(pos: &[Vec3], tri: &[[u32; 3]], list: Option<Vec<u32>>, around: Box3) -> Bvh {
        let n = list.as_ref().map_or(tri.len(), Vec::len);
        if n == 0 {
            return Bvh::default();
        }
        let size = around.size().largest().max(1e-300);
        // Middle of the box of each triangle: better than the center of mass for long thin triangles.
        let cells = 1023.99 / size;
        let mut keys: Vec<u64> = par::make(n, |i| {
            let t = list.as_ref().map_or(i, |l| l[i] as usize);
            let [a, b, c] = tri[t].map(|v| pos[v as usize]);
            let m = ((a.min(b).min(c) + a.max(b).max(c)) * 0.5 - around.min) * cells;
            (curve_place([m.x as u32, m.y as u32, m.z as u32]) as u64) << 32 | t as u64
        });
        par::sort(&mut keys);
        let order: Vec<u32> = par::make(n, |i| keys[i] as u32);
        drop(keys);

        let mut levels = vec![0u32];
        let mut count = n.div_ceil(WIDE);
        let mut total = 0;
        loop {
            total += count;
            levels.push(total as u32);
            if count == 1 {
                break;
            }
            count = count.div_ceil(WIDE);
        }
        let mut boxes = vec![Small::default(); total];
        let leaf = |i: usize| {
            let mut b = Box3::EMPTY;
            for &t in &order[i * WIDE..((i + 1) * WIDE).min(n)] {
                for v in tri[t as usize] {
                    b = b.with(pos[v as usize]);
                }
            }
            Small::of(&b)
        };
        for l in 0..levels.len() - 1 {
            let (done, rest) = boxes.split_at_mut(levels[l] as usize);
            let here = &mut rest[..(levels[l + 1] - levels[l]) as usize];
            let below = if l == 0 { &[][..] } else { &done[levels[l - 1] as usize..] };
            let fill = |i: usize, b: &mut Small| {
                *b = if l == 0 {
                    leaf(i)
                } else {
                    below[i * WIDE..((i + 1) * WIDE).min(below.len())].iter().fold(Small::default(), |a, &b| a.union(b))
                };
            };
            if here.len() < 1024 {
                here.iter_mut().enumerate().for_each(|(i, b)| fill(i, b));
            } else {
                here.par_iter_mut().with_min_len(256).enumerate().for_each(|(i, b)| fill(i, b));
            }
        }
        Bvh { order, boxes, levels }
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
    fn root(&self) -> Node {
        Node { level: self.levels.len() as u32 - 2, at: 0 }
    }
    #[inline]
    fn get(&self, n: Node) -> &Small {
        &self.boxes[(self.levels[n.level as usize] + n.at) as usize]
    }
    #[inline]
    fn below(&self, n: Node) -> impl Iterator<Item = Node> + use<> {
        let l = n.level as usize - 1;
        let count = self.levels[l + 1] - self.levels[l];
        let first = n.at * WIDE as u32;
        (first..(first + WIDE as u32).min(count)).map(move |at| Node { level: l as u32, at })
    }
    #[inline]
    fn leaf(&self, n: Node) -> &[u32] {
        let i = n.at as usize * WIDE;
        &self.order[i..(i + WIDE).min(self.order.len())]
    }

    /// Calls `f` with every triangle whose group box passes `test` (low x y z, high x y z).
    #[inline]
    pub fn visit(&self, test: impl Fn(&[f32; 6]) -> bool, mut f: impl FnMut(u32)) {
        if self.is_empty() {
            return;
        }
        let mut stack = [Node { level: 0, at: 0 }; 64];
        stack[0] = self.root();
        let mut n = 1;
        while n > 0 {
            n -= 1;
            let node = stack[n];
            if !test(&self.get(node).0) {
                continue;
            }
            if node.level == 0 {
                self.leaf(node).iter().for_each(|&t| f(t));
            } else {
                for c in self.below(node) {
                    stack[n] = c;
                    n += 1;
                }
            }
        }
    }

    /// Triangles whose group box touches `b`.
    pub fn near_box(&self, b: &Box3, f: impl FnMut(u32)) {
        let q = Small::of(b);
        self.visit(|x| Small(*x).touches(&q), f);
    }

    /// The point on the surface closest to `p`, if it is closer than `within`: distance, triangle, point. Of several equal
    /// ones the lowest triangle wins.
    pub fn closest(&self, pos: &[Vec3], tri: &[[u32; 3]], p: Vec3, within: f64) -> Option<(f64, u32, Vec3)> {
        self.closest_if(pos, tri, p, within, |_| true)
    }

    pub fn closest_if(
        &self,
        pos: &[Vec3],
        tri: &[[u32; 3]],
        p: Vec3,
        within: f64,
        wanted: impl Fn(u32) -> bool,
    ) -> Option<(f64, u32, Vec3)> {
        if self.is_empty() {
            return None;
        }
        let mut best = (within * within, u32::MAX, p);
        let mut stack: Vec<(f64, Node)> = Vec::with_capacity(48);
        let root = self.root();
        stack.push((self.get(root).far(p), root));
        while let Some((d, node)) = stack.pop() {
            if d > best.0 {
                continue;
            }
            if node.level == 0 {
                for &t in self.leaf(node) {
                    if !wanted(t) {
                        continue;
                    }
                    let [a, b, c] = tri[t as usize].map(|v| pos[v as usize]);
                    let q = closest_on_triangle(p, a, b, c);
                    let d = (q - p).length2();
                    if d < best.0 || (d == best.0 && t < best.1) {
                        best = (d, t, q);
                    }
                }
            } else {
                let first = stack.len();
                stack.extend(self.below(node).map(|c| (self.get(c).far(p), c)).filter(|c| c.0 <= best.0));
                // The nearest box is looked at first.
                stack[first..].sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
            }
        }
        (best.1 != u32::MAX).then(|| (best.0.sqrt(), best.1, best.2))
    }

    /// Only the distance, for many questions close to each other. `hint` is a triangle that was close last time, and becomes the
    /// one that is now. With a `slack` above zero the answer can be too small by as much, never too large, and comes quicker.
    pub fn distance_near(
        &self,
        pos: &[Vec3],
        tri: &[[u32; 3]],
        p: Vec3,
        slack: f64,
        hint: &mut u32,
        wanted: impl Fn(u32) -> bool,
    ) -> f64 {
        let far = |t: u32| {
            let [a, b, c] = tri[t as usize].map(|v| pos[v as usize]);
            (closest_on_triangle(p, a, b, c) - p).length2()
        };
        let mut best = f64::INFINITY;
        if let Some(t) = tri.get(*hint as usize).map(|_| *hint)
            && wanted(t)
        {
            best = far(t);
        }
        if self.is_empty() {
            return best.sqrt();
        }
        let below = |best: f64| if slack > 0.0 { (best.sqrt() - slack).max(0.0).powi(2) } else { best };
        let mut limit = below(best);
        let mut stack: Vec<(f64, Node)> = Vec::with_capacity(48);
        let root = self.root();
        stack.push((self.get(root).far(p), root));
        // Of several equal ones the lowest triangle wins, whatever the hint was.
        while let Some((d, node)) = stack.pop() {
            if d > limit {
                continue;
            }
            if node.level == 0 {
                for &t in self.leaf(node) {
                    if wanted(t) {
                        let d = far(t);
                        if d < best || (d == best && t < *hint) {
                            (best, *hint, limit) = (d, t, below(d));
                        }
                    }
                }
            } else {
                let first = stack.len();
                stack.extend(self.below(node).map(|c| (self.get(c).far(p), c)).filter(|c| c.0 <= limit));
                stack[first..].sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
            }
        }
        (best.sqrt() - slack).max(0.0)
    }

    /// The space that two leaves have in common, both grown by `margin`.
    #[inline]
    pub fn shared(&self, a: u32, other: &Bvh, b: u32, margin: f64) -> Box3 {
        let (x, y) = (self.boxes[a as usize].0.map(f64::from), other.boxes[b as usize].0.map(f64::from));
        let v = |f: fn(f64, f64) -> f64, k: usize| Vec3 { x: f(x[k], y[k]), y: f(x[k + 1], y[k + 1]), z: f(x[k + 2], y[k + 2]) };
        Box3 { min: v(f64::max, 0), max: v(f64::min, 3) }.grown(margin)
    }
    /// The triangles of a leaf.
    #[inline]
    pub fn triangles(&self, leaf: u32) -> &[u32] {
        self.leaf(Node { level: 0, at: leaf })
    }

    /// Calls `f(t, u, closest so far)` for pairs of triangles, near ones first, and leaves out all that are farther apart than
    /// what `f` returned last.
    pub fn closest_pairs(&self, other: &Bvh, f: &mut impl FnMut(u32, u32, f64) -> f64) {
        if self.is_empty() || other.is_empty() {
            return;
        }
        let gap = |a: Node, b: Node| {
            let (x, y) = (&self.get(a).0, &other.get(b).0);
            let d = |i: usize| (x[i] as f64 - y[i + 3] as f64).max(y[i] as f64 - x[i + 3] as f64).max(0.0);
            (d(0) * d(0) + d(1) * d(1) + d(2) * d(2)).sqrt()
        };
        let mut best = f64::INFINITY;
        let mut stack = vec![(gap(self.root(), other.root()), self.root(), other.root())];
        while let Some((d, a, b)) = stack.pop() {
            if d >= best {
                continue;
            }
            if a.level + b.level == 0 {
                for &t in self.leaf(a) {
                    for &u in other.leaf(b) {
                        best = f(t, u, best);
                    }
                }
                continue;
            }
            let first = stack.len();
            if b.level == 0 || (a.level > 0 && self.get(a).half_area() >= other.get(b).half_area()) {
                stack.extend(self.below(a).map(|c| (gap(c, b), c, b)));
            } else {
                stack.extend(other.below(b).map(|c| (gap(a, c), a, c)));
            }
            stack[first..].sort_by(|x, y| y.0.total_cmp(&x.0));
        }
    }

    /// The first and last leaf below a node.
    #[inline]
    fn leaves(&self, n: Node) -> (u64, u64) {
        let wide = (WIDE as u64).pow(n.level);
        (u64::from(n.at) * wide, (u64::from(n.at) + 1) * wide - 1)
    }

    /// The same for a tree with itself: each pair once, the smaller leaf first.
    pub fn own_pairs<T: Send + Sync + Copy + Default>(&self, margin: f64, most: usize, job: &Job, f: impl Fn(u32, u32, &mut Vec<T>) + Sync) -> Result<Vec<T>> {
        self.pairs_of(self, true, margin, most, job, |a, b, out| if a <= b { f(a, b, out) })
    }
    /// Runs `f(a, b, out)` for all pairs of leaves (a of `self`, b of `other`) whose boxes, grown by `margin`, touch.
    /// The result is in the same order for any number of threads. `most` limits the length of the result.
    pub fn pairs<T: Send + Sync + Copy + Default>(
        &self,
        other: &Bvh,
        margin: f64,
        most: usize,
        job: &Job,
        f: impl Fn(u32, u32, &mut Vec<T>) + Sync,
    ) -> Result<Vec<T>> {
        self.pairs_of(other, false, margin, most, job, f)
    }
    /// `once`: pairs whose first leaf surely comes after the second one are left out.
    fn pairs_of<T: Send + Sync + Copy + Default>(
        &self,
        other: &Bvh,
        once: bool,
        margin: f64,
        most: usize,
        job: &Job,
        f: impl Fn(u32, u32, &mut Vec<T>) + Sync,
    ) -> Result<Vec<T>> {
        if self.is_empty() || other.is_empty() {
            return Ok(Vec::new());
        }
        let grow = high(margin);
        let touch = |a: Node, b: Node| {
            if once && self.leaves(a).0 > self.leaves(b).1 {
                return false;
            }
            let mut x = *self.get(a);
            for k in 0..3 {
                x.0[k] = (x.0[k] - grow).next_down();
                x.0[k + 3] = (x.0[k + 3] + grow).next_up();
            }
            x.touches(other.get(b))
        };
        // Opens the bigger box of the two, into `out`.
        let open = |a: Node, b: Node, out: &mut Vec<(Node, Node)>| {
            let first = b.level == 0 || (a.level > 0 && self.get(a).half_area() >= other.get(b).half_area());
            if first {
                out.extend(self.below(a).map(|c| (c, b)).filter(|p| touch(p.0, p.1)));
            } else {
                out.extend(other.below(b).map(|c| (a, c)).filter(|p| touch(p.0, p.1)));
            }
        };
        let mut front = vec![(self.root(), other.root())];
        front.retain(|p| touch(p.0, p.1));
        // Enough separate pieces of work for all cores, in a fixed order.
        while front.len() < 512 && front.iter().any(|p| p.0.level + p.1.level > 0) {
            let mut next = Vec::with_capacity(front.len() * 4);
            for &(a, b) in &front {
                if a.level + b.level == 0 { next.push((a, b)) } else { open(a, b, &mut next) }
            }
            front = next;
        }
        let used = std::sync::atomic::AtomicUsize::new(0);
        let work = |&(a, b): &(Node, Node)| -> Result<Vec<T>> {
            let mut out = Vec::new();
            let mut stack = vec![(a, b)];
            let mut steps = 0u32;
            let mut told = 0;
            let mut tell = |now: usize| {
                let more = now - std::mem::replace(&mut told, now);
                if used.fetch_add(more, std::sync::atomic::Ordering::Relaxed) + more > most {
                    return Err(Error::new(ErrorKind::TooLarge, "the surfaces touch in too many places"));
                }
                Ok(())
            };
            while let Some((a, b)) = stack.pop() {
                steps += 1;
                if steps % 8192 == 0 {
                    job.check()?;
                    tell(out.len())?;
                }
                if a.level + b.level == 0 {
                    f(a.at, b.at, &mut out);
                } else {
                    open(a, b, &mut stack);
                }
            }
            tell(out.len())?;
            Ok(out)
        };
        // Two small trees are done before other threads are awake.
        let small = self.order.len().min(other.order.len()) < 1024;
        let parts: Vec<Vec<T>> = if small {
            front.iter().map(work).collect::<Result<_>>()?
        } else {
            front.par_iter().map(work).collect::<Result<_>>()?
        };
        job.check()?;
        Ok(par::concat(&parts))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::vec3;
    use crate::rng::Rng;

    pub(crate) fn soup(n: usize, size: f64, r: &mut Rng) -> (Vec<Vec3>, Vec<[u32; 3]>) {
        let mut pos = Vec::new();
        for _ in 0..n {
            let c = vec3(r.range(0.0, 100.0), r.range(0.0, 50.0), r.range(0.0, 10.0));
            for _ in 0..3 {
                pos.push(c + vec3(r.range(-size, size), r.range(-size, size), r.range(-size, size)));
            }
        }
        (pos, (0..n as u32).map(|t| [3 * t, 3 * t + 1, 3 * t + 2]).collect())
    }

    #[test]
    fn finds_what_a_full_search_finds() {
        let mut r = Rng::new(7);
        for n in [1, 3, 4, 5, 17, 300, 5000] {
            let (p, t) = soup(n, 2.0, &mut r);
            let (q, u) = soup(n / 2 + 1, 4.0, &mut r);
            let (a, b) = (Bvh::new(&p, &t), Bvh::new(&q, &u));
            let bx = |pos: &[Vec3], t: [u32; 3]| Box3::of(t.map(|v| pos[v as usize]));
            let test = |i: u32, j: u32| bx(&p, t[i as usize]).grown(0.5).touches(&bx(&q, u[j as usize]));
            let mut got = a
                .pairs(&b, 0.5, usize::MAX, &Job::new(), |x, y, out| {
                    for &i in a.triangles(x) {
                        out.extend(b.triangles(y).iter().filter(|&&j| test(i, j)).map(|&j| (i, j)));
                    }
                })
                .unwrap();
            got.sort_unstable();
            let mut want = Vec::new();
            for i in 0..t.len() as u32 {
                want.extend((0..u.len() as u32).filter(|&j| test(i, j)).map(|j| (i, j)));
            }
            assert_eq!(got, want, "{n}");
            for _ in 0..50 {
                let x = vec3(r.range(-20.0, 120.0), r.range(-20.0, 70.0), r.range(-20.0, 30.0));
                let far = |t: &[u32; 3]| closest_on_triangle(x, p[t[0] as usize], p[t[1] as usize], p[t[2] as usize]).distance(x);
                let best = t.iter().map(far).fold(f64::INFINITY, f64::min);
                assert_eq!(a.closest(&p, &t, x, f64::INFINITY).unwrap().0, best);
                assert!(a.closest(&p, &t, x, best * 0.999).is_none());
            }
        }
    }

    #[test]
    fn the_curve_visits_every_cell_without_jumps() {
        // All cells of a corner block, sorted by their place: each step goes to a direct neighbor.
        let n = 16;
        let mut all: Vec<(u32, [u32; 3])> =
            (0..n * n * n).map(|i| [i % n, i / n % n, i / n / n]).map(|p| (curve_place(p), p)).collect();
        all.sort_unstable();
        for w in all.windows(2) {
            assert_eq!(w[1].0, w[0].0 + 1);
            assert_eq!((0..3).map(|i| w[0].1[i].abs_diff(w[1].1[i])).sum::<u32>(), 1, "{w:?}");
        }
    }

    #[test]
    fn stops_when_canceled_or_too_large() {
        let mut r = Rng::new(8);
        let (p, t) = soup(3000, 60.0, &mut r);
        let a = Bvh::new(&p, &t);
        let j = Job::new();
        let run = |most| a.pairs(&a, 0.0, most, &j, |i, k, o| o.push((i, k))).map(|v| v.len()).map_err(|e| e.kind);
        let own = |most| a.own_pairs(0.0, most, &j, |i, k, o| o.push((i, k)));
        let (mut once, mut all) = (own(usize::MAX).unwrap(), a.pairs(&a, 0.0, usize::MAX, &j, |i, k, o| if i <= k { o.push((i, k)) }).unwrap());
        once.sort_unstable();
        all.sort_unstable();
        assert!(once == all && once.len() > 1000, "each pair once: {} {}", once.len(), all.len());
        assert_eq!(run(1000), Err(ErrorKind::TooLarge));
        assert!(run(usize::MAX).is_ok_and(|n| n > 1000));
        j.cancel();
        assert_eq!(run(usize::MAX), Err(ErrorKind::Canceled));
    }
}
