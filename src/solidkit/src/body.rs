//! The solid: a closed, oriented, manifold triangle mesh whose triangles know their exact surface.
//!
//! Side `h = 3 * t + i` of the mesh runs from corner i of triangle t to corner i + 1. `twin[h]` is the same side of the
//! neighbor, running the other way. Every way to make a `Body` ends in `Body::checked`, which proves that the mesh is
//! closed, oriented and manifold before anybody sees it.

use crate::bvh::{Boxes, Bvh};
use crate::error::{Error, ErrorKind, Result};
use crate::geom::{Box3, Transform, Vec3};
use crate::measure::Mass;
use crate::par;
use crate::surface::Surface;
use crate::topology::Topology;
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};

/// Coordinates may be this large, in millimeters.
pub const FARTHEST: f64 = 100_000.0;
/// Smaller numbers are taken as zero; keeps the exact arithmetic away from underflow.
const TINY: f64 = 1e-40;
/// In parts with fewer triangles than this nothing is left unlooked at.
pub(crate) const SMALL: usize = 20_000;
/// The tolerance relative to the largest coordinate: 2^-22.
pub const GRAIN: f64 = 1.0 / 4_194_304.0;

#[inline]
pub fn next(h: u32) -> u32 {
    if h % 3 == 2 { h - 2 } else { h + 1 }
}
#[inline]
pub fn prev(h: u32) -> u32 {
    if h % 3 == 0 { h + 2 } else { h - 1 }
}

/// Which step made a face, and which part of that step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Origin {
    pub step: u32,
    pub role: u32,
}

/// A surface with its origin. Its triangles need not hang together: a cut can leave several pieces.
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    pub origin: Origin,
    /// Origins of other patches that lay on the same surface and grew together with this one.
    pub also: Vec<Origin>,
    pub surface: Surface,
}

impl Patch {
    pub fn new(step: u32, role: u32, surface: Surface) -> Patch {
        Patch { origin: Origin { step, role }, also: Vec::new(), surface }
    }
    /// The patch as part of a solid that is turned inside out. Only planes know which side is outside.
    pub(crate) fn turned(&self) -> Patch {
        let mut p = self.clone();
        if let Surface::Plane { normal, .. } = &mut p.surface {
            *normal = -*normal;
        }
        p
    }
}

#[derive(Debug, Default)]
pub(crate) struct Body {
    pub pos: Vec<Vec3>,
    pub tri: Vec<[u32; 3]>,
    pub twin: Vec<u32>,
    /// Patch of each triangle.
    pub patch: Vec<u32>,
    pub patches: Vec<Patch>,
    /// The solid's own tolerance if its numbers were rounded somewhere (a file with 32 bit numbers), else 0.
    pub grain: f64,
    pub bounds: Bounds,
    pub bvh: OnceLock<Bvh>,
    topology: OnceLock<Topology>,
    mass: OnceLock<Mass>,
    shells: OnceLock<(Vec<u32>, usize)>,
    first: OnceLock<Vec<u32>>,
    /// A box around each triangle, a little too large at most.
    boxes: OnceLock<Boxes>,
    /// The triangles that are new since somebody looked last whether the surface runs through itself. `None`: nobody knows, so all of them.
    fresh: Option<Vec<u32>>,
    /// Somebody has looked, and it was all right.
    seen: AtomicBool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Bounds(pub Box3);
impl Default for Bounds {
    fn default() -> Self {
        Bounds(Box3::EMPTY)
    }
}

/// A solid. Never changes; a copy is free and can be used from any thread. It may be empty, and it may have several pieces.
#[derive(Clone, Debug)]
pub struct Solid(pub(crate) Arc<Body>);

impl Default for Solid {
    fn default() -> Self {
        Solid::empty()
    }
}

/// Computes a value the first time it is asked for. The work is done outside of the lock: work on many cores can pick up other
/// jobs while it waits, and one of those may ask for the same value. With `get_or_init` that thread would wait for itself.
fn once<T>(cell: &OnceLock<T>, f: impl FnOnce() -> T) -> &T {
    if let Some(x) = cell.get() {
        return x;
    }
    let x = f();
    cell.get_or_init(|| x)
}

/// The raw parts of a mesh on the way to becoming a `Body`.
#[derive(Default, Debug, Clone)]
pub(crate) struct Raw {
    pub pos: Vec<Vec3>,
    pub tri: Vec<[u32; 3]>,
    /// Empty: to be found from the corner numbers.
    pub twin: Vec<u32>,
    pub patch: Vec<u32>,
    pub patches: Vec<Patch>,
    pub grain: f64,
    /// The first corners whose fans need no proof: their triangles are those of a proven solid, all of them, in the same order.
    pub proven: u32,
    /// See `Body::fresh`.
    pub fresh: Option<Vec<u32>>,
}

/// For every side its twin. Fails if a side has none or more than one.
pub(crate) fn find_twins(tri: &[[u32; 3]], corners: usize) -> Result<Vec<u32>> {
    let sides = tri.len() * 3;
    let to = |h: u32| tri[h as usize / 3][(h as usize + 1) % 3];
    let count: Vec<AtomicU32> = par::make(corners + 1, |_| AtomicU32::new(0));
    let small = tri.len() < par::SMALL;
    let each = |f: &(dyn Fn(usize) + Sync)| {
        if small { (0..tri.len()).for_each(f) } else { (0..tri.len()).into_par_iter().with_min_len(1024).for_each(f) }
    };
    each(&|t| {
        for v in tri[t] {
            count[v as usize].fetch_add(1, Relaxed);
        }
    });
    let start = par::running_sum(count.iter().map(|c| c.load(Relaxed)), corners + 1);
    for (c, s) in count.iter().zip(&start) {
        c.store(*s, Relaxed);
    }
    let list: Vec<AtomicU32> = par::make(sides, |_| AtomicU32::new(0));
    each(&|t| {
        for i in 0..3 {
            let slot = count[tri[t][i] as usize].fetch_add(1, Relaxed);
            list[slot as usize].store((3 * t + i) as u32, Relaxed);
        }
    });
    let fan = |v: u32| &list[start[v as usize] as usize..start[v as usize + 1] as usize];
    let twin = par::make(sides, |h| {
        let (u, v) = (tri[h / 3][h % 3], to(h as u32));
        let mut back = fan(v).iter().map(|g| g.load(Relaxed)).filter(|&g| to(g) == u);
        let first = back.next();
        let same = fan(u).iter().filter(|g| to(g.load(Relaxed)) == v).count();
        match first {
            Some(g) if same == 1 && back.next().is_none() => g,
            _ => u32::MAX,
        }
    });
    match twin.iter().position(|&g| g == u32::MAX) {
        None => Ok(twin),
        Some(h) => Err(Error::bad(format!(
            "side {h} from corner {} to {} does not have exactly one neighbor",
            tri[h / 3][h % 3],
            to(h as u32)
        ))),
    }
}

impl Body {
    /// The only door: checks everything that must hold for a solid.
    pub fn checked(mut raw: Raw) -> Result<Body> {
        let n = raw.tri.len();
        if n == 0 {
            return Ok(Body::default());
        }
        if n >= (1 << 31) / 3 || raw.pos.len() >= u32::MAX as usize {
            return Err(Error::new(ErrorKind::TooLarge, format!("{n} triangles")));
        }
        if raw.patch.len() != n || raw.patches.is_empty() || raw.patches.len() >= u32::MAX as usize {
            return Err(Error::internal("patch list does not fit the triangles"));
        }
        let corners = raw.pos.len() as u32;
        let patches = raw.patches.len() as u32;
        let known = raw.twin.len() == 3 * n;
        if !known && !raw.twin.is_empty() {
            return Err(Error::internal("twin list does not fit the triangles"));
        }
        // All in one pass: this is most of the work of the proof.
        let good = |t: usize| {
            let v = raw.tri[t];
            let [a, b, c] = v;
            a < corners
                && b < corners
                && c < corners
                && a != b
                && b != c
                && c != a
                && raw.patch[t] < patches
                && (!known
                    || (0..3).all(|i| {
                        let g = raw.twin[3 * t + i] as usize;
                        g < 3 * n
                            && raw.twin[g] as usize == 3 * t + i
                            && raw.tri[g / 3][g % 3] == v[(i + 1) % 3]
                            && raw.tri[g / 3][(g + 1) % 3] == v[i]
                    }))
        };
        if let Some(&t) = par::which(n, |t| !good(t)).first() {
            return Err(Error::internal(format!(
                "triangle {t} {:?} is not possible, or its sides are not paired",
                raw.tri[t as usize]
            )));
        }
        let clean = |x: f64| if x.abs() < TINY { 0.0 } else { x };
        let far = |p: &Vec3| !(p.x.abs() <= FARTHEST && p.y.abs() <= FARTHEST && p.z.abs() <= FARTHEST);
        par::pieces(&mut raw.pos, |_, c| c.iter_mut().for_each(|p| *p = Vec3 { x: clean(p.x), y: clean(p.y), z: clean(p.z) }));
        if let Some(&v) = par::which(raw.pos.len(), |v| far(&raw.pos[v])).first() {
            let p = raw.pos[v as usize];
            return Err(if p.is_finite() {
                Error::new(ErrorKind::TooLarge, "a corner is too far away").at(p)
            } else {
                Error::bad("a corner is not a number")
            });
        }
        if raw.twin.is_empty() {
            raw.twin = find_twins(&raw.tri, raw.pos.len())?;
        }
        let bounds = bounds_of(&raw.pos);
        let body = Body {
            pos: raw.pos,
            tri: raw.tri,
            twin: raw.twin,
            patch: raw.patch,
            patches: raw.patches,
            grain: raw.grain,
            bounds: Bounds(bounds),
            bvh: OnceLock::new(),
            topology: OnceLock::new(),
            mass: OnceLock::new(),
            shells: OnceLock::new(),
            first: OnceLock::new(),
            boxes: OnceLock::new(),
            fresh: raw.fresh,
            seen: AtomicBool::new(false),
        };
        body.prove(raw.proven)?;
        Ok(body)
    }

    /// The second half of the proof (the first, that every side has its twin running the other way, is done in `checked` or by
    /// `find_twins`): every corner is used, the triangles around it form one fan, and no two edges join the same corners.
    fn prove(&self, proven: u32) -> Result<()> {
        // The fan around a corner must contain all sides that start there.
        let first = proven as usize;
        let n = self.pos.len() - first.min(self.pos.len());
        let start: Vec<AtomicU32> = par::make(n, |_| AtomicU32::new(u32::MAX));
        let count: Vec<AtomicU32> = par::make(n, |_| AtomicU32::new(0));
        let note = |t: usize| {
            for i in 0..3 {
                if let Some(v) = (self.tri[t][i] as usize).checked_sub(first) {
                    start[v].fetch_min((3 * t + i) as u32, Relaxed);
                    count[v].fetch_add(1, Relaxed);
                }
            }
        };
        if self.tri.len() < par::SMALL {
            (0..self.tri.len()).for_each(note);
        } else {
            (0..self.tri.len()).into_par_iter().with_min_len(4096).for_each(note);
        }
        let one_fan = |v: usize| {
            let n = count[v].load(Relaxed);
            let start = start[v].load(Relaxed);
            if n == 0 {
                return false;
            }
            // Two sides to the same neighbor would be two edges on top of each other.
            let mut seen = [0u32; 24];
            let mut k = 0;
            for h in self.fan(start) {
                if k >= n {
                    return false;
                }
                let to = self.to(h);
                if (k as usize) < seen.len() {
                    if seen[..k as usize].contains(&to) {
                        return false;
                    }
                    seen[k as usize] = to;
                }
                k += 1;
            }
            if k as usize > seen.len() {
                let mut all: Vec<u32> = self.fan(start).map(|h| self.to(h)).collect();
                all.sort_unstable();
                if all.windows(2).any(|w| w[0] == w[1]) {
                    return false;
                }
            }
            k == n
        };
        if let Some(&v) = par::which(n, |v| !one_fan(v)).first() {
            let (n, h) = (count[v as usize].load(Relaxed), start[v as usize].load(Relaxed));
            let to: Vec<u32> = if n == 0 { Vec::new() } else { self.fan(h).take(n as usize + 1).map(|h| self.to(h)).collect() };
            let v = v as usize + first;
            return Err(Error::internal(format!(
                "corner {v} is unused, in two fans, or has two edges to the same corner: {n} triangles, fan {to:?}"
            ))
            .at(self.pos[v]));
        }
        Ok(())
    }

    #[inline]
    pub fn from(&self, h: u32) -> u32 {
        self.tri[h as usize / 3][h as usize % 3]
    }
    #[inline]
    pub fn to(&self, h: u32) -> u32 {
        self.tri[h as usize / 3][(h as usize + 1) % 3]
    }
    #[inline]
    pub fn corners(&self, t: u32) -> [Vec3; 3] {
        let [a, b, c] = self.tri[t as usize];
        [self.pos[a as usize], self.pos[b as usize], self.pos[c as usize]]
    }
    /// Twice the area along the outward normal.
    #[inline]
    pub fn cross(&self, t: u32) -> Vec3 {
        let [a, b, c] = self.corners(t);
        (b - a).cross(c - a)
    }
    /// All sides that start at the same corner as `h`, turning around it.
    pub fn fan(&self, h: u32) -> impl Iterator<Item = u32> + '_ {
        let mut g = Some(h);
        std::iter::from_fn(move || {
            let now = g?;
            let n = self.twin[prev(now) as usize];
            g = (n != h).then_some(n);
            Some(now)
        })
    }
    /// The triangles somebody still has to look at: does the surface run through itself there? `None`: all of them.
    pub fn unseen(&self) -> Option<&[u32]> {
        if self.seen.load(Relaxed) { Some(&[]) } else { self.fresh.as_deref() }
    }
    /// For a part made from this one, whose triangles have new numbers (`u32::MAX`: gone): what nobody has looked at yet. Of a small part that nobody knows
    /// anything about that is everything; a large one stays unknown.
    pub fn unseen_as(&self, number: &[u32]) -> Option<Vec<u32>> {
        let new = |t: &u32| Some(number[*t as usize]).filter(|n| *n != u32::MAX);
        match self.unseen() {
            Some(l) => Some(l.iter().filter_map(new).collect()),
            None if self.tri.len() < SMALL => Some((0..self.tri.len() as u32).filter_map(|t| new(&t)).collect()),
            None => None,
        }
    }
    /// All of `unseen` was looked at and is all right.
    pub fn looked_at(&self) {
        self.seen.store(true, Relaxed);
    }
    /// For each corner the lowest side that starts there.
    pub fn first_sides(&self) -> &[u32] {
        once(&self.first, || {
            let mut first = vec![u32::MAX; self.pos.len()];
            for t in (0..self.tri.len()).rev() {
                for i in (0..3).rev() {
                    first[self.tri[t][i] as usize] = (3 * t + i) as u32;
                }
            }
            first
        })
    }
    pub fn bvh(&self) -> &Bvh {
        once(&self.bvh, || Bvh::new(&self.pos, &self.tri))
    }
    pub fn boxes(&self) -> &Boxes {
        once(&self.boxes, || {
            Boxes::new(self.tri.len(), |t| {
                let [a, b, c] = self.corners(t as u32);
                Box3 { min: a.min(b).min(c), max: a.max(b).max(c) }
            })
        })
    }
    /// The triangles whose boxes touch this one.
    pub fn reaching_into(&self, region: &Box3) -> Vec<u32> {
        self.boxes().touching(region)
    }
    /// A tree of only those, see `Bvh::some`.
    pub fn near(&self, region: &Box3) -> Bvh {
        Bvh::some(&self.pos, &self.tri, self.reaching_into(region))
    }
    pub fn mass(&self) -> &Mass {
        once(&self.mass, || crate::measure::mass(self))
    }
    pub fn topology(&self) -> &Topology {
        once(&self.topology, || Topology::new(self))
    }
    /// See `Solid::tolerance`.
    pub fn tol(&self) -> f64 {
        self.grain.max(self.bounds.0.reach() * GRAIN)
    }
    /// For each corner the number of its shell (a connected piece of the surface), and how many there are. Numbered by
    /// their first triangle.
    pub fn shells(&self) -> &(Vec<u32>, usize) {
        once(&self.shells, || self.find_shells())
    }
    fn find_shells(&self) -> (Vec<u32>, usize) {
        let mut g = par::Groups::new(self.pos.len());
        for t in &self.tri {
            g.join(t[0], t[1]);
            g.join(t[0], t[2]);
        }
        let mut number = vec![u32::MAX; self.pos.len()];
        let mut n = 0;
        for t in &self.tri {
            let l = g.find(t[0]) as usize;
            if number[l] == u32::MAX {
                number[l] = n;
                n += 1;
            }
        }
        ((0..self.pos.len() as u32).map(|v| number[g.find(v) as usize]).collect(), n as usize)
    }
    /// The part of the mesh made of whole shells, with the patches that are used in it.
    pub fn part(&self, wanted: impl Fn(u32) -> bool + Sync) -> Raw {
        let (mut raw, _) = self.some_shells(wanted);
        let mut used = vec![u32::MAX; self.patches.len()];
        raw.patch.iter().for_each(|&p| used[p as usize] = 0);
        raw.patches.clear();
        for (p, u) in self.patches.iter().zip(&mut used).filter(|x| *x.1 == 0) {
            *u = raw.patches.len() as u32;
            raw.patches.push(p.clone());
        }
        raw.patch.iter_mut().for_each(|p| *p = used[*p as usize]);
        raw
    }
    /// The same with all patches, and the triangles it is made of.
    pub fn some_shells(&self, wanted: impl Fn(u32) -> bool + Sync) -> (Raw, Vec<u32>) {
        let (corner, corners) = par::number(self.pos.len(), 0, |v| wanted(v as u32));
        let (number, _) = par::number(self.tri.len(), 0, |t| wanted(self.tri[t][0]));
        let list = par::which(self.tri.len(), |t| number[t] != u32::MAX);
        let mut pos = Vec::with_capacity(corners as usize);
        pos.extend(self.pos.iter().zip(&corner).filter(|x| *x.1 != u32::MAX).map(|x| *x.0));
        let raw = Raw {
            pos,
            tri: list.iter().map(|&t| self.tri[t as usize].map(|v| corner[v as usize])).collect(),
            twin: list
                .iter()
                .flat_map(|&t| 3 * t..3 * t + 3)
                .map(|h| self.twin[h as usize])
                .map(|g| 3 * number[g as usize / 3] + g % 3)
                .collect(),
            patch: list.iter().map(|&t| self.patch[t as usize]).collect(),
            patches: self.patches.clone(),
            grain: self.grain,
            proven: corners,
            fresh: self.unseen().map(|f| f.iter().map(|&t| number[t as usize]).filter(|&n| n != u32::MAX).collect()),
        };
        (raw, list)
    }
    pub fn raw(&self) -> Raw {
        Raw {
            pos: self.pos.clone(),
            tri: self.tri.clone(),
            twin: self.twin.clone(),
            patch: self.patch.clone(),
            patches: self.patches.clone(),
            grain: self.grain,
            proven: 0,
            fresh: None,
        }
    }
}

pub(crate) fn bounds_of(pos: &[Vec3]) -> Box3 {
    if pos.len() < par::SMALL {
        return Box3::of(pos.iter().copied());
    }
    pos.par_chunks(4096).map(|c| Box3::of(c.iter().copied())).reduce(|| Box3::EMPTY, Box3::union)
}

impl Solid {
    pub(crate) fn from_raw(raw: Raw) -> Result<Solid> {
        Ok(Solid(Arc::new(Body::checked(raw)?)))
    }
    pub(crate) fn body(&self) -> &Body {
        &self.0
    }
    pub fn empty() -> Solid {
        static NONE: OnceLock<Solid> = OnceLock::new();
        NONE.get_or_init(|| Solid(Arc::new(Body::default()))).clone()
    }
    pub fn is_empty(&self) -> bool {
        self.0.tri.is_empty()
    }
    pub fn positions(&self) -> &[Vec3] {
        &self.0.pos
    }
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.0.tri
    }
    pub fn patches(&self) -> &[Patch] {
        &self.0.patches
    }
    /// For each triangle its position in `patches`.
    pub fn patch_of_triangle(&self) -> &[u32] {
        &self.0.patch
    }
    pub fn bounds(&self) -> Box3 {
        self.0.bounds.0
    }
    /// Things closer than this count as touching: 2^-22 of the largest coordinate (0.000024 mm at 100 mm), or more for a
    /// solid that was opened from rounded numbers.
    pub fn tolerance(&self) -> f64 {
        self.0.tol()
    }
    /// Do both share the same data? Quick; a `false` says nothing about the shape.
    pub fn is_same(&self, other: &Solid) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    /// A number that changes with every corner, triangle and patch. Equal on all devices for equal solids.
    pub fn fingerprint(&self) -> u64 {
        let mut z = self.0.tri.len() as u64;
        let mut eat = |x: u64| z = crate::rng::mix(z.rotate_left(17) ^ x);
        for p in &self.0.pos {
            eat(p.x.to_bits());
            eat(p.y.to_bits());
            eat(p.z.to_bits());
        }
        for (t, f) in self.0.tri.iter().zip(&self.0.patch) {
            eat((t[0] as u64) << 32 | t[1] as u64);
            eat((t[2] as u64) << 32 | *f as u64);
        }
        z
    }

    /// Moved, turned, scaled or mirrored.
    pub fn transformed(&self, t: &Transform) -> Result<Solid> {
        if self.is_empty() || *t == Transform::IDENTITY {
            return Ok(self.clone());
        }
        let det = t.det();
        let size = t.x.length().max(t.y.length()).max(t.z.length());
        if !t.is_finite() || !(det.abs() > 1e-9 * size * size * size) {
            return Err(Error::bad("a transform that flattens the solid"));
        }
        let b = &*self.0;
        let pos = par::make(b.pos.len(), |i| t.point(b.pos[i]));
        let patches = b.patches.iter().map(|p| Patch { surface: p.surface.transformed(t), ..p.clone() }).collect();
        let mut raw = Raw {
            pos,
            tri: Vec::new(),
            twin: Vec::new(),
            patch: b.patch.clone(),
            patches,
            grain: b.grain * size,
            proven: b.pos.len() as u32,
            fresh: b.unseen().map(<[u32]>::to_vec),
        };
        if det > 0.0 {
            raw.tri = b.tri.clone();
            raw.twin = b.twin.clone();
        } else {
            raw.tri = par::make(b.tri.len(), |t| [b.tri[t][0], b.tri[t][2], b.tri[t][1]]);
            // Sides 0, 1, 2 of the turned triangle are the old sides 2, 1, 0.
            let turned = |h: u32| h - h % 3 + 2 - h % 3;
            raw.twin = par::make(b.twin.len(), |h| turned(b.twin[turned(h as u32) as usize]));
        }
        Solid::from_raw(raw)
    }
    pub fn moved(&self, by: Vec3) -> Result<Solid> {
        self.transformed(&Transform::moved(by))
    }
}
