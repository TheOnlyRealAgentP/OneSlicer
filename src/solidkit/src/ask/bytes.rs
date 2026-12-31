//! A solid as bytes, for the project file. The reader trusts nothing.
//!
//! Little-endian: "SKS1", version, corners, triangles, patches (u32 each), own tolerance (f64), patches, corners (3 f64),
//! triangles (3 u32), patch of each triangle (u32), check sum over everything before it (u64).

use crate::body::{Origin, Patch, Raw, Solid};
use crate::curve::Curve2;
use crate::error::{Error, Result};
use crate::geom::{Frame, Transform, Vec2, Vec3, vec2, vec3};
use crate::job::{Job, Stage};
use crate::surface::{Extruded, Revolved, Surface};
use std::sync::Arc;

const VERSION: u32 = 1;

struct Out(Vec<u8>);

impl Out {
    fn u(&mut self, x: u32) {
        self.0.extend(x.to_le_bytes());
    }
    fn f(&mut self, list: &[f64]) {
        list.iter().for_each(|x| self.0.extend(x.to_le_bytes()));
    }
    fn v(&mut self, p: Vec3) {
        self.f(&[p.x, p.y, p.z]);
    }
    fn frame(&mut self, f: &Frame) {
        [f.origin, f.x, f.y, f.z].into_iter().for_each(|p| self.v(p));
    }
    fn curve(&mut self, c: &Curve2) {
        let p = |a: Vec2| [a.x, a.y];
        match *c {
            Curve2::Line { a, b } => {
                self.u(0);
                self.f(&[p(a), p(b)].concat());
            }
            Curve2::Arc { center, radius, start, sweep } => {
                self.u(1);
                self.f(&[center.x, center.y, radius, start, sweep]);
            }
            Curve2::Quad { a, c, b } => {
                self.u(2);
                self.f(&[p(a), p(c), p(b)].concat());
            }
            Curve2::Cubic { a, c1, c2, b } => {
                self.u(3);
                self.f(&[p(a), p(c1), p(c2), p(b)].concat());
            }
        }
    }
    fn surface(&mut self, s: &Surface) {
        match s {
            Surface::Plane { origin, normal } => {
                self.u(0);
                self.v(*origin);
                self.v(*normal);
            }
            Surface::Cylinder { origin, axis, radius } => {
                self.u(1);
                self.v(*origin);
                self.v(*axis);
                self.f(&[*radius]);
            }
            Surface::Cone { apex, axis, half_angle } => {
                self.u(2);
                self.v(*apex);
                self.v(*axis);
                self.f(&[*half_angle]);
            }
            Surface::Sphere { center, radius } => {
                self.u(3);
                self.v(*center);
                self.f(&[*radius]);
            }
            Surface::Torus { center, axis, major, minor } => {
                self.u(4);
                self.v(*center);
                self.v(*axis);
                self.f(&[*major, *minor]);
            }
            Surface::Extruded(e) => {
                self.u(5);
                self.frame(&e.frame);
                self.f(&[e.twist, e.taper]);
                self.curve(&e.curve);
            }
            Surface::Revolved(e) => {
                self.u(6);
                self.frame(&e.frame);
                self.curve(&e.curve);
            }
            Surface::Stretched(e) => {
                self.u(7);
                [e.by.x, e.by.y, e.by.z, e.by.shift].into_iter().for_each(|p| self.v(p));
                self.surface(&e.of);
            }
            Surface::Free => self.u(8),
        }
    }
}

fn sum(bytes: &[u8]) -> u64 {
    bytes.chunks(8).fold(bytes.len() as u64, |z, c| {
        let mut x = [0; 8];
        x[..c.len()].copy_from_slice(c);
        crate::rng::mix(z.rotate_left(23) ^ u64::from_le_bytes(x))
    })
}

struct In<'a>(&'a [u8]);

fn broken() -> Error {
    Error::bad("the saved solid is damaged")
}

impl<'a> In<'a> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (a, b) = self.0.split_first_chunk::<N>().ok_or_else(broken)?;
        self.0 = b;
        Ok(*a)
    }
    fn u(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take()?))
    }
    fn f(&mut self) -> Result<f64> {
        let x = f64::from_le_bytes(self.take()?);
        if x.is_finite() && x.abs() < 1e12 { Ok(x) } else { Err(broken()) }
    }
    fn v(&mut self) -> Result<Vec3> {
        Ok(vec3(self.f()?, self.f()?, self.f()?))
    }
    fn p(&mut self) -> Result<Vec2> {
        Ok(vec2(self.f()?, self.f()?))
    }
    fn frame(&mut self) -> Result<Frame> {
        let f = Frame { origin: self.v()?, x: self.v()?, y: self.v()?, z: self.v()? };
        let ok = [f.x, f.y, f.z].iter().all(|a| (a.length() - 1.0).abs() < 1e-6)
            && f.x.dot(f.y).abs() < 1e-6
            && f.x.cross(f.y).dot(f.z).abs() > 0.99;
        if ok { Ok(f) } else { Err(broken()) }
    }
    fn curve(&mut self) -> Result<Curve2> {
        Ok(match self.u()? {
            0 => Curve2::Line { a: self.p()?, b: self.p()? },
            1 => {
                let (center, radius, start, sweep) = (self.p()?, self.f()?, self.f()?, self.f()?);
                if !(radius > 0.0 && sweep != 0.0 && sweep.abs() < 7.0) {
                    return Err(broken());
                }
                Curve2::Arc { center, radius, start, sweep }
            }
            2 => Curve2::Quad { a: self.p()?, c: self.p()?, b: self.p()? },
            3 => Curve2::Cubic { a: self.p()?, c1: self.p()?, c2: self.p()?, b: self.p()? },
            _ => return Err(broken()),
        })
    }
    fn surface(&mut self, inner: bool) -> Result<Surface> {
        let s = match self.u()? {
            0 => Surface::Plane { origin: self.v()?, normal: self.v()? },
            1 => Surface::Cylinder { origin: self.v()?, axis: self.v()?, radius: self.f()? },
            2 => Surface::Cone { apex: self.v()?, axis: self.v()?, half_angle: self.f()? },
            3 => Surface::Sphere { center: self.v()?, radius: self.f()? },
            4 => Surface::Torus { center: self.v()?, axis: self.v()?, major: self.f()?, minor: self.f()? },
            5 => {
                let (frame, twist, taper) = (self.frame()?, self.f()?, self.f()?);
                Surface::Extruded(Arc::new(Extruded { frame, twist, taper, curve: self.curve()? }))
            }
            6 => Surface::Revolved(Arc::new(Revolved { frame: self.frame()?, curve: self.curve()? })),
            7 if !inner => {
                let by = Transform { x: self.v()?, y: self.v()?, z: self.v()?, shift: self.v()? };
                self.surface(true)?.stretched(by)
            }
            8 => Surface::Free,
            _ => return Err(broken()),
        };
        if s.is_finite() { Ok(s) } else { Err(broken()) }
    }
}

impl Solid {
    pub fn to_bytes(&self) -> Vec<u8> {
        let b = self.body();
        let mut o = Out(Vec::with_capacity(64 + 24 * b.pos.len() + 16 * b.tri.len() + 80 * b.patches.len()));
        o.0.extend(b"SKS1");
        [VERSION, b.pos.len() as u32, b.tri.len() as u32, b.patches.len() as u32].into_iter().for_each(|x| o.u(x));
        o.f(&[b.grain]);
        for p in &b.patches {
            [p.origin.step, p.origin.role, p.also.len() as u32].into_iter().for_each(|x| o.u(x));
            for a in &p.also {
                o.u(a.step);
                o.u(a.role);
            }
            o.surface(&p.surface);
        }
        b.pos.iter().for_each(|p| o.v(*p));
        b.tri.iter().flatten().chain(&b.patch).for_each(|x| o.u(*x));
        let s = sum(&o.0);
        o.0.extend(s.to_le_bytes());
        o.0
    }

    pub fn from_bytes(bytes: &[u8], job: &Job) -> Result<Solid> {
        job.stage(Stage::Reading, 0.0);
        job.check()?;
        let (body, end) = bytes.split_last_chunk::<8>().ok_or_else(broken)?;
        if sum(body) != u64::from_le_bytes(*end) {
            return Err(broken());
        }
        read(body, job)
    }

    /// Without the check sum, so that random changes reach the parts behind it.
    #[doc(hidden)]
    pub fn from_bytes_unsummed(bytes: &[u8], job: &Job) -> Result<Solid> {
        read(&bytes[..bytes.len().saturating_sub(8)], job)
    }
}

fn read(bytes: &[u8], job: &Job) -> Result<Solid> {
    let mut i = In(bytes);
    if &i.take::<4>()? != b"SKS1" {
        return Err(Error::bad("not a saved solid"));
    }
    let version = i.u()?;
    if version != VERSION {
        return Err(Error::bad(format!("saved by a newer version ({version})")));
    }
    let (corners, tris, patches) = (i.u()? as usize, i.u()? as usize, i.u()? as usize);
    let grain = i.f()?;
    // The lengths must fit what is really there, before any memory is asked for.
    let need = corners as u128 * 24 + tris as u128 * 16 + patches as u128 * 16;
    if need > i.0.len() as u128 || !(0.0..1.0).contains(&grain) {
        return Err(broken());
    }
    job.triangles(tris)?;
    job.room(bytes.len(), 2)?;
    let mut raw = Raw { grain, ..Raw::default() };
    for _ in 0..patches {
        let origin = Origin { step: i.u()?, role: i.u()? };
        let n = i.u()? as usize;
        if n > i.0.len() / 8 {
            return Err(broken());
        }
        let also = (0..n).map(|_| Ok(Origin { step: i.u()?, role: i.u()? })).collect::<Result<Vec<_>>>()?;
        raw.patches.push(Patch { origin, also, surface: i.surface(false)? });
    }
    if i.0.len() != corners * 24 + tris * 16 {
        return Err(broken());
    }
    for _ in 0..corners {
        raw.pos.push(i.v()?);
    }
    for _ in 0..tris {
        raw.tri.push([i.u()?, i.u()?, i.u()?]);
    }
    for _ in 0..tris {
        raw.patch.push(i.u()?);
    }
    job.check()?;
    Solid::from_raw(raw).map_err(|e| if e.kind == crate::ErrorKind::Internal { broken() } else { e })
}
