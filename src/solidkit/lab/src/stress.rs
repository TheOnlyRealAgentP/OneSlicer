//! Rules that must hold for any two solids, tried with millions of nasty ones.

use crate::shapes::{Wild, place, scene, shape};
use rayon::prelude::*;
use solidkit::combine::{Op, combine};
use solidkit::rng::Rng;
use solidkit::{Job, Solid};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

pub fn two(seed: u64) -> (Solid, Solid) {
    let mut r = Rng::new(seed);
    let w = Wild { grid: r.chance(0.7), coarse: [90.0, 60.0, 45.0, 30.0, 15.0][r.below(5) as usize] };
    let a = shape(&mut r, w, 1);
    let mut b = if r.chance(0.1) { a.clone() } else { shape(&mut r, w, 2) };
    b = b.transformed(&place(&mut r, w)).expect("place");
    let s = scene(&mut r);
    (a.transformed(&s).expect("scene"), b.transformed(&s).expect("scene"))
}

/// The largest volume that differences below the tolerance can make up.
pub fn slack(a: &Solid, b: &Solid) -> f64 {
    let tol = a.tolerance().max(b.tolerance());
    4.0 * tol * (a.area() + b.area()) + 1e-12 * (a.volume() + b.volume())
}

/// No walls without thickness, no triangles through each other, no shells in wrong places.
pub fn sound(what: &str, s: &Solid) -> Result<(), String> {
    let c = s.check(&Job::new()).map_err(|e| e.to_string())?;
    if c.crossings + c.contacts + c.misplaced_shells == 0 {
        return Ok(());
    }
    // How thick is it there, and are these faces that look at each other (air) or away from each other (a skin)?
    let corner = |t: u32| s.triangles()[t as usize].map(|v| s.positions()[v as usize]);
    let normal = |t: u32| {
        let p = corner(t);
        (p[1] - p[0]).cross(p[2] - p[0]).unit()
    };
    let gaps: Vec<f64> = c.places.iter().map(|x| (corner(x.1)[0] - corner(x.0)[0]).dot(normal(x.0)) / s.tolerance()).collect();
    let same = c.places.iter().filter(|x| normal(x.0).dot(normal(x.1)) > 0.0).count();
    let (lo, hi) = gaps.iter().fold((0.0f64, 0.0f64), |a, x| (a.0.min(*x), a.1.max(*x)));
    let what = format!("{what} gaps {lo:.3} to {hi:.3} tol, {same} look the same way");
    Err(format!(
        "{what}: {} crossings, {} contacts, {} of {} shells misplaced, first {:?}",
        c.crossings,
        c.contacts,
        c.misplaced_shells,
        c.shells,
        c.places.first()
    ))
}

/// The rules for a pair. An error names the broken one.
pub fn check(a: &Solid, b: &Solid) -> Result<(), String> {
    let j = Job::new();
    let run = |x: &Solid, y: &Solid, op: Op| combine(x, y, op, &j).map(|o| o.solid).map_err(|e| format!("{op:?}: {e}"));
    let (join, cut, common) = (run(a, b, Op::Join)?, run(a, b, Op::Cut)?, run(a, b, Op::Common)?);
    for (what, x) in [("join", &join), ("cut", &cut), ("common", &common)] {
        sound(what, x)?;
    }
    let (va, vb) = (a.volume(), b.volume());
    let (vj, vc, vm) = (join.volume(), cut.volume(), common.volume());
    let s = slack(a, b);
    let near = |what: &str, x: f64, y: f64| {
        if (x - y).abs() <= s { Ok(()) } else { Err(format!("{what}: {x} is not {y}, off by {:e}, allowed {s:e}", x - y)) }
    };
    near("join + common = a + b", vj + vm, va + vb)?;
    near("cut + common = a", vc + vm, va)?;
    if vm > va.min(vb) + s || vj < va.max(vb) - s || vm < -s || vc < -s {
        return Err(format!("sizes: a {va} b {vb} join {vj} cut {vc} common {vm}"));
    }
    // The order does not matter.
    near("join turned around", run(b, a, Op::Join)?.volume(), vj)?;
    near("common turned around", run(b, a, Op::Common)?.volume(), vm)?;
    // Results are good inputs again.
    near("(a - b) + (a & b) = a", run(&cut, &common, Op::Join)?.volume(), va)?;
    near("(a - b) & b = nothing", run(&cut, b, Op::Common)?.volume(), 0.0)?;
    near("(a + b) - b = a - b", run(&join, b, Op::Cut)?.volume(), vc)?;
    near("(a + b) & a = a", run(&join, a, Op::Common)?.volume(), va)?;
    Ok(())
}

pub fn pairs(first: u64, count: u64) {
    let t = Instant::now();
    let bad = AtomicUsize::new(0);
    (first..first + count).into_par_iter().for_each(|seed| {
        let r = std::panic::catch_unwind(|| {
            let (a, b) = two(seed);
            check(&a, &b)
        });
        let e = match r {
            Ok(Ok(())) => return,
            Ok(Err(e)) => e,
            Err(_) => "panic".to_string(),
        };
        if bad.fetch_add(1, Relaxed) < 40 {
            println!("seed {seed}: {e}");
        }
    });
    println!("{count} pairs, 10 operations each, {} bad, {:.1} s", bad.load(Relaxed), t.elapsed().as_secs_f64());
}

/// Long chains: one operation after the other on the same part.
pub fn chains(first: u64, count: u64) {
    let t = Instant::now();
    let (bad, ops, most) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
    (first..first + count).into_par_iter().for_each(|seed| {
        let r = std::panic::catch_unwind(|| chain(seed));
        let e = match r {
            Ok(Ok((n, k))) => {
                ops.fetch_add(n, Relaxed);
                most.fetch_max(k, Relaxed);
                return;
            }
            Ok(Err(e)) => e,
            Err(_) => "panic".to_string(),
        };
        if bad.fetch_add(1, Relaxed) < 40 {
            println!("chain {seed}: {e}");
        }
    });
    println!(
        "{count} chains, {} operations, largest {} triangles, {} bad, {:.1} s",
        ops.load(Relaxed),
        most.load(Relaxed),
        bad.load(Relaxed),
        t.elapsed().as_secs_f64()
    );
}

fn chain(seed: u64) -> Result<(usize, usize), String> {
    let mut r = Rng::new(seed ^ 0xc4a1);
    let w = Wild { grid: r.chance(0.7), coarse: [90.0, 45.0, 30.0][r.below(3) as usize] };
    let s = scene(&mut r);
    let j = Job::new();
    let mut a = shape(&mut r, w, 1).transformed(&s).map_err(|e| e.to_string())?;
    let steps = 5 + r.below(35) as usize;
    let mut most = 0;
    for k in 0..steps {
        let b = shape(&mut r, w, k as u32 + 2).transformed(&place(&mut r, w).then(&s)).map_err(|e| e.to_string())?;
        let op = [Op::Join, Op::Join, Op::Cut, Op::Cut, Op::Common][if r.chance(0.02) { 4 } else { r.below(4) as usize }];
        let run = |op| combine(&a, &b, op, &j).map(|o| o.solid).map_err(|e| format!("step {k} {op:?}: {e}"));
        let (x, m) = (run(op)?, run(Op::Common)?);
        let want = match op {
            Op::Join => a.volume() + b.volume() - m.volume(),
            Op::Cut => a.volume() - m.volume(),
            Op::Common => m.volume(),
        };
        if (x.volume() - want).abs() > slack(&a, &b) {
            return Err(format!(
                "step {k} {op:?}: volume {} instead of {want}, off by {:e}, allowed {:e}",
                x.volume(),
                x.volume() - want,
                slack(&a, &b)
            ));
        }
        most = most.max(x.triangles().len());
        a = x;
        if a.is_empty() {
            break;
        }
    }
    Ok((2 * steps, most))
}

pub fn one(seed: u64) {
    let (a, b) = two(seed);
    println!(
        "a {} triangles, volume {}; b {} triangles, volume {}",
        a.triangles().len(),
        a.volume(),
        b.triangles().len(),
        b.volume()
    );
    println!("{:?}", check(&a, &b));
    for op in [Op::Join, Op::Cut, Op::Common] {
        let Ok(o) = combine(&a, &b, op, &Job::new()) else { continue };
        for p in o.solid.pieces() {
            let s = p.bounds().size();
            println!(
                "{op:?}: {} triangles, volume {:e}, area {:e}, size {s:?} = {:e} tol",
                p.triangles().len(),
                p.volume(),
                p.area(),
                s.length() / p.tolerance()
            );
            if p.triangles().len() < 9 {
                p.triangles().iter().for_each(|t| println!("   {:?}", t.map(|v| p.positions()[v as usize])));
            }
        }
    }
}
