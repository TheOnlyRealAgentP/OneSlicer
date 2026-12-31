//! Box, cylinder, cone, ball, ring, tube, wedge.

use super::Detail;
use crate::body::{Patch, Raw, Solid};
use crate::error::{Error, Result};
use crate::geom::{Vec2, Vec3, sin_cos_deg, vec2, vec3};
use crate::surface::Surface;

/// Collects corners and triangles.
#[derive(Default)]
pub(crate) struct Builder {
    pub raw: Raw,
}

impl Builder {
    pub fn patch(&mut self, step: u32, role: u32, surface: Surface) -> u32 {
        self.raw.patches.push(Patch::new(step, role, surface));
        self.raw.patches.len() as u32 - 1
    }
    pub fn corner(&mut self, p: Vec3) -> u32 {
        self.raw.pos.push(p);
        self.raw.pos.len() as u32 - 1
    }
    pub fn tri(&mut self, a: u32, b: u32, c: u32, patch: u32) {
        self.raw.tri.push([a, b, c]);
        self.raw.patch.push(patch);
    }
    /// Counter-clockwise seen from outside; cut along a c.
    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32, patch: u32) {
        self.tri(a, b, c, patch);
        self.tri(a, c, d, patch);
    }
    /// The same, cut along the shorter diagonal.
    pub fn quad_short(&mut self, a: u32, b: u32, c: u32, d: u32, patch: u32) {
        let at = |v: u32| self.raw.pos[v as usize];
        // Equal ones are cut the same way everywhere.
        if (at(b) - at(d)).length2() < (at(a) - at(c)).length2() * (1.0 - 1e-9) {
            self.quad(b, c, d, a, patch)
        } else {
            self.quad(a, b, c, d, patch)
        }
    }
    /// Removes corners and patches that no triangle uses.
    pub fn drop_unused(&mut self) {
        let mut used = vec![u32::MAX; self.raw.pos.len()];
        self.raw.tri.iter().flatten().for_each(|&v| used[v as usize] = 0);
        let mut n = 0;
        for (v, u) in used.iter_mut().enumerate() {
            if *u == 0 {
                self.raw.pos[n] = self.raw.pos[v];
                *u = n as u32;
                n += 1;
            }
        }
        self.raw.pos.truncate(n);
        self.raw.tri.iter_mut().flatten().for_each(|v| *v = used[*v as usize]);
        let mut seen = vec![u32::MAX; self.raw.patches.len()];
        self.raw.patch.iter().for_each(|&p| seen[p as usize] = 0);
        let mut all = std::mem::take(&mut self.raw.patches).into_iter();
        for s in seen.iter_mut() {
            let Some(p) = all.next() else { break };
            if *s == 0 {
                *s = self.raw.patches.len() as u32;
                self.raw.patches.push(p);
            }
        }
        self.raw.patch.iter_mut().for_each(|p| *p = seen[*p as usize]);
    }
    /// A flat round face: every second corner is cut off, again and again, which keeps the triangles stout.
    pub fn disk(&mut self, ring: &[u32], patch: u32) {
        let mut left = ring.to_vec();
        while left.len() > 3 {
            let mut next = Vec::with_capacity(left.len() / 2 + 1);
            let mut i = 0;
            while i < left.len() {
                next.push(left[i]);
                if i + 1 < left.len() {
                    self.tri(left[i], left[i + 1], left[(i + 2) % left.len()], patch);
                }
                i += 2;
            }
            if next.len() == 2 {
                return;
            }
            left = next;
        }
        if let [a, b, c] = left[..] {
            self.tri(a, b, c, patch);
        }
    }
    pub fn done(self) -> Result<Solid> {
        Solid::from_raw(self.raw)
    }
}

fn size_ok(what: &str, list: &[f64]) -> Result<()> {
    if list.iter().all(|x| *x > 1e-6 && *x <= crate::FARTHEST) {
        Ok(())
    } else {
        Err(Error::bad(format!("{what}: sizes {list:?}")))
    }
}

/// Points on a circle, the first on the x axis. Quarters are exact.
pub(super) fn circle(n: usize) -> Vec<Vec2> {
    (0..n)
        .map(|i| {
            let (s, c) = sin_cos_deg(i as f64 * 360.0 / n as f64);
            vec2(c, s)
        })
        .collect()
}

/// A box with one corner in the origin. Roles: 0 bottom, 1 top, 2 front (-y), 3 right (+x), 4 back (+y), 5 left (-x).
pub fn cuboid(size: Vec3, step: u32) -> Result<Solid> {
    size_ok("box", &[size.x, size.y, size.z])?;
    wedge(size, size.x, step)
}

/// A box whose top is only `top_x` long, so that the right side slopes. Roles as `cuboid`; the right side is the slope.
/// With `top_x` 0 there is no top.
pub fn wedge(size: Vec3, top_x: f64, step: u32) -> Result<Solid> {
    size_ok("wedge", &[size.x, size.y, size.z])?;
    if !(top_x == 0.0 || top_x > 1e-6) || top_x > crate::FARTHEST {
        return Err(Error::bad(format!("wedge: top {top_x}")));
    }
    let mut b = Builder::default();
    let plane = |origin: Vec3, normal: Vec3| Surface::Plane { origin, normal };
    let (x, y, z) = (size.x, size.y, size.z);
    let patches = [
        plane(Vec3::ZERO, -Vec3::Z),
        plane(vec3(0.0, 0.0, z), Vec3::Z),
        plane(Vec3::ZERO, -Vec3::Y),
        plane(vec3(x, 0.0, 0.0), if top_x == x { Vec3::X } else { vec3(z, 0.0, x - top_x).unit() }),
        plane(vec3(0.0, y, 0.0), Vec3::Y),
        plane(Vec3::ZERO, -Vec3::X),
    ];
    for (i, s) in patches.into_iter().enumerate() {
        if i != 1 || top_x > 0.0 {
            b.patch(step, i as u32, s);
        }
    }
    let k = (top_x > 0.0) as u32;
    let v: Vec<u32> = [(0.0, 0.0), (x, 0.0), (x, y), (0.0, y)].iter().map(|&(x, y)| b.corner(vec3(x, y, 0.0))).collect();
    if top_x > 0.0 {
        let t: Vec<u32> =
            [(0.0, 0.0), (top_x, 0.0), (top_x, y), (0.0, y)].iter().map(|&(x, y)| b.corner(vec3(x, y, z))).collect();
        b.quad(v[0], v[3], v[2], v[1], 0);
        b.quad(t[0], t[1], t[2], t[3], 1);
        b.quad(v[0], v[1], t[1], t[0], 2);
        b.quad(v[1], v[2], t[2], t[1], 3);
        b.quad(v[2], v[3], t[3], t[2], 4);
        b.quad(v[3], v[0], t[0], t[3], 5);
    } else {
        let (p, q) = (b.corner(vec3(0.0, 0.0, z)), b.corner(vec3(0.0, y, z)));
        b.quad(v[0], v[3], v[2], v[1], 0);
        b.tri(v[0], v[1], p, 1 + k);
        b.quad(v[1], v[2], q, p, 2 + k);
        b.tri(v[2], v[3], q, 3 + k);
        b.quad(v[3], v[0], p, q, 4 + k);
    }
    b.done()
}

/// Roles: 0 bottom, 1 top, 2 side.
pub fn cylinder(radius: f64, height: f64, detail: Detail, step: u32) -> Result<Solid> {
    cone(radius, radius, height, detail, step)
}

/// Roles: 0 bottom, 1 top, 2 side. One of the radii may be 0: a tip.
pub fn cone(bottom: f64, top: f64, height: f64, detail: Detail, step: u32) -> Result<Solid> {
    detail.check()?;
    size_ok("cone", &[bottom.max(top), height])?;
    if !(bottom == 0.0 || bottom > 1e-6) || !(top == 0.0 || top > 1e-6) {
        return Err(Error::bad(format!("cone: radii {bottom} {top}")));
    }
    let n = detail.around(bottom.max(top));
    let c = circle(n);
    let mut b = Builder::default();
    let side = if bottom == top {
        Surface::Cylinder { origin: Vec3::ZERO, axis: Vec3::Z, radius: bottom }
    } else {
        // The apex lies where the side meets the axis; the axis points into the cone.
        let slope = (bottom - top) / height;
        let apex = vec3(0.0, 0.0, bottom / slope);
        Surface::Cone { apex, axis: if slope > 0.0 { -Vec3::Z } else { Vec3::Z }, half_angle: libm::atan(slope.abs()) }
    };
    let rim = |b: &mut Builder, r: f64, z: f64| -> Vec<u32> {
        if r == 0.0 { vec![b.corner(vec3(0.0, 0.0, z))] } else { c.iter().map(|p| b.corner(vec3(p.x * r, p.y * r, z))).collect() }
    };
    let lo = rim(&mut b, bottom, 0.0);
    let hi = rim(&mut b, top, height);
    if lo.len() > 1 {
        let p = b.patch(step, 0, Surface::Plane { origin: Vec3::ZERO, normal: -Vec3::Z });
        let back: Vec<u32> = lo.iter().rev().copied().collect();
        b.disk(&back, p);
    }
    if hi.len() > 1 {
        let p = b.patch(step, 1, Surface::Plane { origin: vec3(0.0, 0.0, height), normal: Vec3::Z });
        b.disk(&hi, p);
    }
    let p = b.patch(step, 2, side);
    for i in 0..n {
        let j = (i + 1) % n;
        match (lo.len() > 1, hi.len() > 1) {
            (true, true) => b.quad(lo[i], lo[j], hi[j], hi[i], p),
            (true, false) => b.tri(lo[i], lo[j], hi[0], p),
            _ => b.tri(lo[0], hi[j], hi[i], p),
        }
    }
    b.done()
}

/// Roles: 0 bottom, 1 top, 2 outside, 3 inside.
pub fn tube(outer: f64, inner: f64, height: f64, detail: Detail, step: u32) -> Result<Solid> {
    detail.check()?;
    size_ok("tube", &[outer, inner, outer - inner, height])?;
    let c = circle(detail.around(outer));
    let n = c.len();
    let mut b = Builder::default();
    let mut rim = |r: f64, z: f64| -> Vec<u32> { c.iter().map(|p| b.corner(vec3(p.x * r, p.y * r, z))).collect() };
    let (ol, oh, il, ih) = (rim(outer, 0.0), rim(outer, height), rim(inner, 0.0), rim(inner, height));
    let bottom = b.patch(step, 0, Surface::Plane { origin: Vec3::ZERO, normal: -Vec3::Z });
    let top = b.patch(step, 1, Surface::Plane { origin: vec3(0.0, 0.0, height), normal: Vec3::Z });
    let outside = b.patch(step, 2, Surface::Cylinder { origin: Vec3::ZERO, axis: Vec3::Z, radius: outer });
    let inside = b.patch(step, 3, Surface::Cylinder { origin: Vec3::ZERO, axis: Vec3::Z, radius: inner });
    for i in 0..n {
        let j = (i + 1) % n;
        b.quad(ol[i], ol[j], oh[j], oh[i], outside);
        b.quad(il[j], il[i], ih[i], ih[j], inside);
        b.quad(oh[i], oh[j], ih[j], ih[i], top);
        b.quad(ol[j], ol[i], il[i], il[j], bottom);
    }
    b.done()
}

/// A ball around the origin. Role 0.
pub fn ball(radius: f64, detail: Detail, step: u32) -> Result<Solid> {
    detail.check()?;
    size_ok("ball", &[radius])?;
    // Eight triangles, each cut into n * n. Triangles in the middle of an eighth are the largest: about 1.2 of the arc.
    let n = (detail.around(radius) / 4 * 6).div_ceil(5).clamp(2, 1024);
    let mut b = Builder::default();
    let p = b.patch(step, 0, Surface::Sphere { center: Vec3::ZERO, radius });
    // Rows from the top (z) down to the belt, then to the bottom; row k has 4 k corners.
    let mut rows: Vec<Vec<u32>> = Vec::with_capacity(2 * n + 1);
    for k in 0..=2 * n {
        let m = k.min(2 * n - k);
        if m == 0 {
            rows.push(vec![b.corner(vec3(0.0, 0.0, if k == 0 { radius } else { -radius }))]);
            continue;
        }
        let (s, c) = sin_cos_deg(90.0 * k as f64 / n as f64);
        rows.push(circle(4 * m).iter().map(|q| b.corner(vec3(q.x * s * radius, q.y * s * radius, c * radius))).collect());
    }
    for k in 0..2 * n {
        let (upper, lower) = (&rows[k], &rows[k + 1]);
        let (mu, ml) = (upper.len() / 4, lower.len() / 4);
        for q in 0..4 {
            let u = |i: usize| upper[(q * mu + i) % upper.len()];
            let l = |i: usize| lower[(q * ml + i) % lower.len()];
            for i in 0..mu.max(ml) {
                if ml > mu {
                    b.tri(u(i.min(mu)), l(i), l(i + 1), p);
                    if i < mu {
                        b.tri(u(i), l(i + 1), u(i + 1), p);
                    }
                } else {
                    b.tri(u(i), l(i.min(ml)), u(i + 1), p);
                    if i < ml {
                        b.tri(u(i + 1), l(i), l(i + 1), p);
                    }
                }
            }
        }
    }
    b.done()
}

/// A ring (torus) around the z axis: `ring_radius` from the axis to the middle of the tube. Role 0.
pub fn ring(ring_radius: f64, tube_radius: f64, detail: Detail, step: u32) -> Result<Solid> {
    detail.check()?;
    size_ok("ring", &[ring_radius, tube_radius, ring_radius - tube_radius])?;
    let (a, t) = (circle(detail.around(ring_radius + tube_radius)), circle(detail.around(tube_radius)));
    let mut b = Builder::default();
    let p = b.patch(step, 0, Surface::Torus { center: Vec3::ZERO, axis: Vec3::Z, major: ring_radius, minor: tube_radius });
    for u in &a {
        for v in &t {
            let r = ring_radius + tube_radius * v.x;
            b.corner(vec3(u.x * r, u.y * r, tube_radius * v.y));
        }
    }
    let (n, m) = (a.len() as u32, t.len() as u32);
    for i in 0..n {
        for j in 0..m {
            let (k, l) = ((i + 1) % n, (j + 1) % m);
            b.quad(i * m + j, k * m + j, k * m + l, i * m + l, p);
        }
    }
    b.done()
}
