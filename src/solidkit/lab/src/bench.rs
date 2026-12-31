//! How fast, how much memory.

use crate::referee;
use solidkit::combine::{Op, combine};
use solidkit::make::{Detail, ball, cuboid, cylinder};
use solidkit::{Job, Solid, Transform, vec3};
use std::time::Instant;

/// A ball of about `n` triangles.
pub fn ball_of(n: usize, radius: f64) -> Solid {
    let k = ((n as f64 / 8.0).sqrt() / 1.2).round().max(2.0);
    ball(radius, Detail { height: 1e9, angle: 360.0 / (4.0 * k) + 1e-9 }, 1).expect("ball")
}

fn best(n: usize, mut f: impl FnMut() -> f64) -> (f64, f64) {
    let first = f();
    let rest = (0..n).map(|_| f()).fold(f64::INFINITY, f64::min);
    (first, rest.min(first))
}

/// The same numbers in new memory, without the search tree that a solid keeps after its first use.
fn fresh(s: &Solid) -> Solid {
    s.transformed(&Transform::moved(vec3(1e-30, 0.0, 0.0))).expect("copy")
}

pub fn balls(n: usize, against: bool) {
    let a = ball_of(n, 50.0);
    let turned = |x: f64, y: f64, z: f64, deg: f64| {
        a.transformed(&Transform::turned(vec3(0.0, 0.0, 0.0), vec3(1.0, 2.0, 3.0), deg).then(&Transform::moved(vec3(x, y, z))))
            .unwrap()
    };
    for (name, b) in [
        ("half inside", turned(50.0, 3.0, 2.0, 20.0)),
        ("just touching", turned(99.0, 0.5, 0.2, 20.0)),
        ("nearly equal", turned(0.0, 0.0, 0.0, 0.01)),
    ]
    .into_iter()
    .take(if n > 100_000 { 2 } else { 3 })
    {
        println!("{name}: {} and {} triangles", a.triangles().len(), b.triangles().len());
        let theirs = if against { referee::manifold(&referee::OPS.map(|op| (op, a.clone(), b.clone())), 5) } else { Vec::new() };
        for (i, op) in referee::OPS.into_iter().enumerate() {
            let mut out = 0;
            let (x, y) = (fresh(&a), fresh(&b));
            let (first, again) = best(5, || {
                let t = Instant::now();
                out = combine(&x, &y, op, &Job::new()).expect("combine").solid.triangles().len();
                t.elapsed().as_secs_f64() * 1e3
            });
            print!("  {op:?}: first {first:.1} ms, again {again:.1} ms, {out} triangles");
            if let Some(t) = theirs.get(i) {
                print!("   | Manifold: {:.1} ms ({:.0} ms to load both), {} triangles", t.ms, t.load_ms, t.triangles);
            }
            println!();
            solidkit::watch::report();
        }
    }
}

/// A plate with a grid of holes, about 50,000 triangles, and one more hole dragged through it.
pub fn drag(against: bool) {
    let j = Job::new();
    let d = Detail { height: 1e9, angle: 360.0 / 64.0 };
    let mut plate = cuboid(vec3(200.0, 200.0, 5.0), 1).unwrap();
    let mut n = 2;
    for i in 0..14 {
        for k in 0..14 {
            let hole = cylinder(5.0, 9.0, d, n).unwrap().moved(vec3(9.0 + 14.0 * i as f64, 9.0 + 14.0 * k as f64, -2.0)).unwrap();
            plate = combine(&plate, &hole, Op::Cut, &j).unwrap().solid;
            n += 1;
        }
    }
    println!("plate with {} triangles", plate.triangles().len());
    solidkit::watch::report();
    let cutter = cylinder(4.0, 9.0, d, n).unwrap();
    let mut times = Vec::new();
    let mut jobs = Vec::new();
    let mut size = 0;
    for i in 0..240 {
        let w = i as f64 / 240.0 * std::f64::consts::TAU;
        let at = cutter.moved(vec3(100.0 + 71.3 * w.cos(), 100.0 + 71.3 * (2.0 * w).sin(), -2.0)).unwrap();
        let t = Instant::now();
        size = combine(&plate, &at, Op::Cut, &j).unwrap().solid.triangles().len();
        times.push(t.elapsed().as_secs_f64() * 1e3);
        if i % 24 == 0 {
            jobs.push((Op::Cut, plate.clone(), at));
        }
    }
    solidkit::watch::report();
    times.sort_by(f64::total_cmp);
    println!("dragging: middle {:.2} ms, slowest {:.2} ms, {size} triangles", times[120], times[239]);
    if against {
        let t = referee::manifold(&jobs, 3);
        println!("Manifold: middle {:.2} ms, {} triangles", t[t.len() / 2].ms, t[0].triangles);
    }
}

/// Times of everything `cad` asks for often, on one part.
pub fn asks() {
    let j = Job::new();
    let s = ball_of(100_000, 50.0);
    let s = combine(&s, &cuboid(vec3(60.0, 60.0, 60.0), 2).unwrap(), Op::Cut, &j).unwrap().solid;
    let ms = |name: &str, n: usize, f: &mut dyn FnMut()| {
        let t = Instant::now();
        (0..n).for_each(|_| f());
        println!("{name:12} {:9.4} ms", t.elapsed().as_secs_f64() * 1e3 / n as f64);
    };
    println!("{} triangles", s.triangles().len());
    ms("faces", 1, &mut || {
        s.faces();
    });
    ms("picture", 5, &mut || drop(s.picture(&solidkit::Draw::default(), &j)));
    let mut i = 0.0;
    ms("pick", 2000, &mut || {
        i += 0.02;
        {
            let _ = s.pick(solidkit::Ray { from: vec3(i, 40.0 - i, 200.0), dir: vec3(0.01, 0.0, -1.0), spread: 0.01 });
        }
    });
    ms("section", 20, &mut || drop(s.section(vec3(0.0, 0.0, 3.0), vec3(0.1, 0.2, 1.0))));
    ms("check", 2, &mut || drop(s.check(&j)));
    ms("slicer mesh", 5, &mut || drop(s.slicer_mesh()));
    let b = s.to_bytes();
    ms("read bytes", 3, &mut || drop(Solid::from_bytes(&b, &j)));
    ms("volume", 5, &mut || {
        s.volume();
    });
}

/// Direct editing and opening.
pub fn edits() {
    use solidkit::edit;
    use solidkit::open::{OpenOptions, triangles};
    let j = Job::new();
    let ms = |name: &str, n: usize, f: &mut dyn FnMut()| {
        let best = (0..n)
            .map(|_| {
                let t = Instant::now();
                f();
                t.elapsed().as_secs_f64() * 1e3
            })
            .fold(f64::INFINITY, f64::min);
        println!("{name:44} {best:9.3} ms");
    };
    for k in [5, 14] {
        let holes: Vec<Solid> = (0..k * k)
            .map(|i| {
                cylinder(5.0, 9.0, Detail::NORMAL, i as u32 + 2)
                    .unwrap()
                    .moved(vec3(9.0 + 14.0 * (i % k) as f64, 9.0 + 14.0 * (i / k) as f64, -2.0))
                    .unwrap()
            })
            .collect();
        let plate =
            solidkit::combine::cut_all(&cuboid(vec3(14.0 * k as f64 + 4.0, 14.0 * k as f64 + 4.0, 5.0), 1).unwrap(), &holes, &j)
                .unwrap()
                .solid;
        println!("plate: {} faces, {} triangles", plate.faces().len(), plate.triangles().len());
        let near = vec3(0.0, 0.0, 0.0);
        let top = plate.find_face(solidkit::FaceName { step: 1, role: 1, piece: 0 }, near).unwrap();
        let wall = plate.find_face(solidkit::FaceName { step: 7, role: 2, piece: 0 }, near).unwrap();
        ms("  pull the top", 5, &mut || drop(edit::pull(&plate, top, 1.0, 99, &j).unwrap()));
        ms("  resize a hole", 5, &mut || drop(edit::resize_round(&plate, wall, 5.5, Detail::NORMAL, &j).unwrap()));
        ms("  remove a hole", 5, &mut || drop(edit::remove(&plate, &[wall], &j).unwrap()));
        ms("  cut the last hole again", 5, &mut || drop(combine(&plate, &holes[0], Op::Cut, &j).unwrap()));
    }
    let b = ball_of(300_000, 50.0);
    let c: Vec<[f32; 3]> = b.positions().iter().map(|p| [p.x as f32, p.y as f32, p.z as f32]).collect();
    let mut o = None;
    ms("open 300,000 triangles, no faces wanted", 1, &mut || {
        o = Some(triangles(&c, b.triangles(), &OpenOptions { find_faces: false, ..OpenOptions::default() }, &j).unwrap())
    });
    ms("open 300,000 triangles, faces wanted", 1, &mut || {
        drop(triangles(&c, b.triangles(), &OpenOptions::default(), &j).unwrap())
    });
    let o = o.unwrap().solid;
    let drill = cylinder(3.0, 200.0, Detail::NORMAL, 2).unwrap().moved(vec3(1.0, 2.0, -100.0)).unwrap();
    ms("  drill through it, first time", 1, &mut || drop(combine(&o, &drill, Op::Cut, &j).unwrap()));
    ms("  drill through it, again", 5, &mut || drop(combine(&o, &drill, Op::Cut, &j).unwrap()));
}

/// Rounding, beveling, hollowing and pulling, as fast as a hand drags a number.
pub fn changes() {
    use solidkit::edit::{Blend, blend, hollow, pull};
    let j = Job::new();
    let ms = |name: &str, n: usize, f: &mut dyn FnMut() -> usize| {
        let t = Instant::now();
        let k = (0..n).map(|_| f()).last().unwrap_or(0);
        println!("{name:50} {:8.2} ms, {k} triangles", t.elapsed().as_secs_f64() * 1e3 / n as f64);
    };
    let size = |s: solidkit::Result<Solid>| s.map(|s| s.triangles().len()).unwrap_or_else(|e| panic!("{e}"));
    for (what, d) in [("while dragging", Detail::DRAG), ("normal", Detail::NORMAL)] {
        println!("{what}");
        let block = cuboid(vec3(60.0, 40.0, 20.0), 1).unwrap();
        let all: Vec<u32> = (0..12).collect();
        let round = Blend::Round { radius: 3.0 };
        ms("block, one edge round", 200, &mut || size(blend(&block, &all[..1], &round, d, 9, &j)));
        ms("block, all edges round", 100, &mut || size(blend(&block, &all, &round, d, 9, &j)));
        ms("block, all edges beveled", 100, &mut || size(blend(&block, &all, &Blend::Bevel { distance: 3.0 }, d, 9, &j)));
        ms("block, open on top, walls of 2 mm", 200, &mut || size(hollow(&block, &[1], 2.0, 9, &j)));
        let soft = blend(&block, &all, &round, d, 9, &j).unwrap();
        ms("the round block, closed, walls of 2 mm", 50, &mut || size(hollow(&soft, &[], 2.0, 10, &j)));
        ms("the round block, open on top", 50, &mut || size(hollow(&soft, &[1], 2.0, 10, &j)));
        ms("the round block, walls of 4 mm", 20, &mut || size(hollow(&soft, &[], 4.0, 10, &j)));
        ms("the round block, top pulled", 100, &mut || size(pull(&soft, 1, 2.0, 10, &j)));
        ms("too large a radius, with the largest one that fits", 5, &mut || {
            blend(&block, &all, &Blend::Round { radius: 12.0 }, d, 9, &j).err().map_or(0, |_| 0)
        });
    }
    let d = Detail { height: 1e9, angle: 360.0 / 64.0 };
    let mut plate = cuboid(vec3(200.0, 200.0, 5.0), 1).unwrap();
    for i in 0..196 {
        let at = vec3(9.0 + 14.0 * (i % 14) as f64, 9.0 + 14.0 * (i / 14) as f64, -2.0);
        plate = combine(&plate, &cylinder(5.0, 9.0, d, i + 2).unwrap().moved(at).unwrap(), Op::Cut, &j).unwrap().solid;
    }
    println!("plate with 196 holes, {} triangles", plate.triangles().len());
    let find = |f: &dyn Fn(&solidkit::Edge) -> bool| plate.edges().iter().position(f).unwrap() as u32;
    let line = find(&|e| e.length > 199.0 && e.center.z > 4.9);
    let ring = find(&|e| e.closed && e.center.z > 4.9);
    let round = Blend::Round { radius: 1.5 };
    ms("one edge round", 30, &mut || size(blend(&plate, &[line], &round, Detail::DRAG, 999, &j)));
    ms("the rim of one hole round", 30, &mut || size(blend(&plate, &[ring], &round, Detail::DRAG, 999, &j)));
    let rims: Vec<u32> = (0..plate.edges().len() as u32).filter(|&e| plate.edges()[e as usize].center.z > 4.9).collect();
    ms("the whole upper side round", 2, &mut || size(blend(&plate, &rims, &round, Detail::DRAG, 999, &j)));
    ms("open below, walls of 1 mm", 3, &mut || size(hollow(&plate, &[0], 1.0, 999, &j)));
}
