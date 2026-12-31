//! "What it costs": the box behind the cost in the preview. What is worked out and every sentence is `lookkit/src/cost.rs`, the same as in the
//! app; here it is shown, and what is typed is kept in this browser. Nothing is sent and no price is looked up.
use crate::{cost, draw::icon, state::State, units::Unit, words::escape as esc};
use serde_json::{Value, json};
use std::fmt::Write;

#[derive(Clone, Debug, Default)]
pub struct Costs {
    /// what the person told, as cost.rs keeps it
    pub prices: Value,
    /// the browser's language with its country: how money is written, and which
    pub tag: String,
    /// the opened item; the ones that are off are shown in Easy too
    pub open: String,
    pub all: bool,
    /// a number that was not taken: its field, what was typed, and why
    pub wrong: Option<(String, String, String)>,
}

/// Everything about the plate that is shown; `{"none": ...}` without a slice.
/// What a print costs that is not on the plate: from what its file says. `hung`: the prices of the spools it is from.
pub fn of(s: &State, facts: &Value, hung: &Value) -> Value {
    cost::page(&json!({"facts": facts, "hung": hung, "prices": s.costs.prices, "tag": s.costs.tag, "inches": s.unit() == Unit::Inch}))
}
pub fn report(s: &State) -> Value {
    cost::page(&json!({"facts": s.result["cost_facts"], "hung": crate::stock_box::of_plate(s)["prices"], "prices": s.costs.prices, "tag": s.costs.tag, "inches": s.unit() == Unit::Inch, "old": s.old().is_some(), "name": s.project["project"]}))
}

/// The line in the preview.
pub fn line(s: &State) -> String {
    let r = report(s);
    let Some(t) = r["line"].as_str() else { return String::new() };
    format!(r#"<button class="cost-line" id="cost" data-do="cost" aria-haspopup="dialog"><span>Cost</span><b>{}</b>{}</button>"#, esc(t), icon("right"))
}

fn text(v: &Value) -> String { esc(v.as_str().unwrap_or("")) }
fn list(v: &Value) -> &[Value] { v.as_array().map_or(&[], Vec::as_slice) }

fn field(s: &State, f: &Value) -> String {
    let id = f["id"].as_str().unwrap_or("");
    let wrong = s.costs.wrong.as_ref().filter(|w| w.0 == id);
    let (label, unit, hint) = (text(&f["label"]), text(&f["unit"]), text(&f["hint"]));
    let mut o = format!(r#"<label class="line-num"><span>{label}{}</span><span class="num"><input id="cost-{}" data-do="cost:set:{}" inputmode="decimal" autocomplete="off" value="{}"{}><small>{unit}</small></span></label>"#,
        if hint.is_empty() { String::new() } else { format!("<small>{hint}</small>") }, esc(&id.replace(' ', "_")), esc(id), wrong.map_or_else(|| text(&f["value"]), |w| esc(&w.1)), if wrong.is_some() { r#" aria-invalid="true" aria-describedby="cost-wrong""# } else { "" });
    if let Some(w) = wrong { let _ = write!(o, r#"<p class="cost-wrong" id="cost-wrong" role="alert">{}{}</p>"#, icon("warn"), esc(&w.2)); }
    o
}

fn item(s: &State, i: &Value) -> String {
    let id = i["id"].as_str().unwrap_or(""); let open = s.costs.open == id;
    let from = i["from"].as_str().unwrap_or(""); let off = from == "off";
    let color = i["color"].as_str().filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit()));
    let mut o = format!(r#"<li{}><button class="it" id="cost-i-{}" data-do="cost:open:{}" aria-expanded="{open}"><i{}></i><span><b>{}{}</b><small>{}</small>{}</span><strong class="{from}">{}</strong>{}</button>"#,
        if off { r#" class="off""# } else { "" }, id.replace(':', "-"), id, if off { String::new() } else { format!(r#" style="background:var(--{})""#, text(&i["role"])) },
        // what color the filament has is a dot at its name; the square is the color of the bar
        color.map_or(String::new(), |c| format!(r#"<i class="dot-of" style="background:{c}"></i>"#)), text(&i["name"]), text(&i["how"]),
        if (from != "own" || i["spool"].is_string()) && i["source"].as_str().is_some_and(|t| !t.is_empty()) { format!(r#"<small class="from {from}">{}{}</small>"#, icon(if from == "missing" { "warn" } else { "info" }), text(&i["source"])) } else { String::new() },
        i["amount"].as_str().map_or(if off { "Off".into() } else { "\u{2013}".into() }, esc), icon(if open { "up" } else { "down" }));
    if let Some(b) = i["button"].as_str().filter(|b| !b.is_empty() && !open) { let _ = write!(o, r#"<p class="paid"><button class="wide" id="cost-paid-{}" data-do="cost:type:{}">{}<span>{}</span></button></p>"#, id.replace(':', "-"), id, icon("pencil"), esc(b)); }
    if open {
        o += r#"<div class="in">"#;
        if !list(&i["lines"]).is_empty() {
            o += "<table>";
            for l in list(&i["lines"]) { let _ = write!(o, "<tr><td>{}</td><td>{}</td><td>{}</td></tr>", text(&l[0]), text(&l[1]), text(&l[2])); }
            o += "</table>";
        }
        for f in list(&i["fields"]) { o += &field(s, f); }
        if let Some(a) = i["all"].as_object() { let _ = write!(o, r#"<label class="check"><span>{}</span><input type="checkbox" id="cost-all" data-do="cost:set:{}"{}></label>"#, text(&a["label"]), text(&a["id"]), if a["on"] == true { " checked" } else { "" }); }
        if i["note"].as_str().is_some_and(|t| !t.is_empty()) { let _ = write!(o, r#"<p class="q">{}</p>"#, text(&i["note"])); }
        if i["spool"].is_string() { let _ = write!(o, r#"<p class="answers"><button id="cost-spool" data-do="stock:show:{}">{}<span>{}</span></button></p>"#, text(&i["spool"]), icon("spool"), text(&i["spool_button"])); }
        o += "</div>";
    }
    o + "</li>"
}

/// The box: the total and where it goes, every part of it, and what one does with it.
pub fn dialog(s: &State) -> String {
    let r = report(s);
    if let Some(t) = r["none"].as_str() { return format!(r#"<p class="ask">{}</p>"#, esc(t)) }
    let mut o = format!(r#"<div class="cost"><section class="sum"><p class="big">{}</p><p class="about">{}</p>"#, text(&r["total"]), text(&r["about"]));
    if r["missing"].as_str().is_some_and(|t| !t.is_empty()) { let _ = write!(o, r#"<p class="missing">{}{}</p>"#, icon("warn"), text(&r["missing"])); }
    if r["each"].is_string() { let _ = write!(o, r#"<p class="about">{}</p>"#, text(&r["each"])); }
    let bar = list(&r["bar"]);
    if !bar.is_empty() {
        o += r#"<div class="shares" aria-hidden="true">"#;
        for b in bar { let _ = write!(o, r#"<i style="flex-grow:{};background:var(--{})"></i>"#, b["share"].as_f64().unwrap_or(0.).max(0.6), text(&b["role"])); }
        o += r#"</div><ul class="legend">"#;
        for b in bar { let _ = write!(o, r#"<li><i style="background:var(--{})"></i>{} {}</li>"#, text(&b["role"]), text(&b["name"]), text(&b["percent"])); }
        o += "</ul>";
    }
    if r["old"].as_str().is_some_and(|t| !t.is_empty()) { let _ = write!(o, r#"<div class="say"><p><b>These are older numbers</b></p><p>{}</p><p class="answers"><button id="cost-slice" data-do="cost:slice"{}>{}<span>Slice again</span></button></p></div>"#, text(&r["old"]), if s.busy.is_some() { " disabled" } else { "" }, icon("slice")); }
    o += &crate::stock_box::note(s);
    for w in list(&r["waste"]) { let id = text(&w["id"]); let _ = write!(o, r#"<div class="say warn"><p><b>{}</b></p><p>{}</p><p class="answers"><button id="cost-{id}" data-do="cost:{id}">{}</button></p></div>"#, if id == "supports" { "Many supports" } else { "Much is purged" }, text(&w["text"]), text(&w["button"])); }
    o += r#"</section><section class="items"><ul>"#;
    let easy = s.mode() == crate::state::Mode::Easy && !s.costs.all;
    let items = list(&r["items"]);
    for i in items { if i["easy"] == true || !easy { o += &item(s, i); } }
    if easy && items.iter().any(|i| i["easy"] != true) { let _ = write!(o, r#"<li><button class="it" id="cost-more" data-do="cost:more"><i></i><span><b>More</b><small>{}</small></span>{}</button></li>"#, text(&r["more"]), icon("down")); }
    let _ = write!(o, r#"</ul><label class="line-num"><span>Currency</span><select id="cost-currency" data-do="cost:set:currency">{}</select></label></section><section class="rest">"#,
        list(&r["currencies"]).iter().map(|c| format!(r#"<option value="{}"{}>{}</option>"#, text(&c[0]), if c[0] == r["currency"] { " selected" } else { "" }, text(&c[1]))).collect::<String>());
    let parts = list(&r["objects"]);
    if !parts.is_empty() {
        o += "<h3>Each part</h3><ul>";
        for p in parts {
            let n = p["count"].as_u64().unwrap_or(1);
            let _ = write!(o, r#"<li><span>{}{}<small>{}{}</small></span><b>{}</b></li>"#, if n > 1 { format!("{n} \u{d7} ") } else { String::new() }, text(&p["name"]), text(&p["grams"]), p["each"].as_str().map_or(String::new(), |e| format!(", {}", esc(e))), text(&p["amount"]));
        }
        let _ = write!(o, r#"</ul><p class="q">{}</p>"#, text(&r["objects_note"]));
    }
    o += "<h3>Selling it</h3>"; o += &field(s, &r["sell"]["field"]);
    if r["sell"]["amount"].is_string() { let _ = write!(o, r#"<p class="sell"><span>Selling price</span><b>{}</b></p>"#, text(&r["sell"]["amount"])); }
    let _ = write!(o, r#"<p class="answers"><button id="cost-compare" data-do="compare">{}<span>Compare settings</span></button><button id="cost-csv" data-do="cost:csv">{}<span>Save as a table (CSV)</span></button><button id="cost-text" data-do="cost:text">{}<span>Copy as text</span></button></p><p class="q">Worked out on this device. Nothing is sent and no prices are looked up.</p></section></div>"#, icon("compare"), icon("save"), icon("copies"));
    o
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, kept};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{
        page::{dialog as open_box, download, el, render, say, show_tab, slice_this, with},
        state::{Dialog, Mode, Tab},
    };
    use wasm_bindgen::{JsCast, JsValue};

    const PRICES: &str = "oneslicer-web.prices";
    fn storage() -> Option<web_sys::Storage> { web_sys::window()?.local_storage().ok().flatten() }

    /// What was typed on earlier visits.
    pub fn kept(tag: String) -> Costs {
        let prices = storage().and_then(|s| s.get_item(PRICES).ok().flatten()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        Costs { prices, tag, ..Costs::default() }
    }

    fn set(field: &str, text: &str) {
        let r = with(|a| cost::set(&json!({"prices": a.s.costs.prices, "tag": a.s.costs.tag, "field": field, "text": text})));
        if let Some(e) = r["error"].as_str() {
            with(|a| a.s.costs.wrong = Some((field.into(), text.into(), e.into())));
        } else {
            with(|a| { a.s.costs.prices = r["prices"].clone(); a.s.costs.wrong = None; });
            if let Some(s) = storage() { let _ = s.set_item(PRICES, &r["prices"].to_string()); }
        }
        render();
    }
    fn focus(id: &str) { if let Some(e) = el(id) { let _ = e.unchecked_into::<web_sys::HtmlElement>().focus(); } }

    pub fn act(what: &str, value: &str) {
        let (verb, rest) = what.split_once(':').unwrap_or((what, ""));
        match verb {
            "" => { with(|a| { a.s.costs.open.clear(); a.s.costs.wrong = None; }); open_box(Some(Dialog::Cost)) }
            "open" => { with(|a| { let c = &mut a.s.costs; c.open = if c.open == rest { String::new() } else { rest.into() }; c.wrong = None; }); render() }
            // right into the first number of it
            "type" => {
                with(|a| { a.s.costs.open = rest.into(); a.s.costs.wrong = None; });
                render();
                let first = with(|a| report(&a.s)["items"].as_array().into_iter().flatten().find(|i| i["id"] == rest).and_then(|i| Some(format!("cost-{}", i["fields"][0]["id"].as_str()?.replace(' ', "_")))));
                if let Some(id) = first { focus(&id) }
            }
            "set" => set(rest, match value { "true" => "1", "false" => "0", v => v }),
            "more" => { with(|a| a.s.costs.all = true); render() }
            "slice" => { open_box(None); slice_this() }
            // "Clean or Thrifty", as in the app
            "colors" if with(|a| crate::purging::matters(&a.s)) => crate::purging::act("open", ""),
            "supports" | "colors" => {
                // Easy has the supports on its panel. With a nozzle for each color only the tower is left to change, a setting of Intermediate
                with(|a| { a.s.choice.group = if verb == "supports" { "supports" } else { "special" }.into(); if verb == "colors" && a.s.mode() == Mode::Easy { a.s.choice.mode = "middle".into() } });
                open_box(None);
                show_tab(Tab::Prepare)
            }
            "csv" => {
                let r = with(|a| report(&a.s));
                let bytes: JsValue = js_sys::Uint8Array::from(r["csv"].as_str().unwrap_or("").as_bytes()).into();
                say(if download(&bytes, r["file"].as_str().unwrap_or("cost.csv")).is_ok() { "Saved" } else { "It could not be saved" })
            }
            "text" => {
                let t = with(|a| report(&a.s)["text"].as_str().unwrap_or("").to_string());
                let Some(w) = web_sys::window() else { return };
                let c = js_sys::Reflect::get(&w.navigator(), &"clipboard".into()).unwrap_or(JsValue::UNDEFINED);
                let done = js_sys::Reflect::get(&c, &"writeText".into()).ok().and_then(|f| f.dyn_into::<js_sys::Function>().ok()).and_then(|f| f.call1(&c, &t.into()).ok()).is_some();
                if done { if let Some(e) = el("cost-text").and_then(|e| e.query_selector("span").ok().flatten()) { e.set_text_content(Some("Copied")) } }
                say(if done { "Copied" } else { "This browser does not let the page copy" })
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sliced() -> State {
        let mut s = State::default();
        s.costs.tag = "en-US".into();
        s.result = json!({"state": "done", "cost_facts": {"plate": 0, "time": 4140, "plate_size": [220, 220], "bed": 50, "printer": {"name": "Creality K1C 0.4 nozzle", "model": "Creality K1C", "time_cost": 0}, "filaments": [
            {"slot": 1, "preset": "Generic PLA @K1C-all", "brand": "Generic", "type": "PLA", "color": "#26A69A", "price": 20, "grams": 9.77, "tower": 3.7, "nozzle": 220},
            {"slot": 2, "preset": "PLA <b>\"x\"", "brand": "In&land", "type": "PLA", "color": "red;}", "price": 0, "grams": 1.93, "nozzle": 220}], "objects": [{"name": "Tee.stl", "grams": 7.8}, {"name": "<img src=x>", "grams": 1}]}});
        s
    }
    #[test]
    fn everything_in_the_box_is_written_safely() {
        let mut s = sliced();
        for open in ["", "filament:0", "filament:1", "power", "wear"] {
            s.costs.open = open.into(); s.costs.all = !open.is_empty();
            let h = dialog(&s);
            for bad in ["<b>\"x", "<img", "In&land", "red;}"] { assert!(!h.contains(bad), "{open}: {bad}") }
            for t in ["div", "section", "ul", "li", "button", "p", "span", "label", "table"] { assert_eq!(h.matches(&format!("<{t}>")).count() + h.matches(&format!("<{t} ")).count(), h.matches(&format!("</{t}>")).count(), "{open}: {t}") }
            // every number can be found by its name, and none is there twice
            let ids: Vec<&str> = h.split(" id=\"").skip(1).map(|x| x.split('"').next().unwrap()).collect(); let mut one = ids.clone(); one.sort(); one.dedup(); assert_eq!(one.len(), ids.len(), "{ids:?}");
        }
        assert!(dialog(&s).contains("Plate 1, Creality K1C, 1 h 9 min, 11.7 g"));
    }
    #[test]
    fn the_same_total_as_in_the_app() {
        // what the app says for this plate, from lookkit's own tests of the numbers: 9.77 g at 20 $/kg is 0.20, power 0.10 kWh at 0.18 is 0.02
        let s = sliced(); let r = report(&s); assert_eq!((r["total"].as_str(), r["line"].as_str()), (Some("$0.22"), Some("from $0.22"))); assert!(line(&s).contains("from $0.22"));
        assert_eq!(line(&State::default()), ""); assert!(dialog(&State::default()).contains("Slice the plate first"));
    }
    #[test]
    fn what_is_wrong_stays_in_the_field() {
        let mut s = sliced(); s.costs.open = "power".into(); s.costs.wrong = Some(("kwh".into(), "a lot".into(), "That is not a number.".into()));
        let h = dialog(&s); assert!(h.contains(r#"value="a lot" aria-invalid="true""#) && h.contains(r#"role="alert""#)); assert!(h.contains(">0.18<") || h.contains("0.18 per kWh"));
    }
}
