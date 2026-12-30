//! Vectors, the camera, and the small distance functions the parts are built from (millimeters, z up).
use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const fn v(x: f32, y: f32, z: f32) -> V {
    V { x, y, z }
}

impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        v(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        v(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for V {
    type Output = V;
    fn mul(self, k: f32) -> V {
        v(self.x * k, self.y * k, self.z * k)
    }
}
impl Neg for V {
    type Output = V;
    fn neg(self) -> V {
        self * -1.
    }
}
impl V {
    pub fn dot(self, o: V) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V) -> V {
        v(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn unit(self) -> V {
        self * (1. / self.len().max(1e-12))
    }
    /// each channel times the other's
    pub fn mix(self, o: V, k: f32) -> V {
        self * (1. - k) + o * k
    }
    pub fn times(self, o: V) -> V {
        v(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}

/// The camera, in the engine's terms: it looks at `target` from `dist` millimeters away. `free` is the part of the picture no
/// panel covers; what it looks at sits in the middle of that part.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: V,
    pub right: V,
    pub up: V,
    pub front: V,
    /// pixels a unit at distance one takes
    pub focal: f32,
    pub cx: f32,
    pub cy: f32,
}

impl Camera {
    pub fn new(target: V, dist: f32, azimuth: f32, elevation: f32, fov: f32, free: [f32; 4]) -> Camera {
        let (a, e) = (azimuth.to_radians(), elevation.to_radians());
        let eye = target + v(a.sin() * e.cos(), -a.cos() * e.cos(), e.sin()) * dist;
        let front = (target - eye).unit();
        let up0 = if front.z.abs() > 0.999 { v(-a.sin(), a.cos(), 0.) } else { v(0., 0., 1.) };
        let right = front.cross(up0).unit();
        let up = right.cross(front);
        let [l, t, r, b] = free;
        let (w, h) = (r - l, b - t);
        Camera { eye, right, up, front, focal: 0.5 * w.min(h) / (fov.to_radians() / 2.).tan(), cx: (l + r) / 2., cy: (t + b) / 2. }
    }
    pub fn ray(&self, px: f32, py: f32) -> V {
        (self.front + self.right * ((px - self.cx) / self.focal) - self.up * ((py - self.cy) / self.focal)).unit()
    }
    pub fn project(&self, p: V) -> (f32, f32, f32) {
        let d = p - self.eye;
        let z = d.dot(self.front);
        (self.cx + self.focal * d.dot(self.right) / z, self.cy - self.focal * d.dot(self.up) / z, z)
    }
}

// ---- distances -------------------------------------------------------------------------------------------------------

pub fn len2(a: f32, b: f32) -> f32 {
    (a * a + b * b).sqrt()
}

/// rectangle with round corners, half sizes
pub fn rect(x: f32, y: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let (qx, qy) = (x.abs() - hx + r, y.abs() - hy + r);
    len2(qx.max(0.), qy.max(0.)) + qx.max(qy).min(0.) - r
}

/// a flat outline given thickness, with a chamfer of `c` around both faces
pub fn slab(outline: f32, across: f32, half: f32, c: f32) -> f32 {
    let b = across.abs() - half;
    let sharp = outline.max(b).min(0.) + len2(outline.max(0.), b.max(0.));
    sharp.max((outline + b + c) * std::f32::consts::FRAC_1_SQRT_2)
}

/// union with a round fillet of radius r
pub fn fillet(a: f32, b: f32, r: f32) -> f32 {
    r.max(a.min(b)) - len2((r - a).max(0.), (r - b).max(0.))
}

/// a without b
pub fn cut(a: f32, b: f32) -> f32 {
    a.max(-b)
}

/// a without b, with a chamfer of `c` around the opening
pub fn cut_chamfer(a: f32, b: f32, c: f32) -> f32 {
    a.max(-b).max((a - b + c) * std::f32::consts::FRAC_1_SQRT_2)
}

pub fn polygon(px: f32, py: f32, pts: &[(f32, f32)]) -> f32 {
    let mut d = f32::MAX;
    let mut s = 1.;
    let n = pts.len();
    let mut j = n - 1;
    for i in 0..n {
        let (ex, ey) = (pts[j].0 - pts[i].0, pts[j].1 - pts[i].1);
        let (wx, wy) = (px - pts[i].0, py - pts[i].1);
        let t = ((wx * ex + wy * ey) / (ex * ex + ey * ey)).clamp(0., 1.);
        let (bx, by) = (wx - ex * t, wy - ey * t);
        d = d.min(bx * bx + by * by);
        let c = (py >= pts[i].1, py < pts[j].1, ex * wy > ey * wx);
        if c == (true, true, true) || c == (false, false, false) {
            s = -s;
        }
        j = i;
    }
    s * d.sqrt()
}

/// a round stick between two points, thinner toward b
pub fn stick(p: V, a: V, b: V, ra: f32, rb: f32) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.dot(ab)).clamp(0., 1.);
    (p - a - ab * t).len() - (ra + (rb - ra) * t)
}
