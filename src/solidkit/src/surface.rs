//! The exact surface a face lies on.

use crate::curve::Curve2;
use crate::geom::{Frame, Transform, Vec3, vec2, vec3};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub enum Surface {
    /// The normal points out of the solid.
    Plane {
        origin: Vec3,
        normal: Vec3,
    },
    Cylinder {
        origin: Vec3,
        axis: Vec3,
        radius: f64,
    },
    /// The axis points from the apex into the cone; `half_angle` in radians between axis and side.
    Cone {
        apex: Vec3,
        axis: Vec3,
        half_angle: f64,
    },
    Sphere {
        center: Vec3,
        radius: f64,
    },
    Torus {
        center: Vec3,
        axis: Vec3,
        major: f64,
        minor: f64,
    },
    /// A curve moved along z, perhaps with taper and twist.
    Extruded(Arc<Extruded>),
    /// A curve turned around the z axis of the frame: its x is the distance from the axis, its y the height.
    Revolved(Arc<Revolved>),
    /// A surface scaled differently in different directions, for example an oval hole.
    Stretched(Arc<Stretched>),
    /// No formula: the triangles are the surface.
    Free,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Extruded {
    pub frame: Frame,
    pub curve: Curve2,
    /// Radians of turning per millimeter of height.
    pub twist: f64,
    /// Sideways movement per millimeter of height, to the left of the curve.
    pub taper: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Revolved {
    pub frame: Frame,
    pub curve: Curve2,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stretched {
    pub of: Surface,
    pub by: Transform,
    back: Transform,
}

/// What a surface is, without its numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Kind {
    Plane = 0,
    Cylinder,
    Cone,
    Sphere,
    Torus,
    Extruded,
    Revolved,
    Free,
}

/// The middle of the tube next to a point, seen from the center of a ring; `out` is the direction away from the axis. If the
/// tube is so thick that it reaches past the axis, the point can belong to the other side.
fn ring_middle(p: Vec3, out: Vec3, major: f64, minor: f64) -> Vec3 {
    let (near, far) = (out * major, out * -major);
    let off = |m: Vec3| (p.distance(m) - minor).abs();
    if minor > major && off(far) < off(near) { far } else { near }
}

impl Surface {
    pub fn kind(&self) -> Kind {
        match self {
            Surface::Plane { .. } => Kind::Plane,
            Surface::Cylinder { .. } => Kind::Cylinder,
            Surface::Cone { .. } => Kind::Cone,
            Surface::Sphere { .. } => Kind::Sphere,
            Surface::Torus { .. } => Kind::Torus,
            Surface::Extruded(_) => Kind::Extruded,
            Surface::Revolved(_) => Kind::Revolved,
            Surface::Stretched(_) | Surface::Free => Kind::Free,
        }
    }

    /// The point on the surface that belongs to `p`: the closest one, or for swept surfaces the closest at the same height
    /// or the same turning angle. `None` where there is none (a point on the axis, or no formula).
    pub fn project(&self, p: Vec3) -> Option<Vec3> {
        match self {
            Surface::Plane { origin, normal } => Some(p - *normal * (p - *origin).dot(*normal)),
            Surface::Cylinder { origin, axis, radius } => {
                let d = p - *origin;
                let h = d.dot(*axis);
                let r = d - *axis * h;
                let l = r.length();
                (l > 1e-12 * radius).then(|| *origin + *axis * h + r * (radius / l))
            }
            Surface::Cone { apex, axis, half_angle } => {
                let d = p - *apex;
                let h = d.dot(*axis);
                let r = d - *axis * h;
                let l = r.length();
                if l <= 1e-12 * d.length() {
                    return None;
                }
                let (s, c) = (libm::sin(*half_angle), libm::cos(*half_angle));
                let along = h * c + l * s;
                if along <= 0.0 {
                    return Some(*apex);
                }
                Some(*apex + *axis * (along * c) + r * (along * s / l))
            }
            Surface::Sphere { center, radius } => {
                let d = p - *center;
                let l = d.length();
                (l > 1e-12 * radius).then(|| *center + d * (radius / l))
            }
            Surface::Torus { center, axis, major, minor } => {
                let d = p - *center;
                let h = d.dot(*axis);
                let r = d - *axis * h;
                let l = r.length();
                if l <= 1e-12 * major {
                    return None;
                }
                let ring = *center + ring_middle(p - *center, r / l, *major, *minor);
                let e = p - ring;
                let m = e.length();
                (m > 1e-12 * minor).then(|| ring + e * (minor / m))
            }
            Surface::Extruded(e) => {
                let q = e.frame.to_local(p);
                let (s, c) = (libm::sin(e.twist * q.z), libm::cos(e.twist * q.z));
                let u = vec2(q.x * c + q.y * s, q.y * c - q.x * s);
                let t = e.curve.closest(u);
                let v = e.curve.at(t) + e.curve.speed(t).unit().left() * (e.taper * q.z);
                Some(e.frame.to_world(vec3(v.x * c - v.y * s, v.x * s + v.y * c, q.z)))
            }
            Surface::Revolved(e) => {
                let q = e.frame.to_local(p);
                let l = vec2(q.x, q.y).length();
                let u = e.curve.at(e.curve.closest(vec2(l, q.z)));
                if l <= 1e-12 * (u.x.abs() + 1e-300) {
                    return None;
                }
                Some(e.frame.to_world(vec3(q.x * (u.x / l), q.y * (u.x / l), u.y)))
            }
            Surface::Stretched(s) => s.of.project(s.back.point(p)).map(|q| s.by.point(q)),
            Surface::Free => None,
        }
    }

    /// The direction away from the surface at a point on it (for a cylinder: away from the axis), of length one.
    /// For planes this is the outward normal of the solid; for the others the caller decides by the triangles.
    pub fn normal_at(&self, p: Vec3) -> Option<Vec3> {
        let n = match self {
            Surface::Plane { normal, .. } => *normal,
            Surface::Cylinder { origin, axis, .. } => {
                let d = p - *origin;
                d - *axis * d.dot(*axis)
            }
            Surface::Cone { apex, axis, half_angle } => {
                let d = p - *apex;
                let r = (d - *axis * d.dot(*axis)).unit();
                if r == Vec3::ZERO {
                    return None;
                }
                r * libm::cos(*half_angle) - *axis * libm::sin(*half_angle)
            }
            Surface::Sphere { center, .. } => p - *center,
            Surface::Torus { center, axis, major, minor } => {
                let d = p - *center;
                let r = d - *axis * d.dot(*axis);
                let l = r.length();
                if l <= 1e-12 * major {
                    return None;
                }
                p - (*center + ring_middle(p - *center, r / l, *major, *minor))
            }
            Surface::Extruded(e) => {
                let q = e.frame.to_local(p);
                let (s, c) = (libm::sin(e.twist * q.z), libm::cos(e.twist * q.z));
                let u = vec2(q.x * c + q.y * s, q.y * c - q.x * s);
                let v = e.curve.speed(e.curve.closest(u)).unit();
                // Along the curve, and along the way it is moved.
                let along = vec3(v.x * c - v.y * s, v.x * s + v.y * c, 0.0);
                let side = v.left() * e.taper;
                let up = vec3(side.x * c - side.y * s - q.y * e.twist, side.x * s + side.y * c + q.x * e.twist, 1.0);
                let n = along.cross(up);
                e.frame.x * n.x + e.frame.y * n.y + e.frame.z * n.z
            }
            Surface::Revolved(e) => {
                let q = e.frame.to_local(p);
                let l = vec2(q.x, q.y).length();
                if l <= 1e-300 {
                    return None;
                }
                let v = e.curve.speed(e.curve.closest(vec2(l, q.z)));
                let n = vec3(q.x / l * v.y, q.y / l * v.y, -v.x);
                e.frame.x * n.x + e.frame.y * n.y + e.frame.z * n.z
            }
            Surface::Stretched(s) => s.by.normal(s.of.normal_at(s.back.point(p))?),
            Surface::Free => return None,
        };
        let n = n.unit();
        (n != Vec3::ZERO).then_some(n)
    }

    /// How far `p` is from the surface. Zero for free forms.
    pub fn distance(&self, p: Vec3) -> f64 {
        self.project(p).map_or(0.0, |q| q.distance(p))
    }

    pub fn transformed(&self, t: &Transform) -> Surface {
        if let Surface::Plane { origin, normal } = self {
            return Surface::Plane { origin: t.point(*origin), normal: t.normal(*normal).unit() };
        }
        if matches!(self, Surface::Free) {
            return Surface::Free;
        }
        if let Some(s) = t.even_scale() {
            let dir = |v: Vec3| t.vector(v).unit();
            let frame = |f: &Frame| Frame { origin: t.point(f.origin), x: dir(f.x), y: dir(f.y), z: dir(f.z) };
            match self {
                Surface::Cylinder { origin, axis, radius } => {
                    return Surface::Cylinder { origin: t.point(*origin), axis: dir(*axis), radius: radius * s };
                }
                Surface::Cone { apex, axis, half_angle } => {
                    return Surface::Cone { apex: t.point(*apex), axis: dir(*axis), half_angle: *half_angle };
                }
                Surface::Sphere { center, radius } => return Surface::Sphere { center: t.point(*center), radius: radius * s },
                Surface::Torus { center, axis, major, minor } => {
                    return Surface::Torus { center: t.point(*center), axis: dir(*axis), major: major * s, minor: minor * s };
                }
                // Swept surfaces keep their numbers when nothing is scaled. A mirrored frame is left-handed; all formulas
                // above only use its axes, so that is fine.
                Surface::Extruded(e) if (s - 1.0).abs() < 1e-12 => {
                    return Surface::Extruded(Arc::new(Extruded { frame: frame(&e.frame), ..(**e).clone() }));
                }
                Surface::Revolved(e) if (s - 1.0).abs() < 1e-12 => {
                    return Surface::Revolved(Arc::new(Revolved { frame: frame(&e.frame), curve: e.curve }));
                }
                _ => {}
            }
        } else if let Surface::Cylinder { origin, axis, radius } = self {
            // Longer or shorter along its axis: still round.
            let f = Frame::along(*origin, *axis);
            let (x, y, z) = (t.vector(f.x), t.vector(f.y), t.vector(f.z));
            let (lx, ly, lz) = (x.length(), y.length(), z.length());
            let e = 1e-12;
            if lz > 0.0
                && (lx - ly).abs() <= e * lx
                && x.dot(y).abs() <= e * lx * ly
                && x.dot(z).abs() <= e * lx * lz
                && y.dot(z).abs() <= e * ly * lz
            {
                return Surface::Cylinder { origin: t.point(*origin), axis: z.unit(), radius: radius * lx };
            }
        }
        self.stretched(*t)
    }

    pub(crate) fn stretched(&self, t: Transform) -> Surface {
        let (of, by) = match self {
            Surface::Stretched(s) => (s.of.clone(), s.by.then(&t)),
            other => (other.clone(), t),
        };
        match by.inverse() {
            Some(back) => Surface::Stretched(Arc::new(Stretched { of, by, back })),
            None => Surface::Free,
        }
    }

    /// Do both describe the same surface, within `tol`, for a part that reaches `size` from its middle `near`?
    pub fn same(&self, other: &Surface, near: Vec3, size: f64, tol: f64) -> bool {
        let parallel = |a: Vec3, b: Vec3| a.cross(b).length() * size <= tol;
        let from_line = |p: Vec3, o: Vec3, a: Vec3| {
            let d = p - o;
            (d - a * d.dot(a)).length()
        };
        match (self, other) {
            (Surface::Plane { origin: o, normal: n }, Surface::Plane { origin: p, normal: m }) => {
                let at = |o: Vec3, n: Vec3| (near - o).dot(n);
                n.dot(*m) > 0.0 && parallel(*n, *m) && (at(*o, *n) - at(*p, *m)).abs() <= tol
            }
            (Surface::Cylinder { origin: o, axis: a, radius: r }, Surface::Cylinder { origin: p, axis: b, radius: s }) => {
                let q = *p + *b * (near - *p).dot(*b);
                (r - s).abs() <= tol && parallel(*a, *b) && from_line(q, *o, *a) <= tol
            }
            (Surface::Cone { apex: o, axis: a, half_angle: r }, Surface::Cone { apex: p, axis: b, half_angle: s }) => {
                a.dot(*b) > 0.0 && (r - s).abs() * size <= tol && parallel(*a, *b) && o.distance(*p) * libm::sin(*r) <= tol
            }
            (Surface::Sphere { center: o, radius: r }, Surface::Sphere { center: p, radius: s }) => {
                (r - s).abs() <= tol && o.distance(*p) <= tol
            }
            (
                Surface::Torus { center: o, axis: a, major: r, minor: k },
                Surface::Torus { center: p, axis: b, major: s, minor: l },
            ) => (r - s).abs() <= tol && (k - l).abs() <= tol && o.distance(*p) <= tol && parallel(*a, *b),
            (Surface::Extruded(a), Surface::Extruded(b)) => Arc::ptr_eq(a, b) || a == b,
            (Surface::Revolved(a), Surface::Revolved(b)) => Arc::ptr_eq(a, b) || a == b,
            (Surface::Stretched(a), Surface::Stretched(b)) => Arc::ptr_eq(a, b) || a == b,
            _ => false,
        }
    }

    pub(crate) fn is_finite(&self) -> bool {
        match self {
            Surface::Plane { origin, normal } => origin.is_finite() && (normal.length() - 1.0).abs() < 1e-6,
            Surface::Cylinder { origin, axis, radius } => {
                origin.is_finite() && (axis.length() - 1.0).abs() < 1e-6 && *radius > 0.0 && radius.is_finite()
            }
            Surface::Cone { apex, axis, half_angle } => {
                apex.is_finite()
                    && (axis.length() - 1.0).abs() < 1e-6
                    && *half_angle > 0.0
                    && *half_angle < std::f64::consts::FRAC_PI_2
            }
            Surface::Sphere { center, radius } => center.is_finite() && *radius > 0.0 && radius.is_finite(),
            Surface::Torus { center, axis, major, minor } => {
                center.is_finite()
                    && (axis.length() - 1.0).abs() < 1e-6
                    && *major > 0.0
                    && *minor > 0.0
                    && (major + minor).is_finite()
            }
            Surface::Extruded(e) => e.frame.origin.is_finite() && e.twist.is_finite() && e.taper.is_finite(),
            Surface::Revolved(e) => e.frame.origin.is_finite(),
            Surface::Stretched(s) => s.by.is_finite() && s.of.is_finite(),
            Surface::Free => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    fn some() -> Vec<Surface> {
        let a = vec3(0.3, -0.5, 0.81).unit();
        let f = Frame::along(vec3(1.0, 2.0, 3.0), a);
        let c = Curve2::Cubic { a: vec2(2.0, 0.0), c1: vec2(4.0, 1.0), c2: vec2(2.0, 3.0), b: vec2(5.0, 4.0) };
        vec![
            Surface::Plane { origin: vec3(1.0, 2.0, 3.0), normal: a },
            Surface::Cylinder { origin: vec3(1.0, 2.0, 3.0), axis: a, radius: 2.5 },
            Surface::Cone { apex: vec3(1.0, 2.0, 3.0), axis: a, half_angle: 0.4 },
            Surface::Sphere { center: vec3(1.0, 2.0, 3.0), radius: 3.0 },
            Surface::Torus { center: vec3(1.0, 2.0, 3.0), axis: a, major: 5.0, minor: 1.5 },
            Surface::Extruded(Arc::new(Extruded { frame: f, curve: c, twist: 0.05, taper: 0.1 })),
            Surface::Revolved(Arc::new(Revolved { frame: f, curve: c })),
        ]
    }

    #[test]
    fn projecting_lands_on_the_surface_and_normals_stand_on_it() {
        let mut r = Rng::new(5);
        for s in some() {
            let mut n = 0;
            for _ in 0..2000 {
                let p = vec3(r.range(-6.0, 8.0), r.range(-6.0, 8.0), r.range(-6.0, 8.0));
                let Some(q) = s.project(p) else { continue };
                assert!(s.distance(q) < 1e-6, "{s:?} {}", s.distance(q));
                let Some(m) = s.normal_at(q) else { continue };
                // A small step along the surface stays on it to second order.
                let side = m.any_normal();
                let e = 1e-4;
                // Not at the rim, where the surface ends.
                let inside = match &s {
                    Surface::Extruded(x) => {
                        let l = x.frame.to_local(q);
                        let (s, c) = (x.twist * l.z).sin_cos();
                        (0.01..0.99).contains(&x.curve.closest(vec2(l.x * c + l.y * s, l.y * c - l.x * s)))
                    }
                    Surface::Revolved(x) => {
                        let l = x.frame.to_local(q);
                        (0.01..0.99).contains(&x.curve.closest(vec2(vec2(l.x, l.y).length(), l.z)))
                    }
                    Surface::Cone { apex, .. } => q.distance(*apex) > 0.5,
                    _ => true,
                };
                if inside {
                    n += 1;
                    assert!(s.distance(q + side * e) < 1e-7, "{s:?} {}", s.distance(q + side * e));
                    assert!(s.distance(q + m.cross(side) * e) < 1e-7);
                    assert!(s.distance(q + m * e) > 0.9 * e);
                }
            }
            assert!(n > 300, "{s:?}: only {n} places tried");
        }
    }

    #[test]
    fn transformed_surfaces_follow_their_points() {
        let mut r = Rng::new(6);
        let turn = Transform::turned(vec3(4.0, 5.0, 6.0), vec3(1.0, 1.0, -2.0), 77.0);
        let list = [
            turn,
            turn.then(&Transform::scaled(Vec3::splat(2.0))),
            Transform::mirrored(vec3(1.0, 0.0, 0.0), vec3(1.0, 2.0, 0.0)),
            Transform::scaled(vec3(1.0, 2.0, 3.0)).then(&turn),
        ];
        for s in some() {
            for t in &list {
                let u = s.transformed(t);
                for _ in 0..200 {
                    let p = vec3(r.range(-6.0, 8.0), r.range(-6.0, 8.0), r.range(-6.0, 8.0));
                    let Some(q) = s.project(p) else { continue };
                    assert!(u.distance(t.point(q)) < 1e-6, "{s:?} -> {u:?}: {}", u.distance(t.point(q)));
                }
                assert!(u.same(&s.transformed(t), Vec3::ZERO, 10.0, 1e-9));
                assert!(!u.same(&s, Vec3::ZERO, 10.0, 1e-9));
            }
        }
        // A cylinder made longer stays a cylinder; made oval it does not.
        let c = Surface::Cylinder { origin: Vec3::ZERO, axis: Vec3::Z, radius: 2.0 };
        assert_eq!(c.transformed(&Transform::scaled(vec3(1.0, 1.0, 5.0))).kind(), Kind::Cylinder);
        assert_eq!(c.transformed(&Transform::scaled(vec3(1.0, 2.0, 1.0))).kind(), Kind::Free);
    }
}
