//! The logo, "Sliced O": an O, cut once and shifted along the cut; one half is still lines, the other the finished part.
//! This is the one source for all its forms. After a change here run, in lookkit:
//!
//!     cargo run --bin logo -- ..
//!
//! It writes the Android icon, the numbers for the mark in the app's own screens, and the files for Linux, the web page,
//! the slicer's own pages and the project page. The list is in `main`.

use std::fmt::Write;
use std::path::{Path as File, PathBuf};
use tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Paint as Brush, PathBuilder, Pixmap, Point, SpreadMode, Transform};

type P = (f64, f64);

#[derive(Clone)]
enum Seg { Move(P), Line(P), /** a piece of a circle: radius, clockwise on the screen, end, middle of the circle */ Arc(f64, bool, P, P), /** letters */ Curve(P, P, P), Close }

#[derive(Clone)]
enum Fill { Flat(&'static str), Fade(P, P, Vec<(f64, &'static str)>) }

#[derive(Clone)]
struct Shape { way: Vec<Seg>, fill: Fill }

// ---- the drawing: a square of 512, its middle is the middle of the mark -------------------------------------------------

const INK: &str = "#F6F7F9";
const HOT: &str = "#FFD606";
const DARK: &str = "#17191C";
/// no point of the mark is farther from the middle
const REACH: f64 = 204.0;

struct Look { ink: Fill, part: Fill }

/// Three lines from 40 pixels up; two broad ones below, where three would run together.
fn mark(small: bool, look: &Look) -> Vec<Shape> {
    let (r, thick) = (172.0, if small { 104.0 } else { 99.0 });
    let (gap, slide, lean) = (if small { 14.0 } else { 10.0 }, 30.0, 32.0_f64.to_radians());
    let turn = |x: f64, y: f64| (256.0 + x * lean.cos() - y * lean.sin(), 256.0 + x * lean.sin() + y * lean.cos());
    // half a ring: left of the cut or right of it
    let half = |left: bool, out: f64, wide: f64| -> Vec<Seg> {
        let s = if left { -1.0 } else { 1.0 };
        let (x, y) = (s * gap, s * slide);
        let (inn, mid) = (out - wide, turn(x, y));
        // from the end that lies below, around the outside, back along the inside
        vec![Seg::Move(turn(x, y + s * -out)), Seg::Arc(out, true, turn(x, y + s * out), mid), Seg::Line(turn(x, y + s * inn)), Seg::Arc(inn, false, turn(x, y - s * inn), mid), Seg::Close]
    };
    let (count, wide) = if small { (2, 38.0) } else { (3, 23.0) };
    let step = (thick - wide) / (count - 1) as f64;
    let lines: Vec<Seg> = (0..count).flat_map(|i| half(true, r - i as f64 * step, wide)).collect();
    vec![Shape { way: lines, fill: look.ink.clone() }, Shape { way: half(false, r, thick), fill: look.part.clone() }]
}

fn full() -> Look { Look { ink: Fill::Fade((90.0, 90.0), (300.0, 330.0), vec![(0.0, "#FFFFFF"), (1.0, "#CBD2D9")]), part: Fill::Fade((260.0, 130.0), (420.0, 440.0), vec![(0.0, "#FFE65A"), (1.0, "#FFB400")]) } }
fn flat(ink: &'static str, part: &'static str) -> Look { Look { ink: Fill::Flat(ink), part: Fill::Flat(part) } }
fn graphite() -> Fill { Fill::Fade((0.0, 0.0), (0.0, 512.0), vec![(0.0, "#2B2E33"), (1.0, "#121316")]) }
/// the test version of the app has the colors the other way around
fn hazard() -> Fill { Fill::Fade((0.0, 0.0), (0.0, 512.0), vec![(0.0, "#FFE04A"), (1.0, "#FFC000")]) }

/// A square with round corners; `round` 0 to 0.5 of its side.
fn tile(x: f64, y: f64, side: f64, round: f64, fill: Fill) -> Shape {
    let r = side * round; let (x1, y1) = (x + side, y + side);
    if r == 0.0 { return Shape { way: vec![Seg::Move((x, y)), Seg::Line((x1, y)), Seg::Line((x1, y1)), Seg::Line((x, y1)), Seg::Close], fill } }
    let c = |to: P, mid: P| Seg::Arc(r, true, to, mid);
    Shape { way: vec![Seg::Move((x + r, y)), Seg::Line((x1 - r, y)), c((x1, y + r), (x1 - r, y + r)), Seg::Line((x1, y1 - r)), c((x1 - r, y1), (x1 - r, y1 - r)), Seg::Line((x + r, y1)), c((x, y1 - r), (x + r, y1 - r)), Seg::Line((x, y + r)), c((x + r, y), (x + r, y + r)), Seg::Close], fill }
}

/// The mark moved to another square: its middle at `at`, its farthest point `reach` away.
fn put(shapes: Vec<Shape>, at: P, reach: f64) -> Vec<Shape> { let k = reach / REACH; shapes.into_iter().map(|s| scaled(s, k, (at.0 - 256.0 * k, at.1 - 256.0 * k))).collect() }
fn scaled(s: Shape, k: f64, o: P) -> Shape {
    let f = |p: P| (p.0 * k + o.0, p.1 * k + o.1);
    let way = s.way.into_iter().map(|g| match g { Seg::Move(p) => Seg::Move(f(p)), Seg::Line(p) => Seg::Line(f(p)), Seg::Arc(r, c, p, m) => Seg::Arc(r * k, c, f(p), f(m)), Seg::Curve(a, b, p) => Seg::Curve(f(a), f(b), f(p)), Seg::Close => Seg::Close }).collect();
    Shape { way, fill: match s.fill { Fill::Fade(a, b, t) => Fill::Fade(f(a), f(b), t), x => x } }
}

// ---- as text ------------------------------------------------------------------------------------------------------------

fn n(v: f64) -> String { let t = format!("{v:.3}"); let t = t.trim_end_matches('0').trim_end_matches('.'); if t == "-0" { "0".into() } else { t.into() } }
fn data(way: &[Seg]) -> String {
    let mut s = String::new();
    for g in way { let _ = match g {
        Seg::Move(p) => write!(s, "M{},{}", n(p.0), n(p.1)), Seg::Line(p) => write!(s, "L{},{}", n(p.0), n(p.1)),
        Seg::Arc(r, c, p, _) => write!(s, "A{},{},0,0,{},{},{}", n(*r), n(*r), *c as u8, n(p.0), n(p.1)),
        Seg::Curve(a, b, p) => write!(s, "C{},{},{},{},{},{}", n(a.0), n(a.1), n(b.0), n(b.1), n(p.0), n(p.1)), Seg::Close => write!(s, "Z"),
    }; }
    s
}

fn svg(side: f64, shapes: &[Shape]) -> String { svg_of(side, side, shapes) }
fn svg_of(w: f64, h: f64, shapes: &[Shape]) -> String {
    let (mut defs, mut body) = (String::new(), String::new());
    for (i, s) in shapes.iter().enumerate() {
        let fill = match &s.fill { Fill::Flat(c) => c.to_string(), Fill::Fade(a, b, stops) => {
            let _ = write!(defs, r#"<linearGradient id="g{i}" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}">"#, n(a.0), n(a.1), n(b.0), n(b.1));
            for (o, c) in stops { let _ = write!(defs, r#"<stop offset="{}" stop-color="{c}"/>"#, n(*o)); }
            defs += "</linearGradient>"; format!("url(#g{i})")
        } };
        let _ = write!(body, r#"<path fill="{fill}" d="{}"/>"#, data(&s.way));
    }
    let defs = if defs.is_empty() { defs } else { format!("<defs>{defs}</defs>") };
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}">{defs}{body}</svg>"#, n(w), n(h)) + "\n"
}

const MADE: &str = "Made by lookkit (src/bin/logo.rs says how). Do not change by hand.";

/// Android's own form of a drawing.
fn vector(dp: f64, side: f64, shapes: &[Shape]) -> String {
    let mut s = format!("<!-- {MADE} -->\n<vector xmlns:android=\"http://schemas.android.com/apk/res/android\" xmlns:aapt=\"http://schemas.android.com/aapt\" android:width=\"{0}dp\" android:height=\"{0}dp\" android:viewportWidth=\"{1}\" android:viewportHeight=\"{1}\">\n", n(dp), n(side));
    for x in shapes { match &x.fill {
        Fill::Flat(c) => { let _ = writeln!(s, "    <path android:fillColor=\"{c}\" android:pathData=\"{}\"/>", data(&x.way)); }
        Fill::Fade(a, b, stops) => {
            let _ = writeln!(s, "    <path android:pathData=\"{}\">\n        <aapt:attr name=\"android:fillColor\">\n            <gradient android:type=\"linear\" android:startX=\"{}\" android:startY=\"{}\" android:endX=\"{}\" android:endY=\"{}\">", data(&x.way), n(a.0), n(a.1), n(b.0), n(b.1));
            for (o, c) in stops { let _ = writeln!(s, "                <item android:offset=\"{}\" android:color=\"{c}\"/>", n(*o)); }
            s += "            </gradient>\n        </aapt:attr>\n    </path>\n";
        }
    } }
    s + "</vector>\n"
}

// ---- as pixels ----------------------------------------------------------------------------------------------------------

fn color(c: &str) -> Color { let v = u32::from_str_radix(&c[1..], 16).unwrap(); Color::from_rgba8((v >> 16) as u8, (v >> 8) as u8, v as u8, 255) }

fn pixels(px: u32, side: f64, shapes: &[Shape]) -> Pixmap { let mut m = Pixmap::new(px, px).unwrap(); paint(&mut m, shapes, px as f64 / side, (0.0, 0.0)); m }

fn paint(m: &mut Pixmap, shapes: &[Shape], k: f64, at: P) {
    for s in shapes {
        let mut b = PathBuilder::new();
        let mut last = (0.0, 0.0);
        for g in &s.way { match g {
            Seg::Move(p) => { b.move_to(p.0 as f32, p.1 as f32); last = *p }
            Seg::Line(p) => { b.line_to(p.0 as f32, p.1 as f32); last = *p }
            Seg::Close => b.close(),
            Seg::Curve(a, e, p) => { b.cubic_to(a.0 as f32, a.1 as f32, e.0 as f32, e.1 as f32, p.0 as f32, p.1 as f32); last = *p }
            Seg::Arc(r, clockwise, p, mid) => {
                let (from, to) = ((last.1 - mid.1).atan2(last.0 - mid.0), (p.1 - mid.1).atan2(p.0 - mid.0));
                let full = std::f64::consts::TAU;
                let mut by = (to - from).rem_euclid(full);
                if !clockwise { by -= full }
                let steps = (by.abs() / 0.8).ceil().max(1.0);
                let d = by / steps; let h = 4.0 / 3.0 * (d / 4.0).tan() * r;
                for i in 0..steps as usize {
                    let (a, e) = (from + d * i as f64, from + d * (i + 1) as f64);
                    let q = |t: f64, f: f64| ((mid.0 + r * t.cos() - f * h * t.sin()) as f32, (mid.1 + r * t.sin() + f * h * t.cos()) as f32);
                    let (c1, c2, z) = (q(a, 1.0), q(e, -1.0), q(e, 0.0));
                    b.cubic_to(c1.0, c1.1, c2.0, c2.1, z.0, z.1);
                }
                last = *p
            }
        } }
        let mut brush = Brush { anti_alias: true, ..Default::default() };
        match &s.fill {
            Fill::Flat(c) => brush.set_color(color(c)),
            Fill::Fade(a, e, stops) => { let p = |p: &P| Point::from_xy(p.0 as f32, p.1 as f32);
                brush.shader = LinearGradient::new(p(a), p(e), stops.iter().map(|(o, c)| GradientStop::new(*o as f32, color(c))).collect(), SpreadMode::Pad, Transform::identity()).unwrap() }
        }
        m.fill_path(&b.finish().unwrap(), &brush, FillRule::Winding, Transform::from_row(k as f32, 0.0, 0.0, k as f32, at.0 as f32, at.1 as f32), None);
    }
}

// ---- the files ----------------------------------------------------------------------------------------------------------

struct Out { root: PathBuf, list: Vec<String> }
impl Out {
    fn file(&mut self, to: &str) -> PathBuf { let p = self.root.join(to); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); self.list.push(to.into()); p }
    fn text(&mut self, to: &str, t: &str) { let p = self.file(to); std::fs::write(p, t).unwrap() }
    fn png(&mut self, to: &str, m: &Pixmap) { let p = self.file(to); m.save_png(p).unwrap() }
}

/// Android cuts a shape of 72 out of a square of 108; what lies within 33 of the middle is never cut.
const ICON: P = (54.0, 54.0);
const ICON_REACH: f64 = 28.5;

fn android(o: &mut Out) {
    let res = "app/app/src/main/res"; let dev = "app/app/src/debug/res";
    let ground = |f: Fill| match f { Fill::Fade(_, _, s) => tile(0.0, 0.0, 108.0, 0.0, Fill::Fade((0.0, 18.0), (0.0, 90.0), s)), x => tile(0.0, 0.0, 108.0, 0.0, x) };
    o.text(&format!("{res}/drawable/ic_launcher_foreground.xml"), &vector(108.0, 108.0, &put(mark(false, &full()), ICON, ICON_REACH)));
    o.text(&format!("{res}/drawable/ic_launcher_background.xml"), &vector(108.0, 108.0, &[ground(graphite())]));
    o.text(&format!("{res}/drawable/ic_launcher_monochrome.xml"), &vector(108.0, 108.0, &put(mark(false, &flat("#FFFFFF", "#FFFFFF")), ICON, ICON_REACH)));
    o.text(&format!("{res}/drawable/ic_notification.xml"), &vector(24.0, 24.0, &put(mark(true, &flat("#FFFFFF", "#FFFFFF")), (12.0, 12.0), 11.0)));
    o.text(&format!("{dev}/drawable/ic_launcher_foreground.xml"), &vector(108.0, 108.0, &put(mark(false, &flat(DARK, DARK)), ICON, ICON_REACH)));
    o.text(&format!("{dev}/drawable/ic_launcher_background.xml"), &vector(108.0, 108.0, &[ground(hazard())]));
}

/// The numbers for the mark in the app's own screens and in the web page, on a square of 24.
fn screens(o: &mut Out) {
    let of = |small: bool| put(mark(small, &flat(INK, HOT)), (12.0, 12.0), 11.0).iter().map(|s| data(&s.way)).collect::<Vec<_>>();
    let (a, b) = (of(false), of(true));
    o.text("lookkit/src/mark.rs", &format!("// {MADE}\n//! The mark on a square of 24: what is still lines, and the finished part.\npub const LINES: &str = \"{}\";\npub const PART: &str = \"{}\";\n/// for less than 40 pixels\npub const SMALL_LINES: &str = \"{}\";\npub const SMALL_PART: &str = \"{}\";\n", a[0], a[1], b[0], b[1]));
    o.text("app/ui/src/commonMain/kotlin/bench/icons/MarkPaths.kt", &format!("// {MADE}\npackage bench.icons\n\n/** The mark on a square of 24: what is still lines, and the finished part. */\ninternal object MarkPaths {{\n    const val LINES = \"{}\"\n    const val PART = \"{}\"\n    /** for less than 40 pixels */\n    const val SMALL_LINES = \"{}\"\n    const val SMALL_PART = \"{}\"\n}}\n", a[0], a[1], b[0], b[1]));
}

/// The icon as a picture of its own: a tile with round corners.
fn icon(small: bool, inset: f64, round: f64) -> Vec<Shape> {
    let side = 512.0 - 2.0 * inset;
    let mut v = vec![tile(inset, inset, side, round, graphite())];
    v.extend(put(mark(small, &full()), (256.0, 256.0), side * if small { 0.455 } else { 0.405 })); v
}

/// The slicer's own pages (setup, home) show these.
fn pages(o: &mut Out) {
    let i = icon(false, 8.0, 0.2);
    o.png("branding/web/image/logo.png", &pixels(256, 512.0, &i));
    o.png("branding/web/image/logo2.png", &pixels(256, 512.0, &i));
    o.text("branding/images/OrcaSlicer.svg", &svg(512.0, &i));
}

/// Linux: every size a desktop asks for, drawn for that size; the window takes them too.
fn linux(o: &mut Out) {
    let to = "app/desk/src/resources/icon";
    for px in [16u32, 20, 22, 24, 32, 48, 64, 96, 128, 256, 512] {
        let small = px < 40;
        o.png(&format!("{to}/{px}.png"), &pixels(px, 512.0, &icon(small, if small { 0.0 } else { 16.0 }, 0.2)));
    }
    o.text(&format!("{to}/icon.svg"), &svg(512.0, &icon(false, 16.0, 0.2)));
    o.text(&format!("{to}/symbolic.svg"), &svg(16.0, &put(mark(true, &flat("#241F31", "#241F31")), (8.0, 8.0), 7.6)));   // GNOME gives it the color of its text
}

/// The web page: the tab, the home screen of a phone (which cuts its own shape), and Apple's, which has no transparency.
fn web(o: &mut Out) {
    let to = "web/page/icons";
    let whole = || { let mut v = vec![tile(0.0, 0.0, 512.0, 0.0, graphite())]; v.extend(put(mark(false, &full()), (256.0, 256.0), 512.0 * 0.36)); v };   // a mask leaves at least a circle of 0.4
    o.text(&format!("{to}/icon.svg"), &svg(512.0, &icon(false, 0.0, 0.2)));
    o.text(&format!("{to}/favicon.svg"), &svg(512.0, &icon(true, 0.0, 0.2)));
    o.png(&format!("{to}/favicon-32.png"), &pixels(32, 512.0, &icon(true, 0.0, 0.2)));
    for px in [192, 512] { o.png(&format!("{to}/icon-{px}.png"), &pixels(px, 512.0, &icon(false, 0.0, 0.2))); o.png(&format!("{to}/icon-maskable-{px}.png"), &pixels(px, 512.0, &whole())); }
    o.png(&format!("{to}/apple-touch-icon.png"), &pixels(180, 512.0, &whole()));
}

/// A word as outlines, its letters `size` high (the em), starting at `at` on the base line; also how wide it is.
fn word(root: &File, text: &str, weight: f32, size: f64, at: P, fill: Fill) -> (Shape, f64) {
    let file = std::fs::read(root.join("app/ui/src/commonMain/composeResources/font/plex_sans.ttf")).unwrap();
    let mut face = ttf_parser::Face::parse(&file, 0).unwrap();
    face.set_variation(ttf_parser::Tag::from_bytes(b"wght"), weight).expect("the letters have weights");
    let k = size / face.units_per_em() as f64;
    struct Pen { way: Vec<Seg>, last: P, k: f64, x: f64, y: f64 }
    impl Pen { fn p(&self, x: f32, y: f32) -> P { (self.x + x as f64 * self.k, self.y - y as f64 * self.k) } }
    impl ttf_parser::OutlineBuilder for Pen {
        fn move_to(&mut self, x: f32, y: f32) { let p = self.p(x, y); self.way.push(Seg::Move(p)); self.last = p }
        fn line_to(&mut self, x: f32, y: f32) { let p = self.p(x, y); self.way.push(Seg::Line(p)); self.last = p }
        fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
            let (c, p, a) = (self.p(cx, cy), self.p(x, y), self.last); let t = |e: P| (e.0 + (c.0 - e.0) * 2.0 / 3.0, e.1 + (c.1 - e.1) * 2.0 / 3.0);
            self.way.push(Seg::Curve(t(a), t(p), p)); self.last = p
        }
        fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) { let p = self.p(x, y); self.way.push(Seg::Curve(self.p(ax, ay), self.p(bx, by), p)); self.last = p }
        fn close(&mut self) { self.way.push(Seg::Close) }
    }
    let mut pen = Pen { way: Vec::new(), last: (0.0, 0.0), k, x: at.0, y: at.1 };
    for c in text.chars() { let g = face.glyph_index(c).unwrap(); face.outline_glyph(g, &mut pen); pen.x += face.glyph_hor_advance(g).unwrap() as f64 * k }
    (Shape { way: pen.way, fill }, pen.x - at.0)
}

/// For the project page and shops. In a folder that goes into no package.
fn share(o: &mut Out) {
    let to = "logo"; let i = icon(false, 0.0, 0.2);
    o.text(&format!("{to}/icon.svg"), &svg(512.0, &i));
    o.png(&format!("{to}/icon-512.png"), &pixels(512, 512.0, &i));
    o.text(&format!("{to}/mark.svg"), &svg(512.0, &mark(false, &full())));
    o.text(&format!("{to}/mark-one-color.svg"), &svg(512.0, &mark(false, &flat(DARK, DARK))));
    o.text(&format!("{to}/mark-small.svg"), &svg(512.0, &mark(true, &full())));
    // name and mark together stand in the middle of 1280 x 640
    let (w, h, reach, gap, size) = (1280.0, 640.0, 150.0, 60.0, 158.0);
    let wide = word(&o.root, "OneSlicer", 600.0, size, (0.0, 0.0), Fill::Flat(INK)).1;
    let left = (w - (2.0 * reach + gap + wide)) / 2.0;
    let mut v = vec![Shape { way: vec![Seg::Move((0.0, 0.0)), Seg::Line((w, 0.0)), Seg::Line((w, h)), Seg::Line((0.0, h)), Seg::Close], fill: Fill::Fade((0.0, 0.0), (0.0, h), vec![(0.0, "#2B2E33"), (1.0, "#121316")]) }];
    v.extend(put(mark(false, &full()), (left + reach, h / 2.0), reach));
    v.push(word(&o.root, "OneSlicer", 600.0, size, (left + 2.0 * reach + gap, h / 2.0 + size * 0.349), Fill::Flat(INK)).0);
    let mut m = Pixmap::new(w as u32, h as u32).unwrap(); paint(&mut m, &v, 1.0, (0.0, 0.0));
    o.png(&format!("{to}/name-1280x640.png"), &m);
    o.text(&format!("{to}/name.svg"), &svg_of(w, h, &v));
    // what is shown where the page is linked: name, what it is, and the program (logo/screen.png, a picture of it)
    let (w, h) = (1200.0, 630.0); let ground = tile(0.0, 0.0, w, 0.0, Fill::Fade((0.0, 0.0), (0.0, h), vec![(0.0, "#22252A"), (1.0, "#121316")]));
    let mut m = Pixmap::new(w as u32, h as u32).unwrap(); paint(&mut m, &[ground], 1.0, (0.0, 0.0));
    let screen = Pixmap::load_png(o.root.join(to).join("screen.png")).unwrap();
    let k = 1010.0 / screen.width() as f32; let (x, y) = (440.0, 150.0);
    paint(&mut m, &[tile(x - 1.0, y - 1.0, 1012.0, 0.006, Fill::Flat("#4A4E55"))], 1.0, (0.0, 0.0));
    m.draw_pixmap(0, 0, screen.as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() }, Transform::from_row(k, 0.0, 0.0, k, x as f32, y as f32), None);
    let mut v = put(mark(false, &full()), (100.0, 82.0), 50.0);
    v.push(word(&o.root, "OneSlicer", 600.0, 62.0, (172.0, 104.0), Fill::Flat(INK)).0);
    for (i, l) in ["3D printing slicer", "for Android tablets,", "phones and", "Chromebooks"].iter().enumerate() { v.push(word(&o.root, l, 400.0, 33.0, (52.0, 206.0 + i as f64 * 43.0), Fill::Flat("#B4BAC2")).0) }
    v.push(word(&o.root, "Free, open source", 500.0, 33.0, (52.0, 574.0), Fill::Flat(HOT)).0);
    paint(&mut m, &v, 1.0, (0.0, 0.0));
    o.png(&format!("{to}/preview.png"), &m);
}

/// What to look at before a new form goes anywhere: masks, themed icons, bars of all schemes, small sizes.
fn check(to: &File) {
    let (w, h) = (1500u32, 1180u32);
    let mut m = Pixmap::new(w, h).unwrap(); m.fill(color("#8A9099"));
    let icon108 = |back: Fill, look: &Look| { let mut v = vec![tile(0.0, 0.0, 108.0, 0.0, back)]; v.extend(put(mark(false, look), ICON, ICON_REACH)); v };
    // what a launcher makes of it: the middle 72 of 108, cut to its shape
    let mut launcher = |shapes: &[Shape], x: f64, y: f64, px: f64, round: f64| {
        let k = px / 72.0; let all = pixels((108.0 * k).round() as u32, 108.0, shapes);
        let mut mask = tiny_skia::Mask::new(w, h).unwrap();
        let mut b = PathBuilder::new(); let r = (px * round) as f32; let (l, t, e, d) = (x as f32, y as f32, (x + px) as f32, (y + px) as f32); let c = r * 0.4477;
        b.move_to(l + r, t); b.line_to(e - r, t); b.cubic_to(e - c, t, e, t + c, e, t + r); b.line_to(e, d - r); b.cubic_to(e, d - c, e - c, d, e - r, d); b.line_to(l + r, d); b.cubic_to(l + c, d, l, d - c, l, d - r); b.line_to(l, t + r); b.cubic_to(l, t + c, l + c, t, l + r, t); b.close();
        mask.fill_path(&b.finish().unwrap(), FillRule::Winding, true, Transform::identity());
        m.draw_pixmap((x - 18.0 * k).round() as i32, (y - 18.0 * k).round() as i32, all.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), Some(&mask));
    };
    let (real, dev) = (icon108(graphite(), &full()), icon108(hazard(), &flat(DARK, DARK)));
    let (t1, t2) = (icon108(Fill::Flat("#D6E3F3"), &flat("#21405F", "#21405F")), icon108(Fill::Flat("#2A3644"), &flat("#C6DCF5", "#C6DCF5")));
    for (i, s) in [&real, &t1, &t2, &dev].iter().enumerate() {
        let x = 30.0 + i as f64 * 365.0;
        launcher(s, x, 30.0, 170.0, 0.5); launcher(s, x + 185.0, 30.0, 150.0, 0.22);
        for (j, px) in [96.0, 72.0, 48.0].iter().enumerate() { launcher(s, x + [0.0, 110.0, 196.0][j], 220.0, *px, 0.5); }
    }
    // the bars: every scheme dark and light, the mark as the app draws it, and in one color
    let hex = |c: lookkit::color::Rgb| -> &'static str { Box::leak(format!("#{:06X}", c.argb() & 0xFFFFFF).into_boxed_str()) };
    for (i, seed) in lookkit::scheme::SEEDS.iter().enumerate() { for (j, dark) in [true, false].into_iter().enumerate() {
        let r = lookkit::scheme::build(seed, dark);
        let (x, y) = (30.0 + j as f64 * 730.0, 350.0 + i as f64 * 74.0);
        for (n, back) in [r.frame, r.panel].into_iter().enumerate() {
            let x = x + n as f64 * 355.0;
            paint(&mut m, &[Shape { way: vec![Seg::Move((0.0, 0.0)), Seg::Line((345.0, 0.0)), Seg::Line((345.0, 64.0)), Seg::Line((0.0, 64.0)), Seg::Close], fill: Fill::Flat(hex(back)) }], 1.0, (x, y));
            let mut at = 12.0;
            for (px, one) in [(26.0, false), (39.0, false), (52.0, false), (26.0, true), (52.0, true)] {
                let look = flat(hex(r.ink), if one { hex(r.ink) } else { hex(r.main) });
                paint(&mut m, &put(mark(px < 40.0, &look), (12.0, 12.0), 11.0), px / 24.0, (x + at, y + 32.0 - px / 2.0)); at += px + 16.0;
            }
        }
    } }
    // small sizes: three lines above, two below
    let y = 370.0 + lookkit::scheme::SEEDS.len() as f64 * 74.0;
    for (row, small) in [false, true].into_iter().enumerate() { let mut x = 30.0;
        for px in [16u32, 20, 24, 32, 40, 48, 64] { let i = icon(small, 0.0, 0.2); let one = pixels(px, 512.0, &i);
            let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Nearest, ..Default::default() };
            m.draw_pixmap(x as i32, (y + row as f64 * 145.0) as i32, one.as_ref(), &paint, Transform::identity(), None);
            // the same pixels, larger
            let z = 128.0 / px as f32;
            m.draw_pixmap(0, 0, one.as_ref(), &paint, Transform::from_row(z, 0.0, 0.0, z, x as f32 + 68.0, (y + row as f64 * 145.0) as f32), None); x += 208.0; } }
    m.save_png(to).unwrap();
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("check") { return check(File::new(&std::env::args().nth(2).expect("usage: logo check FILE.png"))) }
    let root = PathBuf::from(std::env::args().nth(1).expect("usage: logo APP-FOLDER"));
    assert!(root.join("lookkit").is_dir(), "{} is not the app's folder", root.display());
    let mut o = Out { root, list: Vec::new() };
    android(&mut o);
    screens(&mut o);
    pages(&mut o);
    linux(&mut o);
    web(&mut o);
    share(&mut o);
    for f in &o.list { println!("{f}") }
}
