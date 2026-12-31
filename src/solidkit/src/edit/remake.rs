//! Takes faces out of a mesh, moves corners, and fills flat faces anew from their borders.

use crate::body::{Body, Raw, Solid};
use crate::cdt::Cdt;
use crate::combine::weave::flat_view;
use crate::error::{FaceId, Result};
use crate::geom::{Box3, Vec2, Vec3};
use crate::job::Job;
use crate::surface::Surface;
use std::collections::{HashMap, HashSet};

pub(super) struct Remake<'a> {
    pub b: &'a Body,
    pub pos: Vec<Vec3>,
    pub surfaces: Vec<Surface>,
    /// Faces that vanish. Their borders are closed again by the faces around them.
    pub gone: HashSet<FaceId>,
}

/// Sides from corner to corner.
type Sides = Vec<(u32, u32)>;

impl<'a> Remake<'a> {
    pub fn new(s: &'a Solid) -> Remake<'a> {
        let b = s.body();
        Remake { b, pos: b.pos.clone(), surfaces: b.patches.iter().map(|p| p.surface.clone()).collect(), gone: HashSet::new() }
    }

    /// Triangles inside of an outline, or `None` if it is not clean.
    fn fill(&self, sides: &Sides, normal: Vec3, tol: f64) -> Option<Vec<[u32; 3]>> {
        let mut used: Vec<u32> = sides.iter().flat_map(|s| [s.0, s.1]).collect();
        used.sort_unstable();
        used.dedup();
        let view = flat_view(normal);
        let points: Vec<Vec2> = used.iter().map(|&v| view(self.pos[v as usize])).collect();
        let find = |v: u32| used.binary_search(&v).unwrap_or(0) as u32;
        let lines: Vec<(u32, u32)> = sides.iter().map(|s| (find(s.0), find(s.1))).collect();
        let (mut cdt, mut flaws) = (Cdt::new(), Vec::new());
        if !cdt.run(&points, &lines, tol, &mut flaws) {
            return None;
        }
        let t = cdt.triangles();
        t.iter().all(|t| t.wind == 1).then(|| t.iter().map(|t| t.corners.map(|c| used[c as usize])).collect())
    }

    /// The new solid. `None` if it does not work out: a face turns over, an outline crosses itself, or parts run into each other.
    pub fn done(self, job: &Job) -> Result<Option<Solid>> {
        let b = self.b;
        let top = b.topology();
        let tol = Box3::of(self.pos.iter().copied()).reach().max(b.bounds.0.reach()) * crate::GRAIN;
        let tol = tol.max(b.grain);
        let moved: Vec<bool> = self.pos.iter().zip(&b.pos).map(|(p, q)| p != q).collect();
        let flat = |f: FaceId| matches!(self.surfaces[top.faces[f as usize].patch as usize], Surface::Plane { .. });
        // Flat faces that lose a neighbor, or in which a moved corner turns a triangle over, are filled anew.
        let turned = |t: usize| {
            let [p, q, r] = b.tri[t].map(|v| self.pos[v as usize]);
            let n = (q - p).cross(r - p);
            let long = p.distance(q).max(q.distance(r)).max(r.distance(p));
            n.dot(b.cross(t as u32)) <= 0.0 || n.length() < 0.75 * tol * long
        };
        let mut anew: HashSet<FaceId> = HashSet::new();
        let mut caps: HashMap<FaceId, Sides> = HashMap::new();
        for t in 0..b.tri.len() as u32 {
            let f = top.face_of[t as usize];
            if self.gone.contains(&f) {
                for h in 3 * t..3 * t + 3 {
                    let g = top.face_of[b.twin[h as usize] as usize / 3];
                    if self.gone.contains(&g) {
                        continue;
                    }
                    if flat(g) {
                        anew.insert(g);
                    } else {
                        // The outline of the hole in a round face, turned so that the hole lies to its left.
                        caps.entry(g).or_default().push((b.from(h), b.to(h)));
                    }
                }
            } else if flat(f) && !anew.contains(&f) && b.tri[t as usize].iter().any(|&v| moved[v as usize]) && turned(t as usize)
            {
                anew.insert(f);
            }
        }
        let mut raw = Raw { patches: b.patches.clone(), grain: b.grain, ..Raw::default() };
        for (p, s) in raw.patches.iter_mut().zip(&self.surfaces) {
            p.surface = s.clone();
        }
        let mut new: Vec<u32> = Vec::new();
        let mut outlines: HashMap<FaceId, Sides> = HashMap::new();
        for t in 0..b.tri.len() as u32 {
            let f = top.face_of[t as usize];
            if self.gone.contains(&f) {
                continue;
            }
            if anew.contains(&f) {
                for h in 3 * t..3 * t + 3 {
                    let g = top.face_of[b.twin[h as usize] as usize / 3];
                    if g != f && !self.gone.contains(&g) {
                        outlines.entry(f).or_default().push((b.from(h), b.to(h)));
                    }
                }
                continue;
            }
            let c = b.tri[t as usize];
            if c.iter().any(|&v| moved[v as usize]) {
                if turned(t as usize) {
                    return Ok(None);
                }
                new.push(raw.tri.len() as u32);
            }
            raw.tri.push(c);
            raw.patch.push(b.patch[t as usize]);
        }
        let mut list: Vec<(FaceId, Sides, Vec3)> = Vec::new();
        for f in anew {
            // A face whose whole border is gone vanishes with it.
            let Some(o) = outlines.remove(&f) else { return Ok(None) };
            let Surface::Plane { normal, .. } = self.surfaces[top.faces[f as usize].patch as usize] else { continue };
            list.push((f, o, normal));
        }
        for (f, o) in caps {
            let n = o.iter().fold(Vec3::ZERO, |n, s| {
                n + (self.pos[s.0 as usize] - self.pos[o[0].0 as usize]).cross(self.pos[s.1 as usize] - self.pos[o[0].0 as usize])
            });
            list.push((f, o, n.unit()));
        }
        list.sort_by_key(|x| x.0);
        for (f, o, n) in list {
            // Straight lines need no corners in between, unless another face uses them; that is left to later joins.
            let Some(tris) = (n != Vec3::ZERO).then(|| self.fill(&o, n, tol)).flatten() else { return Ok(None) };
            for t in tris {
                new.push(raw.tri.len() as u32);
                raw.tri.push(t);
                raw.patch.push(top.faces[f as usize].patch);
            }
        }
        // If nothing else lies in the space that the moved corners pass through, nothing can be run into.
        let way = Box3::of((0..self.pos.len()).filter(|&v| moved[v]).flat_map(|v| [b.pos[v], self.pos[v]])).grown(4.0 * tol);
        // That goes for corners that all move alike; others can run into each other.
        let mut ways = (0..self.pos.len()).filter(|&v| moved[v]).map(|v| self.pos[v] - b.pos[v]);
        let alike = ways.next().is_some_and(|w| ways.all(|x| x.distance(w) <= 0.25 * tol));
        let mut free = self.gone.is_empty() && alike;
        if free {
            b.bvh().near_box(&way, |t| {
                free = free && (b.tri[t as usize].iter().any(|&v| moved[v as usize]) || !Box3::of(b.corners(t)).touches(&way));
            });
        }
        let b_tol = b.tol();
        let mut b = crate::make::shapes::Builder { raw };
        b.raw.pos = self.pos;
        b.drop_unused();
        job.check()?;
        let Ok(s) = Solid::from_raw(b.raw) else { return Ok(None) };
        job.check()?;
        // New triangles must not run through others. If the tolerance has grown a lot, old ones could do so as well now.
        let body = s.body();
        if body.tol() > 4.0 * b_tol {
            new = (0..body.tri.len() as u32).collect();
            free = false;
        }
        if s.is_empty()
            || s.volume() <= s.area() * tol
            || (!free && body.runs_into_itself_or_stops(&new, job)?)
            || body.misplaced_shells().1 > 0
        {
            return Ok(None);
        }
        Ok(Some(s))
    }
}

impl Remake<'_> {
    /// Corners of a face.
    pub fn corners_of(&self, f: FaceId) -> Vec<u32> {
        let top = self.b.topology();
        let mut v: Vec<u32> = (0..self.b.tri.len()).filter(|&t| top.face_of[t] == f).flat_map(|t| self.b.tri[t]).collect();
        v.sort_unstable();
        v.dedup();
        v
    }
    /// The side along which a corner of face f can slide when f moves: the one kinked edge or fold that leaves the face.
    /// `None` if there is no or more than one.
    pub fn rail(&self, f: FaceId, v: u32) -> Option<Vec3> {
        let b = self.b;
        let top = b.topology();
        let mut found: Option<Vec3> = None;
        for h in b.fan(b.first_sides()[v as usize]) {
            let g = b.twin[h as usize];
            let (x, y) = (top.face_of[h as usize / 3], top.face_of[g as usize / 3]);
            if x == f || y == f || (x == y && crate::combine::weave::flat_across(b, h, b.tol() / 64.0)) {
                continue;
            }
            let d = (b.pos[b.to(h) as usize] - b.pos[v as usize]).unit();
            if found.is_some_and(|o| o.cross(d).length() > 1e-6) {
                return None;
            }
            found = Some(d);
        }
        found.or_else(|| {
            // In the middle of a straight border: square to it, within the neighbor face.
            let h = b
                .fan(b.first_sides()[v as usize])
                .find(|&h| top.face_of[h as usize / 3] == f && top.face_of[b.twin[h as usize] as usize / 3] != f)?;
            let along = (b.pos[b.to(h) as usize] - b.pos[v as usize]).unit();
            let n = b.cross(b.twin[h as usize] / 3).unit();
            Some(n.cross(along).unit())
        })
    }
}
