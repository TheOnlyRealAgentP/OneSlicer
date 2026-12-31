//! Rounds and bevels random edges of random parts, by sizes from tiny to far too large. The result is a sound solid that has
//! changed only near these edges, or an error with a reason and a place.

use crate::hands::{opened, part};
use rayon::prelude::*;
use solidkit::combine::{cut, join};
use solidkit::edit::{Blend, blend, smooth_chain};
use solidkit::geom::point_segment;
use solidkit::make::{Detail, Extrude, Path2, Region, cuboid, cylinder, extrude};
use solidkit::rng::Rng;
use solidkit::{EdgeId, ErrorKind, Job, Solid, Surface, Transform, Vec2, Vec3, vec2, vec3};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// An outline with straight sides and arcs, pushed up; often with something on it or in it.
pub fn sketch(r: &mut Rng) -> Solid {
    let j = Job::new();
    let d = Detail { height: 0.1, angle: 20.0 };
    let n = 3 + r.below(6) as usize;
    // Round about, at random distances: outer and inner corners.
    let deep = r.chance(0.5);
    let p: Vec<Vec2> = (0..n)
        .map(|i| {
            let a = (i as f64 + r.range(-0.3, 0.3)) / n as f64 * std::f64::consts::TAU;
            let l = if deep { r.range(4.0, 14.0) } else { r.range(9.0, 12.0) };
            vec2(l * a.cos(), l * a.sin())
        })
        .collect();
    let mut path = Path2::new(p[0]);
    for i in 1..=n {
        let q = p[i % n];
        path = if r.chance(0.25) { path.arc(q, r.range(-0.8, 0.8)) } else { path.line(q) };
    }
    let how =
        Extrude { height: 2.0 + r.below(10) as f64, taper: if r.chance(0.2) { r.range(-10.0, 15.0) } else { 0.0 }, twist: 0.0 };
    let Ok(mut s) = extrude(&Region::new(vec![path]), &how, d, 1, &j) else { return cuboid(vec3(10.0, 10.0, 5.0), 1).unwrap() };
    for k in 0..r.below(3) {
        let p = vec3(r.range(-8.0, 8.0), r.range(-8.0, 8.0), r.range(0.0, how.height));
        let a = r.range(1.0, 4.0);
        let t = if r.chance(0.5) { cylinder(a, 8.0, d, k + 2) } else { cuboid(vec3(a, 2.0 * a, 8.0), k + 2) };
        let t = t.unwrap().moved(p).unwrap();
        let o = if r.chance(0.5) { cut(&s, &t, &j) } else { join(&s, &t, &j) }.unwrap();
        if !o.solid.is_empty() {
            s = o.solid;
        }
    }
    s
}

pub fn one(seed: u64, tell: bool) -> Result<String, String> {
    let mut r = Rng::new(seed ^ 0xb1e4d);
    // A case that takes long is a mistake as well.
    let j = Job::with_limits(solidkit::Limits { time: Some(std::time::Duration::from_secs(20)), ..Default::default() });
    let whole = r.chance(0.5);
    let clock = std::time::Instant::now();
    let mut s = if whole { part(&mut r) } else { sketch(&mut r) };
    if tell {
        println!("part after {:.2} s", clock.elapsed().as_secs_f64());
    }
    if tell {
        println!(
            "part {whole}: {:?} {:?}",
            s.check(&j).map(|c| (c.crossings, c.contacts, c.misplaced_shells, c.places.first().copied())),
            s.faces().iter().map(|f| f.name.step).collect::<Vec<_>>()
        );
    }
    if r.chance(0.3) {
        s = s.transformed(&Transform::turned(Vec3::ZERO, crate::shapes::direction(&mut r), r.range(0.0, 360.0))).unwrap();
    }
    if std::env::var("PLAIN").is_err() && r.chance(0.2) {
        s = opened(&s);
    }
    let d = Detail { height: 0.1, angle: [30.0, 15.0][r.below(2) as usize] };
    // Now and then something is rounded already.
    if r.chance(0.3) {
        let e = r.below(s.edges().len() as u32);
        if let Ok(t) = blend(&s, &[e], &Blend::Round { radius: r.range(0.2, 2.0) }, d, 70, &j) {
            s = t;
        }
    }
    let bad = |s: &Solid| s.check(&j).map(|c| c.crossings + c.contacts + c.misplaced_shells);
    match bad(&s) {
        Ok(0) => {}
        Ok(_) if tell => println!("{:?}", s.check(&j)),
        x => return Err(format!("the part itself is unsound: {x:?}")),
    }
    let n = s.edges().len() as u32;
    if n == 0 {
        return Ok("no edge".into());
    }
    let list: Vec<EdgeId> = match r.below(5) {
        0 | 1 => vec![r.below(n)],
        2 => {
            let f = r.below(s.faces().len() as u32);
            (0..n).filter(|e| s.edges()[*e as usize].faces.contains(&f)).collect()
        }
        3 => (0..n).filter(|_| r.chance(0.3)).collect(),
        _ => (0..n).filter(|e| !s.edges()[*e as usize].smooth).collect(),
    };
    let size = match r.below(4) {
        0 => (1.0 + r.below(8) as f64) * 0.5,
        1 | 2 => r.range(0.05, 5.0),
        _ => 10f64.powf(r.range(-6.0, 3.0)),
    };
    let how = if r.chance(0.6) { Blend::Round { radius: size } } else { Blend::Bevel { distance: size } };
    if tell {
        println!("ready after {:.2} s", clock.elapsed().as_secs_f64());
        println!("{} faces, {} triangles, edges {list:?} of {n}, {how:?}", s.faces().len(), s.triangles().len());
        for &e in list.iter().take(12) {
            let e = &s.edges()[e as usize];
            println!("  {:?} length {:.3} inner {} smooth {} at {:?}", e.curve, e.length, e.inner, e.smooth, e.center);
        }
    }
    let t = match blend(&s, &list, &how, d, 99, &j) {
        Ok(t) => t,
        Err(e) => {
            if tell {
                println!("{e:?}");
            }
            if e.detail.contains("come out right") {
                return Err(e.detail);
            }
            let known = matches!(e.kind, ErrorKind::NotPossible | ErrorKind::DoesNotFit) && !e.detail.is_empty();
            return if known && (e.place.point.is_some() || !e.place.edges.is_empty()) {
                let n = if e.place.number.is_some() { " (with a number)" } else { "" };
                Ok(format!("{:?}: {}{n}", e.kind, e.detail))
            } else {
                Err(format!("{e:?}"))
            };
        }
    };
    if list.is_empty() {
        return Ok("no edge".into());
    }
    let c = t.check(&j).map_err(|e| e.to_string())?;
    if c.crossings + c.contacts + c.misplaced_shells > 0 {
        return Err(format!("{c:?}"));
    }
    if std::env::var("FLAT").is_ok() && c.flat > s.check(&j).map_or(0, |c| c.flat) {
        return Err(format!("flat {}", c.flat));
    }
    if t.faces().iter().any(|f| f.name.step > 1000 || f.also.iter().any(|o| o.step > 1000)) {
        return Err("a hidden wall is seen".into());
    }
    let chain = smooth_chain(&s, &list);
    let inner = chain.iter().filter(|e| s.edges()[**e as usize].inner).count();
    let tol = s.tolerance() * s.area();
    if (inner == 0 && t.volume() > s.volume() + tol) || (inner == chain.len() && t.volume() < s.volume() - tol) {
        return Err(format!("volume {} to {}", s.volume(), t.volume()));
    }
    // New corners lie on their surfaces, and near the edges.
    let mut far = 0.0f64;
    // Where outer and inner edges meet, the neighbors can become part of the chain.
    let tips: Vec<u32> = chain.iter().flat_map(|&e| s.edges()[e as usize].corners.iter().copied()).collect();
    let near = (0..n).filter(|&e| s.edges()[e as usize].corners.iter().any(|v| tips.contains(v)));
    let lines: Vec<(Vec3, Vec3)> = near
        .flat_map(|e| {
            let e = &s.edges()[e as usize];
            let n = e.corners.len();
            (0..if e.closed { n } else { n - 1 }).map(move |i| (e.corners[i], e.corners[(i + 1) % n]))
        })
        .map(|(a, b)| (s.positions()[a as usize], s.positions()[b as usize]))
        .collect();
    let mut seen = vec![false; t.positions().len()];
    for (c, p) in t.triangles().iter().zip(t.patch_of_triangle()) {
        let p = &t.patches()[*p as usize];
        if p.origin.step != 99 || matches!(p.surface, Surface::Free) {
            continue;
        }
        for &v in c {
            let x = t.positions()[v as usize];
            if p.surface.distance(x) > 0.05 * size + 0.2 {
                return Err(format!("{x:?} is {} beside {:?}", p.surface.distance(x), p.surface));
            }
            if !std::mem::replace(&mut seen[v as usize], true) {
                far = lines.iter().map(|l| point_segment(x, l.0, l.1).0).fold(f64::INFINITY, f64::min).max(far);
            }
        }
    }
    // At a wedge of 3 degrees a rounding begins 40 times its radius away; that is the extreme.
    // Where outer and inner edges meet, more edges can go on smoothly after the first ones are done.
    if far > 45.0 * size && (inner == 0 || inner == chain.len()) {
        return Err(format!("something new is {far} away from the edges, size {size}"));
    }
    let kind = if matches!(how, Blend::Round { .. }) { "rounded" } else { "beveled" };
    Ok(format!("{kind}, {}", ["one", "several"][(chain.len() > 1) as usize]))
}

pub fn many(first: u64, count: u64) {
    let t = std::time::Instant::now();
    let bad = AtomicUsize::new(0);
    let all: Mutex<HashMap<String, (usize, u64)>> = Mutex::new(HashMap::new());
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
            println!("blend {seed}: {}", &e[..e.len().min(230)]);
        }
    });
    let mut l: Vec<_> = all.into_inner().unwrap().into_iter().collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.1.0));
    for (w, (n, seed)) in l.iter().take(24) {
        println!("{n:8} {w}, such as {seed}");
    }
    println!("{count} blends, {} bad, {:.1} s", bad.load(Relaxed), t.elapsed().as_secs_f64());
}
