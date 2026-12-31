//! Lines and arcs on a sheet, and the files made of them: DXF for machines and other programs, SVG, and PDF for paper. All of
//! them have the real size: a millimeter is a millimeter.

use crate::area::{Piece, whole};
use crate::letters::Font;
use crate::sketch::Sketch;
use solidkit::make::SegmentKind;
use solidkit::{Vec2, vec2};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Pen {
    Outline,
    /// thin and with dashes: only there to hold on to
    Help,
    // on a sheet with the views of a part:
    Hidden,
    /// sizes and what belongs to them
    Thin,
    /// long and short: the middle of round things
    Center,
    Hatch,
    Frame,
}
impl Pen {
    pub const ALL: [Pen; 7] = [Pen::Outline, Pen::Help, Pen::Hidden, Pen::Center, Pen::Thin, Pen::Hatch, Pen::Frame];
    pub fn layer(self) -> &'static str {
        match self { Pen::Outline => "OUTLINE", Pen::Help => "HELP", Pen::Hidden => "HIDDEN", Pen::Thin => "SIZES", Pen::Center => "CENTER", Pen::Hatch => "HATCH", Pen::Frame => "FRAME" }
    }
    /// How wide it is on paper, and the lengths of its dashes and gaps.
    pub fn look(self, sheet: bool) -> (f64, &'static [f64]) {
        match self {
            Pen::Outline => (if sheet { 0.4 } else { 0.25 }, &[]),
            Pen::Help => (0.13, &[3.0, 1.5]),
            Pen::Hidden => (0.2, &[2.0, 1.0]),
            Pen::Center => (0.15, &[6.0, 1.0, 1.0, 1.0]),
            Pen::Thin | Pen::Hatch => (0.15, &[]),
            Pen::Frame => (0.4, &[]),
        }
    }
}

/// Which part of a text stands at its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold { Start, Middle, End }
/// A line of text on the sheet; `height` is that of a capital letter, `turn` in degrees to the left.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    pub at: Vec2,
    pub height: f64,
    pub text: String,
    pub turn: f64,
    pub hold: Hold,
    /// the small print of a title block
    pub small: bool,
}

/// Up is up, and the unit is a millimeter.
#[derive(Clone, Debug, Default)]
pub struct Sheet {
    pub name: String,
    pub lines: Vec<(Piece, Pen)>,
    pub words: Vec<Words>,
    /// filled triangles
    pub arrows: Vec<[Vec2; 3]>,
    /// a sheet of this size, from its lower left corner; none: only the lines, wherever they are
    pub page: Option<(f64, f64)>,
}

/// What a PDF is printed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    A4,
    A3,
    Letter,
    /// 11 x 17 in
    Tabloid,
}
impl Paper {
    /// Upright.
    pub fn size(self) -> (f64, f64) {
        match self { Paper::A4 => (210.0, 297.0), Paper::A3 => (297.0, 420.0), Paper::Letter => (215.9, 279.4), Paper::Tabloid => (279.4, 431.8) }
    }
    pub fn name(self) -> &'static str {
        match self { Paper::A4 => "A4", Paper::A3 => "A3", Paper::Letter => "Letter", Paper::Tabloid => "Tabloid" }
    }
    /// Where this paper is used the views are arranged the American way.
    pub fn third_angle(self) -> bool {
        matches!(self, Paper::Letter | Paper::Tabloid)
    }
}
/// Printers can't print closer to the edge than this.
const EDGE: f64 = 6.0;

fn is_round(p: &Piece) -> bool {
    p.sweep.abs() > TAU - 1e-9
}
fn radius(p: &Piece) -> f64 {
    (p.from - p.center).length()
}
/// A number as short as it can be without losing anything one could measure.
fn n(v: f64) -> String {
    let s = format!("{v:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

impl Sheet {
    pub fn of(s: &Sketch, name: &str) -> Sheet {
        Sheet { name: name.into(), ..Sheet::default() }.with(s.curves.iter().filter_map(|c| Some((whole(s, c.id, c.shape)?, if c.help { Pen::Help } else { Pen::Outline }))).collect())
    }
    fn with(mut self, lines: Vec<(Piece, Pen)>) -> Sheet {
        self.lines = lines;
        self
    }
    pub fn bounds(&self) -> Option<(Vec2, Vec2)> {
        let mut b: Option<(Vec2, Vec2)> = None;
        let mut take = |p: Vec2| b = Some(b.map_or((p, p), |(l, h)| (vec2(l.x.min(p.x), l.y.min(p.y)), vec2(h.x.max(p.x), h.y.max(p.y)))));
        for (p, _) in &self.lines {
            take(p.from);
            take(p.to);
            if p.sweep == 0.0 { continue }
            // the outermost places of the circle, when the arc comes by there
            let (r, d) = (radius(p), p.from - p.center);
            for (k, w) in [vec2(r, 0.0), vec2(0.0, r), vec2(-r, 0.0), vec2(0.0, -r)].into_iter().enumerate() {
                let way = (k as f64 * PI / 2.0 - d.y.atan2(d.x)).rem_euclid(TAU);
                if if p.sweep > 0.0 { way < p.sweep } else { TAU - way < -p.sweep } { take(p.center + w) }
            }
        }
        b
    }
    /// What hangs together, one behind the other, so that a machine goes around it in one go. Circles are on their own.
    fn chains(&self) -> Vec<(Vec<Piece>, Pen)> {
        let key = |p: Vec2| (p.x.to_bits(), p.y.to_bits());
        let mut at: HashMap<(u64, u64, Pen), Vec<usize>> = HashMap::new();
        for (k, (p, pen)) in self.lines.iter().enumerate() { if !is_round(p) { for e in [p.from, p.to] { let (x, y) = key(e); at.entry((x, y, *pen)).or_default().push(k) } } }
        let mut used = vec![false; self.lines.len()];
        let mut out = Vec::new();
        // first those with an open end, then what goes around
        for open in [true, false] {
            for k in 0..self.lines.len() {
                let (p, pen) = self.lines[k];
                if used[k] { continue }
                if is_round(&p) { if open { used[k] = true; out.push((vec![p], pen)) } continue }
                let many = |e: Vec2| { let (x, y) = key(e); at[&(x, y, pen)].len() };
                let first = if !open || many(p.from) != 2 { p } else if many(p.to) != 2 { p.back() } else { continue };
                used[k] = true;
                let mut chain = vec![first];
                loop {
                    let e = chain[chain.len() - 1].to;
                    if many(e) != 2 { break }
                    let (x, y) = key(e);
                    let Some(k) = at[&(x, y, pen)].iter().copied().find(|k| !used[*k]) else { break };
                    used[k] = true;
                    let q = self.lines[k].0;
                    chain.push(if key(q.from) == (x, y) { q } else { q.back() });
                }
                out.push((chain, pen));
            }
        }
        out
    }

    /// As old and simple as it gets (R12), because every program and every machine reads that.
    pub fn dxf(&self) -> String {
        let mut o = String::with_capacity(self.lines.len() * 120 + 1500);
        let mut put = |c: i32, v: &str| { let _ = write!(o, "{c}\r\n{v}\r\n"); };
        let (l, h) = self.bounds().unwrap_or_default();
        put(999, "OneSlicer, millimeters");
        for (c, v) in [(0, "SECTION"), (2, "HEADER"), (9, "$ACADVER"), (1, "AC1009"), (9, "$INSUNITS"), (70, "4"), (9, "$MEASUREMENT"), (70, "1")] { put(c, v) }
        for (name, p) in [("$EXTMIN", l), ("$EXTMAX", h)] { put(9, name); put(10, &n(p.x)); put(20, &n(p.y)); put(30, "0") }
        for (c, v) in [(0, "ENDSEC"), (0, "SECTION"), (2, "TABLES"), (0, "TABLE"), (2, "LTYPE"), (70, "3")] { put(c, v) }
        for (c, v) in [(0, "LTYPE"), (2, "CONTINUOUS"), (70, "0"), (3, "Solid line"), (72, "65"), (73, "0"), (40, "0")] { put(c, v) }
        for (c, v) in [(0, "LTYPE"), (2, "DASHED"), (70, "0"), (3, "__ __ __"), (72, "65"), (73, "2"), (40, "4.5"), (49, "3"), (49, "-1.5")] { put(c, v) }
        for (c, v) in [(0, "LTYPE"), (2, "CENTER"), (70, "0"), (3, "____ _ ____ _"), (72, "65"), (73, "4"), (40, "9"), (49, "6"), (49, "-1"), (49, "1"), (49, "-1"), (0, "ENDTAB")] { put(c, v) }
        // the two of every drawing, and what else is used
        let layers: Vec<Pen> = Pen::ALL.into_iter().filter(|p| matches!(p, Pen::Outline | Pen::Help) || self.lines.iter().any(|l| l.1 == *p) || *p == Pen::Thin && !(self.words.is_empty() && self.arrows.is_empty())).collect();
        for (c, v) in [(0, "TABLE"), (2, "LAYER"), (70, &layers.len().to_string()[..])] { put(c, v) }
        for p in layers {
            let (color, line) = match p { Pen::Outline | Pen::Frame => ("7", "CONTINUOUS"), Pen::Help | Pen::Hidden => ("8", "DASHED"), Pen::Center => ("1", "CENTER"), Pen::Thin => ("5", "CONTINUOUS"), Pen::Hatch => ("8", "CONTINUOUS") };
            for (c, v) in [(0, "LAYER"), (2, p.layer()), (70, "0"), (62, color), (6, line)] { put(c, v) }
        }
        for (c, v) in [(0, "ENDTAB"), (0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES")] { put(c, v) }
        for (chain, pen) in self.chains() {
            for p in chain {
                let kind = if p.sweep == 0.0 { "LINE" } else if is_round(&p) { "CIRCLE" } else { "ARC" };
                put(0, kind);
                put(8, pen.layer());
                let mut point = |c: i32, p: Vec2| { put(c, &n(p.x)); put(c + 10, &n(p.y)); put(c + 20, "0") };
                if p.sweep == 0.0 { point(10, p.from); point(11, p.to); continue }
                point(10, p.center);
                put(40, &n(radius(&p)));
                if is_round(&p) { continue }
                // always counter-clockwise, in degrees
                let (a, b) = if p.sweep > 0.0 { (p.from, p.to) } else { (p.to, p.from) };
                for (c, q) in [(50, a), (51, b)] { let d = q - p.center; put(c, &format!("{:.9}", d.y.atan2(d.x).to_degrees().rem_euclid(360.0))) }
            }
        }
        for a in &self.arrows {
            put(0, "SOLID");
            put(8, Pen::Thin.layer());
            for (c, p) in [(10, a[0]), (11, a[1]), (12, a[2]), (13, a[2])] { put(c, &n(p.x)); put(c + 10, &n(p.y)); put(c + 20, "0") }
        }
        for w in &self.words {
            put(0, "TEXT");
            put(8, Pen::Thin.layer());
            for c in [10, 11] { if c == 10 || w.hold != Hold::Start { put(c, &n(w.at.x)); put(c + 10, &n(w.at.y)); put(c + 20, "0") } }
            put(40, &n(w.height));
            put(1, &for_dxf(&w.text));
            if w.turn != 0.0 { put(50, &n(w.turn)) }
            match w.hold { Hold::Start => {} Hold::Middle => put(72, "1"), Hold::End => put(72, "2") }
        }
        for (c, v) in [(0, "ENDSEC"), (0, "EOF")] { put(c, v) }
        o
    }

    pub fn svg(&self) -> String {
        let (l, h) = self.bounds().unwrap_or_default();
        // room for the width of the lines
        let m = 1.0;
        let (w, t) = (h.x - l.x + 2.0 * m, h.y - l.y + 2.0 * m);
        let at = |p: Vec2| format!("{} {}", n(p.x - l.x + m), n(h.y - p.y + m));
        let mut o = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" version=\"1.1\" width=\"{0}mm\" height=\"{1}mm\" viewBox=\"0 0 {0} {1}\">\n<title>{2}</title>\n", n(w), n(t), escape(&self.name));
        let all = self.chains();
        for (pen, style) in [(Pen::Outline, "stroke=\"#000\" stroke-width=\"0.25\""), (Pen::Help, "stroke=\"#888\" stroke-width=\"0.13\" stroke-dasharray=\"3 1.5\"")] {
            if !all.iter().any(|c| c.1 == pen) { continue }
            let _ = writeln!(o, "<g id=\"{}\" fill=\"none\" {style}>", pen.layer());
            for (chain, _) in all.iter().filter(|c| c.1 == pen) {
                if is_round(&chain[0]) {
                    let c = at(chain[0].center);
                    let (x, y) = c.split_once(' ').unwrap_or_default();
                    let _ = writeln!(o, "<circle cx=\"{x}\" cy=\"{y}\" r=\"{}\"/>", n(radius(&chain[0])));
                    continue;
                }
                let _ = write!(o, "<path d=\"M{}", at(chain[0].from));
                for p in chain {
                    if p.sweep == 0.0 { let _ = write!(o, "L{}", at(p.to)); continue }
                    // more than half a turn in two, so there is no doubt which way it goes
                    let k = if p.sweep.abs() > PI * 0.99 { 2 } else { 1 };
                    for i in 1..=k { let _ = write!(o, "A{0} {0} 0 0 {1} {2}", n(radius(p)), u8::from(p.sweep < 0.0), at(if i == k { p.to } else { p.at(0.5) })); }
                }
                o.push_str(if chain[0].from == chain[chain.len() - 1].to { "Z\"/>\n" } else { "\"/>\n" });
            }
            o.push_str("</g>\n");
        }
        o + "</svg>\n"
    }

    /// The page for a PDF in millimeters: the sheet's own, or else the usual paper upright or on its side when it fits, or else
    /// one as large as needed. The second value says whether it is the usual paper.
    pub fn page(&self, paper: Paper) -> ((f64, f64), bool) {
        if let Some(p) = self.page { return (p, true) }
        let (l, h) = self.bounds().unwrap_or_default();
        let (w, t) = (h.x - l.x + 2.0 * EDGE, h.y - l.y + 2.0 * EDGE);
        let (a, b) = paper.size();
        if w <= a && t <= b { ((a, b), true) } else if w <= b && t <= a { ((b, a), true) } else { ((w, t), false) }
    }
    /// With letters from this font as outlines, so that they look the same everywhere and in every script; what can be searched
    /// and copied lies under them. Without one: the letters every reader of PDF brings along.
    pub fn pdf(&self, paper: Paper, font: Option<&Font>) -> Vec<u8> {
        let ((w, t), _) = self.page(paper);
        let (l, h) = self.bounds().unwrap_or_default();
        let mm = 72.0 / 25.4;
        let by = if self.page.is_some() { vec2(0.0, 0.0) } else { vec2(w / 2.0, t / 2.0) - (l + h) * 0.5 };
        let at = |p: Vec2| format!("{} {}", n((p.x + by.x) * mm), n((p.y + by.y) * mm));
        let mut c = String::from("1 J 1 j\n");
        let all = self.chains();
        for pen in Pen::ALL.into_iter().rev() {
            if !all.iter().any(|c| c.1 == pen) { continue }
            let (wide, dash) = pen.look(self.page.is_some());
            let _ = writeln!(c, "{} G {} w [{}] 0 d", if pen == Pen::Help { "0.5" } else { "0" }, n(wide * mm), dash.iter().map(|d| n(d * mm)).collect::<Vec<_>>().join(" "));
            for (chain, _) in all.iter().filter(|c| c.1 == pen) {
                let _ = writeln!(c, "{} m", at(chain[0].from));
                for p in chain {
                    if p.sweep == 0.0 { let _ = writeln!(c, "{} l", at(p.to)); continue }
                    // an eighth of a circle as a Bezier curve is off by four millionths of the radius
                    let k = (p.sweep.abs() / (PI / 4.0)).ceil().max(1.0);
                    let turn = p.sweep / k;
                    let reach = 4.0 / 3.0 * (turn / 4.0).tan();
                    let mut a = p.from;
                    for i in 1..=k as usize {
                        let b = if i == k as usize { p.to } else { p.at(i as f64 / k) };
                        let (u, v) = (a - p.center, b - p.center);
                        let _ = writeln!(c, "{} {} {} c", at(a + vec2(-u.y, u.x) * reach), at(b - vec2(-v.y, v.x) * reach), at(b));
                        a = b;
                    }
                }
                c.push_str(if chain[0].from == chain[chain.len() - 1].to { "s\n" } else { "S\n" });
            }
        }
        for a in &self.arrows { let _ = writeln!(c, "0 g {} m {} l {} l f", at(a[0]), at(a[1]), at(a[2])); }
        for w in &self.words {
            let shape = font.and_then(|f| f.line(&w.text, w.height));
            let wide = shape.as_ref().map_or_else(|| width(&w.text, w.height), |s| s.1);
            let (s, o) = w.turn.to_radians().sin_cos();
            let from = -wide * match w.hold { Hold::Start => 0.0, Hold::Middle => 0.5, Hold::End => 1.0 };
            let put = |p: Vec2| at(w.at + vec2((p.x + from) * o - p.y * s, (p.x + from) * s + p.y * o));
            let gray = if w.small { "0.35" } else { "0" };
            if let Some((paths, _)) = &shape {
                let _ = writeln!(c, "{gray} g");
                for p in paths {
                    let _ = writeln!(c, "{} m", put(p.start));
                    let mut a = p.start;
                    for g in &p.segments {
                        let _ = match g.kind {
                            SegmentKind::Quad { c: q } => writeln!(c, "{} {} {} c", put(a + (q - a) * (2.0 / 3.0)), put(g.to + (q - g.to) * (2.0 / 3.0)), put(g.to)),
                            SegmentKind::Cubic { c1, c2 } => writeln!(c, "{} {} {} c", put(c1), put(c2), put(g.to)),
                            _ => writeln!(c, "{} l", put(g.to)),
                        };
                        a = g.to;
                    }
                    c.push_str("h\n");
                }
                c.push_str("f\n");
            }
            // in the letters of western Europe; others can't be searched
            let text: String = w.text.chars().filter_map(|c| { let v = c as u32; match c { '(' | ')' | '\\' => Some(format!("\\{c}")), _ if (32..127).contains(&v) => Some(c.to_string()), '–' => Some("\\226".into()), _ if (160..256).contains(&v) => Some(format!("\\{v:03o}")), _ => None } }).collect();
            if text.is_empty() { continue }
            let (x, y) = { let p = w.at + vec2(from * o, from * s); (n((p.x + by.x) * mm), n((p.y + by.y) * mm)) };
            let _ = writeln!(c, "BT {gray} g /F1 {} Tf {} Tr {} Tz {} {} {} {} {x} {y} Tm ({text}) Tj ET", n(w.height / CAPITAL * mm), if shape.is_some() { 3 } else { 0 }, n(100.0 * wide / width(&w.text, w.height).max(1e-6)), n(o), n(s), n(-s), n(o));
        }
        // names in all scripts
        let title: String = "FEFF".chars().chain(self.name.encode_utf16().flat_map(|u| format!("{u:04X}").chars().collect::<Vec<_>>())).collect();
        let fonts = if self.words.is_empty() { "" } else { "/Font << /F1 6 0 R >>" };
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /PrintScaling /None >> >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents 4 0 R /Resources << {fonts} >> >>", n(w * mm), n(t * mm)),
            format!("<< /Length {} >>\nstream\n{c}endstream", c.len()),
            format!("<< /Title <{title}> /Producer (OneSlicer) >>"),
        ];
        if !fonts.is_empty() { objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into()) }
        let mut o = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut places = Vec::new();
        for (k, x) in objects.iter().enumerate() { places.push(o.len()); o.extend(format!("{} 0 obj\n{x}\nendobj\n", k + 1).bytes()) }
        let start = o.len();
        o.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
        for p in &places { o.extend(format!("{p:010} 00000 n \n").bytes()) }
        o.extend(format!("trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{start}\n%%EOF\n", objects.len() + 1).bytes());
        o
    }
}

/// The height of a capital letter of Helvetica, as a part of its size.
const CAPITAL: f64 = 0.718;
/// How wide a text is in Helvetica, whose widths are public; close enough for every plain font.
pub fn width(text: &str, height: f64) -> f64 {
    const W: [u16; 95] = [278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015,
        667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333,
        556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584];
    text.chars().map(|c| match c as u32 { v @ 32..=126 => f64::from(W[v as usize - 32]), 0xB0 => 400.0, 0xD7 | 0xB1 => 584.0, 0xD8 => 778.0, v if v > 0x2E80 => 1000.0, _ => 600.0 }).sum::<f64>() / 1000.0 * height / CAPITAL
}
/// The signs R12 has names for, and all others by their number.
fn for_dxf(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).map(|c| match c { 'Ø' => "%%c".into(), '°' => "%%d".into(), '±' => "%%p".into(), '×' => "x".into(), '–' => "-".into(), c if c.is_ascii() => c.to_string(), c => { let mut u = [0; 2]; c.encode_utf16(&mut u).iter().map(|u| format!("\\U+{u:04X}")).collect() } }).collect()
}
fn escape(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).map(|c| match c { '<' => "&lt;".into(), '>' => "&gt;".into(), '&' => "&amp;".into(), '"' => "&quot;".into(), c => c.to_string() }).collect()
}
