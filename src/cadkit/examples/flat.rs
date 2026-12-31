//! Reads a DXF or SVG file and says what is in it, or writes it as another one: flat IN [OUT.dxf|OUT.svg|OUT.pdf]
//! or flat IN --inside MM: the last line has the areas without a strip of this width along their borders
//! For looking at files, and for the checks with other programs.
use cadkit::sheet::{Paper, Sheet};
use solidkit::vec2;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let bytes = std::fs::read(&a[0]).expect("the file");
    let text = String::from_utf8_lossy(&bytes);
    let (prims, left_out, unit) = if a[0].to_lowercase().ends_with(".svg") { let r = cadkit::svg::read(&text).expect("no SVG"); (r.prims, r.left_out, true) } else { let r = cadkit::dxf::read(&text).expect("no DXF"); (r.prims, r.left_out, r.unit_known) };
    let s = prims.into_sketch(vec2(0.0, 0.0));
    let sheet = Sheet::of(&s, "flat");
    let (l, h) = sheet.bounds().unwrap_or_default();
    let all = cadkit::area::areas(&s);
    let strip = a.iter().position(|x| x == "--inside").map_or(0.0, |k| a[k + 1].parse().expect("a width"));
    let long = |a: &cadkit::area::Area| a.lines().iter().map(|l| l.windows(2).map(|w| (w[1] - w[0]).length()).sum::<f64>()).sum::<f64>();
    let mut sizes: Vec<f64> = all.iter().map(|a| a.size - strip * long(a)).collect();
    sizes.sort_by(f64::total_cmp);
    println!("{:.3} x {:.3} mm, {} curves, {} areas, {left_out} left out{}", h.x - l.x, h.y - l.y, s.curves.len(), all.len(), if unit { "" } else { ", no unit" });
    println!("{}", sizes.iter().map(|s| format!("{s:.2}")).collect::<Vec<_>>().join(" "));
    if let Some(out) = a.get(1).filter(|o| *o != "--inside") {
        let bytes = match out.rsplit('.').next() { Some("dxf") => sheet.dxf().into_bytes(), Some("svg") => sheet.svg().into_bytes(), _ => sheet.pdf(Paper::A4, None) };
        std::fs::write(out, bytes).expect("written");
    }
}
