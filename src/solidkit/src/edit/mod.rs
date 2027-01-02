//! Changing a finished solid directly: pulling faces, resizing holes, taking features away.
//!
//! First the corners are moved and the flat faces around are filled anew: the mesh stays as tidy as it was, and sloped
//! neighbors are extended. If that does not work out (the face runs into something else, or past the end of a wall), the
//! same is done by joining or cutting.

mod beside;
mod blend;
mod coarser;
mod field;
mod hollow;
mod remake;

pub use blend::{Blend, blend, blend_apart, role_along, smooth_chain};
pub use hollow::{hollow, role_inside};

use crate::body::{Origin, Patch, Raw, Solid};
use crate::combine::weave::flat_view;
use crate::combine::{self, Effect, Outcome};
use crate::error::{Error, ErrorKind, FaceId, Result};
use crate::geom::{Transform, Vec3};
use crate::job::{Job, Stage};
use crate::make::{self, Detail};
use crate::surface::Surface;
use crate::verify::Change;
use remake::Remake;
use std::collections::{HashMap, HashSet};

fn face_ok(s: &Solid, f: FaceId) -> Result<()> {
    if (f as usize) < s.faces().len() { Ok(()) } else { Err(Error::bad(format!("there is no face {f}"))) }
}

/// Moves a flat face along its normal: outward for a positive distance, inward for a negative one. Walls around it follow, and
/// roundings into which it runs smoothly come along, as long as the walls behind them are long enough.
pub fn pull(s: &Solid, face: FaceId, distance: f64, step: u32, job: &Job) -> Result<Solid> {
    second_look(s, pulled(s, face, distance, step, job)?, if distance > 0.0 { Change::More } else { Change::Less }, [face])
}

fn pulled(s: &Solid, face: FaceId, distance: f64, step: u32, job: &Job) -> Result<Solid> {
    job.stage(Stage::Making, 0.0);
    face_ok(s, face)?;
    let f = &s.faces()[face as usize];
    let Surface::Plane { origin, normal } = f.surface else {
        return Err(Error::new(ErrorKind::NotPossible, "only flat faces can be pulled").at_faces([face]));
    };
    if !distance.is_finite() || distance.abs() > crate::FARTHEST {
        return Err(Error::bad(format!("distance {distance}")));
    }
    if distance.abs() <= s.tolerance() {
        return Ok(s.clone());
    }
    // Roundings beside it come along.
    if let Some(n) = beside::pull(s, face, distance, job)?
        && !blurred(s, &n)
        && (n.volume() - s.volume()) * distance > 0.0
    {
        return Ok(n);
    }
    let mut r = Remake::new(s);
    let to = origin + normal * distance;
    let mut fits = true;
    // Other faces on the same patch stay where they are, so this only works if the patch has no other piece.
    if s.faces().iter().filter(|x| x.patch == f.patch).count() == 1 {
        for v in r.corners_of(face) {
            let p = r.pos[v as usize];
            match r.rail(face, v).map(|d| (d, d.dot(normal))) {
                Some((d, up)) if up.abs() > 0.05 => r.pos[v as usize] = p + d * ((to - p).dot(normal) / up),
                _ => fits = false,
            }
        }
        r.surfaces[f.patch as usize] = Surface::Plane { origin: to, normal };
        if fits && let Some(n) = r.done(job)? {
            return if blurred(s, &n) || (n.volume() - s.volume()) * distance < 0.0 { Err(too_far(face)) } else { Ok(n) };
        }
    }
    job.check()?;
    // Not farther in than the part goes: larger bodies only make the tolerance worse.
    let deep = s.positions().iter().fold(0.0, |d: f64, p| d.max((origin - *p).dot(normal)));
    let tool = prism(s, face, distance.max(-1.01 * deep - 16.0 * s.tolerance()), step)?;
    let o = if distance > 0.0 { combine::join(s, &tool, job)? } else { combine::cut(s, &tool, job)? };
    match o {
        Outcome { solid, .. } if solid.is_empty() => {
            Err(Error::new(ErrorKind::DoesNotFit, "nothing would be left").at_faces([face]))
        }
        Outcome { solid: n, .. } => {
            if blurred(s, &n) || (n.volume() - s.volume()) * distance.signum() < -n.tolerance() * s.area() {
                return Err(too_far(face));
            }
            Ok(n)
        }
    }
}

/// Many thousand times larger than before, the part is so coarse that its finest walls and edges run into each other.
fn blurred(old: &Solid, new: &Solid) -> bool {
    let b = new.body();
    b.tol() > 4.0 * old.tolerance() && b.runs_into_itself(&(0..b.tri.len() as u32).collect::<Vec<_>>())
}
fn too_far(face: FaceId) -> Error {
    Error::new(ErrorKind::DoesNotFit, "so far away the finest details of the part would blur").at_faces([face])
}

/// The space that a flat face sweeps when it moves along its normal. The moved face keeps the name of the face.
fn prism(s: &Solid, face: FaceId, distance: f64, step: u32) -> Result<Solid> {
    let b = s.body();
    let top = b.topology();
    let f = &top.faces[face as usize];
    let Surface::Plane { origin, normal } = f.surface else { return Err(Error::internal("not flat")) };
    let shift = normal * distance;
    let mut m = make::shapes::Builder::default();
    let own = f.name;
    let start = m.patch(step, 0, Surface::Plane { origin, normal: normal * -distance.signum() });
    let end = m.patch(own.step, own.role, Surface::Plane { origin: origin + shift, normal: normal * distance.signum() });
    let mut number: HashMap<u32, u32> = HashMap::new();
    // Where the face touches itself in a corner, each side of it gets corners of its own.
    let sector = |h: u32| {
        let mut g = h;
        while top.face_of[b.twin[g as usize] as usize / 3] == face {
            g = crate::body::next(b.twin[g as usize]);
            if g == h {
                return b.fan(h).min().unwrap_or(h);
            }
        }
        g
    };
    let mut corner = |m: &mut make::shapes::Builder, h: u32| {
        *number.entry(sector(h)).or_insert_with(|| {
            let p = b.pos[b.from(h) as usize];
            m.corner(p);
            m.corner(p + shift) - 1
        })
    };
    let mut side: HashMap<u32, u32> = HashMap::new();
    for t in 0..b.tri.len() as u32 {
        if top.face_of[t as usize] != face {
            continue;
        }
        let [p, q, r] = [3 * t, 3 * t + 1, 3 * t + 2].map(|h| corner(&mut m, h));
        m.tri(r, q, p, start);
        m.tri(p + 1, q + 1, r + 1, end);
        for h in 3 * t..3 * t + 3 {
            let g = b.twin[h as usize];
            if top.face_of[g as usize / 3] == face {
                continue;
            }
            let e = top.edge_at(b, h).unwrap_or(0);
            let (u, v) = (b.from(h), b.to(h));
            let (x, y) = (corner(&mut m, h), corner(&mut m, crate::body::next(h)));
            let k = match side.get(&e) {
                Some(&k) => k,
                None => {
                    // Walls that already stand square to the face simply go on.
                    let wall = &top.faces[top.face_of[g as usize / 3] as usize];
                    let square = match &wall.surface {
                        Surface::Plane { normal: n, .. } => n.dot(normal).abs() < 1e-12,
                        Surface::Cylinder { axis, .. } => axis.cross(normal).length() < 1e-12,
                        _ => false,
                    };
                    let k = if square {
                        m.patch(wall.name.step, wall.name.role, wall.surface.clone())
                    } else {
                        let s = match top.edges[e as usize].curve {
                            crate::Curve3::Line => Surface::Plane {
                                origin: b.pos[u as usize],
                                normal: (b.pos[v as usize] - b.pos[u as usize]).cross(normal).unit(),
                            },
                            crate::Curve3::Circle { center, axis, radius } if axis.cross(normal).length() < 1e-9 => {
                                Surface::Cylinder { origin: center, axis, radius }
                            }
                            _ => Surface::Free,
                        };
                        m.patch(step, 1 + side.len() as u32, s)
                    };
                    side.insert(e, k);
                    k
                }
            };
            // x runs to y with the face to its left; the wall looks the other way.
            m.quad(x, y, y + 1, x + 1, k);
        }
    }
    if distance < 0.0 {
        // Built inside out.
        m.raw.tri.iter_mut().for_each(|t| t.swap(1, 2));
        for p in m.raw.patches.iter_mut().skip(2) {
            *p = p.turned();
        }
    }
    m.done()
}

/// The faces that belong together with this one as a hole, a pocket, a pin: everything that can be reached without crossing
/// into a face in which the feature only sits like an island. Just the face itself if it is part of the main body.
pub fn feature(s: &Solid, face: FaceId) -> Vec<FaceId> {
    let faces = s.faces();
    if face as usize >= faces.len() {
        return Vec::new();
    }
    let mut all = vec![face];
    let mut i = 0;
    while i < all.len() {
        for (e, _) in faces[all[i] as usize].loops.iter().flatten() {
            let pair = s.edges()[*e as usize].faces;
            let g = if pair[0] == all[i] { pair[1] } else { pair[0] };
            if !all.contains(&g) && !is_island(s, g, *e) {
                all.push(g);
            }
        }
        if all.len() * 2 > faces.len().max(3) + 1 && all.len() > 3 && all.len() == faces.len() {
            return vec![face];
        }
        i += 1;
    }
    if all.len() == faces.len() {
        vec![face]
    } else {
        all.sort_unstable();
        all
    }
}

/// Does this edge belong to a hole in face g (not to its rim)?
fn is_island(s: &Solid, g: FaceId, edge: u32) -> bool {
    let f = &s.faces()[g as usize];
    let Some(i) = f.loops.iter().position(|l| l.iter().any(|x| x.0 == edge)) else { return false };
    let axis = match &f.surface {
        Surface::Plane { .. } => return i > 0,
        Surface::Cylinder { origin, axis, .. } => Some((*origin, *axis)),
        Surface::Cone { apex, axis, .. } => Some((*apex, *axis)),
        _ => None,
    };
    let Some((o, a)) = axis else { return i > 0 && f.loops.len() > 1 };
    // Around the axis once: a rim. Not around: an island.
    let mut turn = 0.0;
    for &(e, forward) in &f.loops[i] {
        let e = &s.edges()[e as usize];
        let flat = |v: u32| {
            let d = s.positions()[v as usize] - o;
            d - a * d.dot(a)
        };
        let n = e.corners.len();
        for k in 0..if e.closed { n } else { n - 1 } {
            let (p, q) = (flat(e.corners[k]), flat(e.corners[(k + 1) % n]));
            let w = libm::atan2(p.cross(q).dot(a), p.dot(q));
            turn += if forward { w } else { -w };
        }
    }
    turn.abs() < 3.0
}

/// Takes faces away and closes the gap with the faces around it. Give all faces of a feature (see `feature`).
pub fn remove(s: &Solid, faces: &[FaceId], job: &Job) -> Result<Solid> {
    second_look(s, removed(s, faces, job)?, Change::Any, faces.iter().copied())
}

fn removed(s: &Solid, faces: &[FaceId], job: &Job) -> Result<Solid> {
    job.stage(Stage::Making, 0.0);
    faces.iter().try_for_each(|&f| face_ok(s, f))?;
    let gone: HashSet<FaceId> = faces.iter().copied().collect();
    let cannot = |why: &str| Error::new(ErrorKind::NotPossible, why).at_faces(faces.iter().copied());
    if gone.is_empty() {
        return Ok(s.clone());
    }
    if gone.len() == s.faces().len() {
        return Err(cannot("nothing would be left"));
    }
    // If every border of the feature lies within one face, that face simply closes.
    let b = s.body();
    let top = b.topology();
    let mut touched: HashSet<FaceId> = HashSet::new();
    let mut simple = true;
    for &f in &gone {
        for (e, _) in top.faces[f as usize].loops.iter().flatten() {
            let pair = top.edges[*e as usize].faces;
            let g = if pair[0] == f { pair[1] } else { pair[0] };
            if !gone.contains(&g) {
                touched.insert(g);
                simple &= top.edges[*e as usize].closed || {
                    // An outline of several edges: all must border on the same face.
                    is_island(s, g, *e)
                };
            }
        }
    }
    if simple {
        let mut r = Remake::new(s);
        r.gone = gone.clone();
        if let Some(n) = r.done(job)? {
            // Round faces that were closed with a flat lid get their shape back.
            let d = Detail { height: 0.02, angle: 12.0 };
            let round = touched.iter().any(|&f| !matches!(top.faces[f as usize].surface, Surface::Plane { .. }));
            return if round { n.refined(d, job) } else { Ok(n) };
        }
    }
    job.check()?;
    fill_corner(s, &gone, &touched, job)?.ok_or_else(|| cannot("the faces around it do not close the gap"))
}

/// Features that lie across an edge of the part (slots, notches, bevels, roundings): the space between the planes of the
/// neighbors and the faces of the feature is filled.
fn fill_corner(s: &Solid, gone: &HashSet<FaceId>, around: &HashSet<FaceId>, job: &Job) -> Result<Option<Solid>> {
    let faces = s.faces();
    let mut planes: Vec<(Vec3, Vec3)> = Vec::new();
    for &f in around {
        match faces[f as usize].surface {
            Surface::Plane { origin, normal } => planes.push((origin, normal)),
            _ => return Ok(None),
        }
    }
    let b = s.body();
    let top = b.topology();
    let mut bounds = crate::Box3::EMPTY;
    for t in 0..b.tri.len() as u32 {
        if gone.contains(&top.face_of[t as usize]) {
            bounds = b.corners(t).into_iter().fold(bounds, |b, p| b.with(p));
        }
    }
    let size = bounds.size().length();
    for &f in gone {
        let x = &faces[f as usize];
        match x.surface {
            // Only the empty side of each face of the feature.
            Surface::Plane { origin, normal } => planes.push((origin, -normal)),
            // A rounding: everything beyond the flat strip between its two straight edges.
            Surface::Cylinder { axis, .. } if !x.hollow => {
                let lines: Vec<&crate::Edge> = x
                    .loops
                    .iter()
                    .flatten()
                    .map(|e| &s.edges()[e.0 as usize])
                    .filter(|e| e.curve == crate::Curve3::Line)
                    .collect();
                if let [p, q] = lines[..] {
                    let n = axis.cross(q.center - p.center).unit();
                    let n = if n.dot(x.center - p.center) < 0.0 { -n } else { n };
                    planes.push((p.center, -n));
                }
            }
            _ => {}
        }
    }
    let mut k = make::cuboid(bounds.size() + Vec3::splat(2.0 * size), 0)?.moved(bounds.min - Vec3::splat(size))?;
    planes.sort_by(|a, b| {
        let key = |p: &(Vec3, Vec3)| [p.1.x, p.1.y, p.1.z, p.0.dot(p.1)];
        key(a).iter().zip(key(b)).map(|(x, y)| x.total_cmp(&y)).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal)
    });
    for (o, n) in planes {
        k = combine::split_by_plane(&k, o, n, 0, job)?.1.solid;
    }
    if k.is_empty() || !k.bounds().max.is_finite() || k.bounds().size().length() > 2.9 * size {
        return Ok(None);
    }
    let r = combine::join(s, &k, job)?.solid;
    // Nobody else may have changed: neither other faces, nor a new face left over.
    let kept = |f: &crate::Face| !gone.contains(&s.find_face(f.name, f.center).unwrap_or(u32::MAX));
    let mut ok =
        r.faces().len() < faces.len() + 1 && r.faces().iter().all(|f| f.name.step != 0 || faces.iter().any(|g| g.name == f.name));
    for (i, f) in faces.iter().enumerate() {
        let i = i as u32;
        if !gone.contains(&i) && !around.contains(&i) && kept(f) {
            ok &= r.faces().iter().any(|g| g.name == f.name && (g.area - f.area).abs() < 1e-6 * f.area.max(1.0));
        }
    }
    Ok(ok.then_some(r))
}

/// The body of a feature: its faces and flat lids. A pin comes out as it is, a hole (`true`) as the material that is missing.
/// Mostly one of the two; a pin in a pocket can be both. The holes come first.
fn plug(s: &Solid, faces: &[FaceId], job: &Job) -> Result<Option<Vec<Plug>>> {
    let b = s.body();
    let top = b.topology();
    let own: HashSet<FaceId> = faces.iter().copied().collect();
    let mut raw = Raw { patches: b.patches.clone(), grain: b.grain, pos: b.pos.clone(), ..Raw::default() };
    let mut lids: HashMap<FaceId, Vec<(u32, u32)>> = HashMap::new();
    for t in 0..b.tri.len() as u32 {
        if !own.contains(&top.face_of[t as usize]) {
            continue;
        }
        raw.tri.push(b.tri[t as usize]);
        raw.patch.push(b.patch[t as usize]);
        for h in 3 * t..3 * t + 3 {
            let g = top.face_of[b.twin[h as usize] as usize / 3];
            if !own.contains(&g) {
                lids.entry(g).or_default().push((b.to(h), b.from(h)));
            }
        }
    }
    let mut lids: Vec<_> = lids.into_iter().collect();
    lids.sort_unstable_by_key(|x| x.0);
    let first = raw.patches.len();
    let mut names = Vec::new();
    for (g, sides) in lids {
        // The lid lies in the neighbor's plane and has its name, so that it disappears into it.
        let Surface::Plane { normal, .. } = top.faces[g as usize].surface else { return Ok(None) };
        let mut used: Vec<u32> = sides.iter().map(|s| s.0).collect();
        used.sort_unstable();
        let area = sides.iter().fold(Vec3::ZERO, |n, s| {
            n + (b.pos[s.0 as usize] - b.pos[sides[0].0 as usize]).cross(b.pos[s.1 as usize] - b.pos[sides[0].0 as usize])
        });
        let n = if area.dot(normal) < 0.0 { -normal } else { normal };
        let view = flat_view(n);
        let points: Vec<_> = used.iter().map(|&v| view(b.pos[v as usize])).collect();
        let find = |v: u32| used.binary_search(&v).unwrap_or(0) as u32;
        let lines: Vec<_> = sides.iter().map(|s| (find(s.0), find(s.1))).collect();
        let (mut cdt, mut flaws) = (crate::cdt::Cdt::new(), Vec::new());
        if !cdt.run(&points, &lines, b.tol(), &mut flaws) {
            return Ok(None);
        }
        let o = top.faces[g as usize].name;
        // Until all is cut, lids have a name of their own.
        names.push((o.step, o.role));
        raw.patches.push(Patch::new(LID, names.len() as u32, Surface::Plane { origin: b.pos[sides[0].0 as usize], normal: n }));
        for t in cdt.triangles() {
            raw.tri.push(t.corners.map(|c| used[c as usize]));
            raw.patch.push(raw.patches.len() as u32 - 1);
        }
    }
    debug_assert_eq!(raw.patches.len(), first + names.len());
    let mut m = make::shapes::Builder { raw };
    m.drop_unused();
    let raw = m.raw;
    // Faces that do not belong together can give a closed body that runs through itself.
    let sound = |s: &Solid| {
        let b = s.body();
        !b.runs_into_itself(&(0..b.tri.len() as u32).collect::<Vec<_>>()) && right_way(s)
    };
    let turned = |raw: &Raw| {
        let mut raw = Raw { twin: Vec::new(), proven: 0, ..raw.clone() };
        raw.tri.iter_mut().for_each(|t| t.swap(1, 2));
        raw
    };
    let Ok(all) = Solid::from_raw(raw.clone()) else { return Ok(None) };
    let mut out = Vec::new();
    if all.volume() > 0.0 && sound(&all) {
        out.push((all, false));
    } else if let (true, Ok(all)) = (all.volume() < 0.0, Solid::from_raw(turned(&raw)))
        && sound(&all)
    {
        out.push((all, true));
    } else {
        // A pin in a pocket that touches the wall: partly the one, partly the other. First the holes, then what stands in them.
        let [pins, holes] = match crate::open::shells::regions(&raw, job) {
            Ok(x) => x,
            Err(e) if e.kind == ErrorKind::NotPossible || e.kind == ErrorKind::Internal => return Ok(None),
            Err(e) => return Err(e),
        };
        out.extend([(holes, true), (pins, false)].into_iter().filter(|x| !x.0.is_empty()));
        if !out.iter().all(|x| sound(&x.0)) {
            return Ok(None);
        }
    }
    let named = |(s, hollow): (Solid, bool)| -> Result<Plug> {
        let mut raw = s.body().raw();
        let mut lids = Vec::new();
        for (k, p) in raw.patches.iter_mut().enumerate() {
            // Faces of a hole look into it; those of what fills it look out.
            if hollow {
                *p = p.turned();
            }
            p.also.retain(|o| o.step != LID);
            if p.origin.step == LID {
                let (step, role) = names[p.origin.role as usize - 1];
                p.origin = Origin { step, role };
                lids.push(k as u32);
            }
        }
        Ok(Plug { solid: Solid::from_raw(raw)?, hollow, lids })
    };
    out.into_iter().map(named).collect::<Result<Vec<_>>>().map(Some)
}

/// Is there nothing right outside and something right inside of every face?
fn right_way(s: &Solid) -> bool {
    let b = s.body();
    let mut large = vec![(0.0, 0u32); s.faces().len()];
    for (t, &f) in s.face_of_triangle().iter().enumerate() {
        let a = b.cross(t as u32).length2();
        if a > large[f as usize].0 {
            large[f as usize] = (a, t as u32);
        }
    }
    large.iter().all(|&(_, t)| {
        let [p, q, r] = b.corners(t);
        let (m, n) = (p * 0.36 + q * 0.31 + r * 0.33, b.cross(t).unit());
        // Beside a thin wall a smaller step has to do.
        [64.0, 8.0, 1.0].iter().any(|k| {
            let n = n * (k * b.tol());
            b.winding(m + n) == 0 && b.winding(m - n) == 1
        })
    })
}

/// Marks lids while a plug is made.
const LID: u32 = u32::MAX - 7;

/// What fills a hole, or a pin, with a lid in the plane of each flat face around it.
struct Plug {
    solid: Solid,
    hollow: bool,
    /// Patches of the solid that are lids.
    lids: Vec<u32>,
}

/// Moves a feature (all its faces, see `feature`) to another place, or turns it. `NotPossible` if the faces are not a whole
/// hole or pin that sits on flat faces. A hole that is moved deeper stays open, a pin that is moved away from its face stays on
/// it: their walls grow longer. `DoesNotFit` with the place if it would end up outside of the part, inside of it, or
/// beside it in the air.
pub fn move_faces(s: &Solid, faces: &[FaceId], by: &Transform, job: &Job) -> Result<Solid> {
    second_look(s, moved_faces(s, faces, by, job)?, Change::Any, faces.iter().copied())
}

fn moved_faces(s: &Solid, faces: &[FaceId], by: &Transform, job: &Job) -> Result<Solid> {
    faces.iter().try_for_each(|&f| face_ok(s, f))?;
    let cannot =
        || Error::new(ErrorKind::NotPossible, "these faces are not a hole or pin on flat faces").at_faces(faces.iter().copied());
    let plugs = plug(s, faces, job)?.ok_or_else(cannot)?;
    let still = |p: &Plug| p.solid.positions().iter().all(|&x| x.distance(by.point(x)) <= s.tolerance());
    if plugs.iter().all(still) {
        return Ok(s.clone());
    }
    let without = remove(s, faces, job)?;
    let mut now = without.clone();
    for p in &plugs {
        now = put(&now, p, by, faces, job)?;
        // Where it went, for the message.
        if blurred(s, &now) {
            let there = by.point(p.solid.bounds().center());
            return Err(Error::new(ErrorKind::DoesNotFit, "so far away the finest details of the part would blur")
                .at_faces(faces.iter().copied())
                .at(there));
        }
    }
    Ok(now)
}

/// Cuts a hole or adds a pin at its new place.
fn put(without: &Solid, plug: &Plug, by: &Transform, faces: &[FaceId], job: &Job) -> Result<Solid> {
    let body = &plug.solid;
    let moved = body.transformed(by)?;
    let there = moved.bounds().center();
    let nowhere = |why: &str| Error::new(ErrorKind::DoesNotFit, why).at_faces(faces.iter().copied()).at(there);
    let tol = without.tolerance();
    // A hole that moves into the part stays open, and a pin that moves away from its face stays on it: they grow longer.
    let longer = |far: Option<f64>| -> Result<Solid> {
        let mut now = moved.clone();
        for &k in &plug.lids {
            let k = k as usize;
            let (Surface::Plane { origin, normal }, Surface::Plane { normal: n, .. }) =
                (&body.patches()[k].surface, &moved.patches()[k].surface)
            else {
                continue;
            };
            let (b, up) = (moved.body(), n.dot(*normal));
            let deep = (0..b.tri.len() as u32)
                .filter(|&t| b.patch[t as usize] as usize == k)
                .flat_map(|t| b.corners(t))
                .map(|p| (*origin - p).dot(*normal))
                .fold(f64::NEG_INFINITY, f64::max);
            // Lying down more than about 70 degrees, it cannot reach its face any more.
            let by = if let Some(f) = far {
                f
            } else if (deep > tol / 64.0 || (deep < -tol / 64.0 && deep > -2.0 * tol)) && up > 0.3 {
                // A bit more, so that nothing as thin as the tolerance stays between the two.
                (deep / up).max(0.0) + 4.0 * tol
            } else {
                continue;
            };
            let lid = moved.patches()[k].origin;
            let near = moved.faces().iter().find(|f| f.patch as usize == k).map_or(Vec3::ZERO, |f| f.center);
            let face = now
                .faces()
                .iter()
                .enumerate()
                .filter(|f| (f.1.name.step, f.1.name.role) == (lid.step, lid.role))
                .min_by(|a, b| a.1.center.distance(near).total_cmp(&b.1.center.distance(near)));
            if let Some((f, _)) = face {
                now = pull(&now, f as FaceId, by, 0, job)?;
            }
        }
        Ok(now)
    };
    let tool = longer(None)?;
    if plug.hollow {
        let cavities = |s: &Solid| s.body().shells().1 - s.pieces().len();
        let mut o = combine::cut(without, &tool, job)?;
        if o.effect == Effect::Changed && cavities(&o.solid) > cavities(without) {
            // At its new place the part is thicker: a hole goes on up to the outside.
            let size = without.bounds().union(moved.bounds()).size().length();
            o = combine::cut(without, &longer(Some(size))?, job)?;
        }
        return match o.effect {
            Effect::Changed => Ok(o.solid),
            Effect::Nothing => Err(nowhere("the hole would lie outside of the part")),
            Effect::Empty => Err(nowhere("nothing would be left of the part")),
        };
    }
    let o = combine::join(without, &tool, job)?;
    if o.effect != Effect::Changed {
        return Err(nowhere("it would disappear inside of the part"));
    }
    if o.solid.pieces().len() > without.pieces().len() {
        return Err(nowhere("it would hang in the air beside the part"));
    }
    Ok(o.solid)
}

/// Gives a round face (a hole or a pin, all the way around) another radius.
pub fn resize_round(s: &Solid, face: FaceId, radius: f64, detail: Detail, job: &Job) -> Result<Solid> {
    let done = resized(s, face, radius, detail, job)?;
    let f = &s.faces()[face as usize];
    // By less than the facets are deep, the new facets decide which way the volume goes.
    let change = match f.surface {
        Surface::Cylinder { radius: old, .. } if (radius - old).abs() > 4.0 * detail.height => {
            if (radius > old) != f.hollow {
                Change::More
            } else {
                Change::Less
            }
        }
        _ => Change::Any,
    };
    second_look(s, done, change, [face])
}

fn resized(s: &Solid, face: FaceId, radius: f64, detail: Detail, job: &Job) -> Result<Solid> {
    job.stage(Stage::Making, 0.0);
    detail.check()?;
    face_ok(s, face)?;
    let b = s.body();
    let f = &s.faces()[face as usize];
    let Surface::Cylinder { origin, axis, radius: old } = f.surface else {
        return Err(Error::new(ErrorKind::NotPossible, "only cylinders have a radius to change").at_faces([face]));
    };
    if !(radius > 1e-6 && radius <= crate::FARTHEST) {
        return Err(Error::bad(format!("radius {radius}")));
    }
    if (radius - old).abs() <= s.tolerance() {
        return Ok(s.clone());
    }
    // Smaller ones would melt into a line.
    let least = 64.0 * s.tolerance();
    if radius < least {
        return Err(Error::new(ErrorKind::DoesNotFit, "the radius is too small for a part of this size")
            .at_faces([face])
            .number(least));
    }
    let mut r = Remake::new(s);
    let corners = r.corners_of(face);
    let own = Surface::Cylinder { origin, axis, radius };
    let alone = s.faces().iter().filter(|x| x.patch == f.patch).count() == 1;
    // Is it still fine enough, and does it go all the way around?
    let around =
        f.loops.iter().map(|l| l.iter().map(|e| s.edges()[e.0 as usize].corners.len()).sum::<usize>()).min().unwrap_or(0);
    if alone && around >= detail.around(radius).min(detail.around(old)) && around * 10 >= detail.around(radius) * 9 {
        let mut fits = true;
        for &v in &corners {
            let p = b.pos[v as usize];
            let d = p - origin;
            let h = d.dot(axis);
            let out = (d - axis * h).unit();
            let q = origin + axis * h + out * radius;
            // Along the axis until it lies on the other face again.
            let mut others: Vec<u32> =
                b.fan(b.first_sides()[v as usize]).map(|h| b.patch[h as usize / 3]).filter(|&x| x != f.patch).collect();
            others.sort_unstable();
            others.dedup();
            r.pos[v as usize] = match others[..] {
                [o] => match slide(&b.patches[o as usize].surface, q, axis) {
                    Some(q) => q,
                    None => {
                        fits = false;
                        break;
                    }
                },
                [] => q,
                _ => {
                    fits = false;
                    break;
                }
            };
        }
        r.surfaces[f.patch as usize] = own.clone();
        if fits && let Some(s) = r.done(job)? {
            return Ok(s);
        }
    }
    job.check()?;
    // Fill the old one, then cut the new one; or the other way around for a pin.
    let along = corners.iter().map(|&v| (b.pos[v as usize] - origin).dot(axis));
    let (lo, hi) = along.fold((f64::INFINITY, f64::NEG_INFINITY), |a, h| (a.0.min(h), a.1.max(h)));
    let cannot = || Error::new(ErrorKind::NotPossible, "this round face cannot get another radius").at_faces([face]);
    let name = Origin { step: f.name.step, role: f.name.role };
    let new = |r: f64| -> Result<Solid> {
        let place = Transform::from_frame(&crate::Frame::along(origin + axis * lo, axis));
        let mut raw = make::cylinder(r, hi - lo, detail, 0)?.transformed(&place)?.body().raw();
        raw.patches[2].origin = name;
        raw.patches[2].surface = Surface::Cylinder { origin, axis, radius: r };
        Solid::from_raw(raw)
    };
    let flat =
        f.loops.iter().flatten().all(
            |e| matches!(s.edges()[e.0 as usize].curve, crate::Curve3::Circle { axis: a, .. } if a.cross(axis).length() < 1e-9),
        );
    if !flat {
        return Err(cannot());
    }
    let round = new(radius)?;
    // A little larger is not enough: the straight pieces of the new circle would leave crumbs of the old one.
    let done = match (f.hollow, radius - 2.0 * detail.height > old * (1.0 + 1e-3)) {
        (true, true) => combine::cut(s, &round, job)?,
        (false, true) => combine::join(s, &round, job)?,
        (hollow, _) => {
            let plugs = plug(s, &[face], job)?.ok_or_else(cannot)?;
            let [Plug { solid: body, .. }] = &plugs[..] else { return Err(cannot()) };
            if hollow {
                combine::cut(&combine::join(s, body, job)?.solid, &round, job)?
            } else {
                combine::join(&combine::cut(s, body, job)?.solid, &round, job)?
            }
        }
    }
    .solid;
    if done.is_empty() {
        return Err(Error::new(ErrorKind::DoesNotFit, "nothing would be left of the part").at_faces([face]));
    }
    if blurred(s, &done) {
        return Err(too_far(face));
    }
    Ok(done)
}

/// Does something with a size. If that does not fit, the error gets the largest size that does: halved until it fits, and then
/// closer and closer from both sides.
fn largest(size: f64, least: f64, make: impl Fn(f64) -> Result<Solid>) -> Result<Solid> {
    let e = match make(size) {
        Err(e) if e.kind == ErrorKind::DoesNotFit && e.place.number.is_none() => e,
        done => return done,
    };
    let fits = |x: f64| match make(x) {
        Ok(_) => Ok(true),
        Err(e) if matches!(e.kind, ErrorKind::Canceled | ErrorKind::TimeUp) => Err(e),
        Err(_) => Ok(false),
    };
    let (mut lo, mut hi) = (0.0, size);
    for _ in 0..10 {
        let x = hi / 2.0;
        if x < least {
            break;
        }
        if fits(x)? {
            lo = x;
            break;
        }
        hi = x;
    }
    if lo == 0.0 {
        return Err(e);
    }
    for _ in 0..8 {
        let x = (lo + hi) / 2.0;
        *if fits(x)? { &mut lo } else { &mut hi } = x;
    }
    // A round number, if there is one between what fits and what does not.
    for digits in [1.0, 10.0, 100.0, 1000.0, 10000.0] {
        let x = (hi * digits).floor() / digits;
        if x > lo {
            if fits(x)? {
                lo = x;
            }
            break;
        }
    }
    Err(e.number(lo))
}

/// The end of every change: without specks, and looked at by somebody who does not know how it was made.
fn second_look(before: &Solid, after: Solid, change: Change, faces: impl IntoIterator<Item = FaceId>) -> Result<Solid> {
    if after.is_same(before) {
        return Ok(after);
    }
    let after = crate::specks::without_specks(after);
    match crate::verify::plausible(before, &after, change) {
        Ok(()) => Ok(after),
        Err(why) => Err(not_right(why).at_faces(faces).at(before.bounds().center())),
    }
}

/// Not a no, but told to stop.
fn stop(e: &Error) -> bool {
    matches!(e.kind, ErrorKind::Canceled | ErrorKind::TimeUp)
}

fn not_right(why: &str) -> Error {
    Error::new(ErrorKind::NotPossible, format!("this did not come out right: {why}"))
}

/// Where a new face lies on another one or runs through it: a wall without thickness. That is no solid to go on with.
fn unsound(s: &Solid, step: u32, job: &Job) -> Result<Option<Vec3>> {
    let b = s.body();
    if job.is_quick() {
        // only looked at: what this step made is enough
        let list: Vec<u32> = (0..b.tri.len() as u32).filter(|&t| b.patches[b.patch[t as usize] as usize].origin.step == step).collect();
        return Ok(b.running_into_or_stops(&list, job)?.first().map(|&t| b.corners(t)[0]));
    }
    // Every triangle is looked at once: those that are new since the last time, and the first time all of a small part. Of a large one that nobody knows
    // anything about (an opened model) only what this step made.
    let known = b.unseen().map(<[u32]>::to_vec);
    let small = b.tri.len() < crate::body::SMALL;
    let all = known.is_some() || small;
    let list = known.unwrap_or_else(|| (0..b.tri.len() as u32).filter(|&t| small || b.patches[b.patch[t as usize] as usize].origin.step == step).collect());
    let found = b.running_into_or_stops(&list, job)?;
    if found.is_empty() && all {
        b.looked_at();
    }
    Ok(found.first().map(|&t| b.corners(t)[0]))
}

/// Moves p along a direction until it lies on the surface.
fn slide(s: &Surface, p: Vec3, dir: Vec3) -> Option<Vec3> {
    let mut q = p;
    for _ in 0..30 {
        let on = s.project(q)?;
        let gap = on - q;
        if gap.length() < 1e-12 * (1.0 + q.length()) {
            return Some(q);
        }
        let n = s.normal_at(on)?;
        let up = dir.dot(n);
        if up.abs() < 1e-3 {
            return None;
        }
        q += dir * (gap.dot(n) / up);
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeatureKind {
    /// Open on both sides.
    ThroughHole,
    BlindHole,
    Pin,
    Pocket,
    /// Something raised that is not round.
    Raised,
}

/// Something on a part that can be moved, resized or taken away.
#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    pub kind: FeatureKind,
    pub faces: Vec<FaceId>,
    /// For holes and pins: a point and the direction, into the part for holes, out of it for pins.
    pub axis: Option<(Vec3, Vec3)>,
    /// Of the narrowest round wall.
    pub radius: Option<f64>,
    /// A wider round wall (counterbore) or the wide end of a cone (countersink) at the mouth.
    pub wide_radius: Option<f64>,
    /// Along the axis.
    pub depth: f64,
}

/// All features, largest first.
pub fn features(s: &Solid) -> Vec<Feature> {
    let faces = s.faces();
    let mut seen = vec![false; faces.len()];
    let mut out: Vec<(f64, Feature)> = Vec::new();
    for f in 0..faces.len() as u32 {
        if seen[f as usize] {
            continue;
        }
        let all = feature(s, f);
        if all.len() == 1 && !touches_only_islands(s, f) {
            continue;
        }
        all.iter().for_each(|&f| seen[f as usize] = true);
        out.push((all.iter().map(|&f| faces[f as usize].area).sum(), describe(s, all)));
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.into_iter().map(|x| x.1).collect()
}

fn touches_only_islands(s: &Solid, f: FaceId) -> bool {
    let mut any = false;
    s.faces()[f as usize].loops.iter().flatten().all(|&(e, _)| {
        any = true;
        let pair = s.edges()[e as usize].faces;
        is_island(s, if pair[0] == f { pair[1] } else { pair[0] }, e)
    }) && any
}

fn describe(s: &Solid, all: Vec<FaceId>) -> Feature {
    let faces = s.faces();
    let b = s.body();
    let mut walls: Vec<(f64, Vec3, Vec3)> = Vec::new();
    for &f in &all {
        if let Surface::Cylinder { origin, axis, radius } = faces[f as usize].surface {
            walls.push((radius, origin, axis));
        }
    }
    walls.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Into the solid or out of it: from the outline on the neighbor to the middle of the feature.
    let own: HashSet<FaceId> = all.iter().copied().collect();
    let mut mouths: Vec<(FaceId, Vec3, f64)> = Vec::new();
    for &f in &all {
        for &(e, _) in faces[f as usize].loops.iter().flatten() {
            let e = &s.edges()[e as usize];
            let g = if e.faces[0] == f { e.faces[1] } else { e.faces[0] };
            if !own.contains(&g) {
                match mouths.iter_mut().find(|m| m.0 == g) {
                    Some(m) => {
                        m.1 += e.center * e.length;
                        m.2 += e.length;
                    }
                    None => mouths.push((g, e.center * e.length, e.length)),
                }
            }
        }
    }
    let (mut area, mut mid) = (0.0, Vec3::ZERO);
    for &f in &all {
        area += faces[f as usize].area;
        mid += faces[f as usize].center * faces[f as usize].area;
    }
    let mid = mid / area.max(1e-300);
    let (gate, at) = mouths.first().map_or((None, mid), |m| (Some(m.0), m.1 / m.2.max(1e-300)));
    let up = gate.map_or(Vec3::Z, |g| match faces[g as usize].surface {
        Surface::Plane { normal, .. } => normal,
        _ => (at - mid).unit(),
    });
    let hollow = (mid - at).dot(up) < 0.0;
    let axis = walls.first().map(|w| w.2).unwrap_or(up);
    let axis = if (axis.dot(up) > 0.0) == hollow { -axis } else { axis };
    let top = b.topology();
    let (mut lo, mut hi, mut wide) = (f64::INFINITY, f64::NEG_INFINITY, 0.0f64);
    for t in 0..b.tri.len() as u32 {
        if own.contains(&top.face_of[t as usize]) {
            for p in b.corners(t) {
                let h = (p - at).dot(axis);
                (lo, hi) = (lo.min(h), hi.max(h));
                if let Some(w) = walls.first() {
                    let d = p - w.1;
                    wide = wide.max((d - w.2 * d.dot(w.2)).length());
                }
            }
        }
    }
    let round = walls.first().filter(|w| {
        !own.is_empty()
            && all.iter().all(|&f| {
                // Everything turns around the same axis.
                match &faces[f as usize].surface {
                    Surface::Plane { normal, .. } => normal.cross(w.2).length() < 1e-6,
                    Surface::Cylinder { axis, .. } | Surface::Cone { axis, .. } => axis.cross(w.2).length() < 1e-6,
                    Surface::Sphere { .. } => true,
                    _ => false,
                }
            })
    });
    let kind = match (round.is_some(), hollow) {
        (true, true) if mouths.len() > 1 => FeatureKind::ThroughHole,
        (true, true) => FeatureKind::BlindHole,
        (true, false) => FeatureKind::Pin,
        (false, true) => FeatureKind::Pocket,
        (false, false) => FeatureKind::Raised,
    };
    Feature {
        kind,
        faces: all,
        axis: round.map(|w| (w.1 + w.2 * (at - w.1).dot(w.2), axis)),
        radius: round.map(|w| w.0),
        wide_radius: round.filter(|w| wide > w.0 * 1.001 + s.tolerance()).map(|_| wide),
        depth: hi - lo,
    }
}

/// Cuts the lowest `height` millimeters off, so that the part stands on a flat face.
pub fn flatten_bottom(s: &Solid, height: f64, step: u32, job: &Job) -> Result<Outcome> {
    if s.is_empty() || !height.is_finite() {
        return Err(Error::bad("nothing to flatten"));
    }
    let z = s.bounds().min.z + height;
    Ok(combine::split_by_plane(s, Vec3 { x: 0.0, y: 0.0, z }, Vec3::Z, step, job)?.0)
}
