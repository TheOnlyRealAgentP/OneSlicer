//! Pictures of every kind, sound, broken and huge.
use makers::{picture::Picture, tone::Tone};

/// a picture that is another one however it is turned: dark at the left, a red spot in the upper left corner
fn sample(w: usize, h: usize) -> Vec<u8> {
    (0..h).flat_map(|y| (0..w).flat_map(move |x| if x < w / 4 && y < h / 4 { [220, 20, 20] } else { [(x * 255 / w) as u8; 3] })).collect()
}
fn png(w: usize, h: usize, rgb: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, w as u32, h as u32);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(rgb).unwrap();
    out
}
fn at(p: &Picture, x: f64, y: f64) -> [u8; 4] {
    let i = ((y * (p.h - 1) as f64).round() as usize * p.w + (x * (p.w - 1) as f64).round() as usize) * 4;
    p.rgba[i..i + 4].try_into().unwrap()
}

#[test]
fn png_comes_as_it_is() {
    let p = Picture::open(&png(80, 60, &sample(80, 60))).unwrap();
    assert_eq!((p.w, p.h, p.came), (80, 60, (80, 60)));
    assert_eq!(at(&p, 0.0, 0.0), [220, 20, 20, 255]);
    let last = at(&p, 1.0, 1.0);
    assert!(last[0] > 248 && last[3] == 255);
}

#[test]
fn turning_is_exact() {
    let p = Picture::open(&png(80, 60, &sample(80, 60))).unwrap();
    for (q, corner) in [(0, (0.0, 0.0)), (1, (1.0, 0.0)), (2, (1.0, 1.0)), (3, (0.0, 1.0))] {
        let t = p.clone().turned(q, false);
        assert_eq!((t.w, t.h), if q % 2 == 0 { (80, 60) } else { (60, 80) });
        assert_eq!(at(&t, corner.0, corner.1), [220, 20, 20, 255], "{q}");
        assert_eq!(t.turned(4 - q, false), p);
    }
    let m = p.clone().turned(0, true);
    assert_eq!(at(&m, 1.0, 0.0), [220, 20, 20, 255]);
    assert_eq!(m.turned(0, true), p);
}

/// A huge picture is read in rows; it never lies in memory as a whole.
#[test]
fn a_huge_png_is_made_smaller() {
    let (w, h) = (15_000usize, 12_000usize);
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, w as u32, h as u32);
    e.set_color(png::ColorType::Grayscale);
    e.set_compression(png::Compression::Fast);
    let mut writer = e.write_header().unwrap();
    let mut s = writer.stream_writer().unwrap();
    let row: Vec<u8> = (0..w).map(|x| (x * 255 / w) as u8).collect();
    for _ in 0..h { std::io::Write::write_all(&mut s, &row).unwrap() }
    s.finish().unwrap();
    drop(writer);
    let p = Picture::open(&out).unwrap();
    assert_eq!((p.w, p.h, p.came), (2000, 1600, (15_000, 12_000)));
    for x in [0.1, 0.5, 0.9] { assert!((f64::from(at(&p, x, 0.5)[0]) - x * 255.0).abs() < 2.0) }
    // more points than anybody has: refused by what its head says, before anything is read
    let mut lie = png(8, 8, &sample(8, 8));
    lie[16..20].copy_from_slice(&60_000u32.to_be_bytes());
    lie[20..24].copy_from_slice(&60_000u32.to_be_bytes());
    assert!(Picture::open(&lie).is_err());
}

/// What is broken is said, and nothing falls over: files cut at every length, and with bytes changed at random.
#[test]
fn broken_files_are_refused_politely() {
    let mut good = vec![png(40, 30, &sample(40, 30))];
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pictures");
    for f in std::fs::read_dir(dir).unwrap() { good.push(std::fs::read(f.unwrap().path()).unwrap()) }
    assert!(good.len() > 8);
    let mut r = solidkit::rng::Rng::new(5);
    for g in &good {
        for k in 0..60 { let _ = Picture::open(&g[..g.len() * k / 60]); }
        for _ in 0..150 {
            let mut b = g.clone();
            for _ in 0..1 + r.next() as usize % 4 { let i = r.next() as usize % b.len(); b[i] = r.next() as u8 }
            if let Ok(p) = Picture::open(&b) { assert_eq!(p.rgba.len(), p.w * p.h * 4); assert!(p.w <= 2000 && p.h <= 2000) }
        }
    }
    for (b, says) in [(&b""[..], "empty"), (b"hello, this is a text", "no picture"), (b"GIF89a.............", "%1%"), (b"\0\0\0\x18ftypheic", "%1%"), (b"<?xml version='1.0'?><SVG width='1'/>", "design tool"), (&[0xff, 0xd8, 0xff, 0xe0][..], "damaged")] {
        let e = Picture::open(b).unwrap_err();
        assert!(e.msg.contains(says), "{e:?}");
    }
}

/// Files made by another program (`tests/pictures.py`): each shows the same picture upright, in every kind of file and way it can be written.
#[test]
fn every_kind_of_file() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pictures");
    let mut n = 0;
    for f in std::fs::read_dir(dir).unwrap() {
        let f = f.unwrap().path();
        let name = f.file_stem().unwrap().to_string_lossy().into_owned();
        let p = Picture::open(&std::fs::read(&f).unwrap()).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!((p.w as f64 / p.h as f64 - 4.0 / 3.0).abs() < 0.02, "{name}: {} x {}", p.w, p.h);
        let near = |c: [u8; 4], want: [i32; 3], by: i32| (0..3).all(|i| (i32::from(c[i]) - want[i]).abs() <= by);
        let gray = name.contains("gray");
        assert!(near(at(&p, 0.1, 0.1), if gray { [79; 3] } else { [220, 20, 20] }, 30), "{name}: {:?}", at(&p, 0.1, 0.1));
        for x in [0.4, 0.6, 0.9] { let v = (x * 255.0) as i32; assert!(near(at(&p, x, 0.7), [v; 3], 24), "{name} at {x}: {:?}", at(&p, x, 0.7)) }
        assert_eq!(at(&p, 0.5, 0.98)[3] < 10, name.contains("clear"), "{name}");
        n += 1;
    }
    assert!(n >= 16, "{n}");
}

#[test]
fn tones_and_crops() {
    let p = Picture::open(&png(80, 60, &sample(80, 60))).unwrap();
    let t = Tone::default();
    let g = t.light(&p, 41, 31);
    assert_eq!((g.w, g.h, g.v.len()), (41, 31, 41 * 31));
    // evenly brighter from left to right, and the first and last places lie on the edges
    for x in 12..40 { assert!(g.at(x + 1, 20) >= g.at(x, 20)); assert!((f64::from(g.at(x, 20)) - x as f64 / 40.0).abs() < 0.02, "{x}: {}", g.at(x, 20)) }
    let i = Tone { invert: true, ..t }.light(&p, 41, 31);
    assert!(g.v.iter().zip(&i.v).all(|(a, b)| (a + b - 1.0).abs() < 1e-6));
    let b = Tone { bright: 1.0, ..t }.light(&p, 41, 31);
    assert!(b.v.iter().zip(&g.v).all(|(a, b)| a >= b) && b.at(20, 20) > 0.95);
    // no contrast at all is one gray, the most is nearly black and white
    assert!(Tone { contrast: -1.0, ..t }.light(&p, 41, 31).v.iter().all(|v| (v - 0.5).abs() < 1e-6));
    let c = Tone { contrast: 1.0, ..t }.light(&p, 41, 31);
    assert!(c.at(12, 20) < 0.05 && c.at(30, 20) > 0.95);
    // only the right half
    let mut half = t;
    half.cut([1.0, 0.0, 0.5, 1.0]);
    assert_eq!(half.crop, [0.5, 0.0, 1.0, 1.0]);
    assert!((half.shape(&p) - 40.0 / 60.0).abs() < 1e-9);
    let h = half.light(&p, 41, 31);
    assert!((h.at(0, 20) - 0.5).abs() < 0.02 && h.at(40, 20) > 0.97);
    for bad in [[f64::NAN; 4], [0.5; 4], [-3.0, 2.0, 9.0, 2.0], [0.0; 4]] { let mut x = t; x.cut(bad); let [a, b, c, d] = x.crop; assert!(a >= 0.0 && b >= 0.0 && c <= 1.0 && d <= 1.0 && c - a > 0.009 && d - b > 0.009, "{:?}", x.crop); assert!(x.light(&p, 3, 3).v.iter().all(|v| v.is_finite())) }
    // larger than it is: no gaps, no steps beyond the ends
    let big = t.light(&p, 500, 400);
    assert!(big.v.iter().all(|v| (0.0..=1.0).contains(v)) && (big.at(250, 300) - 0.5).abs() < 0.02);
}
