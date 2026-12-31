//! Shapes from pictures: outlines where they belong, borders of the right width, everything closed, colors that are really there.
use makers::{Ask, Made, Printer, field::{self, Field, area, block, disk, mirrored, turned_over}, form::{Kind, Values}, logo::palette, maker, mesh::Mesh, picture::Picture, sample, stack::{Piece, stack}};
use solidkit::{Job, Vec2, rng::Rng, vec2};
use std::f64::consts::PI;

const ALL: [f64; 4] = [0.0, 0.0, 1.0, 1.0];
fn chosen(id: &str, l: &[(&str, &str)]) -> Values {
    let mut v = Values::new(maker(id).unwrap().fields);
    for (k, t) in l { v.set(k, t).unwrap() }
    v
}
fn made(id: &str, l: &[(&str, &str)], p: &Picture) -> makers::Result<Made> {
    (maker(id).unwrap().make)(&Ask { values: &chosen(id, l), picture: Some(p), crop: ALL, letters: None, printer: Printer { nozzle: 0.4 }, job: &Job::new() })
}
fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not {b}");
}
fn sound(m: &Mesh, what: &str) {
    assert!(m.is_closed(), "{what} is open");
    assert!(m.volume() > 0.0, "{what} is inside out");
}
fn size(m: &Mesh) -> [f64; 3] {
    let (l, h) = m.bounds().unwrap();
    std::array::from_fn(|i| h[i] - l[i])
}
/// `f` says the color of each point, from the upper left corner, in shares of the picture
fn picture(w: usize, h: usize, f: impl Fn(f64, f64) -> [u8; 4]) -> Picture {
    Picture { w, h, came: (w as u32, h as u32), rgba: (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| f((x as f64 + 0.5) / w as f64, (y as f64 + 0.5) / h as f64)).collect() }
}
const WHITE: [u8; 4] = [255; 4];
const BLACK: [u8; 4] = [0, 0, 0, 255];
fn flat(f: impl Fn(Vec2) -> f64) -> Field {
    Field::new(vec2(-20.0, -15.0), 0.16, 251, 188, f)
}

#[test]
fn an_outline_lies_where_the_shape_ends() {
    let c = flat(disk(vec2(1.0, 0.5), 9.0));
    let r = c.rings(0.02);
    assert_eq!(r.len(), 1);
    near(area(&r), PI * 81.0, 0.6);
    assert!(r[0].len() < 120, "{} points", r[0].len());
    assert!(r[0].iter().all(|p| ((*p - vec2(1.0, 0.5)).length() - 9.0).abs() < 0.03));
    // with a hole: it runs the other way round
    let h = c.without_shape(disk(vec2(1.0, 0.5), 4.0));
    let r = h.rings(0.02);
    assert_eq!(r.len(), 2);
    near(area(&r), PI * (81.0 - 16.0), 0.9);
    near(area(&mirrored(&r)), area(&r), 1e-6);
    near(area(&turned_over(&r)), -area(&r), 1e-9);
    near(area(&h.clone().filled().rings(0.02)), PI * 81.0, 0.6);
    assert_eq!(h.shapes(), 1);
    // what reaches the end of the net is closed there
    let all = flat(|_| 1.0).rings(0.0);
    assert_eq!(all.len(), 1);
    near(area(&all), 250.0 * 187.0 * 0.16 * 0.16, 8.0);
    assert!(flat(|_| -1.0).rings(0.0).is_empty() && flat(|_| -1.0).around().is_none());
    // two that touch at a corner stay two or become one, but never cross
    let two = flat(|p| if (p.x > 0.0) == (p.y > 0.0) && p.x.abs() < 5.0 && p.y.abs() < 5.0 { 1.0 } else { -1.0 }).rings(0.0);
    assert!(stack(0.0, &[Piece { rings: two, top: 1.0, ..Default::default() }]).unwrap().is_closed());
}

#[test]
fn a_border_has_its_width_everywhere() {
    // from numbers that say only what is inside, as they come from a picture
    let round = flat(|p| if disk(vec2(0.0, 0.0), 6.0)(p) > 0.0 { 1.0 } else { -1.0 }).depth();
    for i in 0..round.v.len() { let p = round.place(i % round.w, i / round.w); near(f64::from(round.v[i]), 6.0 - p.length(), 0.12) }
    let exact = flat(disk(vec2(0.0, 0.0), 6.0)).depth();
    for i in 0..exact.v.len() { let p = exact.place(i % exact.w, i / exact.w); near(f64::from(exact.v[i]), 6.0 - p.length(), 0.02) }
    for by in [-3.0, 1.0, 5.0] { near(area(&exact.grown(by).rings(0.01)), PI * (6.0f64 + by).powi(2), 0.03 * 40.0) }
    let b = flat(block(vec2(0.0, 0.0), vec2(10.0, 7.0), 2.0));
    near(area(&b.rings(0.01)), 20.0 * 14.0 - (4.0 - PI) * 4.0, 0.3);
    near(area(&b.depth().grown(3.0).rings(0.01)), 26.0 * 20.0 - (4.0 - PI) * 25.0, 0.6);
}

#[test]
fn specks_go_and_soft_edges_stay_in_place() {
    let f = flat(|p| disk(vec2(0.0, 0.0), 8.0)(p).max(disk(vec2(14.0, 0.0), 0.4)(p)).min(-disk(vec2(2.0, 0.0), 0.4)(p)));
    assert_eq!((f.shapes(), f.rings(0.0).len()), (2, 3));
    let g = f.without_specks(1.0);
    assert_eq!((g.shapes(), g.rings(0.0).len()), (1, 1));
    let s = flat(|p| if p.x < 3.0 { 0.5 } else { -0.5 }).softened(1.0).rings(0.01);
    let most = s[0].iter().map(|p| p.x).fold(f64::MIN, f64::max);
    near(most, 3.0, 0.1);
}

#[test]
fn pieces_on_each_other_become_one_closed_body() {
    let sq = |a: f64, b: f64| vec![vec2(a, a), vec2(b, a), vec2(b, b), vec2(a, b)];
    let turned = |r: Vec<Vec2>| r.into_iter().rev().collect::<Vec<_>>();
    // a plate, a step on it, and a ring on that whose hole is as wide as the one below
    let m = stack(0.0, &[Piece { rings: vec![sq(0.0, 10.0)], top: 2.0, ..Default::default() }, Piece { rings: vec![sq(1.0, 9.0), turned(sq(4.0, 6.0))], top: 5.0, ..Default::default() }, Piece { rings: vec![sq(3.0, 7.0), turned(sq(4.0, 6.0))], top: 6.0, ..Default::default() }]).unwrap();
    sound(&m, "steps");
    near(m.volume(), 200.0 + 60.0 * 3.0 + 12.0, 1e-3);
    // a pocket from below, and something that hangs over
    let m = stack(-1.0, &[Piece { rings: vec![sq(0.0, 10.0), turned(sq(3.0, 5.0))], top: 2.0, ..Default::default() }, Piece { rings: vec![sq(0.0, 10.0)], top: 3.0, ..Default::default() }, Piece { rings: vec![sq(-2.0, 12.0)], top: 4.0, ..Default::default() }]).unwrap();
    sound(&m, "pocket");
    near(m.volume(), 96.0 * 3.0 + 100.0 + 196.0, 1e-3);
    // outlines that cross can't be
    assert!(stack(0.0, &[Piece { rings: vec![sq(0.0, 10.0)], top: 2.0, ..Default::default() }, Piece { rings: vec![sq(5.0, 15.0)], top: 5.0, ..Default::default() }]).is_none());
}

#[test]
fn a_cutter_cuts_what_the_picture_shows() {
    // an L, so that right and left can be told apart, with much white around it
    let l = picture(300, 300, |x, y| if (0.3..0.7).contains(&x) && (0.3..0.7).contains(&y) && !(x > 0.45 && y < 0.55) { BLACK } else { WHITE });
    let m = made("cutter", &[("width", "60"), ("soft", "0"), ("grip", "6"), ("wall", "2"), ("blade", "0.8"), ("high", "20"), ("blade_high", "5"), ("grip_high", "3")], &l).unwrap();
    assert_eq!(m.parts.len(), 1);
    let c = &m.parts[0].mesh;
    sound(c, "cutter");
    // 60 wide inside, and the rim around it
    let s = size(c);
    near(s[0], 72.0, 0.5);
    near(s[1], 72.0, 0.5);
    near(s[2], 20.0, 1e-4);
    // at each height the ring is as wide as it was asked for: the length around the L is 240; at round corners outside a quarter circle comes on
    // top. The corner that goes in is as round as the wall is thick (2 mm), for slits narrower than that are closed
    let ring = |w: f64| 240.0 * w + 5.0 * PI / 4.0 * w * w + if w < 2.0 { PI / 4.0 * (4.0 - (2.0 - w).powi(2)) - 4.0 * w } else { -w * w - (1.0 - PI / 4.0) * 4.0 };
    near(c.volume(), ring(6.0) * 3.0 + ring(2.0) * 12.0 + ring(0.8) * 5.0, 60.0);
    // printed with the edge up it is the picture in a mirror: the long arm of the L stands on the right
    let inner: Vec<[f32; 3]> = c.pos.iter().copied().filter(|p| p[2] > 19.9 && p[1] > 20.0).collect();
    assert!(!inner.is_empty() && inner.iter().all(|p| p[0] > 5.0), "{inner:?}");
    // the stamp for the inside fits into it
    let m = made("cutter", &[("stamp", "on")], &sample::cat()).unwrap();
    assert_eq!(m.parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Cutter", "Stamp"]);
    for p in &m.parts { sound(&p.mesh, &p.name) }
    let (a, b) = (m.parts[0].mesh.bounds().unwrap(), m.parts[1].mesh.bounds().unwrap());
    assert!(b.0[0] > a.1[0] + 3.0, "beside it");
    near(size(&m.parts[1].mesh)[0], 70.0 - 1.2, 0.5);
    near(size(&m.parts[0].mesh)[0], 80.0, 0.5);
    // whiskers that reach the edge of the head are no cuts: the outline has none of them, and nothing stands inside
    let a = &m.parts[0].mesh;
    assert!(a.pos.iter().all(|p| !(p[0].abs() < 20.0 && p[1].abs() < 12.0)), "a wall inside");
    // several shapes are several cutters
    let two = picture(200, 100, |x, y| if (y - 0.5).abs() < 0.3 && ((x - 0.2).abs() < 0.1 || (x - 0.8).abs() < 0.1) { BLACK } else { WHITE });
    assert!(made("cutter", &[], &two).unwrap().notes.iter().any(|n| n.args == ["2"]));
}

#[test]
fn a_stamp_is_mirrored_and_stays_on_its_plate() {
    let l = picture(200, 200, |x, y| if x < 0.3 || y > 0.7 { BLACK } else { WHITE });
    for grip in ["piece", "knob", "none"] { for plate in ["block", "round", "around"] {
        let what = format!("{grip} {plate}");
        let m = made("stamp", &[("grip", grip), ("plate", plate), ("width", "50"), ("soft", "0")], &l).unwrap();
        assert_eq!(m.parts.len(), if grip == "knob" { 2 } else { 1 });
        for p in &m.parts { sound(&p.mesh, &what); near(p.mesh.bounds().unwrap().0[2], 0.0, 1e-6) }
        let s = &m.parts[0].mesh;
        let base = if grip == "piece" { 20.0 } else { 4.0 };
        near(size(s)[2], base + 2.0, 1e-4);
        let (whole, face) = (s.bounds().unwrap(), s.pos.iter().filter(|p| p[2] > base as f32 + 1.0).copied().collect::<Vec<_>>());
        assert!(face.iter().all(|p| f64::from(p[0]) > whole.0[0] + 0.3 && f64::from(p[0]) < whole.1[0] - 0.3 && f64::from(p[1]) > whole.0[1] + 0.3));
        // the bar on the left of the picture is on the right
        let high: Vec<f32> = face.iter().filter(|p| p[1] > 5.0).map(|p| p[0]).collect();
        assert!(!high.is_empty() && high.iter().all(|x| *x > 5.0), "{what}");
        if plate == "block" { near(size(s)[0], 54.0, 0.1); near(size(s)[1], 54.0, 0.1) }
        // the peg fits into its hole: 7.75 in 8 mm, and a little shorter
        if grip == "knob" {
            let k = &m.parts[1].mesh;
            let peg: Vec<_> = k.pos.iter().filter(|p| p[2] > 28.5).collect();
            let wide = peg.iter().map(|p| p[0]).fold(f32::MIN, f32::max) - peg.iter().map(|p| p[0]).fold(f32::MAX, f32::min);
            near(f64::from(wide), 7.75, 1e-3);
            near(size(k)[2], 28.0 + base - 1.0 - 0.3, 1e-3);
            assert!(k.bounds().unwrap().0[0] > whole.1[0] + 3.0);
        }
    } }
    let bar = picture(100, 300, |x, _| if (x - 0.5).abs() < 0.05 { BLACK } else { WHITE });
    assert!(made("stamp", &[("grip", "knob"), ("width", "8"), ("plate", "around"), ("edge", "0.5")], &bar).unwrap_err().msg.contains("knob"));
}

/// A mark in some colors as a file would have it: mixed points at the edges, and noise as JPG makes it.
fn mark(noise: usize) -> Picture {
    let mut r = Rng::new(5);
    let clean = |x: f64, y: f64| -> [f64; 3] {
        let d = (x - 0.5).hypot(y - 0.5);
        if d > 0.42 { [255.0; 3] } else if d > 0.3 { [10.0, 10.0, 12.0] } else if x < 0.5 { [220.0, 30.0, 40.0] } else { [30.0, 90.0, 220.0] }
    };
    let mut p = picture(320, 320, |x, y| {
        let mut s = [0.0; 3];
        for (a, b) in [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (-1.0, 0.0), (0.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (0.0, 1.0), (1.0, 1.0)] { let c = clean(x + a * 0.6 / 320.0, y + b * 0.6 / 320.0); for i in 0..3 { s[i] += c[i] / 9.0 } }
        [s[0] as u8, s[1] as u8, s[2] as u8, 255]
    });
    if noise > 0 { for c in p.rgba.as_chunks_mut::<4>().0 { for v in &mut c[..3] { *v = (i32::from(*v) + r.below(2 * noise as u32 + 1) as i32 - noise as i32).clamp(0, 255) as u8 } } }
    p
}

#[test]
fn the_colors_of_a_mark_are_found_and_none_between_them() {
    for noise in [0, 8] {
        let p = mark(noise);
        for most in [3, 6] {
            let c = palette(&p, ALL, most);
            assert!(c.back);
            assert_eq!(c.colors.len(), 4, "{:?} with noise {noise}", c.colors);
            for want in [[255u8; 3], [10, 10, 12], [220, 30, 40], [30, 90, 220]] { assert!(c.colors.iter().any(|c| (0..3).all(|i| c[i].abs_diff(want[i]) < 14)), "{want:?} in {:?}", c.colors) }
        }
        assert_eq!(palette(&p, ALL, 1).colors.len(), 2);
    }
    // seen through at the back; a photo has no background
    let c = palette(&picture(60, 60, |x, y| if (x - 0.5).hypot(y - 0.5) > 0.4 { [0; 4] } else { [255; 4] }), ALL, 4);
    assert!(c.back && c.colors.len() == 2 && c.of[0] == 0);
    assert!(!palette(&sample::landscape(), ALL, 4).back);
}

#[test]
fn colors_lie_side_by_side_or_on_each_other() {
    let p = mark(8);
    let area = |m: &Made, name: &str, high: f64| m.parts.iter().find(|p| p.name == name).unwrap().mesh.volume() / high;
    // 60 wide are 0.84 of the picture
    let k = 60.0 / 0.84;
    let (all, inner) = (PI * (0.42f64 * k).powi(2), PI * (0.3f64 * k).powi(2));
    let v = [("width", "60"), ("form", "sign"), ("edge", "2"), ("base", "3"), ("up", "0.8")];
    let side = made("logo", &[&v[..], &[("colors", "parts")]].concat(), &p).unwrap();
    assert_eq!(side.parts.len(), 4);
    assert!(side.changes.is_empty());
    for x in &side.parts { sound(&x.mesh, &x.name) }
    near(area(&side, "Color 1", 0.8), all - inner, 12.0);
    near(area(&side, "Color 2", 0.8), inner / 2.0, 12.0);
    near(area(&side, "Color 3", 0.8), inner / 2.0, 12.0);
    near(size(&side.parts[0].mesh)[0], 64.0, 0.4);
    // level with the plate: all together are the plate
    let level = made("logo", &[&v[..], &[("colors", "parts"), ("look", "level")]].concat(), &p).unwrap();
    for x in &level.parts { sound(&x.mesh, &x.name); assert!(x.mesh.bounds().unwrap().1[2] < 3.0001) }
    near(level.parts.iter().map(|p| p.mesh.volume()).sum::<f64>(), side.parts[0].mesh.volume(), 4.0);
    // on each other: every one has the next below it, and the colors change where they begin
    let up = made("logo", &[&v[..], &[("colors", "change")]].concat(), &p).unwrap();
    assert_eq!(up.changes.iter().map(|c| (c.0 * 100.0).round() / 100.0).collect::<Vec<_>>(), [3.0, 3.8, 4.6]);
    for (i, x) in up.parts.iter().enumerate() { sound(&x.mesh, &x.name); if i > 0 { assert_eq!(x.color, Some(up.changes[i - 1].1)); near(x.mesh.bounds().unwrap().0[2], up.changes[i - 1].0, 1e-4) } }
    near(area(&up, "Color 1", 0.8), all, 12.0);
    near(area(&up, "Color 2", 0.8), inner, 12.0);
    near(area(&up, "Color 3", 0.8), inner / 2.0, 12.0);
    // the ring for the keys: 5 mm wide, and closed around
    let key = made("logo", &[("width", "40"), ("ring", "5"), ("plate", "around"), ("back", "gone")], &p).unwrap();
    sound(&key.parts[0].mesh, "key");
    assert_eq!(key.parts[0].color, Some([255; 3]));
    let hang = made("logo", &[("width", "40"), ("form", "hang")], &p).unwrap();
    near(key.parts[0].mesh.volume(), (PI * 22.0f64.powi(2) + PI * (5.1f64.powi(2) - 2.5f64.powi(2)) * 0.75) * 2.0, 60.0);
    sound(&hang.parts[0].mesh, "hang");
}

/// Blots and lines of every kind, in some colors.
fn scribble(seed: u64) -> Picture {
    let mut r = Rng::new(seed);
    let (w, h) = (40 + r.below(200) as usize, 40 + r.below(200) as usize);
    let mut p = picture(w, h, |_, _| WHITE);
    for _ in 0..1 + r.below(14) {
        let c = [[0, 0, 0, 255], [200, 30, 30, 255], [40, 60, 200, 255], [250, 200, 40, 255], [255; 4], [90, 90, 90, 255], [0; 4]][r.below(7) as usize];
        let (x, y, a, b, box_) = (r.below(w as u32) as f64, r.below(h as u32) as f64, 1.0 + r.below(w as u32 / 2) as f64, 1.0 + r.below(h as u32 / 2) as f64, r.below(2) == 0);
        for j in 0..h { for i in 0..w { let (u, v) = ((i as f64 - x) / a, (j as f64 - y) / b); if if box_ { u.abs() < 0.5 && v.abs() < 0.5 } else { u.hypot(v) < 0.6 } { p.rgba[(j * w + i) * 4..][..4].copy_from_slice(&c) } } }
    }
    if r.below(3) == 0 { for c in p.rgba.as_chunks_mut::<4>().0 { if r.below(40) == 0 { *c = [r.below(256) as u8, r.below(256) as u8, r.below(256) as u8, 255] } } }
    p
}

#[test]
fn every_picture_and_choice_makes_something_closed_or_a_sentence() {
    let (mut good, mut said) = (0, std::collections::BTreeMap::<&str, usize>::new());
    for n in 0..360u64 {
        let id = ["stamp", "cutter", "logo"][n as usize % 3];
        let (p, mut r) = (scribble(n + 100), Rng::new(n));
        let mut v = Values::new(maker(id).unwrap().fields);
        for f in v.fields() {
            if r.below(2) == 0 { continue }
            let t = match f.kind {
                Kind::Size(a, b) => format!("{}", a + (b - a) * (r.below(1001) as f64 / 1000.0).powi(2)),
                Kind::Slider(a, b, _) => format!("{}", a + (b - a) * r.below(101) as f64 / 100.0),
                Kind::Count(a, b) => format!("{}", a + r.below(b - a + 1)),
                Kind::Choice(l) => l[r.below(l.len() as u32) as usize].0.to_string(),
                Kind::Switch => ["on", "off"][r.below(2) as usize].into(),
                Kind::Color => "#336699".into(),
                _ => continue,
            };
            v.set(f.key, &t).unwrap();
        }
        let m = (maker(id).unwrap().make)(&Ask { values: &v, picture: Some(&p), crop: ALL, letters: None, printer: Printer { nozzle: [0.2, 0.4, 0.8][r.below(3) as usize] }, job: &Job::new() });
        match m {
            Ok(m) => {
                good += 1;
                assert!(!m.parts.is_empty());
                let mut triangles = 0;
                for x in &m.parts { sound(&x.mesh, &format!("{id} {n} {}", x.name)); triangles += x.mesh.tri.len(); assert!(x.mesh.bounds().unwrap().0[2] >= -1e-6) }
                assert!(triangles < 400_000, "{id} {n}: {triangles}");
            }
            Err(e) => *said.entry(e.msg).or_default() += 1,
        }
    }
    println!("{good} good, {said:?}");
    assert!(good > 270, "{good} good, {said:?}");
    // (this one would mean that outlines got in each other's way)
    assert!(said.get("This can't be made with these sizes.").copied().unwrap_or(0) <= 12, "{said:?}");
}

#[test]
fn nothing_is_made_from_an_empty_picture() {
    for id in ["stamp", "cutter", "logo"] {
        assert!(made(id, &[], &picture(50, 50, |_, _| WHITE)).is_err(), "{id}");
        assert!((maker(id).unwrap().make)(&Ask { values: &chosen(id, &[]), picture: None, crop: ALL, letters: None, printer: Printer::default(), job: &Job::new() }).is_err());
        let job = Job::new();
        job.cancel();
        assert_eq!((maker(id).unwrap().make)(&Ask { values: &chosen(id, &[]), picture: Some(&sample::cat()), crop: ALL, letters: None, printer: Printer::default(), job: &job }).unwrap_err().msg, makers::CANCELED);
    }
    let _ = field::Rings::new();
}
