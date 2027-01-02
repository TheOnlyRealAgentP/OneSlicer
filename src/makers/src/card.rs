//! The picture on the card of a maker, drawn from what it made: seen from the front, the right and above, on a ground with lines, like the pictures of
//! the useful objects. Where the filament changes at heights, each height has its color.
use crate::Made;

const W: usize = 320;
const H: usize = 240;
/// Drawn this many times as large and then made small, for smooth edges.
const OVER: usize = 3;
const GROUND: [u8; 3] = [0x42, 0x45, 0x45];
const LINE: [u8; 3] = [0x5A, 0x5E, 0x5E];
const PLAIN: [u8; 3] = [0xEC, 0xC6, 0x00];

type P = [f64; 3];
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(a: P) -> P {
    let l = dot(a, a).sqrt().max(1e-12);
    a.map(|v| v / l)
}

/// A PNG of 320 x 240. `first`: the color below the first change of filament, for one that has changes.
pub fn card(made: &Made, first: Option<[u8; 3]>) -> Vec<u8> {
    let (towards, right, up) = (unit([-1.0, -1.0, 1.15]), unit([1.0, -1.0, 0.0]), unit([1.15, 1.15, 2.0]));
    let light = unit([-0.25, -0.65, 0.72]);
    let flat = |p: P| (dot(p, right), dot(p, up), dot(p, towards));
    let corners = || made.parts.iter().flat_map(|p| p.mesh.pos.iter().map(|q| q.map(f64::from)));
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in corners() {
        let (x, y, _) = flat(p);
        (low, high) = ([low[0].min(x), low[1].min(y)], [high[0].max(x), high[1].max(y)]);
    }
    if low[0] > high[0] { (low, high) = ([-1.0, -1.0], [1.0, 1.0]) }
    let (w, h) = (W * OVER, H * OVER);
    let scale = (0.82 * w as f64 / (high[0] - low[0]).max(1e-6)).min(0.82 * h as f64 / (high[1] - low[1]).max(1e-6));
    let middle = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
    let place = |p: P| { let (x, y, d) = flat(p); ((x - middle[0]) * scale + w as f64 / 2.0, h as f64 / 2.0 - (y - middle[1]) * scale, d) };
    let mut color = vec![GROUND; w * h];
    let mut depth = vec![f64::MIN; w * h];
    // the lines on the ground, some six across the card
    let across = w as f64 / scale;
    let step = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0].into_iter().find(|s| across / s <= 9.0).unwrap_or(500.0);
    let centre = corners().fold(([0.0, 0.0], 0.0), |(s, n), p| ([s[0] + p[0], s[1] + p[1]], n + 1.0));
    let centre = [centre.0[0] / f64::max(centre.1, 1.0), centre.0[1] / f64::max(centre.1, 1.0)].map(|v: f64| (v / step).round() * step);
    let reach = (across / step).ceil() as i32 + 2;
    for k in -reach..=reach {
        for turned in [false, true] {
            let at = |t: f64| { let (a, b) = (f64::from(k) * step, t * f64::from(reach) * step); if turned { [centre[0] + b, centre[1] + a, 0.0] } else { [centre[0] + a, centre[1] + b, 0.0] } };
            let (a, b) = (place(at(-1.0)), place(at(1.0)));
            let long = ((b.0 - a.0).hypot(b.1 - a.1)).ceil() as usize;
            for i in 0..=long {
                let t = i as f64 / long.max(1) as f64;
                let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                for d in 0..OVER - 1 { let (x, y) = (x as isize, y as isize + d as isize); if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h { color[y as usize * w + x as usize] = LINE } }
            }
        }
    }
    for part in &made.parts {
        let base = part.color.or(first).unwrap_or(PLAIN);
        for t in &part.mesh.tri {
            let p: [P; 3] = t.map(|c| part.mesh.pos[c as usize].map(f64::from));
            let (a, b) = ([p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]], [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]]);
            let n = unit([a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]);
            if dot(n, towards) <= 0.0 { continue }
            let lit = 0.46 + 0.5 * dot(n, light).max(0.0);
            let s = p.map(place);
            let area = (s[1].0 - s[0].0) * (s[2].1 - s[0].1) - (s[2].0 - s[0].0) * (s[1].1 - s[0].1);
            if area.abs() < 1e-9 { continue }
            let (x0, x1) = (s.iter().map(|q| q.0).fold(f64::MAX, f64::min), s.iter().map(|q| q.0).fold(f64::MIN, f64::max));
            let (y0, y1) = (s.iter().map(|q| q.1).fold(f64::MAX, f64::min), s.iter().map(|q| q.1).fold(f64::MIN, f64::max));
            for y in (y0.max(0.0) as usize)..=(y1.max(0.0) as usize).min(h - 1) {
                for x in (x0.max(0.0) as usize)..=(x1.max(0.0) as usize).min(w - 1) {
                    let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                    let share = |i: usize, j: usize| ((s[i].0 - px) * (s[j].1 - py) - (s[j].0 - px) * (s[i].1 - py)) / area;
                    let (u, v, o) = (share(1, 2), share(2, 0), share(0, 1));
                    if u < -1e-9 || v < -1e-9 || o < -1e-9 { continue }
                    let d = u * s[0].2 + v * s[1].2 + o * s[2].2;
                    if d <= depth[y * w + x] { continue }
                    depth[y * w + x] = d;
                    // what is seen at this height is the filament of the layer that ends there
                    let z = u * p[0][2] + v * p[1][2] + o * p[2][2];
                    let own = made.changes.iter().rev().find(|c| z > c.0 + 1e-3).map_or(base, |c| c.1);
                    color[y * w + x] = own.map(|c| (f64::from(c) * lit).min(255.0) as u8);
                }
            }
        }
    }
    let mut small = Vec::with_capacity(W * H * 3);
    for y in 0..H {
        for x in 0..W {
            let mut sum = [0u32; 3];
            for j in 0..OVER { for i in 0..OVER { let c = color[(y * OVER + j) * w + x * OVER + i]; for k in 0..3 { sum[k] += u32::from(c[k]) } } }
            small.extend(sum.map(|s| (s / (OVER * OVER) as u32) as u8));
        }
    }
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, W as u32, H as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    // (writing into memory: nothing can fail that would leave a picture)
    if e.write_header().and_then(|mut w| w.write_image_data(&small)).is_err() { return Vec::new() }
    out
}
