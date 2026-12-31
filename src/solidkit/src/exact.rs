//! Signs of determinants, always right. First a quick estimate with a proven error bound; only if that is not clear,
//! exact arithmetic with sums of doubles ("expansions").
//!
//! After J. R. Shewchuk, "Adaptive Precision Floating-Point Arithmetic and Fast Robust Geometric Predicates",
//! Discrete & Computational Geometry 18, 1997. Written anew for this crate, without his staged refinement: the exact
//! case is rare here, so it goes straight to the full sum.
//!
//! Right as long as no product underflows. `Solid` keeps coordinates at 0 or between 1e-40 and 1e6 in size, which is
//! far inside that range.

use crate::geom::{Vec2, Vec3};

const EPS: f64 = 1.1102230246251565e-16; // 2^-53
const BOUND_2D: f64 = (3.0 + 16.0 * EPS) * EPS;
const BOUND_3D: f64 = (7.0 + 56.0 * EPS) * EPS;
const BOUND_CIRCLE: f64 = (10.0 + 96.0 * EPS) * EPS;

#[inline]
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let x = a + b;
    let bv = x - a;
    let av = x - bv;
    (x, (a - av) + (b - bv))
}
#[inline]
fn fast_two_sum(a: f64, b: f64) -> (f64, f64) {
    let x = a + b;
    (x, b - (x - a))
}
#[inline]
fn two_diff(a: f64, b: f64) -> (f64, f64) {
    two_sum(a, -b)
}
#[inline]
fn split(a: f64) -> (f64, f64) {
    let c = 134217729.0 * a; // 2^27 + 1
    let hi = c - (c - a);
    (hi, a - hi)
}
#[inline]
fn two_product(a: f64, b: f64) -> (f64, f64) {
    let x = a * b;
    let (ah, al) = split(a);
    let (bh, bl) = split(b);
    (x, al * bl - (((x - ah * bh) - al * bh) - ah * bl))
}

/// An exact sum of doubles that do not overlap, smallest first, without zeros.
#[derive(Clone, Copy)]
struct Sum<const N: usize> {
    len: usize,
    v: [f64; N],
}

impl<const N: usize> Sum<N> {
    #[inline]
    fn new() -> Self {
        Sum { len: 0, v: [0.0; N] }
    }
    #[inline]
    fn push(&mut self, x: f64) {
        if x != 0.0 {
            self.v[self.len] = x;
            self.len += 1;
        }
    }
    #[inline]
    fn parts(&self) -> &[f64] {
        &self.v[..self.len]
    }
    #[inline]
    fn sign(&self) -> f64 {
        if self.len == 0 { 0.0 } else { self.v[self.len - 1] }
    }
}

fn pair(x: (f64, f64)) -> Sum<2> {
    let mut s = Sum::new();
    s.push(x.1);
    s.push(x.0);
    s
}

/// e + f
fn add<const N: usize>(e: &[f64], f: &[f64]) -> Sum<N> {
    let mut h = Sum::new();
    if e.is_empty() || f.is_empty() {
        for &x in e.iter().chain(f) {
            h.push(x);
        }
        return h;
    }
    let (mut i, mut j) = (0, 0);
    let mut take = || {
        if j >= f.len() || (i < e.len() && e[i].abs() < f[j].abs()) {
            i += 1;
            e[i - 1]
        } else {
            j += 1;
            f[j - 1]
        }
    };
    let n = e.len() + f.len();
    let a = take();
    let b = take();
    // `a` is the smaller one.
    let (mut q, r) = fast_two_sum(b, a);
    h.push(r);
    for _ in 2..n {
        let (s, r) = two_sum(q, take());
        h.push(r);
        q = s;
    }
    h.push(q);
    h
}

/// e * b
fn scale<const N: usize>(e: &[f64], b: f64) -> Sum<N> {
    let mut h = Sum::new();
    if e.is_empty() || b == 0.0 {
        return h;
    }
    let (mut q, r) = two_product(e[0], b);
    h.push(r);
    for &x in &e[1..] {
        let (p1, p0) = two_product(x, b);
        let (s, r) = two_sum(q, p0);
        h.push(r);
        let (s2, r) = fast_two_sum(p1, s);
        h.push(r);
        q = s2;
    }
    h.push(q);
    h
}

/// e * f, with f of at most two parts. N >= 4 * e.len()
fn mul<const N: usize>(e: &[f64], f: &Sum<2>) -> Sum<N> {
    match f.len {
        0 => Sum::new(),
        1 => scale(e, f.v[0]),
        _ => {
            let a: Sum<N> = scale(e, f.v[0]);
            let b: Sum<N> = scale(e, f.v[1]);
            add(a.parts(), b.parts())
        }
    }
}

fn negated<const N: usize>(mut s: Sum<N>) -> Sum<N> {
    for x in &mut s.v[..s.len] {
        *x = -*x;
    }
    s
}

/// a * b - c * d, each of two parts
fn minor(a: &Sum<2>, b: &Sum<2>, c: &Sum<2>, d: &Sum<2>) -> Sum<16> {
    let l: Sum<8> = mul(a.parts(), b);
    let r: Sum<8> = negated(mul(c.parts(), d));
    add(l.parts(), r.parts())
}

/// Sign of `(b - a) x (d - c)` in the plane: positive if d - c turns left of b - a. The size is only a hint.
#[inline]
pub fn cross2(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> f64 {
    let l = (b.x - a.x) * (d.y - c.y);
    let r = (b.y - a.y) * (d.x - c.x);
    let det = l - r;
    if det.abs() > BOUND_2D * (l.abs() + r.abs()) { det } else { cross2_exact(a, b, c, d) }
}

#[cold]
fn cross2_exact(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> f64 {
    minor(&pair(two_diff(b.x, a.x)), &pair(two_diff(d.y, c.y)), &pair(two_diff(b.y, a.y)), &pair(two_diff(d.x, c.x))).sign()
}

/// Positive if a, b, c turn left (counter-clockwise), zero if they lie on a line, negative if right.
#[inline]
pub fn orient2d(a: Vec2, b: Vec2, c: Vec2) -> f64 {
    cross2(a, b, a, c)
}

/// Positive if `d` lies above the plane through a, b, c (on the side from which they look counter-clockwise).
#[inline]
pub fn orient3d(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> f64 {
    let (adx, ady, adz) = (a.x - d.x, a.y - d.y, a.z - d.z);
    let (bdx, bdy, bdz) = (b.x - d.x, b.y - d.y, b.z - d.z);
    let (cdx, cdy, cdz) = (c.x - d.x, c.y - d.y, c.z - d.z);
    let (bc, cb) = (bdx * cdy, cdx * bdy);
    let (ca, ac) = (cdx * ady, adx * cdy);
    let (ab, ba) = (adx * bdy, bdx * ady);
    let det = adz * (bc - cb) + bdz * (ca - ac) + cdz * (ab - ba);
    let size = (bc.abs() + cb.abs()) * adz.abs() + (ca.abs() + ac.abs()) * bdz.abs() + (ab.abs() + ba.abs()) * cdz.abs();
    if det.abs() > BOUND_3D * size { -det } else { orient3d_exact(a, b, c, d) }
}

#[cold]
#[inline(never)]
fn orient3d_exact(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> f64 {
    let e = |p: f64, q: f64| pair(two_diff(p, q));
    let (adx, ady, adz) = (e(a.x, d.x), e(a.y, d.y), e(a.z, d.z));
    let (bdx, bdy, bdz) = (e(b.x, d.x), e(b.y, d.y), e(b.z, d.z));
    let (cdx, cdy, cdz) = (e(c.x, d.x), e(c.y, d.y), e(c.z, d.z));
    let u: Sum<64> = mul(minor(&bdx, &cdy, &cdx, &bdy).parts(), &adz);
    let v: Sum<64> = mul(minor(&cdx, &ady, &adx, &cdy).parts(), &bdz);
    let w: Sum<64> = mul(minor(&adx, &bdy, &bdx, &ady).parts(), &cdz);
    let uv: Sum<128> = add(u.parts(), v.parts());
    let all: Sum<192> = add(uv.parts(), w.parts());
    -all.sign()
}

/// True only if `d` lies surely inside the circle through a, b, c (counter-clockwise). When the estimate is not clear
/// the answer is no: good enough to choose the nicer of two diagonals, and flips based on it always come to an end.
#[inline]
pub fn surely_in_circle(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let (adx, ady) = (a.x - d.x, a.y - d.y);
    let (bdx, bdy) = (b.x - d.x, b.y - d.y);
    let (cdx, cdy) = (c.x - d.x, c.y - d.y);
    let (bc, cb) = (bdx * cdy, cdx * bdy);
    let (ca, ac) = (cdx * ady, adx * cdy);
    let (ab, ba) = (adx * bdy, bdx * ady);
    let al = adx * adx + ady * ady;
    let bl = bdx * bdx + bdy * bdy;
    let cl = cdx * cdx + cdy * cdy;
    let det = al * (bc - cb) + bl * (ca - ac) + cl * (ab - ba);
    let size = (bc.abs() + cb.abs()) * al + (ca.abs() + ac.abs()) * bl + (ab.abs() + ba.abs()) * cl;
    det > BOUND_CIRCLE * size
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{vec2, vec3};
    use crate::rng::Rng;

    /// Exact sign with whole numbers, for coordinates that are multiples of 2^-20 below 2^12.
    fn det3_int(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> i128 {
        let f = |v: f64| (v * 1048576.0) as i128;
        let s = |p: Vec3| [f(p.x) - f(a.x), f(p.y) - f(a.y), f(p.z) - f(a.z)];
        let (u, v, w) = (s(b), s(c), s(d));
        (u[1] * v[2] - u[2] * v[1]) * w[0] + (u[2] * v[0] - u[0] * v[2]) * w[1] + (u[0] * v[1] - u[1] * v[0]) * w[2]
    }

    #[test]
    fn orient3d_matches_whole_numbers() {
        let mut r = Rng::new(1);
        let (mut zero, mut exact) = (0, 0);
        for i in 0..400_000 {
            // Few different values make many exactly flat cases; a tiny step makes many almost flat ones.
            let n = if i % 2 == 0 { 5 } else { 4000 };
            let mut p = || {
                let mut c = || r.below(n) as f64 * 0.5 + r.below(3) as f64 / 1048576.0 * ((i % 3) as f64);
                vec3(c(), c(), c())
            };
            let (a, b, c, d) = (p(), p(), p(), p());
            let s = orient3d(a, b, c, d);
            let t = det3_int(a, b, c, d);
            assert_eq!(s > 0.0, t > 0, "{a:?} {b:?} {c:?} {d:?}");
            assert_eq!(s < 0.0, t < 0);
            zero += (t == 0) as usize;
            exact += (orient3d_exact(a, b, c, d) * s >= 0.0) as usize;
        }
        assert!(zero > 5_000, "only {zero} flat cases");
        assert_eq!(exact, 400_000);
    }

    #[test]
    fn orient3d_sees_the_last_bit() {
        // Points on a slanted plane, one moved by a single step of the last bit.
        let mut r = Rng::new(2);
        for _ in 0..100_000 {
            let (ux, uy) = (r.unit() * 100.0, r.unit() * 100.0);
            let a = vec3(ux, uy, ux + uy);
            let b = vec3(ux + 8.0, uy, ux + 8.0 + uy);
            let c = vec3(ux, uy + 16.0, ux + (uy + 16.0));
            let d = vec3(b.x, c.y, b.x + c.y);
            let up = vec3(d.x, d.y, d.z.next_up().next_up().next_up().next_up().next_up().next_up().next_up().next_up());
            let down = vec3(d.x, d.y, -(-d.z).next_up().next_up().next_up().next_up().next_up().next_up().next_up().next_up());
            // Rounding of the corners is at most 3 steps, so 8 steps are really above and below.
            assert!(orient3d(a, b, c, up) > 0.0);
            assert!(orient3d(a, b, c, down) < 0.0);
        }
    }

    #[test]
    fn swapping_corners_changes_only_the_sign() {
        let mut r = Rng::new(3);
        for _ in 0..200_000 {
            let mut p = || vec3(r.unit() * 3.0, r.below(3) as f64, r.unit() * 1e-9);
            let (a, b, c, d) = (p(), p(), p(), p());
            let s = orient3d(a, b, c, d);
            assert_eq!(s > 0.0, orient3d(b, a, c, d) < 0.0);
            assert_eq!(s > 0.0, orient3d(b, c, a, d) > 0.0);
            assert_eq!(s > 0.0, orient3d(c, d, a, b) > 0.0);
            assert_eq!(s < 0.0, orient3d(a, b, d, c) > 0.0);
        }
    }

    #[test]
    fn orient2d_matches_whole_numbers() {
        let mut r = Rng::new(4);
        for i in 0..400_000 {
            let n = if i % 2 == 0 { 4 } else { 1 << 24 };
            let mut p = || vec2(r.below(n) as f64 / 1024.0, r.below(n) as f64 / 1024.0);
            let (a, b, c) = (p(), p(), p());
            let f = |v: f64| (v * 1024.0) as i128;
            let t = (f(b.x) - f(a.x)) * (f(c.y) - f(a.y)) - (f(b.y) - f(a.y)) * (f(c.x) - f(a.x));
            let s = orient2d(a, b, c);
            assert_eq!((s > 0.0, s < 0.0), (t > 0, t < 0));
        }
        // The classic hard case: a point next to a diagonal.
        let e = f64::EPSILON;
        assert!(orient2d(vec2(0.5, 0.5), vec2(12.0, 12.0), vec2(24.0, 24.0)) == 0.0);
        assert!(orient2d(vec2(0.5 + e, 0.5), vec2(12.0, 12.0), vec2(24.0, 24.0)) < 0.0);
        assert!(orient2d(vec2(0.5, 0.5 + e), vec2(12.0, 12.0), vec2(24.0, 24.0)) > 0.0);
    }

    #[test]
    fn circle() {
        let (a, b, c) = (vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0));
        assert!(surely_in_circle(a, b, c, vec2(0.0, 0.0)));
        assert!(surely_in_circle(a, b, c, vec2(0.0, -0.999)));
        assert!(!surely_in_circle(a, b, c, vec2(0.0, -1.0)));
        assert!(!surely_in_circle(a, b, c, vec2(0.0, -1.001)));
    }
}
