//! Fitting exact surfaces to corners.

use crate::geom::{Vec3, vec3};
use crate::surface::Surface;

/// Solves a small system of equations by elimination with pivoting; the matrix is given by rows with the right side last.
fn solve(m: &mut [Vec<f64>]) -> Option<Vec<f64>> {
    let n = m.len();
    for i in 0..n {
        let p = (i..n).max_by(|&a, &b| m[a][i].abs().total_cmp(&m[b][i].abs()))?;
        m.swap(i, p);
        if !(m[i][i].abs() > 1e-14) {
            return None;
        }
        for r in 0..n {
            if r != i {
                let f = m[r][i] / m[i][i];
                for c in i..=n {
                    let x = m[i][c];
                    m[r][c] -= f * x;
                }
            }
        }
    }
    Some((0..n).map(|i| m[i][n] / m[i][i]).collect())
}

/// The same for the small matrices of `refine`, without asking for memory.
fn solve_in_place(m: &mut [[f64; 8]; 7], n: usize) -> Option<[f64; 7]> {
    for i in 0..n {
        let p = (i..n).max_by(|&a, &b| m[a][i].abs().total_cmp(&m[b][i].abs()))?;
        m.swap(i, p);
        let row = m[i];
        if !(row[i].abs() > 1e-14) {
            return None;
        }
        for (r, other) in m.iter_mut().enumerate().take(n) {
            if r != i {
                let f = other[i] / row[i];
                for c in i..=n {
                    other[c] -= f * row[c];
                }
            }
        }
    }
    let mut x = [0.0; 7];
    (0..n).for_each(|i| x[i] = m[i][n] / m[i][i]);
    Some(x)
}

/// Eigenvector for the smallest eigenvalue of a symmetric matrix (Jacobi's rotations).
pub(super) fn smallest<const N: usize>(mut a: [[f64; N]; N]) -> ([f64; N], f64, f64) {
    let mut v = [[0.0; N]; N];
    (0..N).for_each(|i| v[i][i] = 1.0);
    for _ in 0..40 {
        let mut off = 0.0;
        for p in 0..N {
            for q in p + 1..N {
                off += a[p][q] * a[p][q];
                if a[p][q].abs() < 1e-300 {
                    continue;
                }
                let t = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = t.signum() / (t.abs() + (t * t + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..N {
                    let (x, y) = (a[k][p], a[k][q]);
                    (a[k][p], a[k][q]) = (c * x - s * y, s * x + c * y);
                }
                for k in 0..N {
                    let (x, y) = (a[p][k], a[q][k]);
                    (a[p][k], a[q][k]) = (c * x - s * y, s * x + c * y);
                }
                for row in v.iter_mut() {
                    let (x, y) = (row[p], row[q]);
                    (row[p], row[q]) = (c * x - s * y, s * x + c * y);
                }
            }
        }
        if off < 1e-28 {
            break;
        }
    }
    let mut order: Vec<usize> = (0..N).collect();
    order.sort_by(|&i, &j| a[i][i].total_cmp(&a[j][j]));
    let i = order[0];
    (std::array::from_fn(|k| v[k][i]), a[i][i], a[order[1]][order[1]])
}

pub(super) fn plane(points: &[Vec3], like: Vec3) -> Option<(Vec3, Vec3)> {
    let mid = points.iter().fold(Vec3::ZERO, |a, &b| a + b) / points.len().max(1) as f64;
    let mut m = [[0.0; 3]; 3];
    for p in points {
        let d = *p - mid;
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += d[i] * d[j];
            }
        }
    }
    let (n, _, _) = smallest(m);
    let n = vec3(n[0], n[1], n[2]).unit();
    (n != Vec3::ZERO && n.is_finite()).then(|| (mid, if n.dot(like) < 0.0 { -n } else { n }))
}

/// The shape that is fitted: a surface with its numbers as a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    Cylinder,
    Cone,
    Sphere,
    Torus,
}

/// Axis (4 numbers around a first guess), then the profile.
struct Model {
    shape: Shape,
    o: Vec3,
    a: Vec3,
    u: Vec3,
    v: Vec3,
    /// To keep all numbers of the same size.
    size: f64,
}

impl Model {
    fn axis(&self, x: &[f64]) -> (Vec3, Vec3) {
        let a = (self.a + self.u * (x[0] / self.size) + self.v * (x[1] / self.size)).unit();
        (self.o + self.u * x[2] + self.v * x[3], a)
    }
    /// Everything that does not depend on the point, worked out once.
    fn ready(&self, x: &[f64]) -> Ready {
        if self.shape == Shape::Sphere {
            return Ready { shape: self.shape, o: self.o + vec3(x[0], x[1], x[2]), a: Vec3::ZERO, n: [x[3], 0.0, 0.0] };
        }
        let (o, a) = self.axis(x);
        let n = match self.shape {
            Shape::Cylinder => [x[4], 0.0, 0.0],
            Shape::Cone => {
                let w = x[5] / self.size;
                [x[4], libm::cos(w), libm::sin(w)]
            }
            _ => [x[4], x[5], x[6]],
        };
        Ready { shape: self.shape, o, a, n }
    }
    fn surface(&self, x: &[f64]) -> Option<Surface> {
        if self.shape == Shape::Sphere {
            return Some(Surface::Sphere { center: self.o + vec3(x[0], x[1], x[2]), radius: x[3] });
        }
        let (o, a) = self.axis(x);
        Some(match self.shape {
            Shape::Cylinder => Surface::Cylinder { origin: o, axis: a, radius: x[4] },
            Shape::Cone => {
                let w = x[5] / self.size;
                if w.abs() < 1e-6 {
                    return None;
                }
                // The radius grows along the axis by tan w.
                let apex = o - a * (x[4] / libm::tan(w));
                Surface::Cone { apex, axis: if w > 0.0 { a } else { -a }, half_angle: w.abs() }
            }
            _ => Surface::Torus { center: o + a * x[6], axis: a, major: x[4], minor: x[5] },
        })
    }
}

struct Ready {
    shape: Shape,
    o: Vec3,
    a: Vec3,
    n: [f64; 3],
}

/// How the axis and the origin move with the first four numbers; the last four for balls are zero.
struct Moves {
    axis: [Vec3; 2],
    origin: [Vec3; 3],
    size: f64,
}

impl Model {
    fn moves(&self, x: &[f64]) -> Moves {
        if self.shape == Shape::Sphere {
            return Moves { axis: [Vec3::ZERO; 2], origin: [Vec3::X, Vec3::Y, Vec3::Z], size: self.size };
        }
        let long = self.a + self.u * (x[0] / self.size) + self.v * (x[1] / self.size);
        let (l, a) = (long.length(), long.unit());
        let turn = |u: Vec3| (u - a * a.dot(u)) / (l * self.size);
        Moves { axis: [turn(self.u), turn(self.v)], origin: [self.u, self.v, Vec3::ZERO], size: self.size }
    }
}

impl Ready {
    /// How far all the points are off, as a sum of squares.
    fn cost(&self, points: &[Vec3]) -> f64 {
        // One loop for each shape, so that none of them asks for the shape at every point.
        let sum = |shape| points.iter().map(|&p| Ready { shape, ..*self }.off(p).powi(2)).sum::<f64>();
        match self.shape {
            Shape::Cylinder => sum(Shape::Cylinder),
            Shape::Cone => sum(Shape::Cone),
            Shape::Sphere => sum(Shape::Sphere),
            Shape::Torus => sum(Shape::Torus),
        }
    }

    /// `cost`, and the equations for the next step: what the slopes of all points add up to (the upper half), and beside it how far they are off.
    fn equations(&self, points: &[Vec3], m: &Moves) -> (f64, [[f64; 8]; 7]) {
        match self.shape {
            Shape::Cylinder => self.add::<5>(Shape::Cylinder, points, m),
            Shape::Cone => self.add::<6>(Shape::Cone, points, m),
            Shape::Sphere => self.add::<4>(Shape::Sphere, points, m),
            Shape::Torus => self.add::<7>(Shape::Torus, points, m),
        }
    }

    #[inline(always)]
    fn add<const N: usize>(&self, shape: Shape, points: &[Vec3], m: &Moves) -> (f64, [[f64; 8]; 7]) {
        let (mut sum, mut a, mut b) = (0.0, [[0.0; N]; N], [0.0; N]);
        let here = Ready { shape, ..*self };
        for &p in points {
            let (f, g) = here.slopes(p, m);
            sum += f * f;
            for i in 0..N {
                for j in i..N {
                    a[i][j] += g[i] * g[j];
                }
                b[i] -= g[i] * f;
            }
        }
        let mut out = [[0.0; 8]; 7];
        for i in 0..N {
            out[i][..N].copy_from_slice(&a[i]);
            out[i][N] = b[i];
        }
        (sum, out)
    }

    /// `off`, and how it changes with each number of the model.
    #[inline(always)]
    fn slopes(&self, p: Vec3, m: &Moves) -> (f64, [f64; 7]) {
        let (d, n) = (p - self.o, &self.n);
        let mut g = [0.0; 7];
        if self.shape == Shape::Sphere {
            let l = d.length().max(1e-300);
            for (g, o) in g.iter_mut().zip(&m.origin) {
                *g = -d.dot(*o) / l;
            }
            g[3] = -1.0;
            return (l - n[0], g);
        }
        let h = d.dot(self.a);
        let r = (d - self.a * h).length();
        // On the axis (the tip of a cone) the distance from it grows whichever way the axis moves: no slope at all.
        let by = if r > 1e-5 * m.size { 1.0 / r } else { 0.0 };
        // Height along the axis and distance from it, for each of the first four numbers.
        let mut dh = [0.0; 4];
        let mut dr = [0.0; 4];
        for i in 0..2 {
            dh[i] = d.dot(m.axis[i]);
            dr[i] = -h * dh[i] * by;
            let along = m.origin[i].dot(self.a);
            dh[i + 2] = -along;
            dr[i + 2] = (h * along - d.dot(m.origin[i])) * by;
        }
        let off = match self.shape {
            Shape::Cylinder => {
                g[..4].copy_from_slice(&dr);
                g[4] = -1.0;
                r - n[0]
            }
            Shape::Cone => {
                for i in 0..4 {
                    g[i] = dr[i] * n[1] - dh[i] * n[2];
                }
                g[4] = -n[1];
                g[5] = (-(r - n[0]) * n[2] - h * n[1]) / m.size;
                (r - n[0]) * n[1] - h * n[2]
            }
            _ => {
                let (x, y) = (r - n[0], h - n[2]);
                let q = (x * x + y * y).sqrt().max(1e-300);
                for i in 0..4 {
                    g[i] = (x * dr[i] + y * dh[i]) / q;
                }
                g[4] = -x / q;
                g[5] = -1.0;
                g[6] = -y / q;
                q - n[1]
            }
        };
        (off, g)
    }

    #[inline(always)]
    fn off(&self, p: Vec3) -> f64 {
        let (d, n) = (p - self.o, &self.n);
        if self.shape == Shape::Sphere {
            return d.length() - n[0];
        }
        let h = d.dot(self.a);
        let r = (d - self.a * h).length();
        match self.shape {
            Shape::Cylinder => r - n[0],
            Shape::Cone => (r - n[0]) * n[1] - h * n[2],
            _ => ((r - n[0]) * (r - n[0]) + (h - n[2]) * (h - n[2])).sqrt() - n[1],
        }
    }
}

/// Improves a first guess until the corners lie on the surface as well as possible (Gauss and Newton's method).
/// Gives up early when the corners will clearly not come within `noise`.
pub(super) fn refine(guess: &Surface, points: &[Vec3], noise: f64) -> Option<Surface> {
    let mid = points.iter().fold(Vec3::ZERO, |a, &b| a + b) / points.len().max(1) as f64;
    let size = points.iter().map(|p| p.distance(mid)).fold(0.0, f64::max);
    let base = |shape, o: Vec3, a: Vec3| {
        let u = a.any_normal();
        // The origin next to the points, so that turning the axis does not swing them far.
        Model { shape, o: o + a * (mid - o).dot(a), a, u, v: a.cross(u), size }
    };
    let (m, mut x) = match *guess {
        Surface::Cylinder { origin, axis, radius } => (base(Shape::Cylinder, origin, axis), vec![0.0, 0.0, 0.0, 0.0, radius]),
        Surface::Cone { apex, axis, half_angle } => {
            let m = base(Shape::Cone, apex, axis);
            let r = (m.o - apex).dot(axis) * libm::tan(half_angle);
            let s = m.size;
            (m, vec![0.0, 0.0, 0.0, 0.0, r, half_angle * s])
        }
        Surface::Sphere { center, radius } => (base(Shape::Sphere, center, Vec3::Z), vec![0.0, 0.0, 0.0, radius]),
        Surface::Torus { center, axis, major, minor } => {
            let m = base(Shape::Torus, center, axis);
            let h = (center - m.o).dot(axis);
            (m, vec![0.0, 0.0, 0.0, 0.0, major, minor, h])
        }
        _ => return None,
    };
    let m = if m.shape == Shape::Sphere {
        Model {
            o: match *guess {
                Surface::Sphere { center, .. } => center,
                _ => m.o,
            },
            ..m
        }
    } else {
        m
    };
    let n = x.len();
    if points.len() < n || !(size > 0.0) {
        return None;
    }
    let mut now = m.ready(&x).cost(points);
    let count = points.len() as f64;
    // A guess that is off by a good part of the size leads nowhere.
    if !((now / count).sqrt() < 0.2 * size) {
        return None;
    }
    let equations = |x: &[f64]| m.ready(x).equations(points, &m.moves(x));
    let mut here = equations(&x).1;
    let mut damp = 1e-6;
    for round in 0..30 {
        let before = now;
        let mut a = here;
        for i in 1..n {
            for j in 0..i {
                a[i][j] = a[j][i];
            }
        }
        let trace = (0..n).map(|i| a[i][i]).sum::<f64>() / n as f64;
        (0..n).for_each(|i| a[i][i] += damp * trace);
        let d = solve_in_place(&mut a, n)?;
        let y: Vec<f64> = x.iter().zip(&d).map(|(x, d)| x + d).collect();
        // What is needed to judge the new place is most of what the next step from there needs.
        let (new, next) = equations(&y);
        if new.is_finite() && new <= now {
            let small = d[..n].iter().all(|d| d.abs() < 1e-11 * size);
            (x, now, here) = (y, new, next);
            damp = (damp * 0.1).max(1e-12);
            if small || (now / count).sqrt() < 1e-3 * noise {
                break;
            }
            let far = (now / count).sqrt();
            if (round > 9 && now > 0.8 * before && far > 2.0 * noise) || (round > 3 && now > 0.5 * before && far > 10.0 * noise) {
                return None;
            }
        } else {
            damp *= 100.0;
            if damp > 1e6 {
                break;
            }
        }
    }
    let s = m.surface(&x)?;
    s.is_finite().then_some(s)
}

/// First guesses from corners with (average) normals, for each shape. `facets`: a corner and the normal of
/// each triangle, which is exact in the middle of the facets of cylinders and cones. `known`: axes of other faces.
pub(super) fn guesses(points: &[(Vec3, Vec3)], facets: &[(Vec3, Vec3)], known: &[(Vec3, Vec3)]) -> Vec<Surface> {
    let mut out = Vec::new();
    let k = points.len() as f64;
    if points.len() < 4 {
        return out;
    }
    let mid = points.iter().fold(Vec3::ZERO, |a, b| a + b.0) / k;
    let size = points.iter().map(|p| p.0.distance(mid)).fold(0.0, f64::max).max(1e-300);
    // Where do lines (point, normal), seen along an axis, come together? Center and radius of the profile circle.
    let center = |a: Vec3| -> Option<(Vec3, f64)> {
        let u = a.any_normal();
        let v = a.cross(u);
        // p + r n = c for all points, in the plane: c and r by least squares.
        let mut m = vec![vec![0.0; 4]; 3];
        for (p, n) in points {
            let (d, n) = (*p - mid, *n - a * n.dot(a));
            for (e, i) in [(u, 0), (v, 1)] {
                let row = [(i == 0) as i32 as f64, (i == 1) as i32 as f64, n.dot(e)];
                for r in 0..3 {
                    for c in 0..3 {
                        m[r][c] += row[r] * row[c];
                    }
                    m[r][3] += row[r] * d.dot(e);
                }
            }
        }
        let x = solve(&mut m)?;
        Some((mid + u * x[0] + v * x[1], x[2]))
    };
    // Cylinder: all normals at a right angle to the axis. Cone: all at the same angle.
    let k2 = facets.len() as f64;
    let spread = |mean: Vec3| {
        let mut m = [[0.0; 3]; 3];
        for (_, n) in facets {
            let d = *n - mean;
            for i in 0..3 {
                for j in 0..3 {
                    m[i][j] += d[i] * d[j];
                }
            }
        }
        let (a, _, second) = smallest(m);
        (vec3(a[0], a[1], a[2]).unit(), second / k2)
    };
    let (a, second) = spread(Vec3::ZERO);
    if second > 1e-7
        && let Some((c, r)) = center(a)
    {
        out.push(Surface::Cylinder { origin: c, axis: a, radius: r.abs() });
    }
    // Sphere: p - r n = c.
    let mean = points.iter().fold(Vec3::ZERO, |a, b| a + b.1) / k;
    let (mut up, mut down) = (0.0, 0.0);
    for (p, n) in points {
        up += (*p - mid).dot(*n - mean);
        down += (*n - mean).length2();
    }
    if down > 1e-7 * k {
        let r = up / down;
        out.push(Surface::Sphere { center: mid - mean * r, radius: r.abs() });
    }
    // Axis of a surface that turns around it: every normal line meets the axis (H. Pottmann, T. Randrup, "Rotational and
    // helical surface approximation for reverse engineering", 1998).
    let mut m = [[0.0; 6]; 6];
    for (p, n) in points {
        let q = (*p - mid) / size;
        let w = q.cross(*n);
        let l = [n.x, n.y, n.z, w.x, w.y, w.z];
        for i in 0..6 {
            for j in 0..6 {
                m[i][j] += l[i] * l[j];
            }
        }
    }
    let (l, _, _) = smallest(m);
    // The line's moment and direction: normal . moment + (p x normal) . direction = 0.
    let (mo, di) = (vec3(l[0], l[1], l[2]), vec3(l[3], l[4], l[5]));
    let len = di.length();
    let mut axes = known.to_vec();
    if len > 1e-6 {
        let a = di / len;
        axes.push((mid + a.cross(mo / len) * size, a));
    }
    let (a, second) = spread(facets.iter().fold(Vec3::ZERO, |a, b| a + b.1) / k2);
    if second > 1e-7
        && let Some((c, _)) = center(a)
    {
        axes.push((c, a));
        // Cone: the planes of all facets meet in its tip.
        let mut m = vec![vec![0.0; 4]; 3];
        for (p, n) in facets {
            for i in 0..3 {
                for j in 0..3 {
                    m[i][j] += n[i] * n[j];
                }
                m[i][3] += n[i] * (*p - mid).dot(*n);
            }
        }
        if let Some(x) = solve(&mut m) {
            let apex = mid + vec3(x[0], x[1], x[2]);
            let lean = facets.iter().map(|f| f.1.dot(a)).sum::<f64>() / k2;
            let w = libm::asin(lean.abs().clamp(0.0, 1.0));
            if w > 1e-3 && w < 1.55 {
                out.push(Surface::Cone { apex, axis: if (mid - apex).dot(a) > 0.0 { a } else { -a }, half_angle: w });
            }
        }
    }
    // An axis of a neighbor either fits quite well at once or not at all; only those of the first kind are worth refining.
    let close = |s: &Surface| {
        let off = points.iter().map(|p| s.distance(p.0).powi(2)).sum::<f64>() / k;
        off < (0.03 * size).powi(2)
    };
    for (i, (o, a)) in axes.into_iter().enumerate() {
        let start = out.len();
        let flat: Vec<(f64, f64, f64, f64)> = points
            .iter()
            .map(|(p, n)| {
                let d = *p - o;
                let h = d.dot(a);
                let out = d - a * h;
                (out.length(), h, n.dot(out.unit()), n.dot(a))
            })
            .collect();
        // Cone: radius as a straight function of height.
        let (mr, mh) = flat.iter().fold((0.0, 0.0), |s, x| (s.0 + x.0 / k, s.1 + x.1 / k));
        let (hh, rh) = flat.iter().fold((0.0, 0.0), |s, x| (s.0 + (x.1 - mh).powi(2), s.1 + (x.1 - mh) * (x.0 - mr)));
        if hh > 1e-12 * size * size {
            let w = libm::atan(rh / hh);
            if w.abs() > 1e-3 && w.abs() < 1.55 {
                let apex = o + a * (mh - mr / libm::tan(w));
                out.push(Surface::Cone { apex, axis: if w > 0.0 { a } else { -a }, half_angle: w.abs() });
            }
        }
        // Torus: the profile is a circle; (r, h) - t (nr, nh) = middle.
        let (mr, mh, nr, nh) =
            flat.iter().fold((0.0, 0.0, 0.0, 0.0), |s, x| (s.0 + x.0 / k, s.1 + x.1 / k, s.2 + x.2 / k, s.3 + x.3 / k));
        let (mut up, mut down) = (0.0, 0.0);
        for x in &flat {
            up += (x.0 - mr) * (x.2 - nr) + (x.1 - mh) * (x.3 - nh);
            down += (x.2 - nr).powi(2) + (x.3 - nh).powi(2);
        }
        if down > 1e-7 * k {
            let t = up / down;
            let (r, h) = (mr - t * nr, mh - t * nh);
            if r > 0.0 {
                out.push(Surface::Torus { center: o + a * h, axis: a, major: r, minor: t.abs() });
            }
        }
        if i < known.len() {
            let mut n = 0;
            out.retain(|s| {
                n += 1;
                n <= start || close(s)
            });
        }
    }
    out.retain(Surface::is_finite);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    /// The slopes against small steps.
    #[test]
    fn slopes_are_right() {
        let mut r = crate::rng::Rng::new(3);
        let dir = |r: &mut crate::rng::Rng| vec3(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0)).unit();
        for k in 0..400 {
            let a = dir(&mut r);
            let u = a.any_normal();
            let shape = [Shape::Cylinder, Shape::Cone, Shape::Sphere, Shape::Torus][k % 4];
            let m = Model { shape, o: dir(&mut r) * 3.0, a, u, v: a.cross(u), size: 4.0 };
            let x: Vec<f64> = match shape {
                Shape::Sphere => vec![0.2, -0.3, 0.1, 2.0],
                Shape::Cylinder => vec![0.3, -0.2, 0.1, 0.4, 2.0],
                Shape::Cone => vec![0.3, -0.2, 0.1, 0.4, 2.0, 1.7],
                Shape::Torus => vec![0.3, -0.2, 0.1, 0.4, 5.0, 1.3, 0.6],
            };
            let p = dir(&mut r) * r.range(2.0, 6.0);
            let (f, g) = m.ready(&x).slopes(p, &m.moves(&x));
            assert!((f - m.ready(&x).off(p)).abs() < 1e-12);
            for i in 0..x.len() {
                let (mut y, mut z) = (x.clone(), x.clone());
                y[i] += 1e-6;
                z[i] -= 1e-6;
                let want = (m.ready(&y).off(p) - m.ready(&z).off(p)) / 2e-6;
                assert!((g[i] - want).abs() < 1e-7, "{shape:?} number {i}: {} instead of {want}", g[i]);
            }
        }
    }

    #[test]
    fn exact_corners_give_exact_numbers() {
        let mut r = Rng::new(41);
        let mut good = 0;
        for k in 0..400 {
            let o = vec3(r.range(-50.0, 50.0), r.range(-50.0, 50.0), 3.0);
            let a = vec3(r.range(-1.0, 1.0), r.range(-1.0, 1.0), 1.0).unit();
            let s = match k % 4 {
                0 => Surface::Cylinder { origin: o, axis: a, radius: r.range(1.0, 9.0) },
                1 => Surface::Cone { apex: o, axis: a, half_angle: r.range(0.1, 1.2) },
                2 => Surface::Sphere { center: o, radius: r.range(1.0, 9.0) },
                _ => Surface::Torus { center: o, axis: a, major: 9.0, minor: r.range(1.0, 4.0) },
            };
            // A patch of the surface with slightly wrong normals.
            let at = s.project(o + vec3(r.range(-9.0, 9.0), r.range(-9.0, 9.0), r.range(2.0, 9.0))).unwrap();
            let mut p: Vec<(Vec3, Vec3)> = Vec::new();
            for _ in 0..40 {
                let q = s.project(at + vec3(r.range(-2.0, 2.0), r.range(-2.0, 2.0), r.range(-2.0, 2.0)));
                if let Some(q) = q
                    && let Some(n) = s.normal_at(q)
                {
                    p.push((q, (n + vec3(r.range(-0.02, 0.02), r.range(-0.02, 0.02), 0.0)).unit()));
                }
            }
            let points: Vec<Vec3> = p.iter().map(|x| x.0).collect();
            let facets: Vec<(Vec3, Vec3)> = p.iter().map(|x| (x.0, s.normal_at(x.0).unwrap())).collect();
            let best = guesses(&p, &facets, &[])
                .iter()
                .filter(|g| g.kind() == s.kind())
                .filter_map(|g| refine(g, &points, 1e-7))
                .map(|g| points.iter().map(|&p| g.distance(p)).fold(0.0, f64::max))
                .fold(f64::INFINITY, f64::min);
            good += (best < 1e-7) as usize;
        }
        // Small patches with wrong normals do not always tell the shape; a finder has many places to start from.
        assert!(good > 372, "{good} of 400");
    }
}
