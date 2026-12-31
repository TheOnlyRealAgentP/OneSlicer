//! Opens real files and says what came out.

use solidkit::open::{OpenOptions, file_bytes};
use solidkit::{Job, Kind};

pub fn look(paths: &[String]) {
    for p in paths {
        let Ok(b) = std::fs::read(p) else { continue };
        let t = std::time::Instant::now();
        let name = p.rsplit('/').next().unwrap_or(p);
        let faces = std::env::var("FACES").map_or(true, |x| x != "0");
        match file_bytes(&b, &OpenOptions { find_faces: faces, ..Default::default() }, &Job::new()) {
            Err(e) => println!("{name:44} {e}"),
            Ok(o) => {
                solidkit::watch::report();
                let s = &o.solid;
                if std::env::var("CHECK").is_ok() {
                    let c = s.check(&Job::new()).unwrap();
                    println!(
                        "crossings {} contacts {} misplaced {} of {} flat {}; unresolved {:?}",
                        c.crossings, c.contacts, c.misplaced_shells, c.shells, c.flat, o.report.unresolved
                    );
                    let at = |t: u32| s.triangles()[t as usize].map(|v| s.positions()[v as usize]);
                    for p in c.places.iter().take(12) {
                        println!("   {:.4?} {:?}\n   {:?}", p.2, at(p.0), at(p.1));
                    }
                }
                let round = s.faces().iter().filter(|f| !matches!(f.surface.kind(), Kind::Plane | Kind::Free)).count();
                let flat = s.faces().iter().filter(|f| f.surface.kind() == Kind::Plane).count();
                println!(
                    "{name:44} {:7} triangles {:3} pieces {flat:4} flat {round:4} round, free {:3.0} %, off {:.5}, {:?} {:?} {:?} {:.0} ms",
                    s.triangles().len(),
                    o.report.pieces,
                    o.report.share[7] * 100.0,
                    o.report.largest_distance,
                    o.report.repairs,
                    o.report.kept_as_mesh,
                    o.report.unit,
                    t.elapsed().as_secs_f64() * 1e3
                );
            }
        }
    }
}

/// Rounds some edges of real files, makes them hollow, and pulls a face: what people do with downloads.
pub fn change(paths: &[String]) {
    use solidkit::edit::{Blend, blend, hollow, pull};
    use solidkit::make::Detail;
    let limits = solidkit::Limits { time: Some(std::time::Duration::from_secs(20)), ..Default::default() };
    let mut sums = std::collections::BTreeMap::<String, usize>::new();
    for p in paths {
        let Ok(b) = std::fs::read(p) else { continue };
        let name = p.rsplit('/').next().unwrap_or(p);
        let Ok(o) = file_bytes(&b, &OpenOptions::default(), &Job::with_limits(limits)) else { continue };
        let s = &o.solid;
        let bad = |s: &solidkit::Solid| s.check(&Job::new()).map_or(99, |c| c.crossings + c.contacts + c.misplaced_shells);
        let before = bad(s);
        let mut line = format!("{name:36} {:7} triangles, {before} bad:", s.triangles().len());
        let mut say = |what: &str, r: solidkit::Result<solidkit::Solid>, t: std::time::Instant| {
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let said = match &r {
                Ok(t) if bad(t) > before => format!("{what} UNSOUND"),
                Ok(_) => format!("{what} ok"),
                Err(e) => format!("{what} {:?}", e.kind),
            };
            *sums.entry(said.clone()).or_default() += 1;
            line += &format!(" {said} {ms:.0} ms;");
        };
        let size = s.bounds().size().length();
        let kinked: Vec<u32> = (0..s.edges().len() as u32)
            .filter(|&e| {
                let e = &s.edges()[e as usize];
                !e.smooth && e.length > 0.05 * size && !matches!(e.curve, solidkit::Curve3::Other)
            })
            .collect();
        for k in 0..4.min(kinked.len()) {
            let e = kinked[k * kinked.len() / 4.min(kinked.len())];
            let (t, j) = (std::time::Instant::now(), Job::with_limits(limits));
            say("round", blend(s, &[e], &Blend::Round { radius: 0.005 * size }, Detail::NORMAL, 9, &j), t);
        }
        let flat = |f: &&solidkit::Face| f.surface.kind() == Kind::Plane;
        if let Some(f) = s.faces().iter().filter(flat).max_by(|a, b| a.area.total_cmp(&b.area)) {
            let f = s.faces().iter().position(|g| std::ptr::eq(f, g)).unwrap_or(0) as u32;
            let (t, j) = (std::time::Instant::now(), Job::with_limits(limits));
            say("hollow", hollow(s, &[f], 0.01 * size, 9, &j), t);
            let (t, j) = (std::time::Instant::now(), Job::with_limits(limits));
            say("pull", pull(s, f, 0.02 * size, 9, &j), t);
        }
        println!("{line}");
    }
    println!("{sums:?}");
}

/// Opens files and does what people do first: a hole from above, a box added, a flat cut. Checks each solid, and that the
/// volumes agree with each other.
pub fn first_steps(paths: &[String]) {
    use solidkit::combine::{common, cut, join, split_by_plane};
    use solidkit::make::{Detail, cuboid, cylinder};
    use solidkit::{Solid, Vec3, vec3};
    let mut wrong = 0;
    for p in paths {
        let Ok(b) = std::fs::read(p) else { continue };
        let name = p.rsplit('/').next().unwrap_or(p);
        let t = std::time::Instant::now();
        let j = Job::new();
        let o = match file_bytes(&b, &OpenOptions::default(), &j) {
            Ok(o) => o,
            Err(e) => {
                println!("{name:36} {e}");
                continue;
            }
        };
        let s = &o.solid;
        let mut line = format!("{name:36} {:7} triangles, open {:.0} ms", s.triangles().len(), t.elapsed().as_secs_f64() * 1e3);
        let faults = |s: &Solid| {
            let c = s.check(&j).unwrap();
            // Places the opening told about do not count again.
            let far = |p: &Vec3| !o.report.unresolved.iter().any(|b| b.grown(1e-3 * b.size().length() + 0.01).contains(*p));
            c.places.iter().filter(|p| far(&p.2)).count() + c.misplaced_shells
        };
        let before = faults(s);
        let (size, mid) = (s.bounds().size(), s.bounds().center());
        let r = 0.08 * size.x.min(size.y);
        let hole =
            cylinder(r, 2.0 * size.z + 2.0, Detail::DRAG, 7).unwrap().moved(vec3(mid.x, mid.y, mid.z - size.z - 1.0)).unwrap();
        let block = cuboid(size * 0.3, 8).unwrap().moved(mid + size * 0.21).unwrap();
        let least = 1e-6 + s.tolerance() * s.area() / s.volume();
        let mut bad = before;
        let mut say = |what: &str, t: std::time::Instant, s: &[&Solid], off: f64| {
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let n: usize = s.iter().map(|s| faults(s)).sum();
            bad += n + (off.abs() > least) as usize;
            line += &format!(", {what} {ms:.0} ms");
            if n > before || off.abs() > least {
                line += &format!(" ({n} FAULTS, volume off by {off:.1e})");
            }
        };
        let v = s.volume();
        let work = || -> solidkit::Result<Vec<(&str, std::time::Instant, Vec<Solid>, f64)>> {
            let mut all = Vec::new();
            let t = std::time::Instant::now();
            let a = cut(s, &hole, &j)?.solid;
            all.push(("hole", t, vec![a.clone()], (a.volume() + common(s, &hole, &j)?.solid.volume() - v) / v));
            let t = std::time::Instant::now();
            let c = join(&a, &block, &j)?.solid;
            let both = common(&a, &block, &j)?.solid.volume();
            all.push(("box", t, vec![c.clone()], (c.volume() + both - a.volume() - block.volume()) / v));
            let t = std::time::Instant::now();
            let (up, down) = split_by_plane(&c, mid - vec3(0.0, 0.0, 0.2 * size.z), Vec3::Z, 9, &j)?;
            let sum = up.solid.volume() + down.solid.volume();
            all.push(("flat cut", t, vec![up.solid, down.solid], (sum - c.volume()) / v));
            Ok(all)
        };
        match work() {
            Ok(all) => all.iter().for_each(|(what, t, s, off)| say(what, *t, &s.iter().collect::<Vec<_>>(), *off)),
            Err(e) => {
                bad += 1;
                line += &format!(", {e}");
            }
        }
        wrong += (bad > 0) as usize;
        println!(
            "{line}{}",
            if bad > 0 { format!(" -- {before} faults before, unresolved {}", o.report.unresolved.len()) } else { String::new() }
        );
    }
    println!("{wrong} files with faults");
}

/// Lists the faces of files with the angle between the surfaces along their borders: is it a face, or a piece of a sculpture?
pub fn faces(paths: &[String]) {
    for p in paths {
        let Ok(b) = std::fs::read(p) else { continue };
        let Ok(o) = file_bytes(&b, &OpenOptions::default(), &Job::new()) else { continue };
        let s = &o.solid;
        let (pos, tri, of) = (s.positions(), s.triangles(), s.face_of_triangle());
        let mut side = std::collections::HashMap::new();
        for (t, v) in tri.iter().enumerate() {
            (0..3).for_each(|i| drop(side.insert((v[i], v[(i + 1) % 3]), t)));
        }
        let mut n = vec![0; s.faces().len()];
        let mut l = vec![[0.0f64; 4]; n.len()];
        for (t, v) in tri.iter().enumerate() {
            let f = of[t] as usize;
            n[f] += 1;
            for i in 0..3 {
                let (a, b) = (v[i], v[(i + 1) % 3]);
                let u = side[&(b, a)];
                let g = of[u] as usize;
                if f == g {
                    continue;
                }
                let m = pos[a as usize].lerp(pos[b as usize], 0.5);
                let up = |t: usize, f: usize| {
                    let c = tri[t].map(|v| pos[v as usize]);
                    let own = (c[1] - c[0]).cross(c[2] - c[0]).unit();
                    s.faces()[f].surface.normal_at(m).map_or(own, |n| if n.dot(own) < 0.0 { -n } else { n })
                };
                let angle = up(t, f).dot(up(u, g)).clamp(-1.0, 1.0).acos().to_degrees();
                let k = [1.0, 3.0, 25.0].iter().filter(|x| angle > **x).count();
                l[f][k] += pos[a as usize].distance(pos[b as usize]);
            }
        }
        let mut order: Vec<usize> = (0..n.len()).collect();
        order.sort_by(|&a, &b| s.faces()[b].area.total_cmp(&s.faces()[a].area));
        println!(
            "{}: {} faces, area {:.1}, tolerance {:.5}",
            p.rsplit('/').next().unwrap_or(p),
            n.len(),
            s.area(),
            o.report.tolerance
        );
        for &f in &order {
            let x = &s.faces()[f];
            let all: f64 = l[f].iter().sum::<f64>().max(1e-12);
            let k = l[f].map(|x| (100.0 * x / all).round());
            println!(
                "  {:6} area {:9.4} tri {:5} border {:?} at {:.1?}",
                format!("{:?}", x.surface.kind()),
                x.area,
                n[f],
                k,
                x.center
            );
        }
    }
}

/// Hollows a file: `hollow-file FILE THICKNESS [open: 1 for the lowest flat face]`. Says how thick the walls came out.
pub fn hollow_file(file: &str, thick: f64, open: bool) {
    use solidkit::edit::hollow;
    use solidkit::rng::Rng;
    let faces = std::env::var("FACES").map_or(true, |x| x != "0");
    let o =
        file_bytes(&std::fs::read(file).unwrap(), &OpenOptions { find_faces: faces, ..Default::default() }, &Job::new()).unwrap();
    let s = o.solid;
    // SCALE=3 MOVE=175: larger, and somewhere else on the plate.
    let get = |k: &str| std::env::var(k).ok().and_then(|x| x.parse::<f64>().ok());
    let big = get("SCALE").unwrap_or(1.0);
    let by = get("MOVE").unwrap_or(0.0);
    // CENTER=1: around zero, as the slicer keeps its objects. CENTER=2: standing on the plate.
    let mut mid = if get("CENTER").is_some() { s.bounds().center() * big } else { solidkit::Vec3::ZERO };
    if get("CENTER") == Some(2.0) {
        mid.z = s.bounds().min.z * big;
    }
    let s = if big == 1.0 && by == 0.0 && mid == solidkit::Vec3::ZERO {
        s
    } else {
        let c: Vec<[f32; 3]> =
            s.positions().iter().map(|p| *p * big - mid).map(|p| [(p.x + by) as f32, (p.y + by) as f32, p.z as f32]).collect();
        let o = OpenOptions { find_faces: faces, unit: solidkit::open::Unit::Millimeter, ..Default::default() };
        solidkit::open::triangles(&c, s.triangles(), &o, &Job::new()).unwrap().solid
    };
    println!("before: {} bad of {}", s.slicer_mesh().bad, s.triangles().len());
    let list: Vec<u32> = (0..s.faces().len() as u32)
        .filter(|&f| open && s.faces()[f as usize].surface.kind() == Kind::Plane)
        .min_by(|&a, &b| {
            // TOP=1: open at the top instead.
            let up = if get("TOP").is_some() { -1.0 } else { 1.0 };
            let z = |f: u32| up * s.faces()[f as usize].center.z - 0.001 * s.faces()[f as usize].area;
            z(a).total_cmp(&z(b))
        })
        .into_iter()
        .collect();
    s.distance_from_surface(s.bounds().center());
    let t = std::time::Instant::now();
    let j = Job::new();
    let first: &[u32] = if get("TWICE").is_some_and(|x| x < 0.0) { &[] } else { &list };
    let r = hollow(&s, first, thick, 77, &j);
    let ms = t.elapsed().as_secs_f64() * 1e3;
    let r = match r {
        Ok(r) => r,
        Err(e) => {
            println!("{ms:.0} ms: {e:?}");
            return;
        }
    };
    // TWICE=2: once more with this wall.
    let (s, r) = match get("TWICE") {
        Some(x) => {
            println!("once: {} triangles, {} faces, volume {:.1}", r.triangles().len(), r.faces().len(), r.volume());
            // Now with the same face open, if TWICE is negative.
            let top: Vec<u32> = (0..r.faces().len() as u32)
                .filter(|&f| x < 0.0 && list.iter().any(|&o| s.faces()[o as usize].surface == r.faces()[f as usize].surface))
                .collect();
            match hollow(&r, &top, x.abs(), 78, &j) {
                Ok(n) => (r, n),
                Err(e) => return println!("again: {e:?}"),
            }
        }
        None => (s, r),
    };
    solidkit::watch::report();
    println!("after: {} bad of {}", r.slicer_mesh().bad, r.triangles().len());
    let c = r.check(&Job::new()).unwrap();
    println!(
        "{ms:.0} ms: {} to {} triangles, volume {:.1} to {:.1} ({:.0} %), {} shells, crossings {} contacts {} misplaced {} flat {}",
        s.triangles().len(),
        r.triangles().len(),
        s.volume(),
        r.volume(),
        100.0 * r.volume() / s.volume(),
        c.shells,
        c.crossings,
        c.contacts,
        c.misplaced_shells,
        c.flat
    );
    // OUT=file.ppm: a picture of one half.
    if let Ok(out) = std::env::var("OUT") {
        let m = s.bounds().center();
        let half = solidkit::combine::split_by_plane(&r, m, solidkit::Vec3::Y, 78, &Job::new()).unwrap().0.solid;
        crate::picture::draw_solid(&half, &out, 700);
    }
    if std::env::var("SHELLS").is_ok() {
        // Which cavity has how many triangles, and where are most of the small ones?
        let mut boxes = std::collections::BTreeMap::<[i64; 3], (usize, f64)>::new();
        let size = s.bounds().size().largest() / 10.0;
        for (t, p) in r.triangles().iter().zip(r.patch_of_triangle()) {
            if r.patches()[*p as usize].origin.step == 77 {
                let c = t.map(|v| r.positions()[v as usize]);
                let m = (c[0] + c[1] + c[2]) / 3.0 - s.bounds().min;
                let b = boxes.entry([m.x, m.y, m.z].map(|x| (x / size) as i64)).or_default();
                *b = (b.0 + 1, b.1 + (c[1] - c[0]).cross(c[2] - c[0]).length() / 2.0);
            }
        }
        let mut l: Vec<_> = boxes.into_iter().collect();
        l.sort_by_key(|x| std::cmp::Reverse(x.1.0));
        for (k, (n, a)) in l.iter().take(12) {
            println!("  box {k:?} of {size:.1}: {n} triangles, area {a:.1}, {:.3} each", a / *n as f64);
        }
    }
    // How far random points of the new faces are from the old closed ones.
    let mut rng = Rng::new(3);
    let new: Vec<usize> =
        (0..r.triangles().len()).filter(|&t| r.patches()[r.patch_of_triangle()[t] as usize].origin.step == 77).collect();
    let mut all = Vec::new();
    for _ in 0..40_000 {
        let t = r.triangles()[new[rng.below(new.len() as u32) as usize]].map(|v| r.positions()[v as usize]);
        let (mut x, mut y) = (rng.range(0.0, 1.0), rng.range(0.0, 1.0));
        if x + y > 1.0 {
            (x, y) = (1.0 - x, 1.0 - y);
        }
        let p = t[0] + (t[1] - t[0]) * x + (t[2] - t[0]) * y;
        // Only meant for closed parts: an open face is no wall.
        all.extend(s.distance_from_surface(p).map(|d| d.0 / thick));
    }
    all.sort_by(f64::total_cmp);
    let at = |x: f64| all[((all.len() - 1) as f64 * x) as usize];
    println!(
        "walls / wanted: least {:.4}, 1 % {:.3}, middle {:.3}, 90 % {:.3}, 99 % {:.3}, most {:.3}",
        at(0.0),
        at(0.01),
        at(0.5),
        at(0.9),
        at(0.99),
        at(1.0)
    );
}

/// Opens files and makes the mesh for the slicer: `slicer-mesh FILES`. What is bad about it?
pub fn slicer(paths: &[String]) {
    for p in paths {
        let Ok(b) = std::fs::read(p) else { continue };
        let Ok(o) = file_bytes(&b, &OpenOptions::default(), &Job::new()) else { continue };
        let t = std::time::Instant::now();
        let m = o.solid.slicer_mesh();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        println!("{:40} {} triangles, {} bad, {ms:.0} ms", p.rsplit('/').next().unwrap_or(p), m.triangles.len(), m.bad);
    }
}

/// How long hollowing goes on after it was stopped, at many moments.
pub fn stop(file: &str, thick: f64, open: bool) {
    let o = file_bytes(&std::fs::read(file).unwrap(), &OpenOptions::default(), &Job::new()).unwrap();
    let s = o.solid;
    let list: Vec<u32> = (0..s.faces().len() as u32)
        .filter(|&f| open && s.faces()[f as usize].surface.kind() == Kind::Plane)
        .max_by(|&a, &b| s.faces()[a as usize].center.z.total_cmp(&s.faces()[b as usize].center.z))
        .into_iter()
        .collect();
    let t = std::time::Instant::now();
    let _ = solidkit::edit::hollow(&s, &list, thick, 7, &Job::new());
    let all = t.elapsed();
    let mut worst = Vec::new();
    let moments: u32 = std::env::var("N").map_or(24, |x| x.parse().unwrap());
    for k in 0..moments {
        let j = Job::new();
        let after = all.mul_f64((k as f64 + 0.5) / moments as f64);
        let late = std::thread::scope(|x| {
            let run = x.spawn(|| {
                let r = solidkit::edit::hollow(&s, &list, thick, 7, &j);
                (std::time::Instant::now(), r.is_err())
            });
            std::thread::sleep(after);
            let (p, now) = (j.progress(), std::time::Instant::now());
            j.cancel();
            let (end, stopped) = run.join().unwrap();
            (end.saturating_duration_since(now).as_millis(), stopped, after.as_millis(), p)
        });
        worst.push(late);
    }
    let parts: Vec<String> = worst.iter().map(|w| format!("{:.2}", w.3.part)).collect();
    worst.sort_by_key(|w| std::cmp::Reverse(w.0));
    let first: Vec<_> = worst.iter().take(5).map(|w| format!("{} ms at {} ({:?})", w.0, w.2, w.3.stage)).collect();
    println!("{:.0} ms in all; went on for {}; progress {}", all.as_secs_f64() * 1e3, first.join(", "), parts.join(" "));
}
