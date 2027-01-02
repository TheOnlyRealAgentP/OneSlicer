//! What the printer does at a height: a pause, another filament, or the person's own code. It is chosen at a layer of the preview, stands as a mark
//! beside the ruler, and the plate is sliced again with it. The engine keeps it with the plate (`Model::plates_custom_gcodes`).
use crate::{
    draw::icon,
    state::{Mode, State},
    words::{escape as esc, number},
};
use serde_json::Value;
use std::fmt::Write;

/// What the page knows of them.
#[derive(Clone, Debug, Default)]
pub struct Changes {
    /// the engine's list for the plate that is shown: `{layer, z, type, extruder, color, extra}`
    pub list: Vec<Value>,
    /// the plate and how many layers it had when the list was asked for
    pub of: (usize, usize),
    /// parts are printed one after the other: then there is no height that all of them share
    pub apart: bool,
}

/// The engine's kinds (CustomGCode::Type).
const COLOR: i64 = 0;
const PAUSE: i64 = 1;
const TOOL: i64 = 2;
const CODE: i64 = 4;

/// Does this printer know what a pause is? Without a command for it nothing would happen.
fn can_pause(s: &State) -> bool {
    let v = &s.conf["printer"]["values"]["machine_pause_gcode"];
    v.as_str().or(v[0].as_str()).is_none_or(|t| !t.trim().is_empty())
}
/// Those of the plate that is shown; after another one was chosen its list follows a moment later.
pub fn here(s: &State) -> &[Value] {
    if s.changes.of.0 == s.plate() { &s.changes.list } else { &[] }
}
fn at(s: &State, layer: usize) -> Option<&Value> {
    here(s).iter().find(|c| c["layer"].as_u64() == Some(layer as u64))
}
/// What one of them is, and its color.
fn said(s: &State, c: &Value) -> (String, String) {
    let slot = c["extruder"].as_u64().unwrap_or(1).max(1) as usize;
    match c["type"].as_i64() {
        Some(PAUSE) => ("Pause".into(), "var(--warn)".into()),
        Some(TOOL | COLOR) => {
            let f = s.slots().get(slot - 1).cloned().unwrap_or_default();
            let color = f["color"].as_str().or(c["color"].as_str()).filter(|t| t.len() == 7 && t.starts_with('#') && t[1..].bytes().all(|b| b.is_ascii_hexdigit())).unwrap_or("#888888").to_string();
            (format!("Filament {slot}{}", f["type"].as_str().map_or(String::new(), |t| format!(", {}", esc(t)))), color)
        }
        Some(CODE) => ("Own print code".into(), "var(--ink2)".into()),
        _ => ("The printer's template".into(), "var(--ink2)".into()),
    }
}

/// The marks beside the ruler; the handle of the ruler is 14 px high.
pub fn marks(s: &State) -> String {
    let n = s.layer_heights().len();
    if n < 2 { return String::new() }
    here(s).iter().filter_map(|c| Some((c["layer"].as_u64()? as f64 / (n - 1) as f64, said(s, c).1))).map(|(at, color)| format!(r#"<i style="bottom:calc((100% - 14px) * {at:.4} + 5px);background:{color}"></i>"#)).collect()
}

/// The box that opens at a layer.
pub fn dialog(s: &State, layer: usize) -> (String, String) {
    let z = s.layer_heights();
    let height = z.get(layer).copied().unwrap_or(0.);
    let title = format!("At layer {}, {} mm", layer + 1, number(height, 2));
    let row = |id: &str, does: &str, ic: &str, name: &str, line: &str, off: bool| format!(r#"<button class="card" id="change-{id}" data-do="changes:{does}"{}>{ic}<span><b>{name}</b><small>{line}</small></span></button>"#, if off { " disabled" } else { "" });
    let code = |text: &str, does: &str| format!(r#"<label class="line">Own print code (G-code), before this layer<textarea id="change-code" spellcheck="false" autocapitalize="off" wrap="off">
{}</textarea></label><button class="wide" id="change-code-go" data-do="changes:custom">{does}</button>"#, esc(text));
    let mut o = String::from(r#"<div class="for changes">"#);
    if let Some(c) = at(s, layer) {
        let (name, color) = said(s, c);
        let _ = write!(o, r#"<p class="is"><i style="background:{color}"></i><b>{name}</b></p>"#);
        if c["type"].as_i64() == Some(CODE) { o += &code(c["extra"].as_str().unwrap_or(""), "Take it over"); }
        return (title, o + &row("delete", &format!("delete:{layer}"), &icon("trash"), "Take it away", "The print goes on here as if nothing was.", false) + "</div>")
    }
    if s.changes.apart { return (title, o + r#"<p>With parts that are printed one after the other this is not possible: they do not share a height.</p></div>"#) }
    if layer == 0 { o += r#"<p class="q">This is the first layer. Drag the top handle of the ruler to where it shall happen.</p>"#; }
    let pause = can_pause(s);
    o += &row("pause", "pause", &icon("pause"), "Pause here", if pause { "Change the filament by hand, or put something in. The printer waits until you go on." } else { "This printer's settings have no command for a pause. Its own code can be added below." }, !pause);
    if s.slots().len() > 1 {
        let spiral = s.now("spiral_mode") == "1";
        for (i, f) in s.materials().iter().map(|(i, f)| (*i, f)) {
            let (name, color) = said(s, &serde_json::json!({"type": TOOL, "extruder": i + 1, "color": f["color"]}));
            o += &row(&format!("tool-{}", i + 1), &format!("tool:{}", i + 1), &format!(r#"<i class="dot-large" style="background:{color}"></i>"#), &format!("Go on with {}", name.replacen("Filament", "filament", 1)), if spiral { "Not while Vase is on." } else { "From here on up the whole plate is printed with it." }, spiral);
        }
    }
    if s.mode() != Mode::Easy { o += &code("", "Add this code"); }
    (title, o + "</div>")
}

/// In the panel of the preview: what happens where, with a way to take it back.
pub fn section(s: &State) -> String {
    if here(s).is_empty() { return String::new() }
    let mut o = String::from(r#"<section aria-labelledby="h-changes"><h2 id="h-changes">At a height</h2><ul class="changes">"#);
    for c in here(s) {
        let (name, color) = said(s, c);
        let (layer, z) = (c["layer"].as_u64().unwrap_or(0), number(c["z"].as_f64().unwrap_or(0.), 2));
        let _ = write!(o, r#"<li><i style="background:{color}"></i><span><b>{name}</b><small>Layer {}, {z} mm</small></span><button class="quiet square" id="change-del-{layer}" data-do="changes:delete:{layer}" aria-label="Take away: {name} at {z} mm">{}</button></li>"#, layer + 1, icon("trash"));
    }
    o + "</ul></section>"
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, look_up};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use crate::{
        page::{call, dialog, el, job, refresh, render, slice_this, with},
        state::Dialog,
    };
    use serde_json::json;
    use wasm_bindgen::JsCast;

    /// Asks for the list when another plate is shown or it has other layers than before.
    pub fn look_up() {
        let of = with(|a| (a.s.plate(), a.s.layer_heights().len()));
        if of.1 == 0 || with(|a| a.s.changes.of == of) { return }
        // what is known is that of another plate: a slow engine must not leave its marks here until it has answered
        with(|a| { if a.s.changes.of.0 != of.0 { a.s.changes.list.clear(); } a.s.changes.of = of; });
        wasm_bindgen_futures::spawn_local(async { if fetch(None).await.is_ok() { render() } });
    }
    async fn fetch(layer: Option<usize>) -> Result<(), String> {
        let (plate, z) = with(|a| (a.s.plate(), a.s.layer_heights()));
        let r = call("ticks.get", json!({"plate": plate, "layers": z, "layer": layer.map_or(-1, |l| l as i64)})).await?;
        with(|a| {
            if a.s.plate() != plate { return }
            a.s.changes.list = r["ticks"].as_array().cloned().unwrap_or_default();
            if layer.is_some() { a.s.changes.apart = r["menu"].as_array().into_iter().flatten().any(|m| m["id"] == "custom" && m["enabled"] == false); }   // own code needs no command of the printer, so it is only off for this reason
        });
        Ok(())
    }
    /// The engine keeps it, the plate has to be sliced again: that follows at once.
    fn change(layer: usize, what: String, code: Option<String>) {
        dialog(None);
        job("", async move {
            let (plate, z) = with(|a| (a.s.plate(), a.s.layer_heights()));
            let mut q = json!({"plate": plate, "layers": z, "layer": layer, "what": what});
            if let Some(c) = code { q["gcode"] = json!(c); }
            let r = call("ticks.change", q).await?;
            if r.is_null() { return Ok(()) }
            fetch(None).await?;
            refresh().await?;
            wasm_bindgen_futures::spawn_local(async { slice_this() });
            Ok(())
        });
    }
    pub fn act(what: &str) {
        let (verb, rest) = what.split_once(':').unwrap_or((what, ""));
        let layer = with(|a| if let Some(Dialog::Change(l)) = a.s.dialog { l } else { a.s.layer() });
        match verb {
            "open" => job("", async move { fetch(Some(layer)).await?; dialog(Some(Dialog::Change(layer))); Ok(()) }),
            "pause" => change(layer, "pause".into(), None),
            "tool" => change(layer, format!("tool:{rest}"), None),
            "delete" => change(rest.parse().unwrap_or(layer), "delete".into(), None),
            "custom" => {
                let text = el("change-code").map(|e| e.unchecked_into::<web_sys::HtmlTextAreaElement>().value()).unwrap_or_default();
                if text.trim().is_empty() { if let Some(e) = el("change-code") { let _ = e.unchecked_into::<web_sys::HtmlElement>().focus(); } return }
                change(layer, "custom".into(), Some(text));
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

    fn state(slots: Value, list: Value) -> State {
        let mut s = sample();
        s.preview = json!({"plate": 0, "layers": (1..=100).map(|i| i as f64 * 0.2).collect::<Vec<_>>(), "layer_range": [0, 49]});
        s.presets["filaments"] = slots;
        s.changes.list = list.as_array().cloned().unwrap();
        s
    }

    #[test]
    fn what_can_be_done_at_a_layer() {
        let one = json!([{"type": "PLA", "color": "#112233"}]);
        let mut s = state(one, json!([]));
        s.conf["printer"] = json!({"values": {"machine_pause_gcode": ["M400 U1"]}});
        let (t, h) = dialog(&s, 49);
        sound(&h);
        assert_eq!(t, "At layer 50, 10 mm");
        assert!(h.contains("changes:pause\">") && !h.contains("changes:tool") && !h.contains("change-code"), "one filament, Easy: {h}");
        // a printer without a command for it: nothing is offered that would do nothing
        s.conf["printer"] = json!({"values": {"machine_pause_gcode": [""]}});
        assert!(dialog(&s, 49).1.contains("changes:pause\" disabled"));
        s.choice.mode = "pro".into();
        assert!(dialog(&s, 49).1.contains("change-code"));
        s.changes.apart = true;
        assert!(!dialog(&s, 49).1.contains("changes:pause"));
    }

    #[test]
    fn what_is_there_already() {
        let mut s = state(json!([{"type": "PLA", "color": "#112233"}, {"type": "PETG", "color": "#D02020"}]), json!([{"layer": 9, "z": 2.0, "type": 2, "extruder": 2, "color": ""}, {"layer": 49, "z": 10.0, "type": 4, "extra": "M117 <b>"}, {"layer": 98, "z": 19.8, "type": 1}]));
        let h = section(&s);
        sound(&h);
        assert!(h.contains("Filament 2, PETG") && h.contains("Layer 10, 2 mm") && h.contains("#D02020") && h.contains("Own print code") && h.contains("Pause"));
        let m = marks(&s);
        assert!(m.matches("<i ").count() == 3 && m.contains("0.0909") && m.contains("0.9899"), "{m}");
        let (_, h) = dialog(&s, 49);
        sound(&h);
        assert!(h.contains("M117 &lt;b&gt;") && h.contains("changes:delete:49") && !h.contains("changes:pause"));
        assert!(dialog(&s, 30).1.contains("changes:tool:2") && dialog(&s, 30).1.contains("Go on with filament 2, PETG"));
        s.changes.list.clear();
        assert_eq!(section(&s) + &marks(&s), "");
    }
}
