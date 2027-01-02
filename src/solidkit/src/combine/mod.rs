//! Joining, cutting, intersecting and splitting solids.

pub(crate) mod meet;
pub(crate) mod weave;

use crate::body::{Body, GRAIN, Solid};
use crate::error::{Error, ErrorKind, Result};
use crate::geom::{Frame, Transform, Vec3, vec3};
use crate::job::{Job, Stage};
use crate::make;
use crate::specks::without_new_flats;
use crate::surface::Surface;
use crate::verify::{Part, Question};
use meet::Meeting;
use rayon::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Join,
    /// The first without the second.
    Cut,
    Common,
}

/// What an operation did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Changed,
    /// The result is the first solid as it was: the cut missed, or the joined part was inside already.
    Nothing,
    /// Nothing is left.
    Empty,
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub solid: Solid,
    pub effect: Effect,
}

impl Outcome {
    fn of(solid: Solid, before: &Solid) -> Outcome {
        let effect = if solid.is_empty() {
            Effect::Empty
        } else if solid.is_same(before) {
            Effect::Nothing
        } else {
            Effect::Changed
        };
        Outcome { solid, effect }
    }
}

pub fn join(a: &Solid, b: &Solid, job: &Job) -> Result<Outcome> {
    combine(a, b, Op::Join, job)
}
pub fn cut(a: &Solid, b: &Solid, job: &Job) -> Result<Outcome> {
    combine(a, b, Op::Cut, job)
}
pub fn common(a: &Solid, b: &Solid, job: &Job) -> Result<Outcome> {
    combine(a, b, Op::Common, job)
}

pub fn combine(a: &Solid, b: &Solid, op: Op, job: &Job) -> Result<Outcome> {
    combined(a, b, op, true, job)
}

/// `look`: ask at the end whether the result can be right. Shells on the way from a file to a solid can still be there twice, which
/// would seem wrong; opening asks at its own end.
pub(crate) fn combined(a: &Solid, b: &Solid, op: Op, look: bool, job: &Job) -> Result<Outcome> {
    job.stage(Stage::Combining, 0.0);
    job.check()?;
    if a.is_empty() || b.is_empty() {
        let solid = match op {
            Op::Join if a.is_empty() => b.clone(),
            Op::Common => Solid::empty(),
            _ => a.clone(),
        };
        return Ok(Outcome::of(solid, a));
    }
    if a.is_same(b) {
        return Ok(Outcome::of(if op == Op::Cut { Solid::empty() } else { a.clone() }, a));
    }
    let solid = persist(a, b, op, look, job)?;
    // On the way from a file to a solid that would come too early: shells that nearly lie on each other are still there.
    let solid = if look { without_new_flats(solid, &[a, b]) } else { solid };
    job.stage(Stage::Done, 1.0);
    Ok(Outcome::of(solid, a))
}

const WRONG: &str = "this did not come out right: it is not what the two solids make";

/// The first attempt nearly always does it. Where faces nearly lie on each other, it can leave a wall without thickness or, in
/// theory, fail; then the others look at the problem in a different way: the other solid is grown, or more is drawn together.
/// The solid says whether it is free of such walls.
fn persist(a: &Solid, b: &Solid, op: Op, look: bool, job: &Job) -> Result<Solid> {
    let mut last = Err(Error::internal("no attempt"));
    for (swap, wider) in [(false, 1.0), (true, 1.0), (false, 4.0), (true, 16.0)] {
        match attempt(a, b, op, swap, wider, look, job) {
            Err(e) if e.kind == ErrorKind::Internal => last = last.or(Err(e)),
            Err(e) => return Err(e),
            Ok((s, true)) => return Ok(s),
            Ok((s, false)) => last = last.or(Ok(s)),
        }
    }
    if let (Ok(s), true) = (&last, look) {
        // About once in a million: a film between two walls that are nearly the same. Then the way for files that run through
        // themselves can still help.
        let tol = 16.0 * tolerance(a.body(), b.body());
        if let Some(new) = crate::open::shells::without_film(s, job)?
            && wrong_place(a.body(), b.body(), op, tol, &new).is_none()
        {
            return Ok(new);
        }
    }
    // What the second look found is no fault of the program to be reported, but a no with a place: the solids can have been odd.
    last.map_err(|e| Error { kind: if e.detail == WRONG { ErrorKind::NotPossible } else { e.kind }, ..e })
}

fn attempt(a: &Solid, b: &Solid, op: Op, swap: bool, wider: f64, look: bool, job: &Job) -> Result<(Solid, bool)> {
    let (x, y) = (a.body(), b.body());
    let tol = tolerance(x, y) * wider;
    // The smaller one is grown or shrunk; for a cut that means: shrink the part or grow the cutter.
    let moved = ((job.first_is_larger() || x.tri.len() > y.tri.len()) != swap) as usize;
    let grow = match op {
        Op::Join => 1.0,
        Op::Cut => [-1.0, 1.0][moved],
        Op::Common => -1.0,
    };
    crate::watch::lap("");
    let m = Meeting::new(x, y, moved, grow, tol / 16.0, job)?;
    let (s, clean) = finished(&m, op, tol, a, look, job)?;
    // Only a second attempt knows that something is near which the first one could not do; it is looked at as a whole.
    let again = swap || wider > 1.0;
    let clean = clean && !(again && s.body().runs_into_itself(&(0..s.body().tri.len() as u32).collect::<Vec<_>>()));
    Ok((s, clean))
}

/// The result, and whether it is free of walls without thickness.
fn finished(m: &Meeting, op: Op, tol: f64, a: &Solid, look: bool, job: &Job) -> Result<(Solid, bool)> {
    let s = made(weave::weave(m, op, tol, job)?, a)?;
    if look && !job.is_quick() && let Some(p) = wrong_place(m.solids[0], m.solids[1], op, tol, &s) {
        return Err(Error::internal(WRONG).at(p));
    }
    crate::watch::lap("second look");
    let clean = m.touching.is_empty() || job.is_quick() || s.is_same(a) || !s.body().has_contacts(&m.touching, 2.0 * tol);
    Ok((s, clean))
}

/// Asks a few rays whether the result is the one of this operation, and whether its volume can be right.
fn wrong_place(a: &Body, b: &Body, op: Op, tol: f64, s: &Solid) -> Option<Vec3> {
    let (v, w, r) = (a.mass().volume, b.mass().volume, s.volume());
    let (least, most) = match op {
        Op::Join => (v.max(w), v + w),
        Op::Cut => (v - w, v),
        Op::Common => (0.0, v.min(w)),
    };
    let slack = 8.0 * tol * (a.mass().area + b.mass().area) + 1e-9 * (v + w);
    crate::watch::lap("look: volumes");
    let shared = a.bounds.0.shared(&b.bounds.0);
    if r < least - slack || r > most + slack {
        return Some(shared.center());
    }
    let parts = [Part::of(a), Part::of(b)];
    let want: &(dyn Fn(&[i32]) -> bool + Sync) = match op {
        Op::Join => &|w| w[0] > 0 || w[1] > 0,
        Op::Cut => &|w| w[0] > 0 && w[1] < 1,
        Op::Common => &|w| w[0] > 0 && w[1] > 0,
    };
    Question { parts: &parts, want, slack: 8.0 * tol }.place(s.body(), &shared, 6, 2)
}

fn made(raw: Option<crate::body::Raw>, a: &Solid) -> Result<Solid> {
    let s = match raw {
        None => return Ok(a.clone()),
        Some(raw) => Solid::from_raw(raw)?,
    };
    crate::watch::lap("proof");
    let s = without_crumbs(s, 0.5);
    crate::watch::lap("crumbs");
    s
}

/// Where surfaces nearly lie on each other, flakes thinner than the tolerance can come off, inside out as well. Nobody asked
/// for those.
pub(crate) fn without_crumbs(s: Solid, thin: f64) -> Result<Solid> {
    let b = s.body();
    match crumbs(b, thin) {
        None => Ok(s),
        Some(crumb) if !crumb.contains(&false) => Ok(Solid::empty()),
        Some(crumb) => Solid::from_raw(b.part(|v| !crumb[v as usize])),
    }
}

/// The corners of such flakes, if there are any. `thin`: of the tolerance; a plate twice as thick as that is one.
pub(crate) fn crumbs(b: &Body, thin: f64) -> Option<Vec<bool>> {
    let (shell, n) = b.shells();
    let n = *n;
    if n < 2 {
        let all = b.mass();
        return (all.volume.abs() <= thin * b.tol() * all.area).then(|| vec![true; b.pos.len()]);
    }
    // Seen from a corner of its own: a flake is much smaller than the rounding errors of a distant view.
    let mut own: Vec<Option<Vec3>> = vec![None; n];
    let mut size = vec![(0.0, 0.0); n];
    for (t, c) in b.tri.iter().enumerate() {
        let k = shell[c[0] as usize] as usize;
        let [p, q, r] = b.corners(t as u32);
        let from = *own[k].get_or_insert(p);
        let [p, q, r] = [p - from, q - from, r - from];
        let x = &mut size[k];
        *x = (x.0 + p.dot(q.cross(r)) / 6.0, x.1 + (q - p).cross(r - p).length() / 2.0);
    }
    // The volume of a plate is its thickness times half of its surface.
    let flake: Vec<bool> = size.iter().map(|&(volume, area): &(f64, f64)| volume.abs() <= thin * b.tol() * area).collect();
    flake.contains(&true).then(|| shell.iter().map(|&k| flake[k as usize]).collect())
}

/// See `Solid::tolerance`; for two solids the larger one, and never less than both together need.
fn tolerance(a: &Body, b: &Body) -> f64 {
    let reach = a.bounds.0.reach().max(b.bounds.0.reach());
    a.grain.max(b.grain).max(reach * GRAIN)
}

/// Joins any number of solids. The first one that has a face gives it its name.
pub fn join_all(list: &[Solid], job: &Job) -> Result<Outcome> {
    joined(list, true, job)
}

pub(crate) fn joined(list: &[Solid], look: bool, job: &Job) -> Result<Outcome> {
    let Some(first) = list.first() else { return Ok(Outcome::of(Solid::empty(), &Solid::empty())) };
    // In pairs, then pairs of pairs: every triangle is copied only a few times.
    let mut now = if job.is_quick() && list.len() > 2 { side_by_side(list)? } else { list.to_vec() };
    while now.len() > 1 {
        let pair = |c: &[Solid]| {
            if c.len() == 2 { combined(&c[0], &c[1], Op::Join, look, job).map(|o| o.solid) } else { Ok(c[0].clone()) }
        };
        now = if now.len() < 4 {
            now.chunks(2).map(pair).collect::<Result<_>>()?
        } else {
            now.par_chunks(2).map(pair).collect::<Result<_>>()?
        };
    }
    Ok(Outcome::of(now.swap_remove(0), first))
}

/// Those that touch no other one (by their boxes) as one solid, and the others as they are.
fn side_by_side(list: &[Solid]) -> Result<Vec<Solid>> {
    let boxes: Vec<_> = list.iter().map(|s| s.bounds().grown(8.0 * s.tolerance())).collect();
    let alone = |i: usize| !list[i].is_empty() && !boxes.iter().enumerate().any(|(j, b)| j != i && b.touches(&boxes[i]));
    let (one, mut rest): (Vec<_>, Vec<_>) = list.iter().enumerate().partition(|(i, _)| alone(*i));
    if one.len() < 2 {
        return Ok(list.to_vec());
    }
    let mut all = crate::body::Raw { twin: Vec::new(), ..Default::default() };
    for (_, s) in &one {
        let b = s.body();
        let (corner, side, patch) = (all.pos.len() as u32, all.twin.len() as u32, all.patches.len() as u32);
        all.pos.extend(&b.pos);
        all.tri.extend(b.tri.iter().map(|t| t.map(|v| v + corner)));
        all.twin.extend(b.twin.iter().map(|h| h + side));
        all.patch.extend(b.patch.iter().map(|p| p + patch));
        all.patches.extend(b.patches.iter().cloned());
        all.grain = all.grain.max(b.grain);
    }
    all.proven = all.pos.len() as u32;
    let first = one[0].0;
    // (the first one stays first: it gives its name to a face that has several)
    rest.insert(rest.partition_point(|r| r.0 < first), (first, &list[first]));
    let all = Solid::from_raw(all)?;
    Ok(rest.into_iter().map(|(i, s)| if i == first { all.clone() } else { s.clone() }).collect())
}

/// Cuts all others out of the first.
pub fn cut_all(a: &Solid, cutters: &[Solid], job: &Job) -> Result<Outcome> {
    let near: Vec<Solid> = cutters.iter().filter(|c| c.bounds().touches(&a.bounds())).cloned().collect();
    if near.is_empty() {
        return Ok(Outcome::of(a.clone(), a));
    }
    cut(a, &join_all(&near, job)?.solid, job)
}

/// `a` without `b`, and what both share. Both parts fit together exactly.
pub fn split(a: &Solid, b: &Solid, job: &Job) -> Result<(Outcome, Outcome)> {
    if !a.is_empty() && !b.is_empty() && !a.is_same(b) {
        job.stage(Stage::Combining, 0.0);
        let (x, y) = (a.body(), b.body());
        let tol = tolerance(x, y);
        let m = Meeting::new(x, y, 0, -1.0, tol / 16.0, job)?;
        let two = |op| finished(&m, op, tol, a, true, job);
        match (two(Op::Cut), two(Op::Common)) {
            (Ok((p, true)), Ok((q, true))) => return Ok((Outcome::of(p, a), Outcome::of(q, a))),
            (Err(e), _) | (_, Err(e)) if e.kind != ErrorKind::Internal => return Err(e),
            _ => {}
        }
    }
    Ok((cut(a, b, job)?, common(a, b, job)?))
}

/// The part above a plane (on the side of its normal) and the part below. The new faces have the given step and role 0.
pub fn split_by_plane(a: &Solid, point: Vec3, normal: Vec3, step: u32, job: &Job) -> Result<(Outcome, Outcome)> {
    let n = normal.unit();
    if !point.is_finite() || n == Vec3::ZERO || !normal.is_finite() {
        return Err(Error::bad("the plane has no direction"));
    }
    let b = a.bounds();
    let mid = b.center();
    let high = (mid - point).dot(n);
    let r = b.size().length() * 0.5;
    if a.is_empty() || high >= r {
        return Ok((Outcome::of(a.clone(), a), Outcome::of(Solid::empty(), a)));
    }
    if high <= -r {
        return Ok((Outcome::of(Solid::empty(), a), Outcome::of(a.clone(), a)));
    }
    // A box that holds everything below the plane; its top lies in the plane.
    let f = Frame::along(mid - n * high, n);
    let s = 2.5 * r;
    let place = Transform::from_frame(&Frame { origin: f.to_world(vec3(-0.5 * s, -0.5 * s, -s)), ..f });
    let mut below = make::cuboid(Vec3::splat(s), step)?.transformed(&place)?.body().raw();
    below.patches.rotate_left(1);
    below.patch.iter_mut().for_each(|p| *p = (*p + 5) % 6);
    for (i, p) in below.patches.iter_mut().enumerate() {
        p.origin.role = i as u32;
    }
    below.patches[0].surface = Surface::Plane { origin: point, normal: n };
    split(a, &Solid::from_raw(below)?, job)
}

impl Solid {
    /// The separate bodies, each with its cavities, largest first.
    pub fn pieces(&self) -> Vec<Solid> {
        let b = self.body();
        let (shell, n) = b.shells();
        let n = *n;
        if n <= 1 {
            return if n == 0 { Vec::new() } else { vec![self.clone()] };
        }
        let mut volume = vec![0.0; n];
        let mut some = vec![Vec3::ZERO; n];
        let mid = b.bounds.0.center();
        for (t, c) in b.tri.iter().enumerate() {
            let [p, q, r] = b.corners(t as u32).map(|p| p - mid);
            volume[shell[c[0] as usize] as usize] += p.dot(q.cross(r));
            some[shell[c[0] as usize] as usize] = b.pos[c[0] as usize];
        }
        let mut outer: Vec<usize> = (0..n).filter(|&s| volume[s] > 0.0).collect();
        outer.sort_by(|&x, &y| volume[y].total_cmp(&volume[x]).then(x.cmp(&y)));
        let bodies: Vec<Solid> =
            outer.iter().filter_map(|&s| Solid::from_raw(b.part(|v| shell[v as usize] as usize == s)).ok()).collect();
        // A cavity belongs to the smallest body around it.
        let mut home: Vec<Option<usize>> = vec![None; n];
        for (k, &s) in outer.iter().enumerate() {
            home[s] = Some(k);
        }
        for s in (0..n).filter(|&s| volume[s] <= 0.0) {
            home[s] = Some(bodies.iter().rposition(|o| o.body().winding(some[s]) > 0).unwrap_or(0));
        }
        let make = |k: usize| {
            if home.iter().filter(|h| **h == Some(k)).count() == 1 {
                return bodies[k].clone();
            }
            Solid::from_raw(b.part(|v| home[shell[v as usize] as usize] == Some(k))).unwrap_or_else(|_| bodies[k].clone())
        };
        let mut all: Vec<Solid> = (0..bodies.len()).map(make).collect();
        all.sort_by(|x, y| y.volume().total_cmp(&x.volume()));
        all
    }
}
