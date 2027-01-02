//! "Colors": what is said about the sections of a part, and about what the colors cost. The engine measures (`colors.sections`, `colors.costs`); the words are
//! here, for every platform the same. Nothing is named that the program can't know: it says "Tube, 10 mm", never "chimney".
//!
//! Question: {"cut": what `colors.sections` told, "costs": what `colors.costs` told, "filaments": [names], "slot": the filament that is used now, "picked":
//! [numbers of sections], "last": the section that was touched last, "unit", "sliced": the numbers are from a slice, "angle": of the slider}.
//! Answer: {"count", "rows": [{"n", "name", "note", "slot"}], "cost": {"title", "note"}, "hint" and "more" (others like the one that was touched): {"title", "text", "do", "button"} or null, "go": what the
//! main button says, "angle" and "edges": the slider in words, "here": what is lit while it is moved, "missing": filaments the printer does not have (asked with "printer": see `not_loaded`), "shown": whether Colors is there at all}.
use crate::{color::Rgb, cost::clock, units::{self, Unit}};
use serde_json::{Value, json};

/// The one switch for Colors, for the app and the page: off, and there is no row and no button for it anywhere.
pub const SHOWN: bool = true;
/// The tool that lays a typed word into the surface. Written, and not tested on every platform yet: off for 0.17.
pub const LETTERS: bool = false;

fn n(v: &Value, k: &str) -> f64 { v[k].as_f64().filter(|v| v.is_finite()).unwrap_or(0.) }

/// What kind of area it is and how large.
pub fn name(s: &Value, u: Unit) -> String {
    let short = |mm: f64| units::short(mm, u, if mm < 10. { 1 } else { 0 });
    let r: Vec<f64> = (0..3).map(|i| s["reach"][i].as_f64().unwrap_or(0.)).collect();
    match s["kind"].as_u64().unwrap_or(3) {
        1 => format!("Tube, {} {}", short(2. * n(s, "value")), u.name()),
        2 => format!("Hole, {} {}", short(2. * n(s, "value")), u.name()),
        k => format!("{}, {} \u{d7} {} {}", if k == 0 { "Flat" } else { "Curved" }, short(r[0]), short(r[1]), u.name()),
    }
}

/// Filaments of the project that nobody has put into the printer: of this material there is none in a color that is anywhere near. Nothing when the printer
/// does not tell its slots. "filaments": [{"type", "color"}], "slots": [{"material", "color" or "colors", "filled"}], "unit": "CFS".
pub fn not_loaded(q: &Value) -> Option<String> {
    let slots: Vec<&Value> = q["slots"].as_array()?.iter().filter(|s| s["filled"] != false).collect(); if slots.is_empty() { return None }
    // "PLA-CF" is no PLA, "PLA Basic" and "pla+" are
    let kind = |t: &str| t.trim().to_uppercase().split([' ', '+']).next().unwrap_or("").to_string();
    // (one black is as black as the other)
    let near = |a: &str, b: &str| match (Rgb::parse(a.get(..7).unwrap_or(a)), Rgb::parse(b.get(..7).unwrap_or(b))) { (Some(a), Some(b)) => { let at = |c: Rgb| { let l = c.lch(); let h = l.h.to_radians(); [l.l.max(0.25), l.c * h.cos(), l.c * h.sin()] }; at(a).iter().zip(at(b)).map(|(x, y)| (x - y).powi(2)).sum::<f64>().sqrt() < 0.13 } _ => true };
    let gone: Vec<usize> = q["filaments"].as_array()?.iter().enumerate().filter(|(_, f)| {
        let (k, color) = (kind(f["type"].as_str().unwrap_or("")), f["color"].as_str().unwrap_or(""));
        // what is not known is no reason to say anything
        !k.is_empty() && k != "MIXED" && !slots.iter().any(|s| { let m = kind(s["material"].as_str().unwrap_or("")); (m.is_empty() || m == k) && near(color, s["color"].as_str().or(s["colors"][0].as_str()).unwrap_or("")) })
    }).map(|(i, _)| i + 1).collect();
    let unit = q["unit"].as_str().filter(|t| !t.is_empty()).map_or("printer".to_string(), str::to_string);
    match gone.as_slice() { [] => None, [one] => Some(format!("Filament {one} is not in the {unit}.")), [most @ .., last] => Some(format!("Filaments {} and {last} are not in the {unit}.", most.iter().map(usize::to_string).collect::<Vec<_>>().join(", "))) }
}

/// A color for the filament that Colors adds: of some usual ones the one farthest from those that are there, and another hue sooner than a darker one. Between two greens
/// nobody sees what took the color.
pub fn unlike(have: &[&str]) -> &'static str {
    const USUAL: [&str; 7] = ["#FFFFFF", "#F4C20D", "#D9482B", "#2F6DB5", "#3C9A4B", "#E8792B", "#161616"];
    let at = |t: &str| Rgb::parse(t.get(..7).unwrap_or(t)).map(|c| { let l = c.lch(); let h = l.h.to_radians(); [l.l * 0.5, l.c * h.cos(), l.c * h.sin()] });
    let there: Vec<[f64; 3]> = have.iter().filter_map(|t| at(t)).collect();
    let away = |t: &str| at(t).map_or(0., |c| there.iter().map(|o| (0..3).map(|i| (c[i] - o[i]).powi(2)).sum::<f64>()).fold(f64::MAX, f64::min));
    USUAL.into_iter().fold((USUAL[0], -1.), |best, t| { let d = away(t); if d > best.1 + 1e-9 { (t, d) } else { best } }).0
}

pub struct Cost { pub changes: u64, pub grams: f64, pub seconds: f64 }
/// Out of what is thrown away and primed, and how long loading takes: an estimate. Held against slices of a boat with 1 and with about 160 and 200 changes on
/// an A1 and a K2 Plus: the changes within 3, the grams within 2, the time up to a fifth too short.
pub fn cost(c: &Value) -> Cost {
    let changes = c["changes"].as_u64().unwrap_or(0); if changes == 0 { return Cost { changes, grams: 0., seconds: 0. } }
    // a layer of the tower without a change, in mm³ and seconds: it grows up to the highest one
    const LAYER: (f64, f64) = (20., 4.5);
    let empty = if n(c, "prime") > 0. { (n(c, "highest") - n(c, "mixed")).max(0.) } else { 0. };
    // what the printer purges by itself is in no print file; what goes inside is not thrown away
    let purge = if c["itself"] == true || c["inside"] == true { 0. } else { n(c, "purge") };
    let all = purge + changes as f64 * n(c, "prime");
    // to the tower and back: what nobody has in a setting
    const WAY: f64 = 8.;
    Cost { changes, grams: (all + empty * LAYER.0) * n(c, "density") / 1000., seconds: changes as f64 * (n(c, "load") + WAY) + all / n(c, "flow").max(1.) + empty * LAYER.1 }
}

pub fn ask(q: &Value) -> Value {
    if let Some(have) = q["have"].as_array() { return json!({"color": unlike(&have.iter().filter_map(Value::as_str).collect::<Vec<_>>())}) }
    let u = Unit::of(q["unit"] == "in"); let cut = &q["cut"]; let (costs, sliced) = (&q["costs"], q["sliced"] == true);
    let count = cut["count"].as_u64().unwrap_or(0);
    let rows: Vec<Value> = cut["list"].as_array().into_iter().flatten().map(|s| {
        let (a, unit) = units::area(n(s, "area"), u); let like = s["alike"].as_u64().unwrap_or(0);
        json!({"n": s["n"], "name": name(s, u), "slot": s["slot"], "note": format!("{a} {unit}{}", match like { 0 => String::new(), 1 => " \u{b7} 1 more looks like it".into(), k => format!(" \u{b7} {k} more look like it") })})
    }).collect();
    let c = cost(costs); let about = if sliced { "" } else { "About " };
    let title = match (c.changes, costs["used"].as_array().map_or(0, Vec::len)) { (0, 0 | 1) => "One color".to_string(), (0, _) => "No changes".into(), (1, _) => "1 change".into(), (k, _) => format!("{about}{k} changes") };
    let note = if c.changes == 0 { "Nothing is thrown away".into() } else { let t = clock(c.seconds.max(60.)); if c.grams < 0.95 { format!("less than 1 g and {}{t} more", about.to_lowercase()) } else { format!("{about}{:.0} g and {t} more", c.grams) } };
    let note = if c.changes > 0 && costs["itself"] == true && !sliced { format!("{note}, and what the printer purges by itself") } else { note };
    let note = { let mut t = note; if let Some(c) = t.get(..1).map(str::to_uppercase) { t.replace_range(..1, &c) } t };
    // the cheaper way: one change at a height does the same
    let height = n(costs, "height"); let to = costs["slot"].as_u64().unwrap_or(0);
    let hint = if height > 0. && to > 0 && c.changes > 1 {
        let h = units::said(height, u, 1);
        json!({"title": "One change is enough", "text": format!("All of filament {to} is above {h}. Colored by height it changes once and not {} times, and it needs no tower.", c.changes), "do": format!("height:{height:.3}:{to}"), "button": "Color by height"})
    } else { Value::Null };
    // the ground inside of an A first, then what looks the same
    let touched = q["last"].as_i64().filter(|n| *n >= 0).and_then(|n| cut["list"].as_array()?.iter().find(|s| s["n"] == n)); let more = touched.and_then(|s| {
        let (level, alike) = (s["level"].as_u64().unwrap_or(0), s["alike"].as_u64().unwrap_or(0)); let them = |k: u64| if k == 1 { "Take it too".to_string() } else { format!("Take all {k}") };
        let offer = |title: String, text: &str, what: &str, button: String| Some(json!({"title": title, "text": text, "do": format!("{what}:{}", s["n"]), "button": button}));
        let letters = s["letters"]["tops"].as_u64().unwrap_or(0);
        if letters > 1 { offer(format!("{letters} areas stand out of the same ground"), "Letters, or a pattern. Their sides come along.", "letters", format!("Take all {letters}")) }
        else if letters == 1 { offer("It stands out of its ground".into(), "With its sides the color is seen from everywhere.", "letters", "Take its sides too".into()) }
        else if s["hole"].is_object() { offer("It is a hole".into(), "Its steps and its floor belong to it.", "hole", "Take all of it".into()) }
        else if level > 0 { offer(format!("{level} more {} level with it", if level == 1 { "lies" } else { "lie" }), "The same height, and they look the same way.", "level", them(level)) }
        else if alike > 0 { offer(format!("{alike} more {} like it", if alike == 1 { "looks" } else { "look" }), "The same kind and the same size, somewhere else on the part.", "alike", them(alike)) } else { None }
    }).unwrap_or(Value::Null);
    let picked = q["picked"].as_array().map_or(0, Vec::len);
    let angle = q["angle"].as_f64().filter(|v| v.is_finite()).unwrap_or(30.).clamp(1., 90.);
    let here = cut["here"].as_i64().and_then(|n| cut["list"].as_array()?.iter().find(|s| s["n"] == n)).map(|s| { let (a, unit) = units::area(n(s, "area"), u); format!("Lit now: {}, {a} {unit}", name(s, u)) });
    json!({"shown": SHOWN, "letters": LETTERS, "missing": not_loaded(&q["printer"]), "angle": format!("{angle:.0}\u{b0}"), "edges": format!("A color stops where the part bends by more than {angle:.0}\u{b0}."), "here": here, "count": match count { 0 => String::new(), 1 => "1 section".into(), k => format!("{k} sections") }, "rows": rows, "cost": {"title": title, "note": note}, "hint": hint, "more": more, "go": match picked { 0 => "Choose some".to_string(), 1 => "Color 1 section".into(), k => format!("Color {k} sections") }})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_filament_is_seen_beside_the_first() {
        let color = |have: Value| ask(&json!({"have": have}))["color"].as_str().unwrap().to_string();
        assert_eq!(color(json!(["#26A69A"])), "#D9482B");   // the green every new project begins with
        assert_eq!(color(json!(["#FFFFFF"])), "#161616"); assert_eq!(color(json!(["#000000FF"])), "#FFFFFF");
        assert_eq!(color(json!([])), "#FFFFFF"); assert_eq!(color(json!(["", "none"])), "#FFFFFF");
        for have in ["#26A69A", "#F4C20D", "#D9482B", "#2F6DB5", "#808080"] { assert_ne!(color(json!([have])), have); }
    }

    #[test]
    fn only_what_can_be_measured() {
        let s = |kind: u64, value: f64, reach: [f64; 3]| json!({"n": 0, "kind": kind, "value": value, "reach": reach, "area": 410., "alike": 0});
        assert_eq!(name(&s(1, 5., [20., 10., 10.]), Unit::Mm), "Tube, 10 mm"); assert_eq!(name(&s(2, 2.1, [5., 4., 4.]), Unit::Mm), "Hole, 4.2 mm"); assert_eq!(name(&s(0, 3., [60., 31.2, 0.]), Unit::Mm), "Flat, 60 \u{d7} 31 mm"); assert_eq!(name(&s(3, 0., [23.4, 18., 9.]), Unit::Mm), "Curved, 23 \u{d7} 18 mm");
        assert!(name(&s(1, 12.7, [1.; 3]), Unit::Inch).ends_with(" in")); assert!(name(&json!({}), Unit::Mm).starts_with("Curved"));
        let a = ask(&json!({"cut": {"count": 23, "list": [{"n": 3, "kind": 0, "value": 1., "reach": [20., 10., 0.], "area": 200., "alike": 2, "slot": 2}]}})); assert_eq!((a["count"].as_str(), a["rows"][0]["note"].as_str(), a["rows"][0]["slot"].as_u64()), (Some("23 sections"), Some("2 cm\u{b2} \u{b7} 2 more look like it"), Some(2)));
    }
    #[test]
    fn the_angle_and_what_is_lit() {
        let a = ask(&json!({"angle": 12., "cut": {"count": 2, "here": 1, "list": [{"n": 0}, {"n": 1, "kind": 0, "reach": [20., 10., 0.], "area": 200.}]}}));
        assert_eq!((a["angle"].as_str(), a["edges"].as_str(), a["here"].as_str()), (Some("12\u{b0}"), Some("A color stops where the part bends by more than 12\u{b0}."), Some("Lit now: Flat, 20 \u{d7} 10 mm, 2 cm\u{b2}")));
        let a = ask(&json!({"cut": {"here": 7, "list": []}})); assert_eq!((a["angle"].as_str(), a["here"].is_null()), (Some("30\u{b0}"), true));
    }
    #[test]
    fn more_of_the_same() {
        let l = json!([{"n": 0, "level": 3, "alike": 1}, {"n": 1, "level": 0, "alike": 1}, {"n": 2}]); let m = |n: i64| ask(&json!({"cut": {"list": l}, "last": n}))["more"].clone();
        assert_eq!((m(0)["title"].as_str(), m(0)["do"].as_str(), m(0)["button"].as_str()), (Some("3 more lie level with it"), Some("level:0"), Some("Take all 3"))); assert_eq!((m(1)["title"].as_str(), m(1)["button"].as_str()), (Some("1 more looks like it"), Some("Take it too"))); assert!(m(2).is_null() && m(-1).is_null() && m(9).is_null());
    }
    #[test]
    fn as_the_slices_of_the_boat_were() {
        // (what the engine counted, grams and minutes more than in one color when it was sliced)
        let q = |changes: u64, mixed: u64, highest: u64, purge: f64, flow: f64, itself: bool| cost(&json!({"changes": changes, "mixed": mixed, "highest": highest, "purge": purge, "prime": 45., "density": 1.24, "load": 54., "flow": flow, "itself": itself}));
        for (c, grams, minutes) in [(q(1, 0, 79, 148.8, 21., false), 2.0, 6.), (q(161, 161, 252, 16380.6, 21., false), 29.6, 230.), (q(1, 0, 79, 200., 18., true), 1.9, 7.), (q(200, 200, 252, 28449.9, 18., true), 13.3, 239.)] {
            assert!((c.grams - grams).abs() < 2.5, "{} g, it was {grams}", c.grams); assert!((c.seconds / 60. - minutes).abs() < minutes * 0.2 + 1., "{} min, it was {minutes}", c.seconds / 60.);
        }
        let itself = ask(&json!({"costs": {"changes": 3, "prime": 45., "density": 1.24, "load": 54., "flow": 18., "highest": 20, "mixed": 2, "itself": true, "used": [1, 2]}})); assert!(itself["cost"]["note"].as_str().unwrap().ends_with("more, and what the printer purges by itself"), "{itself}");
    }
    #[test]
    fn what_the_printer_does_not_have() {
        let q = |filaments: Value, slots: Value| not_loaded(&json!({"filaments": filaments, "slots": slots, "unit": "CFS"}));
        let slots = json!([{"material": "PLA", "color": "#F4C20D", "filled": true}, {"material": "PLA Basic", "colors": ["#101010"]}, {"material": "PETG", "color": "#D9482B"}, {"material": "PLA", "color": "#2F6DB5", "filled": false}]);
        assert_eq!(q(json!([{"type": "PLA", "color": "#F0C010FF"}, {"type": "PLA+", "color": "#000000"}]), slots.clone()), None);
        assert_eq!(q(json!([{"type": "PLA", "color": "#F4C20D"}, {"type": "PLA", "color": "#2F6DB5"}]), slots.clone()).as_deref(), Some("Filament 2 is not in the CFS."), "that slot is empty");
        assert_eq!(q(json!([{"type": "PLA-CF", "color": "#101010"}, {"type": "PETG", "color": "#D9482B"}, {"type": "PLA", "color": "#D9482B"}]), slots.clone()).as_deref(), Some("Filaments 1 and 3 are not in the CFS."));
        assert_eq!(q(json!([{"type": "PLA", "color": "#F4C20D"}]), json!([])), None); assert_eq!(q(json!([{"type": "PLA", "color": "#F4C20D"}]), json!([{"material": "", "color": ""}])), None); assert_eq!(not_loaded(&json!({})), None); assert_eq!(not_loaded(&json!(null)), None);
    }
    #[test]
    fn letters_and_holes_come_first() {
        let m = |x: Value| { let mut s = json!({"n": 4, "level": 3, "alike": 2}); for (k, v) in x.as_object().unwrap() { s[k] = v.clone(); } ask(&json!({"cut": {"list": [s]}, "last": 4}))["more"].clone() };
        let a = m(json!({"letters": {"count": 15, "tops": 3}})); assert_eq!((a["title"].as_str(), a["do"].as_str(), a["button"].as_str()), (Some("3 areas stand out of the same ground"), Some("letters:4"), Some("Take all 3")));
        assert_eq!(m(json!({"letters": {"count": 5, "tops": 1}}))["button"], "Take its sides too"); assert_eq!(m(json!({"hole": {"count": 2, "tops": 1}}))["do"], "hole:4"); assert_eq!(m(json!({}))["do"], "level:4");
    }
    #[test]
    fn what_it_costs_is_an_estimate() {
        let c = json!({"changes": 96, "mixed": 96, "purge": 8000., "prime": 30., "density": 1.24, "load": 30., "flow": 12., "used": [1, 2], "height": 0., "slot": 0});
        let a = ask(&json!({"costs": c})); assert_eq!((a["cost"]["title"].as_str(), a["hint"].is_null()), (Some("About 96 changes"), true)); assert!(a["cost"]["note"].as_str().unwrap().starts_with("About 13 g and 1 h "), "{}", a["cost"]["note"]);
        assert_eq!(ask(&json!({"costs": c, "sliced": true}))["cost"]["title"], "96 changes");
        let a = ask(&json!({})); assert_eq!((a["cost"]["title"].as_str(), a["cost"]["note"].as_str(), a["go"].as_str()), (Some("One color"), Some("Nothing is thrown away"), Some("Choose some")));
        let mut one = c.clone(); one["changes"] = json!(1); one["purge"] = json!(100.); one["prime"] = json!(0.); assert_eq!(ask(&json!({"costs": one}))["cost"]["note"], "Less than 1 g and about 1 min more");
    }
    #[test]
    fn one_change_at_a_height() {
        let a = ask(&json!({"costs": {"changes": 6, "height": 3., "slot": 2, "used": [1, 2], "purge": 600., "density": 1.24, "load": 30., "flow": 12.}, "picked": [1, 4]}));
        assert_eq!((a["hint"]["title"].as_str(), a["hint"]["text"].as_str(), a["hint"]["do"].as_str(), a["go"].as_str()), (Some("One change is enough"), Some("All of filament 2 is above 3 mm. Colored by height it changes once and not 6 times, and it needs no tower."), Some("height:3.000:2"), Some("Color 2 sections")));
    }
}
