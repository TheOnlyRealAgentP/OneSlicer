//! "More for this part": what Easy keeps folded, what comes out of the fold by itself, and the line that says what in it is not as usual.
//!
//! Question: {"check": `look.check`, "supports": {"on", "usual"}, "hold": {"now", "usual"} (`brim_type`), "seam": {"now", "usual", "by": what set it},
//! "extras": how many are on, "copies", "parts": how many lie on the plate, "obj": the part that is meant, "tight": room between copies in mm, "unit"}.
//!
//! Answer: {"line", "marked": something is not as usual, "out": [what stands outside of the fold], "copies": {"note", "fit"}, "seam": {"note", "options":
//! [{"id", "name", "on"}]}, "supports": note, "hold": note}.
use crate::{easy::{EXTRAS, STRENGTHS}, find::{self, Entry}, purpose::PURPOSES, ready::HANGS, units::{self, Unit}};
use serde_json::{Value, json};

/// (the engine's word, ours): where each layer begins
const SEAMS: [(&str, &str); 2] = [("aligned_back", "Back"), ("aligned", "Corner")];
fn seam_said(t: &str) -> &'static str {
    match t { "aligned_back" | "back" => "at the back", "aligned" => "at a corner", "nearest" => "where it is nearest", "random" => "at random places", _ => "as the preset has it" }
}
const HOLDS: [(&str, &str); 6] = [("auto_brim", "Auto"), ("no_brim", "Off"), ("outer_only", "On"), ("inner_only", "On"), ("outer_and_inner", "On"), ("brim_ears", "On")];

/// How many lie beside each other on the plate, as rectangles. The engine puts them closer when their shapes allow it, so this is said as "about".
pub fn fit(size: [f64; 2], bed: [f64; 2], gap: f64) -> usize {
    if size.iter().chain(&bed).any(|v| !v.is_finite() || *v <= 0.) { return 0 }
    let n = |w: f64, d: f64| (((bed[0] + gap) / (w + gap)).floor() * ((bed[1] + gap) / (d + gap)).floor()) as usize;
    n(size[0], size[1]).max(n(size[1], size[0])).min(999)
}

pub fn ask(q: &Value) -> Value {
    let u = Unit::of(q["unit"] == "in");
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let all: Vec<&Value> = q["check"]["parts"].as_array().into_iter().flatten().collect();
    let sum = |k: &str| all.iter().filter_map(|p| p[k].as_f64()).filter(|v| *v > HANGS).sum::<f64>();
    let (hangs, on, usual) = (sum("hangs"), q["supports"]["on"] == true, q["supports"]["usual"] == true);
    let area = |mm2: f64| { let (n, a) = units::area(mm2, u); format!("{n} {a}") };
    let extras = q["extras"].as_u64().unwrap_or(0);
    let copies = q["copies"].as_u64().unwrap_or(1).max(1);
    let (seam, seam_usual) = (text(&q["seam"]["now"]), text(&q["seam"]["usual"]));
    let (hold, hold_usual) = (text(&q["hold"]["now"]), text(&q["hold"]["usual"]));
    let held = |t: &str| HOLDS.iter().find(|h| h.0 == t).map_or("Auto", |h| h.1);
    let foot = all.iter().filter_map(|p| p["foot"].as_f64()).fold(f64::MAX, f64::min);

    // what the part needs, and what is on, stands where it can be seen
    let mut out: Vec<&str> = vec![];
    if !all.is_empty() && hangs > 0. || on != usual || on { out.push("supports"); }
    if held(&hold) != held(&hold_usual) || !all.is_empty() && foot < 100. && all.iter().any(|p| p["foot"].as_f64().unwrap_or(0.) < 100. && p["height"].as_f64().unwrap_or(0.) > 4. * p["foot"].as_f64().unwrap_or(0.).max(4.).sqrt()) { out.push("hold"); }
    if extras > 0 { out.push("extras"); }

    let mut said: Vec<String> = vec![];
    if copies > 1 { said.push(format!("{copies} copies")); }
    let by = text(&q["seam"]["by"]);
    if !seam.is_empty() && seam != seam_usual && by.is_empty() { said.push(format!("seam {}", seam_said(&seam))); }
    let marked = !said.is_empty();
    let rest: Vec<&str> = [("colors", if crate::colors::SHOWN { "colors" } else { "" }), ("copies", "copies"), ("ready", "a time to be ready"), ("seam", "seam"), ("extras", "extras"), ("supports", "supports"), ("hold", "hold on the plate")].into_iter().filter(|x| !x.1.is_empty() && !out.contains(&x.0)).map(|x| x.1).collect();
    let mut line = if marked { said.join(", ") } else { rest.join(", ") };
    if let Some(c) = line.get(..1).map(str::to_uppercase) { line.replace_range(..1, &c); }

    let size = all.iter().find(|p| q["obj"].is_null() || p["obj"] == q["obj"]).and_then(|p| Some([p["size"][0].as_f64()?, p["size"][1].as_f64()?]));
    let bed = q["check"]["bed"].as_array().filter(|b| b.len() == 4).map(|b| { let n = |i: usize| b[i].as_f64().unwrap_or(0.); [n(2) - n(0), n(3) - n(1)] });
    let fits = match (size, bed) { (Some(s), Some(b)) if q["parts"].as_u64().unwrap_or(1) <= 1 => fit(s, b, q["tight"].as_f64().unwrap_or(6.)), _ => 0 };
    let back = ["aligned_back", "back"];
    json!({
        "line": line, "marked": marked, "out": out,
        "copies": {"fit": fits, "note": if fits > 1 { format!("About {fits} fit on the plate") } else if fits == 1 { "One fits on the plate".into() } else { "Of the part that is chosen".to_string() }},
        "seam": {"note": if by.is_empty() { "Where each layer begins".to_string() } else { format!("Where each layer begins. Set by {by}") },
            "options": SEAMS.iter().map(|(id, name)| json!({"id": id, "name": name, "on": seam == *id || back.contains(id) && back.contains(&seam.as_str())})).chain([json!({"id": "paint", "name": "I show it", "on": false})]).collect::<Vec<_>>()},
        "supports": if all.is_empty() { String::new() } else if hangs <= 0. { "Nothing hangs here, so none are added".into() } else if on { format!("{} hang in the air. They are held", area(hangs)) } else { format!("{} hang in the air", area(hangs)) },
        "hold": if all.is_empty() || held(&hold) != "Auto" { "Edge around the first layer".to_string() } else if foot >= 100. { format!("Stands on {}", area(foot)) } else { format!("Stands on only {}", area(foot)) },
    })
}

/// What else Easy has, for the search over everything: (what it leads to, name, what it is, other words that people type)
const HERE: [(&str, &str, &str, &str); 9] = [
    ("for:", "What is it for?", "Picks strength, filament and way up", "purpose use assistant help choose recommend"),
    ("pull", "Which way does it pull?", "For a part that carries a load", "load direction layers force hook orientation way up"),
    ("fits", "Everything fits", "What is in the way of the print, with buttons that put it right", "check problem too tall large cut two halves pins lay flat turn orient overhang hangs air"),
    ("copies", "Copies", "How many of a part, or as many as fit", "number several duplicate clone multiply fill plate bed instances"),
    ("by", "Ready by", "The finest quality that is done in time", "time deadline finish clock hours schedule faster"),
    ("seam", "Seam", "Where each layer begins", "line zit start back corner"),
    ("supports", "Supports where needed", "Under what would print in the air", "overhang tree bridge easy to remove come off"),
    ("hold", "Hold on the plate", "Edge around the first layer", "brim stick adhesion warping loose comes off"),
    ("wrong", "What went wrong?", "A print failed: its likely causes", "doctor problem failed strings stringing warping gaps fix troubleshoot"),
];
/// only with several filaments: then they are on the screen
const COLORS: [(&str, &str, &str, &str); 2] = [
    ("colors:place", "Where the old color goes", "A purge tower, the inside of the part, or the printer's own purge", "tower purge waste wasted poop flush prime wipe spit throw away no tower color change filament"),
    ("colors:amount", "Color changes", "How much is purged at each change: Clean or Thrifty", "flushing volume bleed tint amount filament"),
];
/// {"q", "colors": several filaments are loaded} -> [{"do", "name", "note"}], the best first
pub fn search(q: &Value) -> Value {
    let uses: Vec<(String, &str, &str, &str)> = PURPOSES.iter().map(|p| (format!("for:{}", p.id), p.name, p.line, "what is it for"))
        .chain(STRENGTHS.iter().map(|s| (format!("strength:{}", s.0), s.1, s.2, "strength walls infill"))).chain(EXTRAS.iter().map(|e| (format!("extra:{}", e.0), e.1, e.2, "extras")))
        .chain(HERE.iter().chain(COLORS.iter().filter(|_| q["colors"] == true)).map(|h| (h.0.to_string(), h.1, h.2, h.3))).collect();
    let list: Vec<Entry> = uses.iter().map(|u| Entry { name: u.1, key: u.3, place: u.2, help: "" }).collect();
    Value::from(find::find(q["q"].as_str().unwrap_or(""), &list).into_iter().take(6).map(|i| json!({"do": uses[i].0, "name": uses[i].1, "note": uses[i].2})).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn q(part: Value) -> Value {
        let mut p = json!({"obj": 0, "foot": 2400., "hangs": 0., "height": 20., "size": [50., 30., 20.]}); for (k, v) in part.as_object().unwrap() { p[k] = v.clone(); }
        json!({"check": {"parts": [p], "bed": [0., 0., 220., 220.]}, "supports": {"on": false, "usual": false}, "hold": {"now": "auto_brim", "usual": "auto_brim"}, "seam": {"now": "aligned", "usual": "aligned", "by": ""}, "extras": 0, "copies": 1, "parts": 1})
    }
    const COPIES: &str = if crate::colors::SHOWN { "Colors, copies" } else { "Copies" };
    #[test]
    fn nothing_special() {
        let a = ask(&q(json!({})));
        assert_eq!((a["line"].as_str(), a["marked"].as_bool(), a["out"].clone()), (Some(format!("{COPIES}, a time to be ready, seam, extras, supports, hold on the plate").as_str()), Some(false), json!([])));
        assert_eq!((a["copies"]["note"].as_str(), a["supports"].as_str(), a["hold"].as_str()), (Some("About 24 fit on the plate"), Some("Nothing hangs here, so none are added"), Some("Stands on 24 cm\u{b2}")));
        assert_eq!(a["seam"]["options"][1], json!({"id": "aligned", "name": "Corner", "on": true}));
        for bad in [json!({}), json!({"check": {"parts": [{}], "bed": [1]}})] { assert!(ask(&bad)["line"].is_string()); }
    }
    #[test]
    fn what_is_needed_or_on_comes_out() {
        let mut x = q(json!({"hangs": 1200.})); assert_eq!(ask(&x)["out"], json!(["supports"])); assert_eq!(ask(&x)["supports"], "12 cm\u{b2} hang in the air");
        x = q(json!({})); x["supports"]["on"] = json!(true); x["extras"] = json!(2); x["hold"]["now"] = json!("outer_only"); let a = ask(&x);
        assert_eq!((a["out"].clone(), a["line"].as_str()), (json!(["supports", "hold", "extras"]), Some(format!("{COPIES}, a time to be ready, seam").as_str())));
        x = q(json!({"foot": 9., "height": 80.})); assert_eq!(ask(&x)["out"], json!(["hold"])); assert_eq!(ask(&q(json!({"foot": 9., "height": 4.})))["out"], json!([]));
        // a preset that always has supports is as usual, but they are on: one sees them
        x = q(json!({})); x["supports"] = json!({"on": true, "usual": true}); assert_eq!(ask(&x)["out"], json!(["supports"]));
    }
    #[test]
    fn what_is_not_as_usual_is_said() {
        let mut x = q(json!({})); x["copies"] = json!(4); x["seam"]["now"] = json!("aligned_back"); let a = ask(&x);
        assert_eq!((a["line"].as_str(), a["marked"].as_bool(), a["seam"]["options"][0]["on"].as_bool()), (Some("4 copies, seam at the back"), Some(true), Some(true)));
        x["seam"]["by"] = json!("Smooth look"); let a = ask(&x); assert_eq!((a["line"].as_str(), a["seam"]["note"].as_str()), (Some("4 copies"), Some("Where each layer begins. Set by Smooth look")));
        x["parts"] = json!(3); assert_eq!(ask(&x)["copies"]["note"], "Of the part that is chosen");
    }
    #[test]
    fn where_the_old_color_goes_is_found() {
        for w in ["tower", "purge", "waste", "poop", "flush", "no purge tower", "purge tower", "prime tower", "flushing"] { let a = search(&json!({"q": w, "colors": true})); assert!(a.as_array().unwrap().iter().any(|x| x["do"].as_str().unwrap().starts_with("colors:")), "{w}: {a}"); if w != "flushing" { assert_eq!(a[0]["do"], "colors:place", "{w}: {a}"); } }
        assert!(search(&json!({"q": "poop"})).as_array().unwrap().is_empty());
    }
    #[test]
    fn everything_in_easy_is_found() {
        let first = |t: &str| search(&json!({"q": t}))[0]["do"].as_str().unwrap_or("").to_string();
        for (t, d) in [("outdoors", "for:outdoors"), ("deadline", "by"), ("fill plate", "copies"), ("brim", "hold"), ("stringing", "wrong"), ("watertight", "extra:water"), ("too tall", "fits"), ("seam", "seam"), ("impact", "strength:impact"), ("what is it", "for:")] { assert_eq!(first(t), d, "{t}"); }
        assert_eq!(search(&json!({"q": "zzzz"})), json!([])); assert_eq!(search(&json!({})), json!([]));
    }
    #[test]
    fn beside_each_other() {
        assert_eq!([fit([50., 30.], [220., 220.], 6.), fit([230., 10.], [220., 220.], 6.), fit([220., 220.], [220., 220.], 6.), fit([0., 1.], [9., 9.], 1.), fit([1., 1.], [5000., 5000.], 0.)], [24, 0, 1, 0, 999]);
    }
}
