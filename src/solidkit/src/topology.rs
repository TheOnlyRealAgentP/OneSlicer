//! Faces, edges and their names, found from the triangles when somebody asks.
//!
//! A face is a connected piece of a patch. An edge is a chain of sides between two faces that ends where three or more faces
//! meet; a closed one has no corner. There are no seams: the side of a cylinder is one face with two round edges.

use crate::body::{Body, Origin, Solid, next};
use crate::error::{EdgeId, FaceId};
use crate::exact::orient3d;
use crate::geom::{Vec3, point_segment};
use crate::par::Groups;
use crate::surface::Surface;
use std::collections::{HashMap, HashSet};

/// Step, role in that step, and which piece if an operation has split the face. Pieces are numbered by their centers: smaller
/// x first, then y, then z; differences below 0.001 mm count as equal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FaceName {
    pub step: u32,
    pub role: u32,
    pub piece: u32,
}

#[derive(Clone, Debug)]
pub struct Face {
    pub name: FaceName,
    /// Origins of faces that lay on the same surface and grew together with this one.
    pub also: Vec<Origin>,
    pub surface: Surface,
    /// The solid lies outside of the round surface: a hole, not a pin.
    pub hollow: bool,
    pub area: f64,
    pub center: Vec3,
    /// Position in `Solid::patches`.
    pub patch: u32,
    /// Borders, the longest first (for flat faces the outer one). Each edge with the direction: true if the face lies to its left.
    pub loops: Vec<Vec<(EdgeId, bool)>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve3 {
    Line,
    /// Exact where the surfaces on both sides say so. The axis turns right-handed along the edge.
    Circle {
        center: Vec3,
        axis: Vec3,
        radius: f64,
    },
    Other,
}

#[derive(Clone, Debug)]
pub struct Edge {
    /// Left and right of the edge, seen from outside along its direction.
    pub faces: [FaceId; 2],
    /// Number among the edges between the same two faces, by the position of their middles (same rule as for faces).
    pub piece: u32,
    pub curve: Curve3,
    pub length: f64,
    /// Where walls meet the floor of a pocket; false at outer edges.
    pub inner: bool,
    /// The two faces run into each other without a kink.
    pub smooth: bool,
    pub closed: bool,
    /// Corner numbers along the edge. For a closed one the first is not repeated at the end.
    pub corners: Vec<u32>,
    pub center: Vec3,
}

#[derive(Debug, Default)]
pub struct Topology {
    pub faces: Vec<Face>,
    pub edges: Vec<Edge>,
    pub face_of: Vec<u32>,
    /// Border sides (the lower face to their left) with their edge, sorted.
    edge_of: Vec<(u32, u32)>,
}

/// Puts places in order: x, then y, then z, where nearly equal counts as equal.
fn in_order(places: &[Vec3], list: &mut [u32], axis: usize) {
    if axis > 2 || list.len() < 2 {
        return;
    }
    let at = |i: u32| places[i as usize][axis];
    list.sort_by(|&a, &b| at(a).total_cmp(&at(b)).then(a.cmp(&b)));
    let mut s = 0;
    while s < list.len() {
        let e = s + list[s..].iter().take_while(|&&i| at(i) - at(list[s]) < 1e-3).count();
        in_order(places, &mut list[s..e], axis + 1);
        s = e;
    }
}

impl Topology {
    pub(crate) fn new(b: &Body) -> Topology {
        let n = b.tri.len();
        if n == 0 {
            return Topology::default();
        }
        let mut g = Groups::new(n);
        for h in 0..b.twin.len() {
            let u = b.twin[h] as usize / 3;
            if u < h / 3 && b.patch[u] == b.patch[h / 3] {
                g.join(u as u32, (h / 3) as u32);
            }
        }
        // Groups by their first triangle, then sorted by origin and place.
        let mut number = vec![u32::MAX; n];
        let mut raw: Vec<(u32, f64, Vec3)> = Vec::new();
        let mut face_of: Vec<u32> = Vec::with_capacity(n);
        for t in 0..n {
            let l = g.find(t as u32) as usize;
            if number[l] == u32::MAX {
                number[l] = raw.len() as u32;
                raw.push((b.patch[t], 0.0, Vec3::ZERO));
            }
            let f = number[l];
            face_of.push(f);
            let [p, q, r] = b.corners(t as u32);
            let a = (q - p).cross(r - p).length();
            raw[f as usize].1 += a;
            raw[f as usize].2 += (p + q + r) * (a / 3.0);
        }
        let centers: Vec<Vec3> = raw.iter().map(|r| if r.1 > 0.0 { r.2 / r.1 } else { r.2 }).collect();
        let mut by_origin: HashMap<Origin, (u32, Vec<u32>)> = HashMap::new();
        for (f, r) in raw.iter().enumerate() {
            let e = by_origin.entry(b.patches[r.0 as usize].origin).or_insert((r.0, Vec::new()));
            e.0 = e.0.min(r.0);
            e.1.push(f as u32);
        }
        let mut groups: Vec<(u32, Origin, Vec<u32>)> = by_origin.into_iter().map(|(o, (p, l))| (p, o, l)).collect();
        groups.sort_unstable();
        let mut faces: Vec<Face> = Vec::with_capacity(raw.len());
        let mut place = vec![0; raw.len()];
        for (_, o, mut list) in groups {
            in_order(&centers, &mut list, 0);
            for (piece, &f) in list.iter().enumerate() {
                place[f as usize] = faces.len() as u32;
                let (patch, area, _) = raw[f as usize];
                let p = &b.patches[patch as usize];
                faces.push(Face {
                    name: FaceName { step: o.step, role: o.role, piece: piece as u32 },
                    also: p.also.clone(),
                    surface: p.surface.clone(),
                    hollow: false,
                    area: area * 0.5,
                    center: centers[f as usize],
                    patch,
                    loops: Vec::new(),
                });
            }
        }
        face_of.iter_mut().for_each(|f| *f = place[*f as usize]);
        // Hollow or not: the first triangle with a clear answer.
        let mut asked = vec![false; faces.len()];
        for t in 0..n {
            let f = face_of[t] as usize;
            if !asked[f] {
                if matches!(faces[f].surface, Surface::Plane { .. } | Surface::Free) {
                    asked[f] = true;
                    continue;
                }
                let [p, q, r] = b.corners(t as u32);
                let m = b.cross(t as u32).unit();
                if let Some(k) = faces[f].surface.normal_at((p + q + r) / 3.0)
                    && k.dot(m).abs() > 0.5
                {
                    faces[f].hollow = k.dot(m) < 0.0;
                    asked[f] = true;
                }
            }
        }
        let mut t = Topology { faces, edges: Vec::new(), face_of, edge_of: Vec::new() };
        t.find_edges(b);
        t
    }

    fn find_edges(&mut self, b: &Body) {
        const NONE: u32 = u32::MAX;
        let f = &self.face_of;
        let left = |h: u32| f[h as usize / 3];
        let right = |h: u32| f[b.twin[h as usize] as usize / 3];
        let border: Vec<u32> = (0..b.twin.len() as u32).filter(|&h| left(h) != right(h)).collect();
        // A corner ends edges unless exactly two border sides with the same faces meet there.
        let mut meet: HashMap<u32, (u32, u32, u32)> = HashMap::with_capacity(border.len());
        for &h in &border {
            let k = (left(h).min(right(h)), left(h).max(right(h)));
            let e = meet.entry(b.from(h)).or_insert((k.0, k.1, 0));
            e.2 += if (e.0, e.1) == k { 1 } else { 9 };
        }
        let is_end = |v: u32| meet.get(&v).is_none_or(|m| m.2 != 2);
        // The next border side of the same face.
        let follow = |h: u32| {
            let mut g = next(h);
            while left(g) == right(g) {
                g = next(b.twin[g as usize]);
            }
            g
        };
        let mut edge_of: HashMap<u32, u32> = HashMap::with_capacity(border.len());
        let mut edges: Vec<(Vec<u32>, bool)> = Vec::new();
        for closed in [false, true] {
            for &h in &border {
                // Every edge once, with the lower face to its left.
                if left(h) > right(h) || edge_of.contains_key(&h) || (!closed && !is_end(b.from(h))) {
                    continue;
                }
                let mut sides = vec![h];
                edge_of.insert(h, edges.len() as u32);
                let mut g = h;
                while !is_end(b.to(g)) {
                    g = follow(g);
                    if g == h || edge_of.contains_key(&g) {
                        break;
                    }
                    edge_of.insert(g, edges.len() as u32);
                    sides.push(g);
                }
                edges.push((sides, closed));
            }
        }
        let tol = 4.0 * b.tol();
        let mut out: Vec<Edge> = edges.iter().map(|(s, closed)| self.edge(b, s, *closed, tol)).collect();
        // Pieces of the same pair of faces.
        let centers: Vec<Vec3> = out.iter().map(|e| e.center).collect();
        let mut pairs: HashMap<[u32; 2], Vec<u32>> = HashMap::new();
        for (i, e) in out.iter().enumerate() {
            pairs.entry(e.faces).or_default().push(i as u32);
        }
        for list in pairs.values_mut() {
            in_order(&centers, list, 0);
            for (k, &i) in list.iter().enumerate() {
                out[i as usize].piece = k as u32;
            }
        }
        // Loops of each face.
        let mut seen: HashSet<u32> = HashSet::with_capacity(border.len());
        let mut loops: Vec<Vec<(f64, u32, Vec<(EdgeId, bool)>)>> = vec![Vec::new(); self.faces.len()];
        for &h in &border {
            if seen.contains(&h) {
                continue;
            }
            let face = left(h);
            let mut list: Vec<(EdgeId, bool)> = Vec::new();
            let (mut area, mut length) = (Vec3::ZERO, 0.0);
            let mut g = h;
            let start = b.pos[b.from(h) as usize];
            while seen.insert(g) {
                let (p, q) = (b.pos[b.from(g) as usize], b.pos[b.to(g) as usize]);
                area += (p - start).cross(q - start);
                length += p.distance(q);
                let forward = left(g) < right(g);
                let e = edge_of.get(&if forward { g } else { b.twin[g as usize] }).copied().unwrap_or(NONE);
                if list.last() != Some(&(e, forward)) {
                    list.push((e, forward));
                }
                g = follow(g);
            }
            if list.len() > 1 && list.first() == list.last() {
                list.pop();
            }
            let size = match self.faces[face as usize].surface {
                Surface::Plane { normal, .. } => area.dot(normal),
                _ => length,
            };
            loops[face as usize].push((size, h, list));
        }
        for (f, mut l) in self.faces.iter_mut().zip(loops) {
            l.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            f.loops = l.into_iter().map(|x| x.2).collect();
        }
        self.edges = out;
        self.edge_of = edge_of.into_iter().collect();
        self.edge_of.sort_unstable();
    }

    /// The edge that a side belongs to.
    pub(crate) fn edge_at(&self, b: &Body, h: u32) -> Option<EdgeId> {
        let g = b.twin[h as usize];
        let h = if self.face_of[h as usize / 3] < self.face_of[g as usize / 3] { h } else { g };
        self.edge_of.binary_search_by_key(&h, |e| e.0).ok().map(|i| self.edge_of[i].1)
    }
    /// Do edges end here?
    pub(crate) fn is_corner(&self, b: &Body, v: u32) -> bool {
        let mut n = 0;
        for h in b.fan(b.first_sides()[v as usize]) {
            n += (self.face_of[h as usize / 3] != self.face_of[b.twin[h as usize] as usize / 3]) as u32;
        }
        n > 2
    }

    fn edge(&self, b: &Body, sides: &[u32], closed: bool, tol: f64) -> Edge {
        let (f, g) = (self.face_of[sides[0] as usize / 3], self.face_of[b.twin[sides[0] as usize] as usize / 3]);
        let mut corners: Vec<u32> = sides.iter().map(|&h| b.from(h)).collect();
        if !closed {
            corners.push(b.to(sides[sides.len() - 1]));
        }
        let at: Vec<Vec3> = corners.iter().map(|&v| b.pos[v as usize]).collect();
        let (mut length, mut center, mut bend, mut kink) = (0.0, Vec3::ZERO, 0.0, 0.0);
        for &h in sides {
            let (p, q) = (b.pos[b.from(h) as usize], b.pos[b.to(h) as usize]);
            let l = p.distance(q);
            length += l;
            center += (p + q) * (0.5 * l);
            let t = b.twin[h as usize];
            let far = b.pos[b.to(next(t)) as usize];
            let [x, y, z] = b.corners(h / 3);
            bend += orient3d(x, y, z, far).signum() * l;
            // Exact normals on both sides where there are surfaces.
            let mid = (p + q) * 0.5;
            let normal = |t: u32, face: u32| {
                let m = b.cross(t).unit();
                let n = self.faces[face as usize].surface.normal_at(mid).unwrap_or(m);
                if n.dot(m) < 0.0 { -n } else { n }
            };
            kink += normal(h / 3, f).dot(normal(t / 3, g)) * l;
        }
        let center = if length > 0.0 { center / length } else { at[0] };
        let (s, e) = (&self.faces[f as usize].surface, &self.faces[g as usize].surface);
        let mut curve = curve(&at, closed, s, e, tol);
        if let Curve3::Circle { radius, center, axis } = &mut curve {
            // Right-handed along the edge; exact length.
            let turn: f64 = at.windows(2).map(|w| (w[0] - *center).cross(w[1] - *center).dot(*axis)).sum();
            if turn < 0.0 {
                *axis = -*axis;
            }
            let steps = at.windows(2).map(|w| w[0].distance(w[1])).chain(closed.then(|| at[0].distance(at[at.len() - 1])));
            length = steps.map(|c| 2.0 * *radius * libm::asin((c / (2.0 * *radius)).min(1.0))).sum();
        }
        Edge {
            faces: [f, g],
            piece: 0,
            curve,
            length,
            inner: bend > 0.0,
            smooth: kink
                > 0.996 * sides.iter().map(|&h| b.pos[b.from(h) as usize].distance(b.pos[b.to(h) as usize])).sum::<f64>(),
            closed,
            corners,
            center,
        }
    }
}

/// Line, circle or neither.
fn curve(at: &[Vec3], closed: bool, s: &Surface, t: &Surface, tol: f64) -> Curve3 {
    let (a, z) = (at[0], at[at.len() - 1]);
    if !closed && at.iter().all(|&p| point_segment(p, a, z).0 <= tol) {
        return Curve3::Line;
    }
    let fits = |center: Vec3, axis: Vec3, radius: f64| {
        radius > tol && at.iter().all(|&p| (p - center).dot(axis).abs() <= tol && ((p - center).length() - radius).abs() <= tol)
    };
    // Axes that the surfaces know.
    let axis = |s: &Surface, o: &Surface| match (s, o) {
        (Surface::Cylinder { origin, axis, .. }, _) => Some((*origin, *axis)),
        (Surface::Cone { apex, axis, .. }, _) => Some((*apex, *axis)),
        (Surface::Torus { center, axis, .. }, _) => Some((*center, *axis)),
        (Surface::Revolved(r), _) => Some((r.frame.origin, r.frame.z)),
        (Surface::Sphere { center, .. }, Surface::Plane { normal, .. }) => Some((*center, *normal)),
        (Surface::Sphere { center, .. }, Surface::Sphere { center: c, .. }) => Some((*center, (*c - *center).unit())),
        _ => None,
    };
    for (o, n) in [axis(s, t), axis(t, s)].into_iter().flatten() {
        let center = o + n * (a - o).dot(n);
        let measured = a.distance(center);
        // The radius of the cylinder itself, if there is one.
        let radius = [s, t].into_iter().find_map(|s| match s {
            Surface::Cylinder { radius, .. } if (radius - measured).abs() <= tol => Some(*radius),
            _ => None,
        });
        if n != Vec3::ZERO && fits(center, n, radius.unwrap_or(measured)) {
            return Curve3::Circle { center, axis: n, radius: radius.unwrap_or(measured) };
        }
    }
    // Neither knows: three corners far apart, and enough others to believe it.
    if at.len() >= 12 {
        let (p, q, r) = (a, at[at.len() / 3], at[2 * at.len() / 3]);
        let (u, v) = (q - p, r - p);
        let n = u.cross(v);
        if n.length2() > 0.0 {
            let c = (n.cross(u) * v.length2() + v.cross(n) * u.length2()) / (2.0 * n.length2());
            if fits(p + c, n.unit(), c.length()) {
                return Curve3::Circle { center: p + c, axis: n.unit(), radius: c.length() };
            }
        }
    }
    Curve3::Other
}

/// What became of the faces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    pub new: Vec<FaceName>,
    pub gone: Vec<FaceName>,
    /// Same name, other area or center.
    pub changed: Vec<FaceName>,
    pub unchanged: Vec<FaceName>,
    /// Origins that have more pieces than before.
    pub split: Vec<Origin>,
    /// Origins that are now part of another face.
    pub merged: Vec<(Origin, FaceName)>,
}

pub fn changes(before: &[&Solid], after: &Solid) -> Changes {
    let mut c = Changes::default();
    let all = |f: &Face| Origin { step: f.name.step, role: f.name.role };
    let old: HashMap<FaceName, &Face> = before.iter().flat_map(|s| s.faces()).map(|f| (f.name, f)).collect();
    let new: HashMap<FaceName, &Face> = after.faces().iter().map(|f| (f.name, f)).collect();
    let count = |m: &HashMap<FaceName, &Face>| {
        let mut n: HashMap<Origin, u32> = HashMap::new();
        m.values().for_each(|f| *n.entry(all(f)).or_default() += 1);
        n
    };
    let (was, is) = (count(&old), count(&new));
    let into: HashMap<Origin, FaceName> = after.faces().iter().flat_map(|f| f.also.iter().map(|&o| (o, f.name))).collect();
    for f in after.faces() {
        match old.get(&f.name) {
            None if was.contains_key(&all(f)) => c.changed.push(f.name),
            None => c.new.push(f.name),
            Some(o) if (o.area - f.area).abs() <= 1e-9 * o.area.max(1.0) && o.center.distance(f.center) < 1e-6 => {
                c.unchanged.push(f.name)
            }
            Some(_) => c.changed.push(f.name),
        }
    }
    for f in before.iter().flat_map(|s| s.faces()) {
        if !new.contains_key(&f.name) {
            match into.get(&all(f)) {
                Some(&n) => c.merged.push((all(f), n)),
                None => c.gone.push(f.name),
            }
        }
    }
    c.split = is.iter().filter(|(o, n)| was.get(o).is_some_and(|w| w < n)).map(|x| *x.0).collect();
    c.split.sort_unstable();
    c.merged.sort_unstable();
    c.merged.dedup();
    c
}

impl Solid {
    pub fn faces(&self) -> &[Face] {
        &self.body().topology().faces
    }
    pub fn edges(&self) -> &[Edge] {
        &self.body().topology().edges
    }
    /// For each triangle the position of its face in `faces`.
    pub fn face_of_triangle(&self) -> &[FaceId] {
        &self.body().topology().face_of
    }
    /// The face with this name. If that piece is gone: the piece of the same origin, or of a face that has swallowed it, whose
    /// center is closest to `near`.
    pub fn find_face(&self, name: FaceName, near: Vec3) -> Option<FaceId> {
        let faces = self.faces();
        let same = |f: &Face| (f.name.step, f.name.role) == (name.step, name.role);
        let pieces = faces.iter().filter(|f| same(f)).count();
        // With other pieces around, a number alone can have moved on to another piece.
        if pieces == 1 || near == Vec3::ZERO {
            if let Some(i) = faces.iter().position(|f| f.name == name || (pieces == 1 && same(f))) {
                return Some(i as FaceId);
            }
        }
        let o = Origin { step: name.step, role: name.role };
        let far = |f: &Face| f.center.distance(near);
        let of = |i: &(usize, &Face)| (i.0, far(i.1));
        let best = |it: &mut dyn Iterator<Item = (usize, f64)>| it.min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0 as FaceId);
        best(&mut faces.iter().enumerate().filter(|f| same(f.1)).map(|f| of(&f)))
            .or_else(|| best(&mut faces.iter().enumerate().filter(|f| f.1.also.contains(&o)).map(|f| of(&f))))
    }
    /// The edge between two faces; of several the one with this piece number, or if that is gone, the one closest to `near`.
    pub fn find_edge(&self, a: FaceId, b: FaceId, piece: u32, near: Vec3) -> Option<EdgeId> {
        let key = [a.min(b), a.max(b)];
        let all = || self.edges().iter().enumerate().filter(|e| e.1.faces == key);
        all()
            .find(|e| e.1.piece == piece)
            .or_else(|| all().min_by(|x, y| x.1.center.distance(near).total_cmp(&y.1.center.distance(near))))
            .map(|e| e.0 as EdgeId)
    }
}
