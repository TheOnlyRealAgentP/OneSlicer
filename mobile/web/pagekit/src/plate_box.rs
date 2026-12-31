//! What one plate has of its own (`PlateSettingsDialog`): name, kind of plate, order of printing, spiral vase, order of the colors.
//! `v`: the engine's answer to `plate.dialog`, with what the person has chosen since.
use crate::{extra::*, words::escape as esc};
use serde_json::{Value, json};
use std::fmt::Write;

fn ints(v: &Value) -> Vec<i64> {
    v.as_array().into_iter().flatten().filter_map(Value::as_i64).collect()
}
/// The colors in the order they are printed in; each but the first can be moved forward.
fn order(v: &Value, id: &str, list: &[i64]) -> String {
    let mut o = r#"<div class="order" role="group" aria-label="Order of the colors">"#.to_string();
    for (k, n) in list.iter().enumerate() {
        let color = v["colors"][(*n - 1).max(0) as usize].as_str().unwrap_or("#888888");
        let _ = write!(o, r#"<button id="{id}-{k}" data-do="x:plate:{id}:{k}" style="--c:{}" title="Move {n} forward" aria-label="Material {n}, move it forward"{}><span>{n}</span></button>"#, esc(color), if k == 0 { " disabled" } else { "" });
    }
    o + "</div>"
}
pub fn dialog(v: &Value) -> (String, String) {
    let s = &v["strings"];
    let many = v["colors"].as_array().map_or(0, Vec::len) > 1;
    let mut o = r#"<div class="for">"#.to_string();
    let _ = write!(o, r#"<label class="pick"><span>{}</span><input id="plate-name" data-do="x:plate:name" value="{}" autocomplete="off" maxlength="200"></label>"#, esc(t(s, "name")), esc(t(v, "name")));
    o += &select("plate-bed", "x:plate:bed_index", t(s, "bed"), &strings(&v["bed_labels"]), v["bed_index"].as_i64().unwrap_or(0));
    if v["bed_enabled"] == false { o = o.replace(r#"<select id="plate-bed""#, r#"<select disabled id="plate-bed""#); }
    o += &select("plate-seq", "x:plate:print_seq", t(s, "seq"), &strings(&v["print_seq_labels"]), v["print_seq"].as_i64().unwrap_or(0));
    o += &select("plate-spiral", "x:plate:spiral", t(s, "spiral"), &strings(&v["spiral_labels"]), v["spiral"].as_i64().unwrap_or(0));
    if many {
        let auto = [t(s, "auto").to_string(), t(s, "custom").to_string()];
        if v["mixed"] == true { o += &warning(t(v, "mixed_text")); }
        else {
            o += &select("plate-first", "x:plate:first_custom", t(s, "first"), &auto, (v["first_custom"] == true) as i64);
            if v["first_custom"] == true { o += &order(v, "first", &ints(&v["first"])); }
            o += &select("plate-other", "x:plate:other_custom", t(s, "other"), &auto, (v["other_custom"] == true) as i64);
            if v["other_custom"] == true {
                for (k, x) in v["other"].as_array().into_iter().flatten().enumerate() {
                    let end = x["end"].as_i64().unwrap_or(-1);
                    let _ = write!(o, r#"<div class="two">{}{}</div>"#, field(&format!("plate-begin-{k}"), &format!("x:plate:begin:{k}"), t(s, "layer"), &x["begin"].as_i64().unwrap_or(2).to_string(), ""),
                        field(&format!("plate-end-{k}"), &format!("x:plate:end:{k}"), t(s, "to"), &if end < 0 { t(s, "end").to_string() } else { end.to_string() }, ""));
                    o += &order(v, &format!("range{k}"), &ints(&x["order"]));
                }
                let _ = write!(o, r#"<div class="two">{}{}</div>"#, button("plate-range-add", "x:plate:range_add", "Another range", true), button("plate-range-del", "x:plate:range_del", "Remove the last", v["other"].as_array().map_or(0, Vec::len) > 1));
            }
        }
    }
    o += r#"<p class="answers"><button id="plate-ok" data-do="x:plate:ok">OK</button><button id="plate-no" data-do="close">Cancel</button></p></div>"#;
    (esc(t(s, "title")), o)
}
/// What the engine takes back.
pub fn apply(v: &Value) -> Value {
    let bed = v["bed_values"][v["bed_index"].as_u64().unwrap_or(0) as usize].as_i64().unwrap_or(0);
    json!({"plate": v["plate"], "name": v["name"], "bed": bed, "print_seq": v["print_seq"], "spiral": v["spiral"], "first_custom": v["first_custom"], "first": v["first"], "other_custom": v["other_custom"], "other": v["other"]})
}
/// What the app offers behind a plate's number: (does, words, can be pressed). `v`: {"plate", "count", "locked", "parts"}.
pub fn menu_items(v: &Value) -> Vec<(&'static str, &'static str, bool)> {
    let (plate, count) = (v["plate"].as_u64().unwrap_or(0), v["count"].as_u64().unwrap_or(1));
    let mut l = vec![("settings", "Plate Settings", true), ("arrange", "Arrange", true), ("orient", "Auto orient", true), ("lock", if v["locked"] == true { "Unlock" } else { "Lock" }, true), ("duplicate", "Duplicate the plate", true)];
    if v["parts"].as_u64().unwrap_or(0) > 1 { l.extend([("order:name", "Order By Name", true), ("order:filament", "Order By Filament", true), ("order:height", "Order By Height", true), ("order:size", "Order By Size", true)]); }
    if count > 1 { l.extend([("front", "Move the current plate to the front", plate > 0), ("delete", "Delete Plate", true)]); }
    l
}
pub fn menu(v: &Value) -> (String, String) {
    let mut o = r#"<ul class="menu" id="plate-menu">"#.to_string();
    for (does, words, can) in menu_items(v) {
        let _ = write!(o, r#"<li><button id="plate-do-{}" data-do="x:plate:{does}"{}><span>{words}</span></button></li>"#, does.replace(':', "-"), if can { "" } else { " disabled" });
    }
    (format!("Plate {}", v["plate"].as_u64().unwrap_or(0) + 1), o + "</ul>")
}
/// The answer of `plate.dialog` made ready: every list there is to choose in has its start.
pub fn ready(mut v: Value, plate: usize) -> Value {
    let all: Vec<usize> = (1..=v["colors"].as_array().map_or(0, Vec::len)).collect();
    v["plate"] = json!(plate);
    if v["first"].as_array().is_none_or(Vec::is_empty) { v["first"] = json!(all); }
    if v["other"].as_array().is_none_or(Vec::is_empty) { v["other"] = json!([{"begin": 2, "end": -1, "order": all}]); }
    v
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use crate::{page::*, state::Dialog};
    use serde_json::{Value, json};

    pub fn open(plate: usize) {
        job("", async move {
            let v = call("plate.dialog", json!({"plate": plate})).await?;
            dialog(Some(Dialog::Extra("plate".into(), super::ready(v, plate))));
            Ok(())
        });
    }
    fn then(cmd: &'static str, q: Value) {
        dialog(None);
        job("", async move { let r = call(cmd, q).await?; if r["invalid"] != true { with(|a| a.files.clear()); } refresh().await });
    }
    /// The number at `at` changes places with the one before it.
    fn forward(list: &mut Value, at: usize) {
        if let Some(l) = list.as_array_mut() { if at > 0 && at < l.len() { l.swap(at, at - 1); } }
    }
    /// The menu behind the gear beside the plates.
    fn menu_open() {
        let v = with(|a| { let p = a.s.plate(); json!({"plate": p, "count": a.s.plates(), "locked": a.s.project["plates"][p]["locked"] == true, "parts": a.s.parts().len()}) });
        dialog(Some(Dialog::Extra("platemenu".into(), v)));
    }
    /// The parts of this plate in another order, by name, filament, height or size.
    fn order(by: &str, plate: usize) {
        dialog(None);
        let objects: Vec<Value> = with(|a| a.s.parts().iter().map(|p| json!({"name": p["name"], "extruder": p["extruder"], "size": p["size"], "plate": p["instances"][0]["plate"].as_i64().unwrap_or(-1)})).collect());
        let order = crate::order::ask(&json!({"by": by, "plate": plate, "objects": objects}));
        then("look.reorder", json!({"order": order}));
    }
    pub fn act(verb: &str, rest: &str, value: &str) {
        if verb == "open" { return menu_open() }
        let Some(Dialog::Extra(kind, mut v)) = with(|a| a.s.dialog.clone()) else { return };
        if kind == "platemenu" {
            let plate = v["plate"].as_u64().unwrap_or(0) as usize;
            let q = json!({"plate": plate});
            return match verb {
                "settings" => open(plate),
                "arrange" => { dialog(None); crate::arrange_box::run::open() }
                "orient" => then("orient", q),
                "lock" => then("plate.set", json!({"plate": plate, "locked": v["locked"] != true})),
                "duplicate" => then("plate.duplicate", q),
                "front" => then("plate.move_front", q),
                "delete" => then("plate.delete", q),
                "order" => order(rest, plate),
                _ => {}
            };
        }
        let k: usize = rest.parse().unwrap_or(0);
        let n = value.parse::<i64>().ok();
        match verb {
            // typed text is only noted: drawing the box anew would take the button away from under the pointer
            "name" => { v["name"] = json!(value); return with(|a| a.s.dialog = Some(Dialog::Extra("plate".into(), v))) }
            "bed_index" | "print_seq" | "spiral" => v[verb] = json!(n.unwrap_or(0)),
            "first_custom" | "other_custom" => v[verb] = json!(n == Some(1)),
            "first" => forward(&mut v["first"], k),
            "begin" => v["other"][k]["begin"] = json!(n.unwrap_or(-1)),
            "end" => v["other"][k]["end"] = json!(n.unwrap_or(-1)),
            "range_add" => { let all = v["first"].clone(); if let Some(l) = v["other"].as_array_mut() { l.push(json!({"begin": 2, "end": -1, "order": all})); } }
            "range_del" => if let Some(l) = v["other"].as_array_mut() { if l.len() > 1 { l.pop(); } },
            "ok" => return then("plate.dialog_apply", super::apply(&v)),
            _ => match verb.strip_prefix("range").and_then(|r| r.parse::<usize>().ok()) { Some(r) => forward(&mut v["other"][r]["order"], k), None => return },
        }
        dialog(Some(Dialog::Extra("plate".into(), v)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::sound;
    #[test]
    fn a_plate_of_its_own() {
        let v = ready(json!({"name": "a<b", "bed_labels": ["Same", "PEI"], "bed_values": [0, 4], "bed_index": 1, "bed_enabled": true, "colors": ["#f00", "#00f"], "first_custom": true, "first": [],
            "other_custom": true, "other": [], "strings": {"title": "Plate Settings", "name": "Plate name", "end": "End"}}), 0);
        let (title, h) = dialog(&v);
        sound(&h);
        assert!(title == "Plate Settings" && h.contains("a&lt;b") && h.contains("first-1") && h.contains("range0-1") && h.contains(r#"value="End""#), "{h}");
        assert_eq!(apply(&v)["bed"], 4);
        assert_eq!(apply(&v)["first"], json!([1, 2]));
        let (title, h) = menu(&json!({"plate": 0, "count": 2, "locked": true, "parts": 2}));
        sound(&h);
        assert!(title == "Plate 1" && h.contains("Unlock") && h.contains("Order By Size") && h.contains(r#"data-do="x:plate:front" disabled"#), "{h}");
        assert_eq!(menu_items(&json!({"plate": 0, "count": 1, "parts": 1})).len(), 5);
    }
}
