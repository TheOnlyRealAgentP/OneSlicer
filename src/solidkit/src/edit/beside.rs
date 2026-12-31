//! Pulling a face that runs smoothly into roundings: they come along, and the walls behind them grow longer or shorter.

use super::hollow::{settle, shortest};
use super::remake::Remake;
use crate::body::Solid;
use crate::error::{FaceId, Result};
use crate::geom::{Transform, Vec3};
use crate::job::Job;
use crate::surface::Surface;
use std::collections::HashMap;

/// `None` if there is no rounding beside the face, or if it cannot keep its size (a round end between two parallel walls), or if
/// the moved faces do not fit.
pub(super) fn pull(s: &Solid, face: FaceId, distance: f64, job: &Job) -> Result<Option<Solid>> {
    let f = &s.faces()[face as usize];
    let Surface::Plane { origin, normal } = f.surface else { return Ok(None) };
    let is_smooth =
        |g: FaceId| s.faces()[g as usize].loops.iter().flatten().map(|e| &s.edges()[e.0 as usize]).filter(|e| e.smooth);
    let across = |g: FaceId, e: &crate::Edge| if e.faces[0] == g { e.faces[1] } else { e.faces[0] };
    if is_smooth(face).next().is_none() {
        return Ok(None);
    }
    let b = s.body();
    let face_of = s.face_of_triangle();
    let mut touched = vec![false; b.pos.len()];
    let corners = |g: FaceId| (0..b.tri.len()).filter(move |&t| face_of[t] == g).flat_map(|t| b.tri[t]);
    corners(face).for_each(|v| touched[v as usize] = true);
    // Round faces that can be reached without a kink and touch the face, if only in a corner. (A rounding between two of the walls
    // does not: it only grows longer.)
    let mut all = vec![face];
    let mut i = 0;
    while i < all.len() {
        for e in is_smooth(all[i]) {
            let g = across(all[i], e);
            let round = matches!(
                s.faces()[g as usize].surface,
                Surface::Cylinder { .. } | Surface::Torus { .. } | Surface::Sphere { .. }
            );
            if round && !all.contains(&g) && corners(g).any(|v| touched[v as usize]) {
                all.push(g);
            }
        }
        i += 1;
    }
    if all.len() == 1 {
        return Ok(None);
    }
    // Each rounding moves as a whole: as far as the face in its direction, and along the walls on its other side.
    let outward = |g: FaceId, p: Vec3| super::blend::outward(s, g, p);
    let mut ways: HashMap<FaceId, Vec3> = HashMap::from([(face, normal * distance)]);
    for &g in &all[1..] {
        let mut wants = vec![(distance, normal)];
        for e in is_smooth(g) {
            let h = across(g, e);
            if all.contains(&h) {
                continue;
            }
            for &v in &e.corners {
                let Some(n) = outward(h, b.pos[v as usize]) else { return Ok(None) };
                wants.push((0.0, n));
            }
        }
        let way = shortest(&wants);
        let off = wants.iter().map(|(far, n)| (far - way.dot(*n)).abs()).fold(0.0, f64::max);
        if off > s.tolerance() || way.length() > 20.0 * distance.abs() {
            return Ok(None);
        }
        ways.insert(g, way);
    }
    // The surfaces where they will be.
    let mut r = Remake::new(s);
    for &g in &all {
        let patch = s.faces()[g as usize].patch;
        // Other faces on the same surface stay where they are.
        if s.faces().iter().filter(|x| x.patch == patch).count() != 1 {
            return Ok(None);
        }
        r.surfaces[patch as usize] = if g == face {
            Surface::Plane { origin: origin + normal * distance, normal }
        } else {
            s.faces()[g as usize].surface.transformed(&Transform::moved(ways[&g]))
        };
    }
    let mut list: Vec<u32> = all.iter().flat_map(|&g| corners(g)).collect();
    list.sort_unstable();
    list.dedup();
    let first = b.first_sides();
    for v in list {
        let p = b.pos[v as usize];
        let mut near: Vec<FaceId> = b.fan(first[v as usize]).map(|h| face_of[h as usize / 3]).collect();
        near.sort_unstable();
        near.dedup();
        // How far the corner is beside each surface now (in the middle of a facet), it will be then.
        let gap = |x: &(&Surface, bool), q: Vec3| -> Option<(f64, Vec3)> {
            let on = x.0.project(q)?;
            let n = x.0.normal_at(on)?;
            let n = if x.1 { -n } else { n };
            Some(((q - on).dot(n), n))
        };
        let mut wants = Vec::with_capacity(near.len());
        for &g in &near {
            let x = &s.faces()[g as usize];
            if matches!(x.surface, Surface::Free) {
                return Ok(None);
            }
            let Some((now, _)) = gap(&(&x.surface, x.hollow), p) else { return Ok(None) };
            wants.push(((&r.surfaces[x.patch as usize], x.hollow), now));
        }
        // A corner of a straight rounding moves with it and can slide along it; one of a ring or ball only moves with it.
        let mut steps: Vec<(f64, Vec3)> = Vec::new();
        for g in &near {
            let x = &s.faces()[*g as usize].surface;
            match (ways.get(g), x) {
                (Some(_), Surface::Plane { .. }) => steps.push((distance, normal)),
                (Some(way), Surface::Cylinder { axis, .. }) => {
                    let e = axis.any_normal();
                    steps.extend([e, axis.cross(e)].map(|e| (way.dot(e), e)));
                }
                (Some(way), _) => steps.extend([Vec3::X, Vec3::Y, Vec3::Z].map(|e| (way.dot(e), e))),
                (None, Surface::Plane { normal, .. }) => steps.push((0.0, *normal)),
                _ => {}
            }
        }
        let way = shortest(&steps);
        match settle(p + way, &wants, gap, 0.25 * s.tolerance()) {
            Some(q) if q.distance(p) <= 40.0 * distance.abs() => r.pos[v as usize] = q,
            _ => return Ok(None),
        }
    }
    r.done(job)
}
