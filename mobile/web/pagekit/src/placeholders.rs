//! Placeholders for the printer's own code: names in brackets that the slicer fills in, like `[nozzle_temperature]`. The engine knows which of them
//! are there for each kind of code and what they mean (`gcode.placeholders`, `gcode.describe`); here they are found, explained and put in.
use crate::{draw::icon, state::State, words::escape as esc};
use serde_json::Value;
use std::fmt::Write;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Holders {
    /// the setting they were asked for, and the engine's tree of them
    pub key: String,
    pub tree: Value,
    pub open: bool,
    pub search: String,
    /// groups that were opened or closed by hand, by their place in the tree ("0.2")
    pub folds: Vec<(String, bool)>,
    /// the one that was pressed, and what it means
    pub now: String,
    pub about: String,
}
/// Is this a setting that holds code?
pub fn fits(key: &str) -> bool {
    key.ends_with("_gcode") || key.ends_with("_gcode_format")
}
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
/// A node by its place, and the name of the group at the top it belongs to.
pub fn at<'a>(tree: &'a Value, place: &str) -> Option<(&'a Value, &'a str)> {
    let mut l = tree;
    let mut found = None;
    for i in place.split('.') {
        let n = l.get(i.parse::<usize>().ok()?)?;
        found = Some((n, found.map_or(text(n, "text"), |f: (&Value, &'a str)| f.1)));
        l = &n["children"];
    }
    found
}

fn leaf(h: &Holders, n: &Value, place: &str, o: &mut String) {
    let on = h.now == place;
    let _ = write!(o, r#"<li class="leaf"><button id="hold-{0}" data-do="hold:pick:{place}" aria-expanded="{on}"><code>{1}</code></button>"#, place.replace('.', "-"), esc(text(n, "text")));
    if on { let _ = write!(o, r#"<div class="about"><p>{}</p><button class="wide" id="hold-put" data-do="hold:put:{place}">{}<span>Put it in</span></button></div>"#, esc(&h.about).replace('\n', "<br>"), icon("plus")); }
    *o += "</li>";
}
fn walk(h: &Holders, l: &Value, before: &str, o: &mut String) {
    for (i, n) in l.as_array().into_iter().flatten().enumerate() {
        let place = if before.is_empty() { i.to_string() } else { format!("{before}.{i}") };
        if !n["children"].is_array() { leaf(h, n, &place, o); continue }
        let open = h.folds.iter().find(|f| f.0 == place).map_or(n["expand"] == true, |f| f.1);
        let _ = write!(o, r#"<li><button class="group" id="hold-{}" data-do="hold:fold:{place}" aria-expanded="{open}">{}<span>{}</span></button>"#, place.replace('.', "-"), icon(if open { "down" } else { "right" }), esc(text(n, "text")));
        if open { *o += "<ul>"; walk(h, &n["children"], &place, o); *o += "</ul>"; }
        *o += "</li>";
    }
}
/// Every placeholder with these letters in its name, each once.
fn found(h: &Holders) -> Vec<(String, &Value)> {
    fn all<'a>(l: &'a Value, before: &str, q: &str, out: &mut Vec<(String, &'a Value)>) {
        for (i, n) in l.as_array().into_iter().flatten().enumerate() {
            let place = if before.is_empty() { i.to_string() } else { format!("{before}.{i}") };
            if n["children"].is_array() { all(&n["children"], &place, q, out) } else if text(n, "text").to_lowercase().contains(q) && !out.iter().any(|o| o.1["text"] == n["text"]) { out.push((place, n)) }
        }
    }
    let mut out = vec![];
    all(&h.tree, "", &h.search.trim().to_lowercase(), &mut out);
    out
}
/// The part of the box that changes while one looks for something.
pub fn list(s: &State) -> String {
    let h = &s.holders;
    if !h.open { return String::new() }
    if h.tree.is_null() { return r#"<p class="q" aria-busy="true">Asking for them</p>"#.into() }
    let mut o = String::from(r#"<ul class="holders">"#);
    if h.search.trim().is_empty() { walk(h, &h.tree, "", &mut o); return o + "</ul>" }
    let l = found(h);
    if l.is_empty() { return r#"<p class="q" role="status">None with these letters.</p>"#.into() }
    for (place, n) in l.iter().take(60) { leaf(h, n, place, &mut o); }
    o += "</ul>";
    if l.len() > 60 { let _ = write!(o, r#"<p class="q">{} of them, the first 60 are shown.</p>"#, l.len()); }
    o
}
/// Below the text of a code.
pub fn part(s: &State, key: &str) -> String {
    if !fits(key) { return String::new() }
    let open = s.holders.open;
    format!(r#"<div class="holding"><button class="wide" id="hold-open" data-do="hold:open" aria-expanded="{open}">{}<span>Values that the slicer fills in</span></button>{}<div id="hits">{}</div></div>"#, icon("braces"),
        if open { format!(r#"<label class="find">{}<input type="search" id="hold-find" data-do="hold-find" value="{}" placeholder="Temperature, height, layer" aria-label="Find a value" autocomplete="off" autocapitalize="off" spellcheck="false"></label>"#, icon("search"), esc(&s.holders.search)) } else { String::new() }, list(s))
}

/// The text with a placeholder put in where the cursor stands (counted in UTF-16, as browsers do), and what is marked afterwards: at the end it gets a
/// line of its own; between "[]" the cursor waits for a number, "[current_extruder]" is marked so that another one can be typed.
pub fn insert(t: &str, from: usize, to: usize, what: &str) -> (String, usize, usize) {
    let u: Vec<u16> = t.encode_utf16().collect();
    let (from, to) = (from.min(u.len()), to.clamp(from.min(u.len()), u.len()));
    let line = to == u.len() && !u[..from].is_empty() && u[..from].last() != Some(&10);
    let put: Vec<u16> = if line { format!("\n{what}") } else { what.to_string() }.encode_utf16().collect();
    let end = from + put.len();
    let all = [&u[..from], &put, &u[to..]].concat();
    let (a, b) = if what.ends_with("[]") { (end - 1, end - 1) } else if what.ends_with("[current_extruder]") { (end - 17, end - 1) } else { (end, end) };
    (String::from_utf16_lossy(&all), a, b)
}

#[cfg(target_arch = "wasm32")]
pub use on_page::act;
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{page::{call, el, hits, render, with}, state::Dialog};
    use serde_json::json;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::spawn_local;

    fn key() -> Option<String> {
        with(|a| match &a.s.dialog { Some(Dialog::Code(kind, i)) => a.s.rows(kind).get(*i).map(|r| r.key.clone()), _ => None })
    }
    /// The program's own pages of settings: they are the last group of the tree.
    fn tabs() -> Value {
        with(|a| Value::Array(["print", "filament", "printer"].iter().map(|kind| {
            let rows = a.s.rows(kind);
            json!({"type": kind, "pages": crate::settings::pages(&rows).iter().map(|p| json!({"title": p, "icon": "", "keys": rows.iter().filter(|r| r.page == *p).map(|r| r.key.clone()).collect::<Vec<_>>()})).collect::<Vec<_>>()})
        }).collect()))
    }
    pub fn act(rest: &str, value: &str) {
        let (verb, rest) = rest.split_once(':').unwrap_or((rest, ""));
        match verb {
            "open" => {
                let Some(k) = key() else { return };
                // the text that was typed stays: only what is around it changes
                let typed = el("query").map(|e| e.unchecked_into::<web_sys::HtmlTextAreaElement>().value());
                let new = with(|a| { let h = &mut a.s.holders; if h.key != k { *h = Holders { key: k.clone(), ..Holders::default() }; } h.open = !h.open; h.open && h.tree.is_null() });
                render();
                if let (Some(t), Some(e)) = (typed, el("query")) { e.unchecked_into::<web_sys::HtmlTextAreaElement>().set_value(&t); }
                if !new { return }
                spawn_local(async move {
                    let r = call("gcode.placeholders", json!({"key": k, "tabs": tabs()})).await;
                    with(|a| if a.s.holders.key == k { a.s.holders.tree = r.map_or(json!([]), |r| r["tree"].clone()); });
                    hits();
                });
            }
            "find" => { with(|a| { a.s.holders.search = value.into(); a.s.holders.now.clear(); }); hits() }
            "fold" => {
                with(|a| { let h = &mut a.s.holders; let was = h.folds.iter().find(|f| f.0 == rest).map_or_else(|| at(&h.tree, rest).is_some_and(|n| n.0["expand"] == true), |f| f.1); h.folds.retain(|f| f.0 != rest); h.folds.push((rest.into(), !was)); });
                again(rest);
            }
            "pick" => {
                let place = rest.to_string();
                let Some((k, top)) = with(|a| { let h = &mut a.s.holders; if h.now == place { h.now.clear(); return None } h.now = place.clone(); h.about = "\u{2026}".into(); at(&h.tree, &place).map(|(n, top)| (text(n, "key").to_string(), top.to_string())) }) else { return again(&place) };
                spawn_local(async move {
                    let r = call("gcode.describe", json!({"key": k, "category": top})).await.unwrap_or_default();
                    with(|a| if a.s.holders.now == place { a.s.holders.about = [text(&r, "label"), text(&r, "description")].iter().filter(|t| !t.trim().is_empty()).cloned().collect::<Vec<_>>().join("\n"); });
                    again(&place);
                });
            }
            "put" => {
                let Some(what) = with(|a| at(&a.s.holders.tree, rest).map(|n| text(n.0, "text").to_string())) else { return };
                let Some(e) = el("query") else { return };
                let e: web_sys::HtmlTextAreaElement = e.unchecked_into();
                let all = e.value().encode_utf16().count();
                let (from, to) = (e.selection_start().ok().flatten().map_or(all, |v| v as usize), e.selection_end().ok().flatten().map_or(all, |v| v as usize));
                let (t, a, b) = insert(&e.value(), from, to, &what);
                e.set_value(&t);
                let _ = e.focus();
                let _ = e.set_selection_range(a as u32, b as u32);
            }
            _ => {}
        }
    }
    /// The list anew; what was pressed keeps the focus.
    fn again(place: &str) {
        hits();
        if let Some(e) = el(&format!("hold-{}", place.replace('.', "-"))) { let _ = e.unchecked_into::<web_sys::HtmlElement>().focus(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};
    use serde_json::json;

    #[test]
    fn found_opened_and_put_in() {
        let mut s = sample();
        assert!(part(&s, "machine_start_gcode").contains("hold-open") && part(&s, "notes").is_empty() && list(&s).is_empty());
        s.holders = Holders { open: true, tree: json!([{"text": "Layers", "expand": true, "children": [{"text": "layer_z", "key": "layer_z"}, {"text": "Hidden", "children": [{"text": "nozzle_temperature[current_extruder]", "key": "nozzle_temperature"}]}]}, {"text": "Again", "children": [{"text": "layer_z", "key": "layer_z"}]}]), ..Holders::default() };
        let o = part(&s, "machine_start_gcode");
        sound(&o);
        assert!(o.contains("hold-0-0") && !o.contains("hold-0-1-0") && !o.contains("hold-1-0"));
        assert_eq!(at(&s.holders.tree, "0.1.0").map(|n| (n.0["key"].clone(), n.1)), Some((json!("nozzle_temperature"), "Layers")));
        assert!(at(&s.holders.tree, "0.9").is_none() && at(&s.holders.tree, "x").is_none());
        s.holders.search = "TEMP".into();
        (s.holders.now, s.holders.about) = ("0.1.0".into(), "a<b\nc".into());
        let o = list(&s);
        sound(&o);
        assert!(o.contains("hold-put") && o.contains("a&lt;b<br>c") && !o.contains("layer_z"));
        s.holders.search = "layer".into();
        assert_eq!(list(&s).matches("class=\"leaf\"").count(), 1, "each once");
        s.holders.search = "qq".into();
        assert!(list(&s).contains("None with"));
    }

    #[test]
    fn where_the_cursor_goes() {
        assert_eq!(insert("", 0, 0, "layer_z"), ("layer_z".into(), 7, 7));
        assert_eq!(insert("G28", 3, 3, "layer_z"), ("G28\nlayer_z".into(), 11, 11));
        assert_eq!(insert("G28\n", 4, 4, "a[]"), ("G28\na[]".into(), 6, 6));
        assert_eq!(insert("M104 S ; hot", 6, 6, "t[current_extruder]"), ("M104 St[current_extruder] ; hot".into(), 8, 24));
        // what is marked goes; letters of two units count as two
        assert_eq!(insert("\u{1f525} S200 x", 4, 7, "v").0, "\u{1f525} Sv x");
        assert_eq!(insert("ab", 9, 12, "v").0, "ab\nv");
    }
}
