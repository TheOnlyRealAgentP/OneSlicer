//! "Arrange" with its choices (`ArrangeDialog.kt`): the gap, whether parts may be turned, one plate per color.
//! `v`: the engine's `arrange.options`, with what was typed for the gap.
use crate::{extra::*, state::{Mode, State}};
use serde_json::Value;

/// The app asks in every mode but Easy, and in Easy too when parts lie on several plates.
pub fn asks(s: &State) -> bool {
    s.mode() != Mode::Easy || s.used_plates().len() > 1
}
pub fn dialog(s: &State, v: &Value) -> (String, String) {
    let gap = f(v, "gap");
    let typed = v["typed"].as_str().map_or_else(|| if gap == 0. { String::new() } else { shown(s, gap) }, str::to_string);
    let mut o = r#"<div class="for">"#.to_string();
    o += &field("arrange-gap", "x:arrange:gap", "Gap between parts", &crate::words::escape(&typed), s.unit().name()).replace("<input ", r#"<input placeholder="Automatic" "#);
    o += &check("arrange-turn", "x:arrange:turn", "Parts may be turned", b(v, "turn"), true);
    if s.slots().len() > 1 { o += &check("arrange-colors", "x:arrange:by_color", "One plate per color", b(v, "by_color"), true); }
    o += &check("arrange-spare", "x:arrange:spare", "Use a different spot each time", b(v, "spare"), true);
    o += r#"<p class="q">Less wear: small prints go where the plate has been used least.</p>"#;
    o += r#"<p class="answers"><button id="arrange-go" data-do="x:arrange:go">Arrange</button><button id="arrange-no" data-do="close">Cancel</button></p></div>"#;
    ("Arrange".into(), o)
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use crate::{page::*, state::Dialog, units};
    use serde_json::{Value, json};

    pub fn open() {
        job("", async {
            let v = call("arrange.options", json!({})).await?;
            dialog(Some(Dialog::Extra("arrange".into(), v)));
            Ok(())
        });
    }
    pub fn act(verb: &str, value: &str) {
        let Some(Dialog::Extra(k, mut v)) = with(|a| a.s.dialog.clone()) else { return };
        match verb {
            // typed text is only noted: drawing the box anew would take the button away from under the pointer
            "gap" => { v["typed"] = json!(value); return with(|a| a.s.dialog = Some(Dialog::Extra(k, v))) }
            "turn" | "by_color" | "spare" => v[verb] = json!(value == "true"),
            "go" => {
                // not touched: exactly what it was; empty: the engine chooses
                let gap = match v["typed"].as_str() {
                    None => v["gap"].as_f64().unwrap_or(0.),
                    Some(t) if t.trim().is_empty() => 0.,
                    Some(t) => match units::read(t, with(|a| a.s.unit())).filter(|g| (0. ..=100.).contains(g)) {
                        Some(g) => g,
                        None => return not_taken(t, "Gap", "a length from 0 to 100 mm"),
                    },
                };
                dialog(None);
                let q: Value = json!({"gap": gap, "turn": v["turn"] == true, "by_color": v["by_color"] == true, "spare": v["spare"] == true});
                return job("Arranging", async move {
                    call("arrange.options", q).await?;
                    let plate = with(|a| a.s.plate());
                    call("arrange", json!({"plate": plate})).await?;
                    crate::stock_box::spare().await?;
                    refresh().await
                });
            }
            _ => return,
        }
        dialog(Some(Dialog::Extra(k, v)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;
    use crate::view::tests::sound;
    use serde_json::json;
    #[test]
    fn the_choices() {
        let mut s = sample();
        let (_, h) = dialog(&s, &json!({"gap": 0.0, "turn": true}));
        sound(&h);
        assert!(h.contains(r#"placeholder="Automatic""#) && h.contains("Parts may be turned"), "{h}");
        let (_, h) = dialog(&s, &json!({"gap": 6.0}));
        assert!(h.contains(r#"value="6""#));
        s.choice.mode = "middle".into();
        assert!(asks(&s));
    }
}
