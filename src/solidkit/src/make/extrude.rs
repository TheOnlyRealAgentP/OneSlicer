//! An area pulled upward, with taper and twist.

use super::Detail;
use super::region::{Clean, Region, left_of, lift, meet};
use super::shapes::Builder;
use crate::body::{Patch, Solid};
use crate::curve::{Curve2, arc_steps};
use crate::error::{Error, ErrorKind, Result};
use crate::geom::{Frame, Vec2, Vec3, vec2, vec3};
use crate::job::{Job, Stage};
use crate::surface::{Extruded, Surface};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extrude {
    pub height: f64,
    /// How far the sides lean inward, in degrees. Negative: outward.
    pub taper: f64,
    /// Turn from start to end around the origin of the region, in degrees.
    pub twist: f64,
}

impl Extrude {
    pub fn straight(height: f64) -> Extrude {
        Extrude { height, taper: 0.0, twist: 0.0 }
    }
}

/// Patches for the curves of an outline. Neighbors on one surface (two halves of a circle, a line drawn in two pieces) become
/// one patch that knows all names.
pub(super) fn patches(
    b: &mut Builder,
    clean: &Clean,
    step: u32,
    surface: impl Fn(&Curve2) -> Option<Surface>,
    size: f64,
) -> Vec<u32> {
    let list: Vec<Option<Surface>> = clean.curves.iter().map(|c| surface(&c.0)).collect();
    let mut group = crate::par::Groups::new(list.len());
    for p in &clean.pieces {
        let (i, j) = (p.curve, clean.pieces[p.next as usize].curve);
        if i != j
            && let (Some(x), Some(y)) = (&list[i as usize], &list[j as usize])
        {
            let near = lift(clean.pieces[p.next as usize].at, 0.0);
            // A plane that comes back (the end of a thin wall) is not the same: `same` looks at its normal.
            if x.same(y, near, size, size * crate::GRAIN * 0.01)
                || clean.curves[i as usize].1 == clean.curves[j as usize].1 && x == y
            {
                group.join(i, j);
            }
        }
    }
    let mut number = vec![u32::MAX; list.len()];
    for i in 0..list.len() {
        let l = group.find(i as u32) as usize;
        let role = clean.curves[i].1;
        if number[l] == u32::MAX {
            b.raw.patches.push(Patch::new(step, role, list[i].clone().unwrap_or(Surface::Free)));
            number[l] = b.raw.patches.len() as u32 - 1;
        }
        let p = &mut b.raw.patches[number[l] as usize];
        let o = crate::body::Origin { step, role };
        if p.origin != o && !p.also.contains(&o) {
            p.also.push(o);
        }
        number[i] = number[l];
    }
    number
}

/// The outline at some height: where its corners are. When a corner moves inward along a curve, it passes the points into which
/// that curve was cut; those fall together with it. `same[i]` is the corner that i has become, or i itself.
struct Ring {
    at: Vec<Vec2>,
    same: Vec<u32>,
}

/// The outline moved inward by `by`, each corner staying on both curves it belongs to. `None` if a curve has vanished.
fn inward(c: &Clean, by: f64) -> Option<Ring> {
    let n = c.pieces.len();
    if by == 0.0 {
        return Some(Ring { at: c.pieces.iter().map(|p| p.at).collect(), same: (0..n as u32).collect() });
    }
    let joint = |i: usize| c.pieces[c.pieces[i].prev as usize].curve != c.pieces[i].curve;
    let at: Vec<Vec2> = c
        .pieces
        .iter()
        .map(|p| {
            let (x, y) = (&c.curves[c.pieces[p.prev as usize].curve as usize].0, &c.curves[p.curve as usize].0);
            let (n, m) = (left_of(x, 0.0, p.at).1, left_of(y, 0.0, p.at).1);
            if n.cross(m).abs() < 1e-5 { p.at + (n + m).unit() * by } else { meet(x, y, by, p.at) }
        })
        .collect();
    let mut ring = Ring { at, same: (0..n as u32).collect() };
    for i in (0..n).filter(|&i| joint(i)) {
        let curve = &c.curves[c.pieces[i].curve as usize].0;
        // From this joint to the next one along the curve.
        let mut inner = Vec::new();
        let mut k = c.pieces[i].next as usize;
        while !joint(k) && k != i {
            inner.push(k);
            k = c.pieces[k].next as usize;
        }
        let (from, to) = (curve.closest(ring.at[i]), curve.closest(ring.at[k]));
        if from >= to {
            return None;
        }
        for v in inner {
            let t = curve.closest(c.pieces[v].at);
            let end = if t <= from + 1e-9 {
                i
            } else if t >= to - 1e-9 {
                k
            } else {
                continue;
            };
            ring.same[v] = end as u32;
            ring.at[v] = ring.at[end];
        }
    }
    Some(ring)
}

/// The end of a tapered body: its outline and triangles, or a tip.
enum End {
    Flat(Ring, Vec<[u32; 3]>),
    Tip(Vec2),
}

/// `None` if the outline would run into itself.
fn end(c: &Clean, by: f64, tol: f64) -> Option<End> {
    let loose: Vec<Vec2> = c
        .pieces
        .iter()
        .map(|p| {
            let (x, y) = (&c.curves[c.pieces[p.prev as usize].curve as usize].0, &c.curves[p.curve as usize].0);
            let (n, m) = (left_of(x, 0.0, p.at).1, left_of(y, 0.0, p.at).1);
            if n.cross(m).abs() < 1e-5 { p.at + (n + m).unit() * by } else { meet(x, y, by, p.at) }
        })
        .collect();
    let far = loose.iter().fold(0.0f64, |m, p| m.max((*p - loose[0]).length()));
    if by > 0.0 && far < 16.0 * tol {
        let mid = loose.iter().fold(Vec2::ZERO, |s, &p| s + p) * (1.0 / loose.len() as f64);
        // One loop only: several cannot share a tip.
        return c.is_one_loop().then_some(End::Tip(mid));
    }
    let r = inward(c, by)?;
    // The outline without the pieces that have vanished.
    let mut number = vec![u32::MAX; c.pieces.len()];
    let mut left: Vec<u32> = Vec::new();
    for (i, p) in c.pieces.iter().enumerate() {
        let n = p.next as usize;
        if r.same[i] == r.same[n] {
            continue;
        }
        if (r.at[n] - r.at[i]).dot(c.pieces[n].at - p.at) <= 0.0 {
            return None;
        }
        number[r.same[i] as usize] = left.len() as u32;
        left.push(r.same[i]);
    }
    let mut small = Clean {
        curves: Vec::new(),
        tris: Vec::new(),
        pieces: vec![super::region::Piece { at: Vec2::ZERO, curve: 0, next: 0, prev: 0 }; left.len()],
    };
    for (i, p) in c.pieces.iter().enumerate() {
        let (a, b) = (number[r.same[i] as usize], number[r.same[p.next as usize] as usize]);
        if a != b {
            small.pieces[a as usize].next = b;
            small.pieces[b as usize].prev = a;
        }
    }
    let at: Vec<Vec2> = left.iter().map(|&i| r.at[i as usize]).collect();
    let tris = small.fill(&at, tol)?;
    Some(End::Flat(r, tris.iter().map(|t| t.map(|i| left[i as usize])).collect()))
}

impl Clean {
    fn is_one_loop(&self) -> bool {
        let mut n = 1;
        let mut p = self.pieces[0].next;
        while p != 0 {
            p = self.pieces[p as usize].next;
            n += 1;
        }
        n == self.pieces.len()
    }
}

/// Roles: 0 start (z = 0), 1 end, then the names of the segments.
pub fn extrude(region: &Region, how: &Extrude, detail: Detail, step: u32, job: &Job) -> Result<Solid> {
    let mut fine = detail;
    for _ in 0..3 {
        let s = extrude_once(region, how, fine, step, job)?;
        // Where a line and a curve part at a very small angle, coarse triangles of leaning sides can run into each other.
        if how.taper == 0.0 || s.body().running_into(&(0..s.triangles().len() as u32).collect::<Vec<_>>()).is_empty() {
            return Ok(s);
        }
        job.check()?;
        if s.triangles().len() > 100_000 {
            break;
        }
        fine = Detail { height: fine.height * 0.2, angle: fine.angle * 0.5 };
    }
    Err(Error::new(ErrorKind::NotPossible, "the leaning sides run into each other"))
}

fn extrude_once(region: &Region, how: &Extrude, detail: Detail, step: u32, job: &Job) -> Result<Solid> {
    job.stage(Stage::Making, 0.0);
    let Extrude { height, taper, twist } = *how;
    if !(height > 1e-6 && height <= crate::FARTHEST && taper.abs() < 89.0 && twist.abs() <= 36_000.0) {
        return Err(Error::bad(format!("{how:?}")));
    }
    let mut c = region.clean(detail, height, job)?;
    let reach = c.pieces.iter().fold(height, |r, p| r.max(p.at.x.abs()).max(p.at.y.abs()));
    let tol = reach * crate::GRAIN;
    let lean = if taper == 0.0 { 0.0 } else { libm::tan(taper.to_radians()) };
    let radius = c.pieces.iter().fold(0.0f64, |r, p| r.max(p.at.length()));

    let layers = if twist == 0.0 {
        // Corners between a line and a curve do not move straight while the sides lean. Enough layers to follow them; the
        // way from the middle of a layer to its straight line falls with the square of their number.
        match (inward(&c, lean * height * 0.5), inward(&c, lean * height)) {
            (Some(half), Some(full)) if lean != 0.0 => {
                let off = (0..c.pieces.len()).map(|i| {
                    let straight = (c.pieces[i].at + full.at[i]) * 0.5;
                    if c.pieces[c.pieces[i].prev as usize].curve == c.pieces[i].curve {
                        0.0
                    } else {
                        (half.at[i] - straight).length()
                    }
                });
                (off.fold(0.0, f64::max) / detail.height).sqrt().ceil().clamp(1.0, 200.0) as usize
            }
            _ => 1,
        }
    } else {
        arc_steps(radius.max(1e-3), twist.to_radians(), detail.height, detail.angle).clamp(1, 20_000)
    };
    if twist != 0.0 {
        // A twisted strip is bent in both directions: two triangles miss it by a quarter of length times turn.
        c.divide(4.0 * detail.height * layers as f64 / twist.to_radians().abs(), tol);
    }

    let top = if lean == 0.0 {
        End::Flat(
            Ring { at: c.pieces.iter().map(|p| p.at).collect(), same: (0..c.pieces.len() as u32).collect() },
            c.tris.clone(),
        )
    } else if let Some(e) = end(&c, lean * height, tol) {
        e
    } else {
        // How far would it go?
        let (mut lo, mut hi) = (0.0, taper);
        for _ in 0..24 {
            job.check()?;
            let mid = (lo + hi) * 0.5;
            if end(&c, libm::tan(f64::to_radians(mid)) * height, tol).is_some() { lo = mid } else { hi = mid }
        }
        return Err(Error::new(ErrorKind::DoesNotFit, format!("with {taper} degrees of taper the sides meet")).number(lo));
    };
    let n = c.pieces.len();
    job.triangles(2 * n * layers + 2 * c.tris.len())?;
    job.room(2 * n * layers, 64)?;

    let mut b = Builder::default();
    let plane = |origin: Vec3, normal: Vec3| Surface::Plane { origin, normal };
    b.patch(step, 0, plane(Vec3::ZERO, -Vec3::Z));
    if matches!(top, End::Flat(..)) {
        b.patch(step, 1, plane(vec3(0.0, 0.0, height), Vec3::Z));
    }
    let turn = twist.to_radians() / height;
    let surface = |x: &Curve2| {
        Some(match *x {
            Curve2::Line { a, b } if twist == 0.0 => {
                let out = -(b - a).unit().left();
                plane(lift(a, 0.0), vec3(out.x, out.y, lean).unit())
            }
            Curve2::Arc { center, radius, .. } if twist == 0.0 && lean == 0.0 => {
                Surface::Cylinder { origin: lift(center, 0.0), axis: Vec3::Z, radius }
            }
            Curve2::Arc { center, radius, sweep, .. } if twist == 0.0 => {
                let up = radius / (lean * sweep.signum());
                Surface::Cone {
                    apex: lift(center, up),
                    axis: if up > 0.0 { -Vec3::Z } else { Vec3::Z },
                    half_angle: libm::atan(lean.abs()),
                }
            }
            curve => Surface::Extruded(Arc::new(Extruded { frame: Frame::WORLD, curve, twist: turn, taper: lean })),
        })
    };
    let side = patches(&mut b, &c, step, surface, reach * 2.0);

    // For every layer the number of each corner.
    let mut rows: Vec<Vec<u32>> = Vec::with_capacity(layers + 1);
    for k in 0..=layers {
        let z = if k == layers { height } else { height * k as f64 / layers as f64 };
        let (s, co) = crate::geom::sin_cos_deg(twist * k as f64 / layers as f64);
        let spin = |p: Vec2| lift(vec2(p.x * co - p.y * s, p.x * s + p.y * co), z);
        let between;
        let ring = if k == layers {
            match &top {
                End::Flat(r, _) => r,
                End::Tip(p) => {
                    rows.push(vec![b.corner(spin(*p)); n]);
                    break;
                }
            }
        } else {
            between = inward(&c, if k == 0 { 0.0 } else { lean * z })
                .ok_or_else(|| Error::new(ErrorKind::DoesNotFit, "the outline vanishes on the way"))?;
            &between
        };
        let mut row = vec![u32::MAX; n];
        for i in 0..n {
            if ring.same[i] == i as u32 {
                row[i] = b.corner(spin(ring.at[i]));
            }
        }
        for i in 0..n {
            row[i] = row[ring.same[i] as usize];
        }
        rows.push(row);
        if k % 64 == 0 {
            job.check()?;
        }
    }
    for t in &c.tris {
        b.tri(rows[0][t[2] as usize], rows[0][t[1] as usize], rows[0][t[0] as usize], 0);
    }
    if let End::Flat(_, tris) = &top {
        for t in tris {
            let t = t.map(|i| rows[layers][i as usize]);
            b.tri(t[0], t[1], t[2], 1);
        }
    }
    for w in rows.windows(2) {
        for (i, p) in c.pieces.iter().enumerate() {
            let (i, j, s) = (i, p.next as usize, side[p.curve as usize]);
            match (w[0][i] == w[0][j], w[1][i] == w[1][j]) {
                (true, true) => {}
                (true, false) => b.tri(w[0][i], w[1][j], w[1][i], s),
                (false, true) => b.tri(w[0][i], w[0][j], w[1][i], s),
                _ => b.quad_short(w[0][i], w[0][j], w[1][j], w[1][i], s),
            }
        }
    }
    let s = b.done()?;
    // A curve that grows becomes longer than the one it was cut from.
    let curved = c.curves.iter().any(|x| !matches!(x.0, Curve2::Line { .. }));
    if lean < 0.0 && twist == 0.0 && curved { s.refined(detail, job) } else { Ok(s) }
}
