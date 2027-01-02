//! Rounding and beveling of straight and circular edges.
//!
//! Along every edge runs a strip: its cross-section is the corner between the edge and the rounding or bevel. At outer edges
//! the strips are cut off, at inner ones they are added. Strips that go on smoothly, and those that meet in a ball-shaped
//! corner, are made in one piece; where edges end at another face, the strip ends in the plane of that face. The strips have
//! exact surfaces, and their corners lie on those of the edges, so everything fits to the last digit.
//!
//! Does it fit? The strips have walls that must never be seen in the result. If one is seen, or if a rounding touches a face
//! that is not next to its edge, or does not touch both of its faces, then it is too large for the place.
//!
//! The picture of a ball that rolls along the edge is the usual one, see J. R. Rossignac and A. A. G. Requicha, "Constant-radius
//! blending in solid modelling", Computers in Mechanical Engineering 3, 1984.

use super::slide;
use crate::body::{Origin, Patch, Solid};
use crate::cdt::Cdt;
use crate::combine::{self, split_by_plane};
use crate::curve::arc_steps;
use crate::error::{EdgeId, Error, ErrorKind, FaceId, Result};
use crate::geom::{Box3, Vec2, Vec3, vec2};
use crate::job::{Job, Stage};
use crate::make::{Detail, shapes::Builder};
use crate::par::Groups;
use crate::surface::Surface;
use crate::topology::Curve3;
use crate::verify::Change;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};

/// What an edge becomes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Blend {
    Round {
        radius: f64,
    },
    /// A slope that begins at the same distance from the edge on both faces.
    Bevel {
        distance: f64,
    },
    /// `distance` on this face, `other` on the faces across. All edges must be edges of this face.
    BevelUneven {
        face: FaceId,
        distance: f64,
        other: f64,
    },
}

impl Blend {
    /// The number that `Place::number` speaks about.
    pub fn size(&self) -> f64 {
        match *self {
            Blend::Round { radius } => radius,
            Blend::Bevel { distance } | Blend::BevelUneven { distance, .. } => distance,
        }
    }
    fn scaled(&self, by: f64) -> Blend {
        match *self {
            Blend::Round { radius } => Blend::Round { radius: radius * by },
            Blend::Bevel { distance } => Blend::Bevel { distance: distance * by },
            Blend::BevelUneven { face, distance, other } => {
                Blend::BevelUneven { face, distance: distance * by, other: other * by }
            }
        }
    }
    fn is_round(&self) -> bool {
        matches!(self, Blend::Round { .. })
    }
}

/// The step of walls that must not be seen in the end.
pub(super) const HIDDEN: u32 = u32::MAX;

fn hidden(role: u32) -> Origin {
    Origin { step: HIDDEN, role }
}

/// The role of a new face depends only on the faces next to it: it stays the same when others come and go.
/// `kind` 1: the inside of a wall, 2: along an edge, 3: the ball in a corner.
pub(super) fn role(kind: u32, next_to: &[Origin]) -> u32 {
    let mut l = next_to.to_vec();
    l.sort_unstable();
    let mut x = 0xcbf2_9ce4_8422_2325_u64;
    for v in l.iter().flat_map(|o| [o.step, o.role]) {
        x = (x ^ v as u64).wrapping_mul(0x0000_0100_0000_01b3);
        x ^= x >> 29;
    }
    kind << 30 | (x >> 7) as u32 & 0x3fff_ffff
}

/// The role that `blend` gives to the face along an edge between two faces with these origins.
pub fn role_along(a: Origin, b: Origin) -> u32 {
    role(2, &[a, b])
}

/// All edges that run on from these ones without a kink, and these themselves. That is what gets rounded together.
pub fn smooth_chain(s: &Solid, edges: &[EdgeId]) -> Vec<EdgeId> {
    let ends = ends(s);
    let mut all: Vec<EdgeId> = edges.iter().copied().filter(|&e| (e as usize) < s.edges().len()).collect();
    all.sort_unstable();
    all.dedup();
    let mut i = 0;
    while i < all.len() {
        for end in 0..2 {
            let Some((v, _)) = tip(s, all[i], end) else { continue };
            for &o in &ends[&v] {
                if !all.contains(&o) && goes_on(s, all[i], end, o) {
                    all.push(o);
                }
            }
        }
        i += 1;
    }
    all.sort_unstable();
    all
}

/// The edges that end in each corner.
fn ends(s: &Solid) -> HashMap<u32, Vec<EdgeId>> {
    let mut m: HashMap<u32, Vec<EdgeId>> = HashMap::new();
    for (i, e) in s.edges().iter().enumerate() {
        if let (false, [a, .., z]) = (e.closed, &e.corners[..]) {
            m.entry(*a).or_default().push(i as EdgeId);
            if a != z {
                m.entry(*z).or_default().push(i as EdgeId);
            }
        }
    }
    m
}

/// The corner at the start (0) or end (1) of an edge, and the direction in which the edge leaves there, away from itself.
fn tip(s: &Solid, e: EdgeId, end: usize) -> Option<(u32, Vec3)> {
    let e = &s.edges()[e as usize];
    if e.closed || e.corners.len() < 2 {
        return None;
    }
    let n = e.corners.len();
    let (v, w) = if end == 0 { (e.corners[0], e.corners[1]) } else { (e.corners[n - 1], e.corners[n - 2]) };
    let (p, q) = (s.positions()[v as usize], s.positions()[w as usize]);
    let way = match e.curve {
        Curve3::Circle { center, axis, .. } => axis.cross(p - center).unit() * if end == 0 { -1.0 } else { 1.0 },
        _ => (p - q).unit(),
    };
    Some((v, way))
}

/// Does edge `o` run on without a kink where `e` ends?
fn goes_on(s: &Solid, e: EdgeId, end: usize, o: EdgeId) -> bool {
    let (x, y) = (&s.edges()[e as usize], &s.edges()[o as usize]);
    let Some((v, way)) = tip(s, e, end) else { return false };
    // The faces have to go on as well: where a round hole just touches the rim of a plate, the edges are in line, but the part
    // is on the other side.
    let p = s.positions()[v as usize];
    let normals = |e: &crate::Edge| e.faces.map(|f| outward(s, f, p).unwrap_or(Vec3::ZERO));
    let ([a, b], [c, d]) = (normals(x), normals(y));
    let same = |a: Vec3, b: Vec3| a.dot(b) > 0.9998;
    // Where two roundings meet in a mitre, the upright edge below runs into that curve. It ends there.
    !y.smooth
        && !matches!(y.curve, Curve3::Other)
        && x.inner == y.inner
        && ((same(a, c) && same(b, d)) || (same(a, d) && same(b, c)))
        && (0..2).any(|k| (e, end) != (o, k) && tip(s, o, k).is_some_and(|(w, back)| w == v && way.dot(back) < -0.9998))
}

/// A place on the edge, with the directions into the left and the right face, square to the edge.
#[derive(Clone, Copy, Debug)]
struct Spot {
    at: Vec3,
    into: [Vec3; 2],
}

/// Everything about one edge.
struct Strip {
    edge: EdgeId,
    faces: [FaceId; 2],
    convex: bool,
    closed: bool,
    circle: Option<(Vec3, Vec3, f64)>,
    spots: Vec<Spot>,
    /// Cross-section, as steps along both directions of a spot: the edge, the start on the left face, the rounding, its end on
    /// the right face.
    shape: Vec<Vec2>,
    /// Center of the rounding in the same steps.
    ball: Vec2,
    name: Origin,
}

/// How a strip ends.
#[derive(Clone, Copy)]
enum End {
    /// Something else begins there: another strip, or the ball in a corner. With the cross-section itself or a moved one.
    Joined,
    /// In the plane of the face where the edge ends.
    Plane(FaceId),
    /// Out into the open, past these faces.
    Past,
    /// In the plane between two strips that meet at an angle.
    Mitre(Vec3),
}

fn cannot(why: &str, e: EdgeId, at: Vec3) -> Error {
    let mut x = Error::new(ErrorKind::NotPossible, why).at(at);
    x.place.edges.push(e);
    x
}
fn too_large(why: &str, e: EdgeId, at: Vec3) -> Error {
    let mut x = Error::new(ErrorKind::DoesNotFit, why).at(at);
    x.place.edges.push(e);
    x
}

/// The normal of the exact surface at p, out of the solid.
pub(super) fn outward(s: &Solid, f: FaceId, p: Vec3) -> Option<Vec3> {
    let f = &s.faces()[f as usize];
    f.surface.normal_at(p).map(|n| if f.hollow { -n } else { n })
}

/// Is the face the same all around this axis?
fn turns_around(s: &Surface, center: Vec3, axis: Vec3, tol: f64) -> bool {
    let along = |a: Vec3| a.cross(axis).length() < 1e-9;
    let on = |p: Vec3| (p - center).cross(axis).length() < 4.0 * tol;
    match s {
        Surface::Plane { normal, .. } => along(*normal),
        Surface::Cylinder { origin, axis: a, .. } => along(*a) && on(*origin),
        Surface::Cone { apex, axis: a, .. } => along(*a) && on(*apex),
        _ => false,
    }
}

impl Strip {
    fn new(s: &Solid, e: EdgeId, how: &Blend, detail: Detail, step: u32) -> Result<Strip> {
        let edge = &s.edges()[e as usize];
        let at = |v: u32| s.positions()[v as usize];
        let no = |why: &str| cannot(why, e, edge.center);
        if edge.smooth {
            return Err(no("the faces at this edge run into each other smoothly already"));
        }
        let surface = |k: usize| &s.faces()[edge.faces[k] as usize].surface;
        let spot = |p: Vec3, t: Vec3| -> Option<Spot> {
            let (l, r) = (outward(s, edge.faces[0], p)?, outward(s, edge.faces[1], p)?);
            Some(Spot { at: p, into: [l.cross(t).unit(), t.cross(r).unit()] })
        };
        let mut circle = None;
        let spots: Option<Vec<Spot>> = match edge.curve {
            Curve3::Line => {
                if !(0..2).all(|k| matches!(surface(k), Surface::Plane { .. })) {
                    return Err(no("straight edges can only be changed between flat faces"));
                }
                let (a, z) = (at(edge.corners[0]), at(edge.corners[edge.corners.len() - 1]));
                let t = (z - a).unit();
                [a, z].into_iter().map(|p| spot(p, t)).collect()
            }
            Curve3::Circle { center, axis, radius } => {
                if !(0..2).all(|k| turns_around(surface(k), center, axis, s.tolerance())) {
                    return Err(no(
                        "round edges can only be changed between flat faces, cylinders and cones around the same axis",
                    ));
                }
                circle = Some((center, axis, radius));
                let on = |p: Vec3| (p.distance(center) - radius).abs() <= 4.0 * s.tolerance();
                let list = edge.corners.iter().map(|&v| at(v)).filter(|p| on(*p));
                list.map(|p| spot(p, axis.cross(p - center).unit())).collect()
            }
            Curve3::Other => return Err(no("only straight and circular edges can be changed")),
        };
        let spots = spots.filter(|l| l.len() >= 2 && l.iter().all(|s| s.into[0] != Vec3::ZERO && s.into[1] != Vec3::ZERO));
        let Some(spots) = spots else { return Err(no("this edge has no clear direction")) };
        // The wedge between the two faces, as an angle.
        let [u, v] = spots[0].into;
        let wedge = libm::atan2(u.cross(v).length(), u.dot(v));
        if !(0.05..3.09).contains(&wedge) {
            return Err(no("the angle between the faces at this edge is too small or too flat"));
        }
        let (sin, cos) = (libm::sin(wedge), libm::cos(wedge));
        let (mut shape, mut ball) = (vec![Vec2::default()], Vec2::default());
        match *how {
            Blend::Round { radius } => {
                let half = libm::tan(wedge / 2.0);
                let k = radius / half;
                // In true lengths, the left face along x.
                let c = vec2(k, radius);
                let sweep = std::f64::consts::PI - wedge;
                let most = (radius * sweep / (16.0 * s.tolerance())).clamp(1.0, 1024.0) as usize;
                let n = arc_steps(radius, sweep, detail.height, detail.angle).min(most);
                let skew = |p: Vec2| vec2(p.x - p.y * cos / sin, p.y / sin);
                ball = skew(c);
                for i in 0..=n {
                    let a = sweep * i as f64 / n as f64;
                    // From straight below the center towards the other face.
                    let p = c + vec2(-libm::sin(a), -libm::cos(a)) * radius;
                    shape.push(match i {
                        0 => vec2(k, 0.0),
                        i if i == n => vec2(0.0, k),
                        _ => skew(p),
                    });
                }
            }
            Blend::Bevel { distance } => shape.extend([vec2(distance, 0.0), vec2(0.0, distance)]),
            Blend::BevelUneven { face, distance, other } => {
                let Some(k) = edge.faces.iter().position(|f| *f == face) else {
                    return Err(Error::bad("an edge does not belong to the face of the first distance"));
                };
                let d = if k == 0 { [distance, other] } else { [other, distance] };
                shape.extend([vec2(d[0], 0.0), vec2(0.0, d[1])]);
            }
        }
        let origin = |f: FaceId| {
            let n = s.faces()[f as usize].name;
            Origin { step: n.step, role: n.role }
        };
        let name = Origin { step, role: role_along(origin(edge.faces[0]), origin(edge.faces[1])) };
        Ok(Strip { edge: e, faces: edge.faces, convex: !edge.inner, closed: edge.closed, circle, spots, shape, ball, name })
    }

    /// Direction away from the edge at its start or end.
    fn way(&self, end: usize) -> Vec3 {
        let k = [0, self.spots.len() - 1][end];
        let t = match self.circle {
            Some((center, axis, _)) => axis.cross(self.spots[k].at - center).unit(),
            None => (self.spots[1].at - self.spots[0].at).unit(),
        };
        t * [-1.0, 1.0][end]
    }
    fn place(&self, spot: &Spot, x: Vec2) -> Vec3 {
        spot.at + spot.into[0] * x.x + spot.into[1] * x.y
    }
    fn section(&self, spot: &Spot) -> Vec<Vec3> {
        self.shape.iter().map(|x| self.place(spot, *x)).collect()
    }
    /// The same spot turned around the axis of a round edge.
    fn turned(&self, spot: &Spot, angle: f64) -> Spot {
        let Some((center, axis, _)) = self.circle else { return *spot };
        let (s, c) = (libm::sin(angle), libm::cos(angle));
        let turn = |v: Vec3| {
            let h = axis * v.dot(axis);
            h + (v - h) * c + axis.cross(v) * s
        };
        Spot { at: center + turn(spot.at - center), into: spot.into.map(turn) }
    }
    /// The surface of the rounding or bevel, with the normal out of the strip for flat ones.
    fn surface(&self, round: bool) -> Surface {
        let a = &self.spots[0];
        let n = self.shape.len();
        let (p, q) = (self.place(a, self.shape[1]), self.place(a, self.shape[n - 1]));
        let c = self.place(a, self.ball);
        let Some((center, axis, _)) = self.circle else {
            let t = self.way(1);
            if round {
                return Surface::Cylinder { origin: c, axis: t, radius: c.distance(p) };
            }
            let m = (q - p).cross(t).unit();
            return Surface::Plane { origin: p, normal: if m.dot(a.at - p) > 0.0 { -m } else { m } };
        };
        // Height above the circle, and distance from the axis.
        let flat = |p: Vec3| {
            let h = (p - center).dot(axis);
            (h, (p - center - axis * h).length())
        };
        if round {
            let (h, major) = flat(c);
            let middle = center + axis * h;
            let minor = c.distance(p);
            return if major < 1e-9 * minor {
                Surface::Sphere { center: middle, radius: minor }
            } else {
                Surface::Torus { center: middle, axis, major, minor }
            };
        }
        let ((h, r), (g, s)) = (flat(p), flat(q));
        let size = (h - g).abs() + (r - s).abs();
        if (h - g).abs() < 1e-9 * size {
            let up = (a.at - p).dot(axis);
            Surface::Plane { origin: p, normal: if up > 0.0 { -axis } else { axis } }
        } else if (r - s).abs() < 1e-9 * size {
            Surface::Cylinder { origin: center, axis, radius: r }
        } else {
            // Where the slope reaches the axis.
            let tip = h - r * (g - h) / (s - r);
            let up = if (h + g) / 2.0 > tip { axis } else { -axis };
            Surface::Cone { apex: center + axis * tip, axis: up, half_angle: libm::atan2((r - s).abs(), (h - g).abs()) }
        }
    }
}

#[derive(Clone)]
enum Stop {
    /// Something else is joined there, in this corner of the part.
    Open(u32),
    /// Closed by this patch.
    Wall(Patch),
}

impl Stop {
    fn open(&self) -> Option<u32> {
        if let Stop::Open(v) = self { Some(*v) } else { None }
    }
}

/// A strip as a row of cross-sections, before it becomes triangles.
struct Row {
    strip: usize,
    sections: Vec<Vec<Vec3>>,
    ends: [Option<Stop>; 2],
    /// Cut off by the planes of these faces when it is a solid.
    trims: Vec<FaceId>,
}

impl Row {
    /// Do the balls at both ends meet, with nothing left between them?
    fn is_empty(&self) -> bool {
        self.sections.len() == 2 && self.sections[0] == self.sections[1]
    }
}

/// Rounds or bevels edges. Edges that go on without a kink are changed along with the given ones (see `smooth_chain`).
///
/// New faces get `step`, and a role that depends only on the two faces next to them (`role_along`).
/// `DoesNotFit` with the place, and in `Place::number` the largest size that does fit. `NotPossible` for edges that are neither
/// straight nor circular, or that end in a corner that is not known yet.
pub fn blend(s: &Solid, edges: &[EdgeId], how: &Blend, detail: Detail, step: u32, job: &Job) -> Result<Solid> {
    job.stage(Stage::Making, 0.0);
    detail.check()?;
    let sizes = match *how {
        Blend::Round { radius } => [radius; 2],
        Blend::Bevel { distance } => [distance; 2],
        Blend::BevelUneven { face, distance, other } => {
            super::face_ok(s, face)?;
            [distance, other]
        }
    };
    if !sizes.iter().all(|x| *x > 0.0 && *x <= crate::FARTHEST) {
        return Err(Error::bad(format!("{how:?}")));
    }
    if let Some(e) = edges.iter().find(|e| **e as usize >= s.edges().len()) {
        return Err(Error::bad(format!("there is no edge {e}")));
    }
    if edges.is_empty() {
        return Ok(s.clone());
    }
    let least = 256.0 * s.tolerance();
    let small = sizes[0].min(sizes[1]);
    if small < least {
        let mut e = Error::new(ErrorKind::DoesNotFit, "too small for a part of this size").number(least * how.size() / small);
        e.place.edges.extend(edges);
        return Err(e);
    }
    let size = how.size();
    let inner = |inner: bool| smooth_chain(s, edges).iter().all(|&e| s.edges()[e as usize].inner == inner);
    let change = if inner(false) {
        Change::Less
    } else if inner(true) {
        Change::More
    } else {
        Change::Any
    };
    super::largest(size, least * size / small, |x| {
        let done = blended(s, edges, &how.scaled(x / size), detail, step, job)?;
        super::second_look(s, done, change, []).map_err(|mut e| {
            e.place.edges.extend(edges);
            e
        })
    })
}

/// The same for edges of several steps at once, which is much quicker than one step after the other. Each step has a box around its edges and all that
/// becomes of them, and no two boxes touch: so the new faces get the step in whose box they are.
pub fn blend_apart(s: &Solid, edges: &[EdgeId], how: &Blend, detail: Detail, places: &[(u32, Box3)], job: &Job) -> Result<Solid> {
    let Some(&(first, _)) = places.first() else { return Ok(s.clone()) };
    let out = blend(s, edges, how, detail, first, job)?;
    if places.len() == 1 {
        return Ok(out);
    }
    let b = out.body();
    let mut where_is: Vec<Option<Vec3>> = vec![None; b.patches.len()];
    for (t, p) in b.patch.iter().enumerate() {
        let p = *p as usize;
        if where_is[p].is_none() && b.patches[p].origin.step == first {
            let [x, y, z] = b.corners(t as u32);
            where_is[p] = Some((x + y + z) / 3.0);
        }
    }
    let mut raw = b.raw();
    for (p, at) in raw.patches.iter_mut().zip(where_is) {
        let Some(at) = at else { continue };
        let inside = |b: &Box3| (0..3).all(|i| at[i] >= b.min[i] && at[i] <= b.max[i]);
        let Some(of) = places.iter().find(|x| inside(&x.1)) else {
            return Err(Error::internal("a new face belongs to none of the steps").at(at));
        };
        p.origin.step = of.0;
    }
    // (only names were changed)
    raw.proven = raw.pos.len() as u32;
    Solid::from_raw(raw)
}

/// One edge after the other where the order matters, as long as there are some.
fn blended(s: &Solid, edges: &[EdgeId], how: &Blend, detail: Detail, step: u32, job: &Job) -> Result<Solid> {
    // An edge as something that can be found again: the names of its faces, and where it is.
    let mut now = s.clone();
    let mut left: Vec<EdgeId> = smooth_chain(s, edges);
    let mut how = *how;
    // For messages: the numbers of the caller's solid.
    let mut first = true;
    loop {
        job.check()?;
        let (odd, wait) = in_order(&now, &left);
        let (these, later): (Vec<EdgeId>, Vec<EdgeId>) =
            left.iter().partition(|e| wait.is_empty() || (odd.contains(e) && !wait.contains(e)));
        if these.is_empty() {
            let e = left[0];
            return Err(cannot(
                "these edges cannot be changed together; try one after the other",
                e,
                now.edges()[e as usize].center,
            ));
        }
        let forget = |mut e: Error| {
            if !first {
                e.place.edges.clear();
                e.place.faces.clear();
            }
            e
        };
        let next = pass(&now, &these, &how, detail, step, job).map_err(forget)?;
        if later.is_empty() {
            return Ok(next);
        }
        left = later.iter().flat_map(|&e| again(&now, e, &next)).collect();
        if !how.is_round() {
            // Around a rounding the others run on by themselves; around a bevel there is a kink, and the new edge has to be named.
            left.extend(around_bevels(&now, &these, &later, &next, step));
            left.sort_unstable();
            left.dedup();
        }
        if let Blend::BevelUneven { face, distance, other } = how {
            let f = &now.faces()[face as usize];
            let Some(face) = next.find_face(f.name, f.center) else {
                return Err(Error::new(ErrorKind::NotPossible, "the face of the first distance is gone").at(f.center));
            };
            how = Blend::BevelUneven { face, distance, other };
        }
        if left.is_empty() {
            return Ok(next);
        }
        left = smooth_chain(&next, &left);
        now = next;
        first = false;
    }
}

/// Where two outer edges and an inner one meet (or the other way around), the odd one goes first, and the others then run around
/// its rounding without a kink. Gives the odd ones, and those that have to wait for one.
fn in_order(s: &Solid, list: &[EdgeId]) -> (HashSet<EdgeId>, HashSet<EdgeId>) {
    let (mut first, mut wait) = (HashSet::new(), HashSet::new());
    for around in ends(s).values() {
        let sharp: Vec<EdgeId> = around.iter().copied().filter(|&e| !s.edges()[e as usize].smooth).collect();
        let inner = sharp.iter().filter(|&&e| s.edges()[e as usize].inner).count();
        if sharp.len() != 3 || inner == 0 || inner == 3 {
            continue;
        }
        let odd = sharp.iter().find(|&&e| s.edges()[e as usize].inner == (inner == 1));
        if let Some(odd) = odd.filter(|e| list.contains(e)) {
            let n = wait.len();
            wait.extend(sharp.iter().filter(|e| *e != odd && list.contains(e)));
            if wait.len() > n {
                first.insert(*odd);
            }
        }
    }
    (first, wait)
}

/// The edges between the faces that waiting edges share and the bevels that were made first.
fn around_bevels(old: &Solid, done: &[EdgeId], later: &[EdgeId], new: &Solid, step: u32) -> Vec<EdgeId> {
    let origin = |f: &crate::Face| Origin { step: f.name.step, role: f.name.role };
    let of = |s: &Solid, e: EdgeId| s.edges()[e as usize].faces.map(|f| origin(&s.faces()[f as usize]));
    let ends = |e: EdgeId| {
        let c = &old.edges()[e as usize].corners;
        [c[0], c[c.len() - 1]]
    };
    let mut wanted: HashSet<(Origin, Origin, bool)> = HashSet::new();
    for &d in done {
        let [a, b] = of(old, d);
        let bevel = Origin { step, role: role_along(a, b) };
        for &l in later.iter().filter(|l| ends(**l).iter().any(|v| ends(d).contains(v))) {
            // The bevel lies along two of the three faces of the corner; the third one has the new edge.
            for f in of(old, l).into_iter().filter(|f| *f != a && *f != b) {
                wanted.insert((bevel, f, old.edges()[l as usize].inner));
            }
        }
    }
    let is = |e: &EdgeId| {
        let [a, b] = of(new, *e);
        let edge = &new.edges()[*e as usize];
        !edge.smooth && (wanted.contains(&(a, b, edge.inner)) || wanted.contains(&(b, a, edge.inner)))
    };
    (0..new.edges().len() as EdgeId).filter(is).collect()
}

/// Finds what is left of an edge in the changed solid.
fn again(old: &Solid, e: EdgeId, new: &Solid) -> Vec<EdgeId> {
    let edge = &old.edges()[e as usize];
    let name = |s: &Solid, f: FaceId| {
        let n = s.faces()[f as usize].name;
        (n.step, n.role)
    };
    let key = |s: &Solid, f: [FaceId; 2]| {
        let (a, b) = (name(s, f[0]), name(s, f[1]));
        (a.min(b), a.max(b))
    };
    let want = key(old, edge.faces);
    let tol = 16.0 * old.tolerance().max(new.tolerance());
    let at: Vec<Vec3> = edge.corners.iter().map(|&v| old.positions()[v as usize]).collect();
    let near = |p: Vec3| {
        let n = at.len();
        (0..if edge.closed { n } else { n - 1 }).any(|i| crate::geom::point_segment(p, at[i], at[(i + 1) % n]).0 <= tol)
    };
    let fits = |x: &crate::Edge| key(new, x.faces) == want && x.corners.iter().all(|&v| near(new.positions()[v as usize]));
    new.edges().iter().enumerate().filter(|(_, x)| fits(x)).map(|(i, _)| i as EdgeId).collect()
}

/// All these edges at once.
fn pass(s: &Solid, list: &[EdgeId], how: &Blend, detail: Detail, step: u32, job: &Job) -> Result<Solid> {
    let strips: Vec<Strip> = list.iter().map(|&e| Strip::new(s, e, how, detail, step)).collect::<Result<_>>()?;
    let ends = ends(s);
    let mut balls: HashMap<u32, Vec<usize>> = HashMap::new();
    let mut rows = Vec::with_capacity(strips.len());
    for i in 0..strips.len() {
        rows.push(row(s, &strips, i, &ends, how.is_round(), &mut balls)?);
    }
    let mut balls: Vec<(u32, Vec<usize>)> = balls.into_iter().collect();
    balls.sort_unstable();
    let mut out = s.clone();
    for convex in [false, true] {
        let tools = solids(s, &strips, &rows, &balls, convex, how.is_round(), step, job)?;
        if tools.is_empty() {
            continue;
        }
        let tool = combine::join_all(&tools, job)?.solid;
        let o = if convex { combine::cut(&out, &tool, job)? } else { combine::join(&out, &tool, job)? };
        if o.effect != combine::Effect::Changed {
            let t = strips.iter().find(|t| t.convex == convex).unwrap_or(&strips[0]);
            return Err(too_large("nothing would be left there", t.edge, t.spots[0].at));
        }
        out = o.solid;
    }
    let gone: Vec<bool> = rows.iter().map(Row::is_empty).collect();
    fits(s, &strips, &gone, &out, &ends)?;
    if let Some(p) = super::unsound(&out, step, job)? {
        return Err(too_large("something else of the part would be touched", strips[0].edge, p));
    }
    without_hidden(out)
}

/// How does the strip end, and which cross-sections does it have?
fn row(
    s: &Solid,
    strips: &[Strip],
    i: usize,
    ends: &HashMap<u32, Vec<EdgeId>>,
    round: bool,
    balls: &mut HashMap<u32, Vec<usize>>,
) -> Result<Row> {
    let t = &strips[i];
    let mut r = Row { strip: i, sections: t.spots.iter().map(|x| t.section(x)).collect(), ends: [None, None], trims: Vec::new() };
    // Cross-sections inside out would be a strip through the axis.
    if let Some((center, axis, _)) = t.circle {
        let least = |x: &Spot| {
            let out = (x.at - center).unit();
            t.section(x).iter().map(|p| (*p - center).dot(out - axis * out.dot(axis))).fold(f64::INFINITY, f64::min)
        };
        if least(&t.spots[0]) < -s.tolerance() {
            return Err(too_large("larger than the round edge allows", t.edge, t.spots[0].at));
        }
    }
    if t.closed {
        return Ok(r);
    }
    for end in 0..2 {
        let Some((v, _)) = tip(s, t.edge, end) else { continue };
        let k = [0, r.sections.len() - 1][end];
        let way = t.way(end);
        match how_it_ends(s, strips, i, end, v, &ends[&v], round, balls)? {
            End::Joined if balls.get(&v).is_some_and(|b| b.contains(&i)) => {
                // Back to where the ball begins.
                let back = ball_center(s, strips, &balls[&v], v)?.0.dot(way);
                if back > 0.0 {
                    return Err(cannot("the ball for this corner would lie beside the edge", t.edge, t.spots[0].at));
                }
                r.sections[k].iter_mut().for_each(|p| *p += way * back);
                r.ends[end] = Some(Stop::Open(v));
            }
            End::Joined => r.ends[end] = Some(Stop::Open(v)),
            End::Mitre(n) => {
                let at = s.positions()[v as usize];
                r.sections[k].iter_mut().for_each(|p| *p += way * ((at - *p).dot(n) / way.dot(n)));
                r.ends[end] = Some(Stop::Open(v));
            }
            End::Plane(f) => {
                let face = &s.faces()[f as usize];
                let Surface::Plane { origin, normal } = face.surface else { return Err(Error::internal("not flat")) };
                let own = Origin { step: face.name.step, role: face.name.role };
                if t.circle.is_none() {
                    let up = way.dot(normal);
                    r.sections[k].iter_mut().for_each(|p| *p += way * ((origin - *p).dot(normal) / up));
                    let cap = Patch::new(own.step, own.role, Surface::Plane { origin, normal: normal * up.signum() });
                    r.ends[end] = Some(Stop::Wall(cap));
                } else {
                    // Further around until all of it is past the plane.
                    let side = (t.spots[k.min(t.spots.len() - 1)].at + way - origin).dot(normal).signum();
                    past(s, t, &mut r, end, |p| (p - origin).dot(normal) * side)?;
                    r.trims.push(f);
                }
            }
            End::Past => {
                let reach = t.shape.iter().fold(0.0, |a: f64, x| a.max(x.x).max(x.y));
                let others = faces_at(s, v).into_iter().filter(|f| !t.faces.contains(f));
                let others: Vec<&Surface> = others.map(|f| &s.faces()[f as usize].surface).collect();
                if t.circle.is_some() {
                    return Err(cannot("a round edge that ends at a curved face", t.edge, s.positions()[v as usize]));
                }
                // Where does each line of the strip leave the part? It has to go on that far. If the same edge goes on behind a
                // hole and is changed as well, up to there.
                let at = t.spots[k].at;
                let beyond = strips.iter().enumerate().filter(|x| x.0 != i && x.1.circle.is_none() && x.1.name == t.name);
                let gap =
                    |p: Vec3| Some((p - at).dot(way)).filter(|d| *d > 0.0 && (p - at - way * *d).length() < 4.0 * s.tolerance());
                let next = beyond.flat_map(|x| &x.1.spots).filter_map(|x| gap(x.at)).fold(f64::INFINITY, f64::min);
                let mut far = if next < f64::INFINITY { next } else { 0.0 };
                let mut lost = None;
                for p in r.sections[k].iter().filter(|_| next == f64::INFINITY) {
                    let gap = |o: &&Surface| slide(o, *p, way).map(|q| (q - *p).dot(way));
                    let g = others.iter().filter_map(gap).filter(|g| g.abs() < 8.0 * reach).fold(f64::INFINITY, f64::min);
                    if g == f64::INFINITY {
                        lost = Some(*p);
                        break;
                    }
                    far = g.max(far);
                }
                if let Some(p) = lost {
                    // These faces end somewhere, and others follow. Then the part itself is asked, for places all over the strip.
                    let l = &r.sections[k];
                    let n = l.len();
                    let rim = (1..n - 1).flat_map(|i| [0.1, 0.3, 0.5, 0.7, 0.9].map(|x| l[i].lerp(l[i + 1], x)));
                    let b = s.body();
                    for q in rim.flat_map(|q| [0.02, 0.3, 0.6].map(|x| q.lerp(l[0], x))) {
                        if (b.winding(q) > 0) != t.convex {
                            continue;
                        }
                        match b.first_hit(q, way) {
                            Some((_, d)) if d < 4.0 * reach => far = far.max(d + 0.05 * reach),
                            // A smaller one could end there.
                            _ => return Err(too_large("the faces at the end of this edge are too crooked", t.edge, p)),
                        }
                    }
                }
                let far = far + 0.01 * reach + 64.0 * s.tolerance();
                r.sections[k].iter_mut().for_each(|p| *p += way * far);
                r.ends[end] = Some(Stop::Wall(Patch::new(HIDDEN, 2, Surface::Plane { origin: r.sections[k][0], normal: way })));
            }
        }
    }
    // Is there anything left between the ends?
    if t.circle.is_none() {
        let way = t.way(1);
        let length = |i: usize| (r.sections[1][i] - r.sections[0][i]).dot(way);
        let tol = 4.0 * s.tolerance();
        if (0..t.shape.len()).all(|i| length(i).abs() <= tol) {
            // The balls at both ends meet in the middle: exactly nothing is left between them.
            r.sections[1] = r.sections[0].clone();
        } else if (0..t.shape.len()).any(|i| length(i) <= tol) {
            return Err(too_large("the edge is too short", t.edge, s.edges()[t.edge as usize].center));
        }
    }
    Ok(r)
}

/// Makes a round strip longer until all of it is on the far side.
fn past(s: &Solid, t: &Strip, r: &mut Row, end: usize, side: impl Fn(Vec3) -> f64) -> Result<()> {
    let n = t.spots.len();
    let (last, before) = if end == 0 { (&t.spots[0], &t.spots[1]) } else { (&t.spots[n - 1], &t.spots[n - 2]) };
    let Some((center, axis, _)) = t.circle else { return Ok(()) };
    let (a, b) = (before.at - center, last.at - center);
    let step = libm::atan2(a.cross(b).dot(axis), a.dot(b));
    let v = s.edges()[t.edge as usize].corners[if end == 0 { 0 } else { s.edges()[t.edge as usize].corners.len() - 1 }];
    let at = s.positions()[v as usize];
    let margin = 64.0 * s.tolerance();
    let mut turn = 0.0;
    for _ in 0..200 {
        // The triangles of the round face go on in a straight line up to the next corner of the circle.
        let on_chord = turn == 0.0 && at.distance(last.at) > 4.0 * s.tolerance();
        turn += if on_chord {
            let way = (at - last.at).unit();
            let far = last.at - way * (2.0 * b.dot(way));
            libm::atan2(b.cross(far - center).dot(axis), b.dot(far - center))
        } else {
            step
        };
        if turn.abs() > 1.6 {
            break;
        }
        let x = t.section(&t.turned(last, turn));
        let done = x.iter().all(|p| side(*p) > margin);
        if end == 0 {
            r.sections.insert(0, x);
        } else {
            r.sections.push(x);
        }
        if done {
            let x = &r.sections[if end == 0 { 0 } else { r.sections.len() - 1 }];
            r.ends[end] = Some(Stop::Wall(Patch::new(HIDDEN, 2, Surface::Plane { origin: x[0], normal: t.way(end) })));
            return Ok(());
        }
    }
    Err(cannot("this round edge ends too slanted", t.edge, at))
}

pub(super) fn faces_at(s: &Solid, v: u32) -> Vec<FaceId> {
    let b = s.body();
    let mut l: Vec<FaceId> = b.fan(b.first_sides()[v as usize]).map(|h| s.face_of_triangle()[h as usize / 3]).collect();
    l.sort_unstable();
    l.dedup();
    l
}

#[allow(clippy::too_many_arguments)]
fn how_it_ends(
    s: &Solid,
    strips: &[Strip],
    i: usize,
    end: usize,
    v: u32,
    around: &[EdgeId],
    round: bool,
    balls: &mut HashMap<u32, Vec<usize>>,
) -> Result<End> {
    let t = &strips[i];
    let at = s.positions()[v as usize];
    let find = |e: EdgeId| strips.iter().position(|x| x.edge == e);
    if around.iter().any(|&o| find(o).is_some() && goes_on(s, t.edge, end, o)) {
        return Ok(End::Joined);
    }
    let edge = |e: EdgeId| &s.edges()[e as usize];
    let others: Vec<EdgeId> = around.iter().copied().filter(|e| *e != t.edge).collect();
    let faces: Vec<FaceId> = faces_at(s, v).into_iter().filter(|f| !t.faces.contains(f)).collect();
    let pure = others.iter().all(|&e| edge(e).smooth || edge(e).inner != t.convex);
    let flat = |f: FaceId| matches!(s.faces()[f as usize].surface, Surface::Plane { .. });
    if let ([f], [a, b]) = (&faces[..], &others[..]) {
        let chosen: Vec<usize> = [*a, *b].into_iter().filter_map(find).collect();
        let lines = chosen.iter().all(|&k| strips[k].circle.is_none()) && t.circle.is_none();
        if round && pure && chosen.len() == 2 && lines && !edge(*a).smooth && !edge(*b).smooth {
            balls.entry(v).or_insert_with(|| {
                let mut l = vec![i, chosen[0], chosen[1]];
                l.sort_unstable();
                l
            });
            return Ok(End::Joined);
        }
        // Two outer edges around an inner corner, or the other way around.
        if !pure
            && let [k] = chosen[..]
            && strips[k].convex == t.convex
        {
            let o = &strips[k];
            let far = if tip(s, o.edge, 0).is_some_and(|x| x.0 == v) { o.way(0) } else { o.way(1) };
            let same = o.shape.len() == t.shape.len() && {
                let l = |t: &Strip| t.spots[0].into[0].dot(t.spots[0].into[1]);
                (l(o) - l(t)).abs() < 1e-9
            };
            if !lines || !same {
                return Err(cannot("two edges meet here in an inner corner that is not even", t.edge, at));
            }
            return Ok(End::Mitre((t.way(end) - far).unit()));
        }
        if flat(*f) {
            let Surface::Plane { normal, .. } = s.faces()[*f as usize].surface else { return Err(Error::internal("not flat")) };
            if t.way(end).dot(normal).abs() < 0.05 {
                return Err(cannot("this edge ends in a very slanted face", t.edge, at));
            }
            return Ok(End::Plane(*f));
        }
    }
    if pure {
        return Ok(End::Past);
    }
    Err(cannot("too many different edges meet at the end of this one", t.edge, at))
}

/// The center of the ball that touches the three faces of a corner, seen from the corner, and the faces' normals.
fn ball_center(s: &Solid, strips: &[Strip], three: &[usize], v: u32) -> Result<(Vec3, [(FaceId, Vec3); 3])> {
    let t = &strips[three[0]];
    let at = s.positions()[v as usize];
    let mut n = [(0, Vec3::ZERO); 3];
    let f = faces_at(s, v);
    for (n, f) in n.iter_mut().zip(&f) {
        let Surface::Plane { normal, .. } = s.faces()[*f as usize].surface else { return Err(Error::internal("not flat")) };
        *n = (*f, normal);
    }
    let [a, b, c] = n.map(|x| x.1);
    let det = a.dot(b.cross(c));
    let r = t.place(&t.spots[0], t.ball).distance(t.place(&t.spots[0], t.shape[1]));
    if f.len() != 3 || det.abs() < 0.02 {
        return Err(cannot("the faces of this corner are too flat to each other", t.edge, at));
    }
    let r = if t.convex { -r } else { r };
    Ok(((b.cross(c) + c.cross(a) + a.cross(b)) * (r / det), n))
}

/// Makes solids of the strips for outer or inner edges.
#[allow(clippy::too_many_arguments)]
fn solids(
    s: &Solid,
    strips: &[Strip],
    rows: &[Row],
    balls: &[(u32, Vec<usize>)],
    convex: bool,
    round: bool,
    step: u32,
    job: &Job,
) -> Result<Vec<Solid>> {
    let mine: Vec<&Row> = rows.iter().filter(|r| strips[r.strip].convex == convex).collect();
    // A strip that has to be cut to length is made alone. What is joined to it needs an end wall then.
    let lonely: HashSet<u32> =
        mine.iter().filter(|r| !r.trims.is_empty()).flat_map(|r| r.ends.iter().flatten().filter_map(Stop::open)).collect();
    let mut g = Groups::new(rows.len());
    let mut at: HashMap<u32, usize> = HashMap::new();
    for r in &mine {
        for v in r.ends.iter().flatten().filter_map(Stop::open).filter(|v| !lonely.contains(v)) {
            g.join(*at.entry(v).or_insert(r.strip) as u32, r.strip as u32);
        }
    }
    let mut groups: Vec<(u32, Vec<&Row>)> = Vec::new();
    for r in mine {
        let l = g.find(r.strip as u32);
        match groups.iter_mut().find(|x| x.0 == l) {
            Some(x) => x.1.push(r),
            None => groups.push((l, vec![r])),
        }
    }
    // No group knows of another: on as many cores as there are, in the same order.
    let one = |group: Vec<&Row>| -> Result<Vec<Solid>> {
        let mut out = Vec::new();
        job.check()?;
        let first = &strips[group[0].strip];
        // In one piece, or if the strips overlap somewhere, one by one.
        let near: Vec<&(u32, Vec<usize>)> = balls.iter().filter(|b| group.iter().any(|r| r.strip == b.1[0])).collect();
        let make = |rows: &[&Row], balls: &[&(u32, Vec<usize>)], alone: Option<&HashSet<u32>>| -> Result<Option<Solid>> {
            let mut x = Net { m: Builder::default(), same: Groups::new(0), open: HashMap::new(), tol: s.tolerance() };
            for r in rows {
                x.row(&strips[r.strip], r, alone.unwrap_or(&lonely), round)?;
            }
            for (v, three) in balls {
                x.ball(s, strips, three, *v, step, alone.is_some())?;
            }
            match x.done() {
                Ok(x) => {
                    let all: Vec<u32> = (0..x.triangles().len() as u32).collect();
                    Ok((x.volume() > 0.0 && !x.body().runs_into_itself(&all)).then_some(x))
                }
                Err(e) if e.kind == ErrorKind::NotPossible => Err(e),
                Err(_) => Ok(None),
            }
        };
        let mut solid = match make(&group, &near, None)? {
            Some(x) => x,
            None => {
                let ends = group.iter().flat_map(|r| r.ends.iter().flatten().filter_map(Stop::open));
                let alone: HashSet<u32> = ends.chain(lonely.iter().copied()).collect();
                let pass = || too_large("the roundings would run into each other", first.edge, first.spots[0].at);
                for r in group.iter().filter(|r| group.len() > 1 && !r.is_empty()) {
                    out.push(make(&[r], &[], Some(&alone))?.ok_or_else(pass)?);
                }
                for b in &near {
                    out.push(make(&[], &[b], Some(&alone))?.ok_or_else(pass)?);
                }
                if group.len() == 1 && near.is_empty() {
                    return Err(pass());
                }
                return Ok(out);
            }
        };
        for f in group.iter().flat_map(|r| &r.trims) {
            let face = &s.faces()[*f as usize];
            let Surface::Plane { origin, normal } = face.surface else { continue };
            // The end of the edge lies in this plane: the strip is on the side of its middle.
            let mid = s.edges()[first.edge as usize].center;
            let n = if (mid - origin).dot(normal) > 0.0 { -normal } else { normal };
            let (_, below) = split_by_plane(&solid, origin, n, HIDDEN - 1, job)?;
            let mut raw = below.solid.body().raw();
            for p in raw.patches.iter_mut().filter(|p| p.origin.step == HIDDEN - 1) {
                p.origin = Origin { step: face.name.step, role: face.name.role };
            }
            solid = Solid::from_raw(raw)?;
        }
        out.push(solid);
        Ok(out)
    };
    let groups = groups.into_iter().map(|g| g.1);
    let all: Vec<Vec<Solid>> = if groups.len() < 4 { groups.map(one).collect::<Result<_>>()? } else { groups.collect::<Vec<_>>().into_par_iter().map(one).collect::<Result<_>>()? };
    Ok(all.concat())
}

/// Strips and balls become one closed mesh.
struct Net {
    m: Builder,
    /// Corners that are the same.
    same: Groups,
    /// Cross-sections that wait for the other half.
    open: HashMap<u32, Vec<Vec<u32>>>,
    tol: f64,
}

impl Net {
    fn section(&mut self, list: &[Vec3]) -> Vec<u32> {
        let l: Vec<u32> = list.iter().map(|p| self.m.corner(*p)).collect();
        self.same.grow(self.m.raw.pos.len());
        l
    }
    /// Draws two cross-sections together, whichever way around the second one is.
    fn meet(&mut self, v: u32, now: Vec<u32>) -> Result<()> {
        let at = |x: u32| self.m.raw.pos[x as usize];
        let list = self.open.entry(v).or_default();
        let close = |a: &[u32], b: &[u32], flip: bool| {
            a.len() == b.len()
                && (0..a.len()).all(|i| {
                    let j = if flip && i > 0 { a.len() - i } else { i };
                    at(a[i]).distance(at(b[j])) <= 16.0 * self.tol
                })
        };
        for k in 0..list.len() {
            for flip in [false, true] {
                if close(&list[k], &now, flip) {
                    let old = list.swap_remove(k);
                    for i in 0..old.len() {
                        self.same.join(old[i], now[if flip && i > 0 { old.len() - i } else { i }]);
                    }
                    return Ok(());
                }
            }
        }
        list.push(now);
        Ok(())
    }

    fn row(&mut self, t: &Strip, r: &Row, lonely: &HashSet<u32>, round: bool) -> Result<()> {
        let n = t.shape.len();
        let sections: Vec<Vec<u32>> = r.sections.iter().map(|x| self.section(x)).collect();
        let spot = &t.spots[0];
        let plane = |p: Vec3, q: Vec3, r: Vec3| Surface::Plane { origin: p, normal: (q - p).cross(r - p).unit() };
        // Corners in the order left, rounding, right run counter-clockwise when the edge comes towards us?
        let ccw = spot.into[0].cross(spot.into[1]).dot(t.way(0)) < 0.0;
        let (p, q) = (r.sections[0].as_slice(), r.sections[1].as_slice());
        let wall = |i: usize, j: usize| match (&t.circle, ccw) {
            // Along a round edge it is part of a cylinder or cone, or flat: nobody has to know, as it will not be seen.
            (Some(_), _) => Surface::Free,
            (None, true) => plane(p[i], p[j], q[j]),
            (None, false) => plane(p[j], p[i], q[i]),
        };
        let own = Patch::new(t.name.step, t.name.role, t.surface(round));
        self.m.raw.patches.push(own);
        let own = self.m.raw.patches.len() as u32 - 1;
        let left = self.m.patch(hidden(0).step, 0, wall(0, 1));
        let right = self.m.patch(hidden(1).step, 1, wall(n - 1, 0));
        let count = sections.len();
        // Points on the axis of a round edge are one.
        for k in 1..count {
            for i in 0..n {
                let (a, b) = (sections[k - 1][i], sections[k][i]);
                if self.m.raw.pos[a as usize].distance(self.m.raw.pos[b as usize]) <= self.tol {
                    self.same.join(a, b);
                }
            }
        }
        // The tip of a half ball only touches the flat face: two corners in one place.
        let mut walls = sections.clone();
        for i in [1, n - 1] {
            let (a, b) = (sections[0][i], sections[1][i]);
            if t.closed && self.same.find(a) == self.same.find(b) {
                let tip = self.m.corner(self.m.raw.pos[a as usize]);
                self.same.grow(self.m.raw.pos.len());
                walls.iter_mut().for_each(|w| w[i] = tip);
            }
        }
        for k in 0..if t.closed { count } else { count - 1 } {
            for i in 0..n {
                let j = (i + 1) % n;
                let patch = if i == 0 {
                    left
                } else if j == 0 {
                    right
                } else {
                    own
                };
                let from = if patch == own { &sections } else { &walls };
                let (a, b) = (&from[k], &from[(k + 1) % count]);
                if ccw {
                    self.m.quad(a[i], a[j], b[j], b[i], patch);
                } else {
                    self.m.quad(a[j], a[i], b[i], b[j], patch);
                }
            }
        }
        for (end, x) in r.ends.iter().enumerate() {
            let list = &sections[[0, count - 1][end]];
            let patch = match x {
                None => continue,
                Some(Stop::Open(v)) if !lonely.contains(v) => {
                    self.meet(*v, list.clone())?;
                    continue;
                }
                Some(Stop::Open(_)) => {
                    Patch::new(HIDDEN, 2, Surface::Plane { origin: r.sections[[0, count - 1][end]][0], normal: t.way(end) })
                }
                Some(Stop::Wall(p)) => p.clone(),
            };
            self.m.raw.patches.push(patch);
            let patch = self.m.raw.patches.len() as u32 - 1;
            // Everything can be seen from the edge.
            for i in 1..n - 1 {
                if ccw == (end == 1) {
                    self.m.tri(list[0], list[i], list[i + 1], patch);
                } else {
                    self.m.tri(list[0], list[i + 1], list[i], patch);
                }
            }
        }
        Ok(())
    }

    /// The corner between three roundings: what lies outside of the ball that touches all three faces.
    fn ball(&mut self, s: &Solid, strips: &[Strip], three: &[usize], v: u32, step: u32, alone: bool) -> Result<()> {
        let at = s.positions()[v as usize];
        let (center, normals) = ball_center(s, strips, three, v)?;
        let t = &strips[three[0]];
        let radius = t.place(&t.spots[0], t.ball).distance(t.place(&t.spots[0], t.shape[1]));
        let c = at + center;
        let corner = self.section(&[at])[0];
        let origins = normals.map(|x| {
            let n = s.faces()[x.0 as usize].name;
            Origin { step: n.step, role: n.role }
        });
        let ball = self.m.patch(step, role(3, &origins), Surface::Sphere { center: c, radius });
        let sign = if t.convex { 1.0 } else { -1.0 };
        // The three cross-sections where the strips begin, and the three points where the ball touches the faces.
        let mut lines: Vec<(u32, u32)> = Vec::new();
        let mut rim: Vec<u32> = Vec::new();
        let mut on_edge: [Vec<(u32, u32)>; 3] = Default::default();
        for &i in three {
            let t = &strips[i];
            let way = if tip(s, t.edge, 0).is_some_and(|x| x.0 == v) { t.way(0) } else { t.way(1) };
            let spot = &t.spots[if tip(s, t.edge, 0).is_some_and(|x| x.0 == v) { 0 } else { t.spots.len() - 1 }];
            let list: Vec<Vec3> = t.section(spot).iter().map(|p| *p + way * center.dot(way)).collect();
            let list = self.section(&list);
            for (k, f) in normals.iter().enumerate() {
                if let Some(side) = t.faces.iter().position(|x| *x == f.0) {
                    on_edge[k].push((list[0], list[if side == 0 { 1 } else { list.len() - 1 }]));
                }
            }
            lines.extend(list[1..].windows(2).map(|w| (w[0], w[1])));
            rim.extend(&list[1..]);
            if !alone {
                self.meet(v, list)?;
                continue;
            }
            let pos = |i: usize| self.m.raw.pos[list[i] as usize];
            let patch = Surface::Plane { origin: pos(0), normal: -way };
            let ccw = (pos(1) - pos(0)).cross(pos(list.len() - 1) - pos(0)).dot(way) < 0.0;
            let patch = self.m.patch(HIDDEN, 2, patch);
            for w in list[1..].windows(2) {
                let (a, b) = if ccw { (w[0], w[1]) } else { (w[1], w[0]) };
                self.m.tri(list[0], a, b, patch);
            }
        }
        for (k, two) in on_edge.iter().enumerate() {
            let [(a, p), (b, q)] = two[..] else { return Err(Error::internal("a corner without three faces")) };
            self.same.join(p, q);
            let n = normals[k].1 * sign;
            let patch = self.m.patch(HIDDEN, 3 + k as u32, Surface::Plane { origin: at, normal: n });
            let pos = |x: u32| self.m.raw.pos[x as usize];
            if (pos(a) - at).cross(pos(p) - at).dot(n) > 0.0 {
                self.m.quad(corner, a, p, b, patch);
            } else {
                self.m.quad(corner, b, p, a, patch);
            }
        }
        // The ball, seen from its center: circles through the center of the view are straight lines there.
        let up = -center.unit();
        let x = up.any_normal();
        let y = up.cross(x);
        let mut used: Vec<u32> = rim.iter().map(|&r| self.same.find(r)).collect();
        used.sort_unstable();
        used.dedup();
        // Points between, in rows.
        let touch: Vec<Vec3> = normals.iter().map(|n| n.1 * (sign * radius)).collect();
        let rows = three.iter().map(|&i| strips[i].shape.len() - 2).max().unwrap_or(1);
        for i in 1..rows {
            for j in 1..rows - i {
                let k = rows - i - j;
                let d = (touch[0] * i as f64 + touch[1] * j as f64 + touch[2] * k as f64).unit();
                used.extend(self.section(&[c + d * radius]));
            }
        }
        let view = |p: Vec3| {
            let d = p - c;
            let h = d.dot(up);
            vec2(d.dot(x) / h, d.dot(y) / h)
        };
        let flat: Vec<Vec2> = used.iter().map(|&u| view(self.m.raw.pos[u as usize])).collect();
        let find: HashMap<u32, u32> = used.iter().enumerate().map(|(i, u)| (*u, i as u32)).collect();
        let mut wanted: Vec<(u32, u32)> =
            lines.iter().map(|l| (find[&self.same.find(l.0)], find[&self.same.find(l.1)])).filter(|l| l.0 != l.1).collect();
        // One way around: the outline of a round triangle.
        let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
        for (a, b) in &wanted {
            next.entry(*a).or_default().push(*b);
            next.entry(*b).or_default().push(*a);
        }
        let Some(&(start, second)) = wanted.first() else { return Err(Error::internal("the ball has no outline")) };
        let mut ring = vec![start];
        let (mut before, mut now) = (start, second);
        while now != start && ring.len() <= wanted.len() {
            ring.push(now);
            let Some(n) = next[&now].iter().copied().find(|n| *n != before) else { break };
            (before, now) = (now, n);
        }
        let area: f64 = (0..ring.len()).map(|i| flat[ring[i] as usize].cross(flat[ring[(i + 1) % ring.len()] as usize])).sum();
        if area < 0.0 {
            ring.reverse();
        }
        wanted = (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()])).collect();
        let (mut cdt, mut flaws) = (Cdt::new(), Vec::new());
        if !cdt.run(&flat, &wanted, self.tol / radius, &mut flaws) {
            return Err(Error::internal("the ball has no clean outline"));
        }
        for t in cdt.triangles() {
            // Seen from the center these are counter-clockwise from outside of the ball; the strip looks at the center.
            let [a, b, c] = t.corners.map(|i| used[i as usize]);
            self.m.tri(a, c, b, ball);
        }
        Ok(())
    }

    fn done(mut self) -> Result<Solid> {
        if self.open.values().any(|l| !l.is_empty()) {
            let (v, _) = self.open.iter().filter(|x| !x.1.is_empty()).min_by_key(|x| x.0).unwrap_or((&0, &Vec::new()));
            let at = self.open[v].first().map_or(Vec3::ZERO, |l| self.m.raw.pos[l[0] as usize]);
            return Err(Error::new(ErrorKind::NotPossible, "the angle between the faces changes along these edges").at(at));
        }
        let same = &mut self.same;
        let raw = &mut self.m.raw;
        let mut patch = Vec::with_capacity(raw.tri.len());
        let mut tri = Vec::with_capacity(raw.tri.len());
        for (t, p) in raw.tri.iter().zip(&raw.patch) {
            let t = t.map(|v| same.find(v));
            if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
                tri.push(t);
                patch.push(*p);
            }
        }
        (raw.tri, raw.patch) = (tri, patch);
        self.m.drop_unused();
        self.m.done()
    }
}

/// Is every new face where it belongs, next to the faces of its edge?
fn fits(s: &Solid, strips: &[Strip], gone: &[bool], out: &Solid, ends: &HashMap<u32, Vec<EdgeId>>) -> Result<()> {
    let origin = |f: &crate::Face| Origin { step: f.name.step, role: f.name.role };
    let of = |f: FaceId| {
        let f = &s.faces()[f as usize];
        std::iter::once(origin(f)).chain(f.also.iter().copied()).collect::<Vec<_>>()
    };
    if let Some(f) = out.faces().iter().find(|f| f.name.step == HIDDEN) {
        return Err(too_large("something else of the part is in the way", strips[0].edge, f.center));
    }
    let mut faces: HashMap<Origin, Vec<usize>> = HashMap::new();
    for (i, f) in out.faces().iter().enumerate() {
        faces.entry(origin(f)).or_default().push(i);
        f.also.iter().for_each(|o| faces.entry(*o).or_default().push(i));
    }
    let names: HashMap<Origin, usize> = strips.iter().enumerate().map(|(i, t)| (t.name, i)).collect();
    // `Edge::smooth` allows a few degrees, as meshes need. Roundings are exact.
    let smooth = |e: &crate::Edge| {
        let p = out.positions()[e.corners[0] as usize];
        let [a, b] = e.faces.map(|f| outward(out, f, p));
        e.smooth && matches!((a, b), (Some(a), Some(b)) if a.cross(b).length() < 0.0015)
    };
    let corners = |t: &Strip| -> Vec<u32> {
        let e = &s.edges()[t.edge as usize];
        if e.closed { Vec::new() } else { vec![e.corners[0], e.corners[e.corners.len() - 1]] }
    };
    for (t, gone) in strips.iter().zip(gone) {
        if *gone {
            continue;
        }
        let place = s.edges()[t.edge as usize].center;
        let Some(mine) = faces.get(&t.name) else {
            return Err(too_large("the new face would vanish", t.edge, place));
        };
        let tips = corners(t);
        let own = [of(t.faces[0]), of(t.faces[1])];
        let mut known: HashSet<Origin> = own.iter().flatten().copied().collect();
        // Edges with the same name can go on behind a hole.
        let all = strips.iter().filter(|x| x.name == t.name).flat_map(corners);
        known.extend(all.flat_map(|v| faces_at(s, v)).flat_map(of));
        // Faces of holes in the two faces: the rounding can run over them.
        for f in t.faces {
            for l in &s.faces()[f as usize].loops {
                if l.first().is_some_and(|e| super::is_island(s, f, e.0)) {
                    known.extend(l.iter().flat_map(|e| s.edges()[e.0 as usize].faces).flat_map(of));
                }
            }
        }
        let near: HashSet<EdgeId> = tips.iter().flat_map(|v| &ends[v]).copied().collect();
        // At the axis of a round edge the rounding only touches the face in a point.
        let on_axis = |k: usize| {
            let p = t.place(&t.spots[0], t.shape[[1, t.shape.len() - 1][k]]);
            t.circle.is_some_and(|(c, a, _)| (p - c).cross(a).length() <= 4.0 * s.tolerance())
        };
        let mut found = [on_axis(0), on_axis(1)];
        for &i in mine {
            // Exactly half of a narrow face on both of its edges: the two roundings are one.
            let f = &out.faces()[i];
            if std::iter::once(origin(f)).chain(f.also.iter().copied()).any(|o| o != t.name && names.contains_key(&o)) {
                found = [true; 2];
            }
            for (e, _) in out.faces()[i].loops.iter().flatten() {
                let e = &out.edges()[*e as usize];
                let g = &out.faces()[if e.faces[0] as usize == i { e.faces[1] } else { e.faces[0] } as usize];
                let theirs: Vec<Origin> = std::iter::once(origin(g)).chain(g.also.iter().copied()).collect();
                for (k, o) in own.iter().enumerate() {
                    found[k] |= o.iter().any(|x| theirs.contains(x));
                }
                if theirs.iter().any(|x| known.contains(x)) {
                    continue;
                }
                // Two roundings that are one have the names of both.
                let other: Vec<usize> = theirs.iter().filter_map(|o| names.get(o)).copied().collect();
                match other.first() {
                    Some(_) if other.iter().any(|k| near.contains(&strips[*k].edge)) => {}
                    // Two roundings can share a face completely.
                    Some(_) if smooth(e) => found = [true; 2],
                    _ if smooth(e) => {}
                    _ => return Err(too_large("it would run into other faces", t.edge, e.center)),
                }
            }
        }
        if found != [true; 2] {
            return Err(too_large("the faces beside this edge are too narrow", t.edge, place));
        }
    }
    Ok(())
}

/// Names of hidden walls can stay in the lists of faces that grew together.
pub(super) fn without_hidden(s: Solid) -> Result<Solid> {
    if !s.patches().iter().any(|p| p.also.iter().any(|o| o.step == HIDDEN)) {
        return Ok(s);
    }
    let mut raw = s.body().raw();
    raw.patches.iter_mut().for_each(|p| p.also.retain(|o| o.step != HIDDEN));
    Solid::from_raw(raw)
}
