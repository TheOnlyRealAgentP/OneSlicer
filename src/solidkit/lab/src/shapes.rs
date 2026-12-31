//! Random solids and random places, with a strong liking for the cases that hurt: whole numbers, shared faces, equal sizes,
//! quarter turns, the same crooked turn for both, and tiny differences.

use solidkit::make::{Detail, ball, cone, cuboid, cylinder, ring, tube, wedge};
use solidkit::rng::Rng;
use solidkit::{Solid, Transform, Vec3, vec3};

#[derive(Clone, Copy, Debug)]
pub struct Wild {
    /// Sizes and places on a grid of whole numbers.
    pub grid: bool,
    pub coarse: f64,
}

/// A shape as numbers, so that a referee can make the same one exactly. All stand on z = 0; `at` moves them.
#[derive(Clone, Copy, Debug)]
pub enum Shape {
    Box(Vec3),
    Wedge(Vec3, f64),
    Cone(f64, f64, f64),
    Tube(f64, f64, f64),
    Ball(f64),
    Ring(f64, f64),
}

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub shape: Shape,
    pub at: Transform,
}

impl Spec {
    pub fn solid(&self, d: Detail, step: u32) -> Solid {
        let s = match self.shape {
            Shape::Box(v) => cuboid(v, step),
            Shape::Wedge(v, top) => wedge(v, top, step),
            Shape::Cone(a, b, h) if a == b => cylinder(a, h, d, step),
            Shape::Cone(a, b, h) => cone(a, b, h, d, step),
            Shape::Tube(a, b, h) => tube(a, b, h, d, step),
            Shape::Ball(a) => ball(a, d, step),
            Shape::Ring(a, b) => ring(a, b, d, step),
        };
        s.and_then(|s| s.transformed(&self.at)).expect("a basic shape")
    }
    pub fn then(self, t: &Transform) -> Spec {
        Spec { at: self.at.then(t), ..self }
    }
    /// One line for the referee: kind, numbers, matrix by rows.
    pub fn line(&self) -> String {
        let (k, n) = match self.shape {
            Shape::Box(v) => ("box", vec![v.x, v.y, v.z]),
            Shape::Wedge(v, t) => ("wedge", vec![v.x, v.y, v.z, t]),
            Shape::Cone(a, b, h) => ("cone", vec![a, b, h]),
            Shape::Tube(a, b, h) => ("tube", vec![a, b, h]),
            Shape::Ball(a) => ("ball", vec![a]),
            Shape::Ring(a, b) => ("ring", vec![a, b]),
        };
        let m = self.at;
        let rows = [[m.x.x, m.y.x, m.z.x, m.shift.x], [m.x.y, m.y.y, m.z.y, m.shift.y], [m.x.z, m.y.z, m.z.z, m.shift.z]];
        let nums: Vec<String> = n.into_iter().chain(rows.into_iter().flatten()).map(|x| format!("{x:?}")).collect();
        format!("{k} {}", nums.join(" "))
    }
}

pub fn spec(r: &mut Rng, w: Wild) -> Spec {
    let grid = w.grid;
    let size = |r: &mut Rng| if grid { 1.0 + r.below(4) as f64 } else { r.range(0.5, 5.0) };
    let (shape, down) = match r.below(9) {
        0..=2 => {
            let v = vec3(size(r), size(r), size(r));
            (Shape::Box(v), v * -0.5)
        }
        3 | 4 => {
            let (a, h) = (size(r) * 0.5, size(r));
            (Shape::Cone(a, a, h), vec3(0.0, 0.0, h * -0.5))
        }
        5 => {
            let (a, mut b, h) = (size(r) * 0.5, size(r) * 0.5 - 0.5, size(r));
            if b < 0.01 {
                b = 0.0;
            }
            (Shape::Cone(a, b, h), vec3(0.0, 0.0, h * -0.5))
        }
        6 => (Shape::Ball(size(r) * 0.5), Vec3::ZERO),
        7 => {
            if r.chance(0.5) {
                let a = size(r) * 0.5 + 0.5;
                (Shape::Ring(a, a * 0.4), Vec3::ZERO)
            } else {
                let (a, h) = (size(r) * 0.5 + 0.5, size(r));
                (Shape::Tube(a, a - 0.5, h), vec3(0.0, 0.0, h * -0.5))
            }
        }
        _ => {
            let v = vec3(size(r), size(r), size(r));
            (Shape::Wedge(v, if r.chance(0.3) { 0.0 } else { size(r) }), v * -0.5)
        }
    };
    Spec { shape, at: Transform::moved(down) }
}

pub fn detail(w: Wild) -> Detail {
    Detail { height: 10.0, angle: w.coarse }
}

pub fn shape(r: &mut Rng, w: Wild, step: u32) -> Solid {
    spec(r, w).solid(detail(w), step)
}

pub fn direction(r: &mut Rng) -> Vec3 {
    loop {
        let v = vec3(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0));
        if v.length() > 0.1 && v.length() < 1.0 {
            return v.unit();
        }
    }
}

/// How the second solid lies relative to the first.
pub fn place(r: &mut Rng, w: Wild) -> Transform {
    let axis = [Vec3::X, Vec3::Y, Vec3::Z][r.below(3) as usize];
    let turn = match r.below(8) {
        0..=3 => Transform::turned(Vec3::ZERO, axis, 90.0 * r.below(4) as f64),
        4 => Transform::turned(Vec3::ZERO, axis, 45.0 * r.below(8) as f64),
        5 => Transform::turned(Vec3::ZERO, axis, r.range(0.0, 360.0)),
        6 if !w.grid => Transform::turned(Vec3::ZERO, direction(r), r.range(0.0, 360.0)),
        _ => Transform::IDENTITY,
    };
    let c = |r: &mut Rng| if w.grid { (r.below(9) as f64 - 4.0) * 0.5 } else { r.range(-2.5, 2.5) };
    let mut shift = vec3(c(r), c(r), c(r));
    if r.chance(0.1) {
        shift = Vec3::ZERO;
    }
    // Almost the same place: from far below the tolerance to well above it.
    if r.chance(0.15) {
        let e = 10f64.powf(r.range(-16.0, -3.0));
        shift += direction(r) * e;
    }
    turn.then(&Transform::moved(shift))
}

/// A turn, scale and shift for the whole scene.
pub fn scene(r: &mut Rng) -> Transform {
    let mut t = match r.below(4) {
        0 | 1 => Transform::IDENTITY,
        2 => Transform::turned(vec3(0.1, 0.2, 0.3), direction(r), r.range(0.0, 360.0)),
        _ => Transform::turned(vec3(0.1, 0.2, 0.3), [Vec3::X, Vec3::Y, Vec3::Z][r.below(3) as usize], r.range(0.0, 360.0)),
    };
    if r.chance(0.3) {
        t = t.then(&Transform::scaled(Vec3::splat(10f64.powf(r.range(-1.0, 2.0)))));
    }
    if r.chance(0.3) {
        t = t.then(&Transform::moved(direction(r) * r.range(0.0, 200.0)));
    }
    t
}
