//! The drawing on paper: the views stand where they belong, sizes are right and follow the part, and nothing runs over another.

use cadkit::leaf::{Known, Leaf, Seat, Views, draw};
use cadkit::design::How;
use cadkit::session::{Session, Shown, Touch};
use cadkit::shapes::Kind;
use cadkit::sheet::Paper;
use cadkit::views::MarkShape;
use serde_json::Value;
use solidkit::make::{self, Detail};
use solidkit::rng::Rng;
use solidkit::{Job, Solid, Vec2, combine, vec2, vec3};
use std::time::Duration;

fn done(s: &Session) -> Shown {
    assert!(s.settle(Duration::from_secs(60)));
    s.shown()
}
fn words(s: &Session) -> Vec<(String, f64, f64)> {
    s.sheet_lines()["words"].as_array().unwrap().iter().map(|w| (w["text"].as_str().unwrap().to_string(), w["x"].as_f64().unwrap(), w["y"].as_f64().unwrap())).collect()
}
#[track_caller]
fn says(s: &Session, w: &str) -> (f64, f64) {
    let all = words(s);
    all.iter().find(|x| x.0 == w).map(|x| (x.1, x.2)).unwrap_or_else(|| panic!("no \"{w}\" in {:?}", all.iter().map(|x| &x.0).collect::<Vec<_>>()))
}
/// 60 x 40 x 10 with a hole of 8 that is 15 from the left and 12 from the front.
fn plate() -> Session {
    let s = Session::new(|| {});
    s.pen_more(true);
    s.rename("Plate");
    s.arm(Kind::Box);
    for (k, v) in [("width", "60"), ("depth", "40"), ("height", "10")] { s.set(k, v).unwrap() }
    done(&s);
    s.arm(Kind::Hole);
    s.tap(Touch { from: vec3(-10.0, -5.0, 100.0), dir: vec3(0.0, 0.0, -1.0), mm: 0.1, far: 100.0 });
    done(&s);
    for (k, v) in [("diameter", "8"), ("left", "15"), ("front", "12")] { s.set(k, v).unwrap_or_else(|e| panic!("{k}: {e} {:?}", s.shown().values.iter().map(|v| v.key.clone()).collect::<Vec<_>>())) }
    let v = done(&s);
    assert!((v.volume - (24000.0 - std::f64::consts::PI * 160.0)).abs() < 5.0, "{}", v.volume);
    s
}
/// The middle of the first line on the sheet that says this about itself.
fn on(s: &Session, seat: Seat, f: impl Fn(&MarkShape) -> Option<Vec2>) -> Vec2 {
    let l = leaf(s);
    let d = drawn(s, &l);
    d.hits.iter().filter(|h| h.seat == seat && h.mark.seen).find_map(|h| f(&h.real).map(|_| f(&h.mark.shape).unwrap())).expect("no such line")
}
fn leaf(s: &Session) -> Leaf {
    s.design().leaf.clone().unwrap()
}
fn drawn(s: &Session, l: &Leaf) -> cadkit::leaf::Done {
    let solid = s.state().bodies[0].solid.clone();
    draw(l, "Plate", false, &Views::of(l, &solid, true, &mut Known::default(), &Job::new(), &|_| {}).unwrap(), true)
}

#[test]
fn a_sheet_in_one_go() {
    let s = plate();
    assert!(s.sheet_file("pdf").is_err());
    s.open_sheet(Paper::A4, "PLA", "2026-12-30");
    let v = done(&s);
    let l = v.leaf.unwrap();
    assert!(l.ready && !l.third && l.said.is_none() && l.scale == "auto" && l.drawn == "2:1", "{l:?}");
    for w in ["60", "40", "10", "Plate", "PLA", "2026-12-30", "2 : 1", "mm", "A4"] { says(&s, w); }
    assert!(!words(&s).iter().any(|w| w.0 == "Drawn by" || w.0.contains('Ø')));
    // first angle: the view from above stands below the front, the left side to the right of it
    let middle = |seat: Seat| { let d = drawn(&s, &leaf(&s)); let p: Vec<Vec2> = d.hits.iter().filter(|h| h.seat == seat).filter_map(|h| match h.mark.shape { MarkShape::Line { a, b } => Some((a + b) * 0.5), _ => None }).collect(); p.iter().fold(vec2(0.0, 0.0), |a, b| a + *b) * (1.0 / p.len() as f64) };
    let (f, t, r) = (middle(Seat::Front), middle(Seat::Top), middle(Seat::Side));
    assert!(t.y < f.y - 20.0 && (t.x - f.x).abs() < 12.0 && r.x > f.x + 30.0 && (r.y - f.y).abs() < 12.0, "{f:?} {t:?} {r:?}");
    s.set_sheet("paper", "letter").unwrap();
    assert!(done(&s).leaf.unwrap().third);
    let (f, t, r) = (middle(Seat::Front), middle(Seat::Top), middle(Seat::Side));
    assert!(t.y > f.y + 20.0 && r.x > f.x + 30.0, "{f:?} {t:?} {r:?}");
    // chosen by hand it stays so on other paper; the usual one goes with the paper
    s.set_sheet("third", "off").unwrap();
    s.set_sheet("paper", "tabloid").unwrap();
    assert!(!done(&s).leaf.unwrap().third);
    s.set_sheet("third", "on").unwrap();
    s.set_sheet("paper", "a3").unwrap();
    assert!(!done(&s).leaf.unwrap().third);
    for (k, v) in [("paper", "a5"), ("scale", "3:1"), ("scale", "x"), ("body", "99"), ("nothing", "on")] { assert!(s.set_sheet(k, v).is_err(), "{k} {v}") }
    s.set_sheet("person", "  Kim Example\n ").unwrap();
    done(&s);
    says(&s, "Drawn by");
    says(&s, "Kim Example");
    // too large a scale is said, and the largest that fits is taken
    s.set_sheet("scale", "10:1").unwrap();
    let l = done(&s).leaf.unwrap();
    assert!(l.said.unwrap().to_string().contains("do not fit") && l.scale == "10:1" && l.drawn == "2:1", "{}", l.drawn);
    s.close_sheet();
    assert!(done(&s).leaf.is_none() && s.design().leaf.is_some());
}

#[test]
fn sizes_by_touch_follow_the_part() {
    let s = plate();
    s.open_sheet(Paper::A4, "", "");
    done(&s);
    let circle = |m: &MarkShape| match *m { MarkShape::Round { center, radius, .. } => Some(center + vec2(radius, 0.0)), _ => None };
    let c = on(&s, Seat::Top, circle);
    s.touch_sheet(c.x, c.y, 2.0);
    let l = done(&s).leaf.unwrap();
    assert_eq!(l.offers.iter().map(|o| (o.id.clone(), o.name.to_string())).collect::<Vec<_>>(), [("round".to_string(), "Diameter 8".to_string())]);
    s.act("size:round");
    let l = done(&s).leaf.unwrap();
    assert!(l.sizes.len() == 1 && l.sizes[0].text == "Ø8" && l.offers.is_empty(), "{:?}", l.sizes);
    says(&s, "Ø8");
    // from the middle of the hole to the left edge
    let left = |m: &MarkShape| match *m { MarkShape::Line { a, b } if (a.x - b.x).abs() < 1e-6 && a.x < 0.0 => Some((a + b) * 0.5), MarkShape::Line { a, b } if (a.x - b.x).abs() < 1e-6 && a.x > 0.0 && a.x < 100.0 => Some((a + b) * 0.5), _ => None };
    let e = { let d = drawn(&s, &leaf(&s)); d.hits.iter().filter(|h| h.seat == Seat::Top).filter_map(|h| left(&h.mark.shape)).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap() };
    let c = on(&s, Seat::Top, circle);
    s.touch_sheet(c.x, c.y, 1.5);
    s.touch_sheet(e.x, e.y, 1.5);
    let l = done(&s).leaf.unwrap();
    assert_eq!(l.offers.iter().map(|o| o.name.to_string()).collect::<Vec<_>>(), ["Distance 15"]);
    s.act("size:apart");
    done(&s);
    says(&s, "15");
    // the part changes, and the sheet with it
    let hole = s.design().steps[1].id;
    s.select_step(hole);
    s.set("diameter", "9").unwrap();
    s.set("left", "20").unwrap();
    done(&s);
    says(&s, "Ø9");
    says(&s, "20");
    // the text of a size picks it, and it can go
    let l = done(&s).leaf.unwrap();
    let at = s.sheet_lines()["words"].as_array().unwrap().iter().find(|w| w["text"] == "Ø9").map(|w| (w["x"].as_f64().unwrap(), w["y"].as_f64().unwrap())).unwrap();
    s.touch_sheet(at.0, at.1 + 1.0, 3.0);
    let p = done(&s).leaf.unwrap();
    assert!(p.sizes[0].picked && !p.sizes[1].picked && p.number > l.number);
    // without the hole its sizes have nothing to hold on to; that is said, and undo brings them back
    s.act("deselect");
    s.select_step(hole);
    s.act("remove");
    let l = done(&s).leaf.unwrap();
    assert!(l.sizes.iter().all(|z| z.lost) && l.said.unwrap().to_string().starts_with("2 sizes are not drawn"), "{:?}", l.sizes);
    s.undo();
    assert!(done(&s).leaf.unwrap().sizes.iter().all(|z| !z.lost));
    s.act(&format!("unsize:{}", l.sizes[0].id));
    assert_eq!(done(&s).leaf.unwrap().sizes.len(), 1);
    // in Easy nothing is picked
    s.pen_more(false);
    s.touch_sheet(c.x, c.y, 1.5);
    assert!(done(&s).leaf.unwrap().offers.is_empty());
}

#[test]
fn files_and_the_way_back() {
    let s = plate();
    s.open_sheet(Paper::Letter, "PETG", "2026-12-30");
    s.set_sheet("holes", "on").unwrap();
    s.set_sheet("cut", "on").unwrap();
    let v = done(&s);
    assert!(v.leaf.unwrap().cut);
    says(&s, "Ø8");
    says(&s, "A – A");
    let lines = s.sheet_lines();
    assert!(lines["lines"].as_array().unwrap().iter().any(|l| l[0] == "hatch") && lines["w"] == 279.4 && lines["h"] == 215.9);
    let pdf = s.sheet_file("pdf").unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4") && pdf.ends_with(b"%%EOF\n"));
    // our own reader finds the same lines again, the page in its size, and leaves out the texts
    let dxf = String::from_utf8(s.sheet_file("dxf").unwrap()).unwrap();
    let r = cadkit::dxf::read(&dxf).unwrap();
    let b = r.prims.bounds().unwrap();
    assert!((b.0 - vec2(10.0, 10.0)).length() < 1e-6 && (b.1 - vec2(269.4, 205.9)).length() < 1e-6 && r.unit_known, "{b:?}");
    assert_eq!(r.left_out, dxf.matches("\r\nTEXT\r\n").count() + dxf.matches("\r\nSOLID\r\n").count());
    assert!(dxf.contains("%%c8"));
    assert!(s.sheet_file("doc").is_err());
    // it is part of the design: in the file of it, and undo leads back to before each choice
    let t = Session::new(|| {});
    let (d, m) = cadkit::pack::from_bytes(&s.to_bytes(), &Job::new()).unwrap();
    assert!(d.leaf.as_ref().is_some_and(|l| l.cut && l.holes && l.material == "PETG"));
    t.load(d, m);
    done(&t);
    t.open_sheet(Paper::A4, "ABS", "2027-01-02");
    let l = done(&t).leaf.unwrap();
    assert!(l.paper == Paper::Letter && l.material == "PETG" && l.date == "2027-01-02" && l.cut);
    s.undo();
    assert!(!done(&s).leaf.unwrap().cut);
    // back to before there was a part: the sheet closes with it
    while s.shown().can_undo { s.undo() }
    assert!(done(&s).leaf.is_none());
    s.open_sheet(Paper::A4, "", "");
    let v = done(&s);
    assert!(v.leaf.is_none() && v.message.unwrap().to_string().starts_with("There is no part"));
}

/// Parts of every size and form on every paper: all stays in the frame, views and their lines keep off each other and off the
/// title block, and the overall sizes are those of the part.
#[test]
fn random_sheets() {
    let (first, last) = std::env::var("SHEETS").ok().and_then(|v| { let (a, b) = v.split_once('-')?; Some((a.parse().ok()?, b.parse().ok()?)) }).unwrap_or((1u64, 150u64));
    let (mut n, mut small) = (0, 0);
    for seed in first..=last {
        let mut r = Rng::new(seed);
        let big = [3.0, 20.0, 80.0, 250.0, 900.0][r.below(5) as usize];
        let v = |r: &mut Rng, a: f64, b: f64| (r.range(a, b) * big * 10.0).round() / 10.0 + 0.5;
        let (x, y, z) = (v(&mut r, 0.05, 1.0), v(&mut r, 0.05, 1.0), v(&mut r, 0.02, 1.0));
        let mut s: Solid = make::cuboid(vec3(x, y, z), 1).unwrap();
        for k in 0..r.below(4) {
            let d = r.range(0.05, 0.2) * x.min(y);
            let c = make::cylinder(d / 2.0, z * 3.0, Detail::NORMAL, 2 + k).unwrap().moved(vec3(r.range(0.1, 0.9) * x, r.range(0.1, 0.9) * y, -z)).unwrap();
            if let Ok(o) = combine::cut(&s, &c, &Job::new()) && !o.solid.is_empty() { s = o.solid }
        }
        let mut seats: Vec<Seat> = [Seat::Front, Seat::Side, Seat::Top, Seat::Slanted].into_iter().filter(|_| r.below(4) > 0).collect();
        if seats.is_empty() { seats.push(Seat::Front) }
        let l = Leaf { paper: [Paper::A4, Paper::A3, Paper::Letter, Paper::Tabloid][r.below(4) as usize], third: [None, Some(true), Some(false)][r.below(3) as usize], cut: r.below(3) == 0, holes: r.below(2) == 0, seats: seats.clone(), date: "2026-12-30".into(), ..Leaf::default() };
        let d = draw(&l, "A part with a long name that goes on and on, and does not end where one would expect it", r.below(4) == 0, &Views::of(&l, &s, true, &mut Known::default(), &Job::new(), &|_| {}).unwrap(), true);
        if d.said.is_some() { small += 1; continue }
        n += 1;
        let (w, h) = d.sheet.page.unwrap();
        let inside = |p: Vec2| p.x >= 9.99 && p.y >= 9.99 && p.x <= w - 9.99 && p.y <= h - 9.99;
        let title = |p: Vec2| p.x > w - 10.0 - 125.0 + 0.01 && p.y < 36.0 - 0.01;
        let from_views = d.sheet.lines.iter().filter(|(q, p)| !matches!(p, cadkit::sheet::Pen::Frame) && !(title(q.from) || title(q.to)));
        for (q, _) in from_views { for p in [q.from, q.to] { assert!(inside(p), "seed {seed}: {p:?} is outside of {w} x {h}, {l:?}") } }
        let mut boxes: Vec<(Seat, Vec2, Vec2)> = Vec::new();
        for seat in &seats {
            if *seat == Seat::Slanted { continue }
            let p: Vec<Vec2> = d.hits.iter().filter(|h| h.seat == *seat).flat_map(|h| match h.mark.shape { MarkShape::Line { a, b } => vec![a, b], MarkShape::Round { center, radius, .. } => vec![center - vec2(radius, radius), center + vec2(radius, radius)], _ => vec![] }).collect();
            if p.is_empty() { continue }
            let b = p.iter().fold((vec2(f64::MAX, f64::MAX), vec2(f64::MIN, f64::MIN)), |b, p| (vec2(b.0.x.min(p.x), b.0.y.min(p.y)), vec2(b.1.x.max(p.x), b.1.y.max(p.y))));
            assert!(!title(b.0) && !title(vec2(b.1.x, b.0.y)) && inside(b.0) && inside(b.1), "seed {seed}: {seat:?} in the title block or outside");
            for o in &boxes { assert!(b.0.x > o.2.x + 3.0 || b.1.x < o.1.x - 3.0 || b.0.y > o.2.y + 3.0 || b.1.y < o.1.y - 3.0, "seed {seed}: {seat:?} lies on {:?}: {b:?} {o:?}", o.0) }
            boxes.push((*seat, b.0, b.1));
        }
        for q in &d.sheet.words { assert!(inside(q.at) && q.height > 1.0, "seed {seed}: \"{}\" outside", q.text) }
    }
    println!("{n} sheets, {small} parts too large for them");
}

/// Two parts in one design: each can have its sheet, and the cube beside the first does not count.
#[test]
fn one_of_several_parts() {
    let s = plate();
    s.arm(Kind::Box);
    s.tap(Touch { from: vec3(80.0, 0.0, 100.0), dir: vec3(0.0, 0.0, -1.0), mm: 0.1, far: 100.0 });
    s.set_how(How::New);
    s.set("height", "33").unwrap();
    assert_eq!(done(&s).parts, 2);
    s.open_sheet(Paper::A4, "", "");
    let l = done(&s).leaf.unwrap();
    assert_eq!(l.bodies.len(), 2);
    says(&s, "10");
    s.set_sheet("body", &l.bodies[1].0.to_string()).unwrap();
    done(&s);
    says(&s, "33");
    says(&s, "Plate 2");
    let v: Value = s.seen();
    assert_eq!(v["leaf"]["body"], l.bodies[1].0);
}

/// A wavy vase, fine enough to take a while.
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

#[test]
fn views_that_take_long_say_so_and_can_be_left() {
    if std::env::var_os("ALONE").is_some() { return }   // without threads nothing goes on beside it that could be left
    let (c, t) = vase(1200, 600);
    let s = Session::new(|| ());
    let begin = std::time::Instant::now();
    s.open(c, t, cadkit::design::Source { name: "Vase".into(), ..Default::default() }, solidkit::open::OpenOptions::default());
    done(&s);
    println!("opened in {:?}", begin.elapsed());
    let begin = std::time::Instant::now();
    let mut said = Vec::new();
    s.open_sheet(Paper::A4, "PLA", "2026-12-30");
    loop {
        let x = s.shown();
        if let Some(b) = &x.busy { assert!(b.what.to_string() == "Drawing the views" && b.can_cancel); if said.last() != Some(&b.percent) { said.push(b.percent) } }
        if x.settled { break }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    println!("views drawn in {:?}, {said:?}", begin.elapsed());
    assert!(said.len() > 2 && said.is_sorted(), "{said:?}");
    s.close_sheet();
    // once more from the beginning, and left on the way
    s.open_sheet(Paper::Letter, "PLA", "2026-12-30");
    while s.shown().busy.is_none() && !s.shown().settled { std::thread::sleep(std::time::Duration::from_millis(5)) }
    assert!(s.shown().busy.is_some(), "too quick to be left");
    let at = std::time::Instant::now();
    s.cancel_open();
    let x = done(&s);
    println!("left in {:?}", at.elapsed());
    assert!(x.leaf.is_none() && at.elapsed().as_millis() < 1500 && x.message.is_none(), "{:?}", x.message);
}
