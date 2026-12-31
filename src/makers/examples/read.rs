//! Reads the QR codes in a picture of the screen, with another reader than what writes them. This reader wants the code to stand nearly straight, so the
//! picture is turned until it does. usage: cargo run --release --example read -- FILE.png...
use makers::picture::Picture;

/// The picture twice as large and turned by an angle; what is not on it is white.
fn look(p: &Picture, degrees: f64) -> Vec<String> {
    let gray = |x: f64, y: f64| {
        if x < 0.0 || y < 0.0 || x >= p.w as f64 || y >= p.h as f64 { return 255.0 }
        let c = &p.rgba[(y as usize * p.w + x as usize) * 4..];
        (f64::from(c[0]) * 3.0 + f64::from(c[1]) * 6.0 + f64::from(c[2])) / 10.0
    };
    let (s, c) = degrees.to_radians().sin_cos();
    let (w, h) = (p.w as f64 / 2.0, p.h as f64 / 2.0);
    let mut g = rqrr::PreparedImage::prepare_from_greyscale(p.w * 2, p.h * 2, |x, y| {
        let (u, v) = ((x as f64 + 0.5) / 2.0 - w, (y as f64 + 0.5) / 2.0 - h);
        let (x, y) = (u * c - v * s + w - 0.5, u * s + v * c + h - 0.5);
        let (i, j, a, b) = (x.floor(), y.floor(), x - x.floor(), y - y.floor());
        ((gray(i, j) * (1.0 - a) + gray(i + 1.0, j) * a) * (1.0 - b) + (gray(i, j + 1.0) * (1.0 - a) + gray(i + 1.0, j + 1.0) * a) * b) as u8
    });
    g.detect_grids().iter().filter_map(|c| c.decode().ok()).map(|c| c.1).collect()
}
fn main() {
    let mut missing = false;
    for f in std::env::args().skip(1) {
        let p = Picture::open(&std::fs::read(&f).expect(&f)).unwrap_or_else(|e| panic!("{e:?}"));
        let found = (0..18).map(|k| look(&p, f64::from(k) * 5.0)).find(|l| !l.is_empty()).unwrap_or_default();
        missing |= found.is_empty();
        println!("{f}: {found:?}");
    }
    std::process::exit(i32::from(missing));
}
