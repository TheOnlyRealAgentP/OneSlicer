//! Other sizes and other words for a useful object, on its card: the design tool of the engine builds it anew, and what comes out goes to the plate
//! like the ready one.
use crate::{state::State, units::{self, Unit}, words::{escape as esc, number}};
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, fmt::Write};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sizes {
    /// the object whose card is open
    pub open: String,
    /// what was typed: by the name of a size, by the step of a text
    pub typed: BTreeMap<String, String>,
    pub said: String,
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
pub fn any(e: &Value) -> bool {
    e["design"].is_string() && (!list(&e["sizes"]).is_empty() || !list(&e["texts"]).is_empty())
}
/// A length is shown in what the person measures in; degrees, numbers and milliliters are what they are.
fn is_length(z: &Value) -> bool {
    matches!(z["unit"].as_str(), None | Some("mm"))
}
fn shown(z: &Value, v: f64, unit: Unit) -> String {
    if is_length(z) && unit == Unit::Inch { units::short(v, unit, 2) } else { number(v, 2) }
}
fn named(z: &Value, unit: Unit) -> String {
    if is_length(z) { unit.name().into() } else { text(z, "unit").into() }
}

/// The fields of an open card.
pub fn fields(s: &State, e: &Value) -> String {
    let t = &s.sizes;
    let unit = s.unit();
    let mut o = String::from(r#"<div class="sizes">"#);
    for z in list(&e["sizes"]) {
        let (name, f) = (text(z, "name"), |k: &str| z[k].as_f64().unwrap_or(0.));
        let now = t.typed.get(name).cloned().unwrap_or_else(|| shown(z, f("value"), unit));
        let _ = write!(o, r#"<label class="line-num"><span>{}<small>{} to {}</small></span><span class="num"><input id="size-{name}" data-do="sizes:set:{name}" inputmode="{}" autocomplete="off" value="{}"><small>{}</small></span></label>"#, esc(text(z, "label")), shown(z, f("min"), unit), shown(z, f("max"), unit), if is_length(z) { crate::tools::keys(s) } else { "decimal" }, esc(&now), esc(&named(z, unit)));
    }
    for x in list(&e["texts"]) {
        let step = x["step"].to_string();
        let now = t.typed.get(&step).map_or_else(|| text(x, "value"), String::as_str);
        let _ = write!(o, r#"<label class="line">{}<input id="size-{step}" data-do="sizes:set:{step}" value="{}" maxlength="{}" autocomplete="off"></label>"#, esc(text(x, "label")), esc(now), x["max"].as_u64().unwrap_or(32));
    }
    let _ = write!(o, r#"<p class="said" role="status">{}</p></div>"#, esc(&t.said));
    o
}
/// What the engine builds it from; `None` when everything is as it comes. The words are those of the app (src/examples, `make`).
pub fn about(e: &Value, t: &Sizes, unit: Unit) -> Result<Option<Value>, String> {
    let (mut sizes, mut texts, mut changed) = (Map::new(), Map::new(), false);
    for z in list(&e["sizes"]) {
        let (name, value) = (text(z, "name"), z["value"].as_f64().unwrap_or(0.));
        let (low, high) = (z["min"].as_f64().unwrap_or(value), z["max"].as_f64().unwrap_or(value));
        let wrong = || format!("{}: from {} to {} {}", text(z, "label"), shown(z, low, unit), shown(z, high, unit), named(z, unit)).trim_end().to_string();
        let given = match t.typed.get(name) {
            None => value,
            Some(w) => (if is_length(z) { units::read(w, unit) } else { w.trim().trim_end_matches(text(z, "unit")).trim().replace(',', ".").parse().ok() }).filter(|v: &f64| v.is_finite()).ok_or_else(wrong)?,
        };
        // a limit is rounded when it is shown in inches: whoever types it as it stands there means it. In mm it is exact
        let same = |limit: f64| unit == Unit::Inch && is_length(z) && shown(z, given, unit) == shown(z, limit, unit);
        let given = if given < low && same(low) { low } else if given > high && same(high) { high } else { given };
        if !(low..=high).contains(&given) { return Err(wrong()) }
        changed |= (given - value).abs() > 1e-9;
        sizes.insert(name.into(), json!(given));
    }
    for x in list(&e["texts"]) {
        let (step, value, most) = (x["step"].to_string(), text(x, "value"), x["max"].as_u64().unwrap_or(32) as usize);
        let given = t.typed.get(&step).map_or(value, |w| w.trim());
        if given.is_empty() || given.chars().count() > most || given.chars().any(char::is_control) { return Err(format!("{}: 1 to {most} letters", text(x, "label"))) }
        changed |= given != value;
        // (the same words can stand in several places)
        for step in list(&x["also"]).iter().map(Value::to_string).chain([step]) { texts.insert(step, json!(given)); }
    }
    Ok(changed.then(|| json!({"path": "/in/object.json", "sizes": sizes, "texts": texts})))
}

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, made};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::page::{ask, call, own_file, render, with};
    use wasm_bindgen::JsValue;

    pub fn act(rest: &str, value: &str) {
        let (verb, rest) = rest.split_once(':').unwrap_or((rest, ""));
        with(|a| {
            let t = &mut a.s.sizes;
            t.said.clear();
            match verb {
                "open" => *t = Sizes { open: if t.open == rest { String::new() } else { rest.into() }, ..Sizes::default() },
                "set" => { t.typed.insert(rest.into(), value.into()); }
                _ => {}
            }
            // said at once what does not fit, not only when it is made
            if verb == "set" { if let Some((e, _)) = crate::learn::object(&a.s, &a.s.sizes.open.clone()) { if let Err(w) = about(&e, &a.s.sizes, a.s.unit()) { a.s.sizes.said = w; } } }
        });
        render();
    }
    /// The model with what was typed on the card: its STL file, or nothing when the ready one is meant.
    pub async fn made(id: &str, e: &Value) -> Result<Option<JsValue>, String> {
        let (open, unit) = with(|a| (a.s.sizes.clone(), a.s.unit()));
        if open.open != id { return Ok(None) }
        let Some(q) = about(e, &open, unit)? else { return Ok(None) };
        let design = own_file(&with(|a| format!("{}{}", a.base, text(e, "design")))).await.ok_or("The design could not be fetched. Is there a network?")?;
        ask(vec![("type", "write".into()), ("path", "/in/object.json".into()), ("data", design.clone().into())], Some(design.into())).await?;
        // a text needs the letters; the engine has only their names until then
        if !list(&e["texts"]).is_empty() && with(|a| !a.packs.iter().any(|p| p == "letters")) {
            ask(vec![("type", "pack".into()), ("name", "letters".into())], None).await.map_err(|_| "The letters could not be fetched. Is there a network?".to_string())?;
            with(|a| a.packs.push("letters".into()));
        }
        let stl = "/in/made.stl";
        let r = call("examples.build", json!({"about": q, "stl": stl})).await;
        let _ = ask(vec![("type", "remove".into()), ("path", "/in/object.json".into())], None).await;
        r?;
        ask(vec![("type", "read".into()), ("path", stl.into()), ("remove", true.into())], None).await.map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};

    #[test]
    fn typed_sizes_and_words() {
        let e = json!({"design": "d.json", "sizes": [{"name": "width", "label": "Width", "min": 60, "max": 210, "value": 160}, {"name": "tilt", "label": "Tilt", "unit": "\u{b0}", "min": 0, "max": 30, "value": 10}], "texts": [{"step": 6, "label": "Text", "value": "Wel<come", "max": 24}]});
        let t = |l: &[(&str, &str)]| Sizes { open: "x".into(), typed: l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), said: "a<b".into() };
        assert_eq!(about(&e, &t(&[]), Unit::Mm), Ok(None));
        assert_eq!(about(&e, &t(&[("width", "160"), ("tilt", "10\u{b0}")]), Unit::Mm), Ok(None));
        let a = about(&e, &t(&[("width", "100,5"), ("6", " Hi ")]), Unit::Mm).unwrap().unwrap();
        assert_eq!((a["sizes"]["width"].as_f64(), a["sizes"]["tilt"].as_f64(), a["texts"]["6"].as_str()), (Some(100.5), Some(10.), Some("Hi")));
        let mut both = e.clone();
        both["texts"][0]["also"] = json!([9]);
        assert_eq!(about(&both, &t(&[("6", "Hi")]), Unit::Mm).unwrap().unwrap()["texts"], json!({"6": "Hi", "9": "Hi"}));
        assert_eq!(about(&e, &t(&[("width", "4")]), Unit::Inch).unwrap().unwrap()["sizes"]["width"].as_f64(), Some(101.6));
        assert_eq!(about(&e, &t(&[("width", "8.268")]), Unit::Inch).unwrap().unwrap()["sizes"]["width"].as_f64(), Some(210.), "the shown limit is a limit");
        assert!(about(&e, &t(&[("width", "8.27")]), Unit::Inch).is_err());
        // in mm nothing is brought to a limit without a word, however near it is; in inches only what reads the same
        let near = json!({"sizes": [{"name": "play", "label": "Room", "min": 0.1, "max": 1, "value": 0.5}, {"name": "wall", "label": "Wall", "min": 0.8, "max": 3, "value": 1.2}]});
        for bad in [("play", "0"), ("play", "1.1"), ("wall", "0.7"), ("wall", "0.79"), ("wall", "3.01")] { assert!(about(&near, &t(&[bad]), Unit::Mm).is_err(), "{bad:?}"); }
        assert!(about(&near, &t(&[("wall", "0.8"), ("play", "1")]), Unit::Mm).is_ok() && about(&near, &t(&[("play", "0")]), Unit::Inch).is_err() && about(&near, &t(&[("wall", "0.02")]), Unit::Inch).is_err());
        for bad in [("width", "50"), ("width", "x"), ("tilt", "31"), ("6", " "), ("6", "1234567890123456789012345")] { assert!(about(&e, &t(&[bad]), Unit::Mm).is_err(), "{bad:?}"); }
        assert_eq!(about(&e, &t(&[("width", "50")]), Unit::Mm), Err("Width: from 60 to 210 mm".into()));
        let mut s = sample();
        s.sizes = t(&[("6", "<b>")]);
        let o = fields(&s, &e);
        sound(&o);
        assert!(!o.contains("<b>") && !o.contains("Wel<") && !o.contains("a<b") && o.contains("60 to 210"));
        assert!(any(&e) && !any(&json!({"sizes": []})));
    }
}
