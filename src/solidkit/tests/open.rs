//! Broken meshes in, sound solids out.

use solidkit::combine::{cut, join, join_all};
use solidkit::make::{Detail, ball, cone, cuboid, cylinder, ring, tube};
use solidkit::open::{OpenOptions, Repair, Unit, UnitReason, file_bytes, triangles};
use solidkit::rng::Rng;
use solidkit::{ErrorKind, Job, Solid, Transform, Vec3, vec3};

type Tri = [[f32; 3]; 3];

/// Loose triangles with 32 bit numbers, like in an STL file.
fn loose(s: &Solid) -> Vec<Tri> {
    s.triangles().iter().map(|t| t.map(|v| s.positions()[v as usize]).map(|p| [p.x as f32, p.y as f32, p.z as f32])).collect()
}
fn no_find() -> OpenOptions {
    OpenOptions { find_faces: false, unit: Unit::Millimeter, ..OpenOptions::default() }
}
fn try_open(t: &[Tri]) -> solidkit::Result<solidkit::open::Opened> {
    let c: Vec<[f32; 3]> = t.iter().flatten().copied().collect();
    let i: Vec<[u32; 3]> = (0..t.len() as u32).map(|k| [3 * k, 3 * k + 1, 3 * k + 2]).collect();
    triangles(&c, &i, &no_find(), &Job::new())
}
fn stl(t: &[Tri]) -> Vec<u8> {
    let mut b = vec![b'x'; 80];
    b.extend((t.len() as u32).to_le_bytes());
    for t in t {
        b.extend([0; 12]);
        t.iter().flatten().for_each(|x| b.extend(x.to_le_bytes()));
        b.extend([0; 2]);
    }
    b
}
fn turn(seed: u64) -> Transform {
    let mut r = Rng::new(seed ^ 0x77);
    Transform::turned(Vec3::ZERO, vec3(r.range(-1.0, 1.0), r.range(-1.0, 1.0), 1.0), r.range(0.0, 360.0))
        .then(&Transform::moved(vec3(r.range(-30.0, 30.0), 5.0, 9.0)))
}
fn part(r: &mut Rng, d: Detail) -> Solid {
    let j = Job::new();
    let s = match r.below(6) {
        0 => cuboid(vec3(10.0, 8.0, 6.0), 1),
        1 => cylinder(5.0, 7.0, d, 1),
        2 => ball(6.0, d, 1),
        3 => ring(7.0, 2.5, d, 1),
        4 => tube(6.0, 4.0, 5.0, d, 1),
        _ => cone(5.0, 2.0, 8.0, d, 1),
    }
    .unwrap();
    if r.chance(0.5) {
        s
    } else {
        cut(&s, &cuboid(vec3(4.0, 30.0, 3.0), 2).unwrap().moved(vec3(1.0, -10.0, 2.0)).unwrap(), &j).unwrap().solid
    }
}

#[test]
fn a_sound_mesh_comes_through_unchanged() {
    for seed in 0..200 {
        if std::env::var("ONLY").is_ok_and(|v| v != seed.to_string()) {
            continue;
        }
        let mut r = Rng::new(seed);
        let s = part(&mut r, Detail::NORMAL).transformed(&turn(seed)).unwrap();
        let o = try_open(&loose(&s)).unwrap();
        assert!(o.report.repairs.is_empty(), "seed {seed}: {:?}", o.report);
        assert_eq!((o.solid.triangles().len(), o.solid.positions().len()), (s.triangles().len(), s.positions().len()));
        assert!((o.solid.volume() / s.volume() - 1.0).abs() < 1e-5);
    }
}

#[test]
fn damage_is_repaired() {
    let mut kinds = [0; 9];
    for seed in 0..3000 {
        if std::env::var("ONLY").is_ok_and(|v| v != seed.to_string()) {
            continue;
        }
        let mut r = Rng::new(seed);
        let s = part(&mut r, Detail { height: 0.05, angle: 20.0 }).transformed(&turn(seed)).unwrap();
        let (v, a) = (s.volume(), s.area());
        let mut t = loose(&s);
        let n = t.len() as u32;
        let mut slack = 1e-4 * v;
        for _ in 0..1 + r.below(3) {
            let k = r.below(9) as usize;
            kinds[k] += 1;
            if std::env::var("ONLY").is_ok() {
                println!("SEE kind {k} n {}", t.len());
            }
            let i = r.below(t.len() as u32) as usize;
            match k {
                0 => {
                    // A missing triangle in a round face leaves a flat lid.
                    let p = t[i].map(|p| vec3(p[0] as f64, p[1] as f64, p[2] as f64));
                    slack += 0.02 * a + Some((p[1] - p[0]).cross(p[2] - p[0]).length()).filter(|x| x.is_finite()).unwrap_or(0.0);
                    t.swap_remove(i);
                }
                1 => t.push(t[i]),
                2 => {
                    for _ in 0..n / 5 {
                        let i = r.below(t.len() as u32) as usize;
                        t[i].swap(1, 2);
                    }
                }
                3 => t.push([t[i][0], t[i][0], t[i][1]]),
                4 => t.push([[f32::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, f32::INFINITY, 0.0]]),
                5 => {
                    // Corners that do not meet exactly.
                    t.iter_mut().flatten().flatten().for_each(|x| *x += r.range(-2e-5, 2e-5) as f32);
                    slack += 1e-3 * a;
                }
                6 => {
                    // A corner in the middle of a neighbor's side.
                    let [p, q, c] = t[i];
                    let m = [0, 1, 2].map(|k| (p[k] + q[k]) * 0.5);
                    t[i] = [p, m, c];
                    t.push([m, q, c]);
                }
                7 => {
                    for k in (1..t.len()).rev() {
                        t.swap(k, r.below(k as u32 + 1) as usize);
                    }
                }
                _ => t.iter_mut().for_each(|t| t.swap(1, 2)),
            }
        }
        let o = try_open(&t).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        assert!(
            (o.solid.volume() - v).abs() <= slack,
            "seed {seed}: {} instead of {v}, allowed {slack}, {:?}",
            o.solid.volume(),
            o.report
        );
    }
    assert!(kinds.iter().all(|&k| k > 300));
}

#[test]
fn overlapping_shells_become_their_union() {
    let j = Job::new();
    for seed in 0..1500 {
        if std::env::var("ONLY").is_ok_and(|v| v != seed.to_string()) {
            continue;
        }
        let mut r = Rng::new(seed ^ 0x51);
        let d = Detail { height: 0.1, angle: 30.0 };
        let grid = r.chance(0.5);
        let n = 2 + r.below(3);
        let t = if r.chance(0.5) { turn(seed) } else { Transform::IDENTITY };
        let list: Vec<Solid> = (0..n)
            .map(|_| {
                let c = |r: &mut Rng| if grid { r.below(7) as f64 - 3.0 } else { r.range(-4.0, 4.0) };
                part(&mut r, d).moved(vec3(c(&mut r), c(&mut r), c(&mut r))).unwrap().transformed(&t).unwrap()
            })
            .collect();
        let want = join_all(&list, &j).unwrap().solid;
        let soup: Vec<Tri> = list.iter().flat_map(loose).collect();
        let o = try_open(&soup).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        let (v, w) = (o.solid.volume(), want.volume());
        assert!((v - w).abs() < 1e-4 * w, "seed {seed}: {v} instead of {w}, {:?}", o.report);
        let c = o.solid.check(&j).unwrap();
        assert!(c.crossings == 0 && c.misplaced_shells == 0, "seed {seed}: {c:?}");
    }
}

#[test]
fn a_shell_that_runs_through_itself() {
    let j = Job::new();
    // A bar, cut into slices and bent into a spiral whose windings overlap.
    let slices = 72;
    let bend = |p: Vec3, wide: f64| {
        let w = p.x * 0.16;
        let r = 6.0 + wide * p.x / 72.0 + p.y;
        vec3(r * w.cos(), r * w.sin(), p.z)
    };
    for (wide, h) in [(1.5, 2.0), (3.0, 1.0), (0.4, 3.0), (9.0, 1.0)] {
        let slice = |i: usize| {
            let mut t = Vec::new();
            let b = cuboid(vec3(1.0, 2.0, h), 1).unwrap().moved(vec3(i as f64, 0.0, 0.0)).unwrap();
            for v in b.triangles() {
                t.push(v.map(|v| bend(b.positions()[v as usize], wide)).map(|p| [p.x as f32, p.y as f32, p.z as f32]));
            }
            t
        };
        let parts: Vec<Solid> = (0..slices).map(|i| try_open(&slice(i)).unwrap().solid).collect();
        let want = join_all(&parts, &j).unwrap().solid.volume();
        // One skin: the walls between the slices cancel each other.
        let skin: Vec<Tri> = (0..slices).flat_map(slice).collect();
        let o = try_open(&skin).unwrap_or_else(|e| panic!("{wide} {h}: {e}"));
        assert!((o.solid.volume() / want - 1.0).abs() < 1e-3, "{wide} {h}: {} instead of {want}", o.solid.volume());
        assert_eq!(o.solid.check(&j).unwrap().crossings, 0);
        assert!(wide > 8.0 || o.report.count(Repair::CrossingsResolved) > 0);
    }
}

#[test]
fn shells_inside_shells() {
    let outer = cuboid(Vec3::splat(20.0), 1).unwrap();
    let inner = ball(5.0, Detail::NORMAL, 2).unwrap().moved(Vec3::splat(10.0)).unwrap();
    let back = |t: Vec<Tri>| t.into_iter().map(|t| [t[0], t[2], t[1]]).collect::<Vec<_>>();
    let vol = |parts: [Vec<Tri>; 2]| try_open(&parts.concat()).unwrap().solid.volume();
    let hollow = 8000.0 - inner.volume();
    assert!((vol([loose(&outer), back(loose(&inner))]) - hollow).abs() < 0.1);
    // The whole file inside out.
    assert!((vol([back(loose(&outer)), loose(&inner)]) - hollow).abs() < 0.1);
    // Solid in solid: nothing but solid.
    assert!((vol([loose(&outer), loose(&inner)]) - 8000.0).abs() < 0.1);
}

#[test]
fn sides_with_four_triangles() {
    // Two boxes that share an edge, and two that share a corner, welded into one mesh.
    for at in [vec3(5.0, 5.0, 0.0), vec3(5.0, 5.0, 5.0), vec3(5.0, 0.0, 0.0)] {
        let a = cuboid(Vec3::splat(5.0), 1).unwrap();
        let o = try_open(&[loose(&a), loose(&a.moved(at).unwrap())].concat()).unwrap();
        assert!((o.solid.volume() - 250.0).abs() < 1e-3);
    }
}

#[test]
fn units() {
    let s = cylinder(20.0, 30.0, Detail::NORMAL, 1).unwrap();
    let auto = OpenOptions { unit: Unit::Auto, ..no_find() };
    for (by, unit) in [(1.0, Unit::Millimeter), (1.0 / 25.4, Unit::Inch), (0.001, Unit::Meter)] {
        let t = s.transformed(&Transform::scaled(Vec3::splat(by))).unwrap();
        let o = file_bytes(&stl(&loose(&t)), &auto, &Job::new()).unwrap();
        assert_eq!(o.report.unit, unit);
        assert!((o.solid.volume() / s.volume() - 1.0).abs() < 1e-4);
    }
    let o = file_bytes(&stl(&loose(&s)), &OpenOptions { unit: Unit::Inch, ..no_find() }, &Job::new()).unwrap();
    assert_eq!((o.report.unit, o.report.unit_reason), (Unit::Inch, UnitReason::Asked));
}

#[test]
fn what_is_not_a_solid_is_refused() {
    let bad = |t: &[Tri]| try_open(t).unwrap_err().kind;
    assert_eq!(bad(&[]), ErrorKind::NotPossible);
    let sheet =
        vec![[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]], [[0.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]]];
    assert_eq!(bad(&sheet), ErrorKind::NotPossible);
    assert!(triangles(&[[0.0; 3]], &[[0, 1, u32::MAX]], &no_find(), &Job::new()).is_err());
}

fn text_files(s: &Solid) -> Vec<(&'static str, Vec<u8>)> {
    let mut ascii = String::from("solid part\n");
    for t in loose(s) {
        ascii += "facet normal 0 0 0\n outer loop\n";
        t.iter().for_each(|p| ascii += &format!("  vertex {:e} {} {}\n", p[0], p[1], p[2]));
        ascii += " endloop\nendfacet\n";
    }
    ascii += "endsolid part\n";
    let mut obj = String::from("# comment\no part\n");
    s.positions().iter().for_each(|p| obj += &format!("v {:.6} {:.6} {:.6}\n", p.x, p.y, p.z));
    let n = s.positions().len() as i64;
    s.triangles().iter().enumerate().for_each(|(i, t)| {
        obj += &if i % 2 == 0 {
            format!("f {}/1/1 {}//2 {}\n", t[0] + 1, t[1] + 1, t[2] + 1)
        } else {
            format!("f {} \\\n {} {}\n", t[0] as i64 - n, t[1] as i64 - n, t[2] as i64 - n)
        }
    });
    let mut xml = String::from(
        "<?xml version=\"1.0\"?><model unit=\"centimeter\" xmlns:m=\"x\"><!-- <vertex/> --><resources><object id=\"1\" type=\"model\"><mesh><vertices>",
    );
    s.positions().iter().for_each(|p| xml += &format!("<vertex x=\"{}\" y='{}' z=\"{}\" />", p.x / 10.0, p.y / 10.0, p.z / 10.0));
    xml += "</vertices><triangles>";
    s.triangles().iter().for_each(|t| xml += &format!("<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>", t[0], t[1], t[2]));
    xml += "</triangles></mesh></object><object id=\"2\"><components><component objectid=\"1\" transform=\"1 0 0 0 1 0 0 0 1 100 0 0\"/><component objectid=\"1\"/></components></object></resources><build><item objectid=\"2\"/></build></model>";
    vec![
        ("stl", stl(&loose(s))),
        ("ascii", ascii.into_bytes()),
        ("obj", obj.into_bytes()),
        ("3mf", zip(&[("_rels/.rels", b"<Relationships/>"), ("3D/3dmodel.model", xml.as_bytes())])),
    ]
}

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut b, mut dir) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let at = b.len() as u32;
        let head = |v: &mut Vec<u8>| {
            v.extend([20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            v.extend((data.len() as u32).to_le_bytes());
            v.extend((data.len() as u32).to_le_bytes());
            v.extend((name.len() as u16).to_le_bytes());
            v.extend([0, 0]);
        };
        b.extend(b"PK\x03\x04");
        head(&mut b);
        b.extend(name.as_bytes());
        b.extend(*data);
        dir.extend(b"PK\x01\x02\x14\x00");
        head(&mut dir);
        dir.extend([0; 10]);
        dir.extend(at.to_le_bytes());
        dir.extend(name.as_bytes());
    }
    let at = b.len() as u32;
    b.extend(&dir);
    b.extend(b"PK\x05\x06\0\0\0\0");
    b.extend((files.len() as u16).to_le_bytes());
    b.extend((files.len() as u16).to_le_bytes());
    b.extend((dir.len() as u32).to_le_bytes());
    b.extend(at.to_le_bytes());
    b.extend([0, 0]);
    b
}

#[test]
fn all_kinds_of_files() {
    let s = join(
        &cuboid(vec3(30.0, 20.0, 10.0), 1).unwrap(),
        &cylinder(5.0, 20.0, Detail::NORMAL, 2).unwrap().moved(vec3(10.0, 10.0, 0.0)).unwrap(),
        &Job::new(),
    )
    .unwrap()
    .solid;
    for (kind, b) in text_files(&s) {
        let o =
            file_bytes(&b, &OpenOptions { unit: Unit::Auto, ..no_find() }, &Job::new()).unwrap_or_else(|e| panic!("{kind}: {e}"));
        let n = if kind == "3mf" { 2.0 } else { 1.0 };
        assert!((o.solid.volume() / s.volume() - n).abs() < 1e-5, "{kind}: {}", o.solid.volume());
        assert_eq!(o.solid.pieces().len(), n as usize);
    }
}

#[test]
fn damaged_files_do_no_harm() {
    let s = cylinder(5.0, 20.0, Detail { height: 1.0, angle: 45.0 }, 1).unwrap();
    let files = text_files(&s);
    let j = Job::with_limits(solidkit::Limits { triangles: 200_000, bytes: 100 << 20, time: None });
    let mut good = 0;
    // MANY=25 tries a million.
    let many: u64 = std::env::var("MANY").ok().and_then(|m| m.parse().ok()).unwrap_or(1);
    for seed in 0..40_000 * many {
        let mut r = Rng::new(seed);
        let mut b = files[seed as usize % 4].1.clone();
        for _ in 0..1 + r.below(4) {
            let i = r.below(b.len() as u32) as usize;
            match r.below(6) {
                0 => b[i] ^= 1 << r.below(8),
                1 => b[i] = r.next() as u8,
                2 => b.truncate(i + 1),
                3 => {
                    let n = 1 + r.below(60) as usize;
                    let part: Vec<u8> = b[i..(i + n).min(b.len())].to_vec();
                    let k = r.below(b.len() as u32) as usize;
                    b.splice(k..k, part);
                }
                4 => {
                    let e = (i + 1 + r.below(40) as usize).min(b.len());
                    b.drain(i..e);
                }
                _ => {
                    let x = [b"-1".as_slice(), b"99999999999999999999", b"1e308", b"nan", b"\"", b">", b"0"][r.below(7) as usize];
                    b.splice(i..i, x.iter().copied());
                }
            }
            if b.is_empty() {
                b.push(0)
            }
        }
        match file_bytes(&b, &no_find(), &j) {
            Ok(_) => good += 1,
            Err(e) => assert!(e.kind != ErrorKind::Internal, "seed {seed}: {e}"),
        }
    }
    assert!(good > 5000, "{good}");
}

#[test]
fn stops_when_told() {
    let j = Job::new();
    let b = ball(5.0, Detail::NORMAL, 1).unwrap();
    let soup = [loose(&b), loose(&b.moved(vec3(3.0, 1.0, 2.0)).unwrap())].concat();
    let bytes = stl(&soup);
    file_bytes(&bytes, &no_find(), &j).unwrap();
    for n in (0..j.checks()).step_by(3) {
        let j = Job::new();
        j.cancel_after_checks(n);
        assert_eq!(file_bytes(&bytes, &no_find(), &j).unwrap_err().kind, ErrorKind::Canceled);
    }
}

/// Meshes as programs for sculpting and old converters write them: closed, but with corners in the middle of a neighbor's side,
/// triangles without height to make up for it, slivers, and everything rounded to a grid.
struct Messy {
    pos: Vec<Vec3>,
    tri: Vec<[u32; 3]>,
}

impl Messy {
    fn of(list: &[&Solid]) -> Messy {
        let mut m = Messy { pos: Vec::new(), tri: Vec::new() };
        for s in list {
            let n = m.pos.len() as u32;
            m.pos.extend(s.positions());
            m.tri.extend(s.triangles().iter().map(|t| t.map(|v| v + n)));
        }
        m
    }
    fn between(&self, a: u32, b: u32, at: f64) -> Vec3 {
        self.pos[a as usize].lerp(self.pos[b as usize], at)
    }
    /// A corner on side `i` of a triangle that the neighbor does not have, and a triangle without height that closes the gap.
    fn split_side(&mut self, t: usize, i: usize, at: f64) {
        let v = self.tri[t];
        let (a, b, c) = (v[i], v[(i + 1) % 3], v[(i + 2) % 3]);
        let m = self.pos.len() as u32;
        self.pos.push(self.between(a, b, at));
        self.tri[t] = [a, m, c];
        self.tri.extend([[m, b, c], [a, b, m]]);
    }
    /// A corner inside of a triangle, close to one of its sides: a sliver.
    fn sliver(&mut self, t: usize, along: f64, off: f64) {
        let [a, b, c] = self.tri[t];
        let m = self.pos.len() as u32;
        let p = self.between(a, b, along);
        self.pos.push(p.lerp(self.pos[c as usize], off));
        self.tri[t] = [a, b, m];
        self.tri.extend([[b, c, m], [c, a, m]]);
    }
    fn round(&mut self, grid: f64) {
        self.pos.iter_mut().for_each(|p| *p = vec3((p.x / grid).round(), (p.y / grid).round(), (p.z / grid).round()) * grid);
    }
    fn turned(&mut self, t: &Transform) {
        self.pos.iter_mut().for_each(|p| *p = t.point(*p));
    }
    fn open(&self, faces: bool) -> solidkit::open::Opened {
        let c: Vec<[f32; 3]> = self.pos.iter().map(|p| [p.x as f32, p.y as f32, p.z as f32]).collect();
        let o = OpenOptions { find_faces: faces, unit: Unit::Millimeter, ..Default::default() };
        triangles(&c, &self.tri, &o, &Job::new()).unwrap()
    }
}

/// Sound, or the report says where not; and the right volume.
fn assert_opened(o: &solidkit::open::Opened, volume: f64, slack: f64, what: &str) {
    let s = &o.solid;
    let c = s.check(&Job::new()).unwrap();
    assert_eq!(c.misplaced_shells, 0, "{what}");
    for p in &c.places {
        let told = o.report.unresolved.iter().any(|b| b.grown(64.0 * s.tolerance()).contains(p.2));
        assert!(told, "{what}: {p:?} is not in the report");
    }
    assert!((s.volume() - volume).abs() <= slack, "{what}: volume {} instead of {volume}", s.volume());
}

/// What stopped 3DBenchy: shells that cross where the file has triangles whose three corners lie in one line. Seen from their
/// "normal", which is zero, all corners looked like the same place, and corners a millimeter apart were joined.
#[test]
fn crossings_at_triangles_without_height() {
    let j = Job::new();
    for seed in 0..60u64 {
        let mut r = Rng::new(seed ^ 0xb0a7);
        let hull = cuboid(vec3(40.0, 12.0, 6.0), 1).unwrap();
        let cabin = cuboid(vec3(9.0, 7.0, 10.0), 2)
            .unwrap()
            .moved(vec3(11.0 + r.range(0.0, 9.0), -2.0 + r.range(0.0, 7.0), 2.0))
            .unwrap();
        let both = join(&hull, &cabin, &j).unwrap().solid;
        let mut m = Messy::of(&[&hull, &cabin]);
        for t in 0..m.tri.len() {
            m.split_side(t, r.below(3) as usize, r.range(0.05, 0.95));
        }
        // Slivers beside the new corners, thinner than the grid.
        for _ in 0..10 {
            let t = r.below(m.tri.len() as u32) as usize;
            m.sliver(t, r.range(0.0, 1.0), 10f64.powf(r.range(-6.0, -2.0)));
        }
        m.turned(&turn(seed));
        m.round(0.001);
        let o = m.open(seed % 4 == 0);
        assert!(o.report.count(Repair::CrossingsResolved) > 0);
        assert_opened(&o, both.volume(), 1e-4 * both.volume() + 0.005 * both.area(), &format!("seed {seed}"));
        // And it is good for work.
        let hole = cylinder(1.5, 60.0, Detail::DRAG, 3).unwrap().moved(o.solid.bounds().center() - Vec3::Z * 30.0).unwrap();
        if o.report.unresolved.is_empty() {
            let cut = cut(&o.solid, &hole, &j).unwrap().solid;
            assert!(cut.volume() < o.solid.volume() && cut.check(&j).unwrap().crossings == 0, "seed {seed}");
        }
    }
}

/// The same shell twice, moved by nearly nothing, with a cavity: neither twice the volume nor a filled cavity.
#[test]
fn shells_nearly_on_each_other() {
    let j = Job::new();
    let cavity = cuboid(vec3(3.0, 3.0, 2.0), 2).unwrap().moved(vec3(2.0, 3.0, 2.0)).unwrap();
    for (i, by) in [1e-7, 1e-5, 1e-4, 1e-3, 1e-2, 0.1].into_iter().enumerate() {
        for seed in 0..12u64 {
            let mut r = Rng::new(seed ^ 0x2b);
            let mut a = part(&mut r, Detail::DRAG);
            let hollow = seed % 3 == 0;
            if hollow {
                a = cut(&cuboid(vec3(10.0, 9.0, 7.0), 1).unwrap(), &cavity, &j).unwrap().solid;
            }
            let b = a.moved(vec3(by * r.range(-1.0, 1.0), by, 0.0)).unwrap();
            let both = join(&a, &b, &j).unwrap().solid;
            let mut m = Messy::of(&[&a, &b]);
            for _ in 0..m.tri.len() / 8 {
                let t = r.below(m.tri.len() as u32) as usize;
                m.split_side(t, r.below(3) as usize, r.range(0.0, 1.0));
            }
            let mut grid = 0.0;
            if seed % 2 == 0 {
                grid = [1e-4, 1e-3, 1e-2][r.below(3) as usize];
                m.turned(&turn(seed));
                m.round(grid);
            }
            let what = format!("moved by {by:e} ({i}), seed {seed}");
            assert_opened(&m.open(seed % 5 == 0), both.volume(), 1e-4 * both.volume() + (4.0 * grid + 1e-4) * both.area(), &what);
        }
    }
}

/// Separate bodies whose walls touch, or nearly: one solid without a wall inside.
#[test]
fn bodies_that_touch() {
    let j = Job::new();
    let a = cuboid(vec3(10.0, 10.0, 10.0), 1).unwrap();
    for gap in [0.0, 1e-7, 1e-6, -1e-6, -1e-5] {
        for (y, z) in [(0.0, 0.0), (3.0, 2.0), (5.0, 0.0)] {
            let b = a.moved(vec3(10.0 + gap, y, z)).unwrap();
            let o = Messy::of(&[&a, &b]).open(true);
            assert_opened(&o, 2000.0, 0.01, &format!("gap {gap:e}, {y} {z}"));
            assert_eq!(o.solid.check(&j).unwrap().shells, 1, "gap {gap:e}, {y} {z}");
        }
    }
}

/// One shell with thin triangles that does not even cross itself. A wrong answer for one of the thin ones once took two large
/// faces with it, and the solid was sound but 2 % too small. (Made by the stress test `messy`, seed 457424; units of 0.0001 mm.)
#[test]
fn thin_triangles_take_nothing_with_them() {
    let mut list: Vec<Tri> = include_str!("data/thin.txt")
        .lines()
        .map(|l| {
            let x: Vec<f64> = l.split(' ').map(|x| x.parse::<f64>().unwrap() * 1e-4).collect();
            [0, 3, 6].map(|i| [x[i] as f32, x[i + 1] as f32, x[i + 2] as f32])
        })
        .collect();
    // The tolerance follows from the farthest corner of the file, so there is a small block out there.
    list.extend(loose(&cuboid(vec3(1.0, 1.0, 1.0), 1).unwrap().moved(vec3(27.0, 27.0, 27.0)).unwrap()));
    let volume: f64 = list
        .iter()
        .map(|t| t.map(|p| vec3(p[0] as f64, p[1] as f64, p[2] as f64)))
        .map(|[a, b, c]| a.dot(b.cross(c)) / 6.0)
        .sum();
    assert_opened(&try_open(&list).unwrap(), volume, 1e-3, "thin");
}

/// A smaller shell reaches into a cavity of a larger one and covers most of it, but not all: what is left stays empty.
#[test]
fn a_shell_that_reaches_into_a_cavity() {
    let j = Job::new();
    let bar = cuboid(vec3(10.0, 2.0, 2.0), 2).unwrap().moved(vec3(5.0, 9.0, 9.0)).unwrap();
    let a = cut(&cuboid(Vec3::splat(20.0), 1).unwrap(), &bar, &j).unwrap().solid;
    for reach in [0.3, 0.7, 0.95] {
        let b = cuboid(vec3(10.0 * reach, 4.0, 4.0), 3).unwrap().moved(vec3(5.0 - 1.0, 8.0, 8.0)).unwrap();
        let o = Messy::of(&[&a, &b]).open(false);
        let left = 4.0 * (10.0 - (10.0 * reach - 1.0));
        assert_opened(&o, 8000.0 - left, 0.01, &format!("reach {reach}"));
    }
}

/// Slivers and small noise, as in scans: at the corner of the plate, 175 mm away from zero, 32 bit numbers are too coarse for some of
/// the triangles. The mesh for the slicer has nothing bad all the same.
#[test]
fn slivers_reach_the_slicer() {
    let mut mended = 0;
    for seed in 0..400u64 {
        let mut r = Rng::new(seed ^ 0x51f);
        let mut m = Messy::of(&[&part(&mut r, Detail::DRAG)]);
        for _ in 0..m.tri.len() / 3 {
            let t = r.below(m.tri.len() as u32) as usize;
            m.split_side(t, r.below(3) as usize, r.range(0.0, 1.0));
            let t = r.below(m.tri.len() as u32) as usize;
            m.sliver(t, r.range(0.0, 1.0), 10f64.powf(r.range(-6.0, -0.5)));
        }
        let by = 10f64.powf(r.range(-6.0, -2.5));
        m.pos.iter_mut().for_each(|p| *p += vec3(r.range(-by, by), r.range(-by, by), r.range(-by, by)));
        let s = m.open(false).solid;
        for at in [0.0, 175.0] {
            let s = s.moved(vec3(at, at, 0.0)).unwrap();
            let t = s.slicer_mesh();
            assert_eq!(t.bad, 0, "seed {seed} at {at}");
            mended += (t.triangles.len() < s.triangles().len()) as usize;
        }
    }
    assert!(mended > 20, "{mended}");
}
