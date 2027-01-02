//! On which sides can a part lie, and how does it stand there? The flat sides of its hull that carry it, the larger first, and for each what touches the
//! plate, what hangs in the air and how high it gets then.
use crate::stands::{Mesh, Part, Stands, add_object, meshes};
use std::collections::HashMap;

/// One side to lie on.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Way {
    /// where that side looks to now; lying on it, it looks down
    pub to: [f64; 3],
    pub foot: f64,
    pub hangs: f64,
    pub height: f64,
    /// how much of the plate it needs then, along x and y
    pub wide: [f64; 2],
}

type V = [f64; 3];
fn dot(a: V, b: V) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V, b: V) -> V { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn less(a: V, b: V) -> V { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }

/// the shortest turn that makes `n` look down, as rows
fn down(n: V) -> [V; 3] {
    let c = -n[2];
    if c < -1. + 1e-9 { return [[1., 0., 0.], [0., -1., 0.], [0., 0., -1.]] }   // upside down: over its front
    let v = cross(n, [0., 0., -1.]);
    let k = 1. / (1. + c);
    [[v[0] * v[0] * k + c, v[0] * v[1] * k - v[2], v[0] * v[2] * k + v[1]], [v[1] * v[0] * k + v[2], v[1] * v[1] * k + c, v[1] * v[2] * k - v[0]], [v[2] * v[0] * k - v[1], v[2] * v[1] * k + v[0], v[2] * v[2] * k + c]]
}

/// at most this many are looked at in full
const MOST: usize = 10;
/// a side thinner than this carries nothing, in mm²
const LEAST: f64 = 10.;

/// The sides to lie on, the largest first. `angle`: undersides flatter than this hang.
pub fn ways(parts: &[Mesh], angle: f64) -> Vec<Way> {
    let places: Vec<V> = parts.iter().flat_map(|m| (0..m.corners.len() / 3).filter_map(|i| m.at(i))).filter(|p| p.iter().all(|v| v.is_finite())).collect();
    if places.is_empty() { return vec![] }
    // flat areas by the way they look
    let mut sides: HashMap<[i32; 3], (V, f64)> = HashMap::new();
    for m in parts {
        for t in m.triangles() {
            let [Some(a), Some(b), Some(c)] = t.map(|i| m.at(i)) else { continue };
            let n = cross(less(b, a), less(c, a));
            let l = dot(n, n).sqrt();
            if !l.is_finite() || l <= 0. { continue }
            let s = sides.entry(n.map(|v| (v / l * 50.).round() as i32)).or_default();
            for i in 0..3 { s.0[i] += n[i] / 2.; }
            s.1 += l / 2.;
        }
    }
    let mut l: Vec<(V, f64)> = sides.into_values().filter(|s| s.1 >= LEAST).filter_map(|(n, a)| { let l = dot(n, n).sqrt(); (l > 0.).then(|| (n.map(|v| v / l), a)) }).collect();
    l.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)));
    l.truncate(MOST * 4);
    let mut out: Vec<Way> = vec![];
    for (n, _) in l {
        // the same side, cut in two by the rounding
        if out.iter().any(|w| dot(w.to, n) > 0.999) { continue }
        let turn = down(n);
        let range = |i: usize| places.iter().map(|p| dot(turn[i], *p)).fold((f64::MAX, f64::MIN), |r, v| (r.0.min(v), r.1.max(v)));
        let ((x0, x1), (y0, y1), (low, high)) = (range(0), range(1), range(2));
        let moved: Vec<[f64; 12]> = parts.iter().map(|m| { let mut r = [0.; 12]; for i in 0..3 { for c in 0..4 { r[i * 4 + c] = (0..3).map(|k| turn[i][k] * m.matrix[k * 4 + c]).sum(); } } r[11] -= low; r }).collect();
        let lying: Vec<Mesh> = parts.iter().zip(&moved).map(|(m, r)| Mesh { matrix: r, ..*m }).collect();
        // what touches the plate is quick to say; most sides of a round thing touch it with nothing
        let foot: f64 = lying.iter().map(|m| m.triangles().filter_map(|t| { let [a, b, c] = t.map(|i| m.at(i)); let (a, b, c) = (a?, b?, c?); (a[2].max(b[2]).max(c[2]) < 0.05).then(|| { let n = cross(less(b, a), less(c, a)); dot(n, n).sqrt() / 2. }) }).sum::<f64>()).sum();
        if foot < LEAST { continue }
        let mut s = Stands::default();
        add_object(&mut s, &lying, angle);
        out.push(Way { to: n, foot: s.foot, hangs: s.hangs, height: high - low, wide: [x1 - x0, y1 - y0] });
        if out.len() == MOST { break }
    }
    out
}

/// Writes at most `room` of them and says how many.
///
/// # Safety
/// `parts` as for `stands_add`; `out` has room for `room`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ways_to_lie(parts: *const Part, n: usize, angle: f64, out: *mut Way, room: usize) -> usize {
    if parts.is_null() || out.is_null() { return 0 }
    // SAFETY: the caller promises it
    let l = ways(&unsafe { meshes(parts, n) }, angle);
    let n = l.len().min(room);
    unsafe { std::ptr::copy_nonoverlapping(l.as_ptr(), out, n) };
    n
}

/// Where pins go that hold two halves of a cut together.
///
/// `loops`: the outlines of the cut, x and y in mm; the plate of the cut is inside where an odd number of them is around a place. Two places as far apart as
/// it goes, each `room` mm or more away from every edge; one when the cut is small, none when it is too small for any.
pub fn pins(loops: &[Vec<[f64; 2]>], room: f64) -> Vec<[f64; 2]> {
    let edges: Vec<([f64; 2], [f64; 2])> = loops.iter().flat_map(|l| (0..l.len()).map(|i| (l[i], l[(i + 1) % l.len()]))).filter(|(a, b)| a.iter().chain(b).all(|v| v.is_finite())).collect();
    if edges.is_empty() || !room.is_finite() || room <= 0. { return vec![] }
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for (a, _) in &edges { for i in 0..2 { lo[i] = lo[i].min(a[i]); hi[i] = hi[i].max(a[i]); } }
    let step = ((hi[0] - lo[0]).max(hi[1] - lo[1]) / 60.).max(0.5);
    let far = |p: [f64; 2]| edges.iter().map(|(a, b)| {
        let (d, v) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let l = d[0] * d[0] + d[1] * d[1];
        let t = if l > 0. { ((v[0] * d[0] + v[1] * d[1]) / l).clamp(0., 1.) } else { 0. };
        (v[0] - t * d[0]).hypot(v[1] - t * d[1])
    }).fold(f64::MAX, f64::min);
    let inside = |p: [f64; 2]| edges.iter().filter(|(a, b)| (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1])).count() % 2 == 1;
    let mut l: Vec<([f64; 2], f64)> = vec![];
    for y in 0..=((hi[1] - lo[1]) / step) as usize {
        for x in 0..=((hi[0] - lo[0]) / step) as usize {
            let p = [lo[0] + (x as f64 + 0.5) * step, lo[1] + (y as f64 + 0.5) * step];
            if inside(p) { let d = far(p); if d >= room { l.push((p, d)); } }
        }
    }
    let Some(middle) = l.iter().max_by(|a, b| a.1.total_cmp(&b.1)).copied() else { return vec![] };
    let gap = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    // the farthest from the middle of all, and the farthest from that one
    let center = l.iter().fold([0.; 2], |s, p| [s[0] + p.0[0] / l.len() as f64, s[1] + p.0[1] / l.len() as f64]);
    let end = |from: [f64; 2]| l.iter().max_by(|a, b| gap(a.0, from).total_cmp(&gap(b.0, from))).map_or(middle.0, |p| p.0);
    let a = end(center);
    let b = end(a);
    if gap(a, b) >= room * 2.5 { vec![a, b] } else { vec![middle.0] }
}

/// `points`: x and y of all loops one after the other, `loops[n_loops]` how many places each has. Writes at most two places as x, y; says how many.
///
/// # Safety
/// The pointers hold what the numbers say; `out` has room for four numbers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cut_pins(points: *const f64, loops: *const u32, n_loops: usize, room: f64, out: *mut f64) -> usize {
    if points.is_null() || loops.is_null() || out.is_null() { return 0 }
    // SAFETY: the caller promises it
    let sizes = unsafe { std::slice::from_raw_parts(loops, n_loops) };
    let all = unsafe { std::slice::from_raw_parts(points, sizes.iter().map(|n| *n as usize * 2).sum()) };
    let mut at = 0;
    let l: Vec<Vec<[f64; 2]>> = sizes.iter().map(|n| { let n = *n as usize; let l = all[at * 2..(at + n) * 2].chunks_exact(2).map(|c| [c[0], c[1]]).collect(); at += n; l }).collect();
    let p = pins(&l, room);
    for (i, p) in p.iter().enumerate() { unsafe { out.add(i * 2).write(p[0]); out.add(i * 2 + 1).write(p[1]); } }
    p.len()
}
