//! Layers of different heights within one part: fitted to its shape with one button, or set between two heights. The engine keeps either of the two
//! for a part; what is set last replaces the other, and Undo brings it back.
use crate::{
    draw::icon,
    state::State,
    tools::{keys, length, wide},
    words::{escape as esc, number},
};
use std::fmt::Write;

/// The engine's name of the tool.
pub const TOOL: &str = "Variable layer height";

/// The layer heights the nozzle can do: from the printer's settings, else a quarter and three quarters of its width.
pub fn limits(s: &State) -> (f64, f64) {
    let v = &s.conf["printer"]["values"];
    let one = |k: &str| { let x = &v[k]; x.as_f64().or(x[0].as_f64()).or(x.as_str().or(x[0].as_str()).and_then(|t| t.split(',').next()?.parse().ok())).filter(|x| *x > 0.) };
    let nozzle = one("nozzle_diameter").or(s.choice.nozzle.parse().ok()).unwrap_or(0.4);
    (one("min_layer_height").unwrap_or(nozzle / 4.), one("max_layer_height").unwrap_or(nozzle * 0.75))
}

/// Is this part's height of layers fitted to its shape?
fn fitted(s: &State) -> bool {
    s.info["obj"].as_u64().is_some_and(|i| s.project["objects"][i as usize]["variable_layer_height"] == true)
}

/// The box of the tool.
pub fn toolbox(s: &State) -> String {
    let (v, ranges) = (&s.info["vlh"], s.info["ranges"].as_array().cloned().unwrap_or_default());
    if s.info.is_null() { return String::new() }
    if v["enabled"] != true || v["object"].is_null() { return r#"<p class="q" role="status">Choose one whole part.</p>"#.into() }
    let by_hand = s.heights_by_hand.unwrap_or(!ranges.is_empty());
    let way = |id: &str, name: &str, on: bool| format!(r#"<label><input type="radio" name="heights-way" id="heights-{id}" data-do="heights:way:{id}"{}><span>{name}</span></label>"#, if on { " checked" } else { "" });
    let mut o = format!(r#"<div class="seg" role="radiogroup" aria-label="How the layers are chosen">{}{}</div>"#, way("shape", "By its shape", !by_hand), way("hand", "By height", by_hand));
    if !by_hand {
        let q = v["adaptive_quality"].as_f64().unwrap_or(0.5);
        o += "<p>Thin layers where the part is nearly flat on top, thick ones where it stands upright.</p>";
        let _ = write!(o, r#"<label class="slide ends"><span>Smoother<b>Faster</b></span><input type="range" id="heights-quality" data-do="heights:quality" min="0" max="1" step="0.05" value="{q:.2}" aria-label="From smoother to faster" aria-valuetext="{} percent of the way to faster"></label>"#, number(q * 100., 0));
        let _ = write!(o, r#"<button class="main" id="heights-fit" data-do="heights:fit">{}<span>Fit the layers to the shape</span></button>"#, icon("layers"));
        if !ranges.is_empty() { o += r#"<p class="q">This replaces the heights set by hand.</p>"#; }
        if fitted(s) {
            o += &format!(r#"<div class="two">{}{}</div>"#, wide("heights-soft", "heights:soft", "", "Soften the steps"), wide("heights-reset", "heights:reset", "reset", "All the same again"));
        }
        let now = v["touch_action"].as_i64().unwrap_or(0);
        o += r#"<p class="q">Or press the bar at the right edge of the picture, at the height you mean. There the layers get:</p><div class="seg" role="radiogroup" aria-label="What the bar does">"#;
        for (i, name) in ["Thinner", "Thicker", "As before", "Softer"].iter().enumerate() { let _ = write!(o, r#"<label><input type="radio" name="heights-bar" id="heights-bar-{i}" data-do="heights:bar:{i}"{}><span>{name}</span></label>"#, if now == i as i64 { " checked" } else { "" }); }
        o += "</div>";
        return o;
    }
    let (low, high) = limits(s);
    let _ = write!(o, "<p>Between these heights the layers are as thick as you say, everywhere else as in the settings. This nozzle can do {} to {} mm.</p>", number(low, 2), number(high, 2));
    if fitted(s) { o += r#"<p class="q">This replaces the layers fitted to the shape.</p>"#; }
    let unit = s.unit().name();
    o += r#"<ul class="ranges">"#;
    for (i, r) in ranges.iter().enumerate() {
        let f = |k: &str| r[k].as_f64().unwrap_or(0.);
        let field = |k: &str, name: &str, value: String, unit: &str, keys: &str| format!(r#"<label><small>{name}</small><span class="num"><input id="heights-{k}-{i}" data-do="heights:edit:{k}:{i}" inputmode="{keys}" value="{value}" aria-label="{name}, {unit}" autocomplete="off"><small>{unit}</small></span></label>"#);
        let _ = write!(o, r#"<li>{}{}{}<button class="quiet square" id="heights-del-{i}" data-do="heights:del:{i}" aria-label="Remove the layers from {} to {} {unit}">{}</button></li>"#,
            field("min", "From", length(s, f("min")), unit, keys(s)), field("max", "Up to", length(s, f("max")), unit, keys(s)), field("layer_height", "Layers", number(f("layer_height"), 3), "mm", "decimal"), esc(&length(s, f("min"))), esc(&length(s, f("max"))), icon("trash"));
    }
    o + "</ul>" + &wide("heights-add", "heights:add", "plus", if ranges.is_empty() { "Set layers between two heights" } else { "One more above it" })
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, info};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{
        page::{call, job, not_taken, refresh, tool_info, with, with_note},
        units::{self, Unit},
        words::{Notice, Tone},
    };
    use serde_json::{Value, json};

    /// What the engine says about the chosen part: `{"vlh": ..., "ranges": [...], "obj": 0}`.
    pub async fn info() -> Result<Value, String> {
        let vlh = call("vlh.state", json!({})).await?;
        let Some(obj) = vlh["object"].as_i64() else { return Ok(json!({"vlh": vlh, "ranges": []})) };
        let l = call("layers.state", json!({"obj": obj})).await?;
        Ok(json!({"vlh": vlh, "ranges": l["layers"]["ranges"], "obj": obj}))
    }

    fn range(i: usize) -> Option<(i64, Value)> {
        with(|a| { let r = &a.s.info["ranges"][i]; Some((a.s.info["obj"].as_i64()?, r.is_object().then(|| json!([r["min"], r["max"]]))?)) })
    }
    /// The engine says what it does not take over.
    fn heed(r: &Value) {
        if let Some(t) = r["notice"].as_str() { with_note(Notice::new(Tone::Warn, "Layer height: not taken over", t, &[])); }
    }

    pub fn act(what: &str, value: &str) {
        let (verb, rest) = what.split_once(':').unwrap_or((what, ""));
        match verb {
            "way" => { with(|a| a.s.heights_by_hand = Some(rest == "hand")); job("", tool_info()) }
            "quality" => { let q = value.parse::<f64>().unwrap_or(0.5); job("", async move { call("vlh.command", json!({"what": "set", "quality": q})).await?; tool_info().await }) }
            "bar" => { let i = rest.parse::<i64>().unwrap_or(0); job("", async move { call("vlh.command", json!({"what": "set", "touch_action": i})).await?; tool_info().await }) }
            "fit" => job("Fitting the layers", async {
                clear_ranges().await?;
                call("vlh.command", json!({"what": "adaptive"})).await?;
                refresh().await
            }),
            "soft" => job("", async { call("vlh.command", json!({"what": "smooth"})).await?; refresh().await }),
            "reset" => job("", async { call("vlh.command", json!({"what": "reset"})).await?; refresh().await }),
            "add" => job("", async {
                let Some((obj, last, top, fine, usual)) = with(|a| {
                    let s = &a.s;
                    let l = s.info["ranges"].as_array().cloned().unwrap_or_default();
                    let obj = s.info["obj"].as_i64()?;
                    Some((obj, l.last().cloned(), s.project["objects"][obj as usize]["size"][2].as_f64().unwrap_or(0.), limits(s).0.max(0.08), s.now("layer_height").parse::<f64>().unwrap_or(0.2)))
                }) else { return Ok(()) };
                if with(|a| fitted(&a.s)) { call("vlh.command", json!({"what": "reset"})).await?; }
                let r = match &last { None => call("layers.add", json!({"obj": obj})).await?, Some(l) => call("layers.add_after", json!({"obj": obj, "range": [l["min"], l["max"]]})).await? };
                heed(&r);
                // the new one begins as something that makes a difference: finer layers, up to the top at most
                if let Some(n) = r["layers"]["ranges"].as_array().and_then(|l| l.last()).filter(|n| last.as_ref() != Some(*n)) {
                    let mut q = json!({"obj": obj, "range": [n["min"], n["max"]], "layer_height": if fine < usual { fine } else { usual }});
                    if last.is_none() && top > 4. { q["max"] = json!((top / 2.).round()); }
                    call("layers.edit", q).await?;
                }
                refresh().await
            }),
            "del" => { let Some((obj, r)) = range(rest.parse().unwrap_or(usize::MAX)) else { return }; job("", async move { call("layers.delete", json!({"obj": obj, "range": r})).await?; refresh().await }) }
            "edit" => {
                let (field, i) = rest.split_once(':').unwrap_or((rest, "0"));
                let Some((obj, r)) = range(i.parse().unwrap_or(usize::MAX)) else { return };
                let (unit, (low, high)) = with(|a| (a.s.unit(), limits(&a.s)));
                let fine = field == "layer_height";
                let v = units::read(value, if fine { Unit::Mm } else { unit }).filter(|v| if fine { *v >= low - 1e-6 && *v <= high + 1e-6 } else { *v >= 0. && *v < 1e5 });
                let Some(v) = v else { return not_taken(value, if fine { "Layer height" } else { "Height" }, &if fine { format!("{} to {} mm for this nozzle", number(low, 2), number(high, 2)) } else if unit == Unit::Inch { "a length like 1 1/2, 1.5 or 38 mm".into() } else { "a number".into() }) };
                // the wrong way round
                let other = r[if field == "min" { 1 } else { 0 }].as_f64().unwrap_or(0.);
                if !fine && if field == "min" { v >= other } else { v <= other } { return not_taken(value, if field == "min" { "From" } else { "Up to" }, if field == "min" { "a height below the upper one" } else { "a height above the lower one" }) }
                let q = json!({"obj": obj, "range": r, field: v});
                job("", async move { heed(&call("layers.edit", q).await?); refresh().await })
            }
            _ => {}
        }
    }

    async fn clear_ranges() -> Result<(), String> {
        let (obj, l) = with(|a| (a.s.info["obj"].clone(), a.s.info["ranges"].as_array().cloned().unwrap_or_default()));
        for r in l { call("layers.delete", json!({"obj": obj, "range": [r["min"], r["max"]]})).await?; }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};
    use serde_json::{Value, json};

    fn state(ranges: Value) -> State {
        let mut s = sample();
        s.tool = TOOL.into();
        s.info = json!({"obj": 0, "ranges": ranges, "vlh": {"enabled": true, "object": 0, "adaptive_quality": 0.5, "touch_action": 1, "reset_enabled": false}});
        s
    }

    #[test]
    fn both_ways() {
        let mut s = state(json!([]));
        let h = toolbox(&s);
        sound(&h);
        assert!(h.contains("heights-fit") && h.contains("id=\"heights-bar-1\" data-do=\"heights:bar:1\" checked") && !h.contains("heights-soft"));
        s.project["objects"][0]["variable_layer_height"] = json!(true);
        assert!(toolbox(&s).contains("heights-soft") && toolbox(&s).contains("heights-reset"));
        s.heights_by_hand = Some(true);
        let h = toolbox(&s);
        sound(&h);
        assert!(h.contains("This replaces the layers fitted to the shape") && h.contains("Set layers between two heights"));
        // what is there decides which of the two is shown first
        let mut s = state(json!([{"min": 0.0, "max": 5.0, "layer_height": 0.12, "extruder": 0}, {"min": 5.0, "max": 25.4, "layer_height": 0.28}]));
        let h = toolbox(&s);
        sound(&h);
        assert!(h.contains("id=\"heights-max-0\"") && h.contains("value=\"0.28\"") && h.contains("One more above it"));
        s.choice.inches = Some(true);
        let h = toolbox(&s);
        // heights follow what the person measures in, layers stay in mm
        assert!(h.contains("data-do=\"heights:edit:max:1\" inputmode=\"text\" value=\"1\"") && h.contains("value=\"0.28\""), "{h}");
        s.info["vlh"] = json!({"enabled": false});
        assert!(toolbox(&s).contains("Choose one whole part"));
        s.info = Value::Null;
        assert_eq!(toolbox(&s), "");
    }

    #[test]
    fn what_the_nozzle_can_do() {
        let mut s = state(json!([]));
        s.conf["printer"] = json!({"values": {"nozzle_diameter": ["0.4"], "min_layer_height": ["0.08"], "max_layer_height": ["0.28"]}});
        assert_eq!(limits(&s), (0.08, 0.28));
        s.conf["printer"] = json!({"values": {"nozzle_diameter": [0.6], "max_layer_height": ["0"]}});
        let (low, high) = limits(&s);
        assert!((low - 0.15).abs() < 1e-9 && (high - 0.45).abs() < 1e-9);
    }
}
