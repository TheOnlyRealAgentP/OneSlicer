//! The same operations with other programs. They only see files and answer with numbers; nothing of them is in the product.

use crate::stress::{slack, two};
use solidkit::combine::{Op, combine};
use solidkit::{Job, Solid};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn home() -> PathBuf {
    std::env::var("REF").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("ref"))
}

pub const OPS: [Op; 3] = [Op::Join, Op::Cut, Op::Common];

fn put_mesh(f: &mut impl Write, s: &Solid) -> std::io::Result<()> {
    f.write_all(&(s.positions().len() as u32).to_le_bytes())?;
    f.write_all(&(s.triangles().len() as u32).to_le_bytes())?;
    for p in s.positions() {
        for x in [p.x, p.y, p.z] {
            f.write_all(&x.to_le_bytes())?;
        }
    }
    for t in s.triangles() {
        for v in t {
            f.write_all(&v.to_le_bytes())?;
        }
    }
    Ok(())
}

pub fn write(path: &Path, jobs: &[(Op, Solid, Solid)]) {
    let mut f = BufWriter::new(std::fs::File::create(path).expect("file"));
    for (op, a, b) in jobs {
        f.write_all(&(*op as u32).to_le_bytes()).unwrap();
        put_mesh(&mut f, a).unwrap();
        put_mesh(&mut f, b).unwrap();
    }
}

#[derive(Debug)]
pub struct Answer {
    pub bad: i32,
    pub volume: f64,
    pub triangles: usize,
    pub ms: f64,
    pub load_ms: f64,
}

pub fn manifold(jobs: &[(Op, Solid, Solid)], repeat: u32) -> Vec<Answer> {
    let file = home().join(format!("jobs-{}.bin", std::process::id()));
    write(&file, jobs);
    let out =
        Command::new(home().join("bin/referee_manifold")).arg(&file).arg(repeat.to_string()).output().expect("referee_manifold");
    let _ = std::fs::remove_file(&file);
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| {
            let f: Vec<f64> = l.split(' ').map(|x| x.parse().unwrap_or(f64::NAN)).collect();
            Answer { bad: f[0] as i32, volume: f[1], triangles: f[3] as usize, ms: f[5], load_ms: f[6] }
        })
        .collect()
}

/// Random pairs, each with all three operations: do both give the same volume, and who leaves less rubbish?
pub fn compare_manifold(first: u64, count: u64) {
    let mut jobs = Vec::new();
    let mut seeds = Vec::new();
    for seed in first..first + count {
        let (a, b) = two(seed);
        for op in OPS {
            jobs.push((op, a.clone(), b.clone()));
            seeds.push(seed);
        }
    }
    let theirs = manifold(&jobs, 1);
    println!("{} of {} answers", theirs.len(), jobs.len());
    let (mut differ, mut more, mut less, mut ours, mut them) = (0, 0, 0, 0usize, 0usize);
    let (mut our_ms, mut their_ms) = (0.0, 0.0);
    for ((job, a), seed) in jobs.iter().zip(&theirs).zip(&seeds) {
        let t = std::time::Instant::now();
        let r = combine(&job.1, &job.2, job.0, &Job::new()).expect("combine").solid;
        our_ms += t.elapsed().as_secs_f64() * 1e3;
        their_ms += a.ms;
        let v = r.volume();
        if (v - a.volume).abs() > slack(&job.1, &job.2) || a.bad != 0 {
            differ += 1;
            if differ <= 20 {
                println!(
                    "seed {seed} {:?}: volume {v} here, {} there ({}), allowed {:e}",
                    job.0,
                    a.volume,
                    a.bad,
                    slack(&job.1, &job.2)
                );
            }
        }
        ours += r.triangles().len();
        them += a.triangles;
        more += (r.triangles().len() > a.triangles) as usize;
        less += (r.triangles().len() < a.triangles) as usize;
    }
    println!(
        "{differ} differ; triangles {ours} here, {them} there; fewer here in {less}, more here in {more}; ms {our_ms:.0} here, {their_ms:.0} there"
    );
}

/// The same pairs with exact shapes in OpenCASCADE. Our triangles are fine enough here for a volume within `slack`.
pub fn compare_occt(first: u64, count: u64) {
    use crate::shapes::{Wild, direction, place, spec};
    use solidkit::make::Detail;
    use solidkit::rng::Rng;
    use solidkit::{Transform, Vec3};
    let d = Detail { height: 0.002, angle: 6.0 };
    let mut text = String::new();
    let mut pairs = Vec::new();
    for seed in first..first + count {
        let mut r = Rng::new(seed);
        let w = Wild { grid: r.chance(0.7), coarse: 5.0 };
        let t = if r.chance(0.5) {
            Transform::IDENTITY
        } else {
            Transform::turned(Vec3::ZERO, direction(&mut r), r.range(0.0, 360.0))
        };
        let (a, b) = (spec(&mut r, w).then(&t), spec(&mut r, w).then(&place(&mut r, w)).then(&t));
        text += &format!("{}\n{}\n", a.line(), b.line());
        pairs.push((seed, a, b));
    }
    let file = home().join(format!("recipes-{}.txt", std::process::id()));
    std::fs::write(&file, text).expect("file");
    let out = Command::new(home().join("bin/referee_occt")).arg(&file).output().expect("referee_occt");
    let _ = std::fs::remove_file(&file);
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let lines: Vec<&str> = text.lines().collect();
    let (mut ours, mut theirs, mut differ, mut broken) = (0.0, 0.0, 0, 0);
    let mut shown = 0;
    for ((seed, a, b), l) in pairs.iter().zip(&lines) {
        let f: Vec<f64> = l.split(' ').map(|x| x.parse().unwrap_or(f64::NAN)).collect();
        let (x, y) = (a.solid(d, 1), b.solid(d, 2));
        let slack = 0.004 * (x.area() + y.area()) + 1e-6;
        let mut v = [0.0; 3];
        for (i, op) in OPS.into_iter().enumerate() {
            let t = std::time::Instant::now();
            v[i] = combine(&x, &y, op, &Job::new()).expect("combine").solid.volume();
            ours += t.elapsed().as_secs_f64() * 1e3;
            theirs += f[2 * i + 1];
        }
        // Each one against its own rules: join + common = a + b, cut + common = a.
        let own = |v: &[f64]| {
            (v[0] + v[2] - x.volume() - y.volume()).abs() < 2.0 * slack && (v[1] + v[2] - x.volume()).abs() < 2.0 * slack
        };
        let o = [f[0], f[2], f[4]];
        assert!(own(&v), "seed {seed}: our own rules are broken");
        if (0..3).any(|i| !((o[i] - v[i]).abs() < slack)) {
            differ += 1;
            broken += !own(&o) as usize;
            if own(&o) && shown < 10 {
                shown += 1;
                println!("seed {seed}: here {v:?}, OpenCASCADE {o:?}\n  {}\n  {}", a.line(), b.line());
            }
        }
    }
    println!(
        "{} pairs with 3 operations: {differ} differ, in {broken} of them the volumes of OpenCASCADE contradict each other; ms per operation {:.3} here, {:.3} there",
        lines.len(),
        ours / 3.0 / lines.len() as f64,
        theirs / 3.0 / lines.len() as f64
    );
}

/// Roundings, bevels and hollow parts, against OpenCASCADE: how much volume goes or comes?
pub fn compare_changes(first: u64, count: u64) {
    use crate::shapes::{Shape, Spec};
    use solidkit::edit::{Blend, blend, hollow};
    use solidkit::make::Detail;
    use solidkit::rng::Rng;
    use solidkit::{Transform, vec3};
    let d = Detail { height: 0.001, angle: 5.0 };
    let j = Job::new();
    let mut text = String::new();
    let mut cases = Vec::new();
    for seed in first..first + count {
        let mut r = Rng::new(seed ^ 0xcad);
        let size = vec3(20.0 + r.below(20) as f64, 20.0 + r.below(20) as f64, 6.0 + r.below(8) as f64);
        let mut list = vec![('+', Spec { shape: Shape::Box(size), at: Transform::IDENTITY })];
        for _ in 0..r.below(3) {
            let at = vec3(r.range(5.0, size.x - 5.0), r.range(5.0, size.y - 5.0), 0.0);
            let a = r.range(1.5, 4.5);
            list.push(match r.below(5) {
                0 => ('-', Spec { shape: Shape::Cone(a, a, 40.0), at: Transform::moved(at - vec3(0.0, 0.0, 5.0)) }),
                1 => ('-', Spec { shape: Shape::Cone(a, a, 40.0), at: Transform::moved(at + vec3(0.0, 0.0, size.z * 0.5)) }),
                2 => ('+', Spec { shape: Shape::Cone(a, a, size.z + a), at: Transform::moved(at) }),
                3 => ('+', Spec { shape: Shape::Cone(a, a * 0.7, a * 2.0), at: Transform::moved(at + vec3(0.0, 0.0, size.z)) }),
                _ => ('+', Spec { shape: Shape::Box(vec3(2.0 * a, 3.0 * a, size.z + 4.0)), at: Transform::moved(at * 0.8) }),
            });
        }
        let mut s = list[0].1.solid(d, 1);
        for (k, (op, x)) in list.iter().enumerate().skip(1) {
            let t = x.solid(d, k as u32 + 1);
            s = combine(&s, &t, if *op == '+' { Op::Join } else { Op::Cut }, &j).expect("part").solid;
        }
        let (kind, how) =
            [("round", r.range(0.3, 3.0)), ("bevel", r.range(0.3, 3.0)), ("hollow", r.range(0.5, 2.0))][r.below(3) as usize];
        let middle = |e: u32| {
            let c = &s.edges()[e as usize].corners;
            let (a, b) = (s.positions()[c[(c.len() - 1) / 2] as usize], s.positions()[c[c.len() / 2] as usize]);
            if c.len() == 2 { (a + b) * 0.5 } else { a }
        };
        let (ids, points): (Vec<u32>, Vec<_>) = if kind == "hollow" {
            let f = r.below(s.faces().len() as u32);
            // The middle of its largest triangle.
            let area = |t: &usize| {
                let [a, b, c] = s.triangles()[*t].map(|v| s.positions()[v as usize]);
                ((b - a).cross(c - a).length(), (a + b + c) / 3.0)
            };
            let l = (0..s.triangles().len()).filter(|&t| s.face_of_triangle()[t] == f).map(|t| area(&t));
            let p = l.fold((0.0, vec3(0.0, 0.0, 0.0)), |a, b| if b.0 > a.0 { b } else { a }).1;
            (vec![f], vec![p])
        } else {
            let n = s.edges().len() as u32;
            let l: Vec<u32> = match r.below(3) {
                0 => vec![r.below(n)],
                1 => {
                    let f = r.below(s.faces().len() as u32);
                    (0..n).filter(|e| s.edges()[*e as usize].faces.contains(&f)).collect()
                }
                _ => (0..n).collect(),
            };
            let p = l.iter().map(|&e| middle(e)).collect();
            (l, p)
        };
        text += &format!("{} {kind} {how:?} {}\n", list.len(), points.len());
        list.iter().for_each(|(op, x)| text += &format!("{op} {}\n", x.line()));
        points.iter().for_each(|p| text += &format!("{:?} {:?} {:?}\n", p.x, p.y, p.z));
        cases.push((seed, s, kind, how, ids));
    }
    let file = home().join(format!("changes-{}.txt", std::process::id()));
    std::fs::write(&file, text).expect("file");
    let out = Command::new(home().join("bin/referee_change")).arg(&file).output().expect("referee_change");
    let _ = std::fs::remove_file(&file);
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let lines: Vec<&str> = text.lines().collect();
    println!("{} of {} answers", lines.len(), cases.len());
    // Per kind: both and the same, both but different, only here, only there, neither; milliseconds here and there.
    let mut sums: std::collections::BTreeMap<&str, [f64; 7]> = Default::default();
    let mut shown = 0;
    for ((seed, s, kind, how, ids), l) in cases.iter().zip(&lines) {
        let f: Vec<f64> = l.split(' ').map(|x| x.parse().unwrap_or(f64::NAN)).collect();
        let t = std::time::Instant::now();
        let ours = match *kind {
            "round" => blend(s, ids, &Blend::Round { radius: *how }, d, 9, &j),
            "bevel" => blend(s, ids, &Blend::Bevel { distance: *how }, d, 9, &j),
            _ => hollow(s, ids, *how, 9, &j),
        };
        let sum = sums.entry(*kind).or_default();
        // It sometimes gives back the part as it was.
        let theirs = f[1].is_finite() && (f[1] - f[0]).abs() > 1e-9;
        let both = ours.is_ok() && theirs;
        if both {
            sum[5] += t.elapsed().as_secs_f64() * 1e3;
            sum[6] += f[2];
        }
        let k = match (&ours, theirs) {
            (Ok(t), true) => {
                let (a, b) = (t.volume() - s.volume(), f[1] - f[0]);
                let same = (a - b).abs()
                    <= 0.02 * a.abs() + 0.002 * t.faces().iter().filter(|f| f.name.step == 9).map(|f| f.area).sum::<f64>();
                if !same && shown < 24 {
                    shown += 1;
                    if count < 3 {
                        for &e in ids {
                            let e = &s.edges()[e as usize];
                            let f = e.faces.map(|f| &s.faces()[f as usize].surface);
                            println!(
                                "  {:?} {:.3} inner {} {:?} to {:?} between {f:?}",
                                e.curve,
                                e.length,
                                e.inner,
                                s.positions()[e.corners[0] as usize],
                                s.positions()[*e.corners.last().unwrap() as usize]
                            );
                        }
                    }
                    println!("seed {seed} {kind} {how:.3} {} edges or faces: {a:.4} here, {b:.4} there", ids.len());
                    if *kind == "hollow" {
                        // Who is right? Random points: near a closed wall there must be material.
                        let (mut r, mut thin, mut near) = (Rng::new(*seed), 0, 0);
                        let closed = {
                            // The part with its open face moved far out has only closed walls nearby.
                            solidkit::edit::pull(s, ids[0], 50.0, 77, &j).unwrap_or_else(|_| s.clone())
                        };
                        let bounds = s.bounds();
                        let mut worst = (0.0, vec3(0.0, 0.0, 0.0));
                        for _ in 0..40_000 {
                            let q = vec3(
                                r.range(bounds.min.x, bounds.max.x),
                                r.range(bounds.min.y, bounds.max.y),
                                r.range(bounds.min.z, bounds.max.z),
                            );
                            if !s.contains(q) {
                                continue;
                            }
                            let d = closed.distance_from_surface(q).map_or(0.0, |x| x.0);
                            if d < 0.98 * how {
                                near += 1;
                                if !t.contains(q) {
                                    thin += 1;
                                    if how - d > worst.0 {
                                        worst = (how - d, q);
                                    }
                                }
                            }
                        }
                        println!("  of {near} points near closed walls {thin} are empty here, the worst {worst:?}");
                    }
                }
                !same as usize
            }
            (Ok(_), false) => 2,
            (Err(e), true) => {
                if shown < 24 {
                    shown += 1;
                    println!("seed {seed} {kind} {how:.3} {}: only there {:.3}; here {e}", ids.len(), f[1] - f[0]);
                }
                3
            }
            (Err(_), false) => 4,
        };
        sum[k] += 1.0;
    }
    for (kind, x) in sums {
        let n = (x[0] + x[1]).max(1.0);
        println!(
            "{kind}: same {}, different {}, only here {}, only there {}, neither {}; ms {:.2} here, {:.2} there",
            x[0],
            x[1],
            x[2],
            x[3],
            x[4],
            x[5] / n,
            x[6] / n
        );
    }
}
