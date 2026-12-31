//! Bins and plates: the published measures at every height, closed, and one fits into the other.
use makers::{Ask, Made, Printer, form::{Kind, Values}, maker, mesh::Mesh};
use solidkit::{Job, rng::Rng};

fn made(l: &[(&str, &str)]) -> makers::Result<Made> {
    let m = maker("gridfinity").unwrap();
    let mut v = Values::new(m.fields);
    for (k, t) in l { v.set(k, t).unwrap() }
    (m.make)(&Ask { values: &v, picture: None, crop: [0.0, 0.0, 1.0, 1.0], letters: None, printer: Printer::default(), job: &Job::new() })
}
fn mesh(l: &[(&str, &str)]) -> Mesh {
    let m = made(l).unwrap_or_else(|e| panic!("{l:?}: {e:?}")).parts.remove(0).mesh;
    assert!(m.is_closed(), "{l:?}");
    m
}
fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not {b}");
}
/// Where a horizontal cut at this height begins and ends along a line from left to right at `y`: in and out of the material, in turns.
fn cut(m: &Mesh, y: f64, z: f64) -> Vec<f64> {
    let mut out: Vec<f64> = m.tri.iter().filter_map(|t| {
        // seen along x: is (y, z) in this triangle?
        let p = t.map(|c| m.pos[c as usize].map(f64::from));
        let side = |a: [f64; 3], b: [f64; 3]| (b[1] - a[1]) * (z - a[2]) - (b[2] - a[2]) * (y - a[1]);
        let (u, v, w) = (side(p[1], p[2]), side(p[2], p[0]), side(p[0], p[1]));
        let all = u + v + w;
        ((u > 0.0) == (v > 0.0) && (v > 0.0) == (w > 0.0) && all.abs() > 1e-12).then(|| (u * p[0][0] + v * p[1][0] + w * p[2][0]) / all)
    }).collect();
    out.sort_by(f64::total_cmp);
    assert_eq!(out.len() % 2, 0);
    out
}
const Y: f64 = 1.2345;

#[test]
fn a_bin_has_the_published_measures() {
    let m = mesh(&[("x", "1"), ("y", "1"), ("z", "3")]);
    let (l, h) = m.bounds().unwrap();
    for i in 0..2 { near(h[i] - l[i], 41.5, 1e-4) }
    // three units and the edge, whose sharp point is cut off where it is 0.2 mm wide
    near(h[2] - l[2], 21.0 + 4.2, 1e-4);
    // the foot from below: 35.6 mm, 37.2 mm, 41.5 mm
    for (z, wide) in [(0.01, 35.62), (0.4, 36.4), (0.8, 37.2), (1.7, 37.2), (2.6, 37.2), (3.6, 39.2), (4.7, 41.4), (6.0, 41.5)] { let c = cut(&m, Y, z); assert_eq!(c.len(), 2, "{z}: {c:?}"); near(c[1] - c[0], wide, 0.03) }
    // walls of 1.2 mm, and the edge on top from inside: 36.3 mm, 37.7 mm, 41.5 mm
    let inside = |z: f64| { let c = cut(&m, Y, z); assert_eq!(c.len(), 4, "{z}"); c[2] - c[1] };
    near(inside(14.0), 41.5 - 2.4, 1e-3);
    for (z, wide) in [(21.05, 36.42), (21.7, 37.7), (22.6, 37.7), (23.4, 37.7), (24.5, 39.7), (25.19, 41.08)] { near(inside(z), wide, 0.05) }
    // without the edge it ends at its height, open from the floor up
    let m = mesh(&[("x", "1"), ("y", "1"), ("z", "3"), ("lip", "off"), ("soft", "off")]);
    near(m.bounds().unwrap().1[2], 21.0, 1e-5);
    // the volume by hand: round corners take off (4 - n/2 sin(2 pi/n)) r², n = 24
    let area = |s: f64, r: f64| s * s - (4.0 - 12.0 * (std::f64::consts::TAU / 24.0).sin()) * r * r;
    let slope = |a: (f64, f64), b: (f64, f64), h: f64| h / 6.0 * (area(a.0, a.1) + 4.0 * area((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0) + area(b.0, b.1));
    let foot = slope((35.6, 0.8), (37.2, 1.6), 0.8) + area(37.2, 1.6) * 1.8 + slope((37.2, 1.6), (41.48, 3.74), 2.15);
    near(m.volume(), foot + area(41.5, 3.75) * (21.0 - 4.75) - area(39.1, 2.55) * 14.0, 1.0);
}

#[test]
fn a_bin_goes_into_a_plate_and_onto_another_bin() {
    let bin = mesh(&[("x", "1"), ("y", "1"), ("z", "2")]);
    let plate = mesh(&[("what", "plate"), ("columns", "2"), ("rows", "3")]);
    let (l, h) = plate.bounds().unwrap();
    near(h[0] - l[0], 84.0, 1e-4);
    near(h[1] - l[1], 126.0, 1e-4);
    near(h[2], 4.45, 1e-4);
    for i in 0..44 {
        let z = 0.03 + i as f64 * 0.1;
        let (b, p) = (cut(&bin, Y, z), cut(&plate, Y, z));
        assert_eq!(p.len(), 6, "a bar on each side and one between");
        // in the plate and on the edge there is a gap on both sides, and it is never more than half a millimeter
        let gap = ((p[2] - p[1]) - (b[1] - b[0])) / 2.0;
        assert!((0.2..0.4).contains(&gap), "{gap} at {z} in the plate");
        if z < 4.1 { let e = cut(&bin, Y, 14.0 + z); let gap = ((e[2] - e[1]) - (b[1] - b[0])) / 2.0; assert!((0.2..0.4).contains(&gap), "{gap} at {z} on the bin") }
    }
    // for a drawer: as many as fit, the rest around them
    let m = made(&[("what", "plate"), ("by", "drawer"), ("wide", "200"), ("deep", "130")]).unwrap();
    assert_eq!(m.notes[0].args, ["4", "3"]);
    let (l, h) = m.parts[0].mesh.bounds().unwrap();
    near(h[0] - l[0], 199.5, 1e-3);
    near(h[1] - l[1], 129.5, 1e-3);
    // one place fits exactly
    assert_eq!(made(&[("what", "plate"), ("by", "drawer"), ("wide", "42"), ("deep", "84.4")]).unwrap().notes[0].args, ["1", "2"]);
}

#[test]
fn rooms_labels_and_magnets() {
    let m = mesh(&[("x", "3"), ("y", "2"), ("z", "6"), ("across", "4"), ("back", "3"), ("label", "on")]);
    // five walls across, and the rooms are of one size
    let c = cut(&m, 5.0, 25.0);
    assert_eq!(c.len(), 10, "{c:?}");
    let rooms: Vec<f64> = c[1..9].chunks(2).map(|r| r[1] - r[0]).collect();
    for r in &rooms { near(*r, rooms[0], 1e-3) }
    near(c[2] - c[1] + (c[3] - c[2]), rooms[0] + 1.2, 1e-3);
    // six feet, each with holes for four magnets: 6.5 mm wide, 13 mm from the middle of its place
    let m = mesh(&[("x", "2"), ("y", "1"), ("z", "3"), ("magnets", "on")]);
    let c = cut(&m, 13.3, 1.0);
    assert_eq!(c.len(), 12, "{c:?}");
    for (i, x) in [-34.0, -8.0, 8.0, 34.0].into_iter().enumerate() { let k = [1, 3, 7, 9][i]; near((c[k] + c[k + 1]) / 2.0, x, 1e-3); near(c[k + 1] - c[k], 6.5, 0.05) }
    assert_eq!(cut(&m, 13.3, 3.0).len(), 4, "2.4 mm deep");
    let m = mesh(&[("x", "1"), ("y", "1"), ("z", "3"), ("magnets", "on"), ("screws", "on")]);
    assert_eq!((cut(&m, 13.3, 1.0).len(), cut(&m, 13.3, 4.0).len(), cut(&m, 13.3, 6.5).len()), (6, 6, 2));
    let p = mesh(&[("what", "plate"), ("columns", "1"), ("rows", "1"), ("magnets", "on"), ("screws", "on")]);
    near(p.bounds().unwrap().1[2], 3.4 + 4.45, 1e-4);
    assert_eq!((cut(&p, 13.3, 0.5).len(), cut(&p, 13.3, 2.0).len(), cut(&p, Y, 2.0).len(), cut(&p, Y, 5.0).len()), (6, 6, 2, 4));
    // what can't be is said
    for (l, word) in [(&[("x", "1"), ("across", "12")][..], "compartments"), (&[("y", "1"), ("back", "4"), ("label", "on")][..], "label"), (&[("z", "2"), ("label", "on")][..], "label")] { assert!(made(l).unwrap_err().msg.contains(word), "{l:?}") }
}

#[test]
fn every_choice_is_closed_or_said() {
    let m = maker("gridfinity").unwrap();
    let mut good = 0;
    for n in 0..260 {
        let mut r = Rng::new(n);
        let mut l: Vec<(&str, String)> = Vec::new();
        for f in m.fields {
            let t = match f.kind {
                Kind::Count(a, b) => (a + r.below(b.min(if f.key == "z" { 12 } else { 6 }) - a + 1)).to_string(),
                Kind::Size(a, b) => (a + (b - a) * f64::from(r.below(1001)) / 1000.0).to_string(),
                Kind::Choice(c) => c[r.below(c.len() as u32) as usize].0.into(),
                _ => ["on", "off"][r.below(2) as usize].into(),
            };
            l.push((f.key, t));
        }
        let l: Vec<(&str, &str)> = l.iter().map(|(k, t)| (*k, t.as_str())).collect();
        match made(&l) {
            Ok(m) => { good += 1; let m = &m.parts[0].mesh; assert!(m.is_closed() && m.volume() > 0.0, "{l:?}"); near(m.bounds().unwrap().0[2], 0.0, 1e-9); assert!(m.tri.len() < 150_000) }
            Err(e) => assert!(e.msg.contains("compartments") || e.msg.contains("label"), "{l:?}: {e:?}"),
        }
    }
    assert!(good > 170, "{good}");
}

#[test]
fn a_bin_and_a_plate_ask_for_their_places() {
    let seen = |l: &[(&str, &str)]| { let m = maker("gridfinity").unwrap(); let mut v = Values::new(m.fields); for (k, t) in l { v.set(k, t).unwrap() } m.fields.iter().filter(|f| v.shows(f)).map(|f| f.key).collect::<Vec<_>>() };
    let bin = seen(&[]);
    assert!(["x", "y", "z", "across", "back"].iter().all(|k| bin.contains(k)) && !bin.contains(&"columns") && !bin.contains(&"by"), "{bin:?}");
    let plate = seen(&[("what", "plate")]);
    assert!(["by", "columns", "rows", "magnets"].iter().all(|k| plate.contains(k)) && !plate.contains(&"x") && !plate.contains(&"wide"), "{plate:?}");
    assert!(seen(&[("what", "plate"), ("by", "drawer")]).contains(&"wide"));
}
