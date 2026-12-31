//! A picture to try the makers with: mountains one behind the other, a low sun, a lake and firs. It is computed, so that it belongs to nobody and takes no
//! room in a download.
use crate::picture::Picture;
use std::f64::consts::TAU;

/// The same number for the same place, between 0 and 1.
fn chance(n: i64) -> f64 {
    let mut x = (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 32;
    (x % 100_000) as f64 / 100_000.0
}
/// A line of hills: waves of halved length and height on each other.
fn hills(x: f64, seed: i64, waves: f64) -> f64 {
    let (mut h, mut size, mut f) = (0.0, 0.5, waves);
    for k in 0..7 {
        let (p, i) = (x * f, (x * f).floor());
        let t = p - i;
        let (a, b) = (chance(seed * 1000 + k * 77_777 + i as i64), chance(seed * 1000 + k * 77_777 + i as i64 + 1));
        h += size * (a + (b - a) * t * t * (3.0 - 2.0 * t));
        (size, f) = (size * 0.5, f * 2.03);
    }
    h
}
fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0))
}

/// How the hills run, for so many places from left to right: computed once, for they take the time.
const PLACES: usize = 4096;
struct View {
    /// the tops of the four chains, the far one first
    tops: [Vec<f64>; 4],
    snow: Vec<f64>,
    /// where the firs stand: the middle, how tall, the foot
    firs: Vec<(f64, f64, f64)>,
}
impl View {
    fn new() -> View {
        let all = |f: &dyn Fn(f64) -> f64| (0..PLACES).map(|i| f(i as f64 / PLACES as f64)).collect::<Vec<f64>>();
        let chain = |k: i64, at: f64, high: f64| all(&|x| at + 0.10 - high * (hills(x, 11 + k * 7, 2.2 + k as f64) - 0.32));
        View {
            tops: [chain(0, 0.40, 0.34), chain(1, 0.50, 0.30), chain(2, 0.58, 0.24), chain(3, 0.66, 0.16)],
            snow: all(&|x| 0.05 + 0.04 * hills(x, 91, 34.0)),
            firs: (0..24).map(|k| {
                let at = chance(500 + k) * 1.06 - 0.03;
                (if (0.30..0.78).contains(&at) { at * 0.3 } else { at }, 0.16 + 0.24 * chance(900 + k), 0.985 + 0.02 * chance(700 + k))
            }).collect(),
        }
    }
    fn color(&self, x: f64, y: f64) -> [f64; 3] {
        const SHORE: f64 = 0.74;
        let water = y > SHORE;
        // the lake shows what is above it, a little pressed together and with waves
        let (x, y) = if water { (x + 0.006 * (y * 260.0).sin() * (y - SHORE) * 8.0, SHORE - (y - SHORE) * 1.6) } else { (x, y) };
        let sun = (x - 0.64).hypot((y - 0.36) * 0.75);
        let mut c = mix(mix([0.16, 0.22, 0.42], [0.98, 0.72, 0.46], y / 0.62), [1.0, 0.95, 0.78], (-(sun * 5.5).powi(2)).exp() * 0.8);
        if sun < 0.052 { c = [1.0, 0.99, 0.93] }
        let i = ((x.clamp(0.0, 1.0) * PLACES as f64) as usize).min(PLACES - 1);
        for (k, dark) in [0.60, 0.44, 0.30, 0.19].into_iter().enumerate() {
            let top = self.tops[k][i];
            if y > top {
                let far = 1.0 - k as f64 / 3.2;
                c = mix([dark * 0.55, dark * 0.68, dark], [0.96, 0.76, 0.58], far * 0.45 * ((y - top) * 4.5).min(1.0));
                if k == 0 && y - top < self.snow[i] { c = mix(c, [1.0, 0.94, 0.88], 0.75) }
            }
        }
        if water { mix(c, [0.10, 0.17, 0.28], 0.28) } else { c }
    }
    /// Firs at the shore in front.
    fn fir(&self, x: f64, y: f64) -> bool {
        self.firs.iter().any(|&(at, tall, foot)| {
            let up = (foot - y) / tall;
            (0.0..1.0).contains(&up) && (x - at).abs() < if up < 0.07 { 0.006 } else { 0.052 * (tall / 0.3) * (1.0 - up) * (0.62 + 0.38 * (1.0 - (up * 7.0).fract())) }
        }) || y > 0.955 + 0.008 * (x * 3.0 * TAU).sin()
    }
}

pub fn landscape() -> Picture {
    landscape_of(720)
}
/// The landscape, `w` points wide.
pub fn landscape_of(w: usize) -> Picture {
    let (h, view) = (w * 3 / 4, View::new());
    let mut rgba = Vec::with_capacity(w * h * 4);
    for j in 0..h { for i in 0..w {
        // two looks for each point, so that edges are soft
        let mut sum = [0.0; 3];
        for (dx, dy) in [(0.25, 0.75), (0.75, 0.25)] {
            let (x, y) = ((i as f64 + dx) / w as f64, (j as f64 + dy) / h as f64);
            let c = if view.fir(x, y) { [0.035, 0.05, 0.075] } else { view.color(x, y) };
            for k in 0..3 { sum[k] += c[k] / 2.0 }
        }
        rgba.extend(sum.map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8));
        rgba.push(255);
    } }
    Picture { w, h, rgba, came: (w as u32, h as u32) }
}

/// `n` x `n` points, each colored by what lies at its place; both ways go from -1 to 1, up is up.
fn drawn(n: usize, f: impl Fn(f64, f64) -> [u8; 3]) -> Picture {
    let mut rgba = Vec::with_capacity(n * n * 4);
    for j in 0..n { for i in 0..n {
        let mut sum = [0u32; 3];
        for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
            let c = f((i as f64 + dx) / n as f64 * 2.0 - 1.0, 1.0 - (j as f64 + dy) / n as f64 * 2.0);
            for k in 0..3 { sum[k] += u32::from(c[k]) }
        }
        rgba.extend(sum.map(|c| (c / 4) as u8));
        rgba.push(255);
    } }
    Picture { w: n, h: n, rgba, came: (n as u32, n as u32) }
}
fn oval(x: f64, y: f64, a: f64, b: f64) -> bool {
    (x / a).powi(2) + (y / b).powi(2) < 1.0
}
/// Is it within `wide` of the line from one place to the other?
fn stroke(p: (f64, f64), a: (f64, f64), b: (f64, f64), wide: f64) -> bool {
    let (d, q) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
    let t = ((q.0 * d.0 + q.1 * d.1) / (d.0 * d.0 + d.1 * d.1)).clamp(0.0, 1.0);
    (q.0 - d.0 * t).hypot(q.1 - d.1 * t) < wide
}
fn corner(p: (f64, f64), t: [(f64, f64); 3]) -> bool {
    (0..3).all(|i| { let (a, b) = (t[i], t[(i + 1) % 3]); (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0) > 0.0 })
}
/// The head of a cat, for stamps and cookie cutters.
pub fn cat() -> Picture {
    drawn(480, |x, y| {
        let m = x.abs();
        let head = oval(x, y + 0.18, 0.74, 0.62) || corner((m, y), [(0.14, 0.32), (0.65, 0.10), (0.66, 0.90)]);
        let light = corner((m, y), [(0.33, 0.36), (0.58, 0.26), (0.57, 0.66)])
            || oval(m - 0.30, y + 0.08, 0.115, 0.15)
            || corner((m, y), [(0.0, -0.45), (0.10, -0.32), (-0.10, -0.32)])
            || stroke((m, y), (0.0, -0.44), (0.0, -0.54), 0.022) || stroke((m, y), (0.0, -0.54), (0.15, -0.60), 0.022)
            || stroke((m, y), (0.30, -0.36), (0.66, -0.29), 0.018) || stroke((m, y), (0.30, -0.46), (0.62, -0.49), 0.018);
        let pupil = oval(m - 0.30, y + 0.08, 0.045, 0.11);
        if head && (!light || pupil) { [20, 20, 24] } else { [255; 3] }
    })
}
/// A round sign with mountains and a sun, for things in several colors.
pub fn badge() -> Picture {
    drawn(480, |x, y| {
        let r = x.hypot(y);
        if r > 0.94 { return [255; 3] }
        if r > 0.84 { return [18, 52, 86] }
        if r > 0.80 { return [255; 3] }
        let front = corner((x, y), [(-0.95, -0.62), (0.42, -0.62), (-0.26, 0.34)]);
        let back = corner((x, y), [(-0.35, -0.62), (1.05, -0.62), (0.34, 0.10)]);
        if front || y < -0.52 { return [18, 52, 86] }
        if back { return [46, 134, 120] }
        if oval(x - 0.30, y - 0.40, 0.19, 0.19) { return [246, 178, 32] }
        [255; 3]
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_sample_has_dark_and_light() {
        let p = super::landscape_of(320);
        assert_eq!((p.w, p.h, p.rgba.len()), (320, 240, 320 * 240 * 4));
        let at = |x: usize, y: usize| p.rgba[(y * 320 + x) * 4];
        assert!(at(205, 80) > 240 && at(60, 200) < 20 && at(200, 200) > 60);
    }
}
