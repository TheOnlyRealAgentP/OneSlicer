//! The sections of a part: what a person would color with one touch. The part is cut at its edges, where two triangles meet at more than an angle; crumbs go
//! to the neighbor they share most with. Each section knows its size, what kind of area it is, and which others look like it or lie level with it.
//!
//! Made for parts with a million triangles: lists that are sorted, no maps, and a flag that stops it.
use crate::stands::{Mesh, Part, meshes};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

type V = [f64; 3];
fn dot(a: V, b: V) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V, b: V) -> V { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn less(a: V, b: V) -> V { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn long(a: V) -> f64 { dot(a, a).sqrt() }

/// What kind of area it is. Only what can be measured: nobody says "chimney".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Kind { Flat = 0, /** the outside of a tube or pin */ Tube = 1, /** the inside of a round hole */ Hole = 2, Curved = 3 }

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Section {
    /// in mm²
    pub area: f64,
    pub low: V,
    pub high: V,
    /// where it looks on the whole, 1 long; of a tube its axis
    pub way: V,
    /// of a tube or a hole: its radius; of a flat one: how far it is from the origin along `way`
    pub value: f64,
    /// how far it reaches along its own three ways, the longest first; the same however it is turned
    pub reach: V,
    pub kind: Kind,
    pub triangles: u32,
}

#[derive(Debug, Default)]
pub struct Sections {
    /// for each triangle of all meshes, one after the other, the number of its section
    pub of: Vec<u32>,
    /// the largest first
    pub list: Vec<Section>,
    /// which ones share an edge: (one, the other), both ways, in order
    pub borders: Vec<(u32, u32)>,
}

struct Union(Vec<u32>);
impl Union {
    fn of(&mut self, mut i: u32) -> u32 { while self.0[i as usize] != i { let up = self.0[self.0[i as usize] as usize]; self.0[i as usize] = up; i = up } i }
    fn join(&mut self, a: u32, b: u32) { let (a, b) = (self.of(a), self.of(b)); if a != b { self.0[a.max(b) as usize] = a.min(b) } }
}

/// So far from flat a flat area may be, in degrees between its parts and the whole.
const FLAT: f64 = 2.;

/// What stays the same whatever the angle is: the triangles, which way each looks, and the edges between them. Made once, and then each angle is only
/// another walk over the edges.
#[derive(Debug, Default)]
pub struct Ground {
    corners: Vec<V>,
    tris: Vec<[u32; 3]>,
    /// where a triangle looks, and its area
    face: Vec<(V, f64)>,
    /// two triangles that share an edge, the cosine between them (2 when one of them has no area: they stay together), and how long the edge is. An edge of
    /// more than two triangles is where bodies touch: there it is always cut, so it is not in here.
    pairs: Vec<(u32, u32, f32, f32)>,
}

/// Nothing when `stop` was set meanwhile.
pub fn ground(parts: &[Mesh], stop: &AtomicBool) -> Option<Ground> {
    let n: usize = parts.iter().map(|m| m.triangles.len() / 3).sum();
    if n == 0 || n > u32::MAX as usize / 2 { return Some(Ground::default()) }
    // corners once, in the coordinates of the plate; normals and areas
    let (mut corners, mut tris): (Vec<V>, Vec<[u32; 3]>) = (Vec::new(), Vec::with_capacity(n));
    for m in parts {
        let base = corners.len() as u32; let count = m.corners.len() / 3;
        corners.extend((0..count).map(|i| m.at(i).unwrap_or([f64::NAN; 3])));
        tris.extend(m.triangles.chunks_exact(3).map(|t| if t.iter().all(|i| (*i as usize) < count && *i >= 0) { [t[0] as u32 + base, t[1] as u32 + base, t[2] as u32 + base] } else { [u32::MAX; 3] }));
    }
    let place = |i: u32| corners.get(i as usize).copied().unwrap_or([f64::NAN; 3]);
    let face: Vec<(V, f64)> = tris.iter().map(|t| { let [a, b, c] = t.map(place); let x = cross(less(b, a), less(c, a)); let l = long(x); if l.is_finite() && l > 1e-12 { (x.map(|v| v / l), l / 2.) } else { ([0.; 3], 0.) } }).collect();
    if stop.load(Relaxed) { return None }
    // edges: the two corners, then the triangle
    let mut edges: Vec<(u64, u32)> = Vec::with_capacity(n * 3);
    for (i, t) in tris.iter().enumerate() { if t[0] == u32::MAX { continue } for k in 0..3 { let (a, b) = (t[k], t[(k + 1) % 3]); edges.push((u64::from(a.min(b)) << 32 | u64::from(a.max(b)), i as u32)) } }
    edges.sort_unstable();
    if stop.load(Relaxed) { return None }
    let mut pairs = Vec::with_capacity(n * 3 / 2);
    for same in edges.chunk_by(|x, y| x.0 == y.0) { if let [(edge, a), (_, b)] = same {
        let (f, g) = (&face[*a as usize], &face[*b as usize]);
        pairs.push((*a, *b, if f.1 <= 0. || g.1 <= 0. { 2. } else { dot(f.0, g.0) as f32 }, long(less(place((edge >> 32) as u32), place(*edge as u32))) as f32));
    } }
    drop(edges);
    if stop.load(Relaxed) { return None }
    Some(Ground { corners, tris, face, pairs })
}

/// `angle` in degrees: neighbors that meet at more than that are cut apart. `crumb`: areas smaller than this, in mm², go to a neighbor. Nothing when `stop`
/// was set meanwhile.
pub fn sections(parts: &[Mesh], angle: f64, crumb: f64, stop: &AtomicBool) -> Option<Sections> { cut(&ground(parts, stop)?, angle, crumb, stop) }

/// The same on a ground that is there already.
pub fn cut(g: &Ground, angle: f64, crumb: f64, stop: &AtomicBool) -> Option<Sections> {
    let Ground { corners, tris, face, pairs } = g; let n = tris.len(); if n == 0 { return Some(Sections::default()) }
    let place = |i: u32| corners.get(i as usize).copied().unwrap_or([f64::NAN; 3]);
    let limit = (angle.clamp(0., 180.).to_radians().cos() - 1e-6) as f32;
    let mut all = Union((0..n as u32).collect());
    // the pairs that stay apart are looked at again for the crumbs
    let mut apart: Vec<(u32, u32, f32)> = Vec::new();
    for (a, b, turn, l) in pairs { if *turn >= limit { all.join(*a, *b) } else { apart.push((*a, *b, *l)) } }
    if stop.load(Relaxed) { return None }
    // crumbs go to the neighbor they share the longest border with, the smallest first; a few rounds, because crumbs lie beside crumbs
    for _ in 0..4 {
        let mut area = vec![0f64; n]; for (i, f) in face.iter().enumerate() { let r = all.of(i as u32); area[r as usize] += f.1 }
        let mut borders: Vec<(u32, u32, f32)> = apart.iter().filter_map(|(a, b, l)| { let (a, b) = (all.of(*a), all.of(*b)); (a != b && (area[a as usize] < crumb || area[b as usize] < crumb)).then_some((a, b, *l)) }).flat_map(|(a, b, l)| [(a, b, l), (b, a, l)]).filter(|x| area[x.0 as usize] < crumb).collect();
        if borders.is_empty() || stop.load(Relaxed) { break }
        borders.sort_unstable_by_key(|x| (x.0, x.1));
        // (crumb, neighbor with the longest border)
        let mut to: Vec<(f64, u32, u32)> = vec![]; let (mut i, mut best) = (0, (0f32, 0u32));
        while i < borders.len() {
            let (c, o) = (borders[i].0, borders[i].1); let mut sum = 0.; while i < borders.len() && borders[i].0 == c && borders[i].1 == o { sum += borders[i].2; i += 1 }
            if sum > best.0 { best = (sum, o) }
            if i == borders.len() || borders[i].0 != c { to.push((area[c as usize], c, best.1)); best = (0., 0) }
        }
        to.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, c, o) in to { all.join(c, o) }
    }
    if stop.load(Relaxed) { return None }
    // numbers from the largest on
    let mut area = vec![0f64; n]; for (i, f) in face.iter().enumerate() { let r = all.of(i as u32); area[r as usize] += f.1 }
    let mut roots: Vec<u32> = (0..n as u32).filter(|i| all.0[*i as usize] == *i).collect();
    roots.sort_unstable_by(|a, b| area[*b as usize].total_cmp(&area[*a as usize]).then(a.cmp(b)));
    let mut number = vec![0u32; n]; for (k, r) in roots.iter().enumerate() { number[*r as usize] = k as u32 }
    let of: Vec<u32> = (0..n as u32).map(|i| number[all.of(i) as usize]).collect();
    let list = measure(tris, face, &of, roots.len(), &place);
    let mut borders: Vec<(u32, u32)> = apart.iter().map(|(a, b, _)| (of[*a as usize], of[*b as usize])).filter(|(a, b)| a != b).flat_map(|(a, b)| [(a, b), (b, a)]).collect();
    borders.sort_unstable(); borders.dedup();
    Some(Sections { of, list, borders })
}

#[derive(Clone, Copy)]
struct Sum { area: f64, low: V, high: V, sum: V, far: f64, triangles: u32, /** second moments of the normals: xx xy xz yy yz zz */ m: [f64; 6], /** the same of the places, and their sum */ p: [f64; 6], mid: V }

fn measure(tris: &[[u32; 3]], face: &[(V, f64)], of: &[u32], count: usize, place: &impl Fn(u32) -> V) -> Vec<Section> {
    let mut l = vec![Sum { area: 0., low: [f64::MAX; 3], high: [f64::MIN; 3], sum: [0.; 3], far: 1., triangles: 0, m: [0.; 6], p: [0.; 6], mid: [0.; 3] }; count];
    for ((t, f), s) in tris.iter().zip(face).zip(of) {
        let s = &mut l[*s as usize]; s.triangles += 1; s.area += f.1; let (n, a) = *f;
        for i in 0..3 { s.sum[i] += n[i] * a }
        for (k, (i, j)) in [(0, 0), (0, 1), (0, 2), (1, 1), (1, 2), (2, 2)].into_iter().enumerate() { s.m[k] += n[i] * n[j] * a }
        if a > 0. {
            // exact for a triangle, however large
            let c = t.map(place); let all = [0, 1, 2].map(|i| c[0][i] + c[1][i] + c[2][i]); for i in 0..3 { s.mid[i] += all[i] / 3. * a }
            for (k, (i, j)) in [(0, 0), (0, 1), (0, 2), (1, 1), (1, 2), (2, 2)].into_iter().enumerate() { s.p[k] += a / 12. * (c[0][i] * c[0][j] + c[1][i] * c[1][j] + c[2][i] * c[2][j] + all[i] * all[j]) }
        }
        for p in t.map(place) { if p[0].is_finite() { for i in 0..3 { s.low[i] = s.low[i].min(p[i]); s.high[i] = s.high[i].max(p[i]) } } }
    }
    let mean: Vec<V> = l.iter().map(|s| { let n = long(s.sum); if n > 1e-12 { s.sum.map(|v| v / n) } else { [0.; 3] } }).collect();
    for (f, s) in face.iter().zip(of) { if f.1 > 0. { let d = dot(f.0, mean[*s as usize]); let s = &mut l[*s as usize]; s.far = s.far.min(d) } }
    let flat = FLAT.to_radians().cos();
    // round ones: the axis is the way no normal looks; then a circle through the middles of the triangles, with their normals
    let axis: Vec<Option<V>> = l.iter().map(|s| (s.far < flat && s.area > 0. && s.triangles >= 6).then(|| least(s.m.map(|v| v / s.area))).filter(|(v, _)| *v < 1e-3).map(|x| x.1)).collect();
    let base: Vec<Option<(V, V)>> = axis.iter().map(|a| a.map(|a| { let x = if a[0].abs() < 0.6 { [1., 0., 0.] } else { [0., 1., 0.] }; let u = cross(a, x); let n = long(u); let u = u.map(|v| v / n); (u, cross(a, u)) })).collect();
    // p = c + r n in the plane across the axis: sums for c and r, by the area
    let mut fit = vec![[0f64; 8]; count];
    let middle = |t: &[u32; 3]| { let [a, b, c] = t.map(place); [0, 1, 2].map(|i| (a[i] + b[i] + c[i]) / 3.) };
    for ((t, f), s) in tris.iter().zip(face).zip(of) { if let (Some((u, v)), true) = (base[*s as usize], f.1 > 0.) {
        let (p, a) = (middle(t), f.1); let (px, py, nx, ny) = (dot(p, u), dot(p, v), dot(f.0, u), dot(f.0, v)); let w = &mut fit[*s as usize];
        for (k, x) in [px, py, nx, ny, px * nx + py * ny, nx * nx + ny * ny, px * px + py * py, 1.].into_iter().enumerate() { w[k] += x * a }
    } }
    l.iter().enumerate().map(|(k, s)| {
        let (mut kind, mut way, mut value) = (Kind::Curved, mean[k], 0.);
        if s.far >= flat { kind = Kind::Flat; value = dot(mean[k], [0, 1, 2].map(|i| (s.low[i] + s.high[i]) / 2.)); }
        else if let Some(a) = axis[k] && fit[k][7] > 0. {
            let w = fit[k].map(|v| v / fit[k][7]); let (px, py, nx, ny) = (w[0], w[1], w[2], w[3]);
            let d = w[5] - nx * nx - ny * ny; let r = if d > 1e-9 { (w[4] - px * nx - py * ny) / d } else { 0. };
            let (cx, cy) = (px - r * nx, py - r * ny);
            // what is left over: the mean square of p - c - r n
            let rest = w[6] + cx * cx + cy * cy + r * r * w[5] - 2. * (cx * px + cy * py) - 2. * r * w[4] + 2. * r * (cx * nx + cy * ny);
            // at least half of the way around, and close to a circle
            if r.abs() > 0.05 && rest.max(0.).sqrt() < 0.06 * r.abs() && long(s.sum) < 0.66 * s.area { kind = if r > 0. { Kind::Tube } else { Kind::Hole }; way = a; value = r.abs(); }
        }
        let reach = if s.area > 0. {
            let c = s.mid.map(|v| v / s.area); let mut i = 0; let m = s.p.map(|v| { let (a, b) = [(0, 0), (0, 1), (0, 2), (1, 1), (1, 2), (2, 2)][i]; i += 1; v / s.area - c[a] * c[b] });
            let mut e = values(m).map(|v| (v.max(0.) * 12.).sqrt()); e.sort_unstable_by(|a, b| b.total_cmp(a)); e
        } else { [0.; 3] };
        let fine = s.low[0] <= s.high[0]; Section { reach, area: s.area, low: if fine { s.low } else { [0.; 3] }, high: if fine { s.high } else { [0.; 3] }, way, value, kind, triangles: s.triangles }
    }).collect()
}

/// The smallest eigenvalue of a symmetric matrix (xx xy xz yy yz zz) and its vector.
fn least(m: [f64; 6]) -> (f64, V) {
    let (a, v) = turned(m); let i = (0..3).min_by(|i, j| a[*i].total_cmp(&a[*j])).unwrap_or(0);
    (a[i], [v[0][i], v[1][i], v[2][i]])
}
fn values(m: [f64; 6]) -> V { turned(m).0 }
/// All three, and their vectors as columns, by turning it until it is diagonal.
fn turned(m: [f64; 6]) -> (V, [V; 3]) {
    let mut a = [[m[0], m[1], m[2]], [m[1], m[3], m[4]], [m[2], m[4], m[5]]]; let mut v = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    for _ in 0..24 {
        let (p, q) = [(0, 1), (0, 2), (1, 2)].into_iter().max_by(|x, y| f64::total_cmp(&a[x.0][x.1].abs(), &a[y.0][y.1].abs())).unwrap_or((0, 1));
        if a[p][q].abs() < 1e-14 * (1. + a[p][p].abs() + a[q][q].abs()) { break }
        let t = 0.5 * (2. * a[p][q]).atan2(a[q][q] - a[p][p]); let (s, c) = t.sin_cos();
        for k in 0..3 { let (x, y) = (a[k][p], a[k][q]); a[k][p] = c * x - s * y; a[k][q] = s * x + c * y }
        for k in 0..3 { let (x, y) = (a[p][k], a[q][k]); a[p][k] = c * x - s * y; a[q][k] = s * x + c * y }
        for k in 0..3 { let (x, y) = (v[k][p], v[k][q]); v[k][p] = c * x - s * y; v[k][q] = s * x + c * y }
    }
    ([a[0][0], a[1][1], a[2][2]], v)
}

/// two numbers that are the same in a print: 2 % or a tenth of a millimeter
fn near(a: f64, b: f64) -> bool { (a - b).abs() <= (0.02 * a.abs().max(b.abs())).max(0.1) }

/// For color that is only on top: for each triangle whether it looks up, no more than `angle` degrees away from it.
pub fn looks_up(g: &Ground, angle: f64) -> Vec<bool> { let limit = angle.clamp(0., 90.).to_radians().cos() - 1e-9; g.face.iter().map(|f| f.1 > 0. && f.0[2] >= limit).collect() }

/// Those that look like this one, wherever they are and however they are turned: the same kind, area and size.
pub fn alike(l: &[Section], i: usize) -> Vec<u32> {
    let Some(a) = l.get(i) else { return vec![] };
    l.iter().enumerate().filter(|(k, b)| *k != i && b.kind == a.kind && (a.area - b.area).abs() <= 0.03 * a.area && b.reach.iter().zip(a.reach).all(|(x, y)| near(*x, y)) && (a.kind == Kind::Flat || near(a.value, b.value))).map(|(k, _)| k as u32).collect()
}
/// Flat ones that lie in the same plane and look the same way: the ground inside of an A or an R belongs to the ground around it.
pub fn level(l: &[Section], i: usize) -> Vec<u32> {
    let Some(a) = l.get(i).filter(|a| a.kind == Kind::Flat) else { return vec![] };
    l.iter().enumerate().filter(|(k, b)| *k != i && b.kind == Kind::Flat && dot(a.way, b.way) > 0.9999 && (a.value - b.value).abs() < 0.05).map(|(k, _)| k as u32).collect()
}

impl Sections {
    fn beside(&self, i: u32) -> impl Iterator<Item = u32> + '_ { let from = self.borders.partition_point(|b| b.0 < i); self.borders[from..].iter().take_while(move |b| b.0 == i).map(|b| b.1) }
}
/// flat, and it looks up
fn up(s: &Section) -> bool { s.kind == Kind::Flat && s.way[2] > 0.9998 }

/// One letter or sign that stands on a plate or is cut into it: its top (or its floor) and its walls, without the ground around it. Also where that ground
/// is. Nothing when it is no such thing, as a box that stands for itself: its walls lead down to where it stands.
fn letter(s: &Sections, top: u32) -> Option<(Vec<u32>, Vec<u32>)> {
    let z = s.list.get(top as usize).filter(|t| up(t))?.value;
    let (mut mine, mut ground, mut next) = (vec![top], vec![], vec![top]);
    while let Some(i) = next.pop() { for k in s.beside(i) {
        let t = &s.list[k as usize]; if mine.contains(&k) { continue }
        if up(t) && (t.value - z).abs() > 0.05 { if !ground.contains(&k) { ground.push(k) } continue }
        // the underside of the part, or more than anybody would call a letter
        if t.kind == Kind::Flat && t.way[2] < -0.9998 || mine.len() > 4000 { return None }
        mine.push(k); next.push(k);
    } }
    // a letter is smaller than what it stands on
    let size = |l: &[u32]| l.iter().map(|i| &s.list[*i as usize]).filter(|t| up(t)).map(|t| t.area).sum::<f64>();
    (!ground.is_empty() && size(&mine) < size(&ground)).then_some((mine, ground))
}
/// The ground inside of an "e": what it lies in is a letter itself, on a ground as high as this. It belongs to the ground, and `level` finds it.
fn inside(s: &Sections, top: u32, ground: &[u32]) -> bool {
    let widest = |l: &[u32]| l.iter().copied().max_by(|a, b| s.list[*a as usize].area.total_cmp(&s.list[*b as usize].area));
    widest(ground).and_then(|g| letter(s, g)).and_then(|l| widest(&l.1)).is_some_and(|g| (s.list[g as usize].value - s.list[top as usize].value).abs() < 0.05)
}
/// All letters of a sign, with one touch on any of them: on its top, its floor or a wall. Those that are as high and stand on the same ground.
pub fn letters(s: &Sections, i: usize) -> Vec<u32> {
    if i >= s.list.len() { return vec![] }
    // from a wall to what it belongs to: one of the level areas beside it, the smaller ones first
    let mut tops: Vec<u32> = if up(&s.list[i]) { vec![i as u32] } else { s.beside(i as u32).filter(|k| up(&s.list[*k as usize])).collect() };
    tops.sort_by(|a, b| s.list[*a as usize].area.total_cmp(&s.list[*b as usize].area));
    let Some((top, (mut all, ground))) = tops.into_iter().find_map(|t| letter(s, t).filter(|l| l.0.contains(&(i as u32)) && !inside(s, t, &l.1)).map(|l| (t, l))) else { return vec![] };
    let z = s.list[top as usize].value; let on = s.list[ground[0] as usize].value;
    for k in 0..s.list.len() as u32 {
        let t = &s.list[k as usize]; if all.contains(&k) || !up(t) || (t.value - z).abs() > 0.05 { continue }
        if let Some((more, g)) = letter(s, k) && !inside(s, k, &g) && g.iter().any(|g| (s.list[*g as usize].value - on).abs() < 0.05) { all.extend(more.into_iter().filter(|m| !all.contains(m)).collect::<Vec<_>>()) }
    }
    all.sort_unstable(); all
}
/// The inside of a hole with everything in it: steps around the same axis, a cone, and the floor of one that does not go through.
pub fn hole(s: &Sections, i: usize) -> Vec<u32> {
    let Some(h) = s.list.get(i).filter(|h| h.kind == Kind::Hole) else { return vec![] };
    let middle = |t: &Section| [0, 1, 2].map(|k| (t.low[k] + t.high[k]) / 2.); let m = middle(h);
    // how far a place is from the axis
    let off = |p: V| { let d = less(p, m); let along = dot(d, h.way); long(less(d, h.way.map(|v| v * along))) };
    let (mut all, mut next) = (vec![i as u32], vec![i as u32]);
    while let Some(k) = next.pop() { for k in s.beside(k) {
        let t = &s.list[k as usize]; if all.contains(&k) || off(middle(t)) > 0.1 * h.value + 0.05 { continue }
        let widest = (0..8).map(|c| [if c & 1 == 0 { t.low[0] } else { t.high[0] }, if c & 2 == 0 { t.low[1] } else { t.high[1] }, if c & 4 == 0 { t.low[2] } else { t.high[2] }]).map(off).fold(0., f64::max);
        // a step or a cone may be wider than the hole, the face that it was drilled into is not meant
        if widest <= 3.2 * h.value && (t.kind == Kind::Hole || t.kind == Kind::Curved || t.area <= 4. * std::f64::consts::PI * h.value * h.value) { all.push(k); next.push(k) }
    } }
    all.sort_unstable(); all
}

// ---- for the engine ----------------------------------------------------------------------------------------------------------

/// What does not depend on the angle; to be let go with `sections_ground_free`. Null when it was stopped (`stop`: a byte that is set to something else than 0
/// by another thread).
///
/// # Safety
/// `parts` as for `stands_add`; `stop` may be null, else it lives as long as this runs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sections_ground(parts: *const Part, n: usize, stop: *const AtomicBool) -> *mut Ground {
    if parts.is_null() { return std::ptr::null_mut() }
    let never = AtomicBool::new(false);
    // SAFETY: the caller promises it
    let (l, stop) = unsafe { (meshes(parts, n), stop.as_ref().unwrap_or(&never)) };
    ground(&l, stop).map_or(std::ptr::null_mut(), |s| Box::into_raw(Box::new(s)))
}
/// # Safety
/// `g` comes from `sections_ground` and is not used any more.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sections_ground_free(g: *mut Ground) { if !g.is_null() { drop(unsafe { Box::from_raw(g) }) } }
/// Cuts at this angle; to be let go with `sections_free`. Null when it was stopped. The ground is only read.
///
/// # Safety
/// `g` comes from `sections_ground`; `stop` may be null, else it lives as long as this runs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sections_cut(g: *const Ground, angle: f64, crumb: f64, stop: *const AtomicBool) -> *mut Sections {
    let never = AtomicBool::new(false);
    // SAFETY: the caller promises it
    let (Some(g), stop) = (unsafe { (g.as_ref(), stop.as_ref().unwrap_or(&never)) }) else { return std::ptr::null_mut() };
    cut(g, angle, crumb, stop).map_or(std::ptr::null_mut(), |s| Box::into_raw(Box::new(s)))
}
/// # Safety
/// `s` comes from `sections_cut`. The pointers that are given stay until it is let go.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sections_view(s: *const Sections, of: *mut *const u32, triangles: *mut usize, list: *mut *const Section, count: *mut usize) {
    let Some(s) = (unsafe { s.as_ref() }) else { return };
    unsafe { *of = s.of.as_ptr(); *triangles = s.of.len(); *list = s.list.as_ptr(); *count = s.list.len(); }
}
/// Those that look like section `i` (what 0) or lie level with it (what 1); all letters of a sign (2) or the whole of a hole (3), with section `i`. Writes at most `room`, says how many there are.
///
/// # Safety
/// `s` comes from `sections_cut`, `out` has room for `room`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sections_like(s: *const Sections, i: usize, what: u32, out: *mut u32, room: usize) -> usize {
    let Some(s) = (unsafe { s.as_ref() }) else { return 0 };
    let l = match what { 0 => alike(&s.list, i), 1 => level(&s.list, i), 2 => letters(s, i), 3 => hole(s, i), _ => vec![] };
    if !out.is_null() { for (k, v) in l.iter().take(room).enumerate() { unsafe { out.add(k).write(*v) } } }
    l.len()
}
/// Which triangles look up: no more than `angle` degrees away from straight up. `out` has room for all triangles; 1 or 0 for each.
///
/// # Safety
/// `g` comes from `sections_ground`, `out` has room for `room`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sections_up(g: *const Ground, angle: f64, out: *mut u8, room: usize) {
    let Some(g) = (unsafe { g.as_ref() }) else { return };
    if !out.is_null() { for (k, v) in looks_up(g, angle).iter().take(room).enumerate() { unsafe { out.add(k).write(u8::from(*v)) } } }
}
/// # Safety
/// `s` comes from `sections_cut` and is not used any more.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sections_free(s: *mut Sections) { if !s.is_null() { drop(unsafe { Box::from_raw(s) }) } }
