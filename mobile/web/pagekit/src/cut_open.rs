//! A look into the part in the design tool: where it is cut open and how far. Only the picture is cut, never the part; how is decided by the design tool
//! (cadkit `section.rs`), here are its controls.
use crate::{design::{section, seg, wide}, extra::{f, slider, t}};
use serde_json::{Value, json};

/// In the panel, below the size of the part. `v`: what the design tool says there is to show.
pub fn panel(v: &Value) -> String {
    let x = &v["section"];
    if !x.is_object() { return section("", &wide("d-inside", "d-section:on", "hollow", "Look inside", true)) }
    let unit = if v["inches"] == true { "in" } else { "mm" };
    let (deep, whole) = (f(x, "deep"), f(x, "whole"));
    let mut b = seg("d-section", "Cut open from", &[("front", "Front"), ("side", "Side"), ("top", "Top")], t(x, "way"), "d-section");
    b += &format!(r#"<label class="line-num"><span>Cut away</span><span class="num"><input id="d-section-deep" data-do="d-section:typed" inputmode="{}" value="{}" aria-label="Cut away, {unit}" autocomplete="off"><small>{unit}</small></span></label>"#, if unit == "in" { "text" } else { "decimal" }, crate::words::escape(t(x, "value")));
    b += &slider("d-section-to", "x:open:to", "How far it is cut open", &format!("{} {unit}", t(x, "value")), (0., (whole * 1000.).round() / 1000., 0.01), (deep * 100.).round() / 100., true);
    b += &format!(r#"<div class="two">{}{}</div>"#, wide("d-section-flip", "d-section:flip", "mirror", "The other half", true), wide("d-section-off", "d-section:off", "", "Whole again", true));
    if v["selected"] == "face" && x["way"] != "face" { b += &wide("d-section-face", "d-section:face", "", "Along this face", true); }
    section("Look inside", &b)
}
/// What a press means for the design tool.
pub fn command(rest: &str, value: &str) -> Value {
    match rest { "typed" => json!({"do": "section", "value": value}), way => json!({"do": "section", "way": way}) }
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use crate::page::{call, el, look, with};
    use serde_json::json;
    use std::cell::Cell;
    use wasm_bindgen_futures::spawn_local;

    thread_local! {
        static NEXT: Cell<Option<f64>> = const { Cell::new(None) };
        static BUSY: Cell<bool> = const { Cell::new(false) };
    }
    /// The slider. Only the last place counts, however fast the hand is, and the panel is not drawn anew under it.
    pub fn act(verb: &str, value: &str, done: bool) {
        let Ok(v) = value.parse::<f64>() else { return };
        if verb != "to" { return }
        if !done { with(|a| a.held = true); }
        NEXT.set(Some(v));
        if BUSY.replace(true) { return }
        spawn_local(async {
            while let Some(v) = NEXT.take() {
                let r = call("cad.call", json!({"do": "section", "deep": v})).await;
                // drawn to the middle of a hole: the number says where it really is
                if let (Ok(r), Some(e)) = (r, el("d-section-to-text")) { if let Some(v) = r["section"]["value"].as_str() { e.set_text_content(Some(&format!("{v} {}", if r["inches"] == true { "in" } else { "mm" }))); } }
                look(json!({"do": "redraw"}));
            }
            BUSY.set(false);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::sound;

    #[test]
    fn a_look_inside_says_how_far() {
        let closed = panel(&json!({"parts": 1}));
        assert!(closed.contains("Look inside") && !closed.contains("range"), "{closed}");
        let v = json!({"selected": "face", "section": {"way": "side", "deep": 12.5, "whole": 40.0, "value": "12.5"}});
        let h = panel(&v);
        for x in [r#"id="d-section-side" data-do="d-section:side" checked"#, r#"value="12.5""#, r#"max="40""#, "12.5 mm", "Along this face", "Whole again", "The other half"] { assert!(h.contains(x), "{x}: {h}"); }
        sound(&h);
        let inches = panel(&json!({"inches": true, "section": {"way": "face", "deep": 25.4, "whole": 50.8, "value": "1"}}));
        assert!(inches.contains("1 in") && !inches.contains("checked") && !inches.contains("Along this face"), "{inches}");
    }
    #[test]
    fn presses_become_commands() {
        assert_eq!(command("flip", "on"), json!({"do": "section", "way": "flip"}));
        assert_eq!(command("typed", "1/2"), json!({"do": "section", "value": "1/2"}));
    }
}
