//! The pictures of a drawing next to each other as SVG, to look at while drawing. usage: cargo run --example show_drawings -- FILE Tall Lighter ...
use lookkit::drawings::{Draw, Mark, Shown, Tint, draw};

fn color(t: &Tint) -> String {
    let c = match t.0 { "raised" => "#d9dbdd", "ink" => "#16181a", "ink2" => "#4a4f54", "ink3" => "#7b8187", "signal" => "#d8541c", "edge" => "#b8bcc0", "field" => "#ffffff", "warn" => "#c08a00", _ => "#cfd3d6" };
    format!("{c}\" {}-opacity=\"{}", if t.0.is_empty() { "fill" } else { "fill" }, t.1)
}
fn marks(l: &[Mark], n: &mut usize) -> String {
    l.iter().map(|m| match m {
        Mark::Fill { path, tint } => format!("<path d=\"{path}\" fill=\"{}\"/>", color(tint)),
        Mark::Line { path, tint, width, dash } => format!("<path d=\"{path}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{width}\" {}/>", color(tint).replace("fill-", "stroke-"), dash.map_or(String::new(), |d| format!("stroke-dasharray=\"{} {}\"", d.0, d.1))),
        Mark::Text { x, y, size, text, .. } => format!("<text x=\"{x}\" y=\"{y}\" font-size=\"{size}\">{text}</text>"),
        Mark::Shade { path, from, .. } => format!("<path d=\"{path}\" fill=\"{}\"/>", color(from)),
        Mark::Inside { path, marks: inner } => { *n += 1; let id = *n; format!("<clipPath id=\"c{id}\"><path d=\"{path}\"/></clipPath><g clip-path=\"url(#c{id})\">{}</g>", marks(inner, n)) }
    }).collect()
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let all = [Draw::Head, Draw::Fans, Draw::Tips, Draw::Tall, Draw::Lighter, Draw::Ironing, Draw::Supports, Draw::InfillAmount];
    let (w, h, mut n, mut s) = (110., 68., 0, String::new());
    for (r, name) in a[1..].iter().enumerate() {
        let d = *all.iter().find(|d| format!("{d:?}") == *name).expect("a drawing");
        // the two of the page Device have a place, and a strength, for each picture
        let at = |c: i64| match d { Draw::Head => ([0.5, 0.2, 0.8, 0.5][c as usize], [0.5, 0.75, 0.1, 0.5][c as usize], [3, 3, 1, 0][c as usize]), Draw::Fans => ([40., 100., 70., 0.][c as usize], 0., c % 3), _ => (15., 0., c) };
        for c in 0..4 { let (value, second, choice) = at(c); s += &format!("<g transform=\"translate({},{})\"><rect width=\"{w}\" height=\"{h}\" fill=\"#fff\"/>{}</g>", 10. + c as f64 * (w + 10.), 10. + r as f64 * (h + 10.), marks(&draw(d, Shown { value, choice, second, text: "", dot: 0. }, w, h, false), &mut n)) }
    }
    let (tw, th) = (10. + 4. * (w + 10.), 10. + (a.len() - 1) as f64 * (h + 10.));
    std::fs::write(&a[0], format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {tw} {th}\"><rect width=\"100%\" height=\"100%\" fill=\"#eceeef\"/>{s}</svg>", tw * 2., th * 2.)).unwrap();
}
