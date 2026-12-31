//! Distances and angles (`MeasurePanel.kt`): press two things on the plate. The engine says what was found, in its own words.
use crate::{extra::*, state::State, units};
use serde_json::Value;
use std::fmt::Write;

pub fn view(s: &State) -> String {
    let i = &s.info;
    if !b(i, "active") { return r#"<p class="q" role="status">Press a part on the plate.</p>"#.into() }
    let l = &i["labels"];
    let assembly = i["assembly"] == true;
    let mut o = String::new();
    if assembly {
        let modes = strings(&l["modes"]);
        o += &select("measure-mode", "x:measure:assembly_mode", t(l, "mode"), &modes, i["assembly_mode"].as_i64().unwrap_or(0));
    }
    if !t(l, "tip").is_empty() { let _ = write!(o, "<p>{}</p>", crate::words::escape(&t(l, "tip").replace('\n', " "))); }
    let row = |o: &mut String, k: usize, cap: &str, what: &str, reset: bool| {
        let _ = write!(o, r#"<div class="found n{k}"><span>{}</span><b>{}</b>{}</div>"#, crate::words::escape(cap), crate::words::escape(&crate::words::measured(what, s.unit())),
            if reset { format!(r#"<button class="quiet square" id="measure-reset{k}" data-do="x:measure:reset{k}" aria-label="Choose {} again">{}</button>"#, crate::words::escape(cap), crate::draw::icon("close")) } else { String::new() });
    };
    row(&mut o, 1, t(l, "sel1"), t(i, "sel1"), b(i, "has1"));
    row(&mut o, 2, t(l, "sel2"), t(i, "sel2"), b(i, "has1") && b(i, "has2"));
    if !t(i, "reset_first_tip").is_empty() { let _ = write!(o, r#"<p class="q">{}</p>"#, crate::words::escape(&t(i, "reset_first_tip").replace('\n', " "))); }
    // what the two faces can be made to do
    let a = &i["actions"];
    if a.is_object() {
        let _ = write!(o, r#"<div class="two">{}{}</div>"#, button("measure-center", "x:measure:center_coincidence", t(l, "center_coincidence"), b(a, "center_coincidence")), button("measure-parallel", "x:measure:parallel", t(l, "parallel"), b(a, "parallel")));
        o += &check("measure-flip", "x:measure:flip", t(l, "flip"), b(a, "flip"), true);
        if !a["parallel_distance"].is_null() { o += &length(s, "measure-gap", "x:measure:parallel_distance", t(l, "parallel_distance"), f(a, "parallel_distance")); }
        if b(a, "rotate_around_center") { o += &field("measure-turn", "x:measure:rotate_around_center", t(l, "rotate_around_center"), "0", "\u{b0}"); }
    }
    for (k, r) in i["rows"].as_array().into_iter().flatten().enumerate() {
        let (label, value) = (t(r, "label"), crate::words::measured(t(r, "value"), s.unit()));
        let _ = write!(o, r#"<div class="found"><span>{0}</span><b class="value">{1}</b><button class="quiet square" id="measure-copy{k}" data-do="x:measure:copy:{k}" aria-label="Copy {0}" title="Copy">{2}</button></div>"#, crate::words::escape(label), crate::words::escape(&value), crate::draw::icon("copies"));
    }
    // a length the person may set: the whole part grows or shrinks to it
    for (k, x) in i["scale"].as_array().into_iter().flatten().enumerate() {
        o += &length(s, &format!("measure-scale{k}"), &format!("x:measure:scale:{}", f(x, "value")), "Scale all, so that it is", f(x, "value"));
    }
    if let Some(x) = i["xyz"]["values"].as_array() {
        for (axis, v) in x.iter().enumerate().take(3) {
            if i["xyz"]["enabled"][axis] != true { continue }
            o += &length(s, &format!("measure-{axis}"), &format!("x:measure:distance:{axis}"), ["X", "Y", "Z"][axis], v.as_f64().unwrap_or(0.));
        }
    }
    if !assembly { o += &check("measure-point", "x:measure:point_selection", t(l, "point_selection"), b(i, "point_selection"), true); }
    for w in strings(&i["warnings"]) { o += &warning(&w); }
    o
}

/// `measure.labels` as words over the picture; `k`: points of the picture for one of the page.
pub fn marks(labels: &Value, k: f64, unit: units::Unit) -> String {
    let mut o = String::new();
    for l in labels.as_array().into_iter().flatten() {
        let (x, y) = (f(l, "x") / k.max(0.1), f(l, "y") / k.max(0.1));
        if !x.is_finite() || !y.is_finite() { continue }
        let _ = write!(o, r#"<span style="left:{x:.0}px;top:{y:.0}px">{}</span>"#, crate::words::escape(&crate::words::measured(t(l, "text"), unit)));
    }
    o
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use crate::{page::*, units};
    use serde_json::{Value, json};
    use std::cell::Cell;
    use wasm_bindgen::JsCast;
    pub async fn info() -> Result<Value, String> {
        let mut st = call("measure.state", json!({})).await?;
        let labels = call("measure.labels", json!({})).await?;
        st["scale"] = json!(labels.as_array().into_iter().flatten().filter(|l| l["editable"] == true).cloned().collect::<Vec<_>>());
        follow();
        Ok(st)
    }
    thread_local! { static FOLLOWING: Cell<bool> = const { Cell::new(false) }; }
    /// The distances written beside what was measured. The picture moves without telling, so they are asked for while the tool is open.
    fn follow() {
        if FOLLOWING.replace(true) { return }
        wasm_bindgen_futures::spawn_local(async {
            let mut was = String::new();
            while with(|a| matches!(a.s.tool.as_str(), "Measure" | "Assemble") && a.s.tab == crate::state::Tab::Prepare) {
                if with(|a| a.s.busy.is_none() && a.s.slicing.is_none()) {
                    let labels = call("measure.labels", json!({})).await.unwrap_or(Value::Null);
                    let (_, _, k) = size();
                    let unit = with(|a| a.s.unit());
                    let html = super::marks(&labels, k, unit);
                    if html != was { show(&html); was = html; }
                }
                sleep(200).await;
            }
            show("");
            FOLLOWING.set(false);
        });
    }
    fn show(html: &str) {
        let e = el("distances").or_else(|| {
            let e = doc().create_element("div").ok()?;
            e.set_id("distances");
            el("stage")?.append_child(&e).ok()?;
            Some(e)
        });
        if let Some(e) = e { e.set_inner_html(html); }
    }
    fn copy(line: &str) {
        let Some(w) = web_sys::window() else { return };
        let c = js_sys::Reflect::get(&js_sys::Reflect::get(&w, &"navigator".into()).unwrap_or_default(), &"clipboard".into()).unwrap_or_default();
        if let Ok(f) = js_sys::Reflect::get(&c, &"writeText".into()).unwrap_or_default().dyn_into::<js_sys::Function>() { let _ = f.call1(&c, &line.into()); }
    }
    fn command(q: Value) {
        job("", async move { call("measure.command", q).await?; with(|a| a.files.clear()); refresh().await });
    }
    pub fn act(verb: &str, rest: &str, value: &str) {
        let length = || units::read(value, with(|a| a.s.unit())).filter(|v| v.abs() < 1e5);
        match verb {
            "reset1" | "reset2" | "center_coincidence" | "parallel" | "flip" => command(json!({"what": verb})),
            "assembly_mode" => command(json!({"what": verb, "mode": value.parse::<i64>().unwrap_or(0)})),
            "parallel_distance" => match length() { Some(v) => command(json!({"what": verb, "value": v})), None => not_taken(value, "Distance", "a length") },
            "rotate_around_center" => match value.replace(',', ".").parse::<f64>() { Ok(v) if v != 0. => command(json!({"what": verb, "value": v})), _ => {} },
            "copy" => {
                let k: usize = rest.parse().unwrap_or(0);
                let line = with(|a| { let r = &a.s.info["rows"][k]; format!("{}: {}", r["label"].as_str().unwrap_or(""), crate::words::measured(r["value"].as_str().unwrap_or(""), a.s.unit())) });
                copy(&line);
                say("Copied");
            }
            "point_selection" => command(json!({"what": verb, "on": value == "true"})),
            "distance" => match length() { Some(v) => command(json!({"what": "distance", "axis": rest.parse::<i64>().unwrap_or(0), "value": v})), None => not_taken(value, "Distance", "a length") },
            "scale" => match length().filter(|v| *v > 0.) { Some(v) => command(json!({"what": "scale", "value": v, "old": rest.parse::<f64>().unwrap_or(0.)})), None => not_taken(value, "Distance", "a length larger than 0") },
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;
    use crate::view::tests::sound;
    use serde_json::json;
    #[test]
    fn what_was_found() {
        let mut s = sample();
        assert_eq!(marks(&json!([{"x": 200.0, "y": 100.0, "text": "<1>"}]), 2.0, crate::units::Unit::Mm), r#"<span style="left:100px;top:50px">&lt;1&gt;</span>"#);
        s.info = json!({"active": true, "labels": {"sel1": "Selection 1", "sel2": "Selection 2", "point_selection": "Point selection"}, "sel1": "Plane", "sel2": "None", "has1": true,
            "rows": [{"label": "Distance", "value": "20.00 mm"}], "scale": [{"value": 20.0, "editable": true}], "xyz": {"values": [1.0, 2.0, 3.0], "enabled": [true, false, true]}});
        let h = view(&s);
        sound(&h);
        assert!(h.contains("Distance") && h.contains("20.00 mm") && h.contains("measure-reset1") && !h.contains("measure-reset2") && h.contains("measure-0") && !h.contains("measure-1\""), "{h}");
    }
}
