//! Meshes as they come from the wild, made from parts whose volume is known: sides that are split on one side only and closed with
//! triangles without height, corners rounded to a grid, slivers, small noise, shells that overlap, touch, or lie nearly on each
//! other. All of them are closed, so opening has to give a sound solid with the right volume, or say where it is not.

use crate::hands::part;
use rayon::prelude::*;
use solidkit::combine::join;
use solidkit::open::{OpenOptions, triangles};
use solidkit::rng::Rng;
use solidkit::{Box3, Job, Limits, Solid, Transform, Vec3, vec3};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Mesh {
    pos: Vec<Vec3>,
    tri: Vec<[u32; 3]>,
}

impl Mesh {
    fn add(&mut self, s: &Solid) {
        let n = self.pos.len() as u32;
        self.pos.extend(s.positions());
        self.tri.extend(s.triangles().iter().map(|t| t.map(|v| v + n)));
    }
    /// A corner on the side of one triangle, and a triangle without height between it and the neighbor.
    fn split_one_side(&mut self, r: &mut Rng) {
        let t = r.below(self.tri.len() as u32) as usize;
        let [a, b, c] = self.tri[t];
        let m = self.pos.len() as u32;
        let at = [0.5, r.range(0.0, 1.0), r.range(0.0, 1e-3)][r.below(3) as usize];
        self.pos.push(self.pos[a as usize].lerp(self.pos[b as usize], at));
        self.tri[t] = [a, m, c];
        self.tri.push([m, b, c]);
        self.tri.push([a, b, m]);
    }
    /// A corner inside of a triangle, near one of its sides: slivers.
    fn split_inside(&mut self, r: &mut Rng) {
        let t = r.below(self.tri.len() as u32) as usize;
        let [a, b, c] = self.tri[t];
        let (u, v) = (r.range(0.0, 1.0), 10f64.powf(r.range(-6.0, -0.5)));
        let p = self.pos[a as usize].lerp(self.pos[b as usize], u).lerp(self.pos[c as usize], v);
        let m = self.pos.len() as u32;
        self.pos.push(p);
        self.tri[t] = [a, b, m];
        self.tri.push([b, c, m]);
        self.tri.push([c, a, m]);
    }
}

pub fn one(seed: u64, tell: bool) -> Result<String, String> {
    let mut r = Rng::new(seed ^ 0x3e55);
    let j = Job::with_limits(Limits { time: Some(std::time::Duration::from_secs(30)), ..Default::default() });
    let mut m = Mesh { pos: Vec::new(), tri: Vec::new() };
    let mut truth = part(&mut r);
    let mut shift = 0.0f64;
    let mut said = Vec::new();
    m.add(&truth);
    // More shells: anywhere, or the same one again, moved by nearly nothing.
    let kind = std::env::var("SHELLS").ok().and_then(|x| x.parse().ok());
    for _ in 0..kind.unwrap_or([0, 0, 1, 2][r.below(4) as usize]) {
        let s = if r.chance(0.4) {
            said.push("nearly the same shell");
            let by = 10f64.powf(r.range(-7.0, -1.0));
            truth.moved(vec3(by * r.range(-1.0, 1.0), by, 0.0)).unwrap()
        } else {
            said.push("another shell");
            let by = vec3(r.below(12) as f64, r.below(9) as f64, r.below(4) as f64);
            part(&mut r).moved(by).unwrap()
        };
        m.add(&s);
        if tell {}
        truth = join(&truth, &s, &j).map_err(|e| e.to_string())?.solid;
    }
    let n = m.tri.len() as f64;
    if r.chance(0.7) {
        said.push("sides split");
        (0..1 + (n * r.range(0.0, 0.3)) as usize).for_each(|_| m.split_one_side(&mut r));
    }
    if r.chance(0.6) {
        said.push("slivers");
        (0..1 + (n * r.range(0.0, 0.3)) as usize).for_each(|_| m.split_inside(&mut r));
    }
    if r.chance(0.5) {
        let t = Transform::turned(Vec3::ZERO, crate::shapes::direction(&mut r), r.range(0.0, 360.0));
        m.pos.iter_mut().for_each(|p| *p = t.point(*p));
        truth = truth.transformed(&t).unwrap();
    }
    if r.chance(0.3) {
        said.push("noise");
        let by = 10f64.powf(r.range(-6.0, -2.5));
        shift = by;
        m.pos.iter_mut().for_each(|p| *p += vec3(r.range(-by, by), r.range(-by, by), r.range(-by, by)));
    }
    if r.chance(0.6) {
        said.push("grid");
        let grid = [1e-4, 1e-3, 1e-2][r.below(3) as usize];
        shift += grid;
        m.pos.iter_mut().for_each(|p| *p = vec3(p.x / grid, p.y / grid, p.z / grid));
        m.pos.iter_mut().for_each(|p| *p = vec3(p.x.round() * grid, p.y.round() * grid, p.z.round() * grid));
    }
    let c: Vec<[f32; 3]> = m.pos.iter().map(|p| [p.x as f32, p.y as f32, p.z as f32]).collect();
    // SAVE=file: the mesh as an STL file.
    if let (true, Ok(file)) = (tell, std::env::var("SAVE")) {
        let mut b = vec![b' '; 80];
        b.extend((m.tri.len() as u32).to_le_bytes());
        for t in &m.tri {
            b.extend([0; 12]);
            t.iter().flat_map(|&v| c[v as usize]).for_each(|x| b.extend(x.to_le_bytes()));
            b.extend([0; 2]);
        }
        std::fs::write(file, b).map_err(|e| e.to_string())?;
    }
    let o = OpenOptions { find_faces: r.chance(0.3), ..Default::default() };
    if tell {
        println!("{} triangles, {said:?}, off by {shift:.1e}, faces {}", m.tri.len(), o.find_faces);
    }
    let o = triangles(&c, &m.tri, &o, &j).map_err(|e| format!("{said:?}: {e:?}"))?;
    let s = &o.solid;
    let k = s.check(&Job::new()).map_err(|e| e.to_string())?;
    if tell {
        println!("volume {} of {}, {:?}, unresolved {:?}", s.volume(), truth.volume(), o.report.repairs, o.report.unresolved);
        println!(
            "{} crossings, {} contacts, {} misplaced; {:?}",
            k.crossings,
            k.contacts,
            k.misplaced_shells,
            k.places.iter().take(5).collect::<Vec<_>>()
        );
    }
    // What still crosses has to be in the report.
    let known = |p: Vec3| o.report.unresolved.iter().any(|b: &Box3| b.grown(64.0 * s.tolerance()).contains(p));
    if let Some(p) = k.places.iter().find(|p| !known(p.2)) {
        return Err(format!("{said:?}: silent: {} crossings, {} contacts, such as {p:?}", k.crossings, k.contacts));
    }
    if k.misplaced_shells > 0 {
        return Err(format!("{said:?}: {} of {} shells misplaced", k.misplaced_shells, k.shells));
    }
    let slack = 1e-4 * truth.volume() + truth.area() * (4.0 * shift + 1e-4);
    if o.report.doubt.is_some() {
        let right = (s.volume() - truth.volume()).abs() <= slack;
        return Err(format!("{said:?}: in doubt, {}", if right { "but right" } else { "and wrong" }));
    }
    if (s.volume() - truth.volume()).abs() > slack {
        return Err(format!("{said:?}: volume {} instead of {}, allowed {slack:.3}", s.volume(), truth.volume()));
    }
    // The mesh for the slicer, here and somewhere on the plate.
    for by in [0.0, 175.0] {
        let bad = s.moved(vec3(by, by, 0.0)).map_err(|e| e.to_string())?.slicer_mesh().bad;
        if bad > 0 {
            return Err(format!("{said:?}: {bad} bad triangles for the slicer at {by}"));
        }
    }
    Ok(if o.report.unresolved.is_empty() { "clean".into() } else { "with places left as they were".into() })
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
            println!("messy {seed}: {}", &e[..e.len().min(230)]);
        }
    });
    for (w, (n, seed)) in all.into_inner().unwrap() {
        println!("{n:8} {w}, such as {seed}");
    }
    println!("{count} messy meshes, {} bad, {:.1} s", bad.load(Relaxed), t.elapsed().as_secs_f64());
}
