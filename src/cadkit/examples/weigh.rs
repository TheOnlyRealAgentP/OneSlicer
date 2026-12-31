//! About how much filament a model takes: weigh MODEL.stl WALLS TOP BOTTOM INFILL% DENSITY [WALL of hollowing]
use cadkit::weigh::{Printing, grams};
use solidkit::{Job, edit};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |k: usize| a[k].parse::<f64>().unwrap();
    let b = std::fs::read(&a[0]).unwrap();
    let count = u32::from_le_bytes(b[80..84].try_into().unwrap()) as usize;
    let f = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let (mut c, mut t) = (Vec::new(), Vec::new());
    for k in 0..count { let o = 84 + 50 * k + 12; let i = c.len() as u32; for v in 0..3 { c.push([f(o + v * 12), f(o + v * 12 + 4), f(o + v * 12 + 8)]) } t.push([i, i + 1, i + 2]) }
    let mut s = solidkit::open::triangles(&c, &t, &Default::default(), &Job::new()).unwrap().solid;
    if a.len() > 6 { s = edit::hollow(&s, &[], n(6), 2, &Job::new()).unwrap() }
    for infill in [n(4) / 100.0, 1.0] { let time = std::time::Instant::now(); let g = grams(&s, &Printing { walls: n(1), top: n(2), bottom: n(3), infill, density: n(5), nozzle: 0.4, filaments: 1 }, &Job::new()).unwrap(); println!("{:.0} %: {g:.1} g  ({:.1} cm3, {:?})", infill * 100.0, s.volume() / 1000.0, time.elapsed()); }
}
