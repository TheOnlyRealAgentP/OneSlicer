//! All parts in one table: what each of them has of its own, beside what the settings say for the rest. The columns and values are the engine's
//! (`table.*`), the same as in the app.
use crate::{draw::icon, state::State, words::{escape as esc, number}};
use serde_json::Value;
use std::fmt::Write;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub v: Value,
    /// which columns: "all" (or empty), or one of the engine's categories
    pub group: String,
    pub said: String,
}
/// Our names where the engine's say something else than the page does.
fn name<'a>(key: &str, usual: &'a str) -> &'a str {
    match key { "printable" => "Print it", "extruder" => "Material", "wall_loops" => "Walls", "sparse_infill_density" => "Infill, %", "enable_support" => "Supports", "brim_type" => "Brim", "layer_height" => "Layer height, mm", "outer_wall_speed" => "Outer wall, mm/s", _ => usual }
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
/// The columns that are shown: with one material there is nothing to choose, with one plate nothing to say.
fn columns<'a>(s: &State, t: &'a Table) -> Vec<&'a Value> {
    list(&t.v["columns"]).iter().filter(|c| {
        let (key, group) = (c["key"].as_str().unwrap_or(""), c["category"].as_str().unwrap_or(""));
        (t.group.is_empty() || t.group == "all" || group == "all" || group == t.group) && (key != "extruder" || s.slots().len() > 1) && (key != "plate_index" || s.plates() > 1)
    }).collect()
}
/// What was typed, as the engine takes it; `None`: it does not fit.
pub fn typed(kind: &str, t: &str) -> Option<Value> {
    let t = t.trim().trim_end_matches('%').trim().replace(',', ".");
    let v: f64 = t.parse().ok().filter(|v: &f64| v.is_finite() && *v >= 0.)?;
    match kind {
        "int" => (v.fract() == 0. && v < 1e4).then(|| serde_json::json!(v as i64)),
        "percent" => (v <= 100.).then(|| serde_json::json!(format!("{v}%"))),
        _ => (v < 1e5).then(|| serde_json::json!(v)),
    }
}
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn wants(kind: &str) -> &'static str {
    match kind { "int" => "a whole number", "percent" => "0 to 100", _ => "a number" }
}

pub fn dialog(s: &State) -> (String, String) {
    let t = &s.table;
    let mut o = String::from(r#"<div class="for table">"#);
    o += r#"<div class="seg" role="radiogroup" aria-label="Which columns">"#;
    for c in list(&t.v["categories"]) {
        let (key, label) = (c["key"].as_str().unwrap_or(""), c["label"].as_str().unwrap_or(""));
        let _ = write!(o, r#"<label><input type="radio" name="table-group" id="table-group-{}" data-do="table:group:{}"{}><span>{}</span></label>"#, esc(&key.to_lowercase()), esc(key), if key == t.group || t.group.is_empty() && key == "all" { " checked" } else { "" }, esc(label));
    }
    o += "</div>";
    let cols = columns(s, t);
    let _ = write!(o, r#"<div class="grid"><table><tr>{}</tr>"#, cols.iter().map(|c| format!(r#"<th scope="col">{}</th>"#, esc(name(c["key"].as_str().unwrap_or(""), c["label"].as_str().unwrap_or(""))))).collect::<String>());
    let mut own = false;
    for r in list(&t.v["rows"]) {
        let (obj, vol, called) = (r["obj"].as_i64().unwrap_or(0), r["vol"].as_i64().unwrap_or(-1), r["name"].as_str().unwrap_or(""));
        let _ = write!(o, "<tr{}>", if vol >= 0 { r#" class="sub""# } else { "" });
        for c in &cols {
            let (key, kind) = (c["key"].as_str().unwrap_or(""), c["type"].as_str().unwrap_or(""));
            if vol >= 0 && c["only_object"] == true { o += "<td></td>"; continue }
            let (id, at, v) = (format!("table-{obj}-{}-{key}", vol + 1), format!("{obj}:{vol}:{key}"), &r["values"][key]);
            let label = format!("{} of {}", esc(name(key, c["label"].as_str().unwrap_or(""))), esc(called));
            let changed = list(&r["overrides"]).iter().any(|k| k == key);
            own |= changed && key != "extruder";
            let choice = |items: Vec<(String, String, bool)>| format!(r#"<select id="{id}" data-do="table:set:{at}" aria-label="{label}">{}</select>"#, items.into_iter().map(|(v, t, on)| format!(r#"<option value="{}"{}>{}</option>"#, esc(&v), if on { " selected" } else { "" }, esc(&t))).collect::<String>());
            let cell = match key {
                "plate_index" => esc(r["plate"].as_str().unwrap_or("")),
                "name" => format!(r#"<input id="{id}" data-do="table:set:{at}" value="{}" autocomplete="off" maxlength="200" aria-label="{label}">"#, esc(called)),
                "printable" => format!(r#"<input type="checkbox" id="{id}" data-do="table:set:{at}"{} aria-label="{label}">"#, if r["printable"] == true { " checked" } else { "" }),
                "extruder" => { let now = v.as_i64().unwrap_or(0); choice(std::iter::once(("0".to_string(), if vol >= 0 { "Like the whole part" } else { "1, as usual" }.to_string(), now == 0)).chain(list(&t.v["filaments"]).iter().enumerate().map(|(i, f)| ((i + 1).to_string(), f.as_str().unwrap_or("").to_string(), now == i as i64 + 1))).collect()) }
                "brim_type" => choice(list(&t.v["brim_types"]).iter().map(|b| (b["value"].as_str().unwrap_or("").to_string(), b["label"].as_str().unwrap_or("").to_string(), b["value"] == *v)).collect()),
                _ if kind == "bool" => format!(r#"<input type="checkbox" id="{id}" data-do="table:set:{at}"{} aria-label="{label}">"#, if *v == true || *v == 1 { " checked" } else { "" }),
                _ => format!(r#"<input id="{id}" data-do="table:set:{at}" inputmode="decimal" autocomplete="off" value="{}" aria-label="{label}">"#, v.as_f64().map_or_else(|| esc(v.as_str().unwrap_or("")), |v| number(v, 3))),
            };
            let _ = write!(o, "<td{}><span>{cell}{}</span></td>", if changed { r#" class="its""# } else { "" }, if changed { format!(r#"<button class="quiet square" id="{id}-back" data-do="table:back:{at}" aria-label="{label}: as in the settings" title="As in the settings">{}</button>"#, icon("reset")) } else { String::new() });
        }
        o += "</tr>";
    }
    let _ = write!(o, r#"</table></div><p class="said" role="status">{}</p>{}<p class="q">A marked value belongs to this part alone. All others follow the settings.</p></div>"#, esc(&t.said), crate::extra::button("table-all-back", "table:all", if t.group.is_empty() || t.group == "all" { "Every part as in the settings" } else { "These columns as in the settings" }, own));
    ("All parts".into(), o)
}

#[cfg(target_arch = "wasm32")]
pub use on_page::act;
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{page::{call, dialog as show, dialog_anew, job, refresh, render, with}, state::Dialog};
    use serde_json::json;

    fn ask(cmd: &'static str, q: Value) {
        job("", async move {
            match call(cmd, q).await {
                Ok(v) => { with(|a| { a.s.table.v = v; a.files.clear(); }); refresh().await?; }
                Err(e) if e == "stopped" => return Err(e),
                Err(e) => with(|a| a.s.table.said = e),
            }
            dialog_anew();
            render();
            Ok(())
        });
    }
    pub fn act(rest: &str, value: &str) {
        let (verb, rest) = rest.split_once(':').unwrap_or((rest, ""));
        with(|a| a.s.table.said.clear());
        let mut p = rest.splitn(3, ':');
        let (obj, vol, key) = (p.next().and_then(|v| v.parse::<i64>().ok()).unwrap_or(0), p.next().and_then(|v| v.parse::<i64>().ok()).unwrap_or(-1), p.next().unwrap_or("").to_string());
        match verb {
            "open" => job("", async { let v = call("table.get", json!({})).await?; with(|a| a.s.table = Table { v, ..Table::default() }); show(Some(Dialog::Table)); Ok(()) }),
            "group" => { with(|a| a.s.table.group = rest.into()); render() }
            "back" => ask("table.reset", json!({"obj": obj, "vol": vol, "key": key})),
            "all" => { let g = with(|a| if a.s.table.group.is_empty() { "all".to_string() } else { a.s.table.group.clone() }); ask("table.reset", json!({"category": g})) }
            "set" => {
                let kind = with(|a| list(&a.s.table.v["columns"]).iter().find(|c| c["key"] == key.as_str()).and_then(|c| c["type"].as_str().map(str::to_string))).unwrap_or_default();
                let v = match kind.as_str() {
                    "bool" => json!(value == "true"),
                    "string" | "enum" if key != "extruder" => json!(value.trim()),
                    "enum" => json!(value.parse::<i64>().unwrap_or(0)),
                    k => match typed(k, value) { Some(v) => v, None => { with(|a| a.s.table.said = format!("\u{201c}{}\u{201d} is not taken over. It takes {}.", value.trim(), wants(k))); dialog_anew(); return render() } },
                };
                if key == "name" && value.trim().is_empty() { dialog_anew(); return render() }
                ask("table.set", json!({"obj": obj, "vol": vol, "key": key, "value": v}))
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};
    use serde_json::json;

    #[test]
    fn a_row_for_each_part_and_its_pieces() {
        let mut s = sample();
        let col = |key: &str, category: &str, kind: &str, only: bool| json!({"key": key, "label": key, "category": category, "type": kind, "only_object": only});
        s.table.v = json!({"columns": [col("printable", "all", "bool", true), col("name", "all", "string", false), col("extruder", "all", "enum", false), col("layer_height", "Quality", "float", true), col("sparse_infill_density", "Strength", "percent", false), col("brim_type", "Support", "enum", true)],
            "categories": [{"key": "all", "label": "All"}, {"key": "Quality", "label": "Quality"}], "brim_types": [{"value": "auto_brim", "label": "Auto"}], "filaments": ["1: PLA"],
            "rows": [{"obj": 0, "vol": -1, "name": "a<b", "printable": true, "plate": "1", "values": {"layer_height": 0.2, "sparse_infill_density": 15, "brim_type": "auto_brim", "extruder": 0}, "overrides": ["layer_height"]}, {"obj": 0, "vol": 0, "name": "x", "values": {"sparse_infill_density": 40, "extruder": 0}, "overrides": ["sparse_infill_density"]}]});
        let (_, o) = dialog(&s);
        sound(&o);
        assert!(o.contains("a&lt;b") && o.contains(r#"id="table-0-0-layer_height-back""#) && o.contains(r#"id="table-0-1-sparse_infill_density-back""#) && !o.contains("table-0-1-layer_height") && !o.contains("Every part as in the settings</span></button disabled"));
        s.table.group = "Quality".into();
        let (_, o) = dialog(&s);
        sound(&o);
        assert!(o.contains("layer_height") && !o.contains("brim_type") && !o.contains("infill_density"));
        assert_eq!([typed("int", "3"), typed("int", "2.5"), typed("percent", " 20 % "), typed("percent", "120"), typed("float", "0,16"), typed("float", "-1"), typed("float", "x")], [Some(json!(3)), None, Some(json!("20%")), None, Some(json!(0.16)), None, None]);
    }
}
