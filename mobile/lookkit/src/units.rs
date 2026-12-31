//! Lengths as people write and read them. Everything is kept in millimeters; this only turns them into text and back, so
//! switching between mm and inches changes no model and no preset. The app (bridge.rs) and the web page (pagekit) both use it.
//!
//! What printers, presets and spools say stays metric in both: layer height, line width, nozzle, speeds, °C, grams.

pub const INCH: f64 = 25.4;
/// longer than any printer, shorter than what an engine chokes on
const MOST: f64 = 1e6;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Unit { #[default] Mm, Inch }

impl Unit {
    pub fn of(inches: bool) -> Unit { if inches { Unit::Inch } else { Unit::Mm } }
    pub fn name(self) -> &'static str { match self { Unit::Mm => "mm", Unit::Inch => "in" } }
    pub fn mm(self) -> f64 { match self { Unit::Mm => 1.0, Unit::Inch => INCH } }
}

// ---- writing ------------------------------------------------------------------------------------------------------------

/// A number with this many decimals, halves away from zero, never "-0". `trim`: without zeros at the end.
fn plain(v: f64, places: usize, trim: bool) -> String {
    if !v.is_finite() { return "–".into() }
    let p = 10f64.powi(places as i32);
    // 1/16 inch is 0.0625: written 0.063. The little push undoes what dividing by 25.4 lost.
    let v = (v.abs() * p + 0.5 + 1e-7).floor() / p * v.signum();
    let mut s = format!("{v:.places$}");
    if trim && s.contains('.') { s.truncate(s.trim_end_matches('0').trim_end_matches('.').len()) }
    if s.starts_with('-') && !s.bytes().any(|b| (b'1'..=b'9').contains(&b)) { s.remove(0); }
    s
}

/// A length without its unit: millimeters with `places` decimals, inches with up to three.
pub fn show(mm: f64, unit: Unit, places: usize) -> String {
    match unit { Unit::Mm => plain(mm, places, false), Unit::Inch => plain(mm / INCH, 3, true) }
}
/// The same without zeros at the end in millimeters too, for fields and for running text.
pub fn short(mm: f64, unit: Unit, places: usize) -> String {
    match unit { Unit::Mm => plain(mm, places, true), Unit::Inch => plain(mm / INCH, 3, true) }
}
/// With its unit: `30 mm`, `1.181 in`.
pub fn said(mm: f64, unit: Unit, places: usize) -> String { format!("{} {}", short(mm, unit, places), unit.name()) }

/// An area given in mm², as cm² or in².
pub fn area(mm2: f64, unit: Unit) -> (String, &'static str) {
    match unit { Unit::Mm => { let v = mm2 / 100.0; (plain(v, if v.abs() < 10.0 { 1 } else { 0 }, true), "cm²") } Unit::Inch => (plain(mm2 / (INCH * INCH), 2, true), "in²") }
}
/// A volume given in mm³, as cm³ or in³.
pub fn volume(mm3: f64, unit: Unit) -> (String, &'static str) {
    match unit { Unit::Mm => { let v = mm3 / 1000.0; (plain(v, if v.abs() < 1.0 { 2 } else { 1 }, true), "cm³") } Unit::Inch => (plain(mm3 / INCH.powi(3), 3, true), "in³") }
}
/// Beside grams, in the inch setting: `0.4 oz`, and from what reads as 16 oz on `2.2 lb`.
pub fn ounces(grams: f64) -> String { pounds(grams, |v, places| plain(v, places, true)) }
/// The same, the number written by `say` with at most so many places.
pub fn pounds(grams: f64, say: impl Fn(f64, usize) -> String) -> String {
    let v = grams / 28.349523125; if (v * 10.0).round() >= 160.0 { format!("{} lb", say(v / 16.0, 1)) } else { format!("{} oz", say(v, if v < 10.0 { 2 } else { 1 })) }
}
/// Beside meters of filament, in the inch setting: `12.4 ft`.
pub fn feet(mm: f64) -> String { let v = mm / (12.0 * INCH); format!("{} ft", plain(v, if v < 100.0 { 1 } else { 0 }, true)) }
/// Beside °C, in the inch setting.
pub fn fahrenheit(c: f64) -> i32 { (c * 1.8 + 32.0).round() as i32 }

// ---- steps --------------------------------------------------------------------------------------------------------------

/// The step in mm that goes with a metric step: 2 mm is 1/16 inch, 1 mm 1/32, 0.2 mm 0.01.
pub fn step(metric: f64, unit: Unit) -> f64 {
    if unit == Unit::Mm || !(metric > 0.0) { return metric }
    const STEPS: [f64; 13] = [0.001, 0.005, 0.01, 1.0 / 32.0, 1.0 / 16.0, 0.125, 0.25, 0.5, 1.0, 2.0, 4.0, 6.0, 12.0];
    let far = |s: &f64| (s * INCH / metric).ln().abs();
    STEPS.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap() * INCH
}
/// The next value on that step's scale, up or down: 1.03 in and up gives 1.0625.
pub fn nudge(mm: f64, metric: f64, up: bool, unit: Unit) -> f64 {
    let s = step(metric, unit); if !(s > 0.0) { return mm }
    let n = mm / s; let k = if up { (n + 1e-6).floor() + 1.0 } else { (n - 1e-6).ceil() - 1.0 };
    // the metric scale has short numbers: 0.1 + 0.2 is 0.3
    if unit == Unit::Mm { (k * s * 1e6).round() / 1e6 } else { k * s }
}

/// What a device starts with: inches where people measure in them. `tag` is a language with its country ("en-US",
/// "en_US.UTF-8"); one's own choice of units inside it ("en-US-u-ms-metric") counts more.
pub fn starts_with(tag: &str) -> Unit {
    let t = tag.split(['.', '@']).next().unwrap_or("").replace('_', "-").to_ascii_lowercase();
    let parts: Vec<&str> = t.split('-').collect();
    let extension = parts.iter().position(|p| p.len() == 1).unwrap_or(parts.len());
    if let Some(i) = parts[extension..].iter().position(|p| *p == "ms") { match parts.get(extension + i + 1) { Some(&"ussystem") => return Unit::Inch, Some(&("metric" | "uksystem")) => return Unit::Mm, _ => {} } }
    Unit::of(parts[1.min(extension)..extension].iter().any(|p| matches!(*p, "us" | "lr")))
}

// ---- reading ------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Piece { Number(f64, /** no decimals */ bool), Slash, Dash, Of(f64) }

fn unit_of(word: &str) -> Option<f64> {
    Some(match word { "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => 1.0, "cm" => 10.0, "dm" => 100.0, "m" | "meter" | "meters" => 1000.0, "um" | "µm" | "μm" => 0.001,
        "in" | "inch" | "inches" => INCH, "ft" | "foot" | "feet" => 12.0 * INCH, "thou" => INCH / 1000.0, _ => return None })
}

fn pieces(text: &str) -> Option<Vec<Piece>> {
    let c: Vec<char> = text.chars().collect();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < c.len() {
        match c[i] {
            x if x.is_whitespace() => i += 1,
            '0'..='9' | '.' | ',' => {
                let from = i; while i < c.len() && matches!(c[i], '0'..='9' | '.' | ',') { i += 1 }
                let t: String = c[from..i].iter().collect();
                out.push(Piece::Number(decimal(&t)?, !t.contains(['.', ','])));
            }
            '/' | '⁄' | '÷' | '∕' => { out.push(Piece::Slash); i += 1 }
            '-' | '−' | '–' => { out.push(Piece::Dash); i += 1 }
            '"' | '”' | '“' | '″' => { out.push(Piece::Of(INCH)); i += 1 }
            '\'' | '’' | '′' | '‘' => { let two = matches!(c.get(i + 1), Some('\'' | '’' | '′' | '‘')); out.push(Piece::Of(if two { INCH } else { 12.0 * INCH })); i += if two { 2 } else { 1 } }
            '½' | '¼' | '¾' | '⅛' | '⅜' | '⅝' | '⅞' | '⅓' | '⅔' => {
                let v = match c[i] { '½' => 0.5, '¼' => 0.25, '¾' => 0.75, '⅛' => 0.125, '⅜' => 0.375, '⅝' => 0.625, '⅞' => 0.875, '⅓' => 1.0 / 3.0, _ => 2.0 / 3.0 };
                // 1½ is one number
                if let Some(Piece::Number(n, true)) = out.last_mut() { *n += v; let n = *n; *out.last_mut().unwrap() = Piece::Number(n, false) } else { out.push(Piece::Number(v, false)) }
                i += 1
            }
            x if x.is_alphabetic() => {
                let from = i; while i < c.len() && c[i].is_alphabetic() { i += 1 }
                let mut w = c[from..i].iter().collect::<String>().to_lowercase();
                if c.get(i) == Some(&'.') && matches!(w.as_str(), "in" | "ft") { i += 1 }   // 5 in.
                if w == "µm" || w == "μm" { w = "um".into() }
                out.push(Piece::Of(unit_of(&w)?));
            }
            _ => return None,
        }
    }
    Some(out)
}

/// `25.4`, `25,4`, `1,234.5`, `1.234,5`: where both signs are there, the last one starts the decimals.
fn decimal(t: &str) -> Option<f64> {
    let (dots, commas) = (t.matches('.').count(), t.matches(',').count());
    let plain = match (dots, commas) {
        (0, 0) | (1, 0) => t.to_string(),
        (0, 1) => t.replace(',', "."),
        _ => {
            let point = if t.rfind('.') > t.rfind(',') { '.' } else { ',' }; let group = if point == '.' { ',' } else { '.' };
            let (whole, rest) = if t.matches(point).count() == 1 { t.split_once(point)? } else if t.contains(group) { return None } else { (t, "") };
            let sep = if rest.is_empty() && !t.contains(group) { point } else { group };
            let mut g = whole.split(sep);
            if !(1..=3).contains(&g.next()?.len()) || g.any(|p| p.len() != 3) { return None }
            format!("{}.{rest}", whole.replace(sep, ""))
        }
    };
    if !plain.bytes().any(|b| b.is_ascii_digit()) { return None }
    plain.parse().ok()
}

/// What somebody typed, in millimeters. A unit in the text counts, whatever is set: `25.4mm`, `1in`, `1"`, `1' 6 1/2"`.
/// Fractions as on a ruler: `1/4`, `1 1/2`, `1-1/2`, `1½`. Without a unit it is `usual`. Nothing when it is not a length.
pub fn read(text: &str, usual: Unit) -> Option<f64> {
    if text.len() > 100 { return None }
    let mut p = pieces(text.trim().strip_prefix('+').unwrap_or(text.trim()))?;
    let minus = p.first() == Some(&Piece::Dash); if minus { p.remove(0); }
    let (mut i, mut sum, mut last) = (0, 0.0, f64::INFINITY);
    if p.is_empty() { return None }
    while i < p.len() {
        let Piece::Number(first, whole) = p[i] else { return None }; i += 1;
        let mut v = first;
        let over = |i: usize| match (p.get(i), p.get(i + 1), p.get(i + 2)) { (Some(Piece::Number(a, true)), Some(Piece::Slash), Some(Piece::Number(b, true))) if *b > 0.0 => Some(a / b), _ => None };
        if p.get(i) == Some(&Piece::Slash) {
            let Some(Piece::Number(b, _)) = p.get(i + 1) else { return None };
            if *b <= 0.0 { return None }
            v /= b; i += 2;
        } else if whole {
            // 1 1/2 and 1-1/2
            let at = if p.get(i) == Some(&Piece::Dash) { i + 1 } else { i };
            if let Some(f) = over(at) { v += f; i = at + 3 }
        }
        let unit = match p.get(i) { Some(Piece::Of(u)) => { i += 1; *u } _ if last == f64::INFINITY => { if i < p.len() { return None } usual.mm() } _ if last == 12.0 * INCH && i == p.len() => INCH, _ => return None };
        // 1' 6" and 2 cm 5 mm go from large to small
        if unit >= last { return None }
        last = unit; sum += v * unit;
    }
    (sum.is_finite() && sum <= MOST).then_some(if minus { -sum } else { sum })
}

/// Questions of the screens that come seldom, as JSON (`bridge.rs`): `{"tag":"en-US"}`.
pub fn ask(q: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "inches": starts_with(q["tag"].as_str().unwrap_or_default()) == Unit::Inch })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Unit::*;
    fn near(a: Option<f64>, b: f64) { let a = a.unwrap_or(f64::NAN); assert!((a - b).abs() < 1e-9, "{a} is not {b}") }

    #[test]
    fn a_unit_in_the_text_counts_whatever_is_set() {
        for u in [Mm, Inch] {
            for (t, mm) in [("25.4mm", 25.4), ("25.4 MM", 25.4), ("1in", 25.4), ("1 in", 25.4), ("1\"", 25.4), ("1”", 25.4), ("1″", 25.4), ("1''", 25.4), ("1 inch", 25.4), ("2 Inches", 50.8), ("5 in.", 127.0), ("2.5cm", 25.0), ("0.3m", 300.0), ("1ft", 304.8), ("1'", 304.8),
                ("1' 6\"", 457.2), ("1'6", 457.2), ("1' 6 1/2\"", 469.9), ("1 1/2in", 38.1), ("1-1/2\"", 38.1), ("1/4\"", 6.35), ("1½\"", 38.1), ("¼in", 6.35), ("5 cm 3 mm", 53.0), ("200 um", 0.2), ("200µm", 0.2), ("10 thou", 0.254), ("−3 mm", -3.0), ("-1 1/2\"", -38.1), ("- 2 cm", -20.0)] { near(read(t, u), mm) }
        }
    }
    #[test]
    fn without_a_unit_it_is_what_is_set() {
        for (t, v) in [("1", 1.0), ("1.5", 1.5), ("1,5", 1.5), (".5", 0.5), ("5.", 5.0), ("1/4", 0.25), ("1 1/2", 1.5), ("1-1/2", 1.5), ("1 1⁄2", 1.5), ("1½", 1.5), ("3÷8", 0.375), ("0,125", 0.125), ("+2", 2.0), ("-0.5", -0.5), ("  7 ", 7.0), ("7\u{202F}", 7.0), ("1,234.5", 1234.5), ("1.234,5", 1234.5), ("1,234,567.5", 1234567.5 )] {
            if v < 1e6 { near(read(t, Mm), v) } else { assert_eq!(read(t, Mm), None) }
            if v * INCH < 1e6 { near(read(t, Inch), v * INCH) }
        }
    }
    #[test]
    fn what_is_no_length_is_nothing() {
        for t in ["", " ", "-", "mm", "\"", "1/0", "1/", "/2", "1//2", "abc", "1e5", "5 kg", "1 2", "1 2 in", "1 1/2 1/2", "10-2", "1..2", "1,2,3", "1.2.3", ".", ",", "1 mm 2 cm", "1in 2in", "6\" 1'", "1 mm 5", "NaN", "inf", "--5", "5-", "1 000 000 mm", "9999999", "1,23.4", "12,34,567", "😀", "1.5 1/2", "1.5-1/2"] {
            assert_eq!(read(t, Mm), None, "{t}"); assert_eq!(read(t, Inch), None, "{t}");
        }
        assert_eq!(read(&"1".repeat(500), Mm), None);
    }
    #[test]
    fn written_short_and_without_minus_nothing() {
        for (mm, t) in [(25.4, "1"), (12.7, "0.5"), (30.0, "1.181"), (6.35, "0.25"), (1.5875, "0.063"), (0.79375, "0.031"), (-12.7, "-0.5"), (0.0, "0"), (-0.001, "0"), (-0.0, "0"), (0.005, "0"), (2540.0, "100"), (254.0, "10")] { assert_eq!(show(mm, Inch, 2), t) }
        for (mm, p, t) in [(30.0, 1, "30.0"), (0.25, 1, "0.3"), (-0.04, 1, "0.0"), (12.345, 2, "12.35"), (100.0, 0, "100"), (99.95, 1, "100.0")] { assert_eq!(show(mm, Mm, p), t) }
        assert_eq!((said(30.0, Mm, 2), said(30.0, Inch, 2), short(100.0, Mm, 0), said(12.50, Mm, 2)), ("30 mm".into(), "1.181 in".into(), "100".into(), "12.5 mm".into()));
        assert_eq!(show(f64::NAN, Inch, 2), "–"); assert_eq!(show(f64::INFINITY, Mm, 2), "–");
    }
    #[test]
    fn what_is_shown_can_be_typed_again() {
        // every number the switch can show is read as the same number, so a field that is only passed through stays as it is
        for i in 0..20_000 { let mm = i as f64 * 0.0137 - 40.0;
            for u in [Mm, Inch] { let t = show(mm, u, 2); let again = read(&t, u).unwrap(); assert_eq!(show(again, u, 2), t); assert!((again - mm).abs() < if u == Mm { 0.00501 } else { 0.0128 }, "{t}"); } }
    }
    #[test]
    fn steps_are_those_of_a_ruler() {
        for (metric, inch) in [(2.0, 1.0 / 16.0), (1.0, 1.0 / 32.0), (0.5, 1.0 / 32.0), (10.0, 0.5), (5.0, 0.25), (0.1, 0.005), (0.2, 0.01), (100.0, 4.0)] { let s = step(metric, Inch) / INCH; assert!((s - inch).abs() < 1e-12, "{metric}: {s}") }
        assert_eq!(step(0.2, Mm), 0.2); assert_eq!(step(0.0, Inch), 0.0);
        assert!((nudge(1.03 * INCH, 2.0, true, Inch) / INCH - 1.0625).abs() < 1e-9); assert!((nudge(INCH, 2.0, true, Inch) / INCH - 1.0625).abs() < 1e-9); assert!((nudge(INCH, 2.0, false, Inch) / INCH - 0.9375).abs() < 1e-9);
        assert_eq!((nudge(5.0, 1.0, true, Mm), nudge(5.3, 1.0, false, Mm), nudge(0.2, 0.1, true, Mm), nudge(0.0, 1.0, false, Mm)), (6.0, 5.0, 0.3, -1.0));
        // a hundred steps up and down end where they began
        let mut v = 3.0 * INCH; for _ in 0..100 { v = nudge(v, 1.0, true, Inch) } for _ in 0..100 { v = nudge(v, 1.0, false, Inch) } assert!((v - 3.0 * INCH).abs() < 1e-9);
    }
    #[test]
    fn the_country_decides_first() {
        for t in ["en-US", "en_US.UTF-8", "es-US", "en-Latn-US", "US-US", "en-GB-u-ms-ussystem", "vai-LR"] { assert_eq!(starts_with(t), Inch, "{t}") }
        for t in ["en-GB", "de-DE", "en", "", "C", "C.UTF-8", "POSIX", "en-US-u-ms-metric", "en-US-u-ca-gregory-ms-uksystem", "us", "fr-CA", "x-us"] { assert_eq!(starts_with(t), Mm, "{t}") }
    }
    #[test]
    fn beside_the_metric_ones() {
        assert_eq!((ounces(11.35), ounces(1000.0), ounces(3000.0), ounces(450.0), ounces(452.0), ounces(453.6), feet(3770.0), feet(330_000.0), fahrenheit(200.0), fahrenheit(-40.0)), ("0.4 oz".into(), "2.2 lb".into(), "6.6 lb".into(), "15.9 oz".into(), "15.9 oz".into(), "1 lb".into(), "12.4 ft".into(), "1083 ft".into(), 392, -40));
        assert_eq!((area(1234.0, Mm), area(1234.0, Inch), volume(23_400.0, Mm), volume(23_400.0, Inch), volume(810.0, Mm)), (("12".into(), "cm²"), ("1.91".into(), "in²"), ("23.4".into(), "cm³"), ("1.428".into(), "in³"), ("0.81".into(), "cm³")));
    }
}
