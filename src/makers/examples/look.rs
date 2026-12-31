//! Draws what a maker makes, without the engine: a plain picture to check a shape with.
//! usage: cargo run --release --example look -- OUT.png MAKER [key=value]... [picture=FILE]     (without a picture: the maker's sample)
use makers::{Ask, Printer, form::Values, maker, picture::Picture};
use solidkit::Job;

const W: usize = 900;
const H: usize = 700;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let m = maker(&a[1]).expect("a maker");
    let mut v = Values::new(m.fields);
    let mut picture = m.sample.map(|f| f());
    for x in &a[2..] {
        let (k, t) = x.split_once('=').expect("key=value");
        if k == "picture" { picture = Some(Picture::open(&std::fs::read(t).unwrap()).unwrap()) } else { v.set(k, t).unwrap_or_else(|e| panic!("{k}: {e:?}")) }
    }
    let made = (m.make)(&Ask { values: &v, picture: picture.as_ref(), crop: [0.0, 0.0, 1.0, 1.0], letters: None, printer: Printer::default(), job: &Job::new() }).unwrap_or_else(|e| panic!("{e:?}"));
    // from the front, a little from the right and from above
    let (s, c, t, u) = (0.42f32.sin(), 0.42f32.cos(), 0.85f32.sin(), 0.85f32.cos());
    let turn = |p: [f32; 3]| { let (x, y) = (p[0] * c + p[1] * s, -p[0] * s + p[1] * c); [x, y * t + p[2] * u, y * u - p[2] * t] };
    let all: Vec<[f32; 3]> = made.parts.iter().flat_map(|p| p.mesh.pos.iter().map(|q| turn(*q))).collect();
    let end = |i: usize, most: bool| all.iter().map(|p| p[i]).fold(if most { f32::MIN } else { f32::MAX }, if most { f32::max } else { f32::min });
    let (x0, x1, y0, y1) = (end(0, false), end(0, true), end(1, false), end(1, true));
    let k = ((W as f32 - 60.0) / (x1 - x0)).min((H as f32 - 60.0) / (y1 - y0));
    let on = |p: [f32; 3]| { let q = turn(p); [(q[0] - (x0 + x1) / 2.0) * k + W as f32 / 2.0, H as f32 / 2.0 - (q[1] - (y0 + y1) / 2.0) * k, q[2]] };
    let (mut rgba, mut deep) = ([236u8, 238, 240, 255].repeat(W * H), vec![f32::MAX; W * H]);
    for p in &made.parts {
        let color = p.color.unwrap_or([246, 200, 60]);
        for tri in &p.mesh.tri {
            let q = tri.map(|c| p.mesh.pos[c as usize]);
            let d = |a: usize, b: usize| -> [f32; 3] { std::array::from_fn(|i| q[b][i] - q[a][i]) };
            let (e, f) = (d(0, 1), d(0, 2));
            let n = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
            let l = n.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-12);
            let light = 0.42 + 0.58 * ((n[0] * -0.35 + n[1] * -0.45 + n[2] * 0.82) / l).max(0.0);
            let [a, b, c] = q.map(on);
            let side = |a: [f32; 3], b: [f32; 3], x: f32, y: f32| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
            let area = side(a, b, c[0], c[1]);
            if area.abs() < 1e-9 { continue }
            let range = |i: usize, most: usize| { let v = [a[i], b[i], c[i]]; (v.iter().copied().fold(f32::MAX, f32::min).floor().max(0.0) as usize, (v.iter().copied().fold(0.0, f32::max).ceil() as usize).min(most - 1)) };
            let ((l0, l1), (m0, m1)) = (range(0, W), range(1, H));
            for y in m0..=m1 { for x in l0..=l1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let (u, v, w) = (side(b, c, px, py) / area, side(c, a, px, py) / area, side(a, b, px, py) / area);
                if u < 0.0 || v < 0.0 || w < 0.0 { continue }
                let z = u * a[2] + v * b[2] + w * c[2];
                let i = y * W + x;
                if z < deep[i] { deep[i] = z; for j in 0..3 { rgba[4 * i + j] = (f32::from(color[j]) * light).min(255.0) as u8 } }
            } }
        }
    }
    std::fs::write(&a[0], Picture { w: W, h: H, rgba, came: (W as u32, H as u32) }.small_png(W)).unwrap();
}
