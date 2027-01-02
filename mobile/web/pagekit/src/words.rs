//! What the page says: numbers with units, warnings with a way out, honest messages.
use serde_json::Value;
pub use crate::preset_files::printer_name;

/// 32 min, 1 h 52 min, 2 d 3 h
pub fn clock(seconds: f64) -> String {
    let m = (seconds.max(0.) / 60.).round() as u64;
    match (m / 1440, m / 60 % 24, m % 60) {
        (0, 0, 0) => "under 1 min".into(),
        (0, 0, m) => format!("{m} min"),
        (0, h, m) => format!("{h} h {m} min"),
        (d, h, _) => format!("{d} d {h} h"),
    }
}

/// As many digits as asked for, without zeros at the end.
pub fn number(v: f64, digits: usize) -> String {
    let t = format!("{v:.digits$}");
    if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t }
}

pub fn megabytes(bytes: f64) -> String {
    if bytes < 950_000. { format!("{} KB", number((bytes / 1000.).max(1.), 0)) } else { format!("{} MB", number(bytes / 1e6, if bytes < 1e7 { 1 } else { 0 })) }
}

pub fn escape(t: &str) -> String {
    let mut out = String::with_capacity(t.len() + 8);
    for c in t.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// A preset's name without the printer behind the @, and without the engine's word for a changed one: the page marks that itself.
pub fn short_preset(name: &str) -> &str {
    name.trim_start().trim_start_matches("(modified)").split('@').next().unwrap_or(name).trim()
}

/// How long ago something was, from two times in milliseconds.
pub fn ago(now: f64, then: f64) -> String {
    let m = ((now - then) / 60_000.).max(0.) as u64;
    match m { 0 => "just now".into(), 1..60 => format!("{m} min ago"), 60..1440 => format!("{} h ago", m / 60), 1440..2880 => "yesterday".into(), _ => format!("{} days ago", m / 1440) }
}

pub fn file_kind(name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    ["stl", "3mf", "obj", "amf", "step", "stp", "drc", "zip"].into_iter().find(|e| n.ends_with(&format!(".{e}")))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Bad,
    Warn,
    Info,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub tone: Tone,
    pub title: String,
    pub text: String,
    /// (what the button does, what it says)
    pub fixes: Vec<(String, String)>,
}

impl Notice {
    pub fn new(tone: Tone, title: &str, text: impl Into<String>, fixes: &[(&str, &str)]) -> Notice {
        Notice { tone, title: title.into(), text: text.into(), fixes: fixes.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() }
    }
}

/// Before a file is opened: is it something the page can read, and does this device have a chance with it?
/// `limit`: MB the engine may take, see `heap_limit`.
pub fn before_opening(name: &str, bytes: f64, limit: f64) -> Result<Option<Notice>, Notice> {
    let Some(kind) = file_kind(name) else {
        let ending = name.rsplit_once('.').map_or("", |x| x.1).to_lowercase();
        return Err(match ending.as_str() {
            "gcode" => Notice::new(Tone::Bad, "This is a finished print file", "The page opens models: STL, 3MF, STEP, OBJ, AMF, and ZIP files with such models. Its settings can be saved as your own presets: under “My presets”.", &[("own-presets", "My presets")]),
            _ => Notice::new(Tone::Bad, "This kind of file cannot be opened", "The page opens models: STL, 3MF, STEP, OBJ, AMF, and ZIP files with such models.", &[]),
        });
    };
    if bytes < 1. {
        return Err(Notice::new(Tone::Bad, "The file is empty", format!("{name} has no content."), &[]));
    }
    // measured: an open model takes about 8 times the size of its binary STL, slicing it 20 to 40 times, on top of 230 MB for the engine;
    // a 3MF is packed about 5 times, an OBJ is text
    let mb = bytes / 1e6 * if kind == "3mf" { 5. } else if kind == "obj" { 0.7 } else if kind == "amf" { 0.3 } else if kind == "zip" { 0.05 } else { 1. };
    if 230. + mb * 8. > limit {
        return Err(Notice::new(Tone::Bad, "This file is too large here", format!("{} needs more memory than a page gets on this device. Make the model coarser, or use the program on a computer or tablet.", megabytes(bytes)), &[]));
    }
    if 230. + mb * 35. > limit {
        return Ok(Some(Notice::new(Tone::Warn, "This may be too much for this device", format!("{} is a lot here: slicing it can need more memory than a page gets. If it does, make the model coarser and try again.", megabytes(bytes)), &[])));
    }
    Ok(None)
}

/// How many triangles the engine can take and slice with that limit, and how many it can at least show (see `before_opening`; a triangle has 50 bytes there).
pub fn triangles_that_fit(limit: f64) -> (f64, f64) {
    let of = |times: f64| ((limit - 230.) / times * 1e6 / 50.).floor();
    (of(35.), of(8.))
}

/// MB the engine may take on a device with that many GB (0: the browser does not tell). The page needs about 700 MB more around it, and the
/// system wants its share; what is in the engine's way then ends in a message, not in a dead page.
/// iPhones and iPads (`apple`) do not tell either, and WebKit's own reports speak of a few hundred MB to a little over 1 GB before the page is ended.
pub fn heap_limit(memory: f64, apple: bool) -> f64 {
    if apple { 1280. } else if memory == 0. { 4096. } else if memory <= 2. { 900. } else if memory <= 4. { 1280. } else if memory < 8. { 2048. } else { 4096. }
}

/// Does this error mean that the memory was used up?
/// The engine's words without the sentences that send the person to a place this page does not have.
pub fn for_here(t: &str) -> String {
    t.split_inclusive(['.', '\n']).filter(|s| !s.contains("Preferences")).collect::<String>().trim().to_string()
}

pub fn out_of_memory(raw: &str) -> bool {
    let t = raw.to_lowercase();
    ["memory", "bad_alloc", "oom", "enlarge"].iter().any(|w| t.contains(w)) && !t.contains("out of bounds")
}

/// Not a word of the engine: it said nothing at all at the start.
pub const NO_ANSWER: &str = "no answer";

/// What stopped the engine, in words for people. `heap` and `limit`: MB it had last, and could have.
pub fn why_it_stopped(raw: &str, heap: f64, limit: f64) -> Notice {
    if raw == NO_ANSWER { return Notice::new(Tone::Info, "The engine was started again", "It did not answer at first. Nothing is lost.", &[]) }
    if out_of_memory(raw) || heap > limit * 0.6 {
        return Notice::new(Tone::Bad, "Not enough memory", "The model is too big for what this page gets on this device. Make it coarser or smaller, or slice it on a computer or tablet. Your settings are kept.", &[]);
    }
    Notice::new(Tone::Bad, "The slicing engine stopped", "That should not happen. It has been started again and your settings are kept. Open the model again; if it stops at the same place, the model itself may be the reason.", &[])
}

/// The page was ended in the middle of its work the last time it was open.
pub fn ended_last_time(what: &str) -> Notice {
    Notice::new(Tone::Warn, "The page ended while it was working", format!("Last time it stopped at {what}. If you did not close it yourself, this device ran out of memory: close other tabs, or make the model coarser or smaller."), &[])
}

/// A size in percent as people type it; nothing for what makes no sense.
pub fn percent(t: &str) -> Option<f64> {
    t.trim().trim_end_matches('%').trim().replace(',', ".").parse::<f64>().ok().filter(|v| (1. ..=10000.).contains(v))
}

/// A text with lengths and areas in mm in it, in what the person measures in. Speeds (mm/s) and flows stay.
pub fn measured(t: &str, unit: crate::units::Unit) -> String {
    if unit == crate::units::Unit::Mm { return t.into() }
    let (mut out, mut rest) = (String::new(), t);
    while let Some(at) = rest.find(" mm") {
        let (front, back) = (&rest[..at], &rest[at + 3..]);
        let from = front.rfind(|c: char| !(c.is_ascii_digit() || c == '.')).map_or(0, |i| i + front[i..].chars().next().map_or(1, char::len_utf8));
        let square = back.starts_with('\u{b2}');
        let ends = square || !back.starts_with(|c: char| c.is_alphanumeric() || "/\u{b3}\u{b2}".contains(c));
        match front[from..].parse::<f64>() {
            Ok(v) if ends => {
                let said = if square { let (n, u) = crate::units::area(v, unit); format!("{n} {u}") } else { crate::units::said(v, unit, 1) };
                out += &front[..from];
                out += &said;
                rest = if square { &back['\u{b2}'.len_utf8()..] } else { back };
            }
            _ => { out += &rest[..at + 3]; rest = back; }
        }
    }
    out + rest
}

/// The angles (degrees around x, then y, then z, as the engine keeps them) after a quarter turn around an axis of the plate.
pub fn quarter(deg: [f64; 3], axis: usize) -> [f64; 3] {
    let [(sa, ca), (sb, cb), (sc, cc)] = deg.map(|d| d.to_radians().sin_cos());
    let m = [[cc * cb, cc * sb * sa - sc * ca, cc * sb * ca + sc * sa], [sc * cb, sc * sb * sa + cc * ca, sc * sb * ca - cc * sa], [-sb, cb * sa, cb * ca]];
    let neg = |r: [f64; 3]| r.map(|v| -v);
    let m = match axis { 0 => [m[0], neg(m[2]), m[1]], 1 => [m[2], m[1], neg(m[0])], _ => [neg(m[1]), m[0], m[2]] };
    let flat = m[2][0].abs() > 1. - 1e-9;   // straight up or down: the turn around x says it all
    let r = [if flat { (-m[1][2]).atan2(m[1][1]) } else { m[2][1].atan2(m[2][2]) }, (-m[2][0]).clamp(-1., 1.).asin(), if flat { 0. } else { m[1][0].atan2(m[0][0]) }];
    r.map(|v| { let d = v.to_degrees(); if d.abs() < 1e-9 { 0. } else { d } })
}

/// The notices for what lies on the plate, from the engine's check.
pub fn plate_notices(check: &Value, supports: bool) -> Vec<Notice> {
    let parts = check["parts"].as_array().cloned().unwrap_or_default();
    let max = check["height"].as_f64().unwrap_or(0.);
    let name = |p: &Value| p["name"].as_str().unwrap_or("The part").trim_end_matches(".stl").to_string();
    let f = |p: &Value, k: &str| p[k].as_f64().unwrap_or(0.);
    let mut out = vec![];
    if let Some(t) = parts.iter().find(|p| max > 1. && f(p, "height") > max + 0.01) {
        let share = (max / f(t, "height") * 100.).floor();
        out.push(Notice::new(Tone::Bad, "Too tall for this printer", format!("{} is {} mm high, the printer reaches {} mm.", name(t), number(f(t, "height"), 0), number(max, 0)), &[(&format!("shrink:{}:{share}", t["obj"]), &format!("Make it {share} % as large"))]));
    } else if let Some(o) = parts.iter().find(|p| p["outside"] == true) {
        out.push(Notice::new(Tone::Bad, "Not fully on the plate", format!("{} reaches over the edge.", name(o)), &[("arrange", "Move it onto the plate")]));
    }
    // only what the engine's check counts: bridges and narrow ledges print without help
    if let Some(h) = parts.iter().filter(|p| !supports && f(p, "hangs") > 100.).min_by(|a, b| f(a, "from").total_cmp(&f(b, "from"))) {
        out.push(Notice::new(Tone::Warn, "Part of it hangs in the air", format!("{}: from {} mm up there is nothing under {} mm² of it.", name(h), number(f(h, "from"), 1), number(f(h, "hangs"), 0)), &[("supports:on", "Turn on supports"), ("laydown", "Lay it flat")]));
    }
    out
}

/// What the look through the finished print file found (check.rs): what would spoil the print, and what is worth a look.
pub fn check_notices(check: &Value) -> Vec<Notice> {
    check["troubles"].as_array().into_iter().flatten().map(|t| {
        let stop = t["stop"] == true;
        let fix: Vec<(String, String)> = t["set"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((format!("check-set:{k}:{}", v.as_str()?), t["do"].as_str()?.to_string()))).collect();
        Notice { fixes: fix, ..Notice::new(if stop { Tone::Bad } else { Tone::Warn }, if stop { "Don't print this yet" } else { "Worth a look before you print" }, t["text"].as_str().unwrap_or(""), &[]) }
    }).collect()
}

/// The engine's warnings about the slice, at most three. When supports would help, one press does it.
pub fn slice_notices(warnings: &Value, supports: bool) -> Vec<Notice> {
    warnings.as_array().into_iter().flatten().filter_map(Value::as_str).filter(|w| !w.trim().is_empty()).take(3).map(|w| {
        let low = w.to_lowercase();
        let hangs = !supports && ["cantilever", "enable support", "floating region"].iter().any(|x| low.contains(x));
        let mut l = w.trim().lines();
        Notice::new(Tone::Warn, if hangs { "Part of it hangs in the air" } else { l.next().unwrap_or("") }, if hangs { w.trim().to_string() } else { l.collect::<Vec<_>>().join(" ") }, if hangs { &[("supports-slice", "Turn on supports and slice again")] } else { &[] })
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn lengths_in_a_text() {
        use crate::units::Unit::{Inch, Mm};
        let t = "Mast is 301 mm high, the printer reaches 254 mm.";
        assert_eq!((measured(t, Mm).as_str(), measured(t, Inch).as_str()), (t, "Mast is 11.85 in high, the printer reaches 10 in."));
        assert_eq!(measured("a: from 46.2 mm up there is nothing under 2400 mm\u{b2} of it.", Inch), "a: from 1.819 in up there is nothing under 3.72 in\u{b2} of it.");
        for same in ["", " mm", "wide mm", "50 mm/s", "12 mm\u{b3}/s", "12 mm\u{b3}", "3 mmx", "\u{e4} mm", "1.2.3 mm"] { assert_eq!(measured(same, Inch), same); }
        assert_eq!(measured("\u{e4}25.4 mm", Inch), "\u{e4}1 in");
    }

    #[test]
    fn what_the_check_found() {
        assert!(check_notices(&json!(null)).is_empty() && check_notices(&json!({"stop": false, "troubles": []})).is_empty());
        let l = check_notices(&json!({"troubles": [{"stop": true, "text": "The skirt lies up to 11.1 mm beside the plate.", "set": {"skirt_loops": "0"}, "do": "No skirt"}, {"stop": false, "text": "x", "set": null, "do": ""}]}));
        assert!(l[0].tone == Tone::Bad && l[1].tone == Tone::Warn && l[1].fixes.is_empty()); assert_eq!(l[0].fixes, [("check-set:skirt_loops:0".to_string(), "No skirt".to_string())]);
    }

    #[test]
    fn times_and_numbers() {
        assert_eq!([0., 29., 90., 3599., 6720., 90000.].map(clock), ["under 1 min", "under 1 min", "2 min", "1 h 0 min", "1 h 52 min", "1 d 1 h"]);
        assert_eq!([number(12.3093, 1), number(5.0, 2), number(100., 0), number(0.2, 2)], ["12.3", "5", "100", "0.2"]);
        assert_eq!([megabytes(400.), megabytes(15.2e6), megabytes(1.25e6)], ["1 KB", "15 MB", "1.2 MB"]);
    }

    #[test]
    fn names_of_printers() {
        assert_eq!(printer_name("Bambu Lab A1 0.4 nozzle"), ("Bambu Lab A1".into(), 0.4));
        assert_eq!(printer_name("Creality K1C (0.6 mm nozzle)"), ("Creality K1C".into(), 0.6));
        assert_eq!(printer_name("Voron 2.4 350"), ("Voron 2.4 350".into(), 0.4));
        assert_eq!(printer_name(""), (String::new(), 0.4));
        assert_eq!(short_preset("0.20mm Standard @BBL A1"), "0.20mm Standard");
    }

    #[test]
    fn no_way_to_a_place_that_is_not_here() {
        assert_eq!(for_here("Too hot. Otherwise it may clog. If you still want to print, you can enable the option in Preferences / Control / Slicing."), "Too hot. Otherwise it may clog.");
        assert_eq!(for_here("No layers were detected."), "No layers were detected.");
    }

    #[test]
    fn how_long_ago() {
        let at = |min: f64| ago(1e12, 1e12 - min * 60_000.);
        assert_eq!([0.5, 5., 125., 1500., 9000., -5.].map(at), ["just now", "5 min ago", "2 h ago", "yesterday", "6 days ago", "just now"].map(String::from));
    }

    #[test]
    fn nothing_from_a_file_becomes_code() {
        assert_eq!(escape("<img src=x onerror='a'>\"&"), "&lt;img src=x onerror=&#39;a&#39;&gt;&quot;&amp;");
    }

    #[test]
    fn files() {
        let (small, large) = (heap_limit(4., false), heap_limit(8., false));
        assert_eq!((small, large, heap_limit(0., false), heap_limit(2., false)), (1280., 4096., 4096., 900.));
        assert_eq!(before_opening("a.STL", 1e6, small), Ok(None));
        assert_eq!(before_opening("a.step", 1e6, small), Ok(None));
        assert_eq!((file_kind("Lid.STP"), file_kind("a.svg")), (Some("stp"), None));
        assert!(before_opening("a.gcode.3mf", 1e6, small).is_ok());
        assert!(before_opening("noending", 1e6, small).is_err());
        assert!(before_opening("a.stl", 0., small).unwrap_err().title.contains("empty"));
        // the Benchy (11 MB) and the ball (15 MB) are fine with 4 GB, 40 MB may not be, 200 MB is not
        assert_eq!(before_opening("a.stl", 11.3e6, small), Ok(None));
        assert_eq!(before_opening("a.stl", 15.2e6, small), Ok(None));
        assert!(before_opening("a.stl", 40e6, small).unwrap().is_some());
        assert!(before_opening("a.stl", 200e6, small).unwrap_err().title.contains("too large"));
        assert!(before_opening("a.stl", 200e6, large).unwrap().is_some());
        assert_eq!(before_opening("a.stl", 40e6, large), Ok(None));
        assert!(before_opening("a.stl", 600e6, large).is_err());
        assert_eq!((triangles_that_fit(small), triangles_that_fit(large)), ((600e3, 2625e3), (2209142., 9665e3)));
    }

    #[test]
    fn sizes_as_people_type_them() {
        assert_eq!(["50", " 50 %", "12,5", "0", "-3", "1e9", "", "big"].map(percent), [Some(50.), Some(50.), Some(12.5), None, None, None, None, None]);
    }

    #[test]
    fn quarter_turns_go_around_the_axes_of_the_plate() {
        let near = |a: [f64; 3], b: [f64; 3]| assert!(a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-6), "{a:?} {b:?}");
        near(quarter([0.; 3], 2), [0., 0., 90.]);
        near(quarter([0.; 3], 0), [90., 0., 0.]);
        // where the corners of a part end up: turned by the matrix of the angles, and by hand
        let turn = |d: [f64; 3], p: [f64; 3]| {
            let [(sa, ca), (sb, cb), (sc, cc)] = d.map(|x| x.to_radians().sin_cos());
            let p = [p[0], ca * p[1] - sa * p[2], sa * p[1] + ca * p[2]];
            let p = [cb * p[0] + sb * p[2], p[1], -sb * p[0] + cb * p[2]];
            [cc * p[0] - sc * p[1], sc * p[0] + cc * p[1], p[2]]
        };
        for start in [[0., 0., 90.], [30., 0., 45.], [10., 90., 0.], [5., -90., 40.], [120., 33., -170.], [90., 0., 90.]] {
            for p in [[1., 2., 3.], [-4., 0.5, 2.]] {
                let q = turn(start, p);
                near(turn(quarter(start, 0), p), [q[0], -q[2], q[1]]);
                near(turn(quarter(start, 1), p), [q[2], q[1], -q[0]]);
                near(turn(quarter(start, 2), p), [-q[1], q[0], q[2]]);
                let mut r = start;
                for _ in 0..4 { r = quarter(r, 0); }
                near(turn(r, p), q);
            }
        }
    }

    #[test]
    fn honest_about_memory() {
        assert_eq!(why_it_stopped("Aborted(Cannot enlarge memory arrays)", 0., 4096.).title, "Not enough memory");
        assert_eq!(why_it_stopped("std::bad_alloc", 300., 4096.).title, "Not enough memory");
        assert_eq!(why_it_stopped("RuntimeError: unreachable", 1000., 1280.).title, "Not enough memory");
        assert_eq!(why_it_stopped("memory access out of bounds", 400., 1280.).title, "The slicing engine stopped");
    }

    #[test]
    fn a_warning_has_a_way_out() {
        let c = |v: Value| json!({"height": 256, "parts": [v]});
        assert!(plate_notices(&c(json!({"name": "a", "height": 20, "hangs": 100})), false).is_empty());
        let hang = c(json!({"name": "a.stl", "height": 20, "hangs": 2400, "from": 46.2}));
        let n = plate_notices(&hang, false);
        assert_eq!((n.len(), n[0].text.as_str(), n[0].fixes[0].0.as_str()), (1, "a: from 46.2 mm up there is nothing under 2400 mm² of it.", "supports:on"));
        assert!(plate_notices(&hang, true).is_empty());
        let tall = plate_notices(&c(json!({"obj": 0, "name": "a.stl", "height": 512, "outside": true})), false);
        assert_eq!((tall.len(), tall[0].fixes[0].0.as_str()), (1, "shrink:0:50"));
        assert!(plate_notices(&Value::Null, false).is_empty());
        let said = json!(["It seems object a has floating cantilever. Please re-orient the object or enable support generation.", "", "Other\nmore"]);
        let n = slice_notices(&said, false);
        assert_eq!((n.len(), n[0].fixes.len(), n[1].title.as_str(), n[1].text.as_str(), n[1].fixes.len()), (2, 1, "Other", "more", 0));
        assert!(slice_notices(&said, true)[0].fixes.is_empty() && slice_notices(&Value::Null, false).is_empty());
    }
}
