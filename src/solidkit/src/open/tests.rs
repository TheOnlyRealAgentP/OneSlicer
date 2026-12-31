use super::arrange::skin;
use super::*;
use crate::make::{Detail, ball, cuboid};
use crate::{Solid, Transform};

fn both(a: &Solid, b: &Solid, seed: usize) -> f64 {
    let n = a.positions().len() as u32;
    let pos: Vec<Vec3> = a.positions().iter().chain(b.positions()).copied().collect();
    let tri: Vec<[u32; 3]> = a.triangles().iter().copied().chain(b.triangles().iter().map(|t| t.map(|v| v + n))).collect();
    let tol = 1e-5;
    let r = skin(&pos, &tri, &vec![0; tri.len()], &[Patch::new(0, 0, Surface::Free)], tol, tol, false, &Job::new())
        .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
    Solid::from_raw(r.raw).unwrap().volume()
}

#[test]
fn skins_of_two() {
    let j = Job::new();
    let a = cuboid(Vec3::splat(10.0), 1).unwrap();
    let t = Transform::turned(vec3(1.0, 2.0, 3.0), vec3(1.0, 2.0, 0.5), 33.0);
    let list = [
        a.moved(vec3(3.0, 4.0, 5.0)).unwrap(),
        a.moved(vec3(3.0, 0.0, 0.0)).unwrap(),
        a.moved(vec3(10.0, 0.0, 0.0)).unwrap(),
        a.moved(vec3(10.0, 5.0, 3.0)).unwrap(),
        a.transformed(&t).unwrap(),
        ball(6.0, Detail::DRAG, 1).unwrap(),
    ];
    for (i, b) in list.iter().enumerate() {
        for turn in [Transform::IDENTITY, t] {
            let (a, b) = (a.transformed(&turn).unwrap(), b.transformed(&turn).unwrap());
            let want = crate::combine::join(&a, &b, &j).unwrap().solid.volume();
            let got = both(&a, &b, i);
            assert!((got - want).abs() < 1e-3, "{i}: {got} {want}");
        }
    }
}

#[test]
fn skins_of_random_pairs() {
    let j = Job::new();
    let d = Detail { height: 0.1, angle: 30.0 };
    for seed in 0..400 {
        if std::env::var("ONLY").is_ok_and(|v| v != seed.to_string()) {
            continue;
        }
        let mut r = crate::rng::Rng::new(seed);
        let mut one = |_: u32| {
            let s = match r.below(4) {
                0 => cuboid(vec3(10.0, 8.0, 6.0), 1),
                1 => crate::make::cylinder(5.0, 7.0, d, 1),
                2 => ball(6.0, d, 1),
                _ => crate::make::ring(7.0, 2.5, d, 1),
            };
            let c = vec3(r.below(7) as f64, r.below(7) as f64, r.below(7) as f64) * if seed % 2 == 0 { 1.0 } else { 0.937 };
            s.unwrap().moved(c).unwrap()
        };
        let (a, b) = (one(0), one(1));
        let want = crate::combine::join(&a, &b, &j).unwrap().solid.volume();
        let got = both(&a, &b, seed as usize);
        assert!((got - want).abs() < 1e-3 * want, "{seed}: {got} {want}");
    }
}
