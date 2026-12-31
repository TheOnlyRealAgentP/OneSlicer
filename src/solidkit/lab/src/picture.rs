//! A picture of a solid with every face in a color of its own, free forms in gray: to see what was recognized.

use solidkit::open::{OpenOptions, file_bytes};
use solidkit::{Job, Kind, Solid, Vec3, vec3};

pub fn draw(file: &str, out: &str, wide: usize) {
    let o = file_bytes(&std::fs::read(file).unwrap(), &OpenOptions::default(), &Job::new()).unwrap();
    draw_solid(&o.solid, out, wide);
}

pub fn draw_solid(s: &Solid, out: &str, wide: usize) {
    let views = [vec3(-1.0, -1.6, 0.9), vec3(1.2, 1.3, 1.1), vec3(1.0, -0.4, 0.25), vec3(-0.6, 0.5, -1.4)];
    let mut rgb = vec![250u8; wide * 2 * wide * 2 * 3];
    let half = s.bounds().size().length() * 0.42;
    for (n, toward) in views.iter().map(|v| v.unit()).enumerate() {
        let right = Vec3::Z.cross(toward).unit();
        let up = toward.cross(right);
        let mut depth = vec![f64::NEG_INFINITY; wide * wide];
        for (t, v) in s.triangles().iter().enumerate() {
            let c = v.map(|v| s.positions()[v as usize] - s.bounds().center());
            let normal = (c[1] - c[0]).cross(c[2] - c[0]).unit();
            if normal.dot(toward) <= 0.0 {
                continue;
            }
            let f = s.face_of_triangle()[t];
            let light = 0.45 + 0.55 * normal.dot((toward + up * 0.6 - right * 0.4).unit()).max(0.0);
            let h = f.wrapping_mul(2_654_435_761);
            let base = match s.faces()[f as usize].surface.kind() {
                Kind::Free => [170.0, 170.0, 170.0],
                _ => [90.0 + (h & 127) as f64, 90.0 + (h >> 8 & 127) as f64, 90.0 + (h >> 16 & 127) as f64],
            };
            let p = c.map(|p| {
                let k = wide as f64 * 0.5 / half;
                (wide as f64 * 0.5 + p.dot(right) * k, wide as f64 * 0.5 - p.dot(up) * k, p.dot(toward))
            });
            let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
            let lim = |f: fn(f64, f64) -> f64, i: usize| {
                let g = |q: (f64, f64, f64)| if i == 0 { q.0 } else { q.1 };
                f(f(g(p[0]), g(p[1])), g(p[2])).clamp(0.0, wide as f64 - 1.0) as usize
            };
            for y in lim(f64::min, 1)..=lim(f64::max, 1) {
                for x in lim(f64::min, 0)..=lim(f64::max, 0) {
                    let q = (x as f64 + 0.5, y as f64 + 0.5);
                    let w = [0, 1, 2].map(|i| {
                        let (a, b) = (p[(i + 1) % 3], p[(i + 2) % 3]);
                        ((b.0 - a.0) * (q.1 - a.1) - (q.0 - a.0) * (b.1 - a.1)) / area
                    });
                    if w.iter().any(|w| *w < 0.0) {
                        continue;
                    }
                    let z = w[0] * p[0].2 + w[1] * p[1].2 + w[2] * p[2].2;
                    if z > depth[y * wide + x] {
                        depth[y * wide + x] = z;
                        let i = ((y + n / 2 * wide) * wide * 2 + x + n % 2 * wide) * 3;
                        (0..3).for_each(|k| rgb[i + k] = (base[k] * light) as u8);
                    }
                }
            }
        }
    }
    let mut b = format!("P6 {} {} 255\n", wide * 2, wide * 2).into_bytes();
    b.extend(rgb);
    std::fs::write(out, b).unwrap();
}
