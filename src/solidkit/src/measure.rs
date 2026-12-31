//! Volume, surface, center of mass.

use crate::body::{Body, Solid};
use crate::geom::Vec3;
use rayon::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mass {
    pub volume: f64,
    pub area: f64,
    pub center: Vec3,
}

pub(crate) fn mass(b: &Body) -> Mass {
    // Measured from the middle of the box, so that parts far from the origin lose no digits.
    let mid = b.bounds.0.center();
    let part = |ts: std::ops::Range<usize>| {
        let (mut v, mut a, mut c) = (0.0, 0.0, Vec3::ZERO);
        for t in ts {
            let [p, q, r] = b.corners(t as u32).map(|p| p - mid);
            let n = (q - p).cross(r - p);
            let d = p.dot(n);
            v += d;
            a += n.length();
            c += (p + q + r) * d;
        }
        (v, a, c)
    };
    // Fixed pieces, added in order: the same digits for any number of threads.
    let n = b.tri.len();
    let parts: Vec<(f64, f64, Vec3)> =
        (0..n.div_ceil(8192)).into_par_iter().map(|i| part(i * 8192..((i + 1) * 8192).min(n))).collect();
    let (v, a, c) = parts.into_iter().fold((0.0, 0.0, Vec3::ZERO), |s, p| (s.0 + p.0, s.1 + p.1, s.2 + p.2));
    Mass { volume: v / 6.0, area: a / 2.0, center: if v != 0.0 { mid + c / (4.0 * v) } else { mid } }
}

impl Solid {
    pub fn mass(&self) -> Mass {
        *self.body().mass()
    }
    pub fn volume(&self) -> f64 {
        self.mass().volume
    }
    pub fn area(&self) -> f64 {
        self.mass().area
    }
    pub fn center_of_mass(&self) -> Vec3 {
        self.mass().center
    }
}
