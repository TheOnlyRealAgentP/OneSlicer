//! Every pattern of infill as it is drawn, to hold beside what the engine prints. usage: cargo run --example show_infill -- FILE [PERCENT]
use lookkit::infill::{PATTERNS, WIDTH, layer};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let percent = a.get(1).map_or(15., |t| t.parse().expect("a number"));
    let (w, h, s, mut o) = (44., 32., 5., String::new());
    let (fw, fh) = (w * s, h * s);
    let (pw, ph) = (w * s + 14., h * s + 34.);
    let path = |l: &[Vec<[f64; 2]>]| l.iter().map(|l| format!("M{}", l.iter().map(|[x, y]| format!("{:.2} {:.2}", (x + w / 2.) * s, (y + h / 2.) * s)).collect::<Vec<_>>().join("L"))).collect::<String>();
    for (i, (key, _)) in PATTERNS.iter().enumerate() {
        let l = layer(key, percent, [w / 2., h / 2.], [-w / 2. + 1., -h / 2. + 1., w / 2. - 1., h / 2. - 1.]);
        let count = l.lines.iter().map(Vec::len).sum::<usize>();
        o += &format!("<g transform=\"translate({},{})\"><text y=\"-6\" font-size=\"14\">{key} {count}</text><clipPath id=\"c{i}\"><path d=\"M0 0H{fw}V{fh}H0Z\"/></clipPath><g clip-path=\"url(#c{i})\"><path d=\"M0 0H{fw}V{fh}H0Z\" fill=\"#fff\"/>", 8. + (i % 6) as f64 * pw, 24. + (i / 6) as f64 * ph);
        for (l, c) in [(&l.below, "#ccc"), (&l.lines, "#333")] { o += &format!("<path fill=\"none\" stroke=\"{c}\" stroke-width=\"{}\" d=\"{}\"/>", WIDTH * s, path(l)); }
        o += "</g></g>";
    }
    let (tw, th) = (6. * pw + 10., PATTERNS.len().div_ceil(6) as f64 * ph + 10.);
    std::fs::write(&a[0], format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{tw}\" height=\"{th}\"><rect width=\"100%\" height=\"100%\" fill=\"#dde\"/>{o}</svg>")).unwrap();
}
