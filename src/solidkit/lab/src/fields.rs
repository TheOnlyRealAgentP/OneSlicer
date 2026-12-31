//! Hollowing parts with faces of free form: some or all faces of random parts are declared free, some are open. Every wall must
//! be at least as thick as wanted, everywhere on the new faces, and the result sound.

use crate::hands::part;
use rayon::prelude::*;
use solidkit::edit::hollow;
use solidkit::geom::closest_on_triangle;
use solidkit::open::with_surfaces;
use solidkit::rng::Rng;
use solidkit::{Job, Limits, Solid, Surface, Transform, Vec3};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

pub fn one(seed: u64, tell: bool) -> Result<String, String> {
    let mut r = Rng::new(seed ^ 0xf1e1d);
    let j = Job::with_limits(Limits { time: Some(std::time::Duration::from_secs(900)), ..Default::default() });
    let mut s = part(&mut r);
    if r.chance(0.5) {
        s = s.transformed(&Transform::turned(Vec3::ZERO, crate::shapes::direction(&mut r), r.range(0.0, 360.0))).unwrap();
    }
    // Which faces are free: all, or some.
    let share = [1.0, 0.5, 0.2][r.below(3) as usize];
    let mut patches = s.patches().to_vec();
    let mut any = false;
    for p in &mut patches {
        if r.chance(share) {
            p.surface = Surface::Free;
            any = true;
        }
    }
    if !any {
        patches[0].surface = Surface::Free;
    }
    let s =
        with_surfaces(s.positions(), s.triangles(), s.patch_of_triangle(), &patches, &j).map_err(|e| format!("the part: {e}"))?;
    let n = s.faces().len() as u32;
    let size = s.bounds().size().length();
    let open: Vec<u32> = match r.below(3) {
        0 => Vec::new(),
        1 => vec![r.below(n)],
        _ => (0..n).filter(|_| r.chance(0.2)).collect(),
    };
    let free_left = (0..n).any(|f| !open.contains(&f) && matches!(s.faces()[f as usize].surface, Surface::Free));
    let thick = size * 10f64.powf(r.range(-2.2, -0.7));
    if tell {
        println!("{n} faces, {} triangles, open {open:?}, thickness {thick:.4}, size {size:.2}", s.triangles().len());
    }
    let t = match hollow(&s, &open, thick, 99, &j) {
        Ok(t) => t,
        Err(e) => {
            use solidkit::ErrorKind::*;
            let fine = matches!(e.kind, DoesNotFit | NotPossible) && !e.detail.contains("come out right");
            // Free forms never fail but for want of room.
            let fine = fine && (!free_left || e.kind == DoesNotFit || open.len() == n as usize);
            let size = if e.place.number.is_some() { " (with a number)" } else { "" };
            return if fine { Ok(format!("{:?}: {}{size}", e.kind, e.detail)) } else { Err(format!("{e:?}")) };
        }
    };
    if tell {
        solidkit::watch::report();
    }
    if !free_left {
        return Ok("no free face in the walls".into());
    }
    check(&s, &open, thick, &t, &mut r, tell)?;
    Ok(format!("hollow, {} open", open.len().min(2)))
}

fn check(s: &Solid, open: &[u32], thick: f64, t: &Solid, r: &mut Rng, tell: bool) -> Result<(), String> {
    let c = t.check(&Job::new()).map_err(|e| e.to_string())?;
    if c.crossings + c.contacts + c.misplaced_shells > 0 {
        return Err(format!("{c:?}"));
    }
    if t.volume() >= s.volume() {
        return Err(format!("volume {} to {}", s.volume(), t.volume()));
    }
    let corner = |s: &Solid, t: usize| s.triangles()[t].map(|v| s.positions()[v as usize]);
    let closed: Vec<[Vec3; 3]> =
        (0..s.triangles().len()).filter(|&t| !open.contains(&s.face_of_triangle()[t])).map(|t| corner(s, t)).collect();
    let far = |p: Vec3| closed.iter().map(|c| closest_on_triangle(p, c[0], c[1], c[2]).distance(p)).fold(f64::INFINITY, f64::min);
    let new: Vec<usize> =
        (0..t.triangles().len()).filter(|&i| t.patches()[t.patch_of_triangle()[i] as usize].origin.step == 99).collect();
    let (mut least, mut sum, mut n) = (f64::INFINITY, 0.0, 0.0);
    for _ in 0..600 {
        let c = corner(t, new[r.below(new.len() as u32) as usize]);
        let (mut x, mut y) = (r.range(0.0, 1.0), r.range(0.0, 1.0));
        if x + y > 1.0 {
            (x, y) = (1.0 - x, 1.0 - y);
        }
        let d = far(c[0] + (c[1] - c[0]) * x + (c[2] - c[0]) * y) / thick;
        (least, sum, n) = (least.min(d), sum + d, n + 1.0);
    }
    if tell {
        println!("{} triangles, least wall {least:.4}, average {:.4}", t.triangles().len(), sum / n);
    }
    if least < 1.0 - 1e-6 { Err(format!("a wall of {least:.4} times the thickness")) } else { Ok(()) }
}

pub fn many(first: u64, count: u64) {
    let t = std::time::Instant::now();
    let bad = AtomicUsize::new(0);
    let all: Mutex<BTreeMap<String, (usize, u64)>> = Mutex::new(BTreeMap::new());
    (first..first + count).into_par_iter().for_each(|seed| {
        let e = match std::panic::catch_unwind(|| one(seed, false)) {
            Ok(Ok(w)) => {
                all.lock().unwrap().entry(w).or_insert((0, seed)).0 += 1;
                return;
            }
            Ok(Err(e)) => e,
            Err(_) => "panic".to_string(),
        };
        if bad.fetch_add(1, Relaxed) < 20 {
            println!("field {seed}: {}", &e[..e.len().min(260)]);
        }
    });
    for (w, (n, seed)) in all.into_inner().unwrap() {
        println!("{n:8} {w}, such as {seed}");
    }
    println!("{count} fields, {} bad, {:.1} s", bad.load(Relaxed), t.elapsed().as_secs_f64());
}
