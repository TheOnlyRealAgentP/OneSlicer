//! (for finding out) how long each stage of opening a mesh takes: stages MILLIONS [shape]
use solidkit::{Job, open::{OpenOptions, Unit, triangles}};
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let m: f64 = a[0].parse().unwrap(); let flat = a.get(1).is_some_and(|s| s == "box");
    let (mut c, mut f): (Vec<[f32; 3]>, Vec<[u32; 3]>) = (vec![], vec![]);
    let rings = (m * 1e6 / 4.0).sqrt() as u32; let around = rings * 2;
    for i in 0..=rings { for j in 0..around { let (p, q) = (f64::from(i) / f64::from(rings) * std::f64::consts::PI, f64::from(j) / f64::from(around) * std::f64::consts::TAU); let r = if flat { 50.0 } else { 50.0 + (p * 20.0).sin() * (q * 24.0).sin() }; c.push([(r * p.sin() * q.cos()) as f32, (r * p.sin() * q.sin()) as f32, (r * p.cos()) as f32]) } }
    for i in 0..rings { for j in 0..around { let (p, q) = (i * around + j, i * around + (j + 1) % around); if i > 0 { f.push([p, q, q + around]) } if i + 1 < rings { f.push([p, q + around, p + around]) } } }
    let job = Job::new(); let w = job.clone();
    let h = std::thread::spawn(move || { let (mut last, mut t) = (None, Instant::now()); loop { let p = w.progress(); if Some(p.stage) != last { if let Some(l) = last { println!("   {l:?}: {:.2} s", t.elapsed().as_secs_f64()) } last = Some(p.stage); t = Instant::now(); } if format!("{:?}", p.stage) == "Done" { break } std::thread::sleep(std::time::Duration::from_millis(5)) } });
    let t = Instant::now(); let r = triangles(&c, &f, &OpenOptions { unit: Unit::Millimeter, ..OpenOptions::default() }, &job);
    println!("{} triangles: {:.2} s, {}", f.len(), t.elapsed().as_secs_f64(), r.as_ref().map_or_else(|e| format!("{e:?}"), |o| format!("{} faces", o.solid.faces().len())));
    if r.is_ok() { h.join().unwrap() }
    solidkit::watch::report();
    println!("   most memory {} MB", std::fs::read_to_string("/proc/self/status").unwrap().lines().find(|l| l.starts_with("VmHWM")).unwrap().split_whitespace().nth(1).unwrap().parse::<usize>().unwrap() / 1024);
}
