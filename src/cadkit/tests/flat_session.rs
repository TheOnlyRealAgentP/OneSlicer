//! Files with drawings in the design tool: opened, pulled up, given out, and large ones.

use cadkit::prims::{Affine, Prims};
use cadkit::session::{Session, Shown, Ticket, Touch};
use cadkit::sheet::Paper;
use solidkit::vec2;
use std::time::{Duration, Instant};

const PLATE: &str = r#"<svg width="80mm" height="60mm" viewBox="0 0 80 60"><rect x="10" y="10" width="60" height="40"/><circle cx="25" cy="30" r="5"/></svg>"#;

fn done(s: &Session) -> Shown {
    assert!(s.settle(Duration::from_secs(60)));
    s.shown()
}

#[test]
fn a_file_becomes_a_part() {
    let s = Session::new(|| {});
    assert!(s.open_drawing(Ticket::default(), "Plate.svg", PLATE.as_bytes()).unwrap());
    let v = done(&s);
    let pen = v.pen.expect("the drawing is open");
    assert_eq!((pen.curves.len(), pen.areas.len()), (5, 2));
    assert_eq!(v.title, "Plate");
    assert!(v.offer.is_none() && v.message.is_none());
    s.act("raise");
    let v = done(&s);
    assert!((v.volume - (2400.0 - std::f64::consts::PI * 25.0) * v.size.unwrap()[2]).abs() < 5.0, "{}", v.volume);
    // back to before it was pulled up, and to before the file
    s.undo();
    s.undo();
    assert!(done(&s).empty);
}

#[test]
fn out_and_in_again() {
    let s = Session::new(|| {});
    assert!(s.drawing_file("dxf", Paper::A4).is_err());
    s.open_drawing(Ticket::default(), "Plate.svg", PLATE.as_bytes()).unwrap();
    done(&s);
    let areas = |s: &Session| { let mut a: Vec<i64> = cadkit::area::areas(&s.state().drawings.values().next().unwrap().sketch).iter().map(|a| (a.size * 1e4).round() as i64).collect(); a.sort_unstable(); a };
    let before = areas(&s);
    for kind in ["dxf", "svg"] {
        let (data, said) = s.drawing_file(kind, Paper::A4).unwrap();
        assert!(said.is_none());
        let t = Session::new(|| {});
        assert!(t.open_drawing(Ticket::default(), &format!("Plate.{kind}"), &data).unwrap());
        assert!(done(&t).offer.is_none());
        assert_eq!(areas(&t), before, "{kind}");
    }
    let (pdf, _) = s.drawing_file("pdf", Paper::A4).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4") && pdf.ends_with(b"%%EOF\n"));
    // the drawing of a part that was made from it is still at hand
    s.act("raise");
    done(&s);
    assert!(s.drawing_file("dxf", Paper::A4).is_ok());
}

/// A drawing without a part: closed, it can still be seen, measured by "show all", touched and given out.
#[test]
fn a_drawing_alone() {
    let s = Session::new(|| {});
    s.open_drawing(Ticket::default(), "Plate.svg", PLATE.as_bytes()).unwrap();
    let v = done(&s);
    assert_eq!((v.low, v.high), ([-30.0, -20.0, 0.0], [30.0, 20.0, 0.0]));
    assert!(v.loose.is_empty() && v.drawing);
    s.act("done");
    let v = done(&s);
    assert!(v.pen.is_none() && !v.empty && v.drawing);
    assert_eq!((v.loose.len(), v.parts), (5, 0));
    assert_eq!((v.low, v.high), ([-30.0, -20.0, 0.0], [30.0, 20.0, 0.0]));
    assert!(v.hint.unwrap().to_string().contains("Touch the drawing"));
    assert!(s.drawing_file("pdf", Paper::Letter).unwrap().1.is_none());
    let touch = |x: f64, y: f64| Touch { from: solidkit::vec3(x, y, 100.0), dir: solidkit::vec3(0.0, 0.0, -1.0), mm: 0.1, far: 100.0 };
    // beside it nothing happens, inside of it the drawing opens again
    s.tap(touch(50.0, 0.0));
    assert!(done(&s).pen.is_none());
    s.tap(touch(20.0, 5.0));
    assert!(done(&s).pen.is_some());
    // once a part is made of it, the drawing is no longer in the way
    s.act("raise");
    let v = done(&s);
    assert!(v.loose.is_empty() && v.drawing);
    s.tap(touch(20.0, 5.0));
    let v = done(&s);
    assert!(v.pen.is_none() && v.selected != "none", "{}", v.selected);
}

#[test]
fn units_and_refusals() {
    let s = Session::new(|| {});
    let dxf = "0\nSECTION\n2\nENTITIES\n0\nCIRCLE\n10\n0\n20\n0\n40\n1\n0\nTEXT\n10\n0\n20\n0\n40\n1\n1\nHi\n0\nENDSEC\n0\nEOF\n";
    s.open_drawing(Ticket::default(), "a.dxf", dxf.as_bytes()).unwrap();
    let v = done(&s);
    assert!(v.message.unwrap().to_string().contains("does not say its unit"));
    assert_eq!(v.offer.unwrap().act, "inches");
    s.act("inches");
    let v = done(&s);
    assert!(v.offer.is_none());
    s.act("inches");
    done(&s);
    assert!((s.state().drawings.values().next().unwrap().areas[0].size - std::f64::consts::PI * 25.4 * 25.4).abs() < 1e-6);
    for (data, word) in [(&b"solid x\nfacet normal"[..], "not a file with a drawing"), (b"", "not a file with a drawing"), (b"AC1032....", "DWG"), (b"AutoCAD Binary DXF\r\n\x1a\0", "binary"), (b"\x1f\x8b\x08", "compressed"), (b"<svg><text>x</text></svg>", "only things like texts"), (b"<svg></svg>", "no lines"), (b"<svg", "not a file")] {
        let e = s.open_drawing(Ticket::default(), "x", data).unwrap_err().to_string();
        assert!(e.contains(word), "{e}");
    }
    // the user has gone on: not opened, and nothing changes
    s.new_sheet(5, false);
    assert!(!s.open_drawing(Ticket { sheet: 4, stage: 0 }, "Plate.svg", PLATE.as_bytes()).unwrap());
    assert!(done(&s).empty);
    // the file was faster than "New part"
    assert!(s.open_drawing(Ticket { sheet: 6, stage: 0 }, "Plate.svg", PLATE.as_bytes()).unwrap());
    s.new_sheet(6, false);
    assert!(!done(&s).empty);
}

/// How long the page has to wait with a large file: opened, a line moved, pulled up.
#[test]
fn large_files() {
    for (n, m) in [(10, 10), (20, 20), (31, 32)] {
        let mut p = Prims::default();
        for i in 0..n { for j in 0..m {
            let (x, y) = (f64::from(i) * 12.0, f64::from(j) * 12.0);
            for (a, b) in [((0., 0.), (10., 0.)), ((10., 0.), (10., 10.)), ((10., 10.), (0., 10.)), ((0., 10.), (0., 0.))] { p.line(&Affine::moved(x, y), vec2(a.0, a.1), vec2(b.0, b.1)) }
            p.ellipse(&Affine::moved(x, y), vec2(5.0, 5.0), vec2(3.0, 0.0), vec2(0.0, 3.0), 0.0, std::f64::consts::TAU);
        } }
        let sketch = p.into_sketch(vec2(0.0, 0.0));
        let file = cadkit::sheet::Sheet::of(&sketch, "x").dxf();
        let s = Session::new(|| {});
        let t = Instant::now();
        s.open_drawing(Ticket::default(), "x.dxf", file.as_bytes()).unwrap();
        let read = t.elapsed();
        let v = done(&s);
        let open = t.elapsed();
        let t = Instant::now();
        let json = s.seen().to_string().len();
        let shown = t.elapsed();
        let t = Instant::now();
        s.act("raise");
        let w = done(&s);
        println!("{} curves: read {read:?}, open {open:?}, page {shown:?} with {} kB, pulled up {:?} {:.0} mm3 {:?}", v.pen.unwrap().curves.len(), json / 1000, t.elapsed(), w.volume, w.message.map(|m| m.to_string()));
    }
}

/// Any drawing as DXF and as SVG, and back: it encloses the same.
#[test]
fn random_drawings_come_back() {
    let mut n = 0;
    for seed in 1..=2000u64 {
        let mut r = solidkit::rng::Rng::new(seed);
        let mut s = cadkit::sketch::Sketch::default();
        for _ in 0..1 + r.below(4) { let (x, y, k) = (r.range(-60.0, 60.0), r.range(-60.0, 60.0), r.range(2.0, 40.0)); let c = s.point(x, y); let c = s.circle(c, k); if r.below(5) == 0 { s.curves.iter_mut().find(|x| x.id == c).unwrap().help = true } }
        for _ in 0..r.below(4) { let (x, y, w, h) = (r.range(-80.0, 40.0), r.range(-80.0, 40.0), r.range(5.0, 40.0), r.range(5.0, 40.0)); s.rectangle((x, y), (x + w, y + h)); }
        for _ in 0..r.below(5) { let (x, y, k, a, b) = (r.range(-60.0, 60.0), r.range(-60.0, 60.0), r.range(3.0, 40.0), r.range(0.0, 6.2), r.range(0.1, 6.1)); let c = s.point(x, y); let p = s.point(x + k * a.cos(), y + k * a.sin()); let q = s.point(x + k * (a + b).cos(), y + k * (a + b).sin()); s.curve(cadkit::sketch::Shape::Arc { center: c, from: p, to: q }); s.line(p, q); }
        let all = |s: &cadkit::sketch::Sketch| { let a = cadkit::area::areas(s); (a.iter().map(|a| a.size).sum::<f64>(), s.curves.iter().filter(|c| c.help).count(), a.len()) };
        let (size, help, count) = all(&s);
        let sheet = cadkit::sheet::Sheet::of(&s, "x");
        for (kind, back) in [("dxf", cadkit::dxf::read(&sheet.dxf()).unwrap().prims), ("svg", cadkit::svg::read(&sheet.svg()).unwrap().prims)] {
            let b = all(&back.into_sketch(vec2(0.0, 0.0)));
            assert!((b.0 - size).abs() < 0.02 + 1e-5 * size && b.1 == help, "seed {seed}, {kind}: {b:?} instead of {:?}", (size, help, count));
        }
        n += count;
    }
    println!("{n} areas came back");
}
