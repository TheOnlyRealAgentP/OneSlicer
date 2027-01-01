//! "What went wrong?": the fault of a print, its likely causes, the most likely first, and what each of them would change. The rules are those of the
//! app (lookkit, doctor.rs); here they get their box, and what was changed can be taken back.
use crate::{doctor, draw::icon, extra, state::State, words::{escape as esc, measured}};
use serde_json::{Value, json};
use std::fmt::Write;

/// One change that was made here: with which presets, for which cause, and the values before and after.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Step {
    pub cause: String,
    pub presets: String,
    pub changes: Vec<Value>,
}
fn list(v: &Value) -> impl Iterator<Item = &Value> { v.as_array().into_iter().flatten() }
fn text<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }

/// A change is only taken back while the same presets are chosen.
pub fn presets(s: &State) -> String {
    format!("{}|{}|{}", text(&s.presets["printer"], "name"), text(&s.presets["print"], "name"), s.presets["filaments"][0]["name"].as_str().unwrap_or(""))
}
/// The line in the preview, below what sends the print.
pub fn row(id: &str) -> String {
    format!(r#"<button class="row" id="{id}" data-do="doctor:open">{}<span><b>What went wrong with a print?</b><small>Likely causes and what to change</small></span>{}</button>"#, icon("info"), icon("right"))
}
/// "0.8 → 1 mm"; a switch has words instead.
fn line(s: &State, c: &Value) -> String {
    let (unit, key) = (text(c, "unit"), text(c, "key"));
    let switch = key.starts_with("enable") || key.starts_with("reduce") || key.starts_with("detect") || key == "ironing_type";
    let one = |v: &str| match v { "0" if unit.is_empty() => "off".to_string(), "1" if unit.is_empty() && switch => "on".into(), _ => measured(&format!("{}{}", v.replace('_', " "), match unit { "" => String::new(), "%" => "%".into(), u => format!(" {u}") }), s.unit()) };
    format!(r#"<div><dt>{}</dt><dd>{} &rarr; {}</dd></div>"#, esc(text(c, "name")), esc(&one(text(c, "from"))), esc(&one(text(c, "to"))))
}
/// The title and what stands in the box. `v`: {"fault"} and, once the engine has said them, {"found"} and {"filament"}.
pub fn dialog(s: &State, v: &Value) -> (String, String) {
    let mut o = String::from(r#"<div class="for doctor">"#);
    let found = &v["found"];
    if !found.is_object() {
        o += r#"<p class="q">Choose what the print looks like.</p>"#;
        for f in list(&doctor::ask(&json!({}))["faults"]) { let _ = write!(o, r#"<button class="card" id="fault-{0}" data-do="doctor:fault:{0}"><span><b>{1}</b><small>{2}</small></span>{3}</button>"#, text(f, "id"), esc(text(f, "name")), esc(text(f, "looks")), icon("right")); }
        return ("What went wrong?".into(), o + "</div>");
    }
    let _ = write!(o, r#"<p class="q">Likely causes, the most likely first. Try one at a time. Material: {}</p><ol class="causes">"#, esc(text(v, "filament")));
    let now = presets(s);
    for (i, c) in list(&found["causes"]).enumerate() {
        let id = format!("{}/{i}", text(found, "id"));
        let done = s.doctor.iter().rev().find(|d| d.cause == id && d.presets == now);
        let _ = write!(o, r#"<li><h3>{}</h3><p>{}</p>"#, esc(text(c, "title")), esc(text(c, "why")));
        if let Some(d) = done { let _ = write!(o, r#"<dl>{}</dl><p class="done" role="status">{}<span>Applied</span><button class="quiet" id="cause-back-{i}" data-do="doctor:back:{i}">Undo</button></p>"#, d.changes.iter().map(|c| line(s, c)).collect::<String>(), icon("check")); }
        if list(&c["changes"]).next().is_some() {
            if done.is_some() { o += r#"<p class="q">One step further:</p>"#; }
            let _ = write!(o, r#"<dl>{}</dl>{}"#, list(&c["changes"]).map(|c| line(s, c)).collect::<String>(), extra::button(&format!("cause-{i}"), &format!("doctor:put:{i}"), "Apply", true));
        } else if done.is_none() && c["advice"] != true { o += r#"<p class="q">This setting cannot go further here.</p>"#; }
        o += "</li>";
    }
    (text(found, "name").into(), o + r#"</ol><button class="quiet" id="faults" data-do="doctor:open">Something else went wrong</button></div>"#)
}
/// The steps after one more for the same cause: the values from before the first and after the last, so that one "Undo" takes all of it back.
pub fn with(mut steps: Vec<Step>, cause: &str, presets: &str, changes: &[Value]) -> Vec<Step> {
    let mut all: Vec<Value> = match steps.iter().position(|d| d.cause == cause && d.presets == presets) { Some(i) => steps.remove(i).changes, None => vec![] };
    for c in changes {
        match all.iter_mut().find(|a| a["key"] == c["key"]) { Some(a) => a["to"] = c["to"].clone(), None => all.push(c.clone()) }
    }
    steps.push(Step { cause: cause.into(), presets: presets.into(), changes: all });
    steps
}

#[cfg(target_arch = "wasm32")]
pub use on_page::act;
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{page::{call, dialog as show, job, refresh, with as app}, state::Dialog};

    async fn put(changes: Vec<Value>, value: &str) -> Result<(), String> {
        for c in &changes {
            let mut q = json!({"type": c["home"], "key": c["key"], "value": c[value]});
            if c["home"] == "filament" { q["index"] = json!(0); }
            call("config.set", q).await?;
        }
        Ok(())
    }
    /// What the engine says about a fault now.
    async fn look(fault: &str) -> Result<(), String> {
        // the engine writes to the material it has open: that has to be the first one of the print
        let first = app(|a| a.s.presets["filaments"][0]["name"].as_str().unwrap_or("").to_string());
        let keys = doctor::ask(&json!({}))["keys"].clone();
        let mut r = call("look.doctor", json!({"keys": keys})).await?;
        if !first.is_empty() && r["filament"] != first.as_str() {
            crate::strengths::select(json!({"type": "filament", "slot": 0, "name": first})).await?;
            r = call("look.doctor", json!({"keys": keys})).await?;
        }
        let filament = r["filament"].clone();
        r["fault"] = json!(fault);
        show(Some(Dialog::Extra("doctor".into(), json!({"fault": fault, "found": doctor::ask(&r), "filament": filament}))));
        Ok(())
    }
    pub fn act(rest: &str) {
        let (verb, rest) = rest.split_once(':').unwrap_or((rest, ""));
        let v = app(|a| match &a.s.dialog { Some(Dialog::Extra(k, v)) if k == "doctor" => v.clone(), _ => Value::Null });
        let (fault, i) = (v["fault"].as_str().unwrap_or("").to_string(), rest.parse::<usize>().unwrap_or(0));
        let (cause, now) = (format!("{fault}/{i}"), app(|a| presets(&a.s)));
        match verb {
            "open" => show(Some(Dialog::Extra("doctor".into(), json!({})))),
            "fault" => { let f = rest.to_string(); job("", async move { look(&f).await }) }
            "put" => {
                let changes: Vec<Value> = list(&v["found"]["causes"][i]["changes"]).cloned().collect();
                job("", async move { put(changes.clone(), "to").await?; app(|a| a.s.doctor = with(std::mem::take(&mut a.s.doctor), &cause, &now, &changes)); refresh().await?; look(&fault).await })
            }
            "back" => {
                let Some(d) = app(|a| a.s.doctor.iter().position(|d| d.cause == cause && d.presets == now).map(|n| a.s.doctor.remove(n))) else { return };
                job("", async move { put(d.changes.into_iter().rev().collect(), "was").await?; refresh().await?; look(&fault).await })
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;

    fn found() -> Value {
        let values = json!({"nozzle_temperature": "220", "nozzle_temperature_range_low": "190", "nozzle_temperature_range_high": "240", "filament_retraction_length": "nil", "retraction_length": "0.8", "extruder_type": "Direct Drive"});
        doctor::ask(&json!({"fault": "strings", "values": values, "bed": "hot_plate_temp", "bed_first": "hot_plate_temp_initial_layer"}))
    }
    #[test]
    fn the_faults_come_first() {
        let (t, h) = dialog(&sample(), &json!({}));
        assert_eq!((t.as_str(), h.matches("data-do=\"doctor:fault:").count()), ("What went wrong?", 8));
    }
    #[test]
    fn a_change_is_shown_made_and_taken_back() {
        let mut s = sample();
        let v = json!({"fault": "strings", "found": found(), "filament": "Generic PLA <b>"});
        let (t, h) = dialog(&s, &v);
        assert_eq!(t, "Strings");
        assert!(h.contains(r#"data-do="doctor:put:0""#) && h.contains("220 °C &rarr; ") && h.contains("PLA &lt;b&gt;") && !h.contains("Undo"), "{h}");
        let c: Vec<Value> = list(&v["found"]["causes"][0]["changes"]).cloned().collect();
        s.doctor = with(vec![], "strings/0", &presets(&s), &c);
        let h = dialog(&s, &v).1;
        assert!(h.contains(r#"data-do="doctor:back:0""#) && h.contains("One step further"), "{h}");
        // other presets: nothing is known of a change
        s.doctor[0].presets = "other".into();
        assert!(!dialog(&s, &v).1.contains("Undo"));
    }
    #[test]
    fn two_steps_go_back_in_one() {
        let c = |from: &str, to: &str| vec![json!({"home": "filament", "key": "nozzle_temperature", "from": from, "to": to, "was": from})];
        let s = with(with(vec![], "strings/0", "p", &c("220", "215")), "strings/0", "p", &c("215", "210"));
        assert_eq!(s.len(), 1);
        assert_eq!((&s[0].changes[0]["was"], &s[0].changes[0]["to"]), (&json!("220"), &json!("210")));
        assert_eq!(with(s, "strings/0", "other", &c("215", "210")).len(), 2);
    }
}
