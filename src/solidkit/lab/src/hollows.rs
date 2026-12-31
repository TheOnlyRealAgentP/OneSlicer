//! Makes random parts hollow, with walls from tiny to far too thick and any faces open. What comes out is sound, its walls are as
//! thick as wanted, and nothing was added; or it is an error with a reason and a place.

use crate::blends::sketch;
use crate::hands::{opened, part};
use rayon::prelude::*;
use solidkit::combine::cut;
use solidkit::edit::{Blend, blend, hollow};
use solidkit::make::Detail;
use solidkit::rng::Rng;
use solidkit::{ErrorKind, FaceId, Job, Surface, Transform, Vec3};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

pub fn one(seed: u64, tell: bool) -> Result<String, String> {
    let mut r = Rng::new(seed ^ 0x4011);
    // A case that takes long is a mistake as well.
    let j = Job::with_limits(solidkit::Limits { time: Some(std::time::Duration::from_secs(300)), ..Default::default() });
    let mut s = if r.chance(0.5) { part(&mut r) } else { sketch(&mut r) };
    let say = |what: &str, s: &solidkit::Solid| {
        if tell {
            println!("after {what}: {:?}", s.check(&j).map(|c| (c.crossings, c.contacts, c.misplaced_shells, c.shells)));
        }
    };
    say("making", &s);
    if r.chance(0.3) {
        s = s.transformed(&Transform::turned(Vec3::ZERO, crate::shapes::direction(&mut r), r.range(0.0, 360.0))).unwrap();
    }
    let d = Detail { height: 0.1, angle: [30.0, 15.0][r.below(2) as usize] };
    if r.chance(0.5) {
        let n = s.edges().len() as u32;
        let l: Vec<u32> = if r.chance(0.5) { vec![r.below(n)] } else { (0..n).collect() };
        let l: Vec<u32> = l.into_iter().filter(|&e| !s.edges()[e as usize].smooth).collect();
        if let Ok(t) = blend(&s, &l, &Blend::Round { radius: r.range(0.2, 2.0) }, d, 70, &j) {
            s = t;
            say("rounding", &s);
        }
    }
    if std::env::var("PLAIN").is_err() && r.chance(0.2) {
        s = opened(&s);
        say("opening", &s);
    }
    let c = s.check(&j).map_err(|e| e.to_string())?;
    if c.crossings + c.contacts + c.misplaced_shells > 0 {
        return Err(format!("the part itself is unsound: {c:?}"));
    }
    let n = s.faces().len() as u32;
    let open: Vec<FaceId> = match r.below(4) {
        0 => vec![],
        1 | 2 => vec![r.below(n)],
        _ => (0..n).filter(|_| r.chance(0.2)).collect(),
    };
    let w = match r.below(4) {
        0 => (1.0 + r.below(6) as f64) * 0.5,
        1 | 2 => r.range(0.05, 2.5),
        _ => 10f64.powf(r.range(-6.0, 3.0)),
    };
    let off = |s: &solidkit::Solid| {
        let far = |(c, p): (&[u32; 3], &u32)| {
            let f = &s.patches()[*p as usize].surface;
            c.iter().map(|v| f.distance(s.positions()[*v as usize])).fold(0.0, f64::max)
        };
        s.triangles().iter().zip(s.patch_of_triangle()).map(far).fold(0.0, f64::max)
    };
    let before = off(&s);
    // How far the middles of the triangles' sides are from the surface: coarse files have a lot of that.
    let sag = {
        let far = |(c, p): (&[u32; 3], &u32)| {
            let f = &s.patches()[*p as usize].surface;
            let at = c.map(|v| s.positions()[v as usize]);
            (0..3).map(|i| f.distance((at[i] + at[(i + 1) % 3]) * 0.5)).fold(0.0, f64::max)
        };
        s.triangles().iter().zip(s.patch_of_triangle()).map(far).fold(0.0, f64::max)
    };
    if tell {
        println!("corners are up to {before} beside their surfaces");
        println!("{n} faces, {} triangles, open {open:?}, {w} thick", s.triangles().len());
        for &f in open.iter().take(6) {
            println!("  {:?}", s.faces()[f as usize].surface);
        }
    }
    let t = match hollow(&s, &open, w, 99, &j) {
        Ok(t) => t,
        Err(e) => {
            if tell {
                println!("{e:?}");
                for &f in &e.place.faces {
                    let x = &s.faces()[f as usize];
                    let l: Vec<usize> = x.loops.iter().map(|l| l.len()).collect();
                    let kind: String = format!("{:?}", x.surface).chars().take(4).collect();
                    let near = x.loops.iter().flatten().any(|e| s.edges()[e.0 as usize].faces.iter().any(|g| open.contains(g)));
                    println!("why {} {kind} hollow {} loops {} by an opening {near}", &e.detail[..24], x.hollow, l.len());
                }
            }
            if e.detail.contains("come out right") {
                return Err(e.detail);
            }
            let known = matches!(e.kind, ErrorKind::NotPossible | ErrorKind::DoesNotFit) && !e.detail.is_empty();
            return if known && (e.place.point.is_some() || !e.place.faces.is_empty() || e.place.number.is_some()) {
                let n = if e.place.number.is_some() { " (with a number)" } else { "" };
                Ok(format!("{:?}: {}{n}", e.kind, e.detail))
            } else {
                Err(format!("{e:?}"))
            };
        }
    };
    let c = t.check(&j).map_err(|e| e.to_string())?;
    if c.crossings + c.contacts + c.misplaced_shells > 0 {
        let name = |k: u32| t.patches()[t.patch_of_triangle()[k as usize] as usize].origin;
        return Err(format!("{c:?} {:?}", c.places.first().map(|x| (name(x.0), name(x.1)))));
    }
    if std::env::var("FLAT").is_ok() && c.flat > s.check(&j).map_or(0, |c| c.flat) {
        return Err(format!("flat {}", c.flat));
    }
    if t.faces().iter().any(|f| f.name.step > 1000 || f.also.iter().any(|o| o.step > 1000)) {
        return Err("a hidden wall is seen".into());
    }
    let tol = s.tolerance();
    let extra = cut(&t, &s, &j).map_err(|e| e.to_string())?.solid.volume();
    if extra > 4.0 * tol * s.area() || t.volume() >= s.volume() {
        return Err(format!("{extra} was added, volume {} to {}", s.volume(), t.volume()));
    }
    // New corners keep away from the closed faces, and lie on their surfaces.
    let closed: Vec<usize> = (0..n as usize).filter(|i| !open.contains(&(*i as u32))).collect();
    let flat_only = closed.iter().all(|&i| matches!(s.faces()[i].surface, Surface::Plane { .. }));
    for (c, p) in t.triangles().iter().zip(t.patch_of_triangle()) {
        let p = &t.patches()[*p as usize];
        if p.origin.step != 99 {
            continue;
        }
        for &v in c {
            let x = t.positions()[v as usize];
            if tell && p.surface.distance(x) > 0.3 + 1.5 * before && p.surface.distance(x) > 0.5 {
                println!("in {:?}", c.map(|v| (t.positions()[v as usize], p.surface.distance(t.positions()[v as usize]))));
                for f in s.faces() {
                    if format!("{:?}", f.surface)[..4] == format!("{:?}", p.surface)[..4] {
                        println!(
                            "face {:?} hollow {} loops {:?}",
                            f.surface,
                            f.hollow,
                            f.loops
                                .iter()
                                .map(|l| l
                                    .iter()
                                    .map(|e| (
                                        s.edges()[e.0 as usize].corners.len(),
                                        s.edges()[e.0 as usize].inner,
                                        format!("{:?}", s.edges()[e.0 as usize].curve)[..4].to_string()
                                    ))
                                    .collect::<Vec<_>>())
                                .collect::<Vec<_>>()
                        );
                    }
                }
            }
            // Wide circles with the facets of narrow ones.
            let wide = match p.surface {
                Surface::Sphere { radius, .. } | Surface::Cylinder { radius, .. } => 0.04 * radius,
                _ => 0.0,
            };
            if p.surface.distance(x) > 0.3 + 1.5 * before + wide {
                return Err(format!("{x:?} is {} beside {:?}", p.surface.distance(x), p.surface));
            }
            // For flat parts without openings the distance is exact.
            if open.is_empty()
                && let Some((d, _)) = s.distance_from_surface(x)
                && d < if flat_only { w - 32.0 * tol } else { 0.85 * w - before - 1.2 * sag - 32.0 * tol }
            {
                if tell {
                    let q = s.distance_from_surface(x).unwrap().1;
                    println!("in {:?}, nearest {q:?}", p.surface);
                    for f in s.faces().iter().filter(|f| f.surface.distance(q) < 0.1) {
                        println!(
                            "  {:?} hollow {} loops {:?}",
                            f.surface,
                            f.hollow,
                            f.loops
                                .iter()
                                .map(|l| l
                                    .iter()
                                    .map(|e| {
                                        let e = &s.edges()[e.0 as usize];
                                        (e.corners.len(), e.inner, e.smooth)
                                    })
                                    .collect::<Vec<_>>())
                                .collect::<Vec<_>>()
                        );
                    }
                }
                return Err(format!("{x:?} is only {d} from the outside, not {w}"));
            }
        }
    }
    // Points inside: near a closed wall there is material, far from all of them there is none.
    let box3 = s.bounds();
    for _ in 0..300 {
        let q =
            Vec3 { x: r.range(box3.min.x, box3.max.x), y: r.range(box3.min.y, box3.max.y), z: r.range(box3.min.z, box3.max.z) };
        if !open.is_empty() || !s.contains(q) {
            continue;
        }
        let Some((d, _)) = s.distance_from_surface(q) else { continue };
        let full = t.contains(q);
        if d < 0.85 * w - before - 1.2 * sag - 32.0 * tol && !full {
            return Err(format!("{q:?} is {d} inside and empty, walls {w}"));
        }
        // Between two inner walls the empty space ends in a sharp corner, farther away than the walls are thick.
        if d > 4.0 * w && full {
            return Err(format!("{q:?} is {d} inside and full, walls {w}"));
        }
    }
    Ok(format!("hollow, {}", ["closed", "one open", "several open"][open.len().min(2)]))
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
            println!("hollow {seed}: {}", &e[..e.len().min(230)]);
        }
    });
    let mut l: Vec<_> = all.into_inner().unwrap().into_iter().collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.1.0));
    for (w, (n, seed)) in l.iter().take(24) {
        println!("{n:8} {w}, such as {seed}");
    }
    println!("{count} hollows, {} bad, {:.1} s", bad.load(Relaxed), t.elapsed().as_secs_f64());
}

/// Hollow, and then hollow once more with the same wall: nothing is left to take out.
pub fn twice(first: u64, count: u64) {
    let all: Vec<(u64, String)> = (first..first + count)
        .into_par_iter()
        .filter_map(|seed| {
            let mut r = Rng::new(seed ^ 0x2222);
            let j = Job::new();
            let mut s = if r.chance(0.5) { part(&mut r) } else { sketch(&mut r) };
            let d = Detail { height: 0.1, angle: 15.0 };
            if r.chance(0.5) {
                let l: Vec<u32> = (0..s.edges().len() as u32).filter(|&e| !s.edges()[e as usize].smooth).collect();
                s = blend(&s, &l, &Blend::Round { radius: r.range(0.2, 2.0) }, d, 70, &j).unwrap_or(s);
            }
            let open: Vec<FaceId> = if r.chance(0.5) { vec![r.below(s.faces().len() as u32)] } else { vec![] };
            let w = r.range(0.3, 2.5);
            let first = if r.chance(0.5) { open.clone() } else { vec![] };
            let once = hollow(&s, &first, w, 99, &j).ok()?;
            let once = if r.chance(0.3) { opened(&once) } else { once };
            // The rim is what looks the way of the open face and lies in its plane.
            let rim: Vec<FaceId> = open
                .iter()
                .filter(|_| r.chance(0.7))
                .flat_map(|&f| {
                    let p = s.faces()[f as usize].surface.clone();
                    let c = once.faces().iter().enumerate();
                    c.filter(move |x| x.1.surface == p).map(|x| x.0 as u32).collect::<Vec<_>>()
                })
                .collect();
            let text = match hollow(&once, &rim, w, 98, &j) {
                Err(e) => format!("{:?}: {}", e.kind, e.detail.chars().take(40).collect::<String>()),
                Ok(t) => {
                    let new = t.patches().iter().filter(|p| p.origin.step == 98).count();
                    let out = once.volume() - t.volume();
                    let cube = out / (w * w * w);
                    format!(
                        "done, new faces {new}, cubes {cube:.4}, open {} then {}, wall {w:.2}, volumes {:.1} {:.1}, free {}",
                        open.len(),
                        rim.len(),
                        s.volume(),
                        once.volume(),
                        once.faces().iter().filter(|f| matches!(f.surface, Surface::Free)).count()
                    )
                }
            };
            Some((seed, text))
        })
        .collect();
    let mut kinds: HashMap<String, (usize, u64)> = HashMap::new();
    for (seed, t) in all {
        let k = kinds.entry(t).or_insert((0, seed));
        k.0 += 1;
    }
    let mut kinds: Vec<_> = kinds.into_iter().collect();
    kinds.sort_by_key(|k| std::cmp::Reverse(k.1.0));
    for (t, (n, seed)) in kinds {
        println!("{n} x {t} (seed {seed})");
    }
}
