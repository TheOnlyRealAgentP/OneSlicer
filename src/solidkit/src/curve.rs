//! Curves in the plane: the pieces of an outline.

use crate::geom::{Vec2, vec2};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve2 {
    Line {
        a: Vec2,
        b: Vec2,
    },
    /// From `start` radians, turning by `sweep` (positive: counter-clockwise).
    Arc {
        center: Vec2,
        radius: f64,
        start: f64,
        sweep: f64,
    },
    Quad {
        a: Vec2,
        c: Vec2,
        b: Vec2,
    },
    Cubic {
        a: Vec2,
        c1: Vec2,
        c2: Vec2,
        b: Vec2,
    },
}

impl Curve2 {
    /// The arc from `a` to `b` with this bulge: the tangent of a quarter of its angle, positive when it turns left
    /// (as in DXF files; 1 is half a circle). A bulge of nearly nothing gives a line.
    pub fn arc(a: Vec2, b: Vec2, bulge: f64) -> Curve2 {
        let chord = b - a;
        let l = chord.length();
        // Height of the arc over the chord.
        if !(bulge.abs() * l > 1e-12 * (a.length() + b.length() + l)) {
            return Curve2::Line { a, b };
        }
        let sweep = 4.0 * libm::atan(bulge);
        let radius = l * (1.0 + bulge * bulge) / (4.0 * bulge.abs());
        let center = (a + b) * 0.5 + chord.left() * ((1.0 - bulge * bulge) / (4.0 * bulge));
        let start = libm::atan2(a.y - center.y, a.x - center.x);
        Curve2::Arc { center, radius, start, sweep }
    }

    pub fn at(&self, t: f64) -> Vec2 {
        match *self {
            Curve2::Line { a, b } => a.lerp(b, t),
            Curve2::Arc { center, radius, start, sweep } => {
                let w = start + sweep * t;
                center + vec2(libm::cos(w), libm::sin(w)) * radius
            }
            Curve2::Quad { a, c, b } => a.lerp(c, t).lerp(c.lerp(b, t), t),
            Curve2::Cubic { a, c1, c2, b } => {
                let (p, q, r) = (a.lerp(c1, t), c1.lerp(c2, t), c2.lerp(b, t));
                p.lerp(q, t).lerp(q.lerp(r, t), t)
            }
        }
    }

    /// Speed: derivative with respect to t.
    pub fn speed(&self, t: f64) -> Vec2 {
        match *self {
            Curve2::Line { a, b } => b - a,
            Curve2::Arc { radius, start, sweep, .. } => {
                let w = start + sweep * t;
                vec2(-libm::sin(w), libm::cos(w)) * (radius * sweep)
            }
            Curve2::Quad { a, c, b } => (c - a).lerp(b - c, t) * 2.0,
            Curve2::Cubic { a, c1, c2, b } => (c1 - a).lerp(c2 - c1, t).lerp((c2 - c1).lerp(b - c2, t), t) * 3.0,
        }
    }

    fn turn(&self, t: f64) -> Vec2 {
        match *self {
            Curve2::Line { .. } => Vec2::ZERO,
            Curve2::Arc { center, sweep, .. } => (self.at(t) - center) * (-sweep * sweep),
            Curve2::Quad { a, c, b } => ((b - c) - (c - a)) * 2.0,
            Curve2::Cubic { a, c1, c2, b } => ((c2 - c1) - (c1 - a)).lerp((b - c2) - (c2 - c1), t) * 6.0,
        }
    }

    /// The parameter (0 to 1) of the point closest to `p`.
    pub fn closest(&self, p: Vec2) -> f64 {
        match *self {
            Curve2::Line { a, b } => {
                let d = b - a;
                if d.length2() > 0.0 { ((p - a).dot(d) / d.length2()).clamp(0.0, 1.0) } else { 0.0 }
            }
            Curve2::Arc { center, start, sweep, .. } => {
                let d = p - center;
                let mut w = (libm::atan2(d.y, d.x) - start) / sweep.signum();
                w = w.rem_euclid(2.0 * PI);
                let s = sweep.abs();
                if w <= s {
                    w / s
                } else if w - s < 2.0 * PI - w {
                    1.0
                } else {
                    0.0
                }
            }
            _ => {
                // Every dip of the distance between samples can hold the closest point.
                let n = 24;
                let far = |t: f64| (self.at(t) - p).length2();
                let d: Vec<f64> = (0..=n).map(|i| far(i as f64 / n as f64)).collect();
                let mut best = (f64::INFINITY, 0.0);
                for i in 0..=n {
                    if (i > 0 && d[i - 1] < d[i]) || (i < n && d[i + 1] < d[i]) {
                        continue;
                    }
                    let mut t = i as f64 / n as f64;
                    for _ in 0..12 {
                        let (d, v, a) = (self.at(t) - p, self.speed(t), self.turn(t));
                        let slope = d.dot(v);
                        let bend = v.length2() + d.dot(a);
                        let step = if bend > 1e-300 { slope / bend } else { slope.signum() * 1e-3 };
                        let next = (t - step.clamp(-0.04, 0.04)).clamp(0.0, 1.0);
                        if (next - t).abs() < 1e-15 {
                            break;
                        }
                        t = next;
                    }
                    for (d, t) in [(far(t), t), (d[i], i as f64 / n as f64)] {
                        if d < best.0 {
                            best = (d, t);
                        }
                    }
                }
                best.1
            }
        }
    }

    /// Parameters at which to put corners so that no piece is further than `height` from the curve and none turns by
    /// more than `angle` degrees. Always starts with 0 and ends with 1.
    pub fn steps(&self, height: f64, angle: f64, most: usize) -> Vec<f64> {
        let n = match *self {
            Curve2::Line { .. } => return vec![0.0, 1.0],
            Curve2::Arc { radius, sweep, .. } => arc_steps(radius, sweep, height, angle).min(most.max(1)),
            _ => return self.adaptive(height, angle, most),
        };
        (0..=n).map(|i| i as f64 / n as f64).collect()
    }

    fn adaptive(&self, height: f64, angle: f64, most: usize) -> Vec<f64> {
        let cos = libm::cos(angle.clamp(0.1, 90.0).to_radians());
        let mut out = vec![0.0];
        // Halving keeps the points independent of the direction the curve is drawn in.
        let mut stack = vec![(0.0, 1.0, 0)];
        while let Some((t0, t1, depth)) = stack.pop() {
            let (a, b) = (self.at(t0), self.at(t1));
            let ab = b - a;
            let l = ab.length();
            let off = |t: f64| {
                let d = self.at(t) - a;
                if l > 1e-12 { (d.cross(ab) / l).abs() } else { d.length() }
            };
            let dir = |t: f64| {
                let v = self.speed(t);
                // At a cusp or with doubled end points the speed is zero: look a bit further.
                if v.length() > 1e-9 { v.unit() } else { self.speed(t + (0.5 - t) * 1e-4).unit() }
            };
            let far = [0.25, 0.5, 0.75].iter().any(|&u| off(t0 + (t1 - t0) * u) > height);
            let m = dir((t0 + t1) * 0.5);
            let bent = dir(t0).dot(m) < cos || m.dot(dir(t1)) < cos;
            // Tiny pieces are never split because of the angle alone.
            let big = l > height * 0.5 || depth < 1;
            if depth < 16 && out.len() + stack.len() < most && (far || (bent && big)) {
                let m = (t0 + t1) * 0.5;
                stack.push((m, t1, depth + 1));
                stack.push((t0, m, depth + 1));
            } else {
                out.push(t1);
            }
        }
        out
    }

    pub fn reversed(&self) -> Curve2 {
        match *self {
            Curve2::Line { a, b } => Curve2::Line { a: b, b: a },
            Curve2::Arc { center, radius, start, sweep } => Curve2::Arc { center, radius, start: start + sweep, sweep: -sweep },
            Curve2::Quad { a, c, b } => Curve2::Quad { a: b, c, b: a },
            Curve2::Cubic { a, c1, c2, b } => Curve2::Cubic { a: b, c1: c2, c2: c1, b: a },
        }
    }
}

/// Number of equal pieces for an arc. Full circles get a multiple of 4, so that they reach their full size along x and y.
pub fn arc_steps(radius: f64, sweep: f64, height: f64, angle: f64) -> usize {
    let s = sweep.abs();
    let by_angle = angle.clamp(0.1, 120.0).to_radians();
    let h = (height / radius.abs().max(1e-300)).clamp(1e-9, 1.0);
    let by_height = 2.0 * libm::acos(1.0 - h);
    let n = libm::ceil(s / by_angle.min(by_height) - 1e-9).max(1.0) as usize;
    let quarters = (s / (PI / 2.0)).round();
    if quarters >= 1.0 && (s - quarters * PI / 2.0).abs() < 1e-9 { n.next_multiple_of(quarters as usize) } else { n }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bulge_gives_the_right_arc() {
        for (b, len) in [(1.0, PI), (-1.0, PI), (0.41421356237309503, PI / 2.0), (2.4142135623730950, 3.0 * PI / 2.0)] {
            let (p, q) = (vec2(1.0, 2.0), vec2(4.0, -3.0));
            let c = Curve2::arc(p, q, b);
            assert!((c.at(0.0) - p).length() < 1e-12 && (c.at(1.0) - q).length() < 1e-12, "{b}");
            let Curve2::Arc { sweep, radius, .. } = c else { panic!() };
            assert!((sweep.abs() - len).abs() < 1e-12 && sweep.signum() == b.signum());
            assert!(((q - p).length() - 2.0 * radius * (len / 2.0).sin()).abs() < 1e-12);
        }
        assert!(matches!(Curve2::arc(vec2(0.0, 0.0), vec2(1.0, 0.0), 1e-15), Curve2::Line { .. }));
    }

    #[test]
    fn closest_beats_sampling() {
        let curves = [
            Curve2::arc(vec2(0.0, 0.0), vec2(2.0, 1.0), 0.7),
            Curve2::arc(vec2(0.0, 0.0), vec2(2.0, 1.0), -3.0),
            Curve2::Quad { a: vec2(0.0, 0.0), c: vec2(3.0, 4.0), b: vec2(5.0, 0.0) },
            Curve2::Cubic { a: vec2(0.0, 0.0), c1: vec2(6.0, 4.0), c2: vec2(-2.0, 4.0), b: vec2(4.0, 0.0) },
        ];
        for c in &curves {
            for i in 0..100 {
                let p = vec2((i % 10) as f64 * 0.7 - 1.0, (i / 10) as f64 * 0.6 - 1.0);
                let d = (c.at(c.closest(p)) - p).length();
                let s = (0..=2000).map(|k| (c.at(k as f64 / 2000.0) - p).length()).fold(f64::INFINITY, f64::min);
                assert!(d <= s + 1e-6, "{c:?} {p:?}: {d} {s}");
            }
        }
    }

    #[test]
    fn steps_keep_the_height() {
        let curves = [
            Curve2::arc(vec2(0.0, 0.0), vec2(20.0, 1.0), 0.7),
            Curve2::Quad { a: vec2(0.0, 0.0), c: vec2(30.0, 40.0), b: vec2(50.0, 0.0) },
            Curve2::Cubic { a: vec2(0.0, 0.0), c1: vec2(60.0, 40.0), c2: vec2(-20.0, 40.0), b: vec2(40.0, 0.0) },
            // Doubled control points and a cusp.
            Curve2::Cubic { a: vec2(0.0, 0.0), c1: vec2(0.0, 0.0), c2: vec2(4.0, 4.0), b: vec2(4.0, 4.0) },
            Curve2::Cubic { a: vec2(0.0, 0.0), c1: vec2(4.0, 4.0), c2: vec2(0.0, 4.0), b: vec2(4.0, 0.0) },
        ];
        for c in &curves {
            for h in [0.1, 0.01, 0.001] {
                let s = c.steps(h, 30.0, 100_000);
                assert!(s[0] == 0.0 && *s.last().unwrap() == 1.0 && s.windows(2).all(|w| w[0] < w[1]));
                for w in s.windows(2) {
                    let (a, b) = (c.at(w[0]), c.at(w[1]));
                    for k in 1..20 {
                        let p = c.at(w[0] + (w[1] - w[0]) * k as f64 / 20.0);
                        let l = Curve2::Line { a, b };
                        assert!((l.at(l.closest(p)) - p).length() < h * 1.35, "{c:?} {h}");
                    }
                }
            }
        }
        assert_eq!(arc_steps(5.0, 2.0 * PI, 0.01, 12.0) % 4, 0);
    }
}
