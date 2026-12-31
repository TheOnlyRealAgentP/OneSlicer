//! A color made from others: the engine looks for the mixture of the materials that are there, or of the basic colors of a maker, that comes
//! nearest to it (`filaments.decompose`), and asks which one it shall be (`color_decompose`). This is its box; the result is a mixed color.
use crate::{state::State, words::escape as esc};
use serde_json::Value;
use std::fmt::Write;

fn hex(v: &Value) -> &str { v.as_str().filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())).unwrap_or("#888888") }
/// The ways to mix it, as they are called here.
const WAYS: [&str; 3] = ["From your materials", "From cyan, magenta, yellow and white", "From red, yellow, blue and white"];

pub fn dialog(v: &Value) -> (String, String) {
    let mut o = String::from(r#"<div class="for apart">"#);
    let (want, get) = (hex(&v["target"]), hex(&v["matched"]));
    let _ = write!(o, r#"<div class="nearest"><span style="background:{want}"></span><span style="background:{get}"></span></div><p class="ends"><span>What you want</span><span>What comes out, about</span></p>"#);
    let items = v["items"].as_array().cloned().unwrap_or_default();
    let mut opts = String::new();
    for (i, it) in items.iter().enumerate() {
        let label = esc(it["label"].as_str().unwrap_or(""));
        if it["group"] == true { let _ = write!(opts, r#"{}<optgroup label="{label}">"#, if opts.is_empty() { "" } else { "</optgroup>" }); }
        else { let _ = write!(opts, r#"<option value="{i}"{}>{label}</option>"#, if v["selection"] == i { " selected" } else { "" }); }
    }
    if opts.contains("<optgroup") { opts += "</optgroup>"; }
    let _ = write!(o, r#"<label class="line">Kind of material<select id="apart-kind" data-do="apart:kind">{opts}</select></label><div class="kinds" role="radiogroup" aria-label="How it is mixed">"#);
    let mut any = false;
    for (m, name) in WAYS.iter().enumerate() {
        let c = &v["cards"][m];
        let comps = c["components"].as_array().cloned().unwrap_or_default();
        if c["visible"] != true || comps.is_empty() { continue }
        any = true;
        let bar: String = comps.iter().map(|x| { let r = x["ratio"].as_f64().unwrap_or(0.).max(1.); format!(r#"<i style="background:{};flex:{r:.0}" title="{r:.0} %"></i>"#, hex(&x["color"])) }).collect();
        let shares: Vec<String> = comps.iter().map(|x| format!("{:.0} %", x["ratio"].as_f64().unwrap_or(0.))).collect();
        let _ = write!(o, r#"<label class="kind"><input type="radio" name="apart-way" id="apart-way-{m}" data-do="apart:way:{m}"{}><span><b>{name}</b><span class="portions">{bar}</span><small>{}</small></span></label>"#, if v["mode"] == m { " checked" } else { "" }, shares.join(" + "));
    }
    o += "</div>";
    if !any { o += r#"<p>It takes at least two materials of the same kind. Add another one, or choose one of the kinds under the basic colors.</p>"#; }
    if let Some(w) = v["warning"].as_str().filter(|w| !w.is_empty()) { let _ = write!(o, r#"<p class="said" role="status">{}</p>"#, esc(w)); }
    let _ = write!(o, r#"<p class="q">It becomes a mixed color of its own, below your materials. Basic colors that are missing are added. Your parts keep the color they have until you give them this one.</p><p class="answers"><button id="apart-ok" data-do="apart:ok"{}>Take it over</button><button id="apart-no" data-do="close">Cancel</button></p></div>"#, if v["ok"] == true && any { "" } else { " disabled" });
    ("Make this color from others".into(), o)
}
/// In the box of a material.
pub fn button(s: &State, slot: usize) -> String {
    if s.mode() == crate::state::Mode::Easy || s.slots().len() >= 16 || !s.materials().iter().any(|m| m.0 == slot) { return String::new() }
    format!(r#"<p class="answers apart-to"><button id="mat-apart" data-do="apart:open:{slot}">Make this color from others</button></p>"#)
}

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, ask, closed};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{page::{answer, call, dialog as show, job, refresh, with, with_note}, state::Dialog, words::{Notice, Tone}};
    use serde_json::json;

    thread_local! { static CLOSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    /// The engine asks. Somebody who closed the box while the next picture of it was still on its way has said no already.
    pub fn ask(v: Value) -> Option<Value> {
        if CLOSED.with(|c| c.take()) { return Some(json!({"action": "cancel"})) }
        put(v);
        None
    }
    pub fn closed(v: &Value) { if v["sent"] == true { CLOSED.with(|c| c.set(true)) } else { answer(json!({"action": "cancel"})) } }
    fn put(v: Value) { with(|a| a.s.dialog = Some(Dialog::Extra("apart".into(), v))); }
    pub fn act(rest: &str, value: &str) {
        let (verb, rest) = rest.split_once(':').unwrap_or((rest, ""));
        if verb == "open" {
            let i: usize = rest.parse().unwrap_or(0);
            show(None);
            CLOSED.with(|c| c.set(false));
            return job("", async move {
                let before = with(|a| a.s.mixed.as_array().map_or(0, Vec::len));
                call("filaments.decompose", json!({"index": i})).await?;
                with(|a| a.files.clear());
                refresh().await?;
                if with(|a| a.s.mixed.as_array().map_or(0, Vec::len)) > before {
                    let n = with(|a| a.s.mixed.as_array().and_then(|l| l.last()).and_then(|m| m["index"].as_u64())).unwrap_or(0) + 1;
                    with_note(Notice::new(Tone::Info, &format!("Color {n} is mixed"), "Give it to your parts under Parts, or paint with it.", &[]));
                }
                Ok(())
            })
        }
        // one answer for each question: the engine works out the next picture of the box and asks again
        let Some(mut v) = with(|a| match &a.s.dialog { Some(Dialog::Extra(k, v)) if k == "apart" => Some(v.clone()), _ => None }).filter(|v| v["sent"] != true) else { return };
        let said = match verb {
            "kind" => json!({"action": "type", "selection": value.parse::<i64>().unwrap_or(0)}),
            "way" => json!({"action": "mode", "mode": rest.parse::<i64>().unwrap_or(0)}),
            "ok" => { show(None); return answer(json!({"action": "ok"})) }
            _ => return,
        };
        v["sent"] = json!(true);
        put(v);
        answer(said);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};
    use serde_json::json;

    #[test]
    fn the_ways_that_there_are() {
        let card = |on: bool, l: &[(&str, i64)]| json!({"visible": on, "components": l.iter().map(|(c, r)| json!({"color": c, "ratio": r})).collect::<Vec<_>>()});
        let mut v = json!({"target": "#12AB34", "matched": "red;x", "selection": 1, "mode": 1, "ok": true, "warning": "", "items": [{"label": "Yours", "group": true}, {"label": "a<b", "group": false}, {"label": "Basic", "group": true}, {"label": "c", "group": false}],
            "cards": [card(true, &[("#000000", 40), ("#FFFFFF", 60)]), card(true, &[("#00FFFF", 34), ("#FFFF00", 33), ("x", 33)]), card(false, &[("#FF0000", 50), ("#0000FF", 50)])]});
        let (_, o) = dialog(&v);
        sound(&o);
        assert!(o.contains("#12AB34") && !o.contains("red;x") && !o.contains("a<b") && o.contains(r#"<option value="1" selected>a&lt;b</option></optgroup><optgroup label="Basic">"#));
        assert!(o.contains("40 % + 60 %") && o.contains(r#"id="apart-way-1" data-do="apart:way:1" checked"#) && !o.contains("apart-way-2") && !o.contains("disabled"));
        v["cards"] = json!([]);
        sound(&dialog(&v).1);
        assert!(dialog(&v).1.contains("at least two materials") && dialog(&v).1.contains(r#"data-do="apart:ok" disabled"#));
        let mut s = sample();
        assert_eq!(button(&s, 0), "");
        s.choice.mode = "pro".into();
        assert!(button(&s, 0).contains("apart:open:0") && button(&s, 9).is_empty());
    }
}
