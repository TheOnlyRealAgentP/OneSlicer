//! Random parts, step by step, and what became of each: to compare two versions of this crate. usage: parts [HOW MANY] [FIRST SEED]
//! A line for each step: the part and the step, what was done, volume, area, faces, edges, and whether the check finds anything. Numbers are rounded, so that two
//! versions that only differ in the last digits give the same list.
use solidkit::edit::{Blend, blend, hollow};
use solidkit::make::{Detail, ball, cuboid, cylinder};
use solidkit::{Job, Limits, Transform, Vec3, combine, rng::Rng, vec3};
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|a| a.parse().unwrap()).collect();
    let (many, first) = (a.first().copied().unwrap_or(200), a.get(1).copied().unwrap_or(1));
    let t = Instant::now();
    for seed in first..first + many {
        let mut r = Rng::new(seed);
        // whole and half millimeters, as people type them: faces lie on each other, edges meet
        let mut n = |from: u32, to: u32| f64::from(from + r.below(to - from + 1)) * 0.5;
        let size = vec3(n(40, 160), n(40, 120), n(10, 60));
        let mut s = cuboid(size, 1).unwrap();
        let round = Detail::NORMAL;
        for step in 2..16 {
            let job = Job::with_limits(Limits { time: Some(Duration::from_secs(20)), ..Limits::default() });
            let kind = n(0, 22) as u32;
            let at = vec3(n(0, 160) - 10.0, n(0, 120) - 10.0, n(0, 60) - 5.0);
            let tool = match kind % 4 {
                0 => cuboid(vec3(n(4, 40), n(4, 40), n(4, 40)), step),
                1 | 2 => cylinder(n(2, 20), n(6, 80), round, step),
                _ => ball(n(4, 24), round, step),
            }.unwrap();
            let tool = if n(0, 6) < 1.0 { tool.transformed(&Transform::turned(Vec3::ZERO, [Vec3::X, Vec3::Y, Vec3::Z][(n(0, 4) as usize).min(2)], [90.0, 45.0, 30.0][(n(0, 4) as usize).min(2)])).unwrap() } else { tool }.moved(at).unwrap();
            let (what, new) = match kind {
                0..=4 => ("join", combine::join(&s, &tool, &job).map(|o| o.solid)),
                5..=8 => ("cut", combine::cut(&s, &tool, &job).map(|o| o.solid)),
                9 | 10 => {
                    let all: Vec<u32> = (0..s.edges().len() as u32).filter(|e| !s.edges()[*e as usize].smooth).collect();
                    if all.is_empty() { continue }
                    let some: Vec<u32> = (0..=(n(0, 6) as usize)).map(|_| all[(n(0, 2000) * 2.0) as usize % all.len()]).collect();
                    let how = if kind == 9 { Blend::Round { radius: n(1, 6) } } else { Blend::Bevel { distance: n(1, 6) } };
                    (if kind == 9 { "round" } else { "bevel" }, blend(&s, &some, &how, round, step, &job))
                }
                _ => {
                    let f = s.faces().iter().position(|f| matches!(f.surface, solidkit::Surface::Plane { normal, .. } if normal.z > 0.99)).map(|f| f as u32);
                    ("hollow", hollow(&s, &f.into_iter().collect::<Vec<_>>(), n(2, 6), step, &job))
                }
            };
            let said = match new {
                Ok(x) => { s = x; String::new() }
                Err(e) => format!("  {:?}", e.kind),
            };
            if s.is_empty() { println!("{seed}.{step} {what}: nothing left"); break }
            let c = s.check(&Job::new()).unwrap();
            println!("{seed}.{step} {what}: {:.2} mm3, {:.2} mm2, {} faces, {} edges{}{said}", s.volume(), s.area(), s.faces().len(), s.edges().len(), if c.is_clean() { String::new() } else { format!("  NOT CLEAN {} {} {} {}", c.crossings, c.contacts, c.flat, c.misplaced_shells) });
        }
    }
    eprintln!("{many} parts in {:.1} s", t.elapsed().as_secs_f64());
}
