//! Freely shaped bodies with real faces on them (bosses, holes, feet, cut flat), as STL files: to compare how two versions of this crate open them.
//! usage: mixed FOLDER [HOW MANY] [FIRST SEED]
use solidkit::make::{Detail, ball, cone, cuboid, cylinder};
use solidkit::open::{OpenOptions, Unit};
use solidkit::{Job, Solid, Transform, Vec3, combine, rng::Rng, vec3};
use std::io::Write;

/// A vase with waves, or a ball with bumps.
fn free(r: &mut Rng, n: u32, rings: u32) -> Option<Solid> {
    let (waves, high, turn) = (2.0 + f64::from(r.below(5)), 1.0 + f64::from(r.below(8)) * 0.6, f64::from(r.below(5)) * 0.8);
    let vase = r.chance(0.5);
    let at = |k: u32, i: u32| {
        let (u, a) = (f64::from(k) / f64::from(rings), f64::from(i) / f64::from(n) * std::f64::consts::TAU);
        if vase {
            let w = 20.0 + high * (waves * a + turn * u * 3.0).sin() + 3.0 * (u * 7.0).sin();
            [w * a.cos(), w * a.sin(), 50.0 * u]
        } else {
            let b = 0.05 + u * (std::f64::consts::PI - 0.1);
            let w = 24.0 + 0.4 * high * (waves * a + turn).sin() * (5.0 * b).sin() * b.sin();
            [w * b.sin() * a.cos(), w * b.sin() * a.sin(), 25.0 - w * b.cos()]
        }
        .map(|x| x as f32)
    };
    let mut c: Vec<[f32; 3]> = (0..=rings).flat_map(|k| (0..n).map(move |i| (k, i))).map(|(k, i)| at(k, i)).collect();
    let mut t = Vec::new();
    for k in 0..rings {
        for i in 0..n {
            let (a, b) = (k * n + i, k * n + (i + 1) % n);
            t.extend([[a, b, a + n], [b, b + n, a + n]]);
        }
    }
    let last = c.len() as u32;
    c.extend([[0.0, 0.0, c[0][2]], [0.0, 0.0, c[last as usize - 1][2]]]);
    for i in 0..n {
        let j = (i + 1) % n;
        t.extend([[last, j, i], [last + 1, rings * n + i, rings * n + j]]);
    }
    let o = OpenOptions { unit: Unit::Millimeter, repair: false, find_faces: false, ..OpenOptions::default() };
    solidkit::open::triangles(&c, &t, &o, &Job::new()).ok().map(|o| o.solid)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (many, first) = (a.get(1).map_or(10, |x| x.parse().unwrap()), a.get(2).map_or(1, |x| x.parse().unwrap()));
    for seed in first..first + many {
        let mut r = Rng::new(seed);
        let n = [160, 240, 400, 560][r.below(4) as usize];
        let Some(mut s) = free(&mut r, n, n / 2) else { continue };
        let mut said = String::new();
        for step in 2..2 + 2 + r.below(7) {
            let mut n = |from: u32, to: u32| f64::from(from + r.below(to - from + 1)) * 0.5;
            let angle = n(0, 720).to_radians();
            let (out, up) = (n(10, 50), n(0, 100));
            let at = vec3(out * angle.cos(), out * angle.sin(), up);
            let (kind, cut) = (n(0, 9) as u32, n(0, 2) < 1.0);
            let (tool, name) = match kind {
                0 => (cuboid(vec3(n(6, 40), n(6, 40), n(6, 40)), step), "box"),
                1 | 2 => (cylinder(n(3, 16), n(20, 120), Detail::NORMAL, step), "cylinder"),
                3 => (cone(n(6, 20), n(1, 5), n(10, 60), Detail::NORMAL, step), "cone"),
                _ => (ball(n(6, 20), Detail::NORMAL, step), "ball"),
            };
            let turn = Transform::turned(
                Vec3::ZERO,
                [Vec3::X, Vec3::Y][(n(0, 2) as usize).min(1)],
                [0.0, 90.0, 45.0][(n(0, 4) as usize).min(2)],
            );
            let tool = tool.unwrap().transformed(&turn).unwrap().moved(at).unwrap();
            let new = if cut { combine::cut(&s, &tool, &Job::new()) } else { combine::join(&s, &tool, &Job::new()) };
            if let Ok(o) = new
                && !o.solid.is_empty()
            {
                s = o.solid;
                said += &format!(" {}{name}", if cut { "-" } else { "+" })
            }
        }
        let mut f = std::io::BufWriter::new(std::fs::File::create(format!("{}/mixed-{seed:03}.stl", a[0])).unwrap());
        f.write_all(&[0; 80]).unwrap();
        f.write_all(&(s.triangles().len() as u32).to_le_bytes()).unwrap();
        for t in 0..s.triangles().len() as u32 {
            f.write_all(&[0; 12]).unwrap();
            for p in s.triangles()[t as usize].map(|v| s.positions()[v as usize]) {
                for x in [p.x, p.y, p.z] {
                    f.write_all(&(x as f32).to_le_bytes()).unwrap()
                }
            }
            f.write_all(&[0; 2]).unwrap();
        }
        println!("{seed}: {} triangles, {} faces:{said}", s.triangles().len(), s.faces().len());
    }
}
