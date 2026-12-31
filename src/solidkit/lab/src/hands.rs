//! What hands do to a part: pull, move, resize and remove any face by amounts of every size, from far below the tolerance to
//! far past the part. Whatever they do, the result is a sound solid or an error with a reason.

use crate::shapes::direction;
use rayon::prelude::*;
use solidkit::combine::{cut, join};
use solidkit::edit::{feature, move_faces, pull, remove, resize_round};
use solidkit::make::{Detail, Hole, cone, cuboid, cylinder, hole, wedge};
use solidkit::rng::Rng;
use solidkit::{ErrorKind, Job, Solid, Transform, Vec3, vec3};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// A plate or block with holes, pins, pockets, slots and steps.
pub fn part(r: &mut Rng) -> Solid {
    let j = Job::new();
    let d = Detail { height: 0.1, angle: [30.0, 20.0][r.below(2) as usize] };
    let size = vec3(10.0 + r.below(20) as f64, 10.0 + r.below(12) as f64, 2.0 + r.below(9) as f64);
    let mut s = cuboid(size, 1).unwrap();
    for k in 0..1 + r.below(5) {
        let whole = r.chance(0.5);
        let c = |r: &mut Rng, m: f64| if whole { r.below(m as u32 + 1) as f64 } else { r.range(0.0, m) };
        let p = vec3(c(r, size.x), c(r, size.y), c(r, size.z));
        let a = 1.0 + r.below(6) as f64 * 0.5;
        let step = k + 2;
        let (tool, cuts) = match r.below(8) {
            0 | 1 => (cylinder(a, size.z + 4.0, d, step).unwrap().moved(vec3(p.x, p.y, -2.0)), true),
            2 => (cylinder(a, size.z + a, d, step).unwrap().moved(vec3(p.x, p.y, 0.0)), false),
            3 => {
                let h =
                    Hole { radius: a, depth: (size.z * 0.5).max(1.0), tip_angle: 118.0, countersink: None, counterbore: None };
                (hole(&h, 1.0, d, step, &j).unwrap().moved(vec3(p.x, p.y, size.z)), true)
            }
            4 => (cuboid(vec3(a * 2.0, a, size.z), step).unwrap().moved(vec3(p.x, p.y, size.z * 0.5)), r.chance(0.5)),
            5 => (cuboid(vec3(a, 40.0, a), step).unwrap().moved(vec3(p.x, -5.0, size.z - a * 0.5)), true),
            6 => (wedge(vec3(a * 2.0, a * 2.0, a), a, step).unwrap().moved(vec3(p.x, p.y, size.z)), false),
            _ => (cone(a, a * 0.5, a, d, step).unwrap().moved(vec3(p.x, p.y, size.z)), false),
        };
        let tool = tool.unwrap();
        let o = if cuts { cut(&s, &tool, &j) } else { join(&s, &tool, &j) }.unwrap();
        if !o.solid.is_empty() {
            s = o.solid;
        }
    }
    if r.chance(0.4) { s.transformed(&Transform::turned(Vec3::ZERO, direction(r), r.range(0.0, 360.0))).unwrap() } else { s }
}

/// The part as a file would bring it: 32 bit numbers, no names, faces found again.
pub fn opened(s: &Solid) -> Solid {
    let m = s.slicer_mesh();
    let o = solidkit::open::OpenOptions { step: 1, ..Default::default() };
    match solidkit::open::triangles(&m.positions, &m.triangles, &o, &Job::new()) {
        Ok(o) => o.solid,
        Err(_) => s.clone(),
    }
}

fn amount(r: &mut Rng) -> f64 {
    match r.below(3) {
        0 => (r.below(30) as f64 + 1.0) * 0.5,
        1 => r.range(0.0, 40.0),
        _ => 10f64.powf(r.range(-9.0, 5.0)),
    }
}

pub fn hand(seed: u64, tell: bool) -> Result<&'static str, String> {
    let mut r = Rng::new(seed ^ 0x4a4d);
    let j = Job::new();
    let mut s = part(&mut r);
    // Some with roundings, which come along when a face beside them is pulled.
    if r.chance(0.4) {
        let n = s.edges().len() as u32;
        let l: Vec<u32> =
            if r.chance(0.5) { vec![r.below(n)] } else { (0..n).filter(|e| !s.edges()[*e as usize].smooth).collect() };
        let how = solidkit::edit::Blend::Round { radius: r.range(0.2, 2.0) };
        if let Ok(t) = solidkit::edit::blend(&s, &l, &how, Detail { height: 0.1, angle: 30.0 }, 70, &j) {
            s = t;
        }
    }
    let f = r.below(s.faces().len() as u32);
    let list = match r.below(4) {
        0 => vec![f],
        1 => (0..s.faces().len() as u32).filter(|_| r.chance(0.3)).collect(),
        _ => feature(&s, f),
    };
    let sign = if r.chance(0.5) { 1.0 } else { -1.0 };
    let size = amount(&mut r);
    let kind = r.below(4);
    if tell {
        println!(
            "{} faces, {} triangles, face {f} {:?}, list {list:?}, {size}, kind {kind}",
            s.faces().len(),
            s.triangles().len(),
            s.faces()[f as usize].name
        );
    }
    let out = match kind {
        0 => pull(&s, f, size * sign, 99, &j),
        1 => {
            // Along an axis of the world, along the normal of the face, or anywhere; sometimes turned as well.
            let way = match r.below(3) {
                0 => [Vec3::X, Vec3::Y, Vec3::Z][r.below(3) as usize],
                1 => direction(&mut r),
                _ => s.faces()[f as usize].surface.normal_at(s.faces()[f as usize].center).unwrap_or(Vec3::Z),
            };
            let mut t = Transform::moved(way * (size * sign));
            if r.chance(0.2) {
                t = Transform::turned(s.faces()[f as usize].center, direction(&mut r), r.range(-90.0, 90.0)).then(&t);
            }
            move_faces(&s, &list, &t, &j)
        }
        2 => resize_round(&s, f, size, Detail { height: 0.05, angle: 20.0 }, &j),
        _ => remove(&s, &list, &j),
    };
    let what = ["pulled", "moved", "resized", "removed"][kind as usize];
    match out {
        Ok(t) => {
            let c = t.check(&j).map_err(|e| e.to_string())?;
            if tell {
                for (x, y, _) in c.places.iter().take(4) {
                    for k in [*x, *y] {
                        let p = t.triangles()[k as usize].map(|v| t.positions()[v as usize]);
                        let o = &t.patches()[t.patch_of_triangle()[k as usize] as usize];
                        println!(
                            "# {k} step {} role {} {:?} off {:.2e} normal {:.9?}",
                            o.origin.step,
                            o.origin.role,
                            p,
                            (p[0] - t.triangles()[*x as usize].map(|v| t.positions()[v as usize])[0])
                                .dot((p[1] - p[0]).cross(p[2] - p[0]).unit()),
                            (p[1] - p[0]).cross(p[2] - p[0]).unit()
                        );
                    }
                }
                let l = t.pieces();
                for (i, a) in l.iter().enumerate() {
                    println!("piece {i}: {:?}, clean {}", a.volume(), a.check(&j).is_ok_and(|c| c.is_clean()));
                    for b in &l[i + 1..] {
                        println!(
                            "  gap {:?}, common {:?}, join {:?}",
                            a.distance_to(b).map(|g| g.distance),
                            solidkit::combine::common(a, b, &j).map(|o| o.solid.volume()),
                            join(a, b, &j).map(|o| o.solid.pieces().len())
                        );
                    }
                }
            }
            if tell {
                for a in t.pieces() {
                    let mut big = (0.0, [Vec3::ZERO; 3]);
                    for c in a.triangles() {
                        let c = c.map(|v| a.positions()[v as usize]);
                        let n = (c[1] - c[0]).cross(c[2] - c[0]).length();
                        if n > big.0 {
                            big = (n, c);
                        }
                    }
                    let [p, q, r] = big.1;
                    let (m, n) = ((p + q + r) / 3.0, (q - p).cross(r - p).unit());
                    for (i, c) in a.triangles().iter().enumerate() {
                        let [x, y, z] = c.map(|v| a.positions()[v as usize]);
                        let n = (y - x).cross(z - x).unit();
                        let at = m - n * (m - x).dot(n);
                        if at.distance(m) < 1e-3
                            && [(x, y), (y, z), (z, x)].iter().all(|(u, v)| (*v - *u).cross(at - *u).dot(n) >= -1e-3)
                        {
                            println!("; {i} {c:?} {x:?} {y:?} {z:?} {n:?}");
                        }
                    }
                    for way in [vec3(1.0, 1e-3, 2e-3), vec3(1e-3, 1.0, 2e-3), vec3(1e-3, 2e-3, 1.0)] {
                        let mut l = Vec::new();
                        for c in a.triangles() {
                            let [x, y, z] = c.map(|v| a.positions()[v as usize]);
                            let n = (y - x).cross(z - x);
                            let at = m + way * ((x - m).dot(n) / way.dot(n));
                            if [(x, y), (y, z), (z, x)].iter().all(|(u, v)| (*v - *u).cross(at - *u).dot(n) >= 0.0) {
                                l.push(((at - m).dot(way), way.dot(n).signum()));
                            }
                        }
                        l.sort_by(|a, b| a.0.total_cmp(&b.0));
                        println!("; line {way:?}: {l:.6?}");
                    }
                    println!("tol {:e} largest {:?} middle {m:?} normal {n:?}", t.tolerance(), [p, q, r]);
                    for d in [-0.1, -0.01, -1e-3, -1e-4, -1e-5, 1e-5, 1e-4, 1e-3, 0.01, 0.1] {
                        let x = m + n * d;
                        print!(" {d}: {} {};", a.contains(x) as u8, t.contains(x) as u8);
                    }
                    println!();
                }
            }
            if tell && c.misplaced_shells > 0 {
                for p in [&s, &t] {
                    println!(
                        "bounds {:?}, pieces {:?}",
                        p.bounds(),
                        p.pieces().iter().map(|p| (p.volume(), p.bounds())).collect::<Vec<_>>()
                    );
                }
            }
            if c.crossings > 0 || c.contacts > 0 || c.misplaced_shells > 0 || t.is_empty() || !(t.volume() > 0.0) {
                return Err(format!("{what}: {c:?}, volume {}", t.volume()));
            }
            if std::env::var("FLAT").is_ok() && c.flat > s.check(&j).map_or(0, |c| c.flat) {
                return Err(format!("{what} flat {}", c.flat));
            }
            if kind == 0 && (t.volume() - s.volume()) * sign < -1e-6 * s.volume() {
                return Err(format!("{what} by {}: volume {} to {}", size * sign, s.volume(), t.volume()));
            }
            Ok(what)
        }
        Err(e) if e.detail.contains("come out right") => Err(format!("{what}: {}", e.detail)),
        Err(e)
            if matches!(e.kind, ErrorKind::NotPossible | ErrorKind::DoesNotFit | ErrorKind::BadInput | ErrorKind::TooLarge) =>
        {
            Ok("refused")
        }
        Err(e) => Err(format!("{what}: {e}")),
    }
}

pub fn hands(first: u64, count: u64) {
    let t = std::time::Instant::now();
    let names = ["pulled", "moved", "resized", "removed", "refused"];
    let n: [AtomicUsize; 5] = Default::default();
    let bad = AtomicUsize::new(0);
    (first..first + count).into_par_iter().for_each(|seed| {
        let e = match std::panic::catch_unwind(|| hand(seed, false)) {
            Ok(Ok(w)) => {
                n[names.iter().position(|x| *x == w).unwrap_or(4)].fetch_add(1, Relaxed);
                return;
            }
            Ok(Err(e)) => e,
            Err(_) => "panic".to_string(),
        };
        if bad.fetch_add(1, Relaxed) < 30 {
            println!("hand {seed}: {e}");
        }
    });
    let l: Vec<String> = names.iter().zip(&n).map(|(a, b)| format!("{} {a}", b.load(Relaxed))).collect();
    println!("{count} hands: {}, {} bad, {:.1} s", l.join(", "), bad.load(Relaxed), t.elapsed().as_secs_f64());
}
