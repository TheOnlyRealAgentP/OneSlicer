//! Hollow parts: what is left are the walls.
//!
//! Every closed face gets a slab: the space right inside of it, as deep as the wall is thick. At an inner edge (where a wall
//! meets the floor of a pocket) two slabs leave a gap between them; a wedge fills it up to where the insides of both walls meet.
//! All slabs and wedges together, as far as they lie in the part, are the hollow part. No case has to be told apart: where the
//! part is thinner than two walls the slabs overlap, and it stays solid.
//!
//! In simple parts all insides still fit together after moving. Then they are moved at once, which is quicker and gives the same.
//!
//! The slabs have sides that must never be seen in the result; if one is seen, something was not covered.

use super::blend::{HIDDEN, outward, role};
use super::field::Field;
use super::largest;
use super::remake::Remake;
use crate::body::{Body, Origin, Patch, Solid, next, prev};
use crate::combine::{self, Effect};
use crate::error::{Error, ErrorKind, FaceId, Result};
use crate::geom::Vec3;
use crate::job::{Job, Stage};
use crate::make::shapes::Builder;
use crate::par::{self, Groups};
use crate::surface::Surface;
use crate::topology::Edge;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The role that `hollow` gives to the inside of a wall whose outside has this origin.
pub fn role_inside(outside: Origin) -> u32 {
    role(1, &[outside])
}

/// Takes out the inside of a part and leaves walls of this thickness. The open faces get no wall: through them one can look
/// inside. Without any, a closed cavity remains. What is thinner than two walls stays solid.
///
/// The insides of the walls get `step` and a role that depends only on the outside (`role_inside`). `DoesNotFit` if nothing
/// could be taken out, with the largest thickness in `Place::number`. `NotPossible` with the place where faces of free form are
/// in the way, or corners where the walls do not close.
pub fn hollow(s: &Solid, open: &[FaceId], thickness: f64, step: u32, job: &Job) -> Result<Solid> {
    job.stage(Stage::Making, 0.0);
    open.iter().try_for_each(|&f| super::face_ok(s, f))?;
    if !(thickness > 0.0 && thickness <= crate::FARTHEST) {
        return Err(Error::bad(format!("thickness {thickness}")));
    }
    let mut list = open.to_vec();
    list.sort_unstable();
    list.dedup();
    let least = 256.0 * s.tolerance();
    if thickness < least {
        return Err(Error::new(ErrorKind::DoesNotFit, "too thin for a part of this size").at_faces(list).number(least));
    }
    if s.is_empty() || list.len() == s.faces().len() {
        return Err(Error::new(ErrorKind::NotPossible, "at least one face must stay closed").at_faces(list));
    }
    let free = |x: &(usize, &crate::Face)| matches!(x.1.surface, Surface::Free) && !list.contains(&(x.0 as u32));
    if let Some((_, f)) = s.faces().iter().enumerate().filter(free).max_by(|a, b| a.1.area.total_cmp(&b.1.area)) {
        return by_field(s, &list, thickness, step, role_inside(origin(f)), job);
    }
    let done = largest(thickness, least, |x| {
        let h = Hollow::new(s, &list, x, step);
        let done = match h.all_at_once(job)? {
            Some(done) => done,
            None => h.by_slabs(job)?,
        };
        crate::watch::lap("hollow: sound");
        let done = crate::specks::without_specks(done);
        crate::watch::lap("hollow: specks");
        crate::verify::walls(s, &list, x, &done)
            .map_err(|why| super::not_right(why).at_faces(list.clone()).at(s.bounds().center()))?;
        Ok(done)
    });
    // Where the exact insides do not meet, one of free form still does. It cannot be edited face by face, but it is there.
    let around =
        s.faces().iter().enumerate().filter(|x| !list.contains(&(x.0 as u32))).max_by(|a, b| a.1.area.total_cmp(&b.1.area));
    match (done, around) {
        // Not for walls as thin as foil: that takes long, and nobody can print them.
        (Err(e), Some((_, f))) if e.kind == ErrorKind::NotPossible && Field::is_quick(s, thickness) => {
            by_field(s, &list, thickness, step, role_inside(origin(f)), job).map_err(|new| {
                // A size that would fit says more than that this one does not.
                let better = new.kind == ErrorKind::DoesNotFit && new.place.number.is_some();
                if super::stop(&new) || better { new } else { e }
            })
        }
        (done, _) => done,
    }
}

/// For parts with faces of free form: the insides of all walls are one free form, too.
fn by_field(s: &Solid, open: &[FaceId], thickness: f64, step: u32, role: u32, job: &Job) -> Result<Solid> {
    let made = |thick: f64, quick: bool| -> Result<Option<Solid>> {
        let air = Field::new(s, open, thick, quick, job)?.air(step, role, job)?;
        if air.is_empty() {
            return Ok(None);
        }
        if !open.is_empty() {
            let done = combine::cut(s, &air, job)?.solid;
            // In a part that is hollow already, an opening can only be scratched at its edges: that is no cavity.
            let new = Origin { step, role };
            let inside: f64 = done.faces().iter().filter(|f| origin(f) == new).map(|f| f.area).sum();
            if s.volume() - done.volume() < 0.3 * thick * inside {
                return Ok(None);
            }
            still_open(s, &done, open)?;
            return Ok(Some(done));
        }
        // The air lies within the part, so nothing has to be cut: its surface is added, seen from the other side.
        let (mut raw, more) = (s.body().raw(), air.body().raw());
        let (n, k, p) = (raw.pos.len() as u32, raw.twin.len() as u32, raw.patches.len() as u32);
        raw.pos.extend(more.pos);
        // Turned around, the sides of (a, b, c) are those of (a, c, b) in another order.
        raw.tri.extend(more.tri.iter().map(|t| [t[0] + n, t[2] + n, t[1] + n]));
        raw.twin.extend((0..more.twin.len() as u32).map(|h| k + turned(more.twin[turned(h) as usize])));
        raw.patch.extend(more.patch.iter().map(|x| x + p));
        raw.patches.extend(more.patches.iter().map(Patch::turned));
        raw.proven = n;
        Solid::from_raw(raw).map(Some)
    };
    let first = Field::new(s, open, thickness, false, job)?;
    let deep = first.deepest(job)?;
    let done = match if deep < 0.8 * first.far { Ok(None) } else { made(thickness, false) } {
        Ok(Some(done)) => done,
        Err(e) if e.kind != ErrorKind::DoesNotFit || e.place.number.is_some() => return Err(e),
        other => {
            let e = other.err().unwrap_or_else(|| {
                Error::new(ErrorKind::DoesNotFit, "nothing could be taken out").at_faces(open.iter().copied())
            });
            // With thinner walls there can be room.
            for part in [0.75, 0.5, 0.25] {
                let x = part * deep.min(thickness);
                if x >= 256.0 * s.tolerance() && matches!(made(x, true), Ok(Some(_))) {
                    return Err(e.number(x));
                }
                job.check()?;
            }
            return Err(e);
        }
    };
    job.stage(Stage::Checking, 0.95);
    crate::verify::walls(s, open, thickness, &done)
        .map_err(|why| super::not_right(why).at_faces(open.iter().copied()).at(s.bounds().center()))?;
    Ok(done)
}

/// The same side after corners 1 and 2 of its triangle have changed places.
fn turned(h: u32) -> u32 {
    h - h % 3 + 2 - h % 3
}

/// An opening is one if the face has become smaller.
fn still_open(s: &Solid, done: &Solid, open: &[FaceId]) -> Result<()> {
    for &f in open {
        let face = &s.faces()[f as usize];
        let area = |s: &Solid| s.faces().iter().filter(|g| origin(g) == origin(face)).map(|g| g.area).sum::<f64>();
        let all = area(s);
        if area(done) >= all - s.tolerance() * all.sqrt() {
            return Err(Error::new(ErrorKind::DoesNotFit, "the walls would close an open face").at_faces([f]).at(face.center));
        }
    }
    Ok(())
}

fn origin(f: &crate::Face) -> Origin {
    Origin { step: f.name.step, role: f.name.role }
}

struct Hollow<'a> {
    s: &'a Solid,
    b: &'a Body,
    open: &'a [FaceId],
    thick: f64,
    step: u32,
    /// How far each face moves: 0 or minus the thickness.
    by: Vec<f64>,
}

impl<'a> Hollow<'a> {
    fn new(s: &'a Solid, open: &'a [FaceId], thick: f64, step: u32) -> Hollow<'a> {
        let by = (0..s.faces().len() as u32).map(|f| if open.contains(&f) { 0.0 } else { -thick }).collect();
        Hollow { s, b: s.body(), open, thick, step, by }
    }
    fn face(&self, f: FaceId) -> &'a crate::Face {
        &self.s.faces()[f as usize]
    }
    fn is_open(&self, f: FaceId) -> bool {
        self.by[f as usize] == 0.0
    }
    fn inside_name(&self, f: FaceId) -> Origin {
        let o = origin(self.face(f));
        if self.is_open(f) {
            o
        } else if size_left(self.face(f), -self.thick).is_some_and(|r| r <= 0.0) {
            // Solid up to the axis: there is no inside.
            Origin { step: HIDDEN, role: role_inside(o) }
        } else {
            Origin { step: self.step, role: role_inside(o) }
        }
    }
    fn nothing(&self) -> Error {
        Error::new(ErrorKind::DoesNotFit, "the walls would fill the whole part")
            .at_faces(self.open.iter().copied())
            .at(self.s.bounds().center())
    }

    /// Moves all insides together. `None` if they do not fit together any more, or if there are round faces that could be
    /// turned inside out.
    fn all_at_once(&self, job: &Job) -> Result<Option<Solid>> {
        let (s, b) = (self.s, self.b);
        let small = |(f, by): (&crate::Face, &f64)| *by != 0.0 && size_left(f, *by).is_some_and(|r| r < 0.05 * self.thick);
        if s.faces().iter().zip(&self.by).any(small) {
            return Ok(None);
        }
        let face_of = s.face_of_triangle();
        let first = b.first_sides();
        let places = par::make_slow(b.pos.len(), |v| {
            if job.is_canceled() {
                return None;
            }
            let mut near: Vec<FaceId> = b.fan(first[v]).map(|h| face_of[h as usize / 3]).collect();
            near.sort_unstable();
            near.dedup();
            corner(s, b.pos[v], &near, &self.by)
        });
        job.check()?;
        job.stage(Stage::Making, 0.1);
        crate::watch::lap("hollow: corners");
        if places.iter().any(Option::is_none) {
            return Ok(None);
        }
        // Every face gets a patch of its own.
        let mut raw = b.raw();
        let patch = |f: usize| {
            let name = self.inside_name(f as u32);
            Patch::new(name.step, name.role, offset(&s.faces()[f], self.by[f]))
        };
        raw.patches = (0..s.faces().len()).map(patch).collect();
        raw.patch = face_of.to_vec();
        let start = Solid::from_raw(raw)?;
        crate::watch::lap("hollow: start");
        let mut r = Remake::new(&start);
        r.pos = places.into_iter().flatten().collect();
        let Some(inside) = r.done(job)? else { return Ok(None) };
        job.check()?;
        crate::watch::lap("hollow: remake");
        // Flat faces that look the other way were turned inside out: twice, in a thin bar, which looks sound again.
        let x = inside.body();
        let turned = |t: usize| match &x.patches[x.patch[t] as usize].surface {
            Surface::Plane { normal, .. } => x.cross(t as u32).dot(*normal) <= 0.0,
            _ => false,
        };
        // And all of it has to be as far from the walls as they are thick; a bit less between the facets of round ones.
        let mut turn = 1.0f64;
        for h in 0..b.twin.len() {
            let (t, u) = (h / 3, b.twin[h] as usize / 3);
            if t < u && face_of[t] == face_of[u] && !matches!(self.face(face_of[t]).surface, Surface::Plane { .. }) {
                turn = turn.min(b.cross(t as u32).unit().dot(b.cross(u as u32).unit()));
            }
        }
        let within = turn.max(0.0) * self.thick - 16.0 * s.tolerance();
        let near = |p: Vec3| b.bvh().closest_if(&b.pos, &b.tri, p, within, |t| !self.is_open(face_of[t as usize])).is_some();
        let done = AtomicUsize::new(0);
        let bad = par::which(x.tri.len(), |t| {
            if t % 512 == 0 {
                let part = done.fetch_add(512, Relaxed) as f32 / x.tri.len() as f32;
                job.stage(Stage::Making, 0.2 + 0.7 * part);
            }
            if job.is_canceled() {
                return true;
            }
            let [p, q, r] = x.corners(t as u32);
            turned(t) || near(p) || near((p + q + r) / 3.0) || near((p + q) / 2.0)
        });
        job.check()?;
        crate::watch::lap("hollow: near");
        if !bad.is_empty() {
            return Ok(None);
        }
        let o = combine::cut(s, &inside, job)?;
        crate::watch::lap("hollow: rest of the cut");
        let whole = s.volume() - o.solid.volume() - inside.volume();
        let fits = o.effect == Effect::Changed && whole.abs() <= 16.0 * s.tolerance() * (s.area() + inside.area());
        Ok((fits && super::unsound(&o.solid, self.step, job)?.is_none()).then_some(o.solid))
    }

    /// The part as far as it is covered by slabs and wedges.
    fn by_slabs(&self, job: &Job) -> Result<Solid> {
        let s = self.s;
        let mut last = Error::internal("no attempt");
        // Where an inner edge ends in a corner with many faces, its wedge may have to go on a bit.
        for longer in [false, true] {
            let closed: Vec<FaceId> = (0..s.faces().len() as u32).filter(|&f| !self.is_open(f)).collect();
            let mut list = par::make_slow(closed.len(), |i| self.slab(closed[i]));
            let edges: Vec<&Edge> = s.edges().iter().filter(|e| self.has_gap(e)).collect();
            list.extend(par::make_slow(edges.len(), |i| self.wedge(edges[i], longer)));
            let mut inner: HashMap<u32, usize> = HashMap::new();
            for e in edges.iter().filter(|e| !e.closed) {
                for v in [e.corners[0], e.corners[e.corners.len() - 1]] {
                    *inner.entry(v).or_default() += 1;
                }
            }
            let mut cells: Vec<u32> = inner.into_iter().filter(|x| x.1 == 3).map(|x| x.0).collect();
            let flat = |f: &FaceId| matches!(self.face(*f).surface, Surface::Plane { .. });
            cells.retain(|&v| {
                let f = super::blend::faces_at(s, v);
                f.len() == 3 && f.iter().all(flat)
            });
            cells.sort_unstable();
            list.extend(cells.iter().map(|&v| self.cell(v)));
            let list: Vec<Solid> = list.into_iter().collect::<Result<_>>()?;
            job.check()?;
            let walls = combine::join_all(&list, job)?.solid;
            let o = combine::common(s, &walls, job)?;
            if o.effect != Effect::Changed || s.volume() - o.solid.volume() <= s.tolerance() * s.area() {
                return Err(self.nothing());
            }
            still_open(s, &o.solid, self.open)?;
            match o.solid.faces().iter().find(|f| f.name.step == HIDDEN) {
                None => match super::unsound(&o.solid, self.step, job)? {
                    None => return super::blend::without_hidden(o.solid),
                    Some(p) => last = Error::new(ErrorKind::NotPossible, "two insides of walls would touch here").at(p),
                },
                Some(f) => last = Error::new(ErrorKind::NotPossible, "the walls would not close here").at(f.center),
            }
        }
        Err(last)
    }

    /// The other edges with a kink that end in this corner.
    fn others(&self, e: &Edge, v: u32) -> Vec<&'a Edge> {
        let ends = |x: &&Edge| !x.closed && (x.corners[0] == v || x.corners[x.corners.len() - 1] == v);
        self.s.edges().iter().filter(ends).filter(|x| !std::ptr::eq(*x, e) && !x.smooth).collect()
    }

    /// Where three inner edges meet, the wedges along them leave a space with six sides: between the corner and the place where
    /// the insides of all three walls meet.
    fn cell(&self, v: u32) -> Result<Solid> {
        let (s, p) = (self.s, self.b.pos[v as usize]);
        let fail = || Error::new(ErrorKind::NotPossible, "the walls would not meet in this corner").at(p);
        let near = super::blend::faces_at(s, v);
        let [f, g, h] = near[..] else { return Err(fail()) };
        let q = corner(s, p, &near, &self.by).ok_or_else(fail)?;
        let mut m = Builder::default();
        let mut add = |p: Option<Vec3>| p.map(|p| m.corner(p)).ok_or_else(fail);
        let (tip, end) = (add(Some(p))?, add(Some(q))?);
        let under = [add(self.inside_of(f, p))?, add(self.inside_of(g, p))?, add(self.inside_of(h, p))?];
        let pair = |x: FaceId, y: FaceId| corner(s, p, &[x.min(y), x.max(y)], &self.by);
        // Between the first and second, the second and third, the third and first face.
        let between = [add(pair(f, g))?, add(pair(g, h))?, add(pair(h, f))?];
        for i in 0..3 {
            let (j, before) = ((i + 1) % 3, (i + 2) % 3);
            let at = |v: u32| m.raw.pos[v as usize];
            let plane = Surface::Plane { origin: p, normal: (at(under[i]) - p).cross(at(under[j]) - p).unit() };
            let side = m.patch(HIDDEN, 10 + i as u32, plane);
            m.quad(tip, under[i], between[i], under[j], side);
            let (name, face) = (self.inside_name(near[i]), self.face(near[i]));
            let inside = m.patch(name.step, name.role, offset(face, -self.thick));
            m.quad(under[i], between[before], end, between[i], inside);
        }
        // Whichever way around the three faces were.
        let volume: f64 = m.raw.tri.iter().map(|t| t.map(|v| m.raw.pos[v as usize] - p)).map(|[a, b, c]| a.dot(b.cross(c))).sum();
        if volume < 0.0 {
            m.raw.tri.iter_mut().for_each(|t| t.swap(1, 2));
            for x in m.raw.patches.iter_mut().filter(|x| x.origin.step == HIDDEN) {
                *x = x.turned();
            }
        }
        let same = Groups::new(m.raw.pos.len());
        closed(m, same, fail)
    }

    /// Is something left between the slabs beside this edge, or between the slab of a wall and the plane of an open face?
    fn has_gap(&self, e: &Edge) -> bool {
        let tol = 2.0 * self.s.tolerance();
        let gap = |p: Vec3| -> Option<bool> {
            let (a, b) = (e.faces[0], e.faces[1]);
            match (self.is_open(a), self.is_open(b)) {
                (true, true) => None,
                (false, false) => {
                    Some(e.inner && outward(self.s, a, p)?.cross(outward(self.s, b, p)?).length() * self.thick > tol)
                }
                (open, _) => {
                    let (wall, open) = if open { (b, a) } else { (a, b) };
                    let (n, k) = (outward(self.s, wall, p)?, outward(self.s, open, p)?);
                    // Away from the wall, across the edge.
                    let out = (k - n * k.dot(n)) * if e.inner { -1.0 } else { 1.0 };
                    if out.length() < 0.1 {
                        return None;
                    }
                    let x = corner(self.s, p, &[a.min(b), a.max(b)], &self.by)?;
                    Some((x - self.inside_of(wall, p)?).dot(out.unit()) > tol)
                }
            }
        };
        e.corners.iter().any(|&v| gap(self.b.pos[v as usize]) == Some(true))
    }

    /// Where the inside of a wall is next to this place on the outside.
    fn inside_of(&self, f: FaceId, p: Vec3) -> Option<Vec3> {
        let face = self.face(f);
        if let Surface::Cone { apex, axis, half_angle } = &face.surface
            && p.distance(*apex) <= near_tip(self.s, self.thick)
        {
            // The tip has no direction of its own: it moves along the axis.
            return Some(if face.hollow { *apex - *axis * (self.thick / libm::sin(*half_angle)) } else { p });
        }
        let n = outward(self.s, f, p)?;
        // Not farther than to the middle of a round face, or to the axis around which it turns.
        let depth = if face.hollow {
            match &face.surface {
                Surface::Torus { center, axis, .. } => self.thick.min(to_axis(p, n, *center, *axis)),
                _ => self.thick,
            }
        } else {
            match &face.surface {
                Surface::Cylinder { origin, axis, .. } => self.thick.min((p - *origin).cross(*axis).length()),
                Surface::Sphere { center, .. } => self.thick.min(p.distance(*center)),
                Surface::Torus { minor, .. } => self.thick.min(*minor),
                Surface::Cone { apex, axis, half_angle } => {
                    self.thick.min((p - *apex).cross(*axis).length() / libm::cos(*half_angle))
                }
                _ => self.thick,
            }
        };
        // Corners in the middle of a facet lie a little beside the surface. They move by as much less, so that the facet stays flat.
        let less = match face.surface {
            Surface::Cylinder { radius, .. } | Surface::Sphere { radius, .. } => p.distance(face.surface.project(p)?) / radius,
            Surface::Cone { apex, axis, half_angle } => {
                let wide = (p - apex).cross(axis).length() / libm::cos(half_angle);
                p.distance(face.surface.project(p)?) / wide.max(self.s.tolerance())
            }
            _ => 0.0,
        };
        Some(p - n * (depth * (1.0 - less)))
    }

    /// The axis of a round face, if the wall at this place is as thick as the face is wide: then all of it is solid.
    fn solid_up_to(&self, f: FaceId, p: Vec3) -> Option<(Vec3, Vec3)> {
        let face = self.face(f);
        match &face.surface {
            // The foot of a post: round it goes, and inward up to the middle of the post.
            Surface::Torus { center, axis, .. } if face.hollow => {
                (to_axis(p, outward(self.s, f, p)?, *center, *axis) <= self.thick).then_some((*center, *axis))
            }
            _ if face.hollow => None,
            Surface::Cylinder { origin, axis, radius } if *radius <= self.thick => Some((*origin, *axis)),
            Surface::Cone { apex, axis, half_angle } => {
                ((p - *apex).cross(*axis).length() / libm::cos(*half_angle) <= self.thick).then_some((*apex, *axis))
            }
            _ => None,
        }
    }

    /// The space right inside of a face. Its bottom is the inside of the wall.
    fn slab(&self, f: FaceId) -> Result<Solid> {
        let (s, b) = (self.s, self.b);
        let top = b.topology();
        let face = self.face(f);
        let fail = |p: Vec3| Error::new(ErrorKind::NotPossible, "this face cannot be moved inward evenly").at_faces([f]).at(p);
        let mut m = Builder::default();
        let o = origin(face);
        let outside = m.patch(o.step, o.role, face.surface.clone());
        let name = self.inside_name(f);
        let inside = m.patch(name.step, name.role, offset(face, -self.thick));
        // Where the face touches itself in a corner, each side of it gets corners of its own.
        let sector = |h: u32| {
            let mut g = h;
            while top.face_of[b.twin[g as usize] as usize / 3] == f {
                g = next(b.twin[g as usize]);
                if g == h {
                    return b.fan(h).min().unwrap_or(h);
                }
            }
            g
        };
        // A cone can be too narrow for the wall at one end only: the insides of all of it meet in the tip of a smaller cone.
        let mine = || (0..b.tri.len() as u32).filter(|&t| top.face_of[t as usize] == f);
        let tip = match &face.surface {
            Surface::Cone { apex, axis, half_angle } if !face.hollow => {
                let wide = |v: u32| self.solid_up_to(f, b.pos[v as usize]).is_none();
                mine().flat_map(|t| b.tri[t as usize]).any(wide).then(|| *apex + *axis * (self.thick / libm::sin(*half_angle)))
            }
            // The same for the inside of a ring that reaches the axis: a tip on the side where the ring is.
            Surface::Torus { center, axis, major, minor } if face.hollow && minor + self.thick > *major => {
                let up = |p: Vec3| (p - *center).dot(*axis);
                let side: f64 = mine().map(|t| b.corners(t).into_iter().map(up).sum::<f64>()).sum();
                let far = ((minor + self.thick).powi(2) - major * major).sqrt();
                Some(*center + *axis * if side > 0.0 { far } else { -far })
            }
            _ => None,
        };
        // The flat end of a round face at this side: where its plane meets the axis.
        let end = |h: u32, axis: Vec3, o: Vec3| match self.face(top.face_of[b.twin[h as usize] as usize / 3]).surface {
            Surface::Plane { origin, normal } if axis.dot(normal).abs() > 0.1 => {
                Some(o + axis * ((origin - o).dot(normal) / axis.dot(normal)))
            }
            _ => None,
        };
        // For each corner: itself, the inside of the wall next to it, and where the sides of flat ends begin, which is the same
        // unless everything comes together at an axis.
        let mut number: HashMap<u32, [u32; 3]> = HashMap::new();
        let mut corner_at = |m: &mut Builder, h: u32| -> Result<[u32; 3]> {
            let key = sector(h);
            if let Some(x) = number.get(&key) {
                return Ok(*x);
            }
            let p = b.pos[b.from(h) as usize];
            let out = m.corner(p);
            let x = if let Some((o, axis)) = self.solid_up_to(f, p) {
                let flat = b.fan(h).filter(|&g| top.face_of[g as usize / 3] == f).flat_map(|g| [g, prev(g)]);
                let flat = flat.filter(|&g| top.face_of[b.twin[g as usize] as usize / 3] != f).find_map(|g| end(g, axis, o));
                let rim =
                    flat.filter(|q| q.distance(p) < 4.0 * self.thick).or_else(|| self.inside_of(f, p)).ok_or_else(|| fail(p))?;
                let rim = m.corner(rim);
                [out, tip.map_or(rim, |t| m.corner(t)), rim]
            } else {
                let q = m.corner(self.inside_of(f, p).ok_or_else(|| fail(p))?);
                [out, q, q]
            };
            number.insert(key, x);
            Ok(x)
        };
        let mut sides: HashMap<u32, u32> = HashMap::new();
        // For each corner on the border, which inner corner the side before and the side behind it take.
        let mut ends: HashMap<u32, [Option<u32>; 2]> = HashMap::new();
        for t in mine() {
            let mut c = [[0; 3]; 3];
            for (i, c) in c.iter_mut().enumerate() {
                *c = corner_at(&mut m, 3 * t + i as u32)?;
            }
            m.tri(c[0][0], c[1][0], c[2][0], outside);
            m.tri(c[2][1], c[1][1], c[0][1], inside);
            for h in 3 * t..3 * t + 3 {
                let g = top.face_of[b.twin[h as usize] as usize / 3];
                if g == f {
                    continue;
                }
                let e = top.edge_at(b, h).unwrap_or(0);
                let (x, y) = (c[h as usize % 3], c[(h as usize + 1) % 3]);
                let axis =
                    self.solid_up_to(f, m.raw.pos[x[0] as usize]).or_else(|| self.solid_up_to(f, m.raw.pos[y[0] as usize]));
                let ring = |a: Vec3| matches!(s.edges()[e as usize].curve, crate::Curve3::Circle { axis, .. } if axis.cross(a).length() < 1e-9);
                let which = if axis.is_some_and(|(o, a)| ring(a) || end(h, a, o).is_some()) { 2 } else { 1 };
                let k = *sides.entry(e).or_insert_with(|| {
                    let at = |v: u32| m.raw.pos[v as usize];
                    let flat =
                        Surface::Plane { origin: at(x[0]), normal: (at(x[which]) - at(x[0])).cross(at(y[0]) - at(x[0])).unit() };
                    let straight = s.edges()[e as usize].corners.len() == 2;
                    if !self.is_open(g) {
                        return m.patch(HIDDEN, m.raw.patches.len() as u32, if straight { flat } else { Surface::Free });
                    }
                    let (n, k) = (outward(s, f, at(x[0])).unwrap_or(Vec3::ZERO), outward(s, g, at(x[0])).unwrap_or(Vec3::ZERO));
                    if n.dot(k).abs() < 1e-9 {
                        // Square to the wall: just more of the open face.
                        let o = origin(self.face(g));
                        return m.patch(o.step, o.role, self.face(g).surface.clone());
                    }
                    // Straight inward from the rim of the opening.
                    let wall = match s.edges()[e as usize].curve {
                        crate::Curve3::Line if straight => flat,
                        crate::Curve3::Circle { center, axis, radius } if n.cross(axis).length() < 1e-9 => {
                            Surface::Cylinder { origin: center, axis, radius }
                        }
                        _ => Surface::Free,
                    };
                    m.patch(self.step, role(1, &[o, origin(self.face(g))]), wall)
                });
                // The side looks away from the slab.
                m.quad(y[0], x[0], x[which], y[which], k);
                ends.entry(x[0]).or_default()[1] = Some(x[which]);
                ends.entry(y[0]).or_default()[0] = Some(y[which]);
            }
        }
        // At an axis the two sides beside a corner can end in different places.
        let mut gaps: Vec<[u32; 3]> =
            ends.iter().filter_map(|(v, e)| Some([*v, e[0]?, e[1]?])).filter(|x| x[1] != x[2]).collect();
        if !gaps.is_empty() {
            gaps.sort_unstable();
            let k = m.patch(HIDDEN, 1, Surface::Free);
            gaps.iter().for_each(|x| m.tri(x[0], x[1], x[2], k));
        }
        // Corners that have come together: next to each other on the inside, or next to each other in an end.
        let mut same = Groups::new(m.raw.pos.len());
        let tol = s.tolerance();
        for t in &m.raw.tri {
            for i in 0..3 {
                let (x, y) = (t[i], t[(i + 1) % 3]);
                if m.raw.pos[x as usize].distance(m.raw.pos[y as usize]) <= tol {
                    same.join(x, y);
                }
            }
        }
        closed(m, same, || fail(face.center))
    }

    /// Fills the gap between the slabs of two faces along their inner edge.
    fn wedge(&self, e: &Edge, longer: bool) -> Result<Solid> {
        let (s, b) = (self.s, self.b);
        let fail =
            |p: Vec3| Error::new(ErrorKind::NotPossible, "the walls would not meet along this edge").at_faces(e.faces).at(p);
        let mut at: Vec<Vec3> = e.corners.iter().map(|&v| b.pos[v as usize]).collect();
        let tips = [e.corners[0], e.corners[e.corners.len() - 1]];
        let mut pair = e.faces.to_vec();
        pair.sort_unstable();
        pair.dedup();
        let row = |p: Vec3| -> Result<[Vec3; 4]> {
            let under = |f: FaceId| if self.is_open(f) { Some(p) } else { self.inside_of(f, p) };
            let (Some(x), Some(y)) = (under(e.faces[0]), under(e.faces[1])) else { return Err(fail(p)) };
            let m = corner(s, p, &pair, &self.by);
            // Beside a round face that is solid up to its axis: where the axis meets the inside of the other one.
            let m = m.or_else(|| {
                let (solid, wall, under) = match (self.solid_up_to(e.faces[0], p), self.solid_up_to(e.faces[1], p)) {
                    (Some(a), None) => (a, e.faces[1], x),
                    (None, Some(a)) => (a, e.faces[0], y),
                    _ => return None,
                };
                let Surface::Plane { origin, normal } = self.face(wall).surface else { return None };
                let (o, axis) = solid;
                let deep = |q: Vec3| (q - origin).dot(normal) + self.thick;
                let slant = axis.dot(normal);
                // Or, if the axis runs along the wall, right below it.
                let along = || (slant.abs() < 1e-9 && deep(under) > 0.0).then(|| under - normal * deep(under));
                if slant.abs() > 0.3 { Some(o - axis * (deep(o) / slant)) } else { along() }
            });
            let m = m.ok_or_else(|| fail(p))?;
            Ok([p, x, m, y])
        };
        let mut rows: Vec<[Vec3; 4]> = at.iter().map(|p| row(*p)).collect::<Result<_>>()?;
        // Around a narrow post the insides meet on a much narrower circle than the edge: then the edge needs more places.
        let turn = |a: &[Vec3; 4], b: &[Vec3; 4]| {
            let one = |f: FaceId| match (outward(s, f, a[2]), outward(s, f, b[2])) {
                (Some(x), Some(y)) if self.solid_up_to(f, a[0]).is_none() && !self.is_open(f) => {
                    libm::atan2(x.cross(y).length(), x.dot(y)).to_degrees()
                }
                _ => 0.0,
            };
            one(e.faces[0]).max(one(e.faces[1]))
        };
        let places = at.len();
        // Which places are corners of the edge.
        let mut own = Vec::new();
        let mut more = Vec::new();
        for i in 0..places {
            more.push(at[i]);
            own.push(more.len() - 1);
            if i + 1 < places || e.closed {
                let j = (i + 1) % places;
                let steps = (turn(&rows[i], &rows[j]) / 20.0).ceil().clamp(1.0, 24.0) as usize;
                more.extend((1..steps).map(|k| at[i].lerp(at[j], k as f64 / steps as f64)));
            }
        }
        if more.len() > places {
            at = more;
            rows = at.iter().map(|p| row(*p)).collect::<Result<_>>()?;
        }
        let n = at.len();
        let mut caps = [None; 2];
        // One side of a coarse circle looks like a straight edge, too. The faces have to be straight along it.
        let along = (at[n - 1] - at[0]).unit();
        let rule = |f: &FaceId| match self.face(*f).surface {
            Surface::Plane { .. } => true,
            Surface::Cylinder { axis, .. } => axis.cross(along).length() < 1e-6,
            Surface::Cone { apex, .. } => (apex - at[0]).unit().cross(along).length() < 1e-6,
            _ => false,
        };
        let straight = matches!(e.curve, crate::Curve3::Line) && e.faces.iter().all(rule);
        if !e.closed {
            for (k, before) in [(0, 1), (n - 1, n - 2)] {
                let way = (at[k] - at[before]).unit();
                // A bent wedge cannot be made longer in a straight line, if it is by more than nothing.
                let slide = |rows: &mut [[Vec3; 4]], o: Vec3, normal: Vec3| {
                    let far = rows[k].map(|p| (o - p).dot(normal) / way.dot(normal));
                    let fits = straight || far.iter().all(|x| x.abs() <= 4.0 * s.tolerance());
                    if fits {
                        rows[k].iter_mut().zip(far).for_each(|(p, x)| *p += way * x);
                    }
                    fits
                };
                let near = super::blend::faces_at(s, tips[(k > 0) as usize]);
                // At an opening everything ends in the plane of the open face.
                let stop = near.iter().filter(|f| !e.faces.contains(f)).find_map(|&f| match self.face(f).surface {
                    Surface::Plane { origin, normal } if self.is_open(f) && way.dot(normal).abs() > 0.05 => {
                        Some((f, origin, normal))
                    }
                    _ => None,
                });
                if let Some((f, o, normal)) = stop {
                    if slide(&mut rows, o, normal) {
                        caps[(k > 0) as usize] = Some(f);
                    }
                    continue;
                }
                // Where the edge ends at an outer face, in the plane of that. Between inner edges, right there: `cell` fills the
                // corner. Otherwise as far as the insides of all walls that meet there.
                let others = self.others(e, tips[(k > 0) as usize]);
                if let ([a, b], [x, y, z]) = (&others[..], &near[..]) {
                    if a.inner || b.inner {
                        continue;
                    }
                    let third = [*x, *y, *z].into_iter().find(|f| !e.faces.contains(f)).unwrap_or(*x);
                    if let Surface::Plane { origin: o, normal } = self.face(third).surface
                        && way.dot(normal).abs() > 0.05
                    {
                        if slide(&mut rows, o, normal) {
                            caps[(k > 0) as usize] = Some(third);
                        }
                        continue;
                    }
                }
                let far = corner(s, at[k], &near, &self.by).map(|q| (q - at[k]).dot(way));
                let far = if longer { self.thick } else { far.unwrap_or(0.0).clamp(0.0, 4.0 * self.thick) };
                if far > s.tolerance() && straight {
                    rows[k].iter_mut().for_each(|p| *p += way * far);
                }
            }
        }
        let mut m = Builder::default();
        let hidden = |m: &mut Builder, k: u32, a: Vec3, b: Vec3, c: Vec3| {
            let flat = Surface::Plane { origin: a, normal: (b - a).cross(c - a).unit() };
            // The sides along a bent edge are bent, too.
            m.patch(HIDDEN, k, if n == 2 || k > 1 { flat } else { Surface::Free })
        };
        // On a round wall the inside is not straight from the slab to where the walls meet.
        let bent = |k: usize| {
            let (f, i) = (e.faces[k], [1, 3][k]);
            let turn = |r: &[Vec3; 4]| match (outward(s, f, r[i]), outward(s, f, r[2])) {
                (Some(a), Some(b)) => libm::atan2(a.cross(b).length(), a.dot(b)).to_degrees(),
                _ => 0.0,
            };
            let round = self.solid_up_to(f, rows[0][0]).is_none() && !self.is_open(f);
            if round { (rows.iter().map(turn).fold(0.0, f64::max) / 10.0).ceil().clamp(1.0, 24.0) as usize } else { 1 }
        };
        let count = [bent(0), bent(1)];
        let all: Vec<Vec<Vec3>> = rows
            .iter()
            .map(|r| {
                let mut l = vec![r[0]];
                for (k, from, to) in [(0, r[1], r[2]), (1, r[2], r[3])] {
                    let to_surface = offset(self.face(e.faces[k]), self.by[e.faces[k] as usize]);
                    l.push(from);
                    l.extend((1..count[k]).map(|i| {
                        let q = from.lerp(to, i as f64 / count[k] as f64);
                        to_surface.project(q).unwrap_or(q)
                    }));
                }
                l.push(r[3]);
                l
            })
            .collect();
        let size = all[0].len();
        let list: Vec<Vec<u32>> = all.iter().map(|r| r.iter().map(|p| m.corner(*p)).collect()).collect();
        // Seen against the direction of the edge: does the row of corners run counter-clockwise?
        let r = &rows[0];
        let way = (at[1] - at[0]).unit();
        let ccw = (r[1] - r[0]).cross(r[3] - r[0]).dot(way) > 0.0;
        let inner = |m: &mut Builder, k: usize| {
            let f = e.faces[k];
            let name = self.inside_name(f);
            m.patch(name.step, name.role, offset(self.face(f), self.by[f as usize]))
        };
        let four = [
            hidden(&mut m, 0, r[0], r[1], rows[1][0]),
            inner(&mut m, 0),
            inner(&mut m, 1),
            hidden(&mut m, 1, r[0], r[3], rows[1][0]),
        ];
        let patch = |j: usize| match j {
            0 => four[0],
            j if j == size - 1 => four[3],
            j if j <= count[0] => four[1],
            _ => four[2],
        };
        let turned = |m: &mut Builder, a: u32, b: u32, c: u32, k: u32| if ccw { m.tri(a, b, c, k) } else { m.tri(b, a, c, k) };
        for i in 0..if e.closed { places } else { places - 1 } {
            // The slabs beside it only know the corners of the edge. So the sides toward them have only those, and places in
            // between are only on the inside.
            let from = own[i];
            let to = if i + 1 < places { own[i + 1] } else { n };
            let (x, y) = (&list[from], &list[to % n]);
            // Cut in two the same way as the sides of the slabs, which need not be flat.
            for (j, k) in [(0, 1), (size - 1, 0)] {
                turned(&mut m, x[j], x[k], y[j], patch(j));
                turned(&mut m, x[k], y[k], y[j], patch(j));
            }
            for l in from..to {
                let (p, q) = (&list[l], &list[(l + 1) % n]);
                for j in 2..size - 2 {
                    turned(&mut m, p[j], p[j + 1], q[j + 1], patch(j));
                    turned(&mut m, p[j], q[j + 1], q[j], patch(j));
                }
                // From the slab's bottom on both sides to the next row, first from one corner and then from the other.
                let late = 2 * (l - from) >= to - from;
                let (a, b) = if late { (y, y) } else { (x, x) };
                turned(&mut m, a[1], p[2], q[2], patch(1));
                turned(&mut m, p[size - 2], b[size - 1], q[size - 2], patch(size - 2));
                if 2 * (l + 1 - from) >= to - from && !late {
                    turned(&mut m, x[1], q[2], y[1], patch(1));
                    turned(&mut m, q[size - 2], x[size - 1], y[size - 1], patch(size - 2));
                }
            }
        }
        if !e.closed {
            for (end, x) in [(0, &list[0]), (1, &list[n - 1])] {
                let r = &rows[[0, n - 1][end]];
                let k = match caps[end] {
                    Some(f) => {
                        let (f, o) = (self.face(f), origin(self.face(f)));
                        m.patch(o.step, o.role, f.surface.clone())
                    }
                    None => hidden(&mut m, 2 + end as u32, r[0], r[1], r[3]),
                };
                // Everything can be seen from the edge.
                for w in x[1..].windows(2) {
                    if ccw == (end == 1) { m.tri(x[0], w[0], w[1], k) } else { m.tri(x[0], w[1], w[0], k) }
                }
            }
        }
        let mut same = Groups::new(m.raw.pos.len());
        for (i, k) in [(0, 1), (0, size - 1)] {
            // Beside an opening there is only a triangle.
            if all.iter().all(|r| r[i].distance(r[k]) <= s.tolerance()) {
                list.iter().for_each(|x| {
                    same.join(x[i], x[k]);
                });
            }
        }
        for i in 1..n {
            for j in 0..size {
                if all[i][j].distance(all[i - 1][j]) <= s.tolerance() {
                    same.join(list[i][j], list[i - 1][j]);
                }
            }
        }
        closed(m, same, || fail(e.center))
    }
}

/// How close to the exact tip of a cone a corner is the tip. In files the tips are a little beside it.
fn near_tip(s: &Solid, thick: f64) -> f64 {
    (0.02 * thick).max(4.0 * s.tolerance())
}

/// How far it is along the way back from a surface to an axis, if that way leads there.
fn to_axis(p: Vec3, normal: Vec3, center: Vec3, axis: Vec3) -> f64 {
    let out = p - center;
    let out = out - axis * out.dot(axis);
    let toward = normal.dot(out);
    if toward > 0.0 { out.length2() / toward } else { f64::INFINITY }
}

/// Makes a solid; triangles that have come together are left out.
fn closed(mut m: Builder, mut same: Groups, fail: impl Fn() -> Error) -> Result<Solid> {
    let (mut tri, mut patch) = (Vec::with_capacity(m.raw.tri.len()), Vec::with_capacity(m.raw.tri.len()));
    for (t, p) in m.raw.tri.iter().zip(&m.raw.patch) {
        let t = t.map(|v| same.find(v));
        if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
            tri.push(t);
            patch.push(*p);
        }
    }
    (m.raw.tri, m.raw.patch) = (tri, patch);
    m.drop_unused();
    // The normals of flat faces point outward, whichever way they were known before.
    let mut seen = vec![false; m.raw.patches.len()];
    for (t, p) in m.raw.tri.iter().zip(&m.raw.patch) {
        let [a, b, c] = t.map(|v| m.raw.pos[v as usize]);
        if let (false, Surface::Plane { normal, .. }) =
            (std::mem::replace(&mut seen[*p as usize], true), &mut m.raw.patches[*p as usize].surface)
            && (b - a).cross(c - a).dot(*normal) < 0.0
        {
            *normal = -*normal;
        }
    }
    let s = m.done().map_err(|_| fail())?;
    let all: Vec<u32> = (0..s.triangles().len() as u32).collect();
    if s.volume() <= 0.0 || s.body().runs_into_itself(&all) {
        return Err(fail());
    }
    Ok(s)
}

/// The radius of a round face after moving outward by this much; negative if there is nothing left of it.
fn size_left(f: &crate::Face, by: f64) -> Option<f64> {
    let d = if f.hollow { -by } else { by };
    match f.surface {
        Surface::Cylinder { radius, .. } | Surface::Sphere { radius, .. } => Some(radius + d),
        Surface::Torus { minor, .. } => Some(minor + d),
        _ => None,
    }
}

/// The surface at a distance outward from this one. `Free` if there is no formula for it.
fn offset(f: &crate::Face, by: f64) -> Surface {
    let d = if f.hollow { -by } else { by };
    // What has no size left is turned inside out and will be thrown away; the number only has to be sensible.
    let size = |r: f64| (r + d).abs().max(1e-9);
    match &f.surface {
        x if by == 0.0 => x.clone(),
        Surface::Plane { origin, normal } => Surface::Plane { origin: *origin + *normal * by, normal: *normal },
        Surface::Cylinder { origin, axis, radius } => Surface::Cylinder { origin: *origin, axis: *axis, radius: size(*radius) },
        Surface::Sphere { center, radius } => Surface::Sphere { center: *center, radius: size(*radius) },
        Surface::Torus { center, axis, major, minor } => {
            Surface::Torus { center: *center, axis: *axis, major: *major, minor: size(*minor) }
        }
        Surface::Cone { apex, axis, half_angle } => {
            Surface::Cone { apex: *apex - *axis * (d / libm::sin(*half_angle)), axis: *axis, half_angle: *half_angle }
        }
        _ => Surface::Free,
    }
}

/// Where a corner goes when each of its faces moves by its own distance: the closest place that fits all of them. `None` if there
/// is none.
fn corner(s: &Solid, p: Vec3, faces: &[FaceId], by: &[f64]) -> Option<Vec3> {
    let tol = s.tolerance();
    let gap = |f: FaceId, q: Vec3| -> Option<(f64, Vec3)> {
        let on = s.faces()[f as usize].surface.project(q)?;
        let n = outward(s, f, on)?;
        Some(((q - on).dot(n), n))
    };
    let mut wants = Vec::with_capacity(faces.len());
    for &f in faces {
        let face = &s.faces()[f as usize];
        let d = by[f as usize];
        let grows = if face.hollow { -d } else { d };
        if matches!(face.surface, Surface::Free) {
            if d == 0.0 {
                continue;
            }
            return None;
        }
        // The tip of a cone.
        if let (Surface::Cone { apex, axis, half_angle }, [_]) = (&face.surface, faces)
            && p.distance(*apex) <= near_tip(s, d.abs())
        {
            return Some(*apex - *axis * (grows / libm::sin(*half_angle)));
        }
        // Corners in the middle of a facet lie a little beside the surface, and will again.
        let scale = match face.surface {
            Surface::Cylinder { radius, .. } | Surface::Sphere { radius, .. } => (radius + grows) / radius,
            Surface::Torus { minor, .. } => (minor + grows) / minor,
            Surface::Cone { apex, axis, .. } => {
                let r = (p - apex).cross(axis).length();
                (r + grows) / r.max(tol)
            }
            _ => 1.0,
        };
        if scale <= 0.0 {
            return None;
        }
        wants.push((f, d + gap(f, p)?.0 * scale));
    }
    let far = 100.0 * by.iter().fold(tol, |a, b| a.max(b.abs()));
    settle(p, &wants, |f, q| gap(*f, q), 0.25 * tol).filter(|q| q.distance(p) <= far)
}

/// Moves a point until it has the wanted distance to each of some surfaces, by steps as short as possible. `gap` gives its
/// distance to one, and the direction away from it.
pub(super) fn settle<T>(from: Vec3, wants: &[(T, f64)], gap: impl Fn(&T, Vec3) -> Option<(f64, Vec3)>, tol: f64) -> Option<Vec3> {
    let mut q = from;
    for _ in 0..30 {
        let mut worst = 0.0f64;
        let mut miss = Vec::with_capacity(wants.len());
        for (f, far) in wants {
            let (now, n) = gap(f, q)?;
            worst = worst.max((far - now).abs());
            miss.push((far - now, n));
        }
        if worst <= tol {
            return Some(q);
        }
        q += shortest(&miss);
        if !q.is_finite() {
            return None;
        }
    }
    None
}

/// The shortest step that goes by each number along each direction, as well as possible (least squares). The matrix is turned
/// until only its diagonal is left (C. G. J. Jacobi, 1846).
pub(super) fn shortest(wants: &[(f64, Vec3)]) -> Vec3 {
    let (mut m, mut v) = ([[0.0; 3]; 3], Vec3::ZERO);
    for (miss, n) in wants {
        for (i, row) in m.iter_mut().enumerate() {
            for (j, x) in row.iter_mut().enumerate() {
                *x += n[i] * n[j];
            }
        }
        v += *n * *miss;
    }
    let mut axes = [Vec3::X, Vec3::Y, Vec3::Z];
    for _ in 0..12 {
        for (i, j) in [(0, 1), (0, 2), (1, 2)] {
            if m[i][j].abs() < 1e-300 {
                continue;
            }
            let t = (m[j][j] - m[i][i]) / (2.0 * m[i][j]);
            let t = t.signum() / (t.abs() + (1.0 + t * t).sqrt());
            let c = 1.0 / (1.0 + t * t).sqrt();
            let s = t * c;
            for row in &mut m {
                (row[i], row[j]) = (c * row[i] - s * row[j], s * row[i] + c * row[j]);
            }
            let (a, b) = (m[i], m[j]);
            m[i] = [0, 1, 2].map(|k| c * a[k] - s * b[k]);
            m[j] = [0, 1, 2].map(|k| s * a[k] + c * b[k]);
            (axes[i], axes[j]) = (axes[i] * c - axes[j] * s, axes[i] * s + axes[j] * c);
        }
    }
    let mut x = Vec3::ZERO;
    for (i, a) in axes.iter().enumerate() {
        // Faces that part by less than about half a degree count as one.
        if m[i][i] > 1e-4 {
            x += *a * (a.dot(v) / m[i][i]);
        }
    }
    x
}
