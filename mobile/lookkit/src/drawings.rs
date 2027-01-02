//! What a setting does, drawn like in a machining handbook: beads and layers in section or from above, to scale, with the measure on it.
//! One rule everywhere: what the setting changes is in the main color, all the rest is gray. The same pictures as `parts/Drawings.kt` of the
//! app, as a list of marks with color roles, so that any screen can show them. Lengths are the screen's own units (dp in the app, px on a page).
use crate::infill;
use std::f64::consts::PI;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Draw {
    Layer, FirstLayer, Walls, WallKind, Seam, TopLayers, BottomLayers, TopPattern, Ironing, InfillAmount, InfillPattern, Supports, SupportKind, SupportAngle,
    SupportPlace, SupportGap, SupportFace, Brim, Skirt, Raft, Foot, Plate, SpeedOuter, SpeedInner, SpeedInfill, SpeedFirst, SpeedTravel, HeatNozzle, HeatBed, Fan, Flow, MaxFlow,
    Pullback, Fuzzy, Vase, Order, Tower, HoleSize, Dome, Strength,
    LineWidth, Bridge, Overhang, WallOrder, Arcs, Anchor, Detour, OneWallTop, ThinWall, ExtraWall,
    Tall, Lighter, Tips,
    /// the extras of Easy, in their order: `easy::EXTRAS`
    Extra,
    /// the page Device: where the nozzle is over the plate, seen from above, and which of its fans blows
    Head, Fans,
}

/// all of them, for the screens that ask by name
pub const ALL: [Draw; 56] = [
    Draw::Head, Draw::Fans,
    Draw::Extra, Draw::Tall, Draw::Lighter, Draw::Tips,
    Draw::Layer, Draw::FirstLayer, Draw::Walls, Draw::WallKind, Draw::Seam, Draw::TopLayers, Draw::BottomLayers, Draw::TopPattern, Draw::Ironing, Draw::InfillAmount, Draw::InfillPattern, Draw::Supports,
    Draw::SupportKind, Draw::SupportAngle, Draw::SupportPlace, Draw::SupportGap, Draw::SupportFace, Draw::Brim, Draw::Skirt, Draw::Raft, Draw::Foot, Draw::Plate, Draw::SpeedOuter, Draw::SpeedInner,
    Draw::SpeedInfill, Draw::SpeedFirst, Draw::SpeedTravel, Draw::HeatNozzle, Draw::HeatBed, Draw::Fan, Draw::Flow, Draw::MaxFlow, Draw::Pullback, Draw::Fuzzy, Draw::Vase, Draw::Order, Draw::Tower,
    Draw::HoleSize, Draw::Dome, Draw::Strength, Draw::LineWidth, Draw::Bridge, Draw::Overhang, Draw::WallOrder, Draw::Arcs, Draw::Anchor, Draw::Detour, Draw::OneWallTop, Draw::ThinWall, Draw::ExtraWall,
];
pub fn by_name(name: &str) -> Option<Draw> { ALL.into_iter().find(|d| format!("{d:?}") == name) }

/// The marks as text, one in a line: F color, share, path; L color, share, width, dash, gap, path; T color, share, x, y, at, size, text; G color,
/// share, color, share, x0, y0, x1, y1, path; ( path, and ) for what is cut off at it.
pub fn told(list: &[Mark]) -> String {
    let mut o = String::new();
    tell(list, &mut o);
    o
}
fn tell(list: &[Mark], o: &mut String) {
    for m in list {
        let _ = match m {
            Mark::Fill { path, tint } => writeln!(o, "F\t{}\t{}\t{path}", tint.0, tint.1),
            Mark::Line { path, tint, width, dash } => { let (a, b) = dash.unwrap_or((0., 0.)); writeln!(o, "L\t{}\t{}\t{width}\t{a}\t{b}\t{path}", tint.0, tint.1) }
            Mark::Text { x, y, at, size, text, tint } => writeln!(o, "T\t{}\t{}\t{x}\t{y}\t{at}\t{size}\t{}", tint.0, tint.1, text.replace(['\n', '\t'], " ")),
            Mark::Shade { path, from, to, at } => writeln!(o, "G\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{path}", from.0, from.1, to.0, to.1, at[0], at[1], at[2], at[3]),
            Mark::Inside { path, marks } => { let _ = writeln!(o, "(\t{path}"); tell(marks, o); writeln!(o, ")") }
        };
    }
}

/// A color role of the scheme (`scheme.rs`) and how much of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint(pub &'static str, pub f64);

/// `path` is written as in SVG.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Fill { path: String, tint: Tint },
    Line { path: String, tint: Tint, width: f64, dash: Option<(f64, f64)> },
    /// `at`: 0 the text begins at x, 0.5 its middle, 1 it ends there; y is its middle
    Text { x: f64, y: f64, at: f64, size: f64, text: String, tint: Tint },
    /// filled from one color to another, from x0, y0 to x1, y1
    Shade { path: String, from: Tint, to: Tint, at: [f64; 4] },
    /// only what lies inside of `path`
    Inside { path: String, marks: Vec<Mark> },
}

/// What is drawn: the value of the setting, which of several kinds, and a second value the picture needs (the pattern of an amount, the amount
/// of a pattern). `text` is the value with its unit, for the large pictures.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shown<'a> {
    pub value: f64,
    pub choice: i64,
    pub second: f64,
    pub text: &'a str,
    /// one dot of the screen in the picture's units: straight edges are put between two of them. 0: one unit
    pub dot: f64,
}

/// The picture, `w` wide and `h` high. `big` ones carry their measures as numbers.
pub fn draw(what: Draw, s: Shown, w: f64, h: f64, big: bool) -> Vec<Mark> {
    // too small to show anything, or no size at all; a screen is never larger than this
    if !(w > 4. && h > 4.) { return vec![] }
    let mut p = Pen { w: w.min(2000.), h: h.min(1000.), big, dot: if s.dot > 0.05 && s.dot <= 1. { s.dot } else { 1. }, out: vec![] };
    let real = |v: f64| if v.is_finite() { v.clamp(-1e6, 1e6) } else { 0. };
    let (v, second) = (real(s.value), real(s.second));
    let n = (v.round() as i64).clamp(0, 40);
    let (c, t) = (s.choice, s.text);
    match what {
        Draw::Layer => p.layer(v, t),
        Draw::FirstLayer => p.first_layer(v, t),
        Draw::Dome => p.dome(v),
        Draw::Strength => p.strength(n, second, c, t),
        Draw::Walls => p.walls(n, t),
        Draw::WallKind => p.wall_kind(c),
        Draw::Seam => p.seam(c),
        Draw::TopLayers => p.solid(n, true, t),
        Draw::BottomLayers => p.solid(n, false, t),
        Draw::TopPattern => p.top_pattern(c),
        Draw::Ironing => p.ironing(c),
        Draw::InfillAmount => p.infill(v, second as i64, t),
        Draw::InfillPattern => p.infill(if second > 0. { second } else { 15. }, c, ""),
        Draw::Supports => p.supports(c, 1, false),
        Draw::SupportKind => p.supports(1, c, false),
        Draw::SupportPlace => p.supports(1, 1, c == 1),
        Draw::SupportAngle => p.angle(v, t),
        Draw::SupportGap => p.gap(v, t),
        Draw::SupportFace => p.face(n, t),
        Draw::Brim => p.brim(v, c, t),
        Draw::Skirt => p.skirt(n),
        Draw::Raft => p.raft(n),
        Draw::Foot => p.foot(v, t),
        Draw::Plate => p.plate_kind(c),
        Draw::SpeedOuter => p.speed(0, v, t),
        Draw::SpeedInner => p.speed(1, v, t),
        Draw::SpeedInfill => p.speed(2, v, t),
        Draw::SpeedFirst => p.speed(3, v, t),
        Draw::SpeedTravel => p.speed(4, v, t),
        Draw::HeatNozzle => p.heat(true, v, t),
        Draw::HeatBed => p.heat(false, v, t),
        Draw::Fan => p.fan(v, t),
        Draw::Flow => p.flow(v, t),
        Draw::MaxFlow => p.max_flow(v, t),
        Draw::Pullback => p.pullback(v, t),
        Draw::Fuzzy => p.fuzzy(c),
        Draw::Vase => p.vase(c),
        Draw::Order => p.order(c),
        Draw::Tower => p.tower(c),
        Draw::HoleSize => p.hole_size(v, t),
        Draw::LineWidth => p.line_width(v, t),
        Draw::Bridge => p.bridge(c),
        Draw::Overhang => p.overhang(c),
        Draw::WallOrder => p.wall_order(c),
        Draw::Arcs => p.arcs(c),
        Draw::Anchor => p.anchor(v),
        Draw::Detour => p.detour(c),
        Draw::OneWallTop => p.one_wall_top(c),
        Draw::ThinWall => p.thin_wall(c),
        Draw::ExtraWall => p.extra_wall(c),
        Draw::Tall => p.tall(c),
        Draw::Lighter => p.lighter(c),
        Draw::Tips => p.tips(c),
        Draw::Extra => p.extra(c),
        // where it is, as shares of the plate from the front left; the sizes stay as they came: outside of 0 to 1 it is not known
        Draw::Head => p.place(s.value, s.second, c),
        Draw::Fans => p.fans(v, c),
    }
    p.out
}

const HAIR: f64 = 1.;
const FINE: f64 = 1.25;
const BOLD: f64 = 1.75;
/// the gray of printed material and its outline, and both for what the setting changes
const GRAY: Tint = Tint("raised", 1.);
const RIM: Tint = Tint("ink3", 1.);
const HOT: Tint = Tint("signal", 1.);
const WARM: Tint = Tint("signal", 0.26);
const EDGE: Tint = Tint("edge", 1.);
const INK: Tint = Tint("ink", 1.);
const INK2: Tint = Tint("ink2", 1.);
const INK3: Tint = Tint("ink3", 1.);
const FIELD: Tint = Tint("field", 1.);
const LINE: Tint = Tint("line", 1.);
const WARN: Tint = Tint("warn", 1.);
/// height of the letters, and about how wide one is
const LETTER: f64 = 12.;
const WIDE: f64 = 0.55;

/// a path under construction
#[derive(Default)]
struct Path(String);
impl Path {
    fn to(mut self, x: f64, y: f64) -> Self { let _ = write!(self.0, "M{} {}", n(x), n(y)); self }
    fn by(mut self, x: f64, y: f64) -> Self { let _ = write!(self.0, "L{} {}", n(x), n(y)); self }
    fn add(&mut self, x: f64, y: f64) { let c = if self.0.is_empty() { 'M' } else { 'L' }; let _ = write!(self.0, "{c}{} {}", n(x), n(y)); }
    fn close(mut self) -> String { self.0.push('Z'); self.0 }
}
/// two decimals are finer than any screen
fn n(v: f64) -> String {
    let r = (v * 100.).round() / 100.;
    if r == 0. { "0".into() } else { r.to_string() }
}
fn outline(xy: &[f64]) -> String {
    let mut p = Path::default();
    for q in xy.chunks(2) { p.add(q[0], q[1]); }
    p.close()
}
fn rect(l: f64, t: f64, r: f64, b: f64) -> String { format!("M{} {}H{}V{}H{}Z", n(l), n(t), n(r), n(b), n(l)) }
fn round(l: f64, t: f64, w: f64, h: f64, r: f64) -> String {
    let (w, h) = (w.max(0.), h.max(0.));
    let r = r.min(w / 2.).min(h / 2.).max(0.);
    let a = |x: f64, y: f64| format!("A{} {} 0 0 1 {} {}", n(r), n(r), n(x), n(y));
    format!("M{} {}H{}{}V{}{}H{}{}V{}{}Z", n(l + r), n(t), n(l + w - r), a(l + w, t + r), n(t + h - r), a(l + w - r, t + h), n(l + r), a(l, t + h - r), n(t + r), a(l + r, t))
}
fn circle(x: f64, y: f64, r: f64) -> String { let r = r.max(0.); format!("M{} {}A{r2} {r2} 0 1 1 {} {}A{r2} {r2} 0 1 1 {} {}Z", n(x - r), n(y), n(x + r), n(y), n(x - r), n(y), r2 = n(r)) }

/// shapes for the other drawings of this library
pub mod pieces {
    pub fn rect(l: f64, t: f64, r: f64, b: f64) -> String { super::rect(l, t, r, b) }
    pub fn round(l: f64, t: f64, w: f64, h: f64, r: f64) -> String { super::round(l, t, w, h, r) }
    pub fn circle(x: f64, y: f64, r: f64) -> String { super::circle(x, y, r) }
    pub fn outline(xy: &[f64]) -> String { super::outline(xy) }
}

/// a line that goes up and down by `a` every `l`
fn wave(x0: f64, x1: f64, y: f64, a: f64, l: f64, shift: f64) -> String {
    let mut p = Path::default();
    for x in every(x0, x1 + l / 8., l / 8.) { p.add(x.min(x1), y + a * ((x.min(x1) - x0) / l * 2. * PI + shift).sin()); }
    p.0
}

/// The places from `from` on, `step` apart, as long as they lie before `to` (after it, when `step` goes down). There are never more than MOST of
/// them, and none when the step is no number or nearly nothing: a value from outside must not be able to make a drawing without an end.
fn every(from: f64, to: f64, step: f64) -> impl Iterator<Item = f64> {
    const MOST: f64 = 600.;
    let steps = (to - from) / step;
    let n = if step.abs() < 1e-3 || !steps.is_finite() { 0. } else { steps.ceil().clamp(0., MOST) };
    (0..n as usize).map(move |i| from + i as f64 * step)
}

struct Pen {
    w: f64,
    h: f64,
    big: bool,
    dot: f64,
    out: Vec<Mark>,
}

impl Pen {
    /// the nearest place between two dots of the screen
    fn even(&self, v: f64) -> f64 { (v / self.dot).round() * self.dot }
    fn fill(&mut self, path: String, tint: Tint) { self.out.push(Mark::Fill { path, tint }) }
    fn path(&mut self, path: String, tint: Tint, width: f64) { self.out.push(Mark::Line { path, tint, width: width.max(0.1), dash: None }) }
    fn dashed(&mut self, path: String, tint: Tint, width: f64) { self.out.push(Mark::Line { path, tint, width, dash: Some((4., 3.)) }) }
    fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, tint: Tint, width: f64) { self.path(format!("M{} {}L{} {}", n(x0), n(y0), n(x1), n(y1)), tint, width) }
    fn rect(&mut self, l: f64, t: f64, r: f64, b: f64, tint: Tint) { self.fill(rect(l, t, r, b), tint) }
    fn frame(&mut self, l: f64, t: f64, r: f64, b: f64, tint: Tint, width: f64) { if r > l && b > t { self.path(rect(l, t, r, b), tint, width) } }
    /// what `f` draws is cut off at `path`
    fn inside(&mut self, path: String, f: impl FnOnce(&mut Pen)) {
        let mut p = Pen { w: self.w, h: self.h, big: self.big, dot: self.dot, out: vec![] };
        f(&mut p);
        self.out.push(Mark::Inside { path, marks: p.out });
    }

    /// one line of plastic in section: flat on top and below, round at the sides
    fn bead(&mut self, cx: f64, cy: f64, bw: f64, bh: f64, on: bool) {
        let g = (bw.min(bh) * 0.03).min(HAIR);
        let p = round(cx - bw / 2. + g, cy - bh / 2. + g, bw - 2. * g, bh - 2. * g, bw.min(bh) / 2. - g);
        self.fill(p.clone(), if on { WARM } else { GRAY });
        self.path(p, if on { HOT } else { RIM }, if on { FINE } else { HAIR });
    }

    fn sized(&mut self, s: &str, x: f64, y: f64, tint: Tint, at: f64, size: f64) {
        // kept inside of the picture
        let wide = s.chars().count() as f64 * size * WIDE;
        let left = (x - wide * at).clamp(3., (self.w - wide - 3.).max(3.));
        let y = y.clamp(size * 0.7, (self.h - size * 0.7).max(size * 0.7));
        self.out.push(Mark::Text { x: left + wide * at, y, at, size, text: s.into(), tint });
    }
    fn words(&mut self, s: &str, x: f64, y: f64, tint: Tint, at: f64) { self.sized(s, x, y, tint, at, LETTER) }

    /// an arrow head at x, y pointing along dx, dy
    fn head(&mut self, x: f64, y: f64, dx: f64, dy: f64, tint: Tint, s: f64) {
        let l = dx.hypot(dy).max(1e-6);
        let (ux, uy) = (dx / l, dy / l);
        self.fill(outline(&[x, y, x - ux * s - uy * s * 0.36, y - uy * s + ux * s * 0.36, x - ux * s + uy * s * 0.36, y - uy * s - ux * s * 0.36]), tint);
    }

    /// a measure from one place to another, its number beside it. Short ones get their arrows from outside.
    fn measure(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, text: &str) {
        let s = 4.5;
        let l = (x1 - x0).hypot(y1 - y0).max(1e-6);
        let (ux, uy) = ((x1 - x0) / l, (y1 - y0) / l);
        if l > s * 3.2 {
            self.line(x0, y0, x1, y1, INK2, HAIR);
            self.head(x0, y0, -ux, -uy, INK2, s);
            self.head(x1, y1, ux, uy, INK2, s);
        } else {
            let o = s * 2.4;
            self.line(x0 - ux * o, y0 - uy * o, x0, y0, INK2, HAIR);
            self.line(x1, y1, x1 + ux * o, y1 + uy * o, INK2, HAIR);
            self.head(x0, y0, ux, uy, INK2, s);
            self.head(x1, y1, -ux, -uy, INK2, s);
        }
        if self.big && !text.is_empty() {
            let (mx, my) = ((x0 + x1) / 2., (y0 + y1) / 2.);
            if ux.abs() > uy.abs() { self.words(text, mx, my - 9., INK, 0.5) } else { self.words(text, mx + 7., my, INK, 0.) }
        }
    }

    /// the plate: a line with short strokes under it, the sign for something that does not move
    fn plate(&mut self, y: f64) { self.plate_from(y, 0., self.w) }
    fn plate_from(&mut self, y: f64, x0: f64, x1: f64) {
        self.line(x0, y, x1, y, INK2, FINE);
        let s = 6.;
        let mut p = String::new();
        for x in every(x0 + s, x1 + s, s) { let _ = write!(p, "M{} {}L{} {}", n(x), n(y + HAIR), n(x - s * 0.8), n(y + s * 0.8)); }
        self.path(p, EDGE, HAIR);
    }

    /// cut material: thin lines at 45 degrees inside a box
    fn hatch(&mut self, l: f64, t: f64, r: f64, b: f64) {
        let mut p = String::new();
        for x in every(l - (b - t), r, 5.) { let _ = write!(p, "M{} {}L{} {}", n(x), n(b), n(x + b - t), n(t)); }
        self.inside(rect(l, t, r, b), |d| d.path(p, EDGE, HAIR));
    }

    fn nozzle(&mut self, x: f64, y: f64, s: f64, on: bool) {
        let p = outline(&[x - s * 0.9, y - s * 2.2, x + s * 0.9, y - s * 2.2, x + s * 0.9, y - s * 1.1, x + s * 0.32, y, x - s * 0.32, y, x - s * 0.9, y - s * 1.1]);
        self.fill(p.clone(), if on { WARM } else { GRAY });
        self.path(p, if on { HOT } else { INK2 }, FINE);
    }

    /// the two short lines a measure reaches to
    fn marks_at(&mut self, x: f64, a: f64, b: f64) {
        self.line(x + 2., a, x + 16., a, INK2, HAIR);
        self.line(x + 2., b, x + 16., b, INK2, HAIR);
    }

    // ---- for the long list of Pro --------------------------------------------------------------------------------------------------

    /// a nozzle over its line, the width of the line measured; to scale against a nozzle of 0.4 mm
    fn line_width(&mut self, v: f64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let base = h - if big { 26. } else { 9. };
        let s = if big { h * 0.62 } else { h * 0.78 }; // a millimeter
        let (bw, bh) = ((v.clamp(0.1, 1.4) * s).min(w * 0.8), 0.2 * s);
        let x = if big { w * 0.32 } else { w / 2. };
        self.plate(base);
        self.nozzle(x, base - bh - 1.5, 0.4 * s / 0.64, false);
        self.bead(x, base - bh / 2., bw, bh, true);
        if big {
            for e in [x - bw / 2., x + bw / 2.] { self.line(e, base + 8., e, base + 20., INK2, HAIR); }
            self.measure(x - bw / 2., base + 15., x + bw / 2., base + 15., "");
            self.words(text, x + bw / 2. + 16., base + 14., INK, 0.);
        }
    }

    /// lines from one pillar to the other with nothing under them
    fn bridge(&mut self, choice: i64) {
        let (w, h, big) = (self.w, self.h, self.big);
        let base = h - if big { 12. } else { 7. };
        self.plate(base);
        let (p, top) = (w * 0.2, h * 0.40);
        for (a, b) in [(0., p), (w - p, w)] { self.rect(a, top, b, base, GRAY); self.hatch(a, top, b, base); self.frame(a, top, b, base, RIM, HAIR); }
        let lh = if big { 9. } else { 5. };
        let r = round(-lh, top - lh, w + 2. * lh, lh, lh / 2.);
        self.fill(r.clone(), WARM);
        self.path(r, HOT, FINE);
        if choice == 1 { self.line(0., top - lh * 1.8, w, top - lh * 1.8, RIM, HAIR); }
        self.dashed(format!("M{} {}H{}", n(p), n(top + 3.), n(w - p)), EDGE, HAIR);
    }

    /// layers that reach out over the ones below; `choice`: how far, in quarters of a line
    fn overhang(&mut self, choice: i64) {
        let (w, h, big) = (self.w, self.h, self.big);
        let base = h - if big { 12. } else { 7. };
        self.plate(base);
        let count = if big { 6 } else { 4 };
        let lh = (base - 6.) / count as f64;
        let lw = lh * 2.1;
        let out = lw * (0.12 + 0.22 * choice.clamp(0, 3) as f64);
        let x0 = w * if big { 0.22 } else { 0.12 };
        for i in 0..count {
            let y = base - (i as f64 + 0.5) * lh;
            let x = x0 + i as f64 * out;
            for k in 1..=2 { self.bead(x - (k as f64 - 0.5) * lw + lw, y, lw, lh, false); }
            self.bead(x + 1.5 * lw, y, lw, lh, i > 0);
        }
    }

    /// three walls seen from above with the order they are printed in; 0 from inside, 1 from outside, 2 inside, outside, inside
    fn wall_order(&mut self, choice: i64) {
        let (w, h) = (self.w, self.h);
        let lw = h * 0.2;
        let y0 = (h - lw * 3.) / 2.;
        let order = match choice { 1 => [1, 2, 3], 2 => [2, 1, 3], _ => [3, 2, 1] };
        for (i, o) in order.iter().enumerate() {
            let y = y0 + (i as f64 + 0.5) * lw;
            self.bead(w / 2., y, w * 1.4, lw, i == 0);
            self.words(&o.to_string(), if self.big { w * 0.2 } else { w / 2. }, y, if i == 0 { INK } else { INK2 }, 0.5);
        }
        if self.big { self.words("outside", w - 10., y0 - 9., INK3, 1.); }
    }

    /// the same curve from many short lines or from one arc
    fn arcs(&mut self, choice: i64) {
        let (w, h) = (self.w, self.h);
        let (r, cx, cy) = (h * 0.72, w / 2., h * 0.98);
        let count = if choice == 1 { 60 } else { 6 };
        let at: Vec<(f64, f64)> = (0..=count).map(|i| { let t = PI * (0.08 + 0.84 * i as f64 / count as f64); (cx - r * t.cos(), cy - r * t.sin()) }).collect();
        let mut p = Path::default();
        for (x, y) in &at { p.add(*x, *y); }
        self.path(p.0, HOT, BOLD);
        for (i, (x, y)) in at.iter().enumerate() { if choice != 1 || i == 0 || i == count { self.fill(circle(*x, *y, if self.big { 2.5 } else { 1.7 }), INK); } }
    }

    /// the end of an infill line that runs on along the wall
    fn anchor(&mut self, v: f64) {
        let (w, h) = (self.w, self.h);
        let (wall, lw) = (h * 0.24, h * 0.13);
        self.bead(w / 2., wall / 2. + 3., w * 1.4, wall, false);
        let (y, x) = (wall + lw / 2. + 4., w * 0.42);
        let p = Path::default().to(x - h * 0.7, h + 4.).by(x, y).by(x + w * if v <= 0. { 0. } else { 0.34 }, y).0;
        self.path(p.clone(), WARM, lw);
        self.path(p, HOT, FINE);
    }

    /// the way of the nozzle from one place of a part to another: straight over the gap, or around it inside the part
    fn detour(&mut self, choice: i64) {
        let (w, h) = (self.w, self.h);
        let a = h * 0.16;
        let l = (w - h * 1.1) / 2.;
        let r = l + h * 1.1;
        let (g, m) = (h * 0.24, (l + r) / 2.);
        let p = outline(&[l, a, m - g, a, m - g, h * 0.62, m + g, h * 0.62, m + g, a, r, a, r, h - a / 2., l, h - a / 2.]);
        self.fill(p.clone(), GRAY);
        self.path(p, RIM, HAIR);
        let (y, x0, x1, low) = (h * 0.34, l + h * 0.13, r - h * 0.13, h * 0.76);
        let way = if choice == 1 { Path::default().to(x0, y).by(x0, low).by(x1, low).by(x1, y).0 } else { Path::default().to(x0, y).by(x1, y).0 };
        self.dashed(way, HOT, FINE);
        for x in [x0, x1] { self.fill(circle(x, y, 2.), HOT); }
    }

    /// the last layer from above: with one wall its lines reach nearly to the edge
    fn one_wall_top(&mut self, choice: i64) {
        let (w, h) = (self.w, self.h);
        let a = h * 0.8;
        let (x0, y0, lw) = ((w - a) / 2., (h - a) / 2., a * 0.09);
        let count = if choice == 1 { 1 } else { 3 };
        for i in 0..count { let o = (i as f64 + 0.5) * lw; self.frame(x0 + o, y0 + o, x0 + a - o, y0 + a - o, if i == 0 { INK2 } else { RIM }, lw * 0.62); }
        let o = count as f64 * lw;
        self.inside(rect(x0 + o, y0 + o, x0 + a - o, y0 + a - o), |d| for x in every(x0 - a, x0 + a, lw * 1.5) { d.line(x, y0 + a, x + a, y0, HOT, FINE); });
    }

    /// a part thinner than two lines: left out in the middle, or printed as one
    fn thin_wall(&mut self, choice: i64) {
        let (w, h) = (self.w, self.h);
        let (t, y) = (h * 0.30, h / 2.);
        let (l, a, r, b) = (w * 0.08, y - t / 2., w * 0.92, y + t / 2.);
        self.rect(l, a, r, b, GRAY);
        if choice == 1 { self.frame(l, a, r, b, RIM, HAIR); self.bead(w / 2., y, w * 0.8, t * 0.8, true); } else { self.dashed(rect(l, a, r, b), RIM, HAIR); self.hatch(l, a, r, b); }
    }

    /// every second layer has a wall more, which holds the infill between
    fn extra_wall(&mut self, choice: i64) {
        let (w, h) = (self.w, self.h);
        let count = if self.big { 7 } else { 5 };
        let lh = h / count as f64;
        let lw = lh * 1.9;
        for i in 0..count {
            let y = h - (i as f64 + 0.5) * lh;
            let walls = if choice == 1 && i % 2 == 1 { 3 } else { 2 };
            for k in 0..walls { self.bead(5. + (k as f64 + 0.5) * lw, y, lw, lh, k == 2); }
            self.line(5. + walls as f64 * lw, y, w, y, EDGE, HAIR);
        }
    }

    // ---- section through layers ------------------------------------------------------------------------------------------------------

    /// one stack of beads, the height of one of them measured
    fn layer(&mut self, v: f64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let v = v.clamp(0.02, 1.5);
        let s = if big { h / 1.15 } else { h }; // a millimeter
        let (lh, lw) = (v * s, 0.45 * s);
        let base = h - if big { 14. } else { 9. };
        self.plate(base);
        let cols = if big && w > h * 2.55 { 3 } else { 2 };
        let left = if big { 12. } else { 6. };
        let pick = (((base - h * 0.45) / lh) as i64).max(1);
        self.inside(rect(0., 0., w, base), |d| {
            for (i, y) in every(base - lh / 2., -lh, -lh).enumerate() { for k in 0..cols { d.bead(left + (k as f64 + 0.5) * lw, y, lw, lh, i as i64 == pick); } }
        });
        let (yb, x) = (base - pick as f64 * lh, left + cols as f64 * lw);
        self.marks_at(x, yb, yb - lh);
        self.measure(x + 11., yb, x + 11., yb - lh, text);
        if big { self.steps(v, w - 12. - (base - 10.) * 0.86, 10., w - 12., base); }
    }

    /// a round surface built from steps of this height, to scale
    fn steps(&mut self, v: f64, x0: f64, y0: f64, x1: f64, y1: f64) {
        let (hh, mm) = (y1 - y0, 3.0);
        let s = hh / mm;
        let mut pts = vec![];
        for z in every(0., mm - 0.001, v) {
            let mid = (z + v / 2.).min(mm);
            let half = (hh * hh - (mid * s) * (mid * s)).max(0.).sqrt() * (x1 - x0) / hh;
            pts.push((x0 + half, y1 - z * s));
            pts.push((x0 + half, y1 - (z + v).min(mm) * s));
        }
        let mut body = Path::default().to(x0, y1);
        for (x, y) in &pts { body.add(*x, *y); }
        body.add(x0, pts.last().map_or(y0, |p| p.1));
        let body = body.close();
        self.fill(body.clone(), GRAY);
        self.inside(body.clone(), |d| for y in every(y1, y0, -v * s) { d.line(x0, y, x1, y, EDGE, HAIR); });
        self.path(body, RIM, HAIR);
        let mut o = Path::default();
        for (x, y) in &pts { o.add(*x, *y); }
        self.path(o.0, HOT, FINE);
    }

    /// Easy mode's picture of quality: the same dome in finer and coarser layers
    fn dome(&mut self, v: f64) {
        let (w, h) = (self.w, self.h);
        let v = v.clamp(0.04, 1.2);
        let base = h - 8.;
        self.plate(base);
        let r = (base - 8.).min((w / 2. - 6.) / 0.9);
        let mm = 3.2 * r / (base - 8.);
        let (s, cx, wide) = (r / mm, w / 2., (w / 2. - 6.) / r);
        let (mut left, mut right, mut top) = (Path::default(), Path::default(), base);
        for z in every(0., mm - 0.001, v) {
            let mid = z + v / 2.;
            if mid >= mm { break }
            let half = (r * r - (mid * s) * (mid * s)).sqrt() * wide;
            let (a, b) = (base - z * s, base - (z + v) * s);
            self.rect(cx - half, b, cx + half, a, GRAY);
            self.line(cx - half, a, cx + half, a, EDGE, HAIR);
            for y in [a, b] { left.add(cx - half, y); right.add(cx + half, y); }
            top = b;
        }
        left.add(cx, top);
        right.add(cx, top);
        self.path(left.0, INK, FINE);
        self.path(right.0, INK, FINE);
    }

    fn first_layer(&mut self, v: f64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let v = v.clamp(0.02, 1.);
        let s = h / 1.25;
        let base = h - if big { 16. } else { 9. };
        self.plate(base);
        let (lh, fh, lw, fw) = (0.2 * s, v * s, 0.45 * s, 0.5 * s);
        let cols = if big { 6 } else { 2 };
        let left = if big { w * 0.34 - cols as f64 * fw / 2. } else { 5. };
        for k in 0..cols { self.bead(left + (k as f64 + 0.5) * fw, base - fh / 2., fw, fh, true); }
        self.inside(rect(0., 0., w, base), |d| for y in every(base - fh - lh / 2., -lh, -lh) { for k in 0..cols { d.bead(left + (k as f64 + 0.5) * fw, y, lw, lh, false); } });
        let x = left + cols as f64 * fw;
        self.line(x + 2., base - fh, x + 16., base - fh, INK2, HAIR);
        self.measure(x + 11., base, x + 11., base - fh, text);
    }

    // ---- from above -------------------------------------------------------------------------------------------------------------------

    /// the corner of a layer: walls, and the infill they hold
    fn walls(&mut self, count: i64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let s = if big { h / 4.6 } else { h / 3.6 };
        let lw = 0.45 * s;
        let x0 = if big { w * 0.24 } else { 7. };
        let y0 = if big { 26. } else { 7. };
        let deep = count as f64 * lw;
        self.layer_of("grid", 15., [x0 + deep, y0 + deep, w, h], [x0 + deep, y0 + deep, w * 2., h * 2.], (w * 0.6, h * 0.6), s, EDGE, lw * 0.7);
        for i in 0..count {
            let o = (i as f64 + 0.5) * lw;
            let p = Path::default().to(x0 + o, h + lw).by(x0 + o, y0 + o).by(w + lw, y0 + o).0;
            self.path(p.clone(), HOT, lw - HAIR * 2.);
            self.path(p.clone(), FIELD, lw - HAIR * 2. - FINE * 2.);
            self.path(p, WARM, lw - HAIR * 2. - FINE * 2.);
        }
        if big {
            for x in [x0, x0 + deep] { self.line(x, y0 - 2., x, y0 - 16., INK2, HAIR); }
            self.measure(x0, y0 - 11., x0 + deep, y0 - 11., "");
            self.words(text, x0 + deep + 14., y0 - 12., INK, 0.);
        }
    }

    /// Infill of one layer inside of `area`, cut at its edge. `room`: where the inner walls are, `c`: the middle of the pattern, `s`: how long a mm is.
    #[allow(clippy::too_many_arguments)]
    fn layer_of(&mut self, pattern: &str, percent: f64, area: [f64; 4], room: [f64; 4], c: (f64, f64), s: f64, tint: Tint, width: f64) {
        let [l, t, r, b] = area;
        if r - l < 1. || b - t < 1. { return }
        let half = [(c.0 - l).abs().max((r - c.0).abs()) / s + 0.5, (c.1 - t).abs().max((b - c.1).abs()) / s + 0.5];
        let what = infill::layer(pattern, percent, half, [(room[0] - c.0) / s, (room[1] - c.1) / s, (room[2] - c.0) / s, (room[3] - c.1) / s]);
        self.inside(rect(l, t, r, b), |d| {
            for (lines, tint) in [(what.below, Tint(tint.0, tint.1 * 0.4)), (what.lines, tint)] {
                let mut p = String::new();
                for line in lines { for (i, [x, y]) in line.into_iter().enumerate() { let _ = write!(p, "{}{} {}", if i == 0 { 'M' } else { 'L' }, n(c.0 + x * s), n(c.1 + y * s)); } }
                if !p.is_empty() { d.path(p, tint, width); }
            }
        });
    }

    /// Easy mode's picture of strength: always the same piece of a part, seen from above and as large, with its walls and its infill as they are
    /// printed. `pattern`: which of `infill::PATTERNS`. `text`: the amount, as a small label on it. A wider place does not make it larger.
    fn strength(&mut self, count: i64, amount: f64, pattern: i64, text: &str) {
        let small = self.h < 45.;
        // from one wall to the next: whole dots. Where there is no room for a seam between them the walls are one band, as thick as they are together
        let pitch = self.even(if small { 1.4 } else { 2.2 }).max(if small { self.dot } else { 2. * self.dot });
        let (s, seam) = (pitch / infill::STEP, if pitch < 1.9 * self.dot { 0. } else { self.even(if small { 0.5 } else { 0.7 }).max(self.dot) });
        let edge = self.even(if small { 3. } else { 8. });
        let (x0, y0) = (edge, edge);
        let (x1, y1) = (self.even(if small { self.w - edge } else { (self.w - edge).min(edge + 88.) }), self.even(self.h - if small { edge } else { 4. }));
        let deep = count as f64 * pitch;
        let what = infill::PATTERNS.get(pattern.max(0) as usize).unwrap_or(&infill::PATTERNS[0]).0;
        let area = [x0 + deep - seam, y0 + deep - seam, x1 - deep + seam, y1 - deep + seam];
        let c = ((x0 + x1) / 2., (y0 + y1) / 2.);
        self.layer_of(what, amount, area, area, c, s, INK3, infill::WIDTH * s - seam);
        for i in 0..count {
            let o = i as f64 * pitch + (pitch - seam) / 2.;
            self.frame(x0 + o, y0 + o, x1 - o, y1 - o, INK, pitch - seam);
        }
        if !text.is_empty() && !small {
            let (wide, high) = (text.chars().count() as f64 * 6.2 + 7., 15.);
            let b = y1 - deep - 2.;
            self.rect(c.0 - wide / 2., b - high, c.0 + wide / 2., b, FIELD);
            self.sized(text, c.0, b - high / 2., INK, 0.5, LETTER);
        }
    }

    /// What the extras are for, each in a field of 52 x 40: a smooth side, a peg in its hole, water in a vessel, little noise, a slim column.
    fn extra(&mut self, choice: i64) {
        let k = (self.w / 52.).min(self.h / 40.);
        let (ox, oy) = ((self.w - 52. * k) / 2., (self.h - 40. * k) / 2.);
        let at = |l: &[f64]| -> Vec<f64> { l.iter().enumerate().map(|(i, v)| if i % 2 == 0 { ox + v * k } else { oy + v * k }).collect() };
        let shape = |l: &[f64]| outline(&at(l));
        let open = |l: &[f64]| { let mut p = Path::default(); for q in at(l).chunks(2) { p.add(q[0], q[1]); } p.0 };
        match choice {
            1 => {
                let block = [7., 16., 20., 16., 20., 30., 32., 30., 32., 16., 45., 16., 45., 36., 7., 36.];
                let (l, b) = (at(&[7., 16.]), at(&[45., 36.]));
                self.fill(shape(&block), GRAY);
                self.inside(shape(&block), |d| d.hatch(l[0], l[1], b[0], b[1]));
                self.path(shape(&block), INK2, FINE);
                let peg = shape(&[21.6, 4., 30.4, 4., 30.4, 28.4, 21.6, 28.4]);
                self.fill(peg.clone(), WARM);
                self.path(peg, HOT, FINE);
            }
            2 => {
                self.fill(shape(&[12., 15., 40., 15., 40., 32., 12., 32.]), WARM);
                let l = at(&[12., 15., 40., 15.]);
                self.path(wave(l[0], l[2], l[1], 1.3 * k, 9.4 * k, 0.), HOT, BOLD);
                let cup = shape(&[8.5, 6., 12., 6., 12., 31.5, 40., 31.5, 40., 6., 43.5, 6., 43.5, 35., 8.5, 35.]);
                self.fill(cup.clone(), GRAY);
                self.path(cup, INK2, FINE);
            }
            3 => {
                let c = at(&[15., 28., 19., 21.]);
                self.nozzle(c[0], c[1], 6.4 * k, false);
                for (i, r) in [9., 15.5, 22.].into_iter().enumerate() {
                    let mut p = Path::default();
                    for j in 0..=12 { let a = (f64::from(j) - 6.) / 6. * 0.8; p.add(c[2] + r * k * a.cos(), c[3] + r * k * a.sin()); }
                    if i == 0 { self.path(p.0, HOT, BOLD) } else { self.dashed(p.0, EDGE, FINE) }
                }
            }
            4 => {
                self.dashed(open(&[24., 35., 32., 5., 39., 7., 31., 35.]), EDGE, FINE);
                self.fill(shape(&[22., 4., 30., 4., 30., 35., 22., 35.]), GRAY);
                self.fill(shape(&[22., 4., 30., 4., 30., 17., 22., 17.]), WARM);
                self.path(open(&[22., 17., 22., 35., 30., 35., 30., 17.]), INK2, FINE);
                self.path(open(&[22., 17., 22., 4., 30., 4., 30., 17.]), HOT, FINE);
                let l = at(&[7., 35.5, 45., 35.5]);
                self.line(l[0], l[1], l[2], l[3], INK2, BOLD);
            }
            _ => {
                let mut side = vec![40., 5., 40., 35.];
                let rough: Vec<f64> = (0..=10).flat_map(|i| [if i % 2 == 0 { 12.5 } else { 8.5 }, 35. - 3. * f64::from(i)]).collect();
                side.extend(&rough);
                self.fill(shape(&side), GRAY);
                for i in 1..5 { let y = 5. + 6. * f64::from(i); let l = at(&[13., y, 40., y]); self.line(l[0], l[1], l[2], l[3], EDGE, HAIR); }
                self.path(open(&rough), INK3, FINE);
                let l = at(&[40., 3., 40., 37.]);
                self.line(l[0], l[1], l[2], l[3], HOT, BOLD * 1.3);
            }
        }
    }

    fn wall_kind(&mut self, choice: i64) {
        // a wedge that gets thinner than two lines
        let (w, h) = (self.w, self.h);
        let (y, a, x0, x1) = (h / 2., h * 0.36, 8., w - 8.);
        let p = outline(&[x0, y - a, x1, y - 3., x1, y + 3., x0, y + a]);
        self.fill(p.clone(), GRAY);
        self.path(p, INK2, FINE);
        let lw = a * 0.42;
        for s in [-1., 1.] {
            for i in 0..2 {
                let i = i as f64;
                if choice == 0 {
                    // even lines, a gap where they do not fit
                    let o = (i + 0.5) * lw;
                    let l = (a - o - lw * 0.4) / (a - 3.);
                    if l > 0. { self.line(x0 + 2., y + s * (a - o), x0 + (x1 - x0) * l, y + s * (a - o) * (1. - l) + s * lw * 0.2 * l, HOT, lw * 0.62); }
                } else {
                    // lines that change their width
                    let (f0, f1, e) = ((i + 0.08) / 2., (i + 0.92) / 2., 3.);
                    self.fill(outline(&[x0 + 2., y + s * a * f0, x1 - 2., y + s * e * f0, x1 - 2., y + s * e * f1, x0 + 2., y + s * a * f1]), Tint("signal", 0.75));
                }
            }
        }
    }

    fn seam(&mut self, choice: i64) {
        let (w, h) = (self.w, self.h);
        let (cy, r) = (h / 2., h * 0.33);
        let xs = if self.big { vec![w * 0.32, w * 0.68] } else { vec![w / 2.] };
        for (k, cx) in xs.into_iter().enumerate() {
            let k = k as f64;
            self.fill(circle(cx, cy, r), GRAY);
            self.path(circle(cx, cy, r), RIM, BOLD);
            self.path(circle(cx, cy, r * 0.72), EDGE, HAIR);
            let angles: Vec<f64> = match choice { 0 => vec![-50. + k * 160.], 1 | 2 | 4 => vec![-90.], _ => (0..9).map(|i| (i as f64 * 137.5 + k * 40.) % 360.).collect() };
            for a in angles { let (s, c) = a.to_radians().sin_cos(); let (x, y) = (cx + r * c, cy + r * s); self.rect(x - 3., y - 3., x + 3., y + 3., HOT); }
        }
    }

    fn solid(&mut self, count: i64, top: bool, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let s = if big { h / 2.6 } else { h / 2.0 };
        let (lh, lw) = (0.2 * s, 0.45 * s);
        let cols = if big { 7 } else { ((w - 12.) / lw) as i64 };
        let left = if big { w * 0.34 - cols as f64 * lw / 2. } else { (w - cols as f64 * lw) / 2. };
        let total = 9;
        let base = h / 2. + total as f64 * lh / 2.;
        if !top { self.plate(base + HAIR); }
        for i in 0..total {
            let y = base - (i as f64 + 0.5) * lh;
            let closed = if top { i >= total - count } else { i < count };
            for k in 0..cols { if closed || k == 0 || k == cols - 1 || k % 3 == 1 { self.bead(left + (k as f64 + 0.5) * lw, y, lw, lh, closed); } }
        }
        if big {
            let c = count.min(total) as f64;
            let x = left + cols as f64 * lw;
            let (a, b) = if top { (base - total as f64 * lh, base - (total as f64 - c) * lh) } else { (base - c * lh, base) };
            self.marks_at(x, a, b);
            self.measure(x + 11., b, x + 11., a, text);
        }
    }

    fn top_pattern(&mut self, choice: i64) {
        let (w, h) = (self.w, self.h);
        let (x0, y0, y1, step) = (8., 8., h - 8., 5.);
        let x1 = if self.big { (w - x0).min(x0 + h * 1.8) } else { w - x0 };
        self.frame(x0, y0, x1, y1, INK2, BOLD);
        self.inside(rect(x0, y0, x1, y1), |d| match choice {
            1 => for o in every(step, h, step) { d.frame(x0 + o, y0 + o, x1 - o, y1 - o, HOT, FINE); },
            2 => {
                let (cx, cy) = ((x0 + x1) / 2., (y0 + y1) / 2.);
                let mut p = Path::default().to(cx, cy);
                for a in every(0., 60., 0.15) { let r = a * step / std::f64::consts::TAU; p.add(cx + r * a.cos(), cy + r * a.sin()); }
                d.path(p.0, HOT, FINE);
            }
            _ => for (i, x) in every(x0 - h, x1 + h, step * 1.4).enumerate() { d.line(x, y1, x + (y1 - y0), y0, if choice == 0 || i % 2 == 0 { HOT } else { Tint("signal", 0.6) }, FINE); },
        });
    }

    fn ironing(&mut self, choice: i64) {
        let (w, h) = (self.w, self.h);
        let lh = h * 0.13;
        let lw = lh * 2.1;
        let base = h - 7.;
        for i in 0..3 { for k in 0..(w / lw) as i64 + 1 { self.bead((k as f64 + 0.5) * lw - lw * 0.2, base - (i as f64 + 0.5) * lh, lw, lh, false); } }
        let (y, nx) = (base - 3. * lh, w * 0.62);
        if choice > 0 {
            self.rect(0., y - FINE * 1.2, nx, y + FINE, HOT);
            self.nozzle(nx, y - FINE, h * 0.17, false);
            self.head(8., y - 9., -1., 0., INK2, 5.);
            self.line(8., y - 9., nx * 0.6, y - 9., INK2, HAIR);
        } else { self.nozzle(nx, y - lh, h * 0.17, false); }
    }

    /// The infill from above, behind two walls. `kind`: which of `infill::PATTERNS`.
    fn infill(&mut self, amount: f64, kind: i64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let x0 = if big { 10. } else if h < 40. { 4. } else { 6. };
        let (y0, y1) = (x0, h - x0);
        let x1 = if big { (w * 0.72).min(x0 + h * 2.) } else { w - x0 };
        // a small one shows 16 mm of the part, enough to know a pattern by; a large one shows more, and never so that a line gets thinner than a hair
        let s = if big { 4.4 } else { ((y1 - y0) / 16.).clamp(1.6, 2.8) };
        let wall = self.even(2. * infill::STEP * s);
        let area = [x0 + wall, y0 + wall, x1 - wall, y1 - wall];
        let what = infill::PATTERNS.get(kind.max(0) as usize).unwrap_or(&infill::PATTERNS[0]).0;
        self.layer_of(what, amount.clamp(0., 100.), area, area, ((x0 + x1) / 2., (y0 + y1) / 2.), s, HOT, (infill::WIDTH * s).max(HAIR));
        self.frame(x0 + wall / 2., y0 + wall / 2., x1 - wall / 2., y1 - wall / 2., INK2, wall);
        if big && !text.is_empty() { self.sized(text, x1 + 16., y0 + 12., INK, 0., LETTER * 2.); self.words("of the inside", x1 + 16., y0 + 40., INK3, 0.); }
    }

    // ---- supports -------------------------------------------------------------------------------------------------------------------------

    /// a part with an arm. on: 0 without, 1 with supports; kind: 0 straight, 1 tree
    fn supports(&mut self, on: i64, kind: i64, plate_only: bool) {
        let (w, h) = (self.w, self.h);
        let base = h - 9.;
        self.plate(base);
        let u = (h / 60.).min(w / 76.);
        let x = |v: f64| w / 2. - 34. * u + v * u;
        let y = |v: f64| base - v * u;
        let p = outline(&[x(4.), y(0.), x(24.), y(0.), x(24.), y(14.), x(17.), y(14.), x(17.), y(33.), x(64.), y(33.), x(64.), y(44.), x(4.), y(44.)]);
        if on > 0 {
            if kind == 0 {
                for k in every(27., 64., 4.6) { self.line(x(k), y(0.), x(k), y(32.), HOT, FINE); }
                if !plate_only { self.line(x(20.5), y(14.), x(20.5), y(32.), HOT, FINE); }
                self.line(x(if plate_only { 25. } else { 18. }), y(32.), x(64.), y(32.), HOT, BOLD);
            } else {
                let t = [(46., 0., 46., 14.), (46., 13., 35., 31.5), (46., 13., 57., 31.5), (46., 13., 46., 31.5), (40.5, 22., 28., 31.5), (51.5, 22., 63., 31.5)];
                let t: String = t.iter().map(|&(a, b, c, d)| format!("M{} {}L{} {}", n(x(a)), n(y(b)), n(x(c)), n(y(d)))).collect();
                self.path(t, HOT, BOLD * 1.3);
                if !plate_only { self.line(x(20.5), y(14.), x(20.5), y(32.), HOT, BOLD); }
            }
        }
        self.fill(p.clone(), GRAY);
        self.path(p, INK2, FINE);
        if on == 0 { for k in [30., 42., 54.] { self.line(x(k), y(30.), x(k), y(20.), WARN, FINE); self.head(x(k), y(17.), 0., 1., WARN, 5.); } }
    }

    /// Two branches under a flat part: with a wide, closed top, or with a thin point.
    fn tips(&mut self, thin: i64) {
        let (w, h) = (self.w, self.h);
        let base = h - 9.;
        self.plate(base);
        let (under, r) = (h * 0.3, h * 0.075);
        let half = (w * 0.36).min(h * 0.9);
        for cx in [w / 2. - half * 0.5, w / 2. + half * 0.5] {
            if thin > 0 {
                self.fill(outline(&[cx - r, base, cx - r, h * 0.56, cx - r * 0.25, under, cx + r * 0.25, under, cx + r, h * 0.56, cx + r, base]), HOT);
            } else {
                self.fill(outline(&[cx - r, base, cx - r, h * 0.5, cx - r * 2.6, h * 0.42, cx - r * 2.6, under + 1.5, cx + r * 2.6, under + 1.5, cx + r * 2.6, h * 0.42, cx + r, h * 0.5, cx + r, base]), HOT);
            }
        }
        let p = outline(&[w / 2. - half, h * 0.12, w / 2. + half, h * 0.12, w / 2. + half, under, w / 2. - half, under]);
        self.fill(p.clone(), GRAY);
        self.path(p, INK2, FINE);
    }

    fn angle(&mut self, v: f64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let base = h - 9.;
        self.plate(base);
        let x0 = if big { w * 0.3 } else { 11. };
        let y0 = base - if big { 14. } else { 6. };
        let len = y0 - 8.;
        let a = v.clamp(0., 89.).to_radians();
        // the part grows outward along this line; flatter than it needs support
        let ex = (x0 + len / a.tan().max(0.2)).min(w - 12.);
        let ey = y0 - (ex - x0) * a.tan();
        let back = x0 - if big { 40. } else { 6. };
        self.fill(outline(&[back, y0, x0, y0, ex, ey, back, ey]), GRAY);
        self.line(x0, y0, ex, ey, HOT, BOLD);
        self.dashed(format!("M{} {}H{}", n(x0), n(y0), n(x0 + len * 1.15)), INK2, HAIR);
        let r = len * 0.52;
        self.path(format!("M{} {}A{r2} {r2} 0 0 0 {} {}", n(x0 + r), n(y0), n(x0 + r * a.cos()), n(y0 - r * a.sin()), r2 = n(r)), INK2, HAIR);
        if big { self.words(text, x0 + (r + 18.) * (a / 2.).cos(), y0 - (r + 14.) * (a / 2.).sin(), INK, 0.5); }
    }

    fn gap(&mut self, v: f64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let s = h / 1.5;
        let (lh, lw, mid, g) = (0.2 * s, 0.45 * s, h * 0.52, v.clamp(0., 1.) * s);
        let cols = if big { 6 } else { (((w - 26.) / lw) as i64).max(2) };
        let left = if big { w * 0.34 - cols as f64 * lw / 2. } else { 5. };
        for i in 0..6 {
            for k in 0..cols {
                let x = left + (k as f64 + 0.5) * lw;
                self.bead(x, mid - g / 2. - (i as f64 + 0.5) * lh, lw, lh, false);
                if i == 0 || k % 2 == 0 { self.bead(x, mid + g / 2. + (i as f64 + 0.5) * lh, lw, lh, true); }
            }
        }
        let x = left + cols as f64 * lw;
        self.marks_at(x, mid - g / 2., mid + g / 2.);
        self.measure(x + 11., mid + g / 2., x + 11., mid - g / 2., text);
    }

    fn face(&mut self, count: i64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let lh = h * 0.1;
        let lw = lh * 2.2;
        let cols = if big { 7 } else { ((w - 8.) / lw) as i64 };
        let left = if big { w * 0.34 - cols as f64 * lw / 2. } else { (w - cols as f64 * lw) / 2. };
        let y0 = h * 0.38;
        for i in 0..3 { for k in 0..cols { self.bead(left + (k as f64 + 0.5) * lw, y0 - (i as f64 + 0.5) * lh, lw, lh, false); } }
        for i in 0..8 { for k in 0..cols { if i < count || k % 3 == 0 { self.bead(left + (k as f64 + 0.5) * lw, y0 + lh * 0.5 + (i as f64 + 0.5) * lh, lw, lh, i < count); } } }
        if big { let x = left + cols as f64 * lw; self.measure(x + 11., y0 + lh * 0.5 + count as f64 * lh, x + 11., y0 + lh * 0.5, text); }
    }

    // ---- on the plate ------------------------------------------------------------------------------------------------------------------------

    fn brim(&mut self, v: f64, choice: i64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let base = h - if big { 30. } else { 11. };
        self.plate(base);
        let u = if big { h / 26. } else { h / 18. };
        let pw = 9. * u;
        let x0 = if big { w * 0.36 } else { w / 2. } - pw / 2.;
        let b = v.clamp(0., 40.) * u;
        self.rect(x0, 6., x0 + pw, base, GRAY);
        self.frame(x0, 6., x0 + pw, base, INK2, FINE);
        if choice > 0 {
            self.rect(x0 - b, base - 3., x0, base, HOT);
            self.rect(x0 + pw, base - 3., x0 + pw + b, base, HOT);
            if big {
                for x in [x0 + pw + b, x0 + pw] { self.line(x, base + 4., x, base + 20., INK2, HAIR); }
                self.measure(x0 + pw, base + 16., x0 + pw + b, base + 16., "");
                self.words(text, x0 + pw + b + 10., base + 16., INK, 0.);
            }
        }
    }

    fn skirt(&mut self, count: i64) {
        let (cx, cy, a) = (self.w / 2., self.h / 2., self.h * 0.17);
        self.rect(cx - a, cy - a, cx + a, cy + a, GRAY);
        self.frame(cx - a, cy - a, cx + a, cy + a, INK2, FINE);
        for i in 0..count { let o = a + 7. + i as f64 * 3.4; self.path(round(cx - o, cy - o, 2. * o, 2. * o, 3.), HOT, FINE); }
    }

    fn raft(&mut self, count: i64) {
        let (w, h) = (self.w, self.h);
        let base = h - 9.;
        self.plate(base);
        let (lh, x0, x1) = (4.5, w * 0.2, w * 0.8);
        for i in 0..count { let y = base - (i as f64 + 0.5) * lh; let (a, b) = (y - lh / 2. + HAIR, y + lh / 2. - HAIR); self.rect(x0 - 6., a, x1 + 6., b, WARM); self.frame(x0 - 6., a, x1 + 6., b, HOT, HAIR); }
        let t = (base - count as f64 * lh - if count > 0 { 2. } else { 0. }).max(9.);
        self.rect(x0, 8., x1, t, GRAY);
        self.frame(x0, 8., x1, t, INK2, FINE);
    }

    fn foot(&mut self, v: f64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let s = h / 1.7;
        let base = h - if big { 18. } else { 9. };
        self.plate(base);
        let (lh, x0, off) = (0.2 * s, if big { w * 0.3 } else { w * 0.34 }, v.clamp(0., 1.) * s);
        // the first layer spreads; the yellow line is where it ends after the correction
        for (i, y) in every(base, -lh, -lh).enumerate() {
            let grow = if i == 0 { 0.14 * s } else { 0. };
            self.rect(x0 - grow, y - lh + HAIR, w, y, GRAY);
            self.line(x0 - grow, y - lh, x0 - grow, y, RIM, FINE);
            self.line(x0 - grow, y - lh, w, y - lh, EDGE, HAIR);
        }
        self.rect(x0 + off - FINE, base - lh, x0 + off + FINE, base, HOT);
        self.dashed(format!("M{} 0V{}", n(x0), n(base)), INK2, HAIR);
        if big {
            self.line(x0 + off, base - lh, x0 + off, base - lh * 2.4, INK2, HAIR);
            self.measure(x0, base - lh * 1.9, x0 + off, base - lh * 1.9, "");
            let x = x0 + off + 16.;
            self.rect(x - 3., base - lh * 1.9 - 8., x + text.chars().count() as f64 * LETTER * WIDE + 3., base - lh * 1.9 + 8., FIELD);
            self.words(text, x, base - lh * 1.9, INK, 0.);
        }
    }

    fn plate_kind(&mut self, choice: i64) {
        let (w, h) = (self.w, self.h);
        let (y0, y1, k, x0) = (h * 0.3, h * 0.76, h * 0.28, 8.);
        let x1 = if self.big { (w - 8.).min(h * 2.) } else { w - 8. };
        let p = outline(&[x0 + k, y0, x1 - k, y0, x1, y1, x0, y1]);
        self.fill(p.clone(), GRAY);
        self.inside(p.clone(), |d| match choice {
            0 => {
                // rough
                let mut dots = String::new();
                for (j, y) in every(y0, y1, 4.).enumerate() { for x in every(x0 + (j % 2) as f64 * 3., x1, 6.) { dots += &circle(x, y, 0.9); } }
                d.fill(dots, HOT);
            }
            1 => for x in every(x0 - h, x1, 26.) { d.line(x, y1, x + h * 0.4, y0, Tint("signal", 0.5), 5.); },
            _ => {}
        });
        self.path(p, INK2, FINE);
        self.rect(x0, y1, x1, y1 + 3., EDGE);
    }

    // ---- speed, heat, flow ----------------------------------------------------------------------------------------------------------------------

    /// which line is meant, and an arrow as long as it is fast
    fn speed(&mut self, which: i64, v: f64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let (x0, y0, y1) = (8., 8., h - 8.);
        let x1 = if big { (w * 0.62).min(h * 2.) } else { w - 8. };
        let lw = if big { 5. } else { 3.6 };
        if which == 3 {
            // the first layer: from the side
            let base = h - 9.;
            self.plate(base);
            self.rect(x0 + 3., 8., x1 - 3., base, GRAY);
            self.frame(x0 + 3., 8., x1 - 3., base, EDGE, HAIR);
            self.rect(x0 + 3., base - 4., x1 - 3., base, HOT);
        } else if which == 4 {
            for (l, r) in [(x0, x0 + h * 0.3), (x1 - h * 0.3, x1)] { self.rect(l, y0 + h * 0.2, r, y1, GRAY); self.frame(l, y0 + h * 0.2, r, y1, RIM, HAIR); }
            self.dashed(format!("M{} {}H{}", n(x0 + h * 0.3), n(y0 + h * 0.12), n(x1 - h * 0.3 - 4.)), HOT, FINE);
            self.head(x1 - h * 0.3, y0 + h * 0.12, 1., 0., HOT, 5.);
        } else {
            for i in 0..3 { let o = (i as f64 + 0.5) * lw; let on = if which == 0 { i == 0 } else { which == 1 && i > 0 }; self.frame(x0 + o, y0 + o, x1 - o, y1 - o, if on { HOT } else { EDGE }, lw * 0.62); }
            let o = 3.2 * lw;
            self.inside(rect(x0 + o, y0 + o, x1 - o, y1 - o), |d| for x in every(x0 - h, x1, lw * 3.4) { d.line(x, y1, x + h, y1 - h, if which == 2 { HOT } else { EDGE }, lw * 0.62); });
        }
        if big {
            let ax = x1 + 22.;
            let full = w - 18. - ax;
            let (l, y) = ((v / 500.).clamp(0.06, 1.) * full, h * 0.62);
            self.line(ax, y, ax + full, y, LINE, 4.);
            self.line(ax, y, ax + l, y, HOT, 4.);
            self.head(ax + l + 3., y, 1., 0., HOT, 10.);
            self.words(text, ax, y - 18., INK, 0.);
        }
    }

    fn heat(&mut self, nozzle: bool, v: f64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let cx = if big { w * 0.26 } else { w / 2. };
        let base = h - 10.;
        if nozzle {
            self.nozzle(cx, base - 8., h * 0.3, true);
            self.line(cx, base - 8., cx, base, HOT, BOLD);
            self.plate(base);
        } else {
            self.plate_from(base - 6., if big { w * 0.06 } else { 6. }, if big { w * 0.46 } else { w - 6. });
            for i in -1..=1 {
                let x = cx + i as f64 * h * 0.26;
                self.path(format!("M{} {}C{} {} {} {} {} {}", n(x), n(base - 14.), n(x - 6.), n(base - h * 0.34), n(x + 6.), n(base - h * 0.46), n(x), n(base - h * 0.66)), HOT, BOLD);
            }
        }
        if big {
            // where the value lies in what the material allows
            let (ax, bx, y) = (w * 0.52, w - 18., h * 0.66);
            let (lo, hi) = if nozzle { (180., 300.) } else { (0., 120.) };
            self.line(ax, y, bx, y, EDGE, FINE);
            for i in 0..=6 {
                let x = ax + (bx - ax) * i as f64 / 6.;
                self.line(x, y, x, y - if i % 3 == 0 { 9. } else { 5. }, INK3, HAIR);
                if i % 3 == 0 { self.words(&format!("{:.0}", lo + (hi - lo) * i as f64 / 6.), x, y + 11., INK3, 0.5); }
            }
            let x = ax + (bx - ax) * ((v - lo) / (hi - lo)).clamp(0., 1.);
            self.line(x, y - 16., x, y + 2., HOT, BOLD);
            self.words(text, x, y - 26., INK, 0.5);
        }
    }

    /// The plate from above, its front below. `homed`: 1 X, 2 Y, 3 both. Nothing is said about what nobody knows: no nozzle without a place, and the
    /// edge of the plate is dashed as long as the printer has not found its zero.
    fn place(&mut self, x: f64, y: f64, homed: i64) {
        let (w, h) = (self.w, self.h); let side = (h - 14.).min(w - 14.).max(4.); let (l, t) = ((w - side) / 2., (h - side) / 2. - 2.);
        self.rect(l, t, l + side, t + side, Tint("field", 1.));
        for i in 1..4 { let k = side * i as f64 / 4.; self.line(l + k, t, l + k, t + side, EDGE, HAIR); self.line(l, t + k, l + side, t + k, EDGE, HAIR); }
        let edge = rect(l, t, l + side, t + side); if homed & 3 == 3 { self.path(edge, INK2, FINE) } else { self.dashed(edge, RIM, FINE) }
        // the front: a handle
        self.line(l + side * 0.38, t + side + 4., l + side * 0.62, t + side + 4., INK2, BOLD);
        let known = |v: f64, bit: i64| (v.is_finite() && (0. ..=1.).contains(&v) && homed & bit != 0).then_some(v);
        let (x, y) = (known(x, 1).map(|v| l + v * side), known(y, 2).map(|v| t + side - v * side));
        if let Some(x) = x { self.line(x, t, x, t + side, HOT, HAIR) }
        if let Some(y) = y { self.line(l, y, l + side, y, HOT, HAIR) }
        if let (Some(x), Some(y)) = (x, y) { let r = (side * 0.075).max(3.); self.fill(circle(x, y, r), WARM); self.path(circle(x, y, r), HOT, BOLD); self.fill(circle(x, y, r * 0.3), HOT) }
    }

    /// Three fans that are told apart by where they are and where they blow: 0 at the nozzle, onto the print; 1 at the side, across the plate; 2 out of the
    /// housing. More air, more arrows; none when it is off.
    fn fans(&mut self, v: f64, which: i64) {
        let (w, h) = (self.w, self.h); let base = h - 9.; let blows = if v <= 0. { 0 } else { ((v / 34.).ceil() as i64).clamp(1, 3) }; let cx = w / 2.; let r = h * 0.15;
        let air = if blows > 0 { HOT } else { INK2 };
        let wheel = |d: &mut Self, x: f64, y: f64| {
            d.fill(circle(x, y, r), if blows > 0 { WARM } else { GRAY }); d.path(circle(x, y, r), air, FINE);
            let mut p = String::new(); for i in 0..4 { let a = (i as f64 * 90. + 20.).to_radians(); let _ = write!(p, "M{} {}L{} {}", n(x), n(y), n(x + r * 0.72 * a.cos()), n(y + r * 0.72 * a.sin())); } d.path(p, air, FINE);
        };
        if which == 2 {
            // the housing, and what goes out of it
            let (l, t, right) = (cx - h * 0.42, h * 0.14, cx + h * 0.3);
            self.rect(l, t, right, base, Tint("field", 1.)); self.frame(l, t, right, base, INK2, FINE); self.plate_from(base, l, right);
            self.rect(cx - h * 0.2, base - h * 0.16, cx + h * 0.04, base, GRAY); self.frame(cx - h * 0.2, base - h * 0.16, cx + h * 0.04, base, RIM, HAIR);
            let y = t + r * 1.7; wheel(self, right, y);
            for i in 0..blows { let (y, x) = (y + (i - (blows - 1) / 2) as f64 * r * 0.85, right + r * 1.35); self.line(x, y, x + h * 0.2, y, HOT, FINE); self.head(x + h * 0.24, y, 1., 0., HOT, 4.); }
            return
        }
        self.plate(base); let top = base - h * 0.2; self.rect(cx - h * 0.26, top, cx + h * 0.26, base, GRAY); self.frame(cx - h * 0.26, top, cx + h * 0.26, base, RIM, HAIR);
        self.nozzle(cx, top - 2., h * 0.15, false);
        if which == 1 {
            let (x, y) = (cx - h * 0.62, top + h * 0.02); wheel(self, x, y);
            for i in 0..blows { let (y, x) = (y + (i - (blows - 1) / 2) as f64 * r * 0.75, x + r * 1.35); self.line(x, y, x + h * 0.13, y, HOT, FINE); self.head(x + h * 0.17, y, 1., 0., HOT, 4.); }
        } else {
            let (x, y) = (cx + h * 0.36, top - h * 0.38); wheel(self, x, y);
            for i in 0..blows { let k = i as f64 * r * 0.7; let (x0, y0) = (x - r * 0.9 + k * 0.5, y + r * 1.05 + k * 0.35); self.line(x0, y0, x0 - h * 0.1, y0 + h * 0.11, HOT, FINE); self.head(x0 - h * 0.13, y0 + h * 0.143, -0.67, 0.74, HOT, 4.); }
        }
    }

    fn fan(&mut self, v: f64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let cx = if big { w * 0.3 } else { w / 2. };
        let (base, lh) = (h - 9., 4.);
        self.plate(base);
        for i in 0..3 { let (a, b) = (base - (i + 1) as f64 * lh + HAIR, base - i as f64 * lh - HAIR); self.rect(cx - h * 0.36, a, cx + h * 0.36, b, GRAY); self.frame(cx - h * 0.36, a, cx + h * 0.36, b, EDGE, HAIR); }
        self.nozzle(cx, base - 3. * lh - 2., h * 0.2, false);
        for s in [-1., 1.] {
            for i in 0..((v / 20.).round() as i64).clamp(0, 5) {
                let y = base - 3. * lh - 2. - i as f64 * h * 0.075;
                let (x, e) = (cx + s * h * 0.24, cx + s * h * 0.46);
                self.line(e, y - h * 0.05, x + s * 3., y, HOT, FINE);
                self.head(x, y + 1., -s, 0.22, HOT, 4.);
            }
        }
        if big { self.sized(text, w * 0.6, h * 0.36 + 12., INK, 0., LETTER * 2.); }
    }

    fn flow(&mut self, v: f64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let (lh, cy) = (h * 0.24, h * 0.55);
        let count = if big { 5 } else { 3 };
        let pitch = lh * 2.15;
        let left = if big { w * 0.34 } else { w / 2. } - count as f64 * pitch / 2.;
        for k in 0..count {
            let x = left + (k as f64 + 0.5) * pitch;
            self.path(round(x - pitch / 2., cy - lh / 2., pitch, lh, lh / 2.), EDGE, HAIR);
            self.bead(x, cy, pitch * (0.80 + (v.clamp(0.5, 1.5) - 0.9) * 1.6), lh, true);
        }
        self.plate(cy + lh / 2. + HAIR);
        if big { self.sized(text, w * 0.68, h * 0.36 + 12., INK, 0., LETTER * 2.); }
    }

    fn max_flow(&mut self, v: f64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let cx = if big { w * 0.26 } else { w * 0.4 };
        let base = h - 9.;
        self.nozzle(cx, base - h * 0.28, h * 0.24, false);
        let a = (5. * v.max(0.).cbrt()).min(h * 0.4);
        let (x, y, k) = (cx + h * 0.42, base - a, a * 0.36);
        self.rect(x, y, x + a, y + a, WARM);
        self.frame(x, y, x + a, y + a, HOT, FINE);
        let p = Path::default().to(x, y).by(x + k, y - k).by(x + a + k, y - k).by(x + a + k, y + a - k).by(x + a, y + a).to(x + a, y).by(x + a + k, y - k).0;
        self.path(p, HOT, FINE);
        self.line(cx, base - h * 0.28, cx, base, HOT, BOLD);
        if big { self.sized(text, w * 0.6, h * 0.36 + 12., INK, 0., LETTER * 1.7); }
    }

    fn pullback(&mut self, v: f64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let cx = if big { w * 0.3 } else { w * 0.42 };
        let (s, tip) = (h * 0.34, h - 10.);
        self.nozzle(cx, tip, s, false);
        let (fw, up) = (s * 0.42, (v / 2.).clamp(0.05, 1.) * s * 1.3);
        let low = tip - s * 0.35;
        self.rect(cx - fw / 2., 0., cx + fw / 2., low - up, Tint("signal", 0.8));
        self.dashed(format!("M{} {}H{}", n(cx - fw), n(low), n(cx + fw)), INK2, HAIR);
        let x = cx + s * 1.15;
        for y in [low, low - up] { self.line(cx + fw, y, x + 5., y, INK2, HAIR); }
        self.measure(x, low, x, low - up, text);
    }

    // ---- special ways ---------------------------------------------------------------------------------------------------------------------------------

    fn fuzzy(&mut self, choice: i64) {
        let (cx, cy, a) = (self.w / 2., self.h / 2., self.h * 0.32);
        let b = if self.big { self.h * 0.75 } else { a };
        self.rect(cx - b, cy - a, cx + b, cy + a, GRAY);
        if choice == 0 { return self.frame(cx - b, cy - a, cx + b, cy + a, INK2, BOLD) }
        let (mut p, mut i) = (Path::default(), 0i64);
        let mut go = |x: f64, y: f64, nx: f64, ny: f64| { let k = if i % 2 == 0 { 2.6 } else { -1.2 } * (0.6 + ((i * 7) % 5) as f64 * 0.18); p.add(x + nx * k, y + ny * k); i += 1; };
        let st = 4.;
        for t in every(-b, b, st) { go(cx + t, cy - a, 0., -1.); }
        for t in every(-a, a, st) { go(cx + b, cy + t, 1., 0.); }
        for t in every(b, -b, -st) { go(cx + t, cy + a, 0., 1.); }
        for t in every(a, -a, -st) { go(cx - b, cy + t, -1., 0.); }
        self.path(p.close(), HOT, FINE);
    }

    fn vase(&mut self, choice: i64) {
        let (w, h) = (self.w, self.h);
        let (base, top, cx) = (h - 9., 8., w / 2.);
        self.plate(base);
        let half = |t: f64| h * (0.19 + 0.13 * ((t * 1.25 + 0.05) * PI).sin().max(-0.3));
        let mut p = Path::default();
        for i in 0..=24 { let t = i as f64 / 24.; p.add(cx - half(t), base - t * (base - top)); }
        for i in (0..=24).rev() { let t = i as f64 / 24.; p.add(cx + half(t), base - t * (base - top)); }
        let p = p.close();
        self.fill(p.clone(), GRAY);
        self.path(p.clone(), INK2, FINE);
        self.inside(p, |d| for y in every(base + 5.5, top - 5.5, -5.5) { if choice > 0 { d.line(0., y, w, y - 5.5, HOT, FINE) } else { d.line(0., y, w, y, EDGE, HAIR) } });
    }

    fn order(&mut self, choice: i64) {
        let (w, h) = (self.w, self.h);
        let base = h - 9.;
        self.plate(base);
        let (bw, lh) = (w * 0.26, (base - 10.) / 6.);
        for (k, x) in [w * 0.14, w * 0.6].into_iter().enumerate() {
            for i in 0..6 {
                let done = if choice == 0 { i < 3 || (i == 3 && k == 0) } else { k == 0 || i < 2 };
                let now = if choice == 0 { i == 3 && k == 0 } else { k == 1 && i == 1 };
                let (a, b) = (base - (i + 1) as f64 * lh + HAIR, base - i as f64 * lh - HAIR);
                self.rect(x, a, x + bw, b, if now { HOT } else if done { GRAY } else { FIELD });
                self.frame(x, a, x + bw, b, if now { HOT } else if done { RIM } else { LINE }, HAIR);
            }
        }
    }

    /// A part cut open from the side: walls, a closed top, and the cubes of the infill, which stand on a corner. 1: dense near walls and top,
    /// 2: only under the top. Further inside every second line is missing.
    fn lighter(&mut self, choice: i64) {
        let (w, h) = (self.w, self.h);
        let (l, t, r, b) = (6., 6., w - 6., h - 6.);
        let (wall, zone, g) = (self.even(3.).max(2.), h * 0.25, h * 0.15);
        let (x0, y0, x1) = (l + wall, t + wall, r - wall);
        // cut along the direction of one family of lines: one way every line, the other way the two that are left, at a right angle to it
        let (one, two) = ((0.5f64).sqrt(), 2f64.sqrt());
        let lines = |d: &mut Pen, from: f64| {
            let (mut p, tall) = (String::new(), b - t);
            for x in every(x0 + from * g - tall * 2. - (tall * 2.) % (2. * g), x1 + tall, 2. * g) { let _ = write!(p, "M{} {}L{} {}", n(x), n(b), n(x + tall * one), n(t)); }
            for x in every(x0 + from * 2. * g - (tall * 2.) % (4. * g), x1 + tall * two + 4. * g, 4. * g) { let _ = write!(p, "M{} {}L{} {}", n(x), n(b), n(x - tall * two), n(t)); }
            d.path(p, HOT, FINE);
        };
        self.inside(rect(x0, y0, x1, b), |d| lines(d, 0.));
        let dense = match choice { 1 => [rect(x0, y0, x1, y0 + zone), rect(x0, y0 + zone, x0 + zone, b), rect(x1 - zone, y0 + zone, x1, b)].concat(), 2 => rect(x0, y0, x1, y0 + zone), _ => rect(x0, y0, x1, b) };
        self.inside(dense, |d| lines(d, 1.));
        for (a, c, e, f) in [(l, t, r, t + wall), (l, t, l + wall, b), (r - wall, t, r, b)] { self.rect(a, c, e, f, INK2); }
    }

    /// A wide part and a thin one of the same height: the warmer a layer, the slower it is printed. 1: from a height on, 2: where a part is
    /// thin for its height.
    fn tall(&mut self, choice: i64) {
        let (w, h) = (self.w, self.h);
        let (base, top) = (h - 9., 7.);
        self.plate(base);
        let (count, lh) = (12, (base - top) / 12.);
        let mid = w / 2.;
        for (l, r, thin) in [(mid - h * 0.72, mid + h * 0.08, false), (mid + h * 0.42, mid + h * 0.6, true)] {
            self.rect(l, top, r, base, GRAY);
            for i in 0..count {
                let slow = match choice { 1 => (i as f64 - 4.) / 7., 2 if thin => (i as f64 - 3.) / 8., _ => 0. };
                if slow > 0. { self.rect(l, base - (i + 1) as f64 * lh, r, base - i as f64 * lh, Tint("signal", 0.15 + 0.85 * slow.min(1.))); }
            }
            self.frame(l, top, r, base, INK2, FINE);
        }
        if choice == 1 { self.dashed(format!("M{} {}H{}", n(mid - h * 0.9), n(base - 5. * lh), n(mid + h * 0.8)), INK2, HAIR); }
    }

    fn tower(&mut self, choice: i64) {
        let (w, h) = (self.w, self.h);
        let base = h - 9.;
        self.plate(base);
        self.rect(w * 0.14, 10., w * 0.52, base, GRAY);
        self.frame(w * 0.14, 10., w * 0.52, base, INK2, FINE);
        let lh = (base - 10.) / 6.;
        if choice > 0 { for i in 0..6 { let (a, b) = (base - (i + 1) as f64 * lh + HAIR, base - i as f64 * lh - HAIR); self.rect(w * 0.68, a, w * 0.86, b, if i % 2 == 0 { HOT } else { WARM }); self.frame(w * 0.68, a, w * 0.86, b, HOT, HAIR); } }
    }

    fn hole_size(&mut self, v: f64, text: &str) {
        let (w, h, big) = (self.w, self.h, self.big);
        let cx = if big { w * 0.3 } else { w / 2. };
        let (cy, a, r) = (h / 2., h * 0.38, h * 0.2);
        self.rect(cx - a, cy - a, cx + a, cy + a, GRAY);
        self.frame(cx - a, cy - a, cx + a, cy + a, INK2, FINE);
        self.fill(circle(cx, cy, r), FIELD);
        self.dashed(circle(cx, cy, r), INK2, HAIR);
        self.path(circle(cx, cy, r + v.clamp(-0.35, 0.35) * h * 0.5), HOT, FINE);
        if big { self.words(text, cx + a + 16., cy, INK, 0.); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(m: &[Mark]) -> usize { m.iter().map(|m| match m { Mark::Inside { marks, .. } => 1 + count(marks), _ => 1 }).sum() }
    fn hot(m: &[Mark]) -> bool { m.iter().any(|m| match m { Mark::Fill { tint, .. } | Mark::Line { tint, .. } | Mark::Text { tint, .. } => tint.0 == "signal", Mark::Shade { .. } => false, Mark::Inside { marks, .. } => hot(marks) }) }

    /// 29 December 2026: an amount of 1e9 made a step of nearly 0, and the picture grew until the computer had no memory left.
    #[test]
    fn nothing_is_said_about_a_nozzle_nobody_knows() {
        let hot = |value: f64, second: f64, choice: i64| draw(Draw::Head, Shown { value, second, choice, ..Shown::default() }, 120., 90., false).iter().filter(|m| matches!(m, Mark::Line { tint, .. } | Mark::Fill { tint, .. } if tint.0 == "signal")).count();
        assert!(hot(0.5, 0.5, 3) > 3); assert_eq!(hot(f64::NAN, f64::NAN, 3), 0); assert_eq!(hot(-1., 2., 3), 0); assert_eq!(hot(0.5, 0.5, 0), 0, "not homed"); assert_eq!(hot(0.5, 0.5, 1), 1, "only where it is from left to right");
        let arrows = |v: f64, c: i64| draw(Draw::Fans, Shown { value: v, choice: c, ..Shown::default() }, 120., 90., false).len(); for c in 0..3 { assert!(arrows(100., c) > arrows(30., c) && arrows(30., c) > arrows(0., c), "{c}"); }
    }
    #[test]
    fn no_value_makes_a_drawing_without_an_end() {
        assert_eq!(every(0., 10., 4.).collect::<Vec<_>>(), [0., 4., 8.]);
        assert_eq!(every(10., 0., -4.).collect::<Vec<_>>(), [10., 6., 2.]);
        assert_eq!(every(5., 5., 1.).count() + every(5., 0., 1.).count(), 0);
        for step in [0., -0., 1e-300, f64::NAN, f64::INFINITY, 1e-9] { assert_eq!(every(0., 100., step).count(), 0, "{step}"); }
        for (a, b, step) in [(0., 1e12, 1.), (-1e300, 1e300, 0.5), (0., f64::INFINITY, 1.), (f64::NAN, 1., 1.)] { assert!(every(a, b, step).count() <= 600); }
        for second in [1e9, 1e300, f64::INFINITY, f64::NAN, -1e9] {
            for d in ALL { assert!(count(&draw(d, Shown { value: 2., choice: 1, second, text: "", dot: 0. }, 96., 56., false)) < 4000, "{d:?} {second}"); }
        }
        for (w, h) in [(0., 0.), (-5., 50.), (50., 0.), (f64::NAN, 50.), (5., 5.), (1e12, 1e12), (f64::INFINITY, 40.), (300., 5.)] {
            for d in ALL { for big in [false, true] { assert!(count(&draw(d, Shown { value: 3., choice: 1, second: 15., text: "3", dot: 0. }, w, h, big)) < 20000, "{d:?} {w} x {h}"); } }
        }
    }

    #[test]
    fn every_picture_is_drawn_whatever_the_value() {
        for d in ALL {
            for (w, h, big) in [(46., 46., false), (34., 34., false), (300., 132., true), (420., 112., true)] {
                for value in [0., 0.02, 0.2, 1., 15., 100., 1e9, -5., f64::NAN, f64::INFINITY] {
                    for choice in [-3, 0, 1, 2, 6, 99] {
                        let m = draw(d, Shown { value, choice, second: value, text: "0.20 mm", dot: 0. }, w, h, big);
                        let t = format!("{m:?}");
                        assert!(!m.is_empty() && !t.contains("NaN") && !t.contains("inf"), "{d:?} {value} {choice}");
                        assert!(count(&m) < 4000, "{d:?} {value} {choice}: {} marks", count(&m));
                    }
                }
            }
        }
    }

    #[test]
    fn what_the_setting_changes_is_in_the_main_color() {
        for d in ALL {
            if matches!(d, Draw::Dome | Draw::Strength) { continue }
            // (a place on the plate is a share of it)
            let m = draw(d, Shown { value: match d { Draw::Fan => 40., Draw::Head => 0.5, _ => 2. }, choice: 1, second: 15., text: "", dot: 0. }, 300., 132., true);
            assert!(hot(&m), "{d:?}");
        }
    }

    /// 1 January 2027: a wider card showed the same part larger, and the lines of its infill ended before the wall.
    #[test]
    fn every_strength_shows_the_same_piece_as_large() {
        let card = |w: f64, walls: f64, percent: f64, kind: i64, text: &'static str| draw(Draw::Strength, Shown { value: walls, choice: kind, second: percent, dot: 1. / 3., text }, w, 76., false);
        let numbers = |p: &str| -> Vec<f64> { p.split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-').filter_map(|t| t.parse().ok()).collect() };
        for (walls, percent, kind) in [(2., 10., 0), (2., 15., 0), (4., 30., 5), (6., 40., 0), (4., 60., 1)] {
            let m = card(104., walls, percent, kind, "");
            for w in [110., 180., 600.] { assert_eq!(card(w, walls, percent, kind, ""), m); }
            assert_eq!(m.len(), 1 + walls as usize);
            let Mark::Inside { path, marks } = &m[0] else { panic!("the infill is cut at the wall") };
            let Mark::Line { path: lines, .. } = &marks[0] else { panic!("lines") };
            let Mark::Line { path: wall, width, .. } = &m[walls as usize] else { panic!("the inner wall") };
            // the infill begins exactly where the last wall ends, on all four sides, and its lines go on behind that
            let (cut, inner) = (numbers(path), numbers(wall));   // left, top, right, bottom, left
            for (i, side) in [1., 1., -1., -1.].into_iter().enumerate() { assert!((inner[i] + side * width / 2. - cut[i]).abs() < 0.03, "{cut:?} {inner:?} {width}"); }
            let xs: Vec<f64> = numbers(lines).chunks(2).map(|p| p[0]).collect();
            assert!(xs.iter().any(|x| *x < cut[0]) && xs.iter().any(|x| *x > cut[2]), "it reaches from wall to wall");
            // most of the picture is infill, also behind six walls
            assert!((cut[2] - cut[0]) * (cut[3] - cut[1]) > 0.33 * 88. * 64., "{walls} walls");
            let named = told(&card(104., walls, percent, kind, "40 %"));
            assert!(named.contains("\t40 %\n") && named.lines().count() == told(&m).lines().count() + 2);
        }
    }

    #[test]
    fn every_pattern_can_be_drawn_and_looks_like_itself() {
        let of = |i: usize, percent: f64| told(&draw(Draw::InfillPattern, Shown { choice: i as i64, second: percent, ..Shown::default() }, 128., 96., false));
        let all: Vec<String> = (0..infill::PATTERNS.len()).map(|i| of(i, 15.)).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(a.lines().count() >= 4 && a.len() < 60_000, "{}: {}", infill::PATTERNS[i].0, a.len());
            assert_ne!(*a, of(i, 30.), "{}", infill::PATTERNS[i].0);
        }
        // the seven of Intermediate can all be told apart
        for i in 0..7 { for j in 0..i { assert_ne!(all[i], all[j]); } }
        for p in [0.1, 99., 100.] { for i in 0..all.len() { let n = of(i, p).len(); assert!(n < 400_000, "{} {p} %: {n}", infill::PATTERNS[i].0); } }
    }

    #[test]
    fn a_picture_follows_its_value() {
        let of = |d, value, choice| draw(d, Shown { value, choice, second: 1., text: "", dot: 0. }, 300., 132., true);
        for (d, a, b) in [(Draw::Layer, 0.12, 0.28), (Draw::Walls, 2., 4.), (Draw::InfillAmount, 10., 40.), (Draw::TopLayers, 3., 5.), (Draw::SupportAngle, 20., 60.), (Draw::Brim, 3., 8.), (Draw::Fan, 20., 100.), (Draw::HoleSize, -0.1, 0.2), (Draw::LineWidth, 0.4, 0.6)] { assert_ne!(of(d, a, 1), of(d, b, 1), "{d:?}"); }
        for d in [Draw::WallKind, Draw::Seam, Draw::TopPattern, Draw::Ironing, Draw::InfillPattern, Draw::Supports, Draw::SupportKind, Draw::SupportPlace, Draw::Plate, Draw::Fuzzy, Draw::Vase, Draw::Order, Draw::Tower] { assert_ne!(of(d, 1., 0), of(d, 1., 1), "{d:?}"); }
    }
}
