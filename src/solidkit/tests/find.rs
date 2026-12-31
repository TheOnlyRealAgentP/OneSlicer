//! Recognizing the faces of meshes whose true faces are known.

use solidkit::combine::{cut, cut_all, join, join_all};
use solidkit::edit::{features, remove, resize_round};
use solidkit::make::{Detail, Extrude, Hole, Path2, Region, ball, cuboid, cylinder, extrude, hole, revolve, wedge};
use solidkit::open::{OpenOptions, Opened, Reason, triangles};
use solidkit::rng::Rng;
use solidkit::{Job, Kind, Solid, Surface, Transform, Vec3, vec2, vec3};

fn at(s: Solid, x: f64, y: f64, z: f64) -> Solid {
    s.moved(vec3(x, y, z)).unwrap()
}

/// Parts as people print them.
fn models(d: Detail) -> Vec<(&'static str, Solid)> {
    let j = Job::new();
    let b = |x, y, z| cuboid(vec3(x, y, z), 1).unwrap();
    let c = |r, h| cylinder(r, h, d, 2).unwrap();
    let down = Hole { radius: 1.7, depth: 20.0, tip_angle: 0.0, countersink: Some((3.4, 90.0)), counterbore: None };
    let blind = Hole { radius: 2.0, depth: 5.0, tip_angle: 118.0, countersink: None, counterbore: None };
    let hex: Vec<_> = (0..6).map(|i| solidkit::geom::sin_cos_deg(60.0 * i as f64)).map(|(s, c)| vec2(3.2 * c, 3.2 * s)).collect();
    let nut = extrude(&Region::new(vec![Path2::polygon(&hex)]), &Extrude::straight(9.0), d, 3, &j).unwrap();
    let plate = cut_all(
        &b(60.0, 40.0, 5.0),
        &[
            at(c(2.5, 9.0), 8.0, 8.0, -1.0),
            at(c(5.0, 9.0), 30.0, 20.0, -1.0),
            at(c(1.6, 9.0), 52.0, 32.0, -1.0),
            at(c(1.6, 9.0), 52.0, 8.0, -1.0),
        ],
        &j,
    )
    .unwrap()
    .solid;
    let sunk = cut_all(
        &b(40.0, 30.0, 8.0),
        &[at(hole(&down, 1.0, d, 3, &j).unwrap(), 10.0, 15.0, 8.0), at(hole(&blind, 1.0, d, 4, &j).unwrap(), 28.0, 15.0, 8.0)],
        &j,
    )
    .unwrap()
    .solid;
    let rib = wedge(vec3(15.0, 3.0, 15.0), 0.0, 5).unwrap();
    let bracket = join_all(&[b(30.0, 20.0, 4.0), b(4.0, 20.0, 30.0), at(rib, 3.0, 8.0, 3.0)], &j).unwrap().solid;
    let pocket = cut(&b(20.0, 20.0, 12.0), &at(nut, 10.0, 10.0, 6.0), &j).unwrap().solid;
    let shaft = revolve(
        &Region::new(vec![
            Path2::new(vec2(0.0, 0.0))
                .line(vec2(8.0, 0.0))
                .line(vec2(8.0, 10.0))
                .arc(vec2(8.0, 14.0), -1.0)
                .line(vec2(8.0, 20.0))
                .line(vec2(5.0, 20.0))
                .line(vec2(5.0, 40.0))
                .line(vec2(4.0, 41.0))
                .line(vec2(0.0, 41.0))
                .line(vec2(0.0, 0.0)),
        ]),
        360.0,
        d,
        1,
        &j,
    )
    .unwrap();
    // A box with rounded upright edges.
    let r = Path2::new(vec2(3.0, 0.0))
        .line(vec2(27.0, 0.0))
        .arc(vec2(30.0, 3.0), 0.41421356237309503)
        .line(vec2(30.0, 17.0))
        .arc(vec2(27.0, 20.0), 0.41421356237309503)
        .line(vec2(3.0, 20.0))
        .arc(vec2(0.0, 17.0), 0.41421356237309503)
        .line(vec2(0.0, 3.0))
        .arc(vec2(3.0, 0.0), 0.41421356237309503);
    let round = extrude(&Region::new(vec![r]), &Extrude::straight(10.0), d, 1, &j).unwrap();
    let elbow =
        revolve(&Region::new(vec![Path2::circle(vec2(15.0, 0.0), 5.0), Path2::circle(vec2(15.0, 0.0), 3.5)]), 90.0, d, 1, &j)
            .unwrap();
    let dome = join(&b(40.0, 40.0, 4.0), &at(ball(12.0, d, 2).unwrap(), 20.0, 20.0, 4.0), &j).unwrap().solid;
    let draft = extrude(
        &Region::new(vec![Path2::rectangle(vec2(0.0, 0.0), vec2(30.0, 20.0))]),
        &Extrude { height: 15.0, taper: 3.0, twist: 0.0 },
        d,
        1,
        &j,
    )
    .unwrap();
    vec![
        ("plate", plate),
        ("sunk", sunk),
        ("bracket", bracket),
        ("pocket", pocket),
        ("shaft", shaft),
        ("round", round),
        ("elbow", elbow),
        ("dome", dome),
        ("draft", draft),
    ]
}

fn open(s: &Solid, grid: f64, o: &OpenOptions) -> Opened {
    let c: Vec<[f32; 3]> = s
        .triangles()
        .iter()
        .flatten()
        .map(|&v| s.positions()[v as usize])
        .map(|p| [p.x, p.y, p.z].map(|x| if grid > 0.0 { ((x / grid).round() * grid) as f32 } else { x as f32 }))
        .collect();
    let i: Vec<[u32; 3]> = (0..c.len() as u32 / 3).map(|k| [3 * k, 3 * k + 1, 3 * k + 2]).collect();
    triangles(&c, &i, o, &Job::new()).unwrap()
}

fn radius(s: &Surface) -> f64 {
    match s {
        Surface::Cylinder { radius, .. } | Surface::Sphere { radius, .. } => *radius,
        Surface::Torus { minor, .. } => *minor,
        Surface::Cone { half_angle, .. } => half_angle.to_degrees(),
        _ => 0.0,
    }
}

/// True faces found with the right kind and numbers, true faces, faces found in all; the largest error of a radius.
fn compare(truth: &Solid, got: &Solid) -> (usize, usize, usize, f64) {
    let mut taken = vec![false; got.faces().len()];
    let (mut hit, mut off) = (0, 0.0f64);
    for f in truth.faces() {
        let r = radius(&f.surface);
        let found = (0..taken.len()).find(|&i| {
            let g = &got.faces()[i];
            !taken[i]
                && g.surface.kind() == f.surface.kind()
                && g.hollow == f.hollow
                && (radius(&g.surface) - r).abs() < 0.03
                && g.center.distance(f.center) < 0.1
                && (g.area / f.area - 1.0).abs() < 0.03
        });
        if let Some(i) = found {
            taken[i] = true;
            hit += 1;
            // Angles of small cones are known less well.
            let e = (radius(&got.faces()[i].surface) - r).abs();
            off = off.max(if f.surface.kind() == Kind::Cone { e * 0.03 } else { e });
        }
    }
    (hit, truth.faces().len(), taken.len(), off)
}

#[test]
fn known_parts() {
    let mut bad = Vec::new();
    let turn = Transform::turned(vec3(1.0, 2.0, 3.0), vec3(1.0, -2.0, 0.7), 37.0);
    for (fine, d) in [
        ("coarse", Detail { height: 9.0, angle: 22.5 }),
        ("usual", Detail::NORMAL),
        ("fine", Detail { height: 0.001, angle: 4.0 }),
    ] {
        for (name, s) in models(d) {
            for (how, s, grid) in
                [("", s.clone(), 0.0), (" crooked", s.transformed(&turn).unwrap(), 0.0), (" 0.001", s.clone(), 0.001)]
            {
                let o = open(&s, grid, &OpenOptions::default());
                let (hit, of, all, off) = compare(&s, &o.solid);
                if (hit < of || all > of) && std::env::var_os("SHOW").is_some() {
                    for f in s.faces().iter().chain(o.solid.faces()) {
                        println!(
                            "SEE {name} {:?} r {} hollow {} area {} center {:?}",
                            f.surface.kind(),
                            radius(&f.surface),
                            f.hollow,
                            f.area,
                            f.center
                        );
                    }
                }
                assert!(
                    o.report.largest_distance <= 3.0 * o.report.tolerance + 1e-9
                        && o.solid.check(&Job::new()).unwrap().is_clean()
                );
                assert!((o.solid.volume() / s.volume() - 1.0).abs() < 1e-3);
                if hit < of || all > of || off > 0.001 + grid {
                    bad.push(format!("{name} {fine}{how}: {hit} of {of}, {all} faces, off {off}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} bad: {bad:#?}", bad.len());
}

#[test]
fn figures_stay_meshes() {
    let mut r = Rng::new(5);
    let w: Vec<Vec3> = (0..6).map(|_| vec3(r.range(-0.4, 0.4), r.range(-0.4, 0.4), r.range(-0.4, 0.4))).collect();
    let s = ball(20.0, Detail { height: 0.01, angle: 4.0 }, 1).unwrap();
    let lumpy = |p: Vec3| p * (1.0 + 0.05 * w.iter().enumerate().map(|(i, k)| (p.dot(*k) + i as f64).sin()).sum::<f64>());
    let c: Vec<[f32; 3]> = s.positions().iter().map(|&p| lumpy(p)).map(|p| [p.x as f32, p.y as f32, p.z as f32]).collect();
    let t = std::time::Instant::now();
    let o = triangles(&c, s.triangles(), &OpenOptions::default(), &Job::new()).unwrap();
    println!("SEE lumpy {} triangles {:?} {:?}", s.triangles().len(), o.report.kept_as_mesh, t.elapsed());
    assert_eq!((o.solid.faces().len(), o.report.kept_as_mesh), (1, Some(Reason::NothingFound)));
}

/// The way of a person: open a downloaded file, make a hole larger, take another one away.
#[test]
fn a_downloaded_plate_is_edited() {
    let j = Job::new();
    let s = models(Detail::NORMAL).swap_remove(0).1;
    let o = open(&s, 0.0, &OpenOptions { step: 1, ..OpenOptions::default() });
    let f = features(&o.solid);
    assert_eq!(f.len(), 4);
    let big = f.iter().find(|f| f.radius == Some(5.0)).unwrap();
    let wall = *big.faces.iter().find(|&&w| o.solid.faces()[w as usize].surface.kind() == Kind::Cylinder).unwrap();
    let t = resize_round(&o.solid, wall, 6.0, Detail::NORMAL, &j).unwrap();
    assert_eq!(t.faces().len(), o.solid.faces().len());
    let small = features(&t).into_iter().find(|f| f.radius == Some(2.5)).unwrap();
    let u = remove(&t, &small.faces, &j).unwrap();
    assert!(u.check(&j).unwrap().is_clean() && features(&u).len() == 3);
}

/// Random parts, saved like files: nothing may get worse, and nearly everything is recognized.
#[test]
fn random_parts_survive() {
    let j = Job::new();
    let (mut faces, mut found, mut meshes) = (0, 0, 0);
    // MANY=10 tries a thousand.
    let many: u64 = std::env::var("MANY").ok().and_then(|m| m.parse().ok()).unwrap_or(1);
    for seed in 0..100 * many {
        let mut r = Rng::new(seed ^ 0xf1d);
        let d = Detail { height: [0.05, 0.01, 0.003][r.below(3) as usize], angle: [24.0, 12.0, 6.0][r.below(3) as usize] };
        let mut s = cuboid(vec3(30.0, 24.0, 12.0), 1).unwrap();
        for k in 0..2 + r.below(5) {
            let p = vec3(r.below(30) as f64, r.below(24) as f64, r.below(12) as f64);
            let size = 1.0 + r.below(8) as f64 * 0.5;
            let tool = match r.below(5) {
                0 => cuboid(vec3(size * 2.0, size, 5.0), k + 2),
                1 => ball(size, d, k + 2),
                2 => wedge(vec3(size, size, size), size * 0.5, k + 2),
                _ => cylinder(size, 14.0, d, k + 2),
            };
            let tool = tool.unwrap().moved(p).unwrap();
            s = if r.chance(0.6) { cut(&s, &tool, &j) } else { join(&s, &tool, &j) }.unwrap().solid;
        }
        if r.chance(0.5) {
            s = s
                .transformed(&Transform::turned(vec3(1.0, 2.0, 3.0), vec3(r.unit(), r.unit(), 1.0), r.range(0.0, 360.0)))
                .unwrap();
        }
        let grid = [0.0, 0.0, 0.001][r.below(3) as usize];
        let o = open(&s, grid, &OpenOptions::default());
        let c = o.solid.check(&j).unwrap();
        assert!(c.crossings == 0 && c.misplaced_shells == 0, "seed {seed}: {c:?}");
        assert!((o.solid.volume() / s.volume() - 1.0).abs() < 2e-3, "seed {seed}: {} {}", o.solid.volume(), s.volume());
        let gone = o.solid.deviation_from(&s, &j).unwrap();
        assert!(
            gone.largest < 6.0 * o.report.tolerance + 2.0 * grid + 1e-6,
            "seed {seed}: off by {} with tolerance {}",
            gone.largest,
            o.report.tolerance
        );
        meshes += o.report.kept_as_mesh.is_some() as usize;
        let (hit, of, _, _) = compare(&s, &o.solid);
        faces += of;
        found += hit;
    }
    println!("SEE {found} of {faces} faces, {meshes} stayed meshes");
    assert!(meshes < 4 && found * 100 > faces * 90, "{found} of {faces} faces, {meshes} stayed meshes");
}

/// A boat with everything that makes 3DBenchy hard, but made here: a sculpted hull with fine triangles, a flat deck, a chimney
/// with a hole and a box on it, all rounded to 0.001 mm and then moved by half of that.
fn boat() -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let j = Job::new();
    let s = ball(20.0, Detail { height: 0.004, angle: 3.0 }, 1).unwrap();
    // Longer to the front, narrower to the back, with a keel: no part of it is a ring or a cylinder.
    let hull = |p: Vec3| {
        let x = p.x * if p.x > 0.0 { 1.7 } else { 1.3 };
        let y = p.y * (0.62 + 0.004 * p.x - 0.0001 * p.x * p.x) * (1.0 + 0.02 * p.z);
        vec3(x, y, p.z * (0.8 + 0.006 * p.x) + 0.004 * p.y * p.y)
    };
    let c: Vec<[f32; 3]> = s.positions().iter().map(|&p| hull(p)).map(|p| [p.x as f32, p.y as f32, p.z as f32]).collect();
    let hull = triangles(&c, s.triangles(), &OpenOptions { find_faces: false, ..Default::default() }, &j).unwrap().solid;
    let d = Detail { height: 0.002, angle: 3.0 };
    let hull = cut(&hull, &at(cuboid(vec3(100.0, 100.0, 40.0), 2).unwrap(), -50.0, -50.0, 0.0), &j).unwrap().solid;
    let chimney = at(cylinder(3.0, 14.0, d, 3).unwrap(), -8.0, 0.0, -2.0);
    let hole = at(cylinder(1.6, 14.0, d, 4).unwrap(), -8.0, 0.0, 4.0);
    let block = at(cuboid(vec3(9.0, 7.0, 7.0), 5).unwrap(), 4.0, -3.5, -2.0);
    let all = cut(&join_all(&[hull, chimney, block], &j).unwrap().solid, &hole, &j).unwrap().solid;
    let round = |x: f64, by: f64| ((x * 1000.0).round() * 0.001 + by) as f32;
    (
        all.positions().iter().map(|p| [round(p.x, 110.0005), round(p.y, 110.0), round(p.z, 20.0)]).collect(),
        all.triangles().to_vec(),
    )
}

#[test]
fn a_sculpted_hull_stays_in_one_piece() {
    let (c, i) = boat();
    let t = std::time::Instant::now();
    let o = triangles(&c, &i, &OpenOptions::default(), &Job::new()).unwrap();
    let s = &o.solid;
    let mut kinds: Vec<(Kind, f64)> = s.faces().iter().map(|f| (f.surface.kind(), f.area)).collect();
    kinds.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("SEE boat {} triangles, {} faces, {:?}, {kinds:.1?}", i.len(), s.faces().len(), t.elapsed());
    assert!(o.report.doubt.is_none() && o.report.unresolved.is_empty());
    assert!(o.report.tolerance > 0.001, "the grid was not seen: {}", o.report.tolerance);
    assert!(s.faces().len() < 20, "{} faces", s.faces().len());
    let area = |k: Kind| s.faces().iter().filter(|f| f.surface.kind() == k).map(|f| f.area).fold(0.0, f64::max);
    let free: f64 = s.faces().iter().filter(|f| f.surface.kind() == Kind::Free).map(|f| f.area).sum();
    assert!(area(Kind::Free) > 0.99 * free && free > 0.5 * s.area(), "the hull is {} of {free}", area(Kind::Free));
    // The chimney goes all the way around, with its hole, and the deck is whole.
    for (r, h) in [(3.0, 12.0), (1.6, 8.0)] {
        let f = s.faces().iter().find(|f| matches!(f.surface, Surface::Cylinder { radius, .. } if (radius - r).abs() < 0.002));
        let whole = 2.0 * std::f64::consts::PI * r * h;
        assert!(f.is_some_and(|f| (f.area / whole - 1.0).abs() < 0.01), "radius {r}: {f:?}");
    }
    let deck = s.faces().iter().find(|f| f.surface.kind() == Kind::Plane && (f.center.z - 20.0).abs() < 1e-3).unwrap();
    assert!(deck.area > 0.6 * 33.0 * 20.0, "deck {}", deck.area);
    // And it can be worked with: a wider hole, a shorter block.
    let j = Job::new();
    let hole = (0..s.faces().len() as u32).find(|&f| s.faces()[f as usize].hollow).unwrap();
    let wide = resize_round(s, hole, 2.0, Detail::DRAG, &j).unwrap();
    assert!(wide.volume() < s.volume() && wide.check(&j).unwrap().crossings == 0);
}

/// A figure with a flat base and a hole: these two can be used, the rest is one free form.
#[test]
fn the_base_of_a_figure() {
    let j = Job::new();
    let s = ball(20.0, Detail { height: 0.004, angle: 3.0 }, 1).unwrap();
    let c: Vec<[f32; 3]> = s
        .positions()
        .iter()
        .map(|p| *p * (1.0 + 0.06 * (p.x * 0.17).sin() + 0.05 * (p.y * 0.21 + 1.0).cos() + 0.04 * (p.z * 0.13 + p.x * 0.1).sin()))
        .map(|p| [p.x as f32, p.y as f32, p.z as f32])
        .collect();
    let s = triangles(&c, s.triangles(), &OpenOptions { find_faces: false, ..Default::default() }, &j).unwrap().solid;
    let s = cut(&s, &at(cuboid(vec3(100.0, 100.0, 20.0), 2).unwrap(), -50.0, -50.0, -34.0), &j).unwrap().solid;
    let s = cut(&s, &at(cylinder(2.5, 20.0, Detail::DRAG, 3).unwrap(), 0.0, 0.0, -20.0), &j).unwrap().solid;
    let o = open(&s, 0.001, &OpenOptions::default());
    let list: Vec<(Kind, f64)> = o.solid.faces().iter().map(|f| (f.surface.kind(), f.area)).collect();
    println!("SEE figure {} triangles, {:?} {list:.1?}", s.triangles().len(), o.report.kept_as_mesh);
    let of = |k: Kind| list.iter().filter(|x| x.0 == k).count();
    assert!(of(Kind::Free) == 1 && of(Kind::Plane) >= 1 && of(Kind::Cylinder) == 1 && list.len() < 8, "{list:.1?}");
}

/// A rounded outline pulled upward falls into narrow strips, but those stay flat faces: they can be pulled and made hollow.
#[test]
fn outlines_pulled_upward_stay_faces() {
    let n = 90;
    let p = |i: usize| {
        let a = i as f64 / n as f64 * std::f64::consts::TAU;
        let r = 20.0 + 4.0 * (3.0 * a).sin() + 1.5 * (5.0 * a).cos();
        vec2(r * a.cos(), r * a.sin())
    };
    let points: Vec<_> = (0..n).map(p).collect();
    let region = Region::new(vec![Path2::polygon(&points)]);
    let s = extrude(&region, &Extrude::straight(15.0), Detail::DRAG, 1, &Job::new()).unwrap();
    let o = open(&s, 0.001, &OpenOptions::default());
    assert!(o.solid.faces().iter().all(|f| f.surface.kind() != Kind::Free), "{:?}", o.report.share);
}
