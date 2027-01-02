//! The lines of the views of parts, as one number each: to compare two versions. usage: drawn HOW MANY | FILE.stl ...
use cadkit::views::{Side, view};
use solidkit::make::{Detail, ball, cuboid, cylinder};
use solidkit::open::{OpenOptions, file_bytes};
use solidkit::{Job, Solid, combine, rng::Rng, vec3};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Instant;

fn told(name: &str, s: &Solid) {
    for side in [Side::Front, Side::Right, Side::Top, Side::Slanted] {
        for hidden in [true, false] {
            let t = Instant::now();
            let v = view(s, side, hidden, &Job::new()).unwrap();
            let mut h = DefaultHasher::new();
            format!("{v:?}").hash(&mut h);
            println!("{name} {side:?} {hidden}: {} seen, {} hidden, {} marks, {:x}", v.seen.len(), v.hidden.len(), v.marks.len(), h.finish());
            eprintln!("{name} {side:?} {hidden}: {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
        }
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if let Some(n) = a.first().and_then(|a| a.parse::<u64>().ok()) {
        for seed in 1..=n {
            let mut r = Rng::new(seed);
            let mut n = |from: u32, to: u32| f64::from(from + r.below(to - from + 1)) * 0.5;
            let mut s = cuboid(vec3(n(40, 160), n(40, 120), n(10, 60)), 1).unwrap();
            for step in 2..8 {
                let at = vec3(n(0, 160) - 10.0, n(0, 120) - 10.0, n(0, 60) - 5.0);
                let tool = match n(0, 6) as u32 { 0 => cuboid(vec3(n(4, 40), n(4, 40), n(4, 40)), step), 1 | 2 => cylinder(n(2, 20), n(6, 80), Detail::NORMAL, step), _ => ball(n(4, 24), Detail::NORMAL, step) }.unwrap().moved(at).unwrap();
                let new = if n(0, 2) < 0.5 { combine::join(&s, &tool, &Job::new()) } else { combine::cut(&s, &tool, &Job::new()) };
                if let Ok(o) = new && !o.solid.is_empty() { s = o.solid }
            }
            told(&format!("part {seed}"), &s);
        }
        return;
    }
    for f in a { if let Ok(o) = file_bytes(&std::fs::read(&f).unwrap(), &OpenOptions::default(), &Job::new()) { told(f.rsplit('/').next().unwrap(), &o.solid) } }
}
