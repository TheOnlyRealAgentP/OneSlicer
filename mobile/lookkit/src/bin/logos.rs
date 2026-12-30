//! Candidates for the logo: six ideas, each as an icon (512 x 512, full square) and in one color, and a sheet to compare
//! them. usage: cargo run --bin logos -- FOLDER   (writes N-name.svg, N-name-mono.svg and sheet.svg, which inkscape turns into the PNG)
//!
//! Everything is worked out here from a few numbers; the files hold plain paths and gradients, no fonts, no filters.

use std::f64::consts::PI;
use std::fmt::Write;

type P = (f64, f64);
const HOT: &str = "#FFD606";
const DARK: &str = "#17191C";

struct Logo { name: &'static str, file: &'static str, defs: String, back: String, mark: String, mono: String }

fn n(v: f64) -> String { let t = format!("{v:.2}"); t.trim_end_matches('0').trim_end_matches('.').to_string() }
fn poly(p: &[P]) -> String { let mut s = String::new(); for (i, (x, y)) in p.iter().enumerate() { let _ = write!(s, "{}{},{}", if i == 0 { 'M' } else { 'L' }, n(*x), n(*y)); } s + "Z" }
fn path(d: &str, fill: &str) -> String { format!(r#"<path d="{d}" fill="{fill}"/>"#) }
fn shift(p: &[P], dx: f64, dy: f64) -> Vec<P> { p.iter().map(|(x, y)| (x + dx, y + dy)).collect() }
fn turn(p: &[P], deg: f64) -> Vec<P> { let (s, c) = (deg * PI / 180.0).sin_cos(); p.iter().map(|(x, y)| (256.0 + (x - 256.0) * c - (y - 256.0) * s, 256.0 + (x - 256.0) * s + (y - 256.0) * c)).collect() }

/// The part of a shape on one side of a line through `at` whose normal is `to`.
fn side(p: &[P], at: P, to: P) -> Vec<P> {
    let d = |q: P| (q.0 - at.0) * to.0 + (q.1 - at.1) * to.1;
    let mut out = Vec::new();
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (da, db) = (d(a), d(b));
        if da >= 0.0 { out.push(a) }
        if (da < 0.0) != (db < 0.0) { let t = da / (da - db); out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)) }
    }
    out
}

/// Points along an ellipse, angles in degrees, clockwise on the screen from the right.
fn arc(cx: f64, cy: f64, rx: f64, ry: f64, from: f64, to: f64) -> Vec<P> {
    let steps = ((to - from).abs() / 3.0).ceil() as usize;
    (0..=steps).map(|i| { let a = (from + (to - from) * i as f64 / steps as f64) * PI / 180.0; (cx + rx * a.cos(), cy + ry * a.sin()) }).collect()
}
fn join(a: Vec<P>, b: Vec<P>) -> Vec<P> { a.into_iter().chain(b).collect() }

/// A gradient in the coordinates of the picture.
fn fade(id: &str, a: P, b: P, stops: &[(f64, &str)]) -> String {
    let s: String = stops.iter().map(|(o, c)| format!(r#"<stop offset="{}" stop-color="{c}"/>"#, n(*o))).collect();
    format!(r#"<linearGradient id="{id}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}">{s}</linearGradient>"#, n(a.0), n(a.1), n(b.0), n(b.1))
}
fn glow(id: &str, at: P, r: f64, color: &str, strong: f64) -> String {
    format!(r#"<radialGradient id="{id}" gradientUnits="userSpaceOnUse" cx="{}" cy="{}" r="{}"><stop offset="0" stop-color="{color}" stop-opacity="{strong}"/><stop offset="1" stop-color="{color}" stop-opacity="0"/></radialGradient>"#, n(at.0), n(at.1), n(r))
}
const FULL: &str = "M0,0H512V512H0Z";
fn graphite(id: &str) -> String { fade(id, (0.0, 0.0), (0.0, 512.0), &[(0.0, "#2B2E33"), (1.0, "#121316")]) }

/// A solid 1, cut by one bright plane; the upper piece slides along the cut.
fn cut() -> Logo {
    let one = [(236.0, 78.0), (322.0, 78.0), (322.0, 434.0), (210.0, 434.0), (210.0, 214.0), (132.0, 270.0), (132.0, 152.0)];
    let a: f64 = -24.0 * PI / 180.0;
    let (dir, up) = ((a.cos(), a.sin()), (a.sin(), -a.cos()));
    let (at, gap, slide) = ((256.0, 280.0), 26.0, 20.0);
    let upper = shift(&side(&one, (at.0 + up.0 * gap, at.1 + up.1 * gap), up), dir.0 * slide, dir.1 * slide);
    let lower = shift(&side(&one, (at.0 - up.0 * gap, at.1 - up.1 * gap), (-up.0, -up.1)), -dir.0 * slide, -dir.1 * slide);
    let blade = |half: f64, long: f64| -> Vec<P> { [(-long, 0.0), (0.0, half), (long, 0.0), (0.0, -half)].iter().map(|(u, v)| (at.0 + dir.0 * u + up.0 * v, at.1 + dir.1 * u + up.1 * v)).collect() };
    let b = blade(12.0, 236.0);
    Logo {
        name: "The cut", file: "cut",
        defs: graphite("c1b") + &fade("c1u", (0.0, 80.0), (0.0, 290.0), &[(0.0, "#FFFFFF"), (1.0, "#DDE2E8")]) + &fade("c1l", (0.0, 280.0), (0.0, 440.0), &[(0.0, "#B9C1CA"), (1.0, "#6E767F")]) + &glow("c1g", at, 210.0, HOT, 0.30),
        back: path(FULL, "url(#c1b)"),
        mark: path(FULL, "url(#c1g)") + &path(&poly(&upper), "url(#c1u)") + &path(&poly(&lower), "url(#c1l)") + &path(&poly(&b), HOT),
        mono: path(&(poly(&upper) + &poly(&lower) + &poly(&b)), "currentColor"),
    }
}

/// The test ball of every printer: solid below, still lines above, and the plane that is being printed around it.
fn orbit() -> Logo {
    let (r, flat, tilt) = (150.0, 0.26_f64, -22.0);
    let high = (1.0 - flat * flat).sqrt();
    let deg = |v: f64| v * 180.0 / PI;
    let angle = |p: P| deg((p.1 - 256.0).atan2(p.0 - 256.0));
    // the near edge of a flat cut through the ball at a height, from the outline on the left to the outline on the right
    let near = |h: f64| -> Vec<P> { let q = (r * r - h * h).sqrt(); let more = deg((h * flat / (q * high)).clamp(-1.0, 1.0).asin()); arc(256.0, 256.0 - h * high, q, q * flat, 180.0 + more, -more) };
    // between two cuts, closed along the outline of the ball
    let band = |low: f64, up: f64| -> Vec<P> { let (a, mut b) = (near(low), near(up)); let (ar, bl) = (a[a.len() - 1], b[0]); b.reverse(); let (br, al) = (b[0], a[0]);
        join(join(join(a, arc(256.0, 256.0, r, r, angle(ar), angle(br))), b), arc(256.0, 256.0, r, r, angle(bl), angle(al))) };
    // the layers above: each a little thinner than the one below, and a round top
    let mut lines = Vec::new();
    let mut h = 13.0;
    for t in [27.0, 21.0, 15.0] { lines.push(band(h, h + t)); h += t + 14.0; }
    let cap = near(h); let (l, e) = (cap[0], cap[cap.len() - 1]);
    lines.push(join(cap.clone(), arc(256.0, 256.0, r, r, angle(e), angle(l))));
    // the ring, without what the ball hides of it: there it follows the outline of the ball at a distance
    let (inner, outer, air) = (r + 14.0, 234.0, r + 14.0);
    let hidden = |a: f64| -> f64 { let mut t = 180.0_f64; while t < 270.0 { let (x, y) = (a * (t * PI / 180.0).cos(), a * flat * (t * PI / 180.0).sin()); if x.hypot(y) <= air + 1e-6 { return t } t += 0.05 } 270.0 };
    let (ho, hi) = (hidden(outer), hidden(inner));
    let (o, i) = (arc(256.0, 256.0, outer, outer * flat, ho, 180.0 - ho), arc(256.0, 256.0, inner, inner * flat, 180.0 - hi, hi));
    // the short way around, also across the left, where angles start again
    let round = |a: P, b: P| { let (from, to) = (angle(a), angle(b)); arc(256.0, 256.0, air, air, from, from + (to - from + 540.0).rem_euclid(360.0) - 180.0) };
    let ends = (round(o[o.len() - 1], i[0]), round(i[i.len() - 1], o[0]));
    let ring = join(join(o, ends.0), join(i, ends.1));
    // the lower half, under the front of the ring
    let edge: Vec<P> = (0..=1800).map(|i| { let a = PI - i as f64 * PI / 1800.0; (256.0 + outer * a.cos(), 269.0 + outer * flat * a.sin()) }).filter(|p| (p.0 - 256.0).hypot(p.1 - 256.0) <= r).step_by(20).collect();
    // to the outline itself on both sides
    let far = |from: P, way: f64| -> P { let mut p = from; while (p.0 - 256.0).hypot(p.1 - 256.0) < r { let x = p.0 + way * 0.05 - 256.0; p = (256.0 + x, 269.0 + outer * flat * (1.0 - (x / outer).powi(2)).sqrt()); } p };
    let edge = join(vec![far(edge[0], -1.0)], join(edge.clone(), vec![far(edge[edge.len() - 1], 1.0)]));
    let (l, e) = (edge[0], edge[edge.len() - 1]);
    let lower = join(edge.clone(), arc(256.0, 256.0, r, r, angle(e), angle(l)));
    let all = |p: &[P]| poly(&turn(p, tilt));
    let bands: String = lines.iter().map(|b| all(b)).collect();
    Logo {
        name: "Orbit", file: "orbit",
        defs: fade("c2b", (0.0, 0.0), (512.0, 512.0), &[(0.0, "#26282E"), (1.0, "#0B0C0E")]) + &fade("c2l", (190.0, 260.0), (330.0, 400.0), &[(0.0, "#FFFFFF"), (0.55, "#C3CAD2"), (1.0, "#59616A")]) + &fade("c2t", (170.0, 130.0), (390.0, 300.0), &[(0.0, "#FFFFFF"), (0.6, "#E4E8EC"), (1.0, "#8F98A2")]) + &fade("c2r", (50.0, 330.0), (460.0, 180.0), &[(0.0, "#FF7A00"), (0.45, HOT), (1.0, "#FFF3A6")]),
        back: path(FULL, "url(#c2b)"),
        mark: path(&bands, "url(#c2t)") + &path(&all(&lower), "url(#c2l)") + &path(&all(&ring), "url(#c2r)"),
        mono: path(&(bands.clone() + &all(&lower) + &all(&ring)), "currentColor"),
    }
}

/// A nut, cut into layers; one of them is hot.
fn hot_layer() -> Logo {
    let (a, b, k) = (196.0, 92.0, 0.52);
    let (tall, gap, count) = (41.0, 19.0, 3);
    let top = 182.0;
    let y = |i: usize| top + i as f64 * (tall + gap);
    // a corner of the hexagon; 0 is at the right, then clockwise as seen on the screen
    let corner = |i: i32, at: f64| -> P { let t = (i as f64 * 60.0 + 12.0) * PI / 180.0; (256.0 + a * t.cos(), at + a * k * t.sin()) };
    let face = |i: usize, f: i32| vec![corner(f, y(i)), corner(f + 1, y(i)), corner(f + 1, y(i) + tall), corner(f, y(i) + tall)];
    let hexagon: Vec<P> = (0..6).map(|i| corner(i, top)).collect();
    let hole = arc(256.0, top, b, b * k, 360.0, 0.0);
    let inside = |y0: f64, y1: f64| -> Vec<P> { join(arc(256.0, y0, b, b * k, 180.0, 360.0), arc(256.0, y1, b, b * k, 360.0, 180.0)).into_iter().map(|(x, v)| (x, v.min(top + b * k * (1.0 - ((x - 256.0) / b).powi(2)).max(0.0).sqrt()))).collect() };
    let (cold, hot) = (["#7C858F", "#DDE2E7", "#4C545D"], ["#FFB000", "#FFE45C", "#FF8A00"]);
    let mut mark = path(FULL, "url(#c3g)");
    for i in (0..count).rev() { for f in 0..3 { mark += &path(&poly(&face(i, f as i32)), if i == 1 { hot[f] } else { cold[f] }); } }
    mark += &path(&poly(&arc(256.0, top, b, b * k, 0.0, 360.0)), "#0B0C0E");
    mark += &path(&poly(&inside(top, top + tall)), "#5A626B"); mark += &path(&poly(&inside(y(1), y(1) + tall)), HOT);
    mark += &path(&(poly(&hexagon) + &poly(&hole)), "url(#c3t)");
    // one color: the edges between the faces are cut in, and so is the one between the upper face and the first layer
    let mut mono = poly(&hexagon) + &poly(&hole);
    for i in 0..count { for f in 0..3 {
        let mut q = face(i, f as i32);
        let e = 5.0; let (x0, x1) = (q[0].0, q[1].0); let s = (q[1].1 - q[0].1) / (x1 - x0); let d = if x1 > x0 { e } else { -e };
        if f > 0 { q[0].0 += d; q[0].1 += d * s; q[3].0 += d; q[3].1 += d * s; }
        if f < 2 { q[1].0 -= d; q[1].1 -= d * s; q[2].0 -= d; q[2].1 -= d * s; }
        if i == 0 { q[0].1 += 14.0; q[1].1 += 14.0; }
        mono += &poly(&q);
    } }
    Logo {
        name: "Hot layer", file: "hot-layer",
        defs: graphite("c3b") + &fade("c3t", (90.0, 90.0), (420.0, 270.0), &[(0.0, "#FFFFFF"), (1.0, "#C3CAD1")]) + &glow("c3g", (256.0, 270.0), 256.0, "#FFA800", 0.38),
        back: path(FULL, "url(#c3b)"), mark, mono: path(&mono, "currentColor"),
    }
}

/// The stem of the 1 is the nozzle, the line it lays down is its foot.
fn first_line() -> Logo {
    let stem = [(316.0, 70.0), (316.0, 286.0), (196.0, 286.0), (196.0, 196.0), (120.0, 252.0), (120.0, 142.0), (220.0, 70.0)];
    let tip = [(196.0, 300.0), (316.0, 300.0), (316.0, 332.0), (278.0, 374.0), (278.0, 392.0), (234.0, 392.0), (234.0, 374.0), (196.0, 332.0)];
    let body = poly(&stem) + &poly(&tip);
    let bead = |x0: f64, x1: f64, y0: f64, y1: f64| { let r = (y1 - y0) / 2.0; format!("M{},{}H{}A{r},{r},0,0,1,{},{}H{}A{r},{r},0,0,1,{},{}Z", n(x0 + r), n(y0), n(x1 - r), n(x1 - r), n(y1), n(x0 + r), n(x0 + r), n(y0)) };
    let line = bead(106.0, 406.0, 402.0, 446.0);
    Logo {
        name: "First line", file: "first-line",
        defs: fade("c4b", (0.0, 0.0), (0.0, 512.0), &[(0.0, "#FFE04A"), (1.0, "#FFC800")]) + &fade("c4m", (0.0, 70.0), (0.0, 400.0), &[(0.0, "#2A2D32"), (1.0, "#131417")]),
        back: path(FULL, "url(#c4b)"),
        mark: path(&body, "url(#c4m)") + &path(&line, DARK),
        mono: path(&(body.clone() + &line), "currentColor"),
    }
}

/// O and S in one line, laid down without lifting the nozzle.
fn one_line() -> Logo {
    let u = 37.0; let o = 256.0 - 4.5 * u;
    let g = |x: f64, y: f64| (o + x * u, o + y * u);
    let way = [g(6.5, 2.5), g(2.5, 2.5), g(2.5, 4.5), g(6.5, 4.5), g(6.5, 6.5), g(0.5, 6.5), g(0.5, 0.5), g(8.5, 0.5), g(8.5, 8.5), g(0.5, 8.5)];
    let r = 0.95 * u;
    let mut d = format!("M{},{}", n(way[0].0), n(way[0].1));
    for i in 1..way.len() - 1 {
        let (a, b, c) = (way[i - 1], way[i], way[i + 1]);
        let toward = |p: P, q: P, l: f64| { let k = l / (q.0 - p.0).hypot(q.1 - p.1); (p.0 + (q.0 - p.0) * k, p.1 + (q.1 - p.1) * k) };
        let (s, e) = (toward(b, a, r), toward(b, c, r));
        let turn = (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0) > 0.0;
        let _ = write!(d, "L{},{}A{r},{r},0,0,{},{},{}", n(s.0), n(s.1), turn as u8, n(e.0), n(e.1), r = n(r));
    }
    let end = way[way.len() - 1]; let _ = write!(d, "L{},{}", n(end.0), n(end.1));
    let stroke = |c: &str| format!(r#"<path d="{d}" fill="none" stroke="{c}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/>"#, n(u * 1.02));
    Logo {
        name: "One line", file: "one-line",
        defs: fade("c5b", (0.0, 0.0), (512.0, 512.0), &[(0.0, "#25211F"), (1.0, "#0A0909")]) + &fade("c5l", (90.0, 430.0), (420.0, 90.0), &[(0.0, "#FFFFFF"), (0.12, "#FFEE8C"), (0.32, HOT), (0.62, "#FF7B00"), (1.0, "#C41A08")]),
        back: path(FULL, "url(#c5b)"), mark: stroke("url(#c5l)"), mono: stroke("currentColor"),
    }
}

/// The O of the name, sliced: one half is still lines, the other the finished part, and both slide along the cut.
fn sliced_o() -> Logo {
    let (r, t) = (172.0, 99.0); let (gap, slide, lean) = (10.0, 30.0, 32.0);
    let half = |lines: bool, out: f64, thick: f64| { let (cx, cy, a, b) = if lines { (256.0 - gap, 256.0 - slide, 90.0, 270.0) } else { (256.0 + gap, 256.0 + slide, -90.0, 90.0) }; poly(&turn(&join(arc(cx, cy, out, out, a, b), arc(cx, cy, out - thick, out - thick, b, a)), lean)) };
    let w = 23.0; let step = (t - w) / 2.0;
    let u: String = (0..3).map(|i| half(true, r - i as f64 * step, w)).collect();
    let l = half(false, r, t);
    Logo {
        name: "Sliced O", file: "sliced-o",
        defs: graphite("c6b") + &fade("c6u", (90.0, 90.0), (300.0, 330.0), &[(0.0, "#FFFFFF"), (1.0, "#CBD2D9")]) + &fade("c6l", (260.0, 130.0), (420.0, 440.0), &[(0.0, "#FFE65A"), (1.0, "#FFB400")]),
        back: path(FULL, "url(#c6b)"), mark: path(&u, "url(#c6u)") + &path(&l, "url(#c6l)"), mono: path(&(u.clone() + &l), "currentColor"),
    }
}

fn squircle(s: f64) -> String { poly(&(0..180).map(|i| { let a = i as f64 * PI / 90.0; let f = |v: f64| v.signum() * v.abs().powf(2.0 / 5.0); (s / 2.0 + f(a.cos()) * s / 2.0, s / 2.0 + f(a.sin()) * s / 2.0) }).collect::<Vec<_>>()) }

/// All six on one sheet of 1600 px: large, and small as Android cuts them, on dark and on light, and in one color.
fn sheet(all: &[Logo]) -> String {
    let (cell, tall) = (1600.0 / 3.0, 872.0);
    let mut s = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="{h}" viewBox="0 0 1600 {h}"><defs><clipPath id="round"><circle cx="256" cy="256" r="256"/></clipPath><clipPath id="squircle"><path d="{}"/></clipPath>"##, squircle(512.0), h = tall * 2.0 + 24.0);
    for l in all { s += &l.defs; let _ = write!(s, r#"<g id="{f}">{}{}</g><g id="{f}-m">{}</g>"#, l.back, l.mark, l.mono, f = l.file); }
    s += r##"</defs><rect width="100%" height="100%" fill="#CDD1D6"/>"##;
    for (i, l) in all.iter().enumerate() {
        let (x, y) = ((i % 3) as f64 * cell, (i / 3) as f64 * tall + 12.0);
        let put = |s: &mut String, id: &str, clip: &str, px: f64, at: P| { let _ = write!(s, r##"<g transform="translate({},{}) scale({:.5})"><g clip-path="url(#{clip})"><use href="#{id}"/></g></g>"##, n(at.0), n(at.1), px / 512.0); };
        let _ = write!(s, r##"<text x="{}" y="{}" font-family="IBM Plex Sans, Noto Sans, sans-serif" font-size="25" font-weight="600" fill="#17191C">{}   {}</text>"##, n(x + 14.0), n(y + 32.0), i + 1, l.name);
        put(&mut s, l.file, "squircle", 512.0, ((x + (cell - 512.0) / 2.0).round(), y + 48.0));
        for (row, (ground, ink)) in [("#0C0D0F", "#FFFFFF"), ("#FFFFFF", "#17191C")].iter().enumerate() {
            let top = y + 576.0 + row as f64 * 136.0;
            let _ = write!(s, r#"<rect x="{}" y="{}" width="512" height="128" fill="{ground}"/>"#, n((x + (cell - 512.0) / 2.0).round()), n(top));
            let mut at = (x + (cell - 512.0) / 2.0).round() + 12.0;
            for clip in ["round", "squircle"] { for px in [96.0, 48.0, 24.0] { put(&mut s, l.file, clip, px, (at, top + 64.0 - px / 2.0)); at += px + 9.0; } }
            // one color, as in a status bar and on a stamp
            for px in [72.0_f64, 24.0] { let _ = write!(s, r##"<g color="{ink}" transform="translate({},{}) scale({:.5})"><use href="#{}-m"/></g>"##, n(at), n(top + 64.0 - px / 2.0), px / 512.0, l.file); at += px + 4.0; }
        }
    }
    s + "</svg>\n"
}

fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("usage: logos FOLDER"));
    std::fs::create_dir_all(&folder).unwrap();
    let all = [cut(), orbit(), hot_layer(), first_line(), one_line(), sliced_o()];
    for (i, l) in all.iter().enumerate() {
        let svg = |inner: String| format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\">{inner}</svg>\n");
        std::fs::write(folder.join(format!("{}-{}.svg", i + 1, l.file)), svg(format!("<defs>{}</defs>{}{}", l.defs, l.back, l.mark))).unwrap();
        std::fs::write(folder.join(format!("{}-{}-mono.svg", i + 1, l.file)), svg(l.mono.clone())).unwrap();
    }
    std::fs::write(folder.join("sheet.svg"), sheet(&all)).unwrap();
    println!("{} logos in {}", all.len(), folder.display());
}
