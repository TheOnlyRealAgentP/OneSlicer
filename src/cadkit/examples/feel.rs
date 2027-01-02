//! What a person feels in the design tool, as a table: how long until something answers, and how long the one who asks is held up.
//! usage: feel [WORD]...    only the rows whose name contains one of the words
use cadkit::design::*;
use cadkit::letters::Font;
use cadkit::session::*;
use cadkit::shapes::Kind;
use cadkit::sketch::{Rule, Sketch};
use solidkit::open::{OpenOptions, Unit};
use solidkit::{Curve3, Job, Vec3, combine, make, vec3};
use std::time::{Duration, Instant};

const LONG: Duration = Duration::from_secs(300);
fn ms(t: Instant) -> f64 { t.elapsed().as_secs_f64() * 1e3 }
fn memory() -> usize {
    std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmHWM"))?.split_whitespace().nth(1)?.parse::<usize>().ok()).unwrap_or(0) / 1024
}
/// A counter of the instructions this program (with its threads from now on) has worked off, where Linux on a PC allows it: the only number that stays the
/// same on a busy computer.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn counters() -> Vec<std::fs::File> {
    use std::os::fd::FromRawFd;
    // a processor with two kinds of cores has one counter for each kind
    let kinds: Vec<u32> = ["cpu_core", "cpu_atom"].iter().filter_map(|k| std::fs::read_to_string(format!("/sys/bus/event_source/devices/{k}/type")).ok()?.trim().parse().ok()).collect();
    (if kinds.is_empty() { vec![0] } else { kinds }).into_iter().filter_map(|kind| {
        let mut a = [0u32; 32];   // perf_event_attr: type 0 (hardware), size, config 1 (instructions) of this kind, flags: inherit, without the kernel
        (a[1], a[2], a[3]) = (128, 1, kind);
        a[10] = 1 << 1 | 1 << 5 | 1 << 6;
        let fd: i64;
        unsafe { std::arch::asm!("syscall", inlateout("rax") 298i64 => fd, in("rdi") a.as_ptr(), in("rsi") 0, in("rdx") -1i64, in("r10") -1i64, in("r8") 0, out("rcx") _, out("r11") _) };
        (fd >= 0).then(|| unsafe { std::fs::File::from_raw_fd(fd as i32) })
    }).collect()
}
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
fn counters() -> Vec<std::fs::File> { Vec::new() }
fn count(c: &[std::fs::File]) -> f64 {
    c.iter().map(|mut c| { let mut b = [0; 8]; std::io::Read::read_exact(&mut c, &mut b).map_or(0.0, |()| u64::from_ne_bytes(b) as f64 / 1e6) }).sum()
}
/// processor time used so far, in ms
fn cpu() -> f64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    s.rsplit(')').next().map_or(0.0, |r| r.split_whitespace().skip(11).take(2).filter_map(|v| v.parse::<f64>().ok()).sum::<f64>() * 10.0)
}
fn finger(at: Vec3) -> Touch {
    let eye = vec3(-60.0, -200.0, 160.0);
    Touch { from: at + eye, dir: eye * -1.0, mm: 0.05, far: eye.length() }
}
fn row(name: &str, held: f64, seen: f64, rest: &str) { println!("{name:52} held {held:8.1} ms   seen after {seen:9.1} ms   {rest}"); }
fn n(f: &str) -> Num { f.parse::<f64>().map_or_else(|_| Num::Formula { f: f.into() }, Num::Value) }
fn shape(d: &mut Design, kind: Kind, how: How, body: u32, at: [&str; 3], given: &[(&str, &str)]) -> u32 {
    let sizes = kind.sizes().iter().map(|s| (s.key.to_string(), given.iter().find(|x| x.0 == s.key).map_or(Num::Value(s.start), |x| n(x.1)))).collect();
    d.add(What::Shape { kind, sizes, text: String::new(), place: Place { x: n(at[0]), y: n(at[1]), lift: n(at[2]), ..Place::at(0.0, 0.0) }, how, body, drawn: None })
}
/// A plate with holes, pins, pockets, blocks and round edges, `steps` of them, each on a place of its own; all stand on the named thickness.
fn part(steps: usize) -> (Design, u32) {
    let (mut d, mut c) = (Design::default(), Computer::default());
    d.names.push(("thick".into(), "10 mm".into()));
    let b = shape(&mut d, Kind::Box, How::New, 0, ["0", "0", "0"], &[("width", "210"), ("depth", "110"), ("height", "thick")]);
    let mut pin = (0.0, 0.0);
    for k in 1..steps {
        let (x, y) = (-95.0 + 10.0 * ((k - 1) % 20) as f64, -45.0 + 10.0 * ((k - 1) / 20) as f64);
        let (tx, ty) = (x.to_string(), y.to_string());
        match k % 5 {
            1 => { shape(&mut d, Kind::Cylinder, How::Adds, b, [&tx, &ty, "thick - 1"], &[("diameter", "6"), ("height", "8")]); pin = (x, y); }
            2 => {
                let s = c.compute(&d, &Store::default(), &Job::new()).unwrap();
                let s = &s.body(b).unwrap().solid;
                let e = (0..s.edges().len()).find(|e| { let e = &s.edges()[*e]; e.closed && (e.center.x - pin.0).hypot(e.center.y - pin.1) < 0.1 && e.center.z > 16.0 }).unwrap();
                let edges = vec![EdgeRef::of(s, e as u32).unwrap()];
                d.add(What::Blend { body: b, edges, bevel: false, size: 1.0.into(), other: 0.0.into() });
            }
            3 => { shape(&mut d, Kind::Hole, How::Cuts, b, [&tx, &ty, "thick"], &[("diameter", "4")]); }
            4 => { shape(&mut d, Kind::Box, How::Cuts, b, [&tx, &ty, "thick"], &[("width", "5"), ("depth", "5"), ("height", "4")]); }
            _ => { shape(&mut d, Kind::Box, How::Adds, b, [&tx, &ty, "thick - 1"], &[("width", "6"), ("depth", "6"), ("height", "5")]); }
        }
    }
    (d, b)
}
fn open(s: &Session, d: &Design) { s.load(d.clone(), Models::new()); assert!(s.settle(LONG)); }
/// When the first new picture is there, and when the result that is kept.
fn both(s: &Session, t: Instant, name: &str, held: f64, rest: &str) {
    let before = s.scene().0;
    while s.scene().0 == before && !s.settle(Duration::ZERO) { std::thread::sleep(Duration::from_micros(200)) }
    let seen = ms(t);
    assert!(s.settle(LONG));
    row(name, held, seen, &format!("done after {:.1} ms {rest}", ms(t)));
}
/// One size again and again, as with the arrow: what the finger waits for.
fn drag(name: &str, s: &Session, handle: &str) {
    let shown = s.shown();
    let Some(h) = shown.handles.iter().find(|h| h.id == handle) else { println!("{name}: no handle {handle}: {:?}", shown.handles.iter().map(|h| h.id.clone()).collect::<Vec<_>>()); return };
    let (at, dir) = (v3(h.at), v3(h.dir));
    assert!(s.grab(finger(at)));
    let (mut held, mut seen) = (Vec::new(), Vec::new());
    for k in 1..=20 { let t = Instant::now(); s.drag(finger(at + dir * (0.5 * f64::from(k)))); held.push(ms(t)); s.settle(LONG); seen.push(ms(t)); }
    let t = Instant::now(); s.drop(true); s.settle(LONG); let end = ms(t);
    for v in [&mut held, &mut seen] { v.sort_by(f64::total_cmp) }
    row(name, held[19], seen[10], &format!("slowest {:.0} ms, letting go {end:.0} ms", seen[19]));
}
/// A ball with waves, as a scan or a figure has them.
fn waves(many: usize) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let (rings, around) = ((many as f64 / 4.0).sqrt() as u32, ((many as f64 / 4.0).sqrt() * 2.0) as u32);
    let mut c: Vec<[f32; 3]> = Vec::new(); let mut f: Vec<[u32; 3]> = Vec::new();
    for i in 0..=rings { for j in 0..around { let (a, b) = (f64::from(i) / f64::from(rings) * std::f64::consts::PI, f64::from(j) / f64::from(around) * std::f64::consts::TAU); let r = 50.0 + (a * 20.0).sin() * (b * 24.0).sin(); c.push([(r * a.sin() * b.cos()) as f32, (r * a.sin() * b.sin()) as f32, (r * a.cos()) as f32 + 51.0]) } }
    for i in 0..rings { for j in 0..around { let (p, q) = (i * around + j, i * around + (j + 1) % around); if i > 0 { f.push([p, q, q + around]) } if i + 1 < rings { f.push([p, q + around, p + around]) } } }
    (c, f)
}
/// The vase of the test "views that take long": 1.4 million triangles, closed, with a flat bottom and top.
fn vase(n: u32, rings: u32) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let ring = |z: f32, k: f32| (0..n).map(move |i| { let a = i as f32 / n as f32 * std::f32::consts::TAU; let r = 20.0 + 5.0 * (3.0 * a + k).sin(); [r * a.cos(), r * a.sin(), z] });
    let mut c: Vec<[f32; 3]> = (0..=rings).flat_map(|k| ring(k as f32 * 36.0 / rings as f32, k as f32 * 2.4 / rings as f32)).collect();
    let mut t = Vec::new();
    for k in 0..rings { for i in 0..n { let (a, b) = (k * n + i, k * n + (i + 1) % n); t.extend([[a, b, a + n], [b, b + n, a + n]]) } }
    c.extend([[0.0, 0.0, 0.0], [0.0, 0.0, 36.0]]);
    let last = (rings + 1) * n;
    for i in 0..n { let j = (i + 1) % n; t.extend([[last, j, i], [last + 1, rings * n + i, rings * n + j]]) }
    (c, t)
}
/// The corners of a binary STL file, each place once.
fn stl(path: &str) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let d = std::fs::read(path).unwrap();
    let (mut c, mut f, mut all) = (Vec::new(), Vec::new(), std::collections::HashMap::new());
    for t in d[84..].chunks_exact(50) {
        f.push([0, 1, 2].map(|k| { let p = [0, 1, 2].map(|i| f32::from_le_bytes(t[12 + 12 * k + 4 * i..][..4].try_into().unwrap())); *all.entry(p.map(f32::to_bits)).or_insert_with(|| { c.push(p); c.len() as u32 - 1 }) }));
    }
    (c, f)
}
fn main() {
    let only: Vec<String> = std::env::args().skip(1).collect();
    let want = |k: &str| only.is_empty() || only.iter().any(|o| k.contains(o.as_str()));
    println!("{} threads", std::thread::available_parallelism().map_or(1, |n| n.get()));

    for k in [10usize, 50, 200] { if want("steps") {
        let (d, b) = part(k);
        let s = Session::new(|| {});
        let t = Instant::now(); s.load(d.clone(), Models::new()); let held = ms(t); both(&s, t, &format!("{k} steps: open the design"), held, "");
        assert!(s.state().notes.is_empty(), "{:?}", s.state().notes);
        for (what, v) in [("the thickness everything stands on", "10.5"), ("the same again, back", "10")] { let t = Instant::now(); s.set_name("thick", v).unwrap(); let held = ms(t); both(&s, t, &format!("{k} steps: {what}"), held, ""); }
        let holes: Vec<u32> = d.steps.iter().filter(|s| matches!(&s.what, What::Shape { kind: Kind::Hole, .. })).map(|s| s.id).collect();
        for (what, id) in [("a hole early on", holes[0]), ("a hole in the middle", holes[holes.len() / 2]), ("the last hole", holes[holes.len() - 1])] {
            s.select_step(id); s.settle(LONG);
            let t = Instant::now(); s.set("diameter", "4.4").unwrap(); let held = ms(t); both(&s, t, &format!("{k} steps: {what}, typed"), held, "");
        }
        drag(&format!("{k} steps: the last hole, pulled"), &s, "diameter");
        s.select_step(b); s.settle(LONG); drag(&format!("{k} steps: the plate's width, pulled"), &s, "width");
        let t = Instant::now(); s.undo(); let held = ms(t); both(&s, t, &format!("{k} steps: undo"), held, "");
    } }

    for k in [10usize, 50, 200] { if want("drawing") {
        // rectangles that hang on each other, each with two sizes
        let mut q = Sketch::default();
        let mut last = None;
        for i in 0..k / 4 {
            let (x, y) = ((i % 12) as f64 * 12.0, (i / 12) as f64 * 12.0);
            let (p, l) = q.rectangle((x, y), (x + 10.0, y + 8.0));
            q.say(Rule::Length { line: l[0], value: 10.0.into() });
            q.say(Rule::Length { line: l[1], value: 8.0.into() });
            if let Some(o) = last.filter(|_| i % 12 > 0) { q.say(Rule::Across { p: o, q: p[0], value: 2.0.into() }); q.say(Rule::Up { p: o, q: p[0], value: 0.0.into() }); }
            last = Some(p[1]);
        }
        let end = q.at(last.unwrap()).unwrap();
        let mut d = Design::default();
        let id = d.add(What::Draw { on: None, plane: Plane::default(), sketch: q });
        let s = Session::new(|| {});
        open(&s, &d); s.select_step(id); s.settle(LONG); s.act("edit"); s.settle(LONG);
        let at = vec3(end.x, end.y, 0.0);
        if !s.grab(finger(at)) { println!("drawing with {k} lines: nothing to take; pen: {}", s.shown().pen.is_some()); continue }
        let (mut held, mut seen) = (Vec::new(), Vec::new());
        for i in 1..=20 { let t = Instant::now(); s.drag(finger(at + vec3(0.3 * f64::from(i), 0.2 * f64::from(i), 0.0))); held.push(ms(t)); s.settle(LONG); seen.push(ms(t)); }
        s.drop(true);
        for v in [&mut held, &mut seen] { v.sort_by(f64::total_cmp) }
        row(&format!("drawing with {k} lines: a point, pulled"), held[10], seen[10], &format!("slowest held {:.0}, seen {:.0} ms", held[19], seen[19]));
    } }

    for (k, height, angle) in [(25, 0.02, 6.0), (100, 0.004, 3.0), (500, 0.0008, 1.35)] { if want("boolean") {
        let j = Job::new();
        let detail = make::Detail { height, angle };
        let (a, b) = (make::ball(40.0, detail, 1).unwrap(), make::ball(30.0, detail, 2).unwrap().moved(vec3(31.0, 5.0, 3.0)).unwrap());
        for (name, f) in [("joined", combine::join as fn(&_, &_, &_) -> _), ("cut", combine::cut)] { let t = Instant::now(); let r = f(&a, &b, &j).unwrap(); row(&format!("boolean: two balls, about {k},000 triangles, {name}"), 0.0, ms(t), &format!("{} + {} > {}", a.triangles().len(), b.triangles().len(), r.solid.triangles().len())); }
    } }

    for k in [1usize, 50, 500] { if want("round") {
        let mut d = Design::default();
        let b = shape(&mut d, Kind::Box, How::New, 0, ["0", "0", "0"], &[("width", "190"), ("depth", "110"), ("height", "5")]);
        let posts = k.div_ceil(4);
        for i in 0..posts { shape(&mut d, Kind::Box, How::Adds, b, [&(-84.0 + 12.0 * (i % 15) as f64).to_string(), &(-48.0 + 12.0 * (i / 15) as f64).to_string(), "4"], &[("width", "8"), ("depth", "8"), ("height", "11")]); }
        let mut c = Computer::default();
        let st = c.compute(&d, &Store::default(), &Job::new()).unwrap();
        let q = &st.body(b).unwrap().solid;
        let edges: Vec<EdgeRef> = (0..q.edges().len()).filter(|e| { let e = &q.edges()[*e]; let (x, y) = (q.positions()[e.corners[0] as usize], q.positions()[e.corners[e.corners.len() - 1] as usize]); matches!(e.curve, Curve3::Line) && (x.x - y.x).abs() + (x.y - y.y).abs() < 1e-6 && e.center.z > 9.0 }).take(k).map(|e| EdgeRef::of(q, e as u32).unwrap()).collect();
        assert_eq!(edges.len(), k);
        d.add(What::Blend { body: b, edges, bevel: false, size: 1.5.into(), other: 0.0.into() });
        let t = Instant::now(); let r = c.compute(&d, &Store::default(), &Job::new()).unwrap();
        row(&format!("round {k} edges at once"), 0.0, ms(t), &format!("{} triangles {:?}", r.bodies[0].solid.triangles().len(), r.notes.first().map(|n| n.text.to_string())));
    } }

    for m in std::env::var("MILLIONS").map_or(vec![1usize, 5], |m| vec![m.parse().unwrap()]) { if want("mesh") {
        let (c, f) = waves(m * 1_000_000);
        let count = f.len();
        let s = Session::new(|| {});
        let t = Instant::now(); s.open(c, f, Source::default(), OpenOptions { unit: Unit::Millimeter, ..OpenOptions::default() }); let held = ms(t); s.settle(LONG);
        row(&format!("mesh of {:.1} million triangles: opened", count as f64 / 1e6), held, ms(t), &format!("{:?}; most memory {} MB", s.shown().message.map(|m| m.to_string()), memory()));
        solidkit::watch::report();
        if s.state().bodies.is_empty() { continue }
        let t = Instant::now(); let (_, scene) = s.scene(); row("   its picture is made", 0.0, ms(t), &format!("{} layers", scene.layers.len()));
        s.arm(Kind::Hole); let t = Instant::now(); s.tap(finger(vec3(0.0, 0.0, 101.0))); let held = ms(t); s.settle(LONG); row("   a hole by one touch", held, ms(t), &format!("{:?}; most memory {} MB", s.shown().message.map(|m| m.to_string()), memory()));
        drag("   its diameter, pulled", &s, "diameter");
    } }
    if only.first().is_some_and(|o| o == "dump") { for k in [10, 50, 200] { std::fs::write(format!("{}/d{k}.json", only[1]), serde_json::to_string(&part(k).0).unwrap()).unwrap() } return }
    if only.iter().any(|o| o == "again") { let c0 = counters(); let (d, _) = part(200); let c1 = count(&c0); let t = Instant::now(); let mut n = 0; while t.elapsed().as_secs() < 12 { let mut c = Computer::default(); std::hint::black_box(c.compute(&d, &Store::default(), &Job::new())); n += 1; } println!("{n} times, {:.0} ms each, {:.0} ms of processor time, {:.0} million instructions", ms(t) / f64::from(n), cpu() / f64::from(n), (count(&c0) - c1) / f64::from(n)); return }
    // the steps of opening a mesh: "open" the ball with waves, "open FILE.stl" that file (binary)
    if only.first().is_some_and(|o| o == "open") {
        let (c, f) = match only.get(1) { Some(p) if p == "vase" => vase(1200, 600), Some(p) => stl(p), None => waves(1_000_000) };
        for (what, repair, find_faces) in [("repaired", true, false), ("with its faces", true, true)] {
            let c0 = counters(); let t = Instant::now();
            let r = solidkit::open::triangles(&c, &f, &OpenOptions { unit: Unit::Millimeter, repair, find_faces, ..OpenOptions::default() }, &Job::new());
            println!("{} triangles {what}: {:.0} ms, {:.0} million instructions, {}", f.len(), ms(t), count(&c0), r.map_or_else(|e| e.to_string(), |o| format!("{} faces, print {:x}, {:?}", o.solid.faces().len(), o.solid.fingerprint(), o.report.repairs)));
            solidkit::watch::report();
        }
        return
    }
    if only.iter().any(|o| o == "quick") { let c0 = counters(); let (mut d, b) = part(200); let c1 = count(&c0); let (t, mut n, mut c) = (Instant::now(), 0, Computer::default()); solidkit::watch::report(); println!("--"); while t.elapsed().as_secs() < 12 { n += 1; d.change(b, |w| if let What::Shape { sizes, .. } = w { sizes[0].1 = (210.0 + 0.5 * f64::from(n % 20)).into() }); std::hint::black_box(c.compute_for(&d, &Store::default(), &Job::new(), true)); } println!("{n} times, {:.0} ms each, {:.0} million instructions", ms(t) / f64::from(n), (count(&c0) - c1) / f64::from(n)); solidkit::watch::report(); return }
    if only.iter().any(|o| o == "where") {
        let (d, _) = part(200);
        let mut c = Computer::default(); let _ = c.compute(&d, &Store::default(), &Job::new()); solidkit::watch::report(); println!("-- once more, all anew");
        let t = Instant::now(); let mut c = Computer::default(); let s = c.compute(&d, &Store::default(), &Job::new()).unwrap(); println!("{:.0} ms, {} triangles", ms(t), s.bodies[0].solid.triangles().len()); solidkit::watch::report();
    }
    let _ = Font::new(Vec::new());
}
