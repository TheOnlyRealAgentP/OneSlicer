//! Looking inside: a cut through the picture, from the side one looks at, on the plate and in the preview. Only the picture is cut, never the
//! print; the engine draws it (`section.*`). In Prepare it is a box like that of a tool, in the preview a part of the panel.
use crate::{extra::button, state::State};

pub const TOOL: &str = "Look inside";

/// The slider and its two buttons; `s.inside` is how far the cut has gone in, from 0 (whole) to 1.
fn controls(s: &State) -> String {
    let v = (s.inside * 100.).round();
    format!(r#"<label class="slide"><span>How far it is cut open<output id="inside-text">{v} %</output></span><input type="range" id="inside" data-do="x:inside:to" min="0" max="100" step="1" value="{v}" aria-label="How far it is cut open" aria-valuetext="{v} %"></label><div class="two">{}{}</div>"#,
        button("inside-turn", "x:inside:turn", "Cut from here", s.inside > 0.), button("inside-whole", "x:inside:whole", "Whole again", s.inside > 0.))
}
/// The box over the plate.
pub fn view(s: &State) -> String {
    controls(s) + "<p class=\"q\">The cut goes in from the side you looked from. For another side turn the view and press \u{201c}Cut from here\u{201d}. It is only for looking, and it stays while you paint or slice.</p>"
}
/// In the panel of the preview.
pub fn section(s: &State) -> String {
    format!(r#"<section aria-labelledby="h-inside"><h2 id="h-inside">{TOOL}</h2>{}</section>"#, controls(s))
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use crate::page::{call, el, look, render, with};
    use serde_json::json;
    use std::cell::Cell;
    use wasm_bindgen_futures::spawn_local;

    thread_local! {
        static NEXT: Cell<Option<f64>> = const { Cell::new(None) };
        static BUSY: Cell<bool> = const { Cell::new(false) };
    }
    /// Only the last place counts, however fast the hand is.
    fn to(v: f64) {
        with(|a| a.s.inside = v);
        NEXT.set(Some(v));
        if BUSY.replace(true) { return }
        spawn_local(async {
            while let Some(v) = NEXT.take() { let _ = call("section.set", json!({"ratio": v})).await; look(json!({"do": "redraw"})); }
            BUSY.set(false);
        });
    }
    pub fn act(verb: &str, value: &str, done: bool) {
        match verb {
            "to" => {
                let v = value.parse::<f64>().unwrap_or(0.).clamp(0., 100.);
                to(v / 100.);
                // the slider is not drawn anew under the hand
                if done { render() } else if let Some(e) = el("inside-text") { e.set_text_content(Some(&format!("{v} %"))); }
            }
            "turn" => spawn_local(async { let _ = call("section.align", json!({})).await; look(json!({"do": "redraw"})); }),
            "whole" => whole(),
            _ => {}
        }
    }
    /// Opened for the first time it shows at once what it does.
    pub fn open() {
        if with(|a| a.s.inside) == 0. { to(0.5); spawn_local(async { let _ = call("section.align", json!({})).await; look(json!({"do": "redraw"})); }); }
    }
    pub fn whole() {
        if with(|a| a.s.inside) > 0. { to(0.); }
        render();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};

    #[test]
    fn whole_and_cut() {
        let mut s = sample();
        for (v, off) in [(0., 2), (0.425, 0)] {
            s.inside = v;
            for o in [view(&s), section(&s)] { sound(&o); assert_eq!(o.matches(" disabled").count(), off, "{o}"); }
        }
        assert!(view(&s).contains("43 %") && view(&s).contains("\u{201c}Cut from here\u{201d}"));
    }
}
