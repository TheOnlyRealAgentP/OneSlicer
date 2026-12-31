use solidkit::{Job, combine, make::{self, Detail, Hole}, vec3};
use std::time::Instant;
fn main() {
    let j = Job::new();
    let h = Hole { radius: 2.25, depth: 21.0, tip_angle: 0.0, countersink: None, counterbore: None };
    for n in [20usize, 60] {
        let make_plate = |z: f64| make::cuboid(vec3(140.0, 60.0, z), 1).unwrap().moved(vec3(-70.0, -30.0, 0.0)).unwrap();
        let tools: Vec<_> = (0..n).map(|k| make::hole(&h, 0.5, Detail::NORMAL, 2 + k as u32, &j).unwrap().moved(vec3(-60.0 + 6.0 * (k % 20) as f64, -20.0 + 20.0 * (k / 20) as f64, 20.0)).unwrap()).collect();
        let mut times = [Vec::new(), Vec::new(), Vec::new()];
        for r in 0..15 {
            let p = make_plate(20.0 + 0.01 * r as f64);
            let t = Instant::now();
            let mut a = p.clone();
            for x in &tools { a = combine::cut(&a, x, &j).unwrap().solid }
            times[0].push(t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now();
            let b = combine::cut_all(&p, &tools, &j).unwrap().solid;
            times[1].push(t.elapsed().as_secs_f64() * 1e3);
            let t = Instant::now();
            for _ in 0..n { std::hint::black_box(make::hole(&h, 0.5, Detail::NORMAL, 2, &j).unwrap()); }
            times[2].push(t.elapsed().as_secs_f64() * 1e3);
            assert!((a.volume() - b.volume()).abs() < 1e-3);
        }
        for t in &mut times { t.sort_by(f64::total_cmp) }
        println!("{n} holes: one after the other {:.1} ms, together {:.1} ms, making the cutters {:.1} ms", times[0][7], times[1][7], times[2][7]);
    }
}
