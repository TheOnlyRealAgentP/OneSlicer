//! Screw threads that can be printed: the usual sizes, the gap between screw and nut, and the helix as a solid.
//!
//! The helix is made here, corner by corner, and handed to the geometry engine with its surfaces. Seen from the axis a thread is
//! a height for each angle and each place along the axis, so its triangles never run through each other.

use solidkit::make::{self, Detail, Extrude, Path2, Region, SegmentKind};
use crate::shapes::said;
use crate::text::Text;
use solidkit::{FaceId, Frame, Job, Patch, Result, Solid, Transform, Surface, Vec3, combine, edit, open, vec2, vec3};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// A size one can buy a screw in, in millimeters. `flats`: the wrench for its head and nut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Known {
    pub name: &'static str,
    pub d: f64,
    pub pitch: f64,
    pub flats: f64,
}
const fn m(name: &'static str, d: f64, pitch: f64, flats: f64) -> Known {
    Known { name, d, pitch, flats }
}
/// inches, turns on an inch, wrench in sixteenths of an inch
const fn inch(name: &'static str, d: f64, turns: f64, flats: f64) -> Known {
    Known { name, d: d * 25.4, pitch: 25.4 / turns, flats: flats * 25.4 / 16.0 }
}
/// ISO 261 (the coarse row) with the wrench sizes of ISO 4017 and ISO 4032.
pub const METRIC: [Known; 25] = [
    m("M3", 3.0, 0.5, 5.5), m("M4", 4.0, 0.7, 7.0), m("M5", 5.0, 0.8, 8.0), m("M6", 6.0, 1.0, 10.0), m("M8", 8.0, 1.25, 13.0),
    m("M10", 10.0, 1.5, 16.0), m("M12", 12.0, 1.75, 18.0), m("M14", 14.0, 2.0, 21.0), m("M16", 16.0, 2.0, 24.0), m("M18", 18.0, 2.5, 27.0),
    m("M20", 20.0, 2.5, 30.0), m("M22", 22.0, 2.5, 34.0), m("M24", 24.0, 3.0, 36.0), m("M27", 27.0, 3.0, 41.0), m("M30", 30.0, 3.5, 46.0),
    m("M33", 33.0, 3.5, 50.0), m("M36", 36.0, 4.0, 55.0), m("M39", 39.0, 4.0, 60.0), m("M42", 42.0, 4.5, 65.0), m("M45", 45.0, 4.5, 70.0),
    m("M48", 48.0, 5.0, 75.0), m("M52", 52.0, 5.0, 80.0), m("M56", 56.0, 5.5, 85.0), m("M60", 60.0, 5.5, 90.0), m("M64", 64.0, 6.0, 95.0),
];
/// Unified coarse (UNC, ASME B1.1).
pub const INCH: [Known; 14] = [
    inch("#8-32", 0.164, 32.0, 5.5), inch("#10-24", 0.19, 24.0, 6.0), inch("1/4-20", 0.25, 20.0, 7.0), inch("5/16-18", 0.3125, 18.0, 8.0),
    inch("3/8-16", 0.375, 16.0, 9.0), inch("7/16-14", 0.4375, 14.0, 10.0), inch("1/2-13", 0.5, 13.0, 12.0), inch("5/8-11", 0.625, 11.0, 15.0),
    inch("3/4-10", 0.75, 10.0, 18.0), inch("7/8-9", 0.875, 9.0, 21.0), inch("1-8", 1.0, 8.0, 24.0), inch("1 1/4-7", 1.25, 7.0, 30.0),
    inch("1 1/2-6", 1.5, 6.0, 36.0), inch("2-4.5", 2.0, 4.5, 48.0),
];
pub fn all() -> impl Iterator<Item = &'static Known> {
    METRIC.iter().chain(&INCH)
}
/// The size these numbers are, if there is one.
pub fn known(d: f64, pitch: f64) -> Option<&'static Known> {
    all().find(|k| (k.d - d).abs() < 1e-3 && (k.pitch - pitch).abs() < 1e-3)
}
pub fn named(name: &str) -> Option<&'static Known> {
    all().find(|k| k.name == name)
}
/// What somebody means who made a pin or a hole of this diameter: the size of that number, or the one it was drilled for.
pub fn meant(d: f64, hole: bool, inches: bool) -> &'static Known {
    let row: &[Known] = if inches { &INCH } else { &METRIC };
    let near = |k: &&Known| (k.d - d).abs();
    if let Some(k) = all().find(|k| near(k) < 0.02) { return k }
    if hole && let Some(k) = row.iter().find(|k| (k.d - k.pitch - d).abs() < 0.06) { return k }
    row.iter().min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(&METRIC[5])
}

/// Diameter, pitch, and the gap between the surfaces of screw and nut when both are made here: each gives half of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    pub d: f64,
    pub pitch: f64,
    pub gap: f64,
}

/// One tooth, with the middle of its crest at 0. For a nut it is the space the screw needs, not the material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    pub crest: f64,
    pub root: f64,
    /// widths of the two flat parts along the axis
    top: f64,
    foot: f64,
    pitch: f64,
}

/// Sides of an outline shorter than this are left out.
const SPLINTER: f64 = 0.003;
/// How steep the slopes at the ends are, seen along the axis. Not as steep as any flank: where a slope and a flank lie side by side
/// they would nearly coincide at some angle. And less than 45 degrees, so it can be printed standing on either end.
const SLOPE: f64 = 0.8;
/// The narrowest flat part, as a share of the pitch.
const EDGE: f64 = 0.04;

impl Spec {
    /// Standard threads have flanks of 60 degrees and fit bought screws. All others are for lids and the like: 90 degrees and less
    /// deep, so that no layer hangs in the air and thin walls stay whole.
    fn shape(&self) -> (f64, f64, f64) {
        if known(self.d, self.pitch).is_some() { ((PI / 6.0).tan(), 0.125, 0.25) } else { (1.0, 0.15, 0.15) }
    }
    pub fn check(&self) -> std::result::Result<(), Text> {
        let no = |what: &'static str, l: f64, h: f64| Err(Text::new(what).with_length(l).with_length(h));
        if !(2.0..=500.0).contains(&self.d) { return no("The diameter of a thread has to be between %1% and %2%.", 2.0, 500.0) }
        if !(0.3..=20.0).contains(&self.pitch) || self.depth() > 0.35 * self.d { return no("The pitch of this thread has to be between %1% and %2%.", 0.3, (0.6 * self.d).min(20.0)) }
        if !(self.gap >= 0.0) { return Err(Text::new("The gap can't be less than nothing.")) }
        Ok(())
    }
    /// How deep the thread is without any gap.
    pub fn depth(&self) -> f64 {
        let (tan, top, foot) = self.shape();
        self.pitch * (1.0 - top - foot) / (2.0 * tan)
    }
    pub fn profile(&self, nut: bool) -> Profile {
        let (tan, top, foot) = self.shape();
        let (p, r, h, half) = (self.pitch, self.d / 2.0, self.depth(), self.gap / 2.0);
        // all sides move by half of the gap, straight out of the surface: the flanks more than that along the axis
        let along = { let cos = 1.0 / (1.0f64 + tan * tan).sqrt(); 2.0 * half * (1.0 - tan * cos) / cos };
        let out = if nut { half } else { -half };
        let (mut crest, mut root) = (r + out, r - h + out);
        let (mut top, mut foot) = (top * p + if nut { along } else { -along }, foot * p + if nut { -along } else { along });
        // too narrow to be there: the tip is flatter
        if top < EDGE * p { crest -= (EDGE * p - top) / (2.0 * tan); top = EDGE * p }
        if foot < EDGE * p { root += (EDGE * p - foot) / (2.0 * tan); foot = EDGE * p }
        Profile { crest, root, top, foot, pitch: p }
    }
    /// How far screw and nut reach into each other.
    pub fn hold(&self) -> f64 {
        self.profile(false).crest - self.profile(true).root
    }
    /// The largest gap that leaves enough of the thread to hold: more than a third of its depth.
    pub fn most_gap(&self) -> f64 {
        let (mut l, mut h) = (0.0, self.pitch);
        for _ in 0..40 { let g = (l + h) / 2.0; if (Spec { gap: g, ..*self }).hold() > 0.36 * self.depth() { l = g } else { h = g } }
        l
    }
    /// The gap a printed thread needs: about three quarters of the nozzle, less where the thread is too fine for that.
    pub fn usual_gap(d: f64, pitch: f64, nozzle: f64) -> f64 {
        let most = Spec { d, pitch, gap: 0.0 }.most_gap();
        ((0.75 * nozzle).min(0.7 * most) * 20.0).round().max(1.0) / 20.0
    }
}

/// How a thread begins and ends along the axis. The radius of the helix is kept under `hi` and over `lo`, both given as places
/// along the axis with a radius, from the first to the last place of the solid.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub from: f64,
    pub to: f64,
    pub hi: Vec<(f64, f64)>,
    pub lo: Vec<(f64, f64)>,
    /// None: the helix is filled inside. Else the space around it, up to this radius: what cuts a thread on a pin.
    pub around: Option<f64>,
}

/// Which line limits the radius: a side of the tooth in some turn, or a piece of `hi` or `lo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Side { Tooth(i64, u8), High(u8), Low(u8), Begin, End }
/// The last roles of a thread's faces, for those who want to know what they touched.
const ROLES: [u32; 9] = [1, 2, 3, 4, 10, 30, 50, 51, 52];

struct Place { id: (Side, Side), order: f64, z: f64, r: f64, corner: u32 }

fn line(l: &[(f64, f64)], z: f64) -> f64 {
    let k = l.partition_point(|p| p.0 <= z).clamp(1, l.len() - 1);
    let (a, b) = (l[k - 1], l[k]);
    a.1 + (b.1 - a.1) * ((z - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

impl Profile {
    fn corner(&self, j: usize) -> (f64, f64) {
        let (t, f, p) = (self.top / 2.0, self.foot / 2.0, self.pitch);
        [(-t, self.crest), (t, self.crest), (p / 2.0 - f, self.root), (p / 2.0 + f, self.root)][j]
    }

    /// The outline of the thread at one angle, from the first to the last place along the axis. `turn`: how much of a turn the angle
    /// is; the thread climbs by a pitch in one. The sides between the places come with it.
    fn column(&self, s: &Shape, turn: f64) -> (Vec<Place>, Vec<Side>) {
        let up = self.pitch * turn;
        // everything is straight between these
        let mut cuts: Vec<f64> = vec![s.from, s.to];
        cuts.extend(s.hi.iter().chain(&s.lo).map(|p| p.0));
        let first = ((s.from - up) / self.pitch).floor() as i64 - 1;
        let last = ((s.to - up) / self.pitch).ceil() as i64 + 1;
        for k in first..=last { for j in 0..4 { cuts.push(self.corner(j).0 + up + k as f64 * self.pitch) } }
        cuts.retain(|z| *z >= s.from && *z <= s.to);
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        let tooth = |z: f64| -> (Side, f64) {
            let q = (z - up + self.top / 2.0) / self.pitch;
            let k = q.floor();
            let at = (q - k) * self.pitch - self.top / 2.0;
            let j = (0..4).rev().find(|j| at >= self.corner(*j).0).unwrap_or(0);
            let (a, b) = (self.corner(j), if j < 3 { self.corner(j + 1) } else { (self.pitch - self.top / 2.0, self.crest) });
            (Side::Tooth(k as i64, j as u8), a.1 + (b.1 - a.1) * (at - a.0) / (b.0 - a.0))
        };
        let piece = |l: &[(f64, f64)], z: f64| l.partition_point(|p| p.0 <= z).clamp(1, l.len() - 1) as u8;
        // which line it is around z
        let which = |z: f64| -> (Side, f64) {
            let (side, r) = tooth(z);
            let (h, l) = (line(&s.hi, z), line(&s.lo, z));
            if l >= r.min(h) { (Side::Low(piece(&s.lo, z)), l) } else if h < r { (Side::High(piece(&s.hi, z)), h) } else { (side, r) }
        };
        // where two lines cross inside of a stretch
        let mut more = Vec::new();
        for w in cuts.windows(2) {
            let (a, b) = (w[0], w[1]);
            if b - a < 1e-9 { continue }
            let (e, f) = (a + (b - a) * 1e-6, b - (b - a) * 1e-6);
            let at = |z: f64| [tooth(z).1, line(&s.hi, z), line(&s.lo, z)];
            let (p, q) = (at(e), at(f));
            for (i, j) in [(0, 1), (0, 2), (1, 2)] {
                let (x, y) = (p[i] - p[j], q[i] - q[j]);
                if x * y < 0.0 { more.push(e + (f - e) * x / (x - y)) }
            }
        }
        cuts.extend(more);
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|b, a| *b - *a < 1e-7);
        let end = cuts.len() - 1;
        cuts[end] = s.to;
        let mut places: Vec<Place> = Vec::new();
        let mut sides: Vec<Side> = Vec::new();
        for w in cuts.windows(2) {
            let side = which((w[0] + w[1]) / 2.0).0;
            if sides.last() == Some(&side) { continue }
            let before = sides.last().copied().unwrap_or(Side::Begin);
            places.push(Place { id: (before, side), order: (w[0] - up) / self.pitch, z: w[0], r: 0.0, corner: 0 });
            sides.push(side);
        }
        places.push(Place { id: (sides[sides.len() - 1], Side::End), order: (s.to - up) / self.pitch, z: s.to, r: 0.0, corner: 0 });
        // each side as a straight line: a place on it and how steep it is
        let straight = |side: Side| -> (f64, f64, f64) {
            let (a, b) = match side {
                Side::Tooth(k, j) => {
                    let (a, b) = (self.corner(j as usize), if j < 3 { self.corner(j as usize + 1) } else { (self.pitch - self.top / 2.0, self.crest) });
                    let z = up + k as f64 * self.pitch;
                    ((a.0 + z, a.1), (b.0 + z, b.1))
                }
                Side::High(k) => (s.hi[k as usize - 1], s.hi[k as usize]),
                Side::Low(k) => (s.lo[k as usize - 1], s.lo[k as usize]),
                Side::Begin | Side::End => ((0.0, f64::NAN), (1.0, f64::NAN)),
            };
            (a.0, a.1, (b.1 - a.1) / (b.0 - a.0))
        };
        let value = |side: Side, z: f64| { let (a, r, k) = straight(side); r + k * (z - a) };
        // a side that is hardly there would become a splinter: its neighbours meet instead, where they cross
        let mut i = 1;
        while i + 1 < sides.len() {
            let (l, h) = (places[i].z, places[i + 1].z);
            if h - l < SPLINTER && sides[i - 1] == sides[i + 1] {
                sides.drain(i..i + 2);
                places.drain(i..i + 2);
                continue;
            }
            let ((a, p, k), (b, q, m)) = (straight(sides[i - 1]), straight(sides[i + 1]));
            let z = (q - p + k * a - m * b) / (k - m);
            if h - l < SPLINTER && (z - l).abs() < 4.0 * SPLINTER && z > places[i - 1].z && z <= places[i + 2].z + 1e-9 {
                sides.remove(i);
                let old = places.remove(i);
                places[i] = Place { id: (sides[i - 1], sides[i]), order: old.order, z, r: 0.0, corner: 0 };
                continue;
            }
            i += 1;
        }
        for first in [true, false] {
            let (end, at) = if first { (0, 0) } else { (sides.len() - 1, places.len() - 2) };
            if sides.len() < 3 || places[at + 1].z - places[at].z >= SPLINTER { continue }
            sides.remove(end);
            if first { let z = places[0].z; places.remove(0); places[0].z = z; places[0].id.0 = Side::Begin } else { let z = places[at + 1].z; places.pop(); places[at].z = z; places[at].id.1 = Side::End }
        }
        for p in &mut places { p.r = if p.id.0 == Side::Begin { value(p.id.1, p.z) } else { value(p.id.0, p.z) } }
        (places, sides)
    }

    /// The solid between `from` and `to`, around the z axis, climbing to the left when seen from above: a right-hand thread.
    pub fn solid(&self, s: &Shape, step: u32, job: &Job) -> Result<Solid> {
        let round = |r: f64| ((PI / (1.0 - 0.008 / r.max(0.02)).clamp(-1.0, 1.0).acos()).ceil() as usize).clamp(36, 360).next_multiple_of(4);
        let n = round(s.around.unwrap_or(self.crest));
        let mut corners: Vec<Vec3> = Vec::new();
        let mut triangles: Vec<[u32; 3]> = Vec::new();
        let mut faces: Vec<u32> = Vec::new();
        let mut patches: Vec<Patch> = Vec::new();
        let mut known: HashMap<u32, u32> = HashMap::new();
        let mut patch = |role: u32, surface: &dyn Fn() -> Surface| *known.entry(role).or_insert_with(|| { patches.push(Patch::new(step, role, surface())); patches.len() as u32 - 1 });
        let (axis, zero) = (Vec3::Z, vec3(0.0, 0.0, 0.0));
        let flank = patch(ROLES[1], &|| Surface::Free);
        let limit = |l: &[(f64, f64)], k: u8| {
            let (a, b) = (l[k as usize - 1], l[k as usize]);
            let slope = (b.1 - a.1) / (b.0 - a.0);
            if slope.abs() < 1e-9 { return Surface::Cylinder { origin: zero, axis, radius: a.1 } }
            Surface::Cone { apex: vec3(0.0, 0.0, a.0 - a.1 / slope), axis: axis * slope.signum(), half_angle: slope.abs().atan() }
        };
        let mut columns: Vec<(Vec<Place>, Vec<Side>)> = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f64 / n as f64;
            let (sin, cos) = (TAU * t).sin_cos();
            let mut c = self.column(s, t);
            for p in &mut c.0 { p.corner = corners.len() as u32; corners.push(vec3(p.r * cos, p.r * sin, p.z)) }
            columns.push(c);
        }
        let mut add = |t: [u32; 3], face: u32| { triangles.push(if s.around.is_some() { [t[0], t[2], t[1]] } else { t }); faces.push(face) };
        for i in 0..n {
            let ((a, sa), (b, sb)) = (&columns[i], &columns[(i + 1) % n]);
            // all the way around the tooth is one turn higher
            let back = if i + 1 == n { 1 } else { 0 };
            let lower = |x: Side| if let Side::Tooth(k, j) = x { Side::Tooth(k - back, j) } else { x };
            let id = |p: &Place| (lower(p.id.0), lower(p.id.1));
            let mut face = |side: Side, t: [u32; 3]| {
                let (role, surface) = match side {
                    Side::Tooth(_, 0) => (ROLES[0], Surface::Cylinder { origin: zero, axis, radius: self.crest }),
                    Side::Tooth(_, 2) => (ROLES[2], Surface::Cylinder { origin: zero, axis, radius: self.root }),
                    Side::High(k) => (ROLES[4] + k as u32, limit(&s.hi, k)),
                    Side::Low(k) => (ROLES[5] + k as u32, limit(&s.lo, k)),
                    Side::Tooth(_, 3) => return patch(ROLES[3], &|| Surface::Free),
                    _ => return flank,
                };
                // where the sides change from one angle to the next a triangle can leave the surface: then it is part of the flank
                let on = t.iter().all(|c| {
                    let p = corners[*c as usize];
                    let r = p.x.hypot(p.y);
                    match &surface { Surface::Cylinder { radius, .. } => (r - radius).abs() < 1e-7, Surface::Cone { apex, half_angle, .. } => ((p.z - apex.z).abs() * half_angle.tan() - r).abs() < 1e-7, _ => true }
                });
                if on { patch(role, &|| surface.clone()) } else { flank }
            };
            let (mut k, mut l) = (0, 0);
            while k + 1 < a.len() || l + 1 < b.len() {
                let (x, y) = (a.get(k + 1), b.get(l + 1));
                let both = x.zip(y).is_some_and(|(x, y)| x.id == id(y));
                let (p, q) = (a[k].corner, b[l].corner);
                if both {
                    let (u, v) = (a[k + 1].corner, b[l + 1].corner);
                    let far = |c: u32, d: u32| (corners[c as usize] - corners[d as usize]).length();
                    if far(p, v) <= far(q, u) {
                        let t = [[p, q, v], [p, v, u]];
                        add(t[0], face(sb[l], t[0]));
                        add(t[1], face(sa[k], t[1]));
                    } else {
                        let t = [[p, q, u], [q, v, u]];
                        add(t[0], face(sa[k], t[0]));
                        add(t[1], face(sb[l], t[1]));
                    }
                    k += 1;
                    l += 1;
                    continue;
                }
                // one of them has a place the other one does not have
                let first = match (x, y) {
                    (Some(_), None) => true,
                    (None, _) => false,
                    (Some(x), Some(y)) => {
                        if !b[l + 1..].iter().any(|o| id(o) == x.id) { true } else if !a[k + 1..].iter().any(|o| o.id == id(y)) { false } else { x.order < y.order - back as f64 }
                    }
                };
                if first { let t = [p, q, a[k + 1].corner]; add(t, face(sa[k], t)); k += 1 } else { let t = [p, q, b[l + 1].corner]; add(t, face(sb[l], t)); l += 1 }
            }
        }
        // the two ends, and the outside of a cutter
        let ring = |top: bool| -> Vec<u32> { columns.iter().map(|c| if top { c.0[c.0.len() - 1].corner } else { c.0[0].corner }).collect() };
        let (low, high) = (ring(false), ring(true));
        let below = patch(ROLES[6], &|| Surface::Plane { origin: vec3(0.0, 0.0, s.from), normal: axis * -1.0 });
        let above = patch(ROLES[7], &|| Surface::Plane { origin: vec3(0.0, 0.0, s.to), normal: axis });
        match s.around {
            None => {
                let c = corners.len() as u32;
                corners.extend([vec3(0.0, 0.0, s.from), vec3(0.0, 0.0, s.to)]);
                for i in 0..n { let j = (i + 1) % n; add([c, low[j], low[i]], below); add([c + 1, high[i], high[j]], above) }
            }
            Some(r) => {
                let wall = patch(ROLES[8], &|| Surface::Cylinder { origin: zero, axis, radius: r });
                let c = corners.len() as u32;
                for z in [s.from, s.to] { for i in 0..n { let (sin, cos) = (TAU * i as f64 / n as f64).sin_cos(); corners.push(vec3(r * cos, r * sin, z)) } }
                let (o, t) = (|i: usize| c + (i % n) as u32, |i: usize| c + (n + i % n) as u32);
                for i in 0..n {
                    let j = (i + 1) % n;
                    // (turned around by `add`, like the helix)
                    add([o(i), o(j), low[i]], below); add([o(j), low[j], low[i]], below);
                    add([t(i), high[i], t(j)], above); add([t(j), high[i], high[j]], above);
                    add([o(i), t(j), o(j)], wall); add([o(i), t(i), t(j)], wall);
                }
            }
        }
        open::with_surfaces(&corners, &triangles, &faces, &patches, job)
    }

    /// The limits that change nothing.
    pub fn free(&self, from: f64, to: f64) -> Shape {
        Shape { from, to, hi: vec![(from, self.crest + 1.0), (to, self.crest + 1.0)], lo: vec![(from, 0.5 * self.root), (to, 0.5 * self.root)], around: None }
    }
}

/// A slope down to just under the thread, so that a nut finds its way: `at` is the end, `way` leads into the thread.
fn pointed(p: &Profile, at: f64, way: f64) -> [(f64, f64); 2] {
    let r = p.root - 0.1 * (p.crest - p.root);
    [(at, r), (at + way * (p.crest + 0.05 - r) / SLOPE, p.crest + 0.05)]
}
fn hexagon(flats: f64) -> Region {
    let r = flats / 3f64.sqrt();
    Region::new(vec![Path2::polygon(&(0..6).map(|k| { let a = PI / 3.0 * k as f64; vec2(r * a.cos(), r * a.sin()) }).collect::<Vec<_>>())])
}
/// The wrench for a screw nobody sells is chosen like those for the others.
pub fn flats(d: f64, pitch: f64) -> f64 {
    known(d, pitch).map_or((1.5 * d).max(d + 2.5 * pitch), |k| k.flats)
}
/// The usual height of a head and of a nut.
pub fn head_height(d: f64) -> f64 {
    0.64 * d
}
pub fn nut_height(d: f64) -> f64 {
    0.9 * d
}

/// A screw that stands on its head, `length` without it.
pub fn bolt(spec: &Spec, length: f64, step: u32, job: &Job) -> Result<Solid> {
    let p = spec.profile(false);
    let h = head_height(spec.d);
    let head = make::extrude(&hexagon(flats(spec.d, spec.pitch)), &Extrude::straight(h), Detail::NORMAL, step, job)?;
    let (from, to) = (h - 0.4 * h.min(1.0), h + length);
    // under the head the thread grows out of a cone, so nothing hangs in the air there
    let mut s = p.free(from, to);
    s.lo = vec![(from, p.crest), (h, p.crest), (h + (p.crest - 0.5 * p.root) / SLOPE, 0.5 * p.root), (to.max(h + 2.0 * p.crest), 0.5 * p.root)];
    let [end, begin] = pointed(&p, to, -1.0);
    s.hi = vec![(from.min(begin.0 - 1.0), begin.1), begin, end];
    let rod = p.solid(&s, step, job)?;
    clean(|turn| combine::join(&head, &rod.transformed(&Transform::turned(Vec3::ZERO, Vec3::Z, turn))?, job), job)
}

/// What a threaded hole leaves out: from `from` to `to`, with a slope at the ends that are open.
pub fn inside(p: &Profile, from: f64, to: f64, open: [bool; 2]) -> Shape {
    let mut s = p.free(from, to);
    let wide = p.crest + 0.15 * (p.crest - p.root);
    let deep = (wide - 0.5 * p.root) / SLOPE;
    let out = 1.0;
    s.lo.clear();
    if open[0] { s.from -= out; s.lo.extend([(s.from, wide), (from, wide), (from + deep, 0.5 * p.root)]) } else { s.lo.push((from, 0.5 * p.root)) }
    let last = s.lo[s.lo.len() - 1].0;
    if open[1] {
        s.to += out;
        // a thin nut: both slopes meet in its middle
        let end = to - deep;
        if end <= last {
            let m = (from + to) / 2.0;
            let r = wide - (m - from) * SLOPE;
            if open[0] { let k = s.lo.len() - 1; s.lo[k] = (m, r) }
            s.lo.extend([(to, wide), (s.to, wide)]);
        } else { s.lo.extend([(end, 0.5 * p.root), (to, wide), (s.to, wide)]) }
    } else { s.lo.push((to.max(last + 1.0), 0.5 * p.root)) }
    s.hi = vec![(s.from, p.crest + 2.0 * deep), (s.to, p.crest + 2.0 * deep)];
    s
}

pub fn nut(spec: &Spec, height: f64, step: u32, job: &Job) -> Result<Solid> {
    let p = spec.profile(true);
    let body = make::extrude(&hexagon(flats(spec.d, spec.pitch)), &Extrude::straight(height), Detail::NORMAL, step, job)?;
    let tool = p.solid(&inside(&p, 0.0, height, [true, true]), step, job)?;
    clean(|turn| combine::cut(&body, &tool.transformed(&Transform::turned(Vec3::ZERO, Vec3::Z, turn))?, job), job)
}

/// A lid that is screwed on, lying on its closed side. `deep`: how far the screw goes in. The outside has grooves for the fingers.
pub fn cap(spec: &Spec, deep: f64, wall: f64, step: u32, job: &Job) -> Result<Solid> {
    let p = spec.profile(true);
    let r = p.crest + wall + groove(spec.d);
    let n = ((TAU * r / (5.0 + 0.03 * spec.d)).round() as usize).max(8).next_multiple_of(4);
    let g = groove(spec.d);
    let at = |a: f64, r: f64| vec2(r * a.cos(), r * a.sin());
    let w = PI / n as f64 * 0.5;
    let mut path = Path2::new(at(-w, r));
    for k in 0..n {
        let a = TAU * k as f64 / n as f64;
        let next = TAU * (k + 1) as f64 / n as f64;
        // a groove, bent inward, and the rest of the circle up to the next one
        let half = r * w.sin();
        path = path.to(at(a + w, r), SegmentKind::Arc { bulge: -(g / half).min(0.9) }).to(at(next - w, r), SegmentKind::Arc { bulge: ((next - a - 2.0 * w) / 4.0).tan() });
    }
    let body = make::extrude(&Region::new(vec![path]), &Extrude::straight(wall + deep), Detail::NORMAL, step, job)?;
    let tool = p.solid(&inside(&p, wall, wall + deep, [false, true]), step, job)?;
    clean(|turn| combine::cut(&body, &tool.transformed(&Transform::turned(Vec3::ZERO, Vec3::Z, turn))?, job), job)
}
fn groove(d: f64) -> f64 {
    (0.02 * d).clamp(0.4, 1.0)
}

/// Where a thread begins on its way around does not matter. So when long thin triangles met in an unlucky way and left some without
/// any area, it is done once more a little further on.
fn clean(cut: impl Fn(f64) -> Result<combine::Outcome>, job: &Job) -> Result<Solid> {
    let first = cut(0.0)?.solid;
    if first.check(job)?.is_clean() { return Ok(first) }
    for turn in [7.3, 19.1, 41.7] { let s = cut(turn)?.solid; if s.check(job)?.is_clean() { return Ok(s) } }
    Ok(first)
}

/// A round pin or hole, seen along its axis.
#[derive(Clone, Copy, Debug)]
pub struct Round {
    /// z is the axis and looks up, or to the back or the right where it lies
    pub frame: Frame,
    pub radius: f64,
    pub hole: bool,
    /// from where to where on the axis
    pub from: f64,
    pub to: f64,
    /// a nut or a screw can come from this side
    pub open: [bool; 2],
    /// where the material really ends there: a pin can have a bevel already
    tip: [f64; 2],
    /// the material behind the surface, where it is thinnest
    pub wall: f64,
}
/// "M10", or "Ø60 × 3" for a size of our own.
pub fn title(d: f64, pitch: f64, inches: bool) -> String {
    let n = |v: f64| crate::text::number(if inches { v / 25.4 } else { v });
    known(d, pitch).map_or_else(|| format!("Ø{} × {}", n(d), n(pitch)), |k| k.name.into())
}

/// What came out of it, for the page.
#[derive(Clone, Debug)]
pub struct Made {
    pub hole: bool,
    pub length: f64,
    /// it stands or lies: standing threads print better
    pub stands: bool,
    /// what is left of the wall behind it
    pub wall: f64,
    /// how long pin or hole are
    pub room: f64,
    /// a place on the axis, its direction, and how far the thread reaches from it
    pub at: Vec3,
    pub axis: Vec3,
    pub radius: f64,
    /// for those who repeat it: the step that made the pin or hole, what was cut away, and from which to which radius it was brought
    pub on: u32,
    pub tool: Solid,
    pub resized: Option<(f64, f64)>,
}

pub fn round(s: &Solid, face: FaceId) -> Option<Round> {
    let f = s.faces().get(face as usize)?;
    let Surface::Cylinder { origin, axis, radius } = f.surface else { return None };
    let axis = axis.unit();
    let most = if axis.z.abs() > 0.5 { axis.z } else if axis.y.abs() > 0.5 { axis.y } else { axis.x };
    let z = if most < 0.0 { axis * -1.0 } else { axis };
    let frame = Frame::with_x(origin, z, if z.x.abs() < 0.9 { Vec3::X } else { Vec3::Y });
    let along = f.loops.iter().flatten().flat_map(|e| s.edges()[e.0 as usize].corners.iter()).map(|c| frame.to_local(s.positions()[*c as usize]).z);
    let (from, to) = along.fold((f64::MAX, f64::MIN), |b, v| (b.0.min(v), b.1.max(v)));
    // a rounding is no pin
    if !(to - from > 1e-3) || f.area < 0.6 * TAU * radius * (to - from) { return None }
    let around = |r: f64, z: f64| (0..8).map(move |k| { let a = TAU * (k as f64 + 0.3) / 8.0; vec3(r * a.cos(), r * a.sin(), z) }).map(|p| frame.to_world(p));
    let step = (0.02 * radius).clamp(0.01, 0.1);
    let (mut open, mut tip) = ([true; 2], [from, to]);
    for (k, (at, way)) in [(from, -1.0), (to, 1.0)].into_iter().enumerate() {
        let beyond = if f.hollow { radius - step } else { radius + step };
        open[k] = !around(beyond, at + way * step / 2.0).any(|p| s.contains(p));
        if open[k] && !f.hollow { while (tip[k] - at).abs() < 0.3 * radius && around(0.7 * radius, tip[k] + way * step).all(|p| s.contains(p)) { tip[k] += way * step } }
    }
    let wall = [0.15, 0.5, 0.85].into_iter().flat_map(|t| around(if f.hollow { radius + step } else { radius - step }, from + (to - from) * t).collect::<Vec<_>>()).filter_map(|p| {
        let q = frame.to_local(p);
        let out = frame.to_world(vec3(q.x, q.y, 0.0)) - frame.to_world(vec3(0.0, 0.0, 0.0));
        // (the triangles of a round face lie a little inside of it)
        s.wall_thickness(p, out.unit() * if f.hollow { -1.0 } else { 1.0 }).map(|w| w + step)
    }).fold(f64::MAX, f64::min);
    Some(Round { frame, radius, hole: f.hollow, from, to, open, tip, wall })
}

/// Shorter than this many turns it does not hold.
const TURNS: f64 = 2.0;

impl Round {
    pub fn length(&self) -> f64 {
        self.to - self.from
    }
    /// The size to begin with: the usual one for this diameter. Where the wall is too thin for it, or for very large ones, a finer
    /// thread of our own, and only a few turns of it: that is what jars and lids have.
    pub fn suits(&self, inches: bool) -> (f64, f64, f64) {
        let k = meant(2.0 * self.radius, self.hole, inches);
        let spec = Spec { d: k.d, pitch: k.pitch, gap: 0.3 };
        let depth = if self.hole { spec.profile(true).crest - self.radius } else { self.radius - spec.profile(false).root };
        if (k.d - 2.0 * self.radius).abs() < 0.2 * k.d && depth < 0.5 * self.wall { return (k.d, k.pitch, 0.0) }
        let pitch = ((self.wall * 1.1).min(self.radius / 8.0) * 2.0).floor() / 2.0;
        let pitch = pitch.clamp(1.5, 6.0);
        let own = Spec { d: 100.0, pitch, gap: 0.0 };
        let d = if self.hole { 2.0 * (self.radius + own.depth()) } else { 2.0 * self.radius };
        let turns = 3.5 * pitch;
        ((d * 100.0).round() / 100.0, pitch, if self.length() > 1.5 * turns { turns } else { 0.0 })
    }

    /// Cuts the thread. `length` 0: all of it; else from the upper end, or the lower one.
    #[allow(clippy::too_many_arguments)]
    pub fn cut(&self, s: &Solid, face: FaceId, spec: &Spec, length: f64, lower: bool, step: u32, job: &Job) -> std::result::Result<(Solid, Made), Text> {
        let p = spec.profile(self.hole);
        let all = length <= 0.0 || length >= self.length() - 1e-3;
        let least = TURNS * spec.pitch;
        let long = if all { self.length() } else { length };
        // the wall behind it, and the pin or hole in the right width
        let nominal = if self.hole { spec.d / 2.0 - spec.depth() } else { spec.d / 2.0 };
        let fits = if self.hole { self.radius <= p.root - 0.01 } else { self.radius >= p.crest + 0.01 };
        let radius = if fits { self.radius } else { nominal };
        let left = if self.hole { self.wall - (p.crest - self.radius) } else { self.wall - (self.radius - p.root) };
        if left < 0.2 { return Err(Text::new("The wall is too thin for this thread, it would be cut through. Take a finer one, or a thicker wall.")) }
        if long < least { return Err(Text::new("Too short for this thread: it needs %1% at least.").with_length(least)) }
        let on = s.faces()[face as usize].name.step;
        let resized;
        let s = if fits { s } else {
            resized = edit::resize_round(s, face, radius, Detail::NORMAL, job).map_err(|e| said(&e, if self.hole { "This hole is too wide for the thread, and there is no room to make it smaller. Take a larger size." } else { "This pin is too thin for the thread, and there is no room to make it thicker. Take a smaller size." }))?;
            &resized
        };
        // where it begins and ends, and whether that end is free
        let (from, to, open) = if all { (self.from, self.to, self.open) } else if lower { (self.from, self.from + length, [self.open[0], false]) } else { (self.to - length, self.to, [false, self.open[1]]) };
        let tip = [if open[0] { self.tip[0].min(from) } else { from }, if open[1] { self.tip[1].max(to) } else { to }];
        const OUT: f64 = 1.0;
        const HAIR: f64 = 0.02;
        let deep = p.crest - p.root;
        let mut shape = Shape { from: if open[0] { tip[0] - OUT } else { from + HAIR }, to: if open[1] { tip[1] + OUT } else { to - HAIR }, hi: Vec::new(), lo: Vec::new(), around: None };
        // one end after the other, as places from the end inward: the limit that opens the way, and the one where the thread runs out
        let base = p.root - 0.2 * deep;
        let (free, runs): (f64, f64) = if self.hole { (p.crest + 0.15 * deep, radius - 0.15f64.min(0.2 * radius)) } else { (p.root - 0.1 * deep, 0.0) };
        let outer = if self.hole { 0.0 } else { radius.max(p.crest) + 0.4 };
        let cap = p.crest + 0.05;
        let end = |k: usize| -> (Vec<(f64, f64)>, Vec<(f64, f64)>) {
            let (at, way) = if k == 0 { (shape.from, 1.0) } else { (shape.to, -1.0) };
            // (the slope begins a hair outside: its corner in the very plane of the end would leave splinters)
            let edge = if open[k] { at + way * (OUT - HAIR) } else { at };
            match (self.hole, open[k]) {
                (true, true) => (vec![(at, free + 1.0)], vec![(at, free), (edge, free), (edge + way * (free - base) / SLOPE, base)]),
                (true, false) => (vec![(at, runs), (at + way * (cap - runs) / SLOPE, cap)], vec![(at, base.min(0.5 * runs))]),
                (false, true) => (vec![(at, free), (edge, free), (edge + way * (cap - free) / SLOPE, cap)], vec![(at, 0.5 * base)]),
                (false, false) => (vec![(at, cap)], vec![(at, outer - 0.1), (at + way * (outer - 0.1 - base) / SLOPE, base)]),
            }
        };
        let (a, b) = (end(0), end(1));
        let whole = |a: Vec<(f64, f64)>, b: Vec<(f64, f64)>| -> Option<Vec<(f64, f64)>> { let l: Vec<_> = a.into_iter().chain(b.into_iter().rev()).collect(); l.windows(2).all(|w| w[1].0 - w[0].0 > 1e-6).then_some(l) };
        let short = || Text::new("Too short for this thread: there is no room for its ends.");
        shape.hi = whole(a.0, b.0).ok_or_else(short)?;
        shape.lo = whole(a.1, b.1).ok_or_else(short)?;
        if !self.hole { shape.around = Some(outer) }
        const NOT: &str = "This thread can't be cut here.";
        let tool = p.solid(&shape, step, job).map_err(|e| said(&e, NOT))?;
        let done = clean(|turn| combine::cut(s, &tool.transformed(&Transform::turned(Vec3::ZERO, Vec3::Z, turn).then(&Transform::from_frame(&self.frame)))?, job), job).map_err(|e| said(&e, NOT))?;
        if done.is_empty() { return Err(Text::new(NOT)) }
        Ok((done, Made { hole: self.hole, length: to - from, stands: self.frame.z.z.abs() > 0.9, wall: left, room: self.length(), at: self.frame.origin, axis: self.frame.z, radius: if self.hole { free } else { radius.max(p.crest) }, on, tool: tool.transformed(&Transform::from_frame(&self.frame)).map_err(|e| said(&e, NOT))?, resized: (!fits).then_some((self.radius, radius)) }))
    }
}
