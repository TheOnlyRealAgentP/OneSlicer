//! Files with flat drawings: what is in them arrives in the right size, the right way up, and closed.

use cadkit::area::areas;
use cadkit::prims::{Affine, CLOSE, Prim, Prims};
use cadkit::sketch::*;
use cadkit::{dxf, svg};
use solidkit::rng::Rng;
use solidkit::{Vec2, vec2};
use std::f64::consts::{PI, TAU};

#[track_caller]
fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() < by, "{a} instead of {b}");
}
fn sizes(s: &Sketch) -> Vec<f64> {
    assert!(s.is_sound());
    areas(s).iter().map(|a| a.size).collect()
}
#[track_caller]
fn from_svg(body: &str) -> Sketch {
    svg::read(&format!("<?xml version=\"1.0\"?>\n<!-- a > b --><svg xmlns=\"http://www.w3.org/2000/svg\" width=\"200mm\" height=\"100mm\" viewBox=\"0 0 200 100\">{body}</svg>")).expect("an SVG file").prims.into_sketch(vec2(0.0, 0.0))
}
fn count(s: &Sketch) -> (usize, usize, usize) {
    let n = |f: fn(&Shape) -> bool| s.curves.iter().filter(|c| f(&c.shape)).count();
    (n(|c| matches!(c, Shape::Line { .. })), n(|c| matches!(c, Shape::Arc { .. })), n(|c| matches!(c, Shape::Circle { .. })))
}

#[test]
fn svg_shapes() {
    let s = from_svg(r#"<rect x="10" y="20" width="30" height="10"/>"#);
    assert_eq!(count(&s), (4, 0, 0));
    near(sizes(&s)[0], 300.0, 1e-9);
    // up is up: the upper edge lies 20 below the top of the page
    near(s.points.iter().map(|p| p.at[1]).fold(f64::MIN, f64::max), -20.0, 1e-9);
    let s = from_svg(r#"<rect x="10" y="20" width="30" height="20" rx="4"/>"#);
    assert_eq!(count(&s), (4, 4, 0));
    near(sizes(&s)[0], 600.0 - (4.0 - PI) * 16.0, 1e-9);
    let s = from_svg(r#"<circle cx="50" cy="50" r="10"/><circle cx="50" cy="50" r="4"/>"#);
    assert_eq!(count(&s), (0, 0, 2));
    near(sizes(&s)[0], PI * 84.0, 1e-9);
    let s = from_svg(r#"<ellipse cx="50" cy="50" rx="20" ry="8"/>"#);
    assert_eq!(count(&s).2, 0);
    near(sizes(&s)[0], PI * 160.0, 0.3);
    let s = from_svg(r#"<polygon points="0,0 10,0 10,10"/><polyline points="20,0 30,0 30,10"/><line x1="40" y1="0" x2="50" y2="0"/>"#);
    assert_eq!(count(&s), (6, 0, 0));
    assert_eq!(sizes(&s).len(), 1);
}

#[test]
fn svg_paths() {
    // the same square in every way there is to write it
    for d in ["M10 10 H30 V30 H10 Z", "m10,10 20,0 0,20 -20,0z", "M10 10L30 10 30 30 10 30 10 10", "M10-10M10 10h20v20h-20v-20", "M1e1 10l20 0 0 20-20 0Z", "M 10 10 h 20 v 20 h -20 z m 100 0"] {
        let s = from_svg(&format!("<path d=\"{d}\"/>"));
        assert_eq!(count(&s), (4, 0, 0), "{d}");
        near(sizes(&s)[0], 400.0, 1e-9);
    }
    // half circles, the flags written without anything between them
    for d in ["M10 50A20 20 0 0 1 50 50Z", "M10 50a20 20 0 0140 0z", "M10 50a20,20,0,1,0,40,0Z", "M10 50 A 1 1 0 0 1 50 50 Z"] {
        let s = from_svg(&format!("<path d=\"{d}\"/>"));
        assert_eq!(count(&s), (1, 1, 0), "{d}");
        near(sizes(&s)[0], PI * 200.0, 1e-9);
    }
    // up or down: with sweep 1 the arc from left to right goes over the top of the page
    let s = from_svg(r#"<path d="M10 50A20 20 0 0 1 50 50Z"/>"#);
    near(cadkit::area::areas(&s)[0].inside().y, -40.0, 6.0);
    // a quarter as an S and a T
    let s = from_svg(r#"<path d="M0 0C0 10 10 20 20 20S40 10 40 0Z"/>"#);
    let t = from_svg(r#"<path d="M0 0C0 10 10 20 20 20C30 20 40 10 40 0Z"/>"#);
    near(sizes(&s)[0], sizes(&t)[0], 1e-9);
    let s = from_svg(r#"<path d="M0 0Q10 20 20 0T40 0"/>"#);
    let t = from_svg(r#"<path d="M0 0Q10 20 20 0Q30-20 40 0"/>"#);
    assert_eq!(s, t);
    // under a parabola: two thirds of the box
    near(sizes(&from_svg(r#"<path d="M0 0Q10 20 20 0Z"/>"#))[0], 20.0 * 10.0 * 2.0 / 3.0, 0.1);
    // a file that breaks off in the middle of a path keeps what came before
    assert_eq!(count(&from_svg(r#"<path d="M0 0L10 0L10 10L5"/>"#)), (2, 0, 0));
}

#[test]
fn svg_placement() {
    let r = r#"<rect width="10" height="10"/>"#;
    let at = |s: &Sketch| { let a = cadkit::area::areas(s); let n = s.points.len() as f64; (a[0].size, s.points.iter().fold(vec2(0.0, 0.0), |c, p| c + vec2(p.at[0], p.at[1]) * (1.0 / n))) };
    for (t, size, x, y) in [("translate(20,30)", 100.0, 25.0, -35.0), ("translate(20 30) scale(2)", 400.0, 30.0, -40.0), ("scale(2) translate(20 30)", 400.0, 50.0, -70.0), ("rotate(90)", 100.0, -5.0, -5.0),
        ("rotate(90 10 10)", 100.0, 15.0, -5.0), ("matrix(1 0 0 1 7 8)", 100.0, 12.0, -13.0), ("scale(-1,1)", 100.0, -5.0, -5.0), ("scale(3,1)", 300.0, 15.0, -5.0), ("skewX(45)", 100.0, 10.0, -5.0)] {
        let (s, p) = at(&from_svg(&format!("<g transform=\"{t}\"><g>{r}</g></g>")));
        near(s, size, 1e-9);
        assert!((p - vec2(x, y)).length() < 1e-9, "{t}: {p:?}");
    }
    // a circle that is pressed flat is one no more
    let s = from_svg(r#"<circle r="10" transform="scale(2,1)"/>"#);
    assert_eq!(count(&s).2, 0);
    near(sizes(&s)[0], PI * 200.0, 0.4);
    // what is only defined is not drawn, what is used is, as often as it is used
    let s = from_svg(r##"<defs><rect id="a" width="10" height="10"/></defs><use href="#a" x="20"/><use xlink:href="#a" transform="translate(50)"/>"##);
    assert_eq!(sizes(&s).len(), 2);
    let s = from_svg(r##"<symbol id="s"><rect width="10" height="10"/><circle cx="30" r="5"/></symbol><use href="#s"/>"##);
    assert_eq!(sizes(&s).len(), 2);
    // something that holds itself comes to an end
    from_svg(r##"<g id="g"><rect width="10" height="10"/><use href="#g" x="1"/><use href="#g" x="2"/></g>"##);
    // not to be seen
    for hidden in [r#"<g display="none"><rect width="10" height="10"/></g>"#, r#"<rect width="10" height="10" style="fill:red; display:none"/>"#, r#"<clipPath><rect width="10" height="10"/></clipPath>"#] { assert_eq!(count(&from_svg(hidden)), (0, 0, 0), "{hidden}") }
    // dashed lines are help lines
    let s = from_svg(r#"<rect width="10" height="10"/><g stroke-dasharray="2 1"><line x1="5" y1="-5" x2="5" y2="15"/></g><line x1="20" x2="30" stroke-dasharray="none"/>"#);
    assert_eq!(s.curves.iter().filter(|c| c.help).count(), 1);
    near(sizes(&s)[0], 100.0, 1e-9);
}

#[test]
fn svg_units() {
    let width = |head: &str| {
        let r = svg::read(&format!("<svg {head}><rect width=\"96\" height=\"10\"/></svg>")).unwrap();
        let b = r.prims.bounds().unwrap();
        b.1.x - b.0.x
    };
    near(width(""), 25.4, 1e-9);
    near(width(r#"width="192" height="96" viewBox="0 0 192 96""#), 25.4, 1e-9);
    near(width(r#"width="192mm" height="96mm" viewBox="0 0 192 96""#), 96.0, 1e-9);
    near(width(r#"width="2in" height="1in" viewBox="0 0 192 96""#), 25.4, 1e-9);
    near(width(r#"width="19.2cm" viewBox="0 0 192 96""#), 96.0, 1e-9);
    near(width(r#"height="72pt" viewBox="0 0 192 96""#), 25.4, 1e-9);
    near(width(r#"width="100%" height="100%" viewBox="0 0 192 96""#), 25.4, 1e-9);
    // other space around: one scale for both directions
    near(width(r#"width="400mm" height="96mm" viewBox="0 0 192 96""#), 96.0, 1e-9);
    near(svg::read(r#"<svg viewBox="0 0 96 96"><line x2="1in"/></svg>"#).unwrap().prims.bounds().unwrap().1.x, 25.4, 1e-9);
    let r = svg::read("<svg><text>Hello</text><image/><path d=''/></svg>").unwrap();
    assert_eq!((r.prims.all.len(), r.left_out), (0, 2));
}

fn from_dxf(head: &str, blocks: &str, entities: &str) -> dxf::Read {
    let all = format!("0\nSECTION\n2\nHEADER\n{head}0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n0\nLAYER\n2\nOff\n70\n0\n62\n-7\n0\nLAYER\n2\nAxis\n70\n0\n62\n1\n6\nCENTER\n0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n{blocks}0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n");
    dxf::read(&all).expect("a DXF file")
}
/// "LINE 8=Cut 10=1" as lines of the file
fn e(list: &[&str]) -> String {
    list.iter().map(|l| { let mut w = l.split(' '); format!("0\n{}\n{}", w.next().unwrap(), w.map(|p| { let (c, v) = p.split_once('=').unwrap(); format!("{c}\n{v}\n") }).collect::<String>()) }).collect()
}
const MM: &str = "9\n$INSUNITS\n70\n4\n";

#[test]
fn dxf_shapes() {
    let s = |list: &[&str]| from_dxf(MM, "", &e(list)).prims.into_sketch(vec2(0.0, 0.0));
    let q = s(&["LINE 10=0 20=0 11=10 21=0", "LINE 10=10 20=0 11=10 21=10", "LINE 10=10 20=10 11=0 21=0"]);
    near(sizes(&q)[0], 50.0, 1e-9);
    near(sizes(&s(&["CIRCLE 10=5 20=5 40=3"]))[0], 9.0 * PI, 1e-9);
    // half a circle from an arc and a line, over the zero and not
    near(sizes(&s(&["ARC 10=0 20=0 40=10 50=0 51=180", "LINE 10=-10 20=0 11=10 21=0"]))[0], 50.0 * PI, 1e-9);
    let q = s(&["ARC 10=0 20=0 40=10 50=270 51=90", "LINE 10=0 20=-10 11=0 21=10"]);
    near(sizes(&q)[0], 50.0 * PI, 1e-9);
    assert!(areas(&q)[0].inside().x > 1.0);
    // a slot: two straight sides and two bends of a half circle
    let slot = "LWPOLYLINE 90=4 70=1 10=0 20=0 10=20 20=0 42=1 10=20 20=10 10=0 20=10 42=1";
    let q = s(&[slot]);
    assert_eq!(count(&q), (2, 2, 0));
    near(sizes(&q)[0], 200.0 + 25.0 * PI, 1e-9);
    let old = s(&["POLYLINE 66=1 70=1", "VERTEX 10=0 20=0", "VERTEX 10=20 20=0 42=1", "VERTEX 10=20 20=10", "VERTEX 10=0 20=10 42=1", "SEQEND"]);
    assert_eq!(old, q);
    // bends to the right go in
    near(sizes(&s(&["LWPOLYLINE 90=4 70=1 10=0 20=0 10=20 20=0 42=-1 10=20 20=10 10=0 20=10"]))[0], 200.0 - 12.5 * PI, 1e-9);
    near(sizes(&s(&["ELLIPSE 10=0 20=0 11=20 21=0 40=0.4 41=0 42=6.283185307179586"]))[0], PI * 160.0, 0.3);
    // a quarter of an ellipse from the long to the short axis
    near(sizes(&s(&["ELLIPSE 10=0 20=0 11=20 21=0 40=0.5 41=0 42=1.5707963267948966", "LINE 10=0 20=0 11=20 21=0", "LINE 10=0 20=0 11=0 21=10"]))[0], PI * 50.0, 0.1);
    // seen from behind: left and right change places
    let q = s(&["ARC 10=10 20=0 40=10 50=0 51=90 230=-1", "LINE 10=-10 20=0 11=-20 21=0", "LINE 10=-10 20=0 11=-10 21=10"]);
    near(sizes(&q)[0], 25.0 * PI, 1e-9);
    // tilted things and texts are left out, and counted
    let r = from_dxf(MM, "", &e(&["CIRCLE 10=5 20=5 40=3 210=0.7 220=0 230=0.7", "TEXT 10=0 20=0 40=3 1=Hello", "LINE 10=0 20=0 11=10 21=0", "HATCH 10=0"]));
    assert_eq!((r.prims.all.len(), r.left_out), (1, 3));
}

#[test]
fn dxf_splines() {
    let s = |list: &[&str]| from_dxf(MM, "", &e(list)).prims.into_sketch(vec2(0.0, 0.0));
    // a parabola, degree 2: two thirds of its box
    near(sizes(&s(&["SPLINE 70=8 71=2 40=0 40=0 40=0 40=1 40=1 40=1 10=0 20=0 10=10 20=20 10=20 20=0", "LINE 10=0 20=0 11=20 21=0"]))[0], 20.0 * 10.0 * 2.0 / 3.0, 0.1);
    // a full circle as a spline with weights: exactly round
    let w = "0.7071067811865476";
    let c = s(&[&format!("SPLINE 70=12 71=2 40=0 40=0 40=0 40=1 40=1 40=2 40=2 40=3 40=3 40=4 40=4 40=4 41=1 41={w} 41=1 41={w} 41=1 41={w} 41=1 41={w} 41=1 10=10 20=0 10=10 20=10 10=0 20=10 10=-10 20=10 10=-10 20=0 10=-10 20=-10 10=0 20=-10 10=10 20=-10 10=10 20=0")]);
    near(sizes(&c)[0], 100.0 * PI, 0.05);
    assert!(c.curves.len() <= 16, "{} curves", c.curves.len());
    // only the places it goes through
    let c = s(&["SPLINE 70=8 71=3 74=4 11=0 21=0 11=10 21=5 11=20 21=0", "LINE 10=0 20=0 11=20 21=0"]);
    near(sizes(&c)[0], 66.0, 10.0);
}

#[test]
fn dxf_blocks_layers_units() {
    let tile = format!("{}{}{}", e(&["BLOCK 2=Tile 10=5 20=5"]), e(&["LINE 8=0 10=5 20=5 11=15 21=5", "LINE 8=0 10=15 20=5 11=15 21=15", "LINE 8=0 10=15 20=15 11=5 21=5"]), e(&["ENDBLK"]));
    let put = |i: &str| from_dxf(MM, &tile, &e(&[i])).prims.into_sketch(vec2(0.0, 0.0));
    let at = |s: &Sketch| { let b = s.points.iter().fold((f64::MAX, f64::MAX), |b, p| (b.0.min(p.at[0]), b.1.min(p.at[1]))); (sizes(s)[0], b.0, b.1) };
    let (a, x, y) = at(&put("INSERT 2=TILE 10=100 20=50"));
    near(a, 50.0, 1e-9); near(x, 100.0, 1e-9); near(y, 50.0, 1e-9);
    let (a, x, y) = at(&put("INSERT 2=Tile 10=100 20=50 41=2 42=2 50=90"));
    near(a, 200.0, 1e-9); near(x, 80.0, 1e-9); near(y, 50.0, 1e-9);
    assert_eq!(sizes(&put("INSERT 2=Tile 10=0 20=0 70=3 71=2 44=20 45=30")).len(), 6);
    // not to be seen: the block's lines belong to the layer the block is on
    assert_eq!(put("INSERT 8=Off 2=Tile 10=0 20=0").curves.len(), 0);
    let s = from_dxf(MM, "", &e(&["LINE 8=Off 10=0 20=0 11=5 21=0", "LINE 8=Axis 10=0 20=0 11=5 21=0", "LINE 8=0 6=HIDDEN2 10=0 20=3 11=5 21=3", "LINE 8=Axis 6=Continuous 10=0 20=5 11=5 21=5", "LINE 67=1 10=0 20=9 11=5 21=9"])).prims.into_sketch(vec2(0.0, 0.0));
    assert_eq!(s.curves.iter().map(|c| c.help).collect::<Vec<_>>(), [true, true, false]);
    // a block that holds itself
    let own = format!("{}{}{}", e(&["BLOCK 2=A 10=0 20=0"]), e(&["LINE 10=0 20=0 11=5 21=0", "INSERT 2=A 10=1 20=1"]), e(&["ENDBLK"]));
    assert_eq!(from_dxf(MM, &own, &e(&["INSERT 2=A 10=0 20=0"])).prims.all.len(), 1);
    // inches, and nothing said
    for (head, mm, known) in [("9\n$INSUNITS\n70\n1\n", 25.4, true), (MM, 1.0, true), ("9\n$INSUNITS\n70\n0\n", 1.0, false), ("", 1.0, false), ("9\n$INSUNITS\n70\n6\n", 1000.0, true)] {
        let r = from_dxf(head, "", &e(&["LINE 10=0 20=0 11=2 21=0"]));
        near(r.prims.bounds().unwrap().1.x, 2.0 * mm, 1e-9);
        assert_eq!(r.unit_known, known);
    }
    assert!(dxf::read("hello\nworld\n").is_none() && dxf::read("").is_none() && dxf::read("AutoCAD Binary DXF\r\n\u{1a}\0").is_none());
}

/// Where a curve of a file may be: arcs and lines against the curve itself, looked at in another way than the reader does.
fn away(all: &[Prim], p: Vec2) -> f64 {
    all.iter().map(|q| match *q {
        Prim::Line { a, b } => { let d = b - a; (a + d * ((p - a).dot(d) / d.dot(d)).clamp(0.0, 1.0) - p).length() }
        Prim::Circle { center, radius } => ((p - center).length() - radius).abs(),
        Prim::Arc { center, from, to } => {
            let turn = |v: Vec2| (v - center).y.atan2((v - center).x);
            if (turn(p) - turn(from)).rem_euclid(TAU) <= (turn(to) - turn(from)).rem_euclid(TAU) { ((p - center).length() - (from - center).length()).abs() } else { (p - from).length().min((p - to).length()) }
        }
    }).fold(f64::MAX, f64::min)
}

#[test]
fn curves_stay_within_a_hundredth() {
    let (mut worst, mut most, mut n) = (0.0f64, 0, 0);
    for seed in 1..=3000u64 {
        let mut r = Rng::new(seed);
        let k = [1.0, 10.0, 100.0, 400.0][r.below(4) as usize];
        let mut q = || vec2(r.range(-k, k), r.range(-k, k));
        let c = [q(), q(), q(), q()];
        let mut p = Prims::default();
        p.cubic(&Affine::ONE, c);
        most = most.max(p.all.len());
        n += p.all.len();
        for i in 0..=400 {
            let (s, t) = (f64::from(i) / 400.0, 1.0 - f64::from(i) / 400.0);
            let x = c[0] * (t * t * t) + c[1] * (3.0 * t * t * s) + c[2] * (3.0 * t * s * s) + c[3] * (s * s * s);
            worst = worst.max(away(&p.all, x));
        }
        // no gaps: every curve ends where the next one begins
        let ends = |p: &Prim| match *p { Prim::Line { a, b } => [a, b], Prim::Arc { from, to, .. } => [from, to], Prim::Circle { .. } => panic!() };
        for w in p.all.windows(2) { let (a, b) = (ends(&w[0]), ends(&w[1])); assert!(a.iter().any(|a| b.iter().any(|b| (*a - *b).length() < 0.002)), "seed {seed}: a gap") }
    }
    println!("{worst:.4} mm at most, {most} curves at most, {n} for 3000");
    assert!(worst < 1.5 * CLOSE);
}

/// Damaged files: said or read in part, but never a crash or an endless loop.
#[test]
fn damaged_files() {
    let svg_file = r##"<svg width="100mm" viewBox="0 0 100 100"><defs><g id="a"><path d="M10 10C20 20 30 0 40 10S60 60 10 10A5 6 30 1 0 3 4Z"/></g></defs><use href="#a" transform="rotate(30) scale(2,1)"/><rect x="5" y="5" width="10" height="10" rx="2"/></svg>"##;
    let dxf_file = format!("0\nSECTION\n2\nBLOCKS\n{}{}{}0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}0\nENDSEC\n0\nEOF\n", e(&["BLOCK 2=A 10=0 20=0"]), e(&["CIRCLE 10=0 20=0 40=5", "LWPOLYLINE 70=1 10=0 20=0 42=1 10=5 20=5 10=9 20=0"]), e(&["ENDBLK"]), e(&["INSERT 2=A 10=5 20=5 41=2 70=3 44=9", "SPLINE 71=2 40=0 40=0 40=0 40=1 40=1 40=1 10=0 20=0 10=10 20=20 10=20 20=0", "ELLIPSE 10=0 20=0 11=5 21=1 40=0.4 41=0 42=4"]));
    let mut r = Rng::new(7);
    let mut read = 0;
    for k in 0..6000 {
        let file = if k % 2 == 0 { svg_file } else { &dxf_file[..] };
        let mut b = file.as_bytes().to_vec();
        for _ in 0..1 + r.below(6) {
            if b.len() < 2 { break }
            let i = r.below(b.len() as u32) as usize;
            match r.below(5) {
                0 => b[i] = b"0123456789.-eE \"<>/\n"[r.below(20) as usize],
                1 => { b.remove(i); }
                2 => b.truncate(i.max(1)),
                3 => { let j = (i + r.below(40) as usize).min(b.len()); let piece = b[i..j].to_vec(); let at = r.below(b.len() as u32) as usize; b.splice(at..at, piece); }
                _ => for d in b"99999" { b.insert(i, *d) },
            }
        }
        let text = String::from_utf8_lossy(&b);
        let prims = if k % 2 == 0 { svg::read(&text).map(|r| r.prims) } else { dxf::read(&text).map(|r| r.prims) };
        let Some(prims) = prims else { continue };
        read += 1;
        let s = prims.into_sketch(vec2(1.0, 2.0));
        assert!(s.is_sound(), "file {k}: {s:?} {text}");
        if s.curves.len() < 400 { for a in areas(&s) { assert!(a.size > 0.0) } }
    }
    println!("{read} of 6000 could be read");
}

#[test]
fn circles_in_pieces_are_circles() {
    // two halves, four quarters in any order, and three quarters, which are none
    assert_eq!(count(&from_svg(r#"<path d="M9.5 12a2.5 2.5 0 1 1 5 0a2.5 2.5 0 1 1-5 0Z"/>"#)), (0, 0, 1));
    assert_eq!(count(&from_svg(r#"<path d="M20 10A10 10 0 0 1 10 20"/><path d="M10 0A10 10 0 0 1 20 10"/><path d="M0 10A10 10 0 0 1 10 0"/><path d="M10 20A10 10 0 0 1 0 10"/>"#)), (0, 0, 1));
    assert_eq!(count(&from_svg(r#"<path d="M20 10A10 10 0 0 1 10 20"/><path d="M10 0A10 10 0 0 1 20 10"/><path d="M0 10A10 10 0 0 1 10 0"/>"#)), (0, 3, 0));
    // a slot keeps its two ends
    assert_eq!(count(&from_svg(r#"<path d="M10 0H30A5 5 0 0 1 30 10H10A5 5 0 0 1 10 0Z"/>"#)), (2, 2, 0));
}
