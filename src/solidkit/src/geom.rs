//! Points, boxes, frames and transforms. Plain numbers in millimeters, no exactness here (see `exact`).

use std::ops::{Add, AddAssign, Div, Index, Mul, Neg, Sub, SubAssign};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[inline]
pub const fn vec2(x: f64, y: f64) -> Vec2 {
    Vec2 { x, y }
}
#[inline]
pub const fn vec3(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

impl Vec2 {
    pub const ZERO: Vec2 = vec2(0.0, 0.0);
    #[inline]
    pub fn dot(self, o: Vec2) -> f64 {
        self.x * o.x + self.y * o.y
    }
    #[inline]
    pub fn cross(self, o: Vec2) -> f64 {
        self.x * o.y - self.y * o.x
    }
    #[inline]
    pub fn length2(self) -> f64 {
        self.dot(self)
    }
    #[inline]
    pub fn length(self) -> f64 {
        self.length2().sqrt()
    }
    /// Turned a quarter to the left.
    #[inline]
    pub fn left(self) -> Vec2 {
        vec2(-self.y, self.x)
    }
    #[inline]
    pub fn lerp(self, o: Vec2, t: f64) -> Vec2 {
        self + (o - self) * t
    }
    pub fn unit(self) -> Vec2 {
        let l = self.length();
        if l > 0.0 { self * (1.0 / l) } else { Vec2::ZERO }
    }
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl Vec3 {
    pub const ZERO: Vec3 = vec3(0.0, 0.0, 0.0);
    pub const X: Vec3 = vec3(1.0, 0.0, 0.0);
    pub const Y: Vec3 = vec3(0.0, 1.0, 0.0);
    pub const Z: Vec3 = vec3(0.0, 0.0, 1.0);
    #[inline]
    pub const fn splat(v: f64) -> Vec3 {
        vec3(v, v, v)
    }
    #[inline]
    pub fn dot(self, o: Vec3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    #[inline]
    pub fn cross(self, o: Vec3) -> Vec3 {
        vec3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    #[inline]
    pub fn length2(self) -> f64 {
        self.dot(self)
    }
    #[inline]
    pub fn length(self) -> f64 {
        self.length2().sqrt()
    }
    /// Length one, or zero if there is no direction.
    #[inline]
    pub fn unit(self) -> Vec3 {
        let l = self.length();
        if l > 1e-150 { self * (1.0 / l) } else { Vec3::ZERO }
    }
    #[inline]
    pub fn min(self, o: Vec3) -> Vec3 {
        vec3(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }
    #[inline]
    pub fn max(self, o: Vec3) -> Vec3 {
        vec3(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }
    #[inline]
    pub fn abs(self) -> Vec3 {
        vec3(self.x.abs(), self.y.abs(), self.z.abs())
    }
    #[inline]
    pub fn largest(self) -> f64 {
        self.x.max(self.y).max(self.z)
    }
    #[inline]
    pub fn lerp(self, o: Vec3, t: f64) -> Vec3 {
        self + (o - self) * t
    }
    #[inline]
    pub fn distance(self, o: Vec3) -> f64 {
        (self - o).length()
    }
    #[inline]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
    /// 0, 1 or 2: the axis along which the vector is longest.
    #[inline]
    pub fn main_axis(self) -> usize {
        let a = self.abs();
        if a.x >= a.y && a.x >= a.z {
            0
        } else if a.y >= a.z {
            1
        } else {
            2
        }
    }
    /// Some unit vector at a right angle, always the same one for the same input.
    pub fn any_normal(self) -> Vec3 {
        let a = self.abs();
        let e = if a.x <= a.y && a.x <= a.z {
            Vec3::X
        } else if a.y <= a.z {
            Vec3::Y
        } else {
            Vec3::Z
        };
        self.cross(e).cross(self).unit()
    }
}

impl Index<usize> for Vec3 {
    type Output = f64;
    #[inline]
    fn index(&self, i: usize) -> &f64 {
        match i {
            0 => &self.x,
            1 => &self.y,
            _ => &self.z,
        }
    }
}

macro_rules! ops {
    ($t:ident, $($f:ident),+) => {
        impl Add for $t { type Output = $t; #[inline] fn add(self, o: $t) -> $t { $t { $($f: self.$f + o.$f),+ } } }
        impl Sub for $t { type Output = $t; #[inline] fn sub(self, o: $t) -> $t { $t { $($f: self.$f - o.$f),+ } } }
        impl Neg for $t { type Output = $t; #[inline] fn neg(self) -> $t { $t { $($f: -self.$f),+ } } }
        impl Mul<f64> for $t { type Output = $t; #[inline] fn mul(self, s: f64) -> $t { $t { $($f: self.$f * s),+ } } }
        impl Div<f64> for $t { type Output = $t; #[inline] fn div(self, s: f64) -> $t { $t { $($f: self.$f / s),+ } } }
        impl AddAssign for $t { #[inline] fn add_assign(&mut self, o: $t) { $(self.$f += o.$f;)+ } }
        impl SubAssign for $t { #[inline] fn sub_assign(&mut self, o: $t) { $(self.$f -= o.$f;)+ } }
    };
}
ops!(Vec2, x, y);
ops!(Vec3, x, y, z);

/// An axis-parallel box. Empty when `min > max`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box3 {
    pub min: Vec3,
    pub max: Vec3,
}

impl Box3 {
    pub const EMPTY: Box3 = Box3 { min: Vec3::splat(f64::INFINITY), max: Vec3::splat(f64::NEG_INFINITY) };
    #[inline]
    pub fn of(points: impl IntoIterator<Item = Vec3>) -> Box3 {
        points.into_iter().fold(Box3::EMPTY, |b, p| b.with(p))
    }
    #[inline]
    pub fn with(self, p: Vec3) -> Box3 {
        Box3 { min: self.min.min(p), max: self.max.max(p) }
    }
    #[inline]
    pub fn union(self, o: Box3) -> Box3 {
        Box3 { min: self.min.min(o.min), max: self.max.max(o.max) }
    }
    #[inline]
    pub fn is_empty(&self) -> bool {
        !(self.min.x <= self.max.x && self.min.y <= self.max.y && self.min.z <= self.max.z)
    }
    #[inline]
    /// What two boxes have in common; if that is nothing, the smallest corner lies beyond the largest one.
    pub fn shared(self, o: &Box3) -> Box3 {
        let (a, b) = (self.min, self.max);
        Box3 {
            min: Vec3 { x: a.x.max(o.min.x), y: a.y.max(o.min.y), z: a.z.max(o.min.z) },
            max: Vec3 { x: b.x.min(o.max.x), y: b.y.min(o.max.y), z: b.z.min(o.max.z) },
        }
    }
    pub fn grown(self, by: f64) -> Box3 {
        Box3 { min: self.min - Vec3::splat(by), max: self.max + Vec3::splat(by) }
    }
    #[inline]
    pub fn touches(&self, o: &Box3) -> bool {
        self.min.x <= o.max.x
            && o.min.x <= self.max.x
            && self.min.y <= o.max.y
            && o.min.y <= self.max.y
            && self.min.z <= o.max.z
            && o.min.z <= self.max.z
    }
    #[inline]
    pub fn contains(&self, p: Vec3) -> bool {
        self.min.x <= p.x && p.x <= self.max.x && self.min.y <= p.y && p.y <= self.max.y && self.min.z <= p.z && p.z <= self.max.z
    }
    pub fn size(&self) -> Vec3 {
        if self.is_empty() { Vec3::ZERO } else { self.max - self.min }
    }
    pub fn center(&self) -> Vec3 {
        if self.is_empty() { Vec3::ZERO } else { (self.min + self.max) * 0.5 }
    }
    /// The largest absolute coordinate: what rounding errors grow with.
    pub fn reach(&self) -> f64 {
        if self.is_empty() { 0.0 } else { self.min.abs().max(self.max.abs()).largest() }
    }
}

/// A right-handed set of axes of length one at a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub origin: Vec3,
    pub x: Vec3,
    pub y: Vec3,
    pub z: Vec3,
}

impl Frame {
    pub const WORLD: Frame = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Y, z: Vec3::Z };
    /// A frame with its z axis along `z`; x is chosen, always the same way.
    pub fn along(origin: Vec3, z: Vec3) -> Frame {
        let z = z.unit();
        let x = z.any_normal();
        Frame { origin, x, y: z.cross(x), z }
    }
    /// A frame with z along `z` and x as close as possible to `x`.
    pub fn with_x(origin: Vec3, z: Vec3, x: Vec3) -> Frame {
        let z = z.unit();
        let y = z.cross(x);
        if y.length() < 1e-9 * x.length().max(1e-300) {
            return Frame::along(origin, z);
        }
        let y = y.unit();
        Frame { origin, x: y.cross(z), y, z }
    }
    #[inline]
    pub fn to_world(&self, p: Vec3) -> Vec3 {
        self.origin + self.x * p.x + self.y * p.y + self.z * p.z
    }
    #[inline]
    pub fn to_local(&self, p: Vec3) -> Vec3 {
        let d = p - self.origin;
        vec3(d.dot(self.x), d.dot(self.y), d.dot(self.z))
    }
}

/// A place, turn and scale: `p -> m * p + move`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    /// Columns of the matrix, then the shift.
    pub x: Vec3,
    pub y: Vec3,
    pub z: Vec3,
    pub shift: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Transform::IDENTITY
    }
}

impl Transform {
    pub const IDENTITY: Transform = Transform { x: Vec3::X, y: Vec3::Y, z: Vec3::Z, shift: Vec3::ZERO };

    pub fn moved(by: Vec3) -> Transform {
        Transform { shift: by, ..Transform::IDENTITY }
    }
    pub fn scaled(by: Vec3) -> Transform {
        Transform { x: Vec3::X * by.x, y: Vec3::Y * by.y, z: Vec3::Z * by.z, shift: Vec3::ZERO }
    }
    /// Turned by `degrees` around an axis through `center`. Quarter turns are exact.
    pub fn turned(center: Vec3, axis: Vec3, degrees: f64) -> Transform {
        let a = axis.unit();
        let (s, c) = sin_cos_deg(degrees);
        let t = 1.0 - c;
        let col = |e: Vec3| e * c + a.cross(e) * s + a * (a.dot(e) * t);
        let m = Transform { x: col(Vec3::X), y: col(Vec3::Y), z: col(Vec3::Z), shift: Vec3::ZERO };
        Transform { shift: center - m.vector(center), ..m }
    }
    /// Mirrored at the plane through `point` with this normal.
    pub fn mirrored(point: Vec3, normal: Vec3) -> Transform {
        let n = normal.unit();
        let col = |e: Vec3| e - n * (2.0 * n.dot(e));
        let m = Transform { x: col(Vec3::X), y: col(Vec3::Y), z: col(Vec3::Z), shift: Vec3::ZERO };
        Transform { shift: point - m.vector(point), ..m }
    }
    /// From the coordinates of a frame to the world.
    pub fn from_frame(f: &Frame) -> Transform {
        Transform { x: f.x, y: f.y, z: f.z, shift: f.origin }
    }
    #[inline]
    pub fn point(&self, p: Vec3) -> Vec3 {
        self.x * p.x + self.y * p.y + self.z * p.z + self.shift
    }
    #[inline]
    pub fn vector(&self, v: Vec3) -> Vec3 {
        self.x * v.x + self.y * v.y + self.z * v.z
    }
    pub fn det(&self) -> f64 {
        self.x.cross(self.y).dot(self.z)
    }
    /// First `self`, then `next`.
    pub fn then(&self, next: &Transform) -> Transform {
        Transform { x: next.vector(self.x), y: next.vector(self.y), z: next.vector(self.z), shift: next.point(self.shift) }
    }
    pub fn inverse(&self) -> Option<Transform> {
        let d = self.det();
        let big = self.x.length() * self.y.length() * self.z.length();
        if !d.is_finite() || d.abs() <= 1e-14 * big || big == 0.0 {
            return None;
        }
        let r0 = self.y.cross(self.z) * (1.0 / d);
        let r1 = self.z.cross(self.x) * (1.0 / d);
        let r2 = self.x.cross(self.y) * (1.0 / d);
        let m = Transform { x: vec3(r0.x, r1.x, r2.x), y: vec3(r0.y, r1.y, r2.y), z: vec3(r0.z, r1.z, r2.z), shift: Vec3::ZERO };
        Some(Transform { shift: -m.vector(self.shift), ..m })
    }
    /// How normals change: the outward normal of a transformed surface (not of length one).
    pub fn normal(&self, n: Vec3) -> Vec3 {
        let c = self.y.cross(self.z) * n.x + self.z.cross(self.x) * n.y + self.x.cross(self.y) * n.z;
        if self.det() < 0.0 { -c } else { c }
    }
    /// The scale if it is the same in every direction (turning and mirroring allowed), else `None`.
    pub fn even_scale(&self) -> Option<f64> {
        let (a, b, c) = (self.x.length(), self.y.length(), self.z.length());
        let s = (a + b + c) / 3.0;
        let e = 1e-12 * s;
        let square = self.x.dot(self.y).abs() <= e * s && self.y.dot(self.z).abs() <= e * s && self.z.dot(self.x).abs() <= e * s;
        (s > 0.0 && square && (a - s).abs() <= e && (b - s).abs() <= e && (c - s).abs() <= e).then_some(s)
    }
    pub fn is_finite(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite() && self.shift.is_finite()
    }
}

/// Sine and cosine of an angle in degrees; exact at multiples of 90, and symmetric in every eighth of a turn.
pub fn sin_cos_deg(degrees: f64) -> (f64, f64) {
    if !degrees.is_finite() {
        return (0.0, 1.0);
    }
    let turns = libm::floor(degrees / 90.0 + 0.5);
    let r = (degrees - turns * 90.0) * (std::f64::consts::PI / 180.0);
    let (s, c) = (libm::sin(r), libm::cos(r));
    match turns.rem_euclid(4.0) as i64 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// Distance of `p` from the segment `a b`, and where on it (0 to 1).
pub fn point_segment(p: Vec3, a: Vec3, b: Vec3) -> (f64, f64) {
    let ab = b - a;
    let l = ab.length2();
    let t = if l > 0.0 { ((p - a).dot(ab) / l).clamp(0.0, 1.0) } else { 0.0 };
    ((a + ab * t - p).length(), t)
}

/// The point of the triangle closest to `p` (Ericson, Real-Time Collision Detection, 5.1.5).
pub fn closest_on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 && d1 - d3 > 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 && d2 - d6 > 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 && (d4 - d3) + (d5 - d6) > 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let s = va + vb + vc;
    if !(s.abs() > 0.0) {
        // No area: the closest point of the three sides.
        let mut best = a;
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let q = u + (v - u) * point_segment(p, u, v).1;
            if (q - p).length2() < (best - p).length2() {
                best = q;
            }
        }
        return best;
    }
    a + ab * (vb / s) + ac * (vc / s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quarter_turns_are_exact() {
        for k in -9..=9 {
            let (s, c) = sin_cos_deg(k as f64 * 90.0);
            assert!(s == s.round() && c == c.round(), "{k}: {s} {c}");
        }
        let (s, c) = sin_cos_deg(45.0);
        assert!((s - c).abs() < 1e-15);
        assert!((sin_cos_deg(30.0).0 - 0.5).abs() < 1e-15);
    }

    #[test]
    fn transforms_undo() {
        let t = Transform::turned(vec3(1.0, 2.0, 3.0), vec3(1.0, -1.0, 0.3), 37.0)
            .then(&Transform::scaled(vec3(2.0, 0.5, 3.0)))
            .then(&Transform::moved(vec3(9.0, 8.0, 7.0)));
        let p = vec3(0.3, -4.0, 11.0);
        assert!(t.inverse().unwrap().point(t.point(p)).distance(p) < 1e-12);
        assert!(Transform::scaled(vec3(1.0, 0.0, 1.0)).inverse().is_none());
        assert!(Transform::turned(Vec3::ZERO, Vec3::Z, 33.0).even_scale().is_some());
        assert!(t.even_scale().is_none());
        assert!(Transform::mirrored(Vec3::ZERO, Vec3::X).det() < 0.0);
        assert_eq!(Transform::mirrored(Vec3::ZERO, Vec3::X).normal(Vec3::X), -Vec3::X);
    }

    #[test]
    fn closest_point_agrees_with_sampling() {
        let (a, b, c) = (vec3(0.0, 0.0, 0.0), vec3(3.0, 0.0, 1.0), vec3(0.5, 2.0, -1.0));
        for i in 0..200 {
            let f = |k: usize| ((i * k + 7) % 23) as f64 / 4.0 - 2.5;
            let p = vec3(f(5), f(11), f(17));
            let q = closest_on_triangle(p, a, b, c);
            let mut best = f64::INFINITY;
            for u in 0..=60 {
                for v in 0..=(60 - u) {
                    let s = a + (b - a) * (u as f64 / 60.0) + (c - a) * (v as f64 / 60.0);
                    best = best.min(s.distance(p));
                }
            }
            assert!(q.distance(p) <= best + 1e-12 && q.distance(p) >= best - 0.06);
        }
    }
}
