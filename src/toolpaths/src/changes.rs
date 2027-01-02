//! How often the filament changes in a print that has more than one color, worked out from what is painted, before anything is sliced: which filaments each
//! layer needs, in which order they come with the least to throw away, and how much that is. An estimate: the slicer also fills small gaps, prints
//! supports and a tower, and takes thinner layers where somebody set them.
use crate::stands::{Mesh, Part, meshes};

/// The most filaments a print can have here.
pub const MOST: usize = 32;

/// What is painted with one filament, or the body of a part (the filament it has inside).
pub struct Paint<'a> { pub slot: u32, pub mesh: Mesh<'a>, /** the whole part is made of it: it is in every layer from its lowest to its highest point */ pub body: bool, /** of a body: only between these heights, when the second is larger */ pub span: (f64, f64) }

/// The layers of the print: the tops, in mm, from the lowest on. `top`, `bottom`: how many closed layers a surface has above and below; paint on a level
/// surface goes through as many.
pub struct Layers<'a> { pub tops: &'a [f64], pub top: usize, pub bottom: usize }

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Changes {
    pub changes: u32,
    /// layers with more than one filament: a tower needs something in each of them, and in those below
    pub mixed: u32,
    /// the highest layer with a change, from 1
    pub highest: u32,
    /// what is thrown away for the changes, in mm³
    pub purge: f64,
}

/// which filaments each layer needs, a bit for each
pub fn needed(paint: &[Paint], l: &Layers) -> Vec<u32> {
    let n = l.tops.len(); let mut out = vec![0u32; n]; if n == 0 { return out }
    // the layer that a height is printed in
    let at = |z: f64| l.tops.partition_point(|t| *t < z - 1e-4).min(n - 1);
    for p in paint.iter().filter(|p| (p.slot as usize) < MOST) {
        let mut turn = vec![0i32; n + 1]; let (mut low, mut high) = (f64::MAX, f64::MIN);
        for t in p.mesh.triangles() {
            let [Some(a), Some(b), Some(c)] = t.map(|i| p.mesh.at(i)) else { continue }; if !(a[2] + b[2] + c[2]).is_finite() { continue }
            let (z0, z1) = (a[2].min(b[2]).min(c[2]), a[2].max(b[2]).max(c[2])); if z1 < 0. || z0 > l.tops[n - 1] + 1. { continue }
            if p.body { low = low.min(z0); high = high.max(z1); continue }
            let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
            let nz = u[0] * v[1] - u[1] * v[0]; let size = ((u[1] * v[2] - u[2] * v[1]).powi(2) + (u[2] * v[0] - u[0] * v[2]).powi(2) + nz * nz).sqrt(); if size <= 1e-12 { continue }
            // upright: the layers it stands in. Level: the closed layers under it, or above it
            let (mut from, mut to) = (at(z0 + 1e-3), at(z1 - 1e-3)); if to < from { from = to }
            if nz > 0.7 * size { from = from.min((to + 1).saturating_sub(l.top.max(1))) } else if nz < -0.7 * size { to = to.max((from + l.bottom.max(1) - 1).min(n - 1)) }
            turn[from] += 1; turn[to + 1] -= 1;
        }
        if p.body {
            if p.span.1 > p.span.0 { low = low.max(p.span.0); high = high.min(p.span.1) }
            if high - low <= 1e-3 { continue }
            let (mut from, mut to) = (at(low + 1e-3), at(high - 1e-3));
            // at a height where the filament changes the slicer begins a new layer: none has both, and the one that is cut belongs to where its middle is
            let middle = |i: usize| (l.tops[i] + if i > 0 { l.tops[i - 1] } else { 0. }) / 2.;
            if p.span.1 > p.span.0 { if low == p.span.0 && middle(from) < low { from += 1 } if high == p.span.1 && middle(to) >= high { if to == 0 { continue } to -= 1 } }
            if from > to { continue }
            turn[from] += 1; turn[to + 1] -= 1
        }
        let mut on = 0; for (o, t) in out.iter_mut().zip(&turn) { on += t; if on > 0 { *o |= 1 << p.slot } }
    }
    out
}

/// `purge[from * slots + to]` in mm³. The order in each layer is the one with the least to throw away, as the slicer chooses it.
pub fn changes(needed: &[u32], purge: &[f64], slots: usize) -> Changes {
    let cost = |a: usize, b: usize| purge.get(a * slots + b).copied().filter(|v| v.is_finite() && *v >= 0.).unwrap_or(0.);
    let mut r = Changes::default();
    // for each filament the print can end a layer with: (changes, purged) so far
    let mut ends: Vec<(usize, u32, f64)> = vec![];
    for (i, set) in needed.iter().enumerate() {
        let here: Vec<usize> = (0..MOST.min(slots.max(1))).filter(|s| set >> s & 1 == 1).collect(); if here.is_empty() { continue }
        if here.len() > 1 { r.mixed += 1; r.highest = i as u32 + 1 } else if !ends.is_empty() && ends.iter().all(|e| e.0 != here[0]) { r.highest = i as u32 + 1 }
        let mut new: Vec<(usize, u32, f64)> = vec![];
        for last in &here {
            // begin with each that is here (the last one only when it is alone), then always the cheapest next, and `last` at the end
            let mut best: Option<(u32, f64)> = None;
            for first in here.iter().filter(|f| here.len() == 1 || *f != last) {
                let (mut now, mut n, mut sum) = (*first, 0u32, 0.); let mut left: Vec<usize> = here.iter().copied().filter(|x| x != first && x != last).collect();
                while !left.is_empty() { let k = (0..left.len()).min_by(|a, b| cost(now, left[*a]).total_cmp(&cost(now, left[*b]))).unwrap_or(0); let x = left.swap_remove(k); sum += cost(now, x); n += 1; now = x }
                if now != *last { sum += cost(now, *last); n += 1 }
                let before = ends.iter().map(|(e, c, v)| if e == first { (*c, *v) } else { (c + 1, v + cost(*e, *first)) }).min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0))).unwrap_or((0, 0.));
                let all = (before.0 + n, before.1 + sum); if best.is_none_or(|b| all.1 < b.1 - 1e-9 || (all.1 - b.1).abs() <= 1e-9 && all.0 < b.0) { best = Some(all) }
            }
            if let Some((c, v)) = best { new.push((*last, c, v)) }
        }
        ends = new;
    }
    if let Some((_, c, v)) = ends.into_iter().min_by(|a, b| a.2.total_cmp(&b.2).then(a.1.cmp(&b.1))) { r.changes = c; r.purge = v }
    r
}

/// Can the same be had with one change at a height? Every level area above it is painted with one filament and nothing below it is: the height, and the
/// filament. Letters on a sign: their tops are painted, and the ground around them is the highest area that is not.
pub fn one_height(paint: &[Paint]) -> Option<(f64, u32)> {
    let slot = paint.iter().find(|p| !p.body)?.slot; if paint.iter().any(|p| !p.body && p.slot != slot || p.body && p.slot == slot) { return None }
    let (mut low, mut painted) = (f64::MAX, f64::MAX); let mut tops: std::collections::BTreeMap<i64, f64> = std::collections::BTreeMap::new();   // what looks up, by its height in 1/20 mm: all of it less what is painted
    for p in paint { for t in p.mesh.triangles() {
        let [Some(a), Some(b), Some(c)] = t.map(|i| p.mesh.at(i)) else { continue }; if !(a[2] + b[2] + c[2]).is_finite() { continue }
        let (u, v) = ([0, 1, 2].map(|i| b[i] - a[i]), [0, 1, 2].map(|i| c[i] - a[i])); let nz = u[0] * v[1] - u[1] * v[0]; let size = ((u[1] * v[2] - u[2] * v[1]).powi(2) + (u[2] * v[0] - u[0] * v[2]).powi(2) + nz * nz).sqrt(); if size < 1e-9 { continue }
        if !p.body { low = low.min(a[2]).min(b[2]).min(c[2]) }
        if nz > 0.5 * size && !p.body { painted = painted.min(a[2].max(b[2]).max(c[2])) }
        if nz > 0.5 * size { *tops.entry((a[2].max(b[2]).max(c[2]) * 20.).round() as i64).or_default() += if p.body { size / 2. } else { -size / 2. } }
    } }
    // the highest one that is not painted: everything painted has to be above it. A square millimeter is no area
    let (z, _) = tops.iter().rev().find(|(_, a)| **a > 1.)?; let z = *z as f64 / 20.;
    // and what looks up lies higher than that: another letter that nobody painted may stand just as high
    (z >= 0.3 && low >= z - 0.03 && painted > z + 0.05 && painted < f64::MAX).then_some((z, slot))
}

// ---- for the engine ----------------------------------------------------------------------------------------------------------

/// What is painted, one after the other; `body` is 0 or 1.
#[repr(C)]
pub struct PaintC { slot: u32, body: u32, from: f64, to: f64, part: Part }

/// # Safety
/// `paint` holds `n` whose parts hold what their numbers say, `tops` holds `layers`, `purge` holds `slots` * `slots`. `height` and `slot` may be null; they are
/// set when one change at a height does the same (else the height is 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn changes_of(paint: *const PaintC, n: usize, tops: *const f64, layers: usize, top: usize, bottom: usize, purge: *const f64, slots: usize, height: *mut f64, slot: *mut u32) -> Changes {
    if paint.is_null() || tops.is_null() || purge.is_null() || slots > MOST { return Changes::default() }
    // SAFETY: the caller promises it
    let (l, tops, purge) = unsafe { (std::slice::from_raw_parts(paint, n), std::slice::from_raw_parts(tops, layers), std::slice::from_raw_parts(purge, slots * slots)) };
    let all: Vec<Paint> = l.iter().flat_map(|p| unsafe { meshes(&p.part, 1) }.into_iter().map(|mesh| Paint { slot: p.slot, mesh, body: p.body != 0, span: (p.from, p.to) })).collect();
    let one = one_height(&all); if !height.is_null() && !slot.is_null() { unsafe { *height = one.map_or(0., |o| o.0); *slot = one.map_or(0, |o| o.1) } }
    changes(&needed(&all, &Layers { tops, top, bottom }), purge, slots)
}
