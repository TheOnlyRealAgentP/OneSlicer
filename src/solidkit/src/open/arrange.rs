//! Surfaces that run through themselves become the outer skin of what they enclose.
//!
//! The input is a closed list of triangles: along every side as many run one way as the other. Shells may overlap, cross
//! themselves, lie on each other, or hang together in sides with four and more triangles. A place belongs to the solid if
//! the surface winds around it at least once in the positive sense.
//!
//! 1. For every pair of triangles that meet, the line in which they meet is noted in both.
//! 2. Each triangle is cut along its lines (`Cdt`). Lines are shared: when one triangle finds that a line has to be split,
//!    it is split for all of them. Points closer than the tolerance are one. This repeats until every triangle is content.
//! 3. For one place on every piece a ray counts the windings on both sides. Pieces with solid on exactly one side are kept.
//! 4. Where more than two kept pieces meet in a line, those that enclose the same solid belong together.
//!
//! **Why it always closes.** Drawing points together bends triangles that are hardly wider than the tolerance: their sides can
//! change places or lie on each other. So the pieces of a triangle are not "what lies inside", but what its outline winds
//! around, and how often, which can be -1 or 2 in such a place. Neighbors share the pieces of their common side, so all pieces
//! together, counted that way, are as closed as the file was. In step 3 a ray can be wrong where pieces are that thin; then
//! open lines appear. First the thinnest pieces around change their mind (`balance`). If that is not enough, the pieces there
//! go back to what the file had (`go_back`), which is closed. The surface could still run through itself there; the caller looks.
//!
//! The steps are those of Q. Zhou, E. Grinspun, D. Zorin, A. Jacobson, "Mesh Arrangements for Solid Geometry", ACM TOG 35,
//! 2016; drawing points together instead of exact coordinates, shared lines and the way of counting are our own.

use crate::body::{Body, Patch, Raw, next, prev};
use crate::bvh::Bvh;
use crate::cdt::{Cdt, Flaw, Side};
use crate::combine::meet::through;
use crate::combine::weave::{flat_view, give, part_double_edges};
use crate::error::{Error, ErrorKind, Result};
use crate::geom::{Box3, Vec2, Vec3, closest_on_triangle};
use crate::job::Job;
use crate::par::{self, Groups};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};

const NONE: u32 = u32::MAX;
pub(super) const NOTHING: &str = "nothing is enclosed";

struct Line {
    from: u32,
    to: u32,
    /// Triangles that contain it.
    of: Vec<u32>,
    /// Sides of the mesh of which this is a piece, and whether it runs from the side's lower corner to the higher one.
    sides: Vec<(u32, bool)>,
}

/// The sides of the mesh with the triangles around them, sorted. The number of a side is the position of its first entry.
struct Sides(Vec<(u32, u32, u32)>);

impl Sides {
    fn new(tri: &[[u32; 3]]) -> Sides {
        let mut l: Vec<(u32, u32, u32)> = (0..3 * tri.len())
            .into_par_iter()
            .map(|h| {
                let (a, b) = (tri[h / 3][h % 3], tri[h / 3][(h + 1) % 3]);
                (a.min(b), a.max(b), h as u32 / 3)
            })
            .collect();
        par::sort(&mut l);
        Sides(l)
    }
    fn number(&self, a: u32, b: u32) -> usize {
        self.0.partition_point(|x| (x.0, x.1) < (a.min(b), a.max(b)))
    }
    fn around(&self, number: usize) -> impl Iterator<Item = u32> + '_ {
        let (a, b, _) = self.0[number];
        self.0[number..].iter().take_while(move |x| (x.0, x.1) == (a, b)).map(|x| x.2)
    }
}

/// Points, closer than `tol` ones drawn together.
struct Points {
    pos: Vec<Vec3>,
    group: Groups,
    cells: HashMap<[i64; 3], Vec<u32>>,
    tol: f64,
}

impl Points {
    fn cell(&self, p: Vec3) -> [i64; 3] {
        [p.x, p.y, p.z].map(|x| (x / (4.0 * self.tol)).floor() as i64)
    }
    /// The number for a place: a point that is there already, or a new one.
    fn add(&mut self, p: Vec3) -> u32 {
        let mut best = (self.tol, NONE);
        let r = |x: f64| ((x - self.tol) / (4.0 * self.tol)).floor() as i64..=((x + self.tol) / (4.0 * self.tol)).floor() as i64;
        for i in r(p.x) {
            for j in r(p.y) {
                for k in r(p.z) {
                    for &v in self.cells.get(&[i, j, k]).map_or(&[][..], Vec::as_slice) {
                        let d = self.pos[v as usize].distance(p);
                        if d < best.0 {
                            best = (d, v);
                        }
                    }
                }
            }
        }
        if best.1 != NONE {
            return self.group.find(best.1);
        }
        let v = self.pos.len() as u32;
        self.pos.push(p);
        self.group.grow(self.pos.len());
        let c = self.cell(p);
        self.cells.entry(c).or_default().push(v);
        v
    }
    fn at(&self, v: u32) -> Vec3 {
        self.pos[self.group.leader(v) as usize]
    }
}

/// Two triangles of which it is certain that they only meet in the corner or side they have in common: then `meet` finds nothing else, and most neighbors
/// are of this kind. `t`, `u`: their corners by number. `stubs`: lines of a few tolerances at the corner they share are nothing, too.
fn only_neighbors(p: &[Vec3; 3], q: &[Vec3; 3], t: &[u32; 3], u: &[u32; 3], tol: f64, stubs: bool) -> bool {
    let (n, m) = ((p[1] - p[0]).cross(p[2] - p[0]), (q[1] - q[0]).cross(q[2] - q[0]));
    // Farther from a plane than the tolerance, or from a line in it: squared, without roots. `d` is how far, times the length of `n`.
    let far = |d: f64, n: Vec3| d * d > 4.0 * tol * tol * n.length2();
    let at = |v: u32| u.iter().position(|&x| x == v);
    let here = [at(t[0]), at(t[1]), at(t[2])];
    match here.iter().flatten().count() {
        1 => {
            let Some(i) = here.iter().position(|x| x.is_some()) else { return false };
            let j = here[i].unwrap_or(0);
            let c = p[i];
            let (x, y) = ([p[(i + 1) % 3] - c, p[(i + 2) % 3] - c], [q[(j + 1) % 3] - c, q[(j + 2) % 3] - c]);
            // One has both of its other corners clearly on one side of the plane of the other, which does not lie in its plane.
            let over = |o: &[Vec3; 2], n: Vec3, s: &[Vec3; 2], m: Vec3| {
                let h = o.map(|v| v.dot(n));
                h[0] * h[1] > 0.0 && far(h[0], n) && far(h[1], n) && s.iter().any(|v| far(v.dot(m), m))
            };
            if over(&y, n, &x, m) || over(&x, m, &y, n) {
                return true;
            }
            if !stubs {
                return false;
            }
            // Or a side of one lies between them, and does not end right beside the other.
            let clear = |d: f64, n: Vec3| d * d > 256.0 * tol * tol * n.length2();
            // At a small angle the sides of both would be closer than the tolerance for a long way.
            let wide = |a: Vec3, v: Vec3| a.dot(v) <= 0.0 || a.cross(v).length2() > 0.25 * a.length2() * v.length2();
            if !x.iter().all(|a| y.iter().all(|v| wide(*a, *v))) {
                return false;
            }
            let between = |a: Vec3, own: Vec3, o: &[Vec3; 2], n: Vec3| {
                let w = a.cross(n);
                let s = own.dot(w);
                clear(s, w) && o.iter().all(|v| { let d = v.dot(w); d * s < 0.0 && clear(d, w) && clear(a.cross(*v).length(), *v) })
            };
            between(x[0], x[1], &y, n) || between(x[1], x[0], &y, n) || between(y[0], y[1], &x, m) || between(y[1], y[0], &x, m)
        }
        2 => {
            let (Some(i), Some(j)) = (here.iter().position(|x| x.is_none()), (0..3).find(|j| !t.contains(&u[*j]))) else { return false };
            let (c, d) = (p[i], q[j]);
            let (a, b) = (p[(i + 1) % 3], p[(i + 2) % 3]);
            if far((d - a).dot(n), n) && far((c - a).dot(m), m) {
                return true;
            }
            // On both sides of what they share, seen in both planes.
            let apart = |n: Vec3| {
                let w = (b - a).cross(n);
                let (x, y) = ((c - a).dot(w), (d - a).dot(w));
                x * y < 0.0 && far(x, w) && far(y, w)
            };
            apart(n) && apart(m)
        }
        _ => false,
    }
}

/// Lines in which two triangles meet: up to one if they cross, up to six if they lie in one plane.
/// `shared`: corners that both have by number; those meet there anyway.
fn meet(p: &[Vec3; 3], q: &[Vec3; 3], shared: &[Vec3], tol: f64, out: &mut Vec<(Vec3, Vec3)>) {
    let heights = |t: &[Vec3; 3], o: &[Vec3; 3]| {
        let n = (t[1] - t[0]).cross(t[2] - t[0]).unit();
        // Nearly in the plane counts as in the plane.
        (n, o.map(|x| (x - t[0]).dot(n)).map(|h| if h.abs() <= 0.5 * tol { 0.0 } else { h }))
    };
    let (n, hq) = heights(p, q);
    let (m, hp) = heights(q, p);
    let apart = |h: &[f64; 3]| h.iter().all(|&x| x > 0.0) || h.iter().all(|&x| x < 0.0);
    if apart(&hq) || apart(&hp) || n == Vec3::ZERO || m == Vec3::ZERO {
        return;
    }
    let flat = |h: &[f64; 3]| h.iter().all(|x| x.abs() <= tol);
    if flat(&hq) || flat(&hp) {
        // In one plane: the sides of each, as far as they run inside the other. Sides of neighbors that only leave the common
        // corner at a small angle do not count, unless one lies on the other.
        let near = 0.5 * tol;
        let room = if shared.is_empty() { 0.0 } else { -near };
        if let [c] = shared {
            for &x in p.iter().filter(|x| *x != c) {
                for &y in q.iter().filter(|y| *y != c) {
                    let (short, long) = if x.distance(*c) < y.distance(*c) { (x, y) } else { (y, x) };
                    if crate::geom::point_segment(short, *c, long).0 < tol {
                        out.push((*c, short));
                    }
                }
            }
        }
        for (a, b, k) in [(p, q, m), (q, p, n)] {
            for i in 0..3 {
                let (s, e) = (a[i], a[(i + 1) % 3]);
                let (mut lo, mut hi) = (0.0f64, 1.0f64);
                for j in 0..3 {
                    let inward = k.cross(b[(j + 1) % 3] - b[j]).unit();
                    let (x, y) = ((s - b[j]).dot(inward) + room, (e - b[j]).dot(inward) + room);
                    // Along the side of the other: inside.
                    if shared.is_empty() && x.abs() <= near && y.abs() <= near {
                        continue;
                    }
                    if x < 0.0 && y < 0.0 {
                        hi = -1.0;
                    } else if x < 0.0 {
                        lo = lo.max(x / (x - y));
                    } else if y < 0.0 {
                        hi = hi.min(x / (x - y));
                    }
                }
                if (hi - lo) * s.distance(e) > 1e-3 * tol {
                    // A needle has hardly any width to tell where it ends.
                    out.extend(within(s.lerp(e, lo), s.lerp(e, hi), b, tol));
                }
            }
        }
        return;
    }
    let d = n.cross(m).unit();
    let span = |t: &[Vec3; 3], h: &[f64; 3]| {
        let mut l: Vec<(f64, Vec3)> = Vec::new();
        for i in 0..3 {
            let j = (i + 1) % 3;
            if h[i] == 0.0 {
                l.push((t[i].dot(d), t[i]));
            } else if h[j] != 0.0 && (h[i] > 0.0) != (h[j] > 0.0) {
                let x = t[i].lerp(t[j], h[i] / (h[i] - h[j]));
                l.push((x.dot(d), x));
            }
        }
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        (l[0], l[l.len() - 1])
    };
    let ((a0, a1), (b0, b1)) = (span(p, &hp), span(q, &hq));
    let lo = if a0.0 > b0.0 { a0 } else { b0 };
    let hi = if a1.0 < b1.0 { a1 } else { b1 };
    // Short pieces too: without them the line would have gaps.
    // For planes at a tiny angle the line is badly defined; what counts is that both triangles are really there.
    if hi.0 - lo.0 > 1e-3 * tol {
        out.extend(within(lo.1, hi.1, p, tol).and_then(|l| within(l.0, l.1, q, tol)));
    }
}

/// The piece of a line that is closer than `tol` to a triangle.
fn within(a: Vec3, b: Vec3, t: &[Vec3; 3], tol: f64) -> Option<(Vec3, Vec3)> {
    let off = |x: f64| {
        let p = a.lerp(b, x);
        closest_on_triangle(p, t[0], t[1], t[2]).distance(p)
    };
    let (from, to) = (off(0.0) <= tol, off(1.0) <= tol);
    if from && to {
        return Some((a, b));
    }
    // The distance has one lowest place along the line, as the triangle is convex.
    let mut mid = if from { 0.0 } else { 1.0 };
    if !from && !to {
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..80 {
            let (x, y) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
            if off(x) <= off(y) { hi = y } else { lo = x }
        }
        mid = (lo + hi) / 2.0;
        if off(mid) > tol {
            return None;
        }
    }
    let end = |out: f64| {
        let (mut near, mut far) = (mid, out);
        for _ in 0..60 {
            let x = (near + far) / 2.0;
            if off(x) <= tol { near = x } else { far = x }
        }
        near
    };
    let (x, y) = (if from { 0.0 } else { end(0.0) }, if to { 1.0 } else { end(1.0) });
    ((y - x) * a.distance(b) > 1e-3 * tol).then(|| (a.lerp(b, x), a.lerp(b, y)))
}

pub(super) struct Arranged {
    pub raw: Raw,
    /// Pairs of triangles that met without being neighbors.
    pub crossings: usize,
    /// The triangles that were cut or lie where some were, and might still run through others.
    pub touched: Vec<u32>,
    /// Where no answer closes that is as good as the tolerance.
    pub doubt: Vec<Box3>,
}

/// `patch[t]` is kept for all pieces of triangle t.
pub(super) fn skin(
    pos: &[Vec3],
    tri: &[[u32; 3]],
    patch: &[u32],
    patches: &[Patch],
    tol: f64,
    grain: f64,
    back: bool,
    job: &Job,
) -> Result<Arranged> {
    let n = tri.len();
    let tree = Bvh::new(pos, tri);
    let at = |t: u32| tri[t as usize].map(|v| pos[v as usize]);
    let most = job.limits().bytes / 128;
    let pairs: Vec<(u32, u32)> = tree.own_pairs(tol, most, job, |x, y, out| {
        let mut l = Vec::new();
        for &t in tree.triangles(x) {
            let p = at(t);
            let around = Box3::of(p).grown(tol);
            for &u in tree.triangles(y) {
                if (x == y && u <= t) || !around.touches(&Box3::of(at(u))) {
                    continue;
                }
                if only_neighbors(&p, &at(u), &tri[t as usize], &tri[u as usize], tol, false) {
                    continue;
                }
                l.clear();
                let shared = common(tri, pos, t, u);
                meet(&p, &at(u), &shared, tol, &mut l);
                // Neighbors meet in their common side; that line is there already.
                if let [a, b] = shared[..] {
                    l.retain(|s| !(on(s.0, a, b, tol) && on(s.1, a, b, tol)));
                }
                if !l.is_empty() {
                    out.push((t.min(u), t.max(u)));
                }
            }
        }
    })?;
    let mut pairs = pairs;
    par::sort(&mut pairs);
    crate::watch::lap("skin: pairs");

    let mut points = Points { pos: Vec::new(), group: Groups::default(), cells: HashMap::new(), tol };
    points.pos.extend_from_slice(pos);
    points.group.grow(pos.len());
    let sides = Sides::new(tri);
    let mut lines: Vec<Line> = Vec::new();
    // Triangles that are cut, and sides that are lines already.
    let mut busy = vec![false; n];
    let mut has_line: HashSet<usize> = HashSet::new();
    let mut in_cells = vec![false; pos.len()];
    let wake = |t: u32, lines: &mut Vec<Line>, points: &mut Points, has_line: &mut HashSet<usize>, in_cells: &mut Vec<bool>| {
        let v = tri[t as usize];
        for i in 0..3 {
            let (a, b) = (v[i].min(v[(i + 1) % 3]), v[i].max(v[(i + 1) % 3]));
            for c in [a, b] {
                if !std::mem::replace(&mut in_cells[c as usize], true) {
                    let k = points.cell(pos[c as usize]);
                    points.cells.entry(k).or_default().push(c);
                }
            }
            let k = sides.number(a, b);
            if has_line.insert(k) {
                lines.push(Line { from: a, to: b, of: sides.around(k).collect(), sides: vec![(k as u32, true)] });
            }
        }
    };
    for t in pairs.iter().flat_map(|p| [p.0, p.1]) {
        if !std::mem::replace(&mut busy[t as usize], true) {
            wake(t, &mut lines, &mut points, &mut has_line, &mut in_cells);
        }
    }
    let mut l = Vec::new();
    for &(t, u) in &pairs {
        l.clear();
        meet(&at(t), &at(u), &common(tri, pos, t, u), tol, &mut l);
        for &(a, b) in &l {
            let (a, b) = (points.add(a), points.add(b));
            if a != b {
                lines.push(Line { from: a, to: b, of: vec![t, u], sides: Vec::new() });
            }
        }
    }
    job.check()?;

    crate::watch::lap("skin: lines");
    // Until every triangle is content.
    let mut cut: HashMap<u32, Cut> = HashMap::new();
    let mut fresh = vec![true; n];
    for round in 0..ROUNDS {
        job.check()?;
        // Same ends, same line.
        let mut seen: HashMap<(u32, u32), usize> = HashMap::with_capacity(lines.len());
        let mut kept: Vec<Line> = Vec::with_capacity(lines.len());
        for mut l in lines.drain(..) {
            let old = (l.from, l.to);
            (l.from, l.to) = (points.group.find(l.from), points.group.find(l.to));
            if old != (l.from, l.to) {
                l.of.iter().for_each(|&t| fresh[t as usize] = true);
            }
            if l.from == l.to {
                continue;
            }
            match seen.get(&(l.from.min(l.to), l.from.max(l.to))) {
                Some(&k) => {
                    let k = &mut kept[k];
                    for t in l.of {
                        if !k.of.contains(&t) {
                            k.of.push(t);
                            fresh[t as usize] = true;
                        }
                    }
                    if !l.sides.is_empty() {
                        k.of.iter().for_each(|&t| fresh[t as usize] = true);
                        let same = k.from == l.from;
                        k.sides.extend(l.sides.iter().map(|x| (x.0, x.1 == same)));
                    }
                }
                None => {
                    seen.insert((l.from.min(l.to), l.from.max(l.to)), kept.len());
                    kept.push(l);
                }
            }
        }
        lines = kept;
        let mut mine: HashMap<u32, Vec<u32>> = HashMap::new();
        for (i, l) in lines.iter().enumerate() {
            for &t in l.of.iter().filter(|&&t| busy[t as usize] && fresh[t as usize]) {
                mine.entry(t).or_default().push(i as u32);
            }
        }
        // Triangles all of whose lines have shrunk to points are gone.
        cut.retain(|t, _| !fresh[*t as usize]);
        let mut todo: Vec<(u32, Vec<u32>)> = mine.into_iter().collect();
        todo.sort_unstable_by_key(|x| x.0);
        if todo.is_empty() {
            break;
        }
        // It normally takes about ten rounds. What is not content after many more is cut without its inner lines.
        let last = round + 1 == ROUNDS;
        let work = |c: &mut Cdt, (t, mine): &(u32, Vec<u32>)| -> (Vec<(Flaw, Vec3)>, Vec<u32>, Vec<u32>, Cut) {
            // Files have triangles whose corners lie in one line. They have no direction of their own; any view in which that line
            // is a line will do. (Seen from its end, all of its points would look like one.)
            let normal = {
                let [a, b, c] = at(*t);
                let long =
                    [b - a, c - b, a - c].into_iter().fold(Vec3::ZERO, |l, x| if x.length2() > l.length2() { x } else { l });
                let n = (b - a).cross(c - a);
                if n.length() > 1e-6 * tol * long.length() { n.unit() } else { long.unit().any_normal() }
            };
            // The outline: the pieces of the three sides, each as often as the triangle runs along it.
            let v = tri[*t as usize];
            let own = [0, 1, 2].map(|i| (sides.number(v[i], v[(i + 1) % 3]) as u32, v[i] < v[(i + 1) % 3]));
            let mut outline: Vec<(u32, u32)> = Vec::new();
            let (mut which, mut walls) = (Vec::new(), Vec::new());
            for &i in mine {
                let l = &lines[i as usize];
                let runs =
                    l.sides.iter().flat_map(|x| own.iter().filter(|o| o.0 == x.0).map(|o| if o.1 == x.1 { 1 } else { -1 }));
                let net: i32 = runs.sum();
                if net == 0 {
                    walls.push(i);
                }
                for _ in 0..net.abs() {
                    outline.push(if net > 0 { (l.from, l.to) } else { (l.to, l.from) });
                    which.push(i);
                }
            }
            if outline.is_empty() {
                return (Vec::new(), Vec::new(), which, Cut::default());
            }
            if last {
                return (Vec::new(), Vec::new(), which, fan(&outline));
            }
            let view = flat_view(normal);
            let mut used: Vec<u32> = mine.iter().flat_map(|&i| [lines[i as usize].from, lines[i as usize].to]).collect();
            used.sort_unstable();
            used.dedup();
            let flat: Vec<Vec2> = used.iter().map(|&v| view(points.pos[v as usize])).collect();
            let find = |v: u32| used.binary_search(&v).unwrap_or(0) as u32;
            let mut ends: Vec<(u32, u32)> = outline.iter().map(|l| (find(l.0), find(l.1))).collect();
            ends.extend(walls.iter().map(|&i| (find(lines[i as usize].from), find(lines[i as usize].to))));
            which.extend(&walls);
            let mut flaws = Vec::new();
            if !c.run_with_walls(&flat, &ends, outline.len(), tol, &mut flaws) {
                // Where two lines cross is asked here, in the plane: the long sides of a sliver are nearly parallel, and in space the
                // place where they come closest can be anywhere.
                let meet = |f: Flaw| {
                    let Flaw::Cross(i, j) = f else { return (f, Vec3::ZERO) };
                    let ([a, b], [c, d]) = ([ends[i as usize].0, ends[i as usize].1], [ends[j as usize].0, ends[j as usize].1]);
                    let at = |v: u32| (flat[v as usize], points.pos[used[v as usize] as usize]);
                    let ((a, a3), (b, b3), (c, c3), (d, d3)) = (at(a), at(b), at(c), at(d));
                    let part = |p: Vec2, q: Vec2, a: Vec2, b: Vec2| {
                        let (x, y) = ((q - p).cross(a - p), (q - p).cross(b - p));
                        if x == y { 0.5 } else { (x / (x - y)).clamp(0.0, 1.0) }
                    };
                    (f, (a3.lerp(b3, part(c, d, a, b)) + c3.lerp(d3, part(a, b, c, d))) * 0.5)
                };
                return (flaws.into_iter().map(meet).collect(), used, which, Cut::default());
            }
            let all = c.triangles();
            let cut = Cut {
                tris: all.iter().map(|x| (x.corners.map(|v| used[v as usize]), x.wind.clamp(-100, 100) as i8)).collect(),
                next: all.iter().map(|x| x.sides.map(|s| if let Side::Inner(u, _) = s { u } else { NONE })).collect(),
            };
            (Vec::new(), used, which, cut)
        };
        let done: Vec<_> = if todo.len() < 64 {
            let mut c = Cdt::new();
            todo.iter().map(|x| work(&mut c, x)).collect()
        } else {
            todo.par_iter().with_min_len(8).map_init(Cdt::new, work).collect()
        };
        let mut splits: Vec<(u32, u32)> = Vec::new();
        for ((t, _), (flaws, used, which, pieces)) in todo.iter().zip(done) {
            fresh[*t as usize] = !flaws.is_empty();
            if flaws.is_empty() {
                cut.insert(*t, pieces);
                continue;
            }
            for (f, p) in flaws {
                match f {
                    Flaw::Same(a, b) => {
                        points.group.join(used[a as usize], used[b as usize]);
                    }
                    Flaw::On { line, point } => splits.push((which[line as usize], used[point as usize])),
                    // Outlines are made of whole sides, so they close.
                    Flaw::Open(_) => {}
                    Flaw::Cross(i, j) => {
                        let (i, j) = (which[i as usize], which[j as usize]);
                        let v = points.add(p);
                        splits.extend([(i, v), (j, v)]);
                    }
                }
            }
        }
        let place = |x: &(u32, u32)| {
            let l = &lines[x.0 as usize];
            let (a, b) = (points.at(l.from), points.at(l.to));
            (points.at(x.1) - a).dot(b - a) / (b - a).length2()
        };
        let mut s: Vec<(u32, f64, u32)> = splits.iter().map(|x| (x.0, place(x), x.1)).collect();
        // A point right beyond the end of its line belongs to that end; else the same question would come again and again.
        s.retain(|&(l, x, v)| {
            let end = if x > 0.0 { lines[l as usize].to } else { lines[l as usize].from };
            let inside = x > 0.0 && x < 1.0;
            if !inside {
                let far = points.at(end).distance(points.at(v));
                if far <= 2.0 * tol {
                    points.group.join(v, end);
                }
            }
            inside
        });
        s.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
        let mut wakes: Vec<u32> = Vec::new();
        for c in s.chunk_by(|a, b| a.0 == b.0) {
            let i = c[0].0 as usize;
            let (to, of, own) = (lines[i].to, lines[i].of.clone(), lines[i].sides.clone());
            wakes.extend(of.iter().filter(|&&t| !busy[t as usize]));
            of.iter().for_each(|&t| fresh[t as usize] = true);
            lines[i].to = c[0].2;
            for (k, x) in c.iter().enumerate() {
                let to = c.get(k + 1).map_or(to, |n| n.2);
                lines.push(Line { from: x.2, to, of: of.clone(), sides: own.clone() });
            }
        }
        // A side that is split wakes the triangles around it.
        for t in wakes {
            if !std::mem::replace(&mut busy[t as usize], true) {
                wake(t, &mut lines, &mut points, &mut has_line, &mut in_cells);
            }
        }
        if lines.len() > 40 * n + 100_000 {
            return Err(Error::new(ErrorKind::TooLarge, "too many crossing lines"));
        }
    }

    crate::watch::lap("skin: rounds");
    // All pieces: whole triangles and cut ones, grouped into parts that no line divides.
    let mut out: Vec<([u32; 3], u32)> = Vec::new();
    let mut part: Vec<u32> = Vec::new();
    // How often the file runs along each part.
    let mut base: Vec<i8> = Vec::new();
    let mut whole = Groups::new(n);
    for l in sides.0.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
        if let [(_, _, t), (_, _, u)] = *l
            && !busy[t as usize]
            && !busy[u as usize]
        {
            whole.join(t, u);
        }
    }
    let mut number: HashMap<u32, u32> = HashMap::new();
    for t in 0..n as u32 {
        if !busy[t as usize] {
            let g = whole.find(t);
            let p = *number.entry(g).or_insert_with(|| {
                base.push(1);
                base.len() as u32 - 1
            });
            // Its corners may have been drawn together with others; without area it is not needed any more.
            let c = tri[t as usize].map(|v| points.group.leader(v));
            if c[0] != c[1] && c[1] != c[2] && c[2] != c[0] {
                out.push((c, t));
                part.push(p);
            }
        } else if let Some(Cut { tris, next }) = cut.get(&t) {
            let mut g = Groups::new(tris.len());
            for (i, s) in next.iter().enumerate() {
                s.iter().filter(|&&u| u != NONE).for_each(|&u| {
                    g.join(i as u32, u);
                });
            }
            let mut own: HashMap<u32, u32> = HashMap::new();
            for (i, (c, wind)) in tris.iter().enumerate() {
                let p = *own.entry(g.find(i as u32)).or_insert_with(|| {
                    base.push(*wind);
                    base.len() as u32 - 1
                });
                out.push((*c, t));
                part.push(p);
            }
        }
    }
    let parts = base.len();
    job.triangles(out.len())?;
    let place = |v: u32| points.pos[v as usize];
    // The stoutest triangle speaks for its part.
    let mut speaker = vec![(-1.0, NONE); parts];
    for (i, (c, _)) in out.iter().enumerate() {
        let [a, b, d] = c.map(place);
        let round = (b - a).cross(d - a).length() / (a.distance(b) + b.distance(d) + d.distance(a)).max(1e-300);
        let s = &mut speaker[part[i] as usize];
        if round > s.0 {
            *s = (round, i as u32);
        }
    }
    let bounds = Box3::of(pos.iter().copied());
    let far = bounds.size().length() + 1.0;
    let count = |i: u32| -> i8 {
        let Some(&(c, t)) = out.get(i as usize) else { return 0 };
        let [a, b, d] = c.map(place);
        let own = {
            let [p, q, r] = at(t);
            (q - p).cross(r - p).unit()
        };
        let p = (a + b + d) / 3.0;
        let (s, e) = (p - own * tol, p + own * far);
        let (mut above, mut here, mut first) = (0, 0, t);
        tree.visit(
            |x| hits_box(x, s, e),
            |u| {
                let c = at(u);
                let w = through(s, e, &c, 1);
                if w != 0 {
                    let n = (c[1] - c[0]).cross(c[2] - c[0]);
                    let h = (c[0] - p).dot(n) / own.dot(n);
                    if h > tol {
                        above += w;
                    } else {
                        here += w;
                        if n.unit().dot(own).abs() > 0.9 {
                            first = first.min(u);
                        }
                    }
                }
            },
        );
        // Of several triangles on top of each other the first one stands for all.
        if first != t {
            return 0;
        }
        match (above >= 1, above + here >= 1) {
            (false, true) => 1,
            (true, false) => -1,
            _ => 0,
        }
    };
    let mut keep: Vec<i8> = {
        let list = &speaker;
        let step = 64;
        let parts: Vec<Vec<i8>> = (0..list.len().div_ceil(step))
            .into_par_iter()
            .map(|c| {
                job.check()?;
                Ok(list[c * step..((c + 1) * step).min(list.len())].iter().map(|s| count(s.1)).collect())
            })
            .collect::<Result<_>>()?;
        parts.concat()
    };

    let boxes = |c: &[u32; 3]| Box3::of(c.map(place));
    let mid = bounds.center();
    let sizes = |c: [u32; 3]| {
        let [a, b, d] = c.map(|v| place(v) - mid);
        (a.dot(b.cross(d)) / 6.0, (b - a).cross(d - a).length() / 2.0)
    };
    // Changes that only repair thin places leave the volume as it is.
    let volume = |keep: &[i8]| -> f64 { out.iter().zip(&part).map(|(x, &p)| keep[p as usize] as f64 * sizes(x.0).0).sum() };
    let (rays, surface) = (volume(&keep), out.iter().map(|x| sizes(x.0).1).sum::<f64>());
    let answers = keep.clone();
    // First only thin pieces may change their mind. If that is not enough: of two sheets that lie on each other it makes no
    // difference which one stays, so then all may.
    let closed = |widest: f64| {
        let mut keep = answers.clone();
        let (mut doubt, mut lids) = (Vec::new(), Vec::new());
        balance(&out, &part, &speaker, widest, &mut keep);
        let mut now = volume(&keep);
        for (ring, from) in open_rings(&out, &part, &keep) {
            let l = super::repair::lid(&points.pos, &ring, tol);
            let area: f64 = l.iter().map(|c| sizes(*c).1).sum();
            let round: f64 = (0..ring.len()).map(|i| place(ring[i]).distance(place(ring[(i + 1) % ring.len()]))).sum();
            // Narrower than the tolerance, or smaller than anybody can see: whether it runs into others is asked later anyway.
            if area > (2.0 * tol * round).max(1e-6 * bounds.size().length2()) {
                doubt.push(Box3::of(ring.iter().map(|&v| place(v))));
            }
            now += l.iter().map(|c| sizes(*c).0).sum::<f64>();
            lids.extend(l.into_iter().map(|c| (c, from)));
        }
        if (now - rays).abs() > 8.0 * tol * surface {
            let wide = |p: u32| keep[p as usize] != answers[p as usize] && speaker[p as usize].0 > THIN * tol;
            doubt.extend(out.iter().zip(&part).filter(|(_, p)| wide(**p)).map(|(x, _)| boxes(&x.0)));
        }
        (keep, lids, doubt)
    };
    let (mut lids, mut doubt) = (Vec::new(), Vec::new());
    if back {
        balance(&out, &part, &speaker, f64::INFINITY, &mut keep);
        go_back(&out, &part, &base, &mut keep);
        doubt
            .extend(out.iter().zip(&part).filter(|(_, p)| keep[**p as usize] != answers[**p as usize]).map(|(x, _)| boxes(&x.0)));
    } else {
        (keep, lids, doubt) = closed(THIN * tol);
        if !doubt.is_empty() {
            let other = closed(f64::INFINITY);
            if other.2.is_empty() {
                (keep, lids, doubt) = other;
            }
        }
    }
    let mut touched = Vec::with_capacity(out.len());
    let mut raw = Raw { patches: patches.to_vec(), grain, ..Raw::default() };
    for (i, (c, t)) in out.iter().enumerate() {
        let k = keep[part[i] as usize];
        for _ in 0..k.unsigned_abs() {
            raw.tri.push(if k > 0 { *c } else { [c[0], c[2], c[1]] });
            raw.patch.push(patch[*t as usize]);
            touched.push(busy[*t as usize]);
        }
    }
    for (c, t) in lids {
        raw.tri.push(c);
        raw.patch.push(patch[t as usize]);
        touched.push(true);
    }
    if raw.tri.is_empty() {
        return Err(Error::new(ErrorKind::NotPossible, NOTHING));
    }
    raw.pos = (0..points.pos.len() as u32).map(place).collect();
    raw.twin = partners(&raw.pos, &raw.tri)?;
    separate(&mut raw)?;
    let touched = (0..touched.len() as u32).filter(|&i| touched[i as usize]).collect();
    Ok(Arranged { raw, crossings: pairs.len(), touched, doubt })
}

/// After so many rounds a triangle that is still not content gives up its inner lines.
const ROUNDS: usize = 60;

/// Pieces up to this many tolerances wide are thin: a ray through them can miss.
const THIN: f64 = 16.0;

/// The pieces of a triangle: corners, and how often its outline winds around them. `next`: the pieces behind each side, unless
/// a line runs there.
#[derive(Default)]
struct Cut {
    tris: Vec<([u32; 3], i8)>,
    next: Vec<[u32; 3]>,
}

/// Any triangles whose outline is this one.
fn fan(outline: &[(u32, u32)]) -> Cut {
    let tip = outline[0].0;
    let tris: Vec<([u32; 3], i8)> =
        outline.iter().filter(|l| l.0 != tip && l.1 != tip && l.0 != l.1).map(|l| ([tip, l.0, l.1], 1)).collect();
    // As one part, which is kept or dropped as a whole.
    let next = (0..tris.len() as u32).map(|i| [if i > 0 { i - 1 } else { NONE }, NONE, NONE]).collect();
    Cut { tris, next }
}

/// For each side how often the kept triangles run along it, more in one direction than in the other: only sides where that does not even out, in order,
/// with the first triangle there.
fn unbalanced(out: &[([u32; 3], u32)], part: &[u32], keep: &[i8]) -> Vec<((u32, u32), i32, u32)> {
    let mut all: Vec<(u32, u32, u32, i8)> = (0..3 * out.len())
        .into_par_iter()
        .filter_map(|h| {
            let k = keep[part[h / 3] as usize];
            let c = &out[h / 3].0;
            let (a, b) = (c[h % 3], c[(h + 1) % 3]);
            (k != 0).then(|| (a.min(b), a.max(b), h as u32, if a < b { k } else { -k }))
        })
        .collect();
    par::sort(&mut all);
    let sum = |g: &[(u32, u32, u32, i8)]| g.iter().map(|x| i32::from(x.3)).sum::<i32>();
    all.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)).map(|g| ((g[0].0, g[0].1), sum(g), out[g[0].2 as usize / 3].1)).filter(|x| x.1 != 0).collect()
}

/// Where lines are still open, a piece that is thinner than the tolerance is missing or too much. The rings of these lines, in
/// the direction of the triangles that are missing there, each with a triangle next to it.
fn open_rings(out: &[([u32; 3], u32)], part: &[u32], keep: &[i8]) -> Vec<(Vec<u32>, u32)> {
    let mut from: BTreeMap<u32, Vec<(u32, u32)>> = BTreeMap::new();
    for ((a, b), n, t) in unbalanced(out, part, keep) {
        for _ in 0..n.abs() {
            let (a, b) = if n > 0 { (b, a) } else { (a, b) };
            from.entry(a).or_default().push((b, t));
        }
    }
    // As many lines arrive at each corner as leave, so a walk ends where it began. What it passes twice is a ring of its own.
    let mut rings = Vec::new();
    while let Some((&start, _)) = from.first_key_value() {
        let mut way = vec![start];
        while let Some(&v) = way.last() {
            let Some(l) = from.get_mut(&v) else { break };
            let Some((to, t)) = l.pop() else { break };
            if l.is_empty() {
                from.remove(&v);
            }
            if let Some(i) = way.iter().position(|&x| x == to) {
                rings.push((way.split_off(i), t));
                if i == 0 {
                    break;
                }
            }
            way.push(to);
        }
    }
    rings
}

/// Where lines are still open, the parts around them go back to what the file had, and if need be the ones around those. As the
/// file was closed, this ends.
fn go_back(out: &[([u32; 3], u32)], part: &[u32], base: &[i8], keep: &mut [i8]) {
    loop {
        let sum: HashMap<(u32, u32), i32> = unbalanced(out, part, keep).into_iter().map(|x| (x.0, x.1)).collect();
        if sum.is_empty() {
            return;
        }
        let mut changed = false;
        for ((c, _), &p) in out.iter().zip(part) {
            let open = |i: usize| sum.contains_key(&(c[i].min(c[(i + 1) % 3]), c[i].max(c[(i + 1) % 3])));
            if keep[p as usize] != base[p as usize] && (0..3).any(open) {
                keep[p as usize] = base[p as usize];
                changed = true;
            }
        }
        if !changed {
            // Not closed in the file either; `partners` will say where.
            return;
        }
    }
}

fn common(tri: &[[u32; 3]], pos: &[Vec3], t: u32, u: u32) -> Vec<Vec3> {
    tri[t as usize].iter().filter(|v| tri[u as usize].contains(v)).map(|&v| pos[v as usize]).collect()
}

/// Where pieces are as thin as the tolerance, the answer of a single ray can be wrong, and the skin would not close. Then the
/// thinnest pieces around the open lines change their mind until as many sides run one way as the other.
/// Pieces whose stoutest triangle is stouter than `widest` keep their answer.
fn balance(out: &[([u32; 3], u32)], part: &[u32], speaker: &[(f64, u32)], widest: f64, keep: &mut [i8]) {
    let key = |a: u32, b: u32| (a.min(b), a.max(b));
    let mut sum: HashMap<(u32, u32), i32> = unbalanced(out, part, keep).into_iter().map(|x| (x.0, x.1)).collect();
    if sum.is_empty() {
        return;
    }
    // The outlines of all parts at open lines.
    let mut near: Vec<u32> = Vec::new();
    for ((c, _), &p) in out.iter().zip(part) {
        if speaker[p as usize].0 <= widest && (0..3).any(|i| sum.contains_key(&key(c[i], c[(i + 1) % 3]))) {
            near.push(p);
        }
    }
    near.sort_unstable();
    near.dedup();
    let mut outline: HashMap<u32, HashMap<(u32, u32), i32>> = near.iter().map(|&p| (p, HashMap::new())).collect();
    for ((c, _), p) in out.iter().zip(part) {
        if let Some(o) = outline.get_mut(p) {
            for i in 0..3 {
                let (a, b) = (c[i], c[(i + 1) % 3]);
                *o.entry(key(a, b)).or_default() += if a < b { 1 } else { -1 };
            }
        }
    }
    outline.values_mut().for_each(|o| o.retain(|_, s| *s != 0));
    near.sort_by(|&a, &b| speaker[a as usize].0.total_cmp(&speaker[b as usize].0).then(a.cmp(&b)));
    for _ in 0..200 {
        let mut best = (0, 0, 0);
        for &p in &near {
            for k in [0i8, 1, -1] {
                let d = (k - keep[p as usize]) as i32;
                if d == 0 {
                    continue;
                }
                let gain: i32 = outline[&p]
                    .iter()
                    .map(|(l, s)| {
                        let now = sum.get(l).copied().unwrap_or(0);
                        (now + s * d).abs() - now.abs()
                    })
                    .sum();
                if gain < best.0 {
                    best = (gain, p, k);
                }
            }
        }
        if best.0 == 0 {
            return;
        }
        let d = (best.2 - keep[best.1 as usize]) as i32;
        for (l, s) in &outline[&best.1] {
            *sum.entry(*l).or_default() += s * d;
        }
        keep[best.1 as usize] = best.2;
    }
}

fn on(p: Vec3, a: Vec3, b: Vec3, tol: f64) -> bool {
    crate::geom::point_segment(p, a, b).0 <= 1.5 * tol
}

fn hits_box(b: &[f32; 6], s: Vec3, e: Vec3) -> bool {
    let d = e - s;
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    for i in 0..3 {
        let (l, h) = (b[i] as f64 - s[i], b[i + 3] as f64 - s[i]);
        if d[i].abs() > 1e-300 {
            let (x, y) = (l / d[i], h / d[i]);
            lo = lo.max(x.min(y) - 1e-9);
            hi = hi.min(x.max(y) + 1e-9);
        } else if l > 0.0 || h < 0.0 {
            return false;
        }
    }
    lo <= hi
}

/// Partners of all sides. Where more than two triangles meet, those around the same piece of solid belong together.
pub(super) fn partners(pos: &[Vec3], tri: &[[u32; 3]]) -> Result<Vec<u32>> {
    let side = |h: u32| (tri[h as usize / 3][h as usize % 3], tri[h as usize / 3][next(h) as usize % 3]);
    let mut all: Vec<(u32, u32, u32)> = (0..3 * tri.len() as u32)
        .map(|h| {
            let (a, b) = side(h);
            (a.min(b), a.max(b), h)
        })
        .collect();
    par::sort(&mut all);
    let mut twin = vec![NONE; 3 * tri.len()];
    let open = |p: Vec3| Error::new(ErrorKind::NotPossible, "the skin does not close").at(p);
    for g in all.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
        let (a, b) = (g[0].0, g[0].1);
        let p = pos[a as usize];
        if let [x, y] = g {
            if side(x.2) == side(y.2) {
                return Err(open(p));
            }
            twin[x.2 as usize] = y.2;
            twin[y.2 as usize] = x.2;
            continue;
        }
        let axis = (pos[b as usize] - p).unit();
        let zero = axis.any_normal();
        let up = axis.cross(zero);
        let mut l: Vec<(f64, bool, u32)> = g
            .iter()
            .map(|x| {
                let d = pos[tri[x.2 as usize / 3][prev(x.2) as usize % 3] as usize] - p;
                (libm::atan2(d.dot(up), d.dot(zero)), side(x.2).0 == a, x.2)
            })
            .collect();
        // Of triangles on top of each other the first ones of both kinds become partners: shells that lie on each other are
        // rarely mixed in a file, so each of them stays whole.
        l.sort_by(|x, y| {
            let late = if x.1 { x.2.cmp(&y.2) } else { y.2.cmp(&x.2) };
            x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(late)
        });
        // A triangle that runs along the axis has the solid on its lower-angle side... seen along the axis, counter-clockwise:
        // forward triangles close a piece of solid, backward ones open it.
        let n = l.len();
        if n % 2 != 0 || l.iter().filter(|x| x.1).count() * 2 != n {
            return Err(open(p));
        }
        // Begin where fewest pieces are open: from there none is closed before it was opened.
        let (mut open_now, mut least, mut first) = (0i32, 0i32, 0);
        for (i, x) in l.iter().enumerate() {
            open_now += if x.1 { -1 } else { 1 };
            if open_now < least {
                (least, first) = (open_now, i + 1);
            }
        }
        let mut stack: Vec<u32> = Vec::new();
        for k in 0..n {
            let x = l[(first + k) % n];
            if !x.1 {
                stack.push(x.2);
            } else if let Some(y) = stack.pop() {
                twin[x.2 as usize] = y;
                twin[y as usize] = x.2;
            } else {
                return Err(open(p));
            }
        }
        if !stack.is_empty() {
            return Err(open(p));
        }
    }
    Ok(twin)
}

/// Every fan of triangles gets a corner of its own.
pub(super) fn separate(raw: &mut Raw) -> Result<()> {
    let old = std::mem::take(&mut raw.tri);
    let at = std::mem::take(&mut raw.pos);
    raw.tri = vec![[NONE; 3]; old.len()];
    let mut starts = Vec::new();
    for h in 0..3 * old.len() as u32 {
        if raw.tri[h as usize / 3][h as usize % 3] == NONE {
            give(&mut raw.tri, &raw.twin, h, raw.pos.len() as u32)?;
            raw.pos.push(at[old[h as usize / 3][h as usize % 3] as usize]);
            starts.push(h);
        }
    }
    part_double_edges(&mut raw.pos, &mut raw.tri, &mut raw.twin, &mut raw.patch, 0, &mut starts);
    Ok(())
}

/// Does a closed mesh need `skin` at all?
pub(super) fn is_simple(b: &Body, job: &Job) -> Result<bool> {
    let tree = b.bvh();
    let tol = b.tol();
    let found = tree.own_pairs(tol, 1 << 20, job, |x, y, out: &mut Vec<u32>| {
        if !out.is_empty() {
            return;
        }
        let mut l = Vec::new();
        for &t in tree.triangles(x) {
            let p = b.corners(t);
            let around = Box3::of(p).grown(tol);
            for &u in tree.triangles(y) {
                if (x == y && u <= t) || !around.touches(&Box3::of(b.corners(u))) || only_neighbors(&p, &b.corners(u), &b.tri[t as usize], &b.tri[u as usize], tol, true) {
                    continue;
                }
                let shared = common(&b.tri, &b.pos, t, u);
                l.clear();
                meet(&p, &b.corners(u), &shared, tol, &mut l);
                match shared[..] {
                    [p, q] => l.retain(|s| !(on(s.0, p, q, tol) && on(s.1, p, q, tol))),
                    [p] => l.retain(|s| s.0.distance(p).max(s.1.distance(p)) > 4.0 * tol),
                    _ => {}
                }
                if !l.is_empty() {
                    out.push(t);
                }
            }
        }
    });
    match found {
        Ok(f) => Ok(f.is_empty()),
        Err(e) if e.kind == ErrorKind::TooLarge => Ok(false),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::vec3;
    use crate::rng::Rng;

    /// What `skin` asks about two triangles, and with `stubs` what `is_simple` asks: the lines in which they meet besides what they share.
    fn lines(p: &[Vec3; 3], q: &[Vec3; 3], t: &[u32; 3], u: &[u32; 3], tol: f64, stubs: bool) -> usize {
        let shared: Vec<Vec3> = t.iter().zip(p).filter(|x| u.contains(x.0)).map(|x| *x.1).collect();
        let mut l = Vec::new();
        meet(p, q, &shared, tol, &mut l);
        if let [a, b] = shared[..] { l.retain(|s| !(on(s.0, a, b, tol) && on(s.1, a, b, tol))) }
        if let ([c], true) = (&shared[..], stubs) { l.retain(|s| s.0.distance(*c).max(s.1.distance(*c)) > 4.0 * tol) }
        l.len()
    }

    /// The quick answer never hides a place where neighbors meet: thin ones, folded ones, flat ones, in any order of their corners.
    #[test]
    fn neighbors_that_only_share_a_corner_or_side() {
        let mut r = Rng::new(3);
        let tol = 1e-4;
        let (mut quick, mut slow, mut meets) = ([[0; 2]; 2], [[0; 2]; 2], 0);
        for k in 0..std::env::var("ROUNDS").map_or(400_000, |n| n.parse().unwrap()) {
            let flat = [1.0, 1.0, 1e-4, 1e-5, 0.0][k % 5];
            let corner = |r: &mut Rng| { let size = [1.0, 0.1, 3e-4][r.below(3) as usize]; vec3(r.range(-size, size), r.range(-size, size), r.range(-size, size) * flat) };
            let all = [corner(&mut r), corner(&mut r), corner(&mut r), corner(&mut r), corner(&mut r)];
            let two = k % 2 == 0;
            let (mut t, mut u) = if two { ([0, 1, 2], [0, 1, 3]) } else { ([0, 1, 2], [0, 3, 4]) };
            t.rotate_left(r.below(3) as usize);
            u.rotate_left(r.below(3) as usize);
            if r.chance(0.5) { u.swap(0, 1) }
            let (p, q) = (t.map(|v| all[v as usize]), u.map(|v| all[v as usize]));
            for stubs in [false, true] {
                let n = lines(&p, &q, &t, &u, tol, stubs);
                meets += usize::from(n > 0);
                if only_neighbors(&p, &q, &t, &u, tol, stubs) {
                    quick[usize::from(two)][usize::from(stubs)] += 1;
                    assert_eq!(n, 0, "{k}, {stubs}: {p:?} {q:?} {t:?} {u:?}");
                } else if n == 0 {
                    slow[usize::from(two)][usize::from(stubs)] += 1;
                }
            }
        }
        println!("quick {quick:?}, asked for nothing {slow:?}, meet {meets}");
        assert!(quick.iter().flatten().all(|q| *q > 20_000) && meets > 10_000, "{quick:?} {meets}");
    }
}
