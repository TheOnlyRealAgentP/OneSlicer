//! Flat triangles after ordinary cuts through fine free-form meshes.
use solidkit::Job;
use solidkit::combine::{common, cut, split_by_plane};
use solidkit::open::{OpenOptions, triangles};
use solidkit::rng::Rng;
use solidkit::vec3;

/// A wavy vase, 36 high.
pub fn vase(n: u32, rings: u32) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let ring = |z: f32, k: f32| {
        (0..n).map(move |i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let r = 20.0 + 5.0 * (3.0 * a + k).sin();
            [r * a.cos(), r * a.sin(), z]
        })
    };
    let mut c: Vec<[f32; 3]> =
        (0..=rings).flat_map(|k| ring(k as f32 * 36.0 / rings as f32, k as f32 * 2.4 / rings as f32)).collect();
    let mut t = Vec::new();
    for k in 0..rings {
        for i in 0..n {
            let (a, b) = (k * n + i, k * n + (i + 1) % n);
            t.extend([[a, b, a + n], [b, b + n, a + n]]);
        }
    }
    c.extend([[0.0, 0.0, 0.0], [0.0, 0.0, 36.0]]);
    let last = (rings + 1) * n;
    for i in 0..n {
        let j = (i + 1) % n;
        t.extend([[last, j, i], [last + 1, rings * n + i, rings * n + j]]);
    }
    (c, t)
}

pub fn cuts(first: u64, count: u64) {
    let (mut flat, mut bad, mut parts) = (0, 0, 0);
    for seed in first..first + count {
        let mut r = Rng::new(seed);
        let (c, t) = vase(80 + r.below(300), 40 + r.below(200));
        let s = triangles(&c, &t, &OpenOptions::default(), &Job::new()).unwrap().solid;
        let n = vec3(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0)).unit();
        let (_, below) = split_by_plane(
            &solidkit::make::cuboid(solidkit::Vec3::splat(300.0), 3)
                .unwrap()
                .transformed(&solidkit::Transform::moved(solidkit::Vec3::splat(-150.0)))
                .unwrap(),
            vec3(0.0, 0.0, r.range(5.0, 30.0)),
            n,
            5,
            &Job::new(),
        )
        .unwrap();
        let (a, b) = (cut(&s, &below.solid, &Job::new()).unwrap().solid, common(&s, &below.solid, &Job::new()).unwrap().solid);
        for x in [&a, &b] {
            let k = x.check(&Job::new()).unwrap();
            parts += 1;
            flat += (k.flat > 0) as u32;
            bad += (k.crossings + k.contacts > 0) as u32;
        }
    }
    println!("{parts} parts, {flat} with flat triangles, {bad} otherwise bad");
}

pub fn vases(thick: f64, open: bool) {
    let (mut flat, mut all) = (0, 0);
    for (n, m) in [(460, 240), (380, 200), (500, 260), (500, 300), (300, 150), (420, 220), (150, 80), (211, 133), (333, 177)] {
        let (c, t) = vase(n, m);
        let s = triangles(&c, &t, &OpenOptions::default(), &Job::new()).unwrap().solid;
        let top: Vec<u32> = (0..s.faces().len() as u32).filter(|&f| open && s.faces()[f as usize].center.z > 35.9).collect();
        let h = solidkit::edit::hollow(&s, &top, thick, 7, &Job::new()).unwrap();
        let k = h.check(&Job::new()).unwrap();
        all += 1;
        flat += (!k.is_clean()) as u32;
        if !k.is_clean() {
            println!("{n}x{m}: {k:?}");
        }
    }
    println!("wall {thick}: {all} vases, {flat} not clean");
}
