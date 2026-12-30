//! What to say about a file that was made ready to print by itself: in plain words, the worst first.

use serde_json::{Value, json};

fn number(value: &Value, key: &str) -> f64 {
    value.get(key).and_then(Value::as_f64).filter(|n| n.is_finite()).unwrap_or(0.)
}
fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default().trim()
}
fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}
fn short(name: &str) -> String {
    let name = if name.is_empty() { "It" } else { name };
    if name.chars().count() > 40 { name.chars().take(38).chain(['…']).collect() } else { name.into() }
}

/// Facts in, notes out: `[{"code", "tone": "stop"|"warn"|"info", "text", "hint", "fix"}]`. With a "stop" there is
/// nothing to print. `fix` names what one tap can do: "supports".
pub fn notes(facts: &Value) -> Value {
    let mut out = Vec::new();
    let mut say = |code: &str, tone: &str, text: String, hint: String, fix: &str| {
        out.push(json!({"code": code, "tone": tone, "text": text, "hint": hint, "fix": fix}))
    };
    let none = Vec::new();
    let parts = facts.get("parts").and_then(Value::as_array).unwrap_or(&none);
    let printer = Some(text(facts, "printer")).filter(|p| !p.is_empty()).unwrap_or("this printer");
    let top = number(facts, "height");
    let tall = parts
        .iter()
        .filter(|p| top > 1. && number(p, "height") > top + 0.01)
        .max_by(|a, b| number(a, "height").total_cmp(&number(b, "height")));
    let state = text(facts, "state");
    if parts.is_empty() {
        say("empty", "stop", "There is nothing on the plate.".into(), "The file has no part that can be printed.".into(), "");
    } else if let Some(p) = tall {
        say(
            "tall",
            "stop",
            format!("It does not fit: too tall for {printer}."),
            format!(
                "{} is {:.0} mm high, the printer reaches {top:.0} mm. Make it smaller or cut it on the plate.",
                short(text(p, "name")),
                number(p, "height").ceil()
            ),
            "",
        );
    } else if let Some(p) = parts.iter().find(|p| flag(p, "outside")) {
        say(
            "outside",
            "stop",
            format!("It does not fit on the plate of {printer}."),
            format!("{} reaches over the edge. Make it smaller, cut it, or print the parts one after another.", short(text(p, "name"))),
            "",
        );
    } else if state == "error" || state == "empty" {
        say("failed", "stop", "It could not be sliced.".into(), text(facts, "error").into(), "");
    }
    // before it is sliced only what stops it is worth a word: the slicer knows more about the rest
    if state.is_empty() {
        return Value::Array(out);
    }
    // the engine's own warnings; it says in its way what is said here in ours
    let known = |w: &str| ["cantilever", "enable support", "floating region"].iter().any(|k| w.to_ascii_lowercase().contains(k));
    let warnings: Vec<&str> =
        facts.get("warnings").and_then(Value::as_array).unwrap_or(&none).iter().filter_map(Value::as_str).map(str::trim).collect();
    let supports = flag(facts, "supports");
    let hangs: f64 = parts.iter().map(|p| number(p, "hangs")).filter(|a| *a > 100.).sum();
    let from = parts.iter().filter(|p| number(p, "hangs") > 100.).map(|p| number(p, "from")).fold(f64::INFINITY, f64::min);
    // a rounded edge right above the plate is no overhang, unless the engine thinks so too
    let hangs = hangs > 0. && (from >= 0.5 || warnings.iter().any(|w| known(w)));
    if hangs && !supports {
        say(
            "hangs",
            "warn",
            "Part of it hangs in the air.".into(),
            format!("From {from:.0} mm up there is nothing under it. Supports hold it, they are broken off after the print."),
            "supports",
        );
    }
    if let Some(p) = parts
        .iter()
        .filter(|p| !flag(p, "outside"))
        .min_by(|a, b| number(a, "foot").total_cmp(&number(b, "foot")))
        .filter(|p| number(p, "foot") < 100.)
    {
        say(
            "foot",
            "warn",
            format!("{} stands on very little.", short(text(p, "name"))),
            "It may come off during the print. Lay it on a larger side, or add a brim.".into(),
            "",
        );
    }
    let mut told: Vec<&str> = Vec::new();
    for w in warnings {
        if !w.is_empty() && !told.contains(&w) && told.len() < 3 && !(hangs && known(w)) {
            told.push(w);
            let (first, more) = w.split_once('\n').unwrap_or((w, ""));
            say("engine", "warn", first.trim().into(), more.trim().into(), "");
        }
    }
    let made_for = text(facts, "made_for");
    if !made_for.is_empty() && !flag(facts, "own_file") {
        say(
            "settings",
            "info",
            format!("The file was made for {made_for}."),
            format!("It is sliced with your own settings for {printer}."),
            "",
        );
    }
    let plates = number(facts, "plates");
    if plates > 1. {
        say(
            "plates",
            "info",
            format!("This project has {plates:.0} plates. This is plate {:.0}.", number(facts, "plate") + 1.),
            "The others are on their own plates in the slicer.".into(),
            "",
        );
    }
    Value::Array(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(facts: Value) -> Vec<(String, String)> {
        notes(&facts).as_array().unwrap().iter().map(|n| (text(n, "code").to_owned(), text(n, "tone").to_owned())).collect()
    }
    fn is(facts: Value, want: &[(&str, &str)]) {
        assert_eq!(codes(facts), want.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>());
    }
    fn part() -> Value {
        json!({"name": "Box", "foot": 400.0, "hangs": 0.0, "from": 0.0, "height": 20.0, "outside": false})
    }

    #[test]
    fn a_good_part_needs_no_words() {
        is(json!({"parts": [part()], "height": 250.0, "state": "done"}), &[]);
    }

    #[test]
    fn what_stops_a_print() {
        is(json!({}), &[("empty", "stop")]);
        is(json!({"parts": []}), &[("empty", "stop")]);
        let with = |key: &str, value: Value| {
            let mut p = part();
            p[key] = value;
            p
        };
        is(json!({"parts": [part(), with("height", json!(251.0))], "height": 250.0}), &[("tall", "stop")]);
        is(json!({"parts": [with("outside", json!(true))], "height": 250.0, "state": "error"}), &[("outside", "stop")]);
        is(json!({"parts": [part()], "state": "error", "error": "x"}), &[("failed", "stop")]);
        let n = notes(&json!({"parts": [with("height", json!(300.2))], "height": 250.0, "printer": "Creality K2 Plus"}));
        assert_eq!(n[0]["text"], "It does not fit: too tall for Creality K2 Plus.");
        assert!(n[0]["hint"].as_str().unwrap().starts_with("Box is 301 mm high, the printer reaches 250 mm."));
    }

    #[test]
    fn what_only_warns() {
        let hanging = json!({"name": "Arm", "foot": 50.0, "hangs": 220.0, "from": 12.4, "height": 20.0});
        is(
            json!({"state": "done", "parts": [hanging], "warnings": ["It seems object Arm has floating regions. Please enable support.", "Slow", "Slow", ""]}),
            &[("hangs", "warn"), ("foot", "warn"), ("engine", "warn")],
        );
        is(json!({"state": "done", "parts": [hanging], "supports": true, "warnings": []}), &[("foot", "warn")]);
        is(
            json!({"state": "done", "parts": [part()], "made_for": "Bambu Lab A1", "plates": 3, "plate": 0}),
            &[("settings", "info"), ("plates", "info")],
        );
        is(json!({"state": "done", "parts": [part()], "made_for": "Creality K2 Plus", "own_file": true}), &[]);
    }

    #[test]
    fn a_rounded_edge_is_no_overhang() {
        let round = json!({"name": "Knob", "foot": 900.0, "hangs": 300.0, "from": 0.1, "height": 20.0});
        is(json!({"state": "done", "parts": [round]}), &[]);
        is(
            json!({"state": "done", "parts": [round], "warnings": ["It seems object Knob has a floating cantilever."]}),
            &[("hangs", "warn")],
        );
        // before it is sliced
        is(json!({"parts": [json!({"name": "Arm", "foot": 50.0, "hangs": 220.0, "from": 12.4, "height": 20.0})], "made_for": "x"}), &[]);
    }

    #[test]
    fn odd_facts_do_no_harm() {
        for v in [
            json!(null),
            json!([1]),
            json!({"parts": "x", "height": "y"}),
            json!({"parts": [null, 1, {"name": 5, "height": null}], "warnings": [1, null], "plates": -1}),
        ] {
            notes(&v);
        }
    }
}
