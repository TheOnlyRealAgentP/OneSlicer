//! "My spools" on the page: the filament at home, what is left of it, and which spool hangs in which slot. Every question and every sentence
//! is `lookkit/src/stock.rs`, the same as in the app; here it is shown, and kept in this browser. Nothing is sent.
//!
//! The lists live in one [`Shelf`] beside the state: they can be large. The browser may keep nothing, or somebody clears it: so everything can
//! be saved as a file and taken in again. Two windows of the page keep one stock: before one of them writes, it takes in what the other wrote
//! (`lookkit/src/join.rs`).
use crate::{draw::icon, prints::History, spools::Stock, state::State, stock::Shelf, units::Unit, words::{escape as esc, short_preset}};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::BTreeMap, fmt::Write};

thread_local! { static SHELF: RefCell<Shelf> = RefCell::new(Shelf::new(Stock::default(), History::default(), 1)); }

/// What the dialog shows.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Spools,
    /// which spool hangs in this slot, counted from 1
    Pick(u32),
    /// not enough on a spool: what was pressed, and the spools chosen instead, by slot
    Short(String, BTreeMap<u32, String>),
    /// what was printed (`prints_box.rs`)
    Prints,
    /// the plate with several settings (`compare_box.rs`)
    Compare,
    /// the person's own Spoolman (`spoolman_box.rs`)
    Spoolman,
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub open: String, pub filter: String, pub search: String, pub sort: String, pub count: usize,
    /// "Add" is open; "when it runs low" is open
    pub form: Option<Form>, pub limits: bool,
    /// what just happened, or went wrong
    pub say: String,
    /// a value that was not taken: its field, what was typed, and why
    pub wrong: Option<(String, String, String)>,
    /// this browser keeps nothing: said, with the way out
    pub lost: bool,
}
/// A new spool: color, price and weight, filled in with what is known of the filament. `slot` 0: of no filament of the project.
#[derive(Clone, Debug, Default)]
pub struct Form { pub slot: u32, pub answer: Value, pub color: String, pub price: String, pub full: String, pub count: u32, pub hang: bool, pub wrong: Option<(String, String)> }

#[cfg(target_arch = "wasm32")]
fn clock() -> (i64, i64) { (js_sys::Date::now() as i64, -js_sys::Date::new_0().get_timezone_offset() as i64) }
#[cfg(not(target_arch = "wasm32"))]
fn clock() -> (i64, i64) { (1_798_696_800_000, -420) }

/// How the browser writes days and times (days.rs): the names of the months, their order, twelve hours or twenty-four.
#[cfg(target_arch = "wasm32")]
fn writing() -> Value {
    use wasm_bindgen::JsValue; thread_local! { static WHEN: Value = {
        let set = |l: &[(&str, &str)]| { let o = js_sys::Object::new(); for (k, v) in l { let _ = js_sys::Reflect::set(&o, &(*k).into(), &(*v).into()); } o };
        let l = js_sys::Array::new(); if let Some(t) = web_sys::window().and_then(|w| w.navigator().language()) { l.push(&t.into()); }
        let parts = |o: &js_sys::Object, d: &js_sys::Date| -> Vec<(String, String)> { js_sys::Intl::DateTimeFormat::new(&l, o).format_to_parts(d).iter().map(|p| { let g = |k: &str| js_sys::Reflect::get(&p, &k.into()).unwrap_or(JsValue::UNDEFINED).as_string().unwrap_or_default(); (g("type"), g("value")) }).collect() };
        // the middle of a month, at noon, so that no zone makes another one of it
        let at = |m: i32, h: f64| { let d = js_sys::Date::new_with_year_month_day(2026, m, 15); d.set_hours(h as u32); d };
        let pattern = |o: &js_sys::Object| -> String { parts(o, &at(4, 12.0)).into_iter().map(|(k, v)| match k.as_str() { "day" => "{d}".into(), "month" => "{m}".into(), "year" => "{y}".into(), _ => v }).collect() };
        let (day, year) = (set(&[("month", "long"), ("day", "numeric")]), set(&[("month", "long"), ("day", "numeric"), ("year", "numeric")])); let time = set(&[("hour", "numeric"), ("minute", "2-digit")]); let half = |h: f64| parts(&time, &at(4, h)).into_iter().find(|p| p.0 == "dayPeriod").map(|p| p.1);
        json!({"months": (0..12).map(|m| parts(&day, &at(m, 12.0)).into_iter().find(|p| p.0 == "month").map(|p| p.1).unwrap_or_default()).collect::<Vec<_>>(), "day": pattern(&day), "year": pattern(&year), "twelve": half(9.0).is_some(), "half": [half(9.0), half(21.0)]})
    } }
    WHEN.with(Value::clone)
}
#[cfg(not(target_arch = "wasm32"))]
fn writing() -> Value { Value::Null }

/// One question to stock.rs; the time, the place and the units are filled in here.
pub fn ask(s: &State, mut q: Value) -> Value {
    let (now, tz) = clock();
    for (k, v) in [("when", writing()), ("now", json!(now)), ("tz", json!(tz)), ("tag", json!(s.costs.tag)), ("inches", json!(s.unit() == Unit::Inch)), ("currency", json!(s.costs.prices["currency"].as_str().unwrap_or("")))] { if q[k].is_null() { q[k] = v } }
    SHELF.with_borrow_mut(|h| h.ask(&q))
}

pub(crate) fn printer(s: &State) -> String { let p = &s.presets["printer"]; p["model"].as_str().filter(|t| !t.is_empty()).or(p["name"].as_str()).unwrap_or("").into() }
/// A filament of the project as stock.rs wants it, counted from 0. The engine's teal means that nobody chose a color.
fn filament(s: &State, i: usize) -> Value {
    let f = &s.slots().get(i).cloned().unwrap_or(Value::Null); if f.is_null() { return json!({}) }
    let color = f["color"].as_str().and_then(|c| c.get(..7)).filter(|c| !c.eq_ignore_ascii_case("#26A69A")).unwrap_or("#808080"); let some = |k: &str| f[k].as_f64().filter(|v| *v > 0.0);
    json!({"slot": i + 1, "preset": f["name"], "brand": f["brand"], "type": f["type"], "color": color, "price": some("price"), "density": some("density"), "diameter": some("diameter")})
}
/// What hangs in the slots of the printer that is chosen.
/// of each material the fullest spool, for "Take ASA" in Easy
pub fn owned(s: &State) -> Value { hung(s)["owned"].clone() }
fn hung(s: &State) -> Value { let l: Vec<Value> = (0..s.slots().len()).map(|i| filament(s, i)).collect(); ask(s, json!({"do": "slots", "printer": printer(s), "filaments": l})) }
/// The plate as it was sliced: the prices of the spools that hang, and what is not enough.
pub fn of_plate(s: &State) -> Value { let f = &s.result["cost_facts"]; if f["filaments"].is_null() { return json!({}) } ask(s, json!({"do": "slots", "printer": f["printer"]["model"].as_str().filter(|t| !t.is_empty()).map_or_else(|| printer(s), str::to_string), "filaments": f["filaments"]})) }

pub(crate) fn text(v: &Value) -> String { esc(v.as_str().unwrap_or("")) }
pub(crate) fn list(v: &Value) -> &[Value] { v.as_array().map_or(&[], Vec::as_slice) }
pub(crate) fn color(v: &Value) -> &str { v.as_str().filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())).unwrap_or("#808080") }

/// A spool from the side: the flange, the hub, and between them as much filament as is left; the last grams keep enough to see the color.
fn disc(c: &Value, share: f64) -> String {
    let r = (10.6f64.powi(2) + share.clamp(0.0, 1.0) * (17.1f64.powi(2) - 10.6f64.powi(2))).sqrt();
    format!(r#"<svg class="disc" viewBox="0 0 40 40" aria-hidden="true"><circle class="rim" cx="20" cy="20" r="19"/><circle cx="20" cy="20" r="{r:.1}" style="fill:{}"/><circle class="hub" cx="20" cy="20" r="5.7"/></svg>"#, color(c))
}
pub(crate) fn bar_of(share: f64, class: &str) -> String { format!(r#"<i class="left-bar{class}" style="--share:{:.0}%"></i>"#, share.clamp(0.0, 100.0)) }
fn bar(r: &Value) -> String { bar_of(r["share"].as_f64().unwrap_or(0.0), if r["gone"] == true { " gone" } else if r["low"] == true { " low" } else { "" }) }
fn left(r: &Value) -> String { if r["gone"] == true { "Used up".into() } else { format!("{}{}", if r["about_left"] == true { "about " } else { "" }, text(&r["left"])) } }
/// The row at the bottom: two buttons, and the others. On phones these are behind "More", where they open as a sheet from below.
pub(crate) fn row_of(id: &str, first: &[String], more: &[String]) -> String {
    format!(r#"<p class="answers">{}{}</p>"#, first.concat(), if more.is_empty() { String::new() } else { format!(r#"<button class="wide more-of" id="{id}-open" popovertarget="{id}">{}<span>More</span></button><span class="rest" id="{id}" popover>{}</span>"#, icon("more"), more.concat()) })
}
pub(crate) fn button(id: &str, does: &str, ic: &str, says: &str) -> String { format!(r#"<button class="wide" id="{id}" data-do="{does}">{}<span>{}</span></button>"#, icon(ic), esc(says)) }
fn wrong(t: &str) -> String { format!(r#"<p class="cost-wrong" id="stock-wrong" role="alert">{}{}</p>"#, icon("warn"), esc(t)) }

fn row(r: &Value, does: &str, now: bool, more: &str) -> String {
    let about = [&r["about"], &r["place"], &r["note"]].iter().map(|t| text(t)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
    format!(r#"<li><button class="spool" id="spool-{}" data-do="stock:{does}"{}>{}<span><b><i class="label">{}</i> {}</b><small>{about}{more}</small></span><span class="much"><b>{}{}</b><small>{}</small>{}</span></button></li>"#,
        text(&r["id"]), if now { r#" aria-current="true""# } else { "" }, disc(&r["color"], r["share"].as_f64().unwrap_or(0.0) / 100.0), r["number"], text(&r["title"]), if r["low"] == true { format!(r#"<i class="lowly" title="Running low">{}<span class="sr">Running low, </span></i>"#, icon("warn")) } else { String::new() }, left(r), text(&r["of"]), bar(r))
}

/// The rows, and what is said when there is none; drawn alone while somebody types into the search.
pub fn rows(s: &State) -> String {
    let v = &s.stock; let l = ask(s, json!({"do": "spools", "filter": v.filter, "search": v.search, "sort": v.sort, "count": v.count.max(200)}));
    if let Some(t) = l["none"].as_str().filter(|t| !t.is_empty()) { return format!(r#"<p class="ask">{}</p>"#, esc(t)) }
    let n = list(&l["rows"]).len() as u64; let all = l["total"].as_u64().unwrap_or(0);
    format!("<ul>{}</ul>{}", list(&l["rows"]).iter().map(|r| row(r, &format!("open:{}", text(&r["id"])), r["id"] == v.open.as_str(), "")).collect::<String>(), if all > n { button("spools-more", "stock:more", "down", &format!("Show more ({})", all - n)) } else { String::new() })
}

/// `does`: another verb than "stock:set:FIELD"
pub(crate) fn field(s: &State, f: &Value, does: &str) -> String {
    let id = f["id"].as_str().unwrap_or(""); let bad = s.stock.wrong.as_ref().filter(|w| w.0 == id); let what = id.rsplit(':').next().unwrap_or("");
    let at = format!("spool-{}", if what == "low" || what == "hours" { format!("{what}-{}", esc(id.split(':').next().unwrap_or(""))) } else { esc(what) }); let hint = text(&f["hint"]); let value = bad.map_or_else(|| text(&f["value"]), |w| esc(&w.1));
    let attr = format!(r#"id="{at}" data-do="{}" autocomplete="off" value="{value}"{}"#, if does.is_empty() { format!("stock:set:{}", esc(id)) } else { esc(does) }, if bad.is_some() { r#" aria-invalid="true" aria-describedby="stock-wrong""# } else { "" });
    let input = match f["kind"].as_str() {
        Some("number") => format!(r#"<span class="num"><input inputmode="decimal" {attr}><small>{}</small></span>"#, text(&f["unit"])), Some("day") => format!(r#"<input type="date" {attr}>"#),
        Some("color") => format!(r#"<input type="color" {attr}>"#), _ => format!(r#"<input type="text" {attr}>"#),
    };
    format!(r#"<label class="line-num"><span>{}{}</span>{input}</label>{}"#, text(&f["label"]), if hint.is_empty() { String::new() } else { format!("<small>{hint}</small>") }, bad.map_or_else(String::new, |w| wrong(&w.2)))
}

/// One spool: how much is left, where it hangs, what it cost, and everything else that is known of it.
fn one(s: &State) -> String {
    let id = &s.stock.open; let d = ask(s, json!({"do": "spool", "id": id})); let r = &d["row"]; if r.is_null() { return format!(r#"<p class="ask nothing">{}Touch a spool to see and change it.</p>"#, icon("spool")) }
    let mut o = format!(r#"<header class="top">{}<div><h3><i class="label">{}</i> {}</h3><p class="about">{}</p><p class="big">{}<small> {}</small></p></div></header>{}"#, disc(&r["color"], r["share"].as_f64().unwrap_or(0.0) / 100.0), r["number"], text(&r["title"]), text(&r["about"]), left(r), text(&r["of"]), bar(r));
    if r["low"] == true || !text(&d["others"]).is_empty() { let _ = write!(o, r#"<p class="q{}">{}{}</p>"#, if r["low"] == true { " low" } else { "" }, if r["low"] == true { format!("{}<b>Running low.</b> ", icon("warn")) } else { String::new() }, text(&d["others"])); }
    if r["gone"] == true { let _ = write!(o, r#"<div class="say"><p><b>This spool is used up</b></p><p>It stays here for the prints that were made with it.</p><p class="answers"><button id="spool-gone" data-do="stock:gone:0">{}<span>There is still some on it</span></button></p></div>"#, icon("undo")); } else {
        let h = hung(s); let slots = s.slots(); let now = list(&h["slots"]).iter().find(|x| x["spool"] == id.as_str()).and_then(|x| x["slot"].as_u64()).unwrap_or(0);
        if !slots.is_empty() { let _ = write!(o, r#"<label class="line-num"><span>Loaded in<small>{}</small></span><select id="spool-hangs" data-do="stock:hang"><option value="0"{}>{}</option>{}</select></label>"#, esc(&printer(s)), if now == 0 { " selected" } else { "" }, if now == 0 && r["place"].is_string() { "Another printer" } else { "Not loaded" },
            slots.iter().enumerate().map(|(i, f)| format!(r#"<option value="{}"{}>{}  {}</option>"#, i + 1, if now == i as u64 + 1 { " selected" } else { "" }, i + 1, esc(short_preset(f["label"].as_str().unwrap_or(""))))).collect::<String>()); }
        o += &crate::fill_box::row(s, id);
        o += &field(s, &d["price"], ""); o += &field(s, &d["weigh"], "");
        if d["usual"].is_object() { let _ = write!(o, r#"<p class="q">{}</p><p class="usual">{}</p>"#, text(&d["usual"]["text"]), list(&d["usual"]["list"]).iter().map(|u| format!(r#"<button class="wide" id="usual-{0}" data-do="stock:usual:{0}"><span>{1}</span></button>"#, text(&u["grams"]), text(&u["name"]))).collect::<String>()); }
        let _ = write!(o, r#"<p class="usual">{}{}<select id="spool-copy" data-do="stock:copy" aria-label="Add more like this"><option value="">Add more like this</option>{}</select>{}</p>"#, button("spool-dried-now", "stock:today:dried", "thermo", "Dried today"), button("spool-opened-now", "stock:today:opened", "package", "Opened today"),
            (1..=5).map(|n| format!(r#"<option value="{n}">{}</option>"#, if n == 1 { "One more".into() } else { format!("{n} more") })).collect::<String>(), button("spool-used", "stock:gone:1", "check", "Used up"));
        if d["from"].is_string() { let _ = write!(o, r#"<p class="q">{}</p>"#, text(&d["from"])); }
    }
    for g in list(&d["fields"]) { let _ = write!(o, "<h4>{}</h4>", text(&g[0])); for f in list(&g[1]) { o += &field(s, f, ""); } }
    if !list(&d["prints"]).is_empty() { o += "<h4>Printed with it</h4><ul class=\"made\">"; for p in list(&d["prints"]) { let _ = write!(o, "<li><span>{}</span><small>{}</small><b>{}</b></li>", text(&p[0]), text(&p[1]), text(&p[2])); } o += "</ul>"; }
    o + &format!(r#"<p class="answers">{}</p>"#, button("spool-delete", "stock:delete", "trash", "Delete this spool"))
}

const USUAL: [(&str, &str); 12] = [("#FFFFFF", "White"), ("#101010", "Black"), ("#808080", "Gray"), ("#D32F2F", "Red"), ("#F57C00", "Orange"), ("#FBC02D", "Yellow"), ("#388E3C", "Green"), ("#1976D2", "Blue"), ("#7B1FA2", "Purple"), ("#EC407A", "Pink"), ("#6D4C41", "Brown"), ("#D7CCB0", "Beige")];

/// A new spool in three answers; everything else can wait.
fn form(s: &State, f: &Form) -> String {
    let bad = |k: &str| f.wrong.as_ref().filter(|w| w.0 == k).map_or_else(String::new, |w| wrong(&w.1)); let a = &f.answer; let is_bad = |k: &str| if f.wrong.as_ref().is_some_and(|w| w.0 == k) { r#" aria-invalid="true" aria-describedby="stock-wrong""# } else { "" };
    let mut o = format!(r#"<h3 id="stock-new">Add a spool</h3><label class="line-num"><span>Filament</span><select id="new-slot" data-do="stock:new-of">{}<option value="0"{}>Another filament</option></select></label>"#,
        s.slots().iter().enumerate().map(|(i, x)| format!(r#"<option value="{}"{}>{}  {}</option>"#, i + 1, if f.slot as usize == i + 1 { " selected" } else { "" }, i + 1, esc(short_preset(x["label"].as_str().unwrap_or(""))))).collect::<String>(), if f.slot == 0 { " selected" } else { "" });
    let _ = write!(o, r#"<label class="line-num"><span>Color</span><input type="color" id="new-color" data-do="stock:new-color" value="{}"></label><div class="colors" role="group" aria-label="Usual colors">{}</div>{}"#, color(&json!(f.color)),
        USUAL.iter().map(|(c, n)| format!(r#"<button id="new-c-{}" data-do="stock:new-color:{c}" aria-label="{n}" aria-pressed="{}" style="background:{c}"></button>"#, &c[1..], c.eq_ignore_ascii_case(&f.color))).collect::<String>(), bad("color"));
    let _ = write!(o, r#"<label class="line-num"><span>{}{}</span><span class="num"><input id="new-price" data-do="stock:new-price" inputmode="decimal" autocomplete="off" value="{}"{}><small>{}</small></span></label>{}"#, text(&a["price"]["label"]), if text(&a["price"]["hint"]).is_empty() { String::new() } else { format!("<small>{}</small>", text(&a["price"]["hint"])) }, esc(&f.price), is_bad("price"), text(&a["price"]["unit"]), bad("price"));
    let _ = write!(o, r#"<label class="line-num"><span>{}</span><span class="num"><input id="new-full" data-do="stock:new-full" inputmode="decimal" autocomplete="off" value="{}"{}><small>g</small></span></label><p class="usual">{}</p>{}"#, text(&a["full"]["label"]), esc(&f.full), is_bad("full"),
        list(&a["weights"]).iter().map(|w| format!(r#"<button class="wide" id="new-w-{0}" data-do="stock:new-weight:{0}" aria-pressed="{2}"><span>{1}</span></button>"#, text(&w["value"]), text(&w["name"]), w["value"] == f.full.as_str())).collect::<String>(), bad("full"));
    let _ = write!(o, r#"<div class="line-num"><span id="new-many">How many of these</span><span class="seg" role="radiogroup" aria-labelledby="new-many">{}</span></div>"#, (1..=5).map(|n| format!(r#"<label><input type="radio" name="new-count" id="new-n-{n}" data-do="stock:new-count:{n}"{}><span>{n}</span></label>"#, if f.count == n { " checked" } else { "" })).collect::<String>());
    if f.slot > 0 { let _ = write!(o, r#"<label class="check"><span>{} in slot {} now</span><input type="checkbox" id="new-hang" data-do="stock:new-hang"{}></label>"#, if f.count > 1 { "One of them is loaded" } else { "It is loaded" }, f.slot, if f.hang { " checked" } else { "" }); }
    o + &format!(r#"<p class="go"><button class="quiet" id="new-no" data-do="stock:new-no">Not now</button><button class="main" id="new-add" data-do="stock:add">{}<span>{}</span></button></p>"#, icon("plus"), if f.count > 1 { format!("Add {} of these", f.count) } else { "Add it".into() })
}

fn limits(s: &State) -> String {
    let l = ask(s, json!({"do": "spools", "count": 1}));
    format!(r#"<h3>When it runs low</h3><p class="q">Less than this is marked as running low. An empty field takes the number for every material.</p>{}<p class="go"><button class="main" id="low-done" data-do="stock:limits">{}<span>Done</span></button></p>"#, list(&l["lows"]).iter().map(|f| field(s, f, "")).collect::<String>(), icon("check"))
}

/// "My spools": the list, and beside it one spool, the form for a new one, or the limits. On a phone one of the two.
fn spools(s: &State) -> String {
    let v = &s.stock; let l = ask(s, json!({"do": "spools", "filter": v.filter, "count": 1})); let some = list(&l["filters"]).iter().any(|f| f["count"].as_u64() > Some(0));
    let side = if let Some(f) = &v.form { form(s, f) } else if v.limits { limits(s) } else if some { one(s) } else { String::new() }; let busy = v.form.is_some() || v.limits || !v.open.is_empty();
    let mut o = format!(r#"<div class="stock{}{}"><section class="all-of">"#, if busy { " shows" } else { "" }, if some || busy { "" } else { " empty" });
    if v.lost { o += r#"<div class="say warn"><p><b>This browser keeps nothing for the page</b></p><p>Save a copy before you close it, and take it in again the next time.</p></div>"#; }
    if l["newer"] == true { o += r#"<div class="say warn"><p><b>Only to be looked at</b></p><p>A newer version of the page has written this list. Reload the page to change it.</p></div>"#; }
    if !v.say.is_empty() { let _ = write!(o, r#"<div class="say heard" role="status"><p>{}</p><button class="quiet square" id="stock-heard" data-do="stock:heard" aria-label="Close this message">{}</button></div>"#, esc(&v.say), icon("close")); }
    if some {
        let sort = |id: &str, n: &str| format!(r#"<option value="{id}"{}>{n}</option>"#, if v.sort == id { " selected" } else { "" }); let undo = l["undo"].as_str();
        let _ = write!(o, r#"<div class="tools-of"><label class="find">{}<input type="search" id="spool-search" data-do="stock:search" value="{}" placeholder="Brand, color, number or note" aria-label="Brand, color, number or note" autocomplete="off" spellcheck="false"></label><select id="spool-sort" data-do="stock:sort" aria-label="Order">{}{}{}</select><button class="quiet square" id="stock-undo" data-do="stock:undo" aria-label="{}"{}>{}</button>{}</div>"#,
            icon("search"), esc(&v.search), sort("number", "Newest first"), sort("name", "By name"), sort("left", "Least left first"), esc(&undo.map_or("Take back".into(), |u| format!("Take back: {u}"))), if undo.is_none() { " disabled" } else { "" }, icon("undo"), button("spool-add", "stock:new", "plus", "Add"));
        let _ = write!(o, r#"<div class="chips" role="group" aria-label="Show">{}</div>"#, list(&l["filters"]).iter().map(|f| { let id = text(&f["id"]); format!(r#"<button id="spools-{}" data-do="stock:filter:{id}" aria-pressed="{}">{}{} <small>{}</small></button>"#, id.replace(' ', "_"), v.filter == id || v.filter.is_empty() && id == "all", if id == "low" { icon("warn") } else { String::new() }, text(&f["name"]), f["count"]) }).collect::<String>());
        let _ = write!(o, r#"<div id="spool-rows">{}</div>"#, rows(s));
    } else if v.form.is_none() {
        let here = s.slots(); let first = here.first().map(|f| short_preset(f["label"].as_str().unwrap_or("")).to_string()).filter(|t| !t.is_empty());
        let _ = write!(o, r#"<div class="first">{}<h3>What filament is at home?</h3><p>{}</p>{}{}</div>"#, icon("spool"), text(&l["none"]), button("spool-first", "stock:new:here", "plus", if first.is_some() { "Add the loaded filament" } else { "Add a spool" }), first.map_or(String::new(), |f| format!(r#"<p class="q">{}</p>"#, esc(&f))));
    }
    let import = button("stock-import", "stock:import", "upload", "Add from a table or a copy"); let mut first = vec![button("stock-prints", "prints", "history", "Prints")]; let mut more = vec![];
    if some { first.push(button("stock-csv", "stock:csv", "download", "Save as a table (CSV)")); more = vec![import, button("stock-backup", "stock:backup", "save", "Save a copy"), button("stock-limits", "stock:limits", "gauge", "When it runs low")] } else { first.push(import) }
    let spoolman = button("stock-spoolman", "shelves", "wifi", "Spoolman"); if some { more.push(spoolman) } else { first.push(spoolman) }
    let _ = write!(o, r#"<footer>{}{}<input type="file" id="stock-file" accept=".csv,.json,.tsv,.txt" hidden></footer></section>"#, if text(&l["sum"]).is_empty() { String::new() } else { format!(r#"<p class="sum">{}</p>"#, text(&l["sum"])) }, row_of("stock-more", &first, &more));
    if !side.is_empty() { let _ = write!(o, r#"<section class="one"><button class="quiet back" id="stock-back" data-do="stock:back">{}<span>All spools</span></button>{side}</section>"#, icon("back")); }
    o + "</div>"
}

/// Which spool hangs in this slot: the ones that fit first; another material is offered, but said.
fn pick(s: &State, slot: u32) -> String {
    let mut f = filament(s, slot as usize - 1); if let Some(x) = list(&s.result["cost_facts"]["filaments"]).iter().find(|x| x["slot"] == slot) { f["grams"] = x["grams"].clone(); }
    let l = ask(s, json!({"do": "choices", "filament": f})); let h = hung(s); let now = list(&h["slots"]).iter().find(|x| x["slot"] == slot).map_or(&Value::Null, |x| &x["spool"]);
    let mut o = String::from(r#"<div class="stock choose">"#);
    if list(&l["list"]).is_empty() { o += r#"<p class="ask">There is no spool in “My spools” yet. Add this one: then you see before each print whether it is enough, and its price counts.</p>"#; }
    else { let _ = write!(o, "<ul>{}</ul>", list(&l["list"]).iter().map(|r| row(r, &format!("pick:{slot}:{}", text(&r["id"])), &r["id"] == now, match (r["fits"] == true, r["enough"] == true) { (false, _) => " \u{b7} <em>another material</em>", (_, false) => " \u{b7} <em>not enough for this plate</em>", _ => "" })).collect::<String>()); }
    o + &format!(r#"<p class="answers">{}{}{}</p></div>"#, if now.is_string() { button("pick-off", &format!("stock:pick:{slot}:"), "minus", "Take it off") } else { String::new() }, button("pick-all", "stock:spools", "spool", "My spools"), button("pick-new", &format!("stock:new:{slot}"), "plus", "Add it"))
}

/// Not enough on a spool, said before the file goes out: the spools that would do, and both ways on.
fn short(s: &State, what: &str, picked: &BTreeMap<u32, String>) -> String {
    let p = of_plate(s); let mut o = String::from(r#"<div class="stock for">"#);
    for x in list(&p["short"]) {
        let slot = x["slot"].as_u64().unwrap_or(0) as u32; let _ = write!(o, r#"<p>{}</p><p class="q">{}</p>"#, text(&x["text"]), text(&x["tip"]));
        for y in list(&x["others"]) { let id = text(&y["id"]); let _ = write!(o, r#"<label class="other"><input type="radio" name="other-{slot}" id="other-{id}" data-do="stock:instead:{slot}:{id}"{}>{}<b>{}</b></label>"#, if picked.get(&slot).is_some_and(|p| *p == id) { " checked" } else { "" }, disc(&y["color"], 1.0), text(&y["text"])); }
    }
    let (some, print) = (!picked.is_empty(), what.starts_with("net")); let does = if print { "print" } else { "save" };
    let _ = write!(o, r#"<p class="q">When a spool runs out, many printers pause until a new one is in.</p><p class="go"><button class="{}" id="short-anyway" data-do="stock:anyway">{}</button>{}</p></div>"#, if some { "wide" } else { "main" }, if print { "Print anyway" } else { "Save anyway" }, if some { format!(r#"<button class="main" id="short-change" data-do="stock:swap">Change the spool and {does}</button>"#) } else { String::new() }); o
}
/// The same for the box of the network, where "Print" itself is the way on.
pub fn note(s: &State) -> String {
    list(&of_plate(s)["short"]).iter().map(|x| format!(r#"<div class="say warn"><p><b>Not enough on the spool</b></p><p>{}</p><p class="answers"><button id="net-spool-{1}" data-do="stock:choose:{1}">Change the spool</button></p></div>"#, text(&x["text"]), x["slot"])).collect()
}

/// The small number at a slot: the spool that hangs there, or a sign for none.
pub fn at_slot(s: &State, i: usize) -> String {
    let h = hung(s); let x = &h["slots"][i]; let none = !x["spool"].is_string();
    format!(r#"<button class="spool-of" id="spool-at-{i}" data-do="stock:choose:{}" aria-label="{}">{}</button>"#, i + 1, if none { format!("No spool is chosen for slot {}", i + 1) } else { text(&x["text"]) }, if none { icon("spool") } else { x["number"].to_string() })
}

/// Title and body of the dialog, and how large it is.
pub fn dialog(s: &State, w: &What) -> (String, String) {
    match w {
        What::Spools => ("My spools".into(), spools(s)), What::Pick(n) => (format!("Spool for slot {n}"), pick(s, *n)), What::Prints => ("Prints".into(), crate::prints_box::dialog(s)), What::Compare => ("Compare".into(), crate::compare_box::dialog(s)), What::Spoolman => ("Spoolman".into(), crate::spoolman_box::dialog(s)),
        What::Short(what, picked) => ("Not enough on the spool".into(), short(s, what, picked)),
    }
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{BOX, STAMP, act, change, held, keep, kept, load, newest, open_file, shut, spare, hang_here};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{
        join,
        page::{act as press, box_of, call, dialog as open_box, download, el, job, later, refresh, render, with},
        state::Dialog,
    };
    use js_sys::Array;
    use std::cell::Cell;
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};
    use wasm_bindgen_futures::{JsFuture, spawn_local};

    /// not "oneslicer-web-...": those are the versions of the page, and an update clears them (sw.js)
    pub const BOX: &str = "oneslicer-stock"; const FILES: [&str; 2] = ["./stock/spools.json", "./stock/prints.json"];
    /// goes up with every writing, so that another window of the page hears of it
    pub const STAMP: &str = "oneslicer-web.stock";
    thread_local! { static SEEN: RefCell<String> = RefCell::default(); static BUSY: Cell<bool> = const { Cell::new(false) }; static AGAIN: Cell<bool> = const { Cell::new(false) }; static PASS: Cell<bool> = const { Cell::new(false) }; }

    fn storage() -> Option<web_sys::Storage> { web_sys::window()?.local_storage().ok().flatten() }
    fn stamp() -> String { storage().and_then(|s| s.get_item(STAMP).ok().flatten()).unwrap_or_default() }
    async fn read(b: &JsValue, name: &str) -> Option<String> { let r: web_sys::Response = later(b, "match", &Array::of1(&name.into())).await?.dyn_into().ok()?; JsFuture::from(r.text().ok()?).await.ok()?.as_string() }
    async fn put(b: &JsValue, name: &str, text: &str) -> bool { let a = Array::of1(&name.into()); let Ok(r) = web_sys::Response::new_with_opt_str(Some(text)) else { return false }; a.push(&r); later(b, "put", &a).await.is_some() }

    /// What the browser has joins what is here. A list that cannot be read is put aside, never written over.
    async fn take_in(b: &JsValue) {
        let (mut stock, mut history) = (Stock::default(), History::default()); let at = stamp();
        for (i, f) in FILES.iter().enumerate() {
            let Some(t) = read(b, f).await else { continue };
            let bad = if i == 0 { Stock::read(&t).map(|s| stock = s).is_err() } else { History::read(&t).map(|h| history = h).is_err() };
            if bad { put(b, &format!("{f}.damaged-{}", clock().0), &t).await; with(|a| a.s.stock.say = "The list in this browser was damaged. It is put aside and a new one begins. A copy you saved can be taken in again.".into()); }
        }
        SHELF.with_borrow_mut(|h| {
            if h.stock.newer() || stock.newer() || history.newer() { h.stock = stock; h.history = history; h.dirty = (false, false); return }
            if h.stock.spools.is_empty() && h.history.prints.is_empty() && h.dirty == (false, false) { h.stock = stock; h.history = history } else { join::join(&mut h.stock, &mut h.history, &stock, &history); h.dirty = (true, true) }
        });
        SEEN.replace(at);
    }
    async fn write() -> bool {
        let Some(b) = box_of(BOX).await else { return false };
        if stamp() != SEEN.with_borrow(String::clone) { take_in(&b).await }
        let (dirty, texts) = SHELF.with_borrow_mut(|h| { let d = std::mem::take(&mut h.dirty); (d, [d.0.then(|| h.stock.write()), d.1.then(|| h.history.write())]) });
        for (f, t) in FILES.iter().zip(&texts) { if let Some(t) = t && !put(&b, f, t).await { SHELF.with_borrow_mut(|h| h.dirty = (h.dirty.0 || dirty.0, h.dirty.1 || dirty.1)); return false } }
        let n = format!("{}-{}", clock().0, (js_sys::Math::random() * 1e9) as u64); if let Some(s) = storage() { let _ = s.set_item(STAMP, &n); SEEN.replace(n); } true
    }
    /// Writes what was changed; changes that come meanwhile are written after it.
    pub fn keep() {
        if !SHELF.with_borrow(|h| h.dirty.0 || h.dirty.1) { return } if BUSY.replace(true) { AGAIN.set(true); return }
        spawn_local(async { loop { AGAIN.set(false); let ok = write().await; let was = with(|a| std::mem::replace(&mut a.s.stock.lost, !ok)); if was == ok { render() } if !AGAIN.get() { break } } BUSY.set(false) });
    }
    /// The same, and waits until it is written. False: this browser keeps nothing.
    pub async fn kept() -> bool { keep(); while BUSY.get() { crate::page::sleep(20).await } !with(|a| a.s.stock.lost) }
    /// What another window of the page has written joins what is here.
    pub async fn newest() { if stamp() != SEEN.with_borrow(String::clone) && let Some(b) = box_of(BOX).await { take_in(&b).await; SHELF.with_borrow_mut(|h| h.dirty = (false, false)); } }
    /// At the start of the page: what earlier visits kept, and an ear for other windows of it.
    pub fn load() {
        SHELF.with_borrow_mut(|h| *h = Shelf::new(Stock::default(), History::default(), (js_sys::Math::random() * f64::from(u32::MAX)) as u32));
        // looked for, not made: somebody who has no spools keeps nothing here
        spawn_local(async { let c = js_sys::Reflect::get(&web_sys::window().unwrap(), &"caches".into()).unwrap_or(JsValue::UNDEFINED); if later(&c, "has", &Array::of1(&BOX.into())).await != Some(JsValue::TRUE) { return } if let Some(b) = box_of(BOX).await { take_in(&b).await; if with(|a| !a.s.slots().is_empty()) { render() } } });
        let c = Closure::wrap(Box::new(|e: web_sys::StorageEvent| if e.key().as_deref() == Some(STAMP) { spawn_local(async { if let Some(b) = box_of(BOX).await { take_in(&b).await; SHELF.with_borrow_mut(|h| h.dirty = (false, false)); render() } }) }) as Box<dyn FnMut(web_sys::StorageEvent)>);
        if let Some(w) = web_sys::window() { let _ = w.add_event_listener_with_callback("storage", c.as_ref().unchecked_ref()); } c.forget();
    }
    /// The browser is asked not to clear it when it needs room; it may say no.
    fn lasting() { let s = js_sys::Reflect::get(&web_sys::window().unwrap().navigator(), &"storage".into()).unwrap_or(JsValue::UNDEFINED); spawn_local(async move { later(&s, "persist", &Array::new()).await; }) }

    /// A change of the person's: what comes of it is said when it went wrong, or when the answer has a sentence.
    pub fn change(q: Value) -> Value {
        let r = with(|a| ask(&a.s, q)); let t = r["error"].as_str().or(r["text"].as_str()).unwrap_or("").to_string(); with(|a| { a.s.stock.say = t; a.s.stock.wrong = None }); keep(); crate::spoolman_box::soon(); render(); r
    }
    fn fresh(what: Option<What>) { with(|a| { let v = &mut a.s.stock; (v.form, v.limits, v.wrong) = (None, false, None); v.say.clear() }); open_box(what.map(Dialog::Stock)) }
    fn new(slot: usize) {
        let r = with(|a| { let f = if slot > 0 { filament(&a.s, slot - 1) } else { json!({}) }; let p = a.s.costs.prices.clone(); ask(&a.s, json!({"do": "new", "filament": f, "prices": p})) });
        if let Some(e) = r["error"].as_str() { with(|a| a.s.stock.say = e.into()); return render() } let t = |k: &str| r[k]["value"].as_str().unwrap_or("").to_string();
        let free = slot > 0 && with(|a| !hung(&a.s)["slots"][slot - 1]["spool"].is_string()); let f = Form { slot: slot as u32, color: r["color"].as_str().unwrap_or("#808080").into(), price: t("price"), full: t("full"), count: 1, hang: free, wrong: None, answer: r };
        with(|a| { a.s.stock.form = Some(f); a.s.stock.limits = false; a.s.stock.say.clear() }); if with(|a| a.s.dialog != Some(Dialog::Stock(What::Spools))) { open_box(Some(Dialog::Stock(What::Spools))) } else { render() }
        if let Some(e) = el("new-price") { let _ = e.unchecked_into::<web_sys::HtmlElement>().focus(); }
    }
    fn add() {
        let Some(f) = with(|a| a.s.stock.form.clone()) else { return };
        let r = with(|a| { let x = if f.slot > 0 { filament(&a.s, f.slot as usize - 1) } else { json!({}) }; ask(&a.s, json!({"do": "add", "filament": x, "color": f.color, "price": f.price, "full": f.full, "count": f.count})) });
        if let Some(e) = r["error"].as_str() { with(|a| if let Some(f) = &mut a.s.stock.form { f.wrong = Some((r["field"].as_str().unwrap_or("color").into(), e.into())) }); return render() }
        let id = r["ids"][0].as_str().unwrap_or("").to_string(); lasting();
        with(|a| { let wide = !a.s.phone; let v = &mut a.s.stock; v.form = None; v.filter.clear(); v.search.clear(); v.say = if f.count == 1 { "The spool is added.".into() } else { format!("{} spools are added.", f.count) }; if wide || f.slot == 0 { v.open = id.clone() } });
        if f.hang && f.slot > 0 { hang(f.slot, &id, false) } keep(); render();
    }
    pub fn hang_here(id: &str, slot: usize) { hang(slot as u32, id, true); render() }
    /// Puts a spool into a slot (0: takes it off); the filament of the project follows it, so that what is sliced is what hangs there.
    fn hang(slot: u32, id: &str, follow: bool) {
        let r = with(|a| { let p = printer(&a.s); ask(&a.s, json!({"do": "hang", "printer": p, "slot": slot, "id": id})) }); keep(); if slot == 0 || id.is_empty() || r["ok"] != true { return } let i = slot as usize - 1;
        let now = with(|a| a.s.slots().get(i).cloned()).unwrap_or(Value::Null); let (preset, color) = (r["preset"].as_str().unwrap_or("").to_string(), r["color"].as_str().unwrap_or("").to_string());
        let preset = (follow && !preset.is_empty() && now["name"] != preset.as_str()).then_some(preset); let color = (!color.is_empty() && !now["color"].as_str().is_some_and(|c| c.get(..7).is_some_and(|c| c.eq_ignore_ascii_case(&color)))).then_some(color); if preset.is_none() && color.is_none() { return }
        job("", async move {
            // a preset of another printer stays where it is: only the color goes along
            if let Some(p) = preset { let fits = call("presets.list", json!({"type": "filament", "all": false})).await?.as_array().is_some_and(|l| l.iter().any(|x| x["name"] == p.as_str() && x["compatible"] != false)); if fits { crate::strengths::select(json!({"type": "filament", "name": p, "slot": i})).await?; } }
            if let Some(c) = color { call("presets.filament_color", json!({"slot": i, "color": c})).await?; } refresh().await
        });
    }

    /// Before the print file goes out: when a spool has not enough, that is said first. True: it waits for the answer.
    pub fn held(what: &str) -> bool {
        if PASS.replace(false) { return false } let p = with(|a| of_plate(&a.s)); if list(&p["short"]).is_empty() { return false }
        let first = list(&p["short"]).iter().filter_map(|x| Some((x["slot"].as_u64()? as u32, x["others"][0]["id"].as_str()?.to_string()))).collect(); fresh(Some(What::Short(what.into(), first))); true
    }
    /// After arranging the plate that is shown: when the person wants it, all of it goes to where the plate was printed on least.
    pub async fn spare() -> Result<(), String> {
        if call("arrange.options", json!({})).await?["spare"] != true { return Ok(()) } let plate = with(|a| a.s.plate()); let f = call("print.facts", json!({"plate": plate})).await?;
        let r = with(|a| { let p = printer(&a.s); ask(&a.s, json!({"do": "spare", "printer": p, "facts": f})) }); if r["dx"].is_number() { call("arrange.shift", json!({"plate": plate, "dx": r["dx"], "dy": r["dy"]})).await?; } Ok(())
    }
    /// The file for "Add from a table or a copy".
    pub fn open_file(f: Option<web_sys::File>) {
        let Some(f) = f else { return }; if f.size() > 6e7 { with(|a| a.s.stock.say = "This file is too large for a list of spools.".into()); return render() }
        spawn_local(async move { let t = JsFuture::from(f.text()).await.ok().and_then(|t| t.as_string()).unwrap_or_default(); change(json!({"do": "import", "text": t})); });
    }

    /// What was chosen from "More" closes it, before anything is drawn anew.
    pub fn shut() { if let Some(m) = el("dialog").and_then(|d| d.query_selector(".rest:popover-open").ok().flatten()) { let _ = m.unchecked_into::<web_sys::HtmlElement>().hide_popover(); } }

    pub fn act(what: &str, value: &str) {
        shut();
        let (verb, rest) = what.split_once(':').unwrap_or((what, "")); let id = with(|a| a.s.stock.open.clone()); let form = |f: &dyn Fn(&mut Form)| with(|a| if let Some(x) = &mut a.s.stock.form { f(x); x.wrong = None });
        match verb {
            "" | "spools" => { with(|a| { a.s.stock.open.clear(); a.s.stock.search.clear(); a.s.stock.filter.clear() }); fresh(Some(What::Spools)) }
            "show" => { with(|a| a.s.stock.open = rest.into()); fresh(Some(What::Spools)) }
            "choose" => fresh(Some(What::Pick(rest.parse().unwrap_or(1)))),
            "pick" => { let (slot, new) = rest.split_once(':').unwrap_or((rest, "")); hang(slot.parse().unwrap_or(1), new, true); open_box(None) }
            "open" => { with(|a| { let v = &mut a.s.stock; v.open = rest.into(); (v.form, v.limits, v.wrong) = (None, false, None); v.say.clear() }); render(); if with(|a| a.s.phone) && let Some(e) = el("dialog") { if let Ok(Some(e)) = e.query_selector(".stock .one") { e.set_scroll_top(0) } } }
            "back" => { with(|a| { let v = &mut a.s.stock; if v.form.is_none() && !v.limits { v.open.clear() } (v.form, v.limits, v.wrong) = (None, false, None) }); render() }
            "heard" => { with(|a| a.s.stock.say.clear()); render() }
            "search" => { with(|a| a.s.stock.search = value.into()); if let Some(e) = el("spool-rows") { e.set_inner_html(&with(|a| rows(&a.s))) } crate::page::drawn_dialog() }
            "sort" => { with(|a| a.s.stock.sort = value.into()); render() }
            "filter" => { with(|a| { a.s.stock.filter = rest.into(); a.s.stock.count = 200 }); render() }
            "more" => { with(|a| a.s.stock.count = a.s.stock.count.max(200) + 200); render() }
            "limits" => { with(|a| { let v = &mut a.s.stock; v.limits = !v.limits; v.form = None; v.wrong = None }); render() }
            // drawn a little later: what is pressed right after typing must still be there
            "set" => {
                let r = with(|a| ask(&a.s, json!({"do": "set", "field": rest, "text": value}))); let e = r["error"].as_str().map(|e| (rest.to_string(), value.to_string(), e.to_string())); with(|a| a.s.stock.wrong = e); keep();
                spawn_local(async { let p = js_sys::Promise::new(&mut |go, _| { let _ = web_sys::window().unwrap().set_timeout_with_callback_and_timeout_and_arguments_0(&go, 160); }); let _ = JsFuture::from(p).await; render() });
            }
            "usual" => { change(json!({"do": "set", "field": format!("{id}:usual"), "text": rest})); }
            "hang" => { hang(value.parse().unwrap_or(0), &id, true); render() }
            "today" => { change(json!({"do": "today", "id": id, "what": rest})); } "gone" => { change(json!({"do": "gone", "id": id, "on": rest == "1"})); }
            "copy" => { let n = value.parse::<u32>().unwrap_or(0); if n > 0 && change(json!({"do": "copy", "id": id, "count": n}))["ids"].is_array() { with(|a| a.s.stock.say = if n == 1 { "One more added.".into() } else { format!("{n} more added.") }); render() } }
            "delete" => { if change(json!({"do": "delete", "id": id}))["ok"] == true { with(|a| { a.s.stock.open.clear(); a.s.stock.say = "The spool is deleted.".into() }); render() } }
            "undo" => { change(json!({"do": "undo"})); }
            "csv" | "backup" => { let r = with(|a| ask(&a.s, json!({"do": verb}))); let b: JsValue = js_sys::Uint8Array::from(r["text"].as_str().unwrap_or("").as_bytes()).into(); let ok = r["text"].is_string() && download(&b, r["file"].as_str().unwrap_or("spools")).is_ok(); with(|a| a.s.stock.say = if ok { "Saved.".into() } else { "It could not be saved.".into() }); render() }
            "import" => if let Some(i) = el("stock-file") { i.unchecked_into::<web_sys::HtmlElement>().click() },
            "new" => { let slot = if rest == "here" || rest.is_empty() { with(|a| usize::from(!a.s.slots().is_empty())) } else { rest.parse().unwrap_or(0) }; new(slot) }
            "new-of" => new(value.parse().unwrap_or(0)), "new-no" => { with(|a| a.s.stock.form = None); render() }
            "new-color" => { form(&|f| f.color = if rest.is_empty() { value.to_uppercase() } else { rest.into() }); render() } "new-weight" => { form(&|f| f.full = rest.into()); render() }
            "new-price" => form(&|f| f.price = value.into()), "new-full" => form(&|f| f.full = value.into()),
            "new-count" => { form(&|f| f.count = rest.parse().unwrap_or(1)); render() } "new-hang" => form(&|f| f.hang = value == "true"),
            "add" => add(),
            "instead" => { let (slot, new) = rest.split_once(':').unwrap_or((rest, "")); with(|a| if let Some(Dialog::Stock(What::Short(_, p))) = &mut a.s.dialog { p.insert(slot.parse().unwrap_or(1), new.into()); }); render() }
            "anyway" | "swap" => {
                let Some(Dialog::Stock(What::Short(what, new))) = with(|a| a.s.dialog.clone()) else { return };
                // another spool of the same filament: nothing about the plate changes
                if verb == "swap" { for (slot, id) in &new { with(|a| { let p = printer(&a.s); ask(&a.s, json!({"do": "hang", "printer": p, "slot": slot, "id": id})) }); } keep() }
                open_box(None); render(); PASS.set(true); if let Some(e) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.document_element()) { press(&what, "", &e) }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn at(slots: usize) -> State {
        SHELF.with_borrow_mut(|h| *h = Shelf::new(Stock::default(), History::default(), 1)); let mut s = State::default(); s.costs.tag = "en-US".into();
        let l = [json!({"name": "Inland PLA+ @Creality K1C", "label": "Inland PLA+", "brand": "Inland", "type": "PLA", "color": "#26A69A", "price": 20.0}), json!({"name": "<b>\"x\"", "label": "<img src=x>", "brand": "In&land", "type": "PETG", "color": "#FF0000"})]; s.presets = json!({"printer": {"model": "Creality K1C"}, "filaments": l[..slots]}); s
    }
    fn add(s: &State, f: Value, n: u32) -> String { ask(s, json!({"do": "add", "filament": f, "count": n}))["ids"][0].as_str().unwrap().into() }
    pub(crate) fn sound(h: &str, what: &str) {
        for bad in ["<b>\"x", "<img", "In&land", "NaN", "\\u"] { assert!(!h.contains(bad), "{what}: {bad}") }
        for t in ["div", "section", "ul", "li", "button", "p", "span", "label", "select", "option", "header", "footer", "svg", "h3", "h4", "b", "i", "em"] { assert_eq!(h.matches(&format!("<{t}>")).count() + h.matches(&format!("<{t} ")).count(), h.matches(&format!("</{t}>")).count(), "{what}: {t}\n{h}") }
        let ids: Vec<&str> = h.split(" id=\"").skip(1).map(|x| x.split('"').next().unwrap()).collect(); let mut one = ids.clone(); one.sort(); one.dedup(); assert_eq!(one.len(), ids.len(), "{what}: {ids:?}");
    }
    #[test]
    fn everything_is_written_safely() {
        let mut s = at(2); sound(&dialog(&s, &What::Spools).1, "empty"); assert!(dialog(&s, &What::Spools).1.contains("Add the loaded filament")); sound(&dialog(&s, &What::Pick(2)).1, "pick, nothing there");
        let a = add(&s, filament(&s, 0), 1); let b = add(&s, filament(&s, 1), 1); ask(&s, json!({"do": "set", "field": format!("{b}:note"), "text": "<b>\"x\" & <img src=x>"})); ask(&s, json!({"do": "hang", "printer": "Creality K1C", "slot": 2, "id": b})); ask(&s, json!({"do": "set", "field": format!("{b}:left"), "text": "3"}));
        for open in ["", &a, &b, "nobody"] { s.stock.open = open.to_string(); sound(&dialog(&s, &What::Spools).1, open) } let h = dialog(&s, &What::Spools).1; assert!(h.contains("Running low"));
        s.stock.open = b.clone(); let h = dialog(&s, &What::Spools).1; assert!(h.contains("Loaded in<small>Creality K1C") && h.contains(r#"<option value="2" selected>"#) && h.contains("What is the empty spool made of?"));
        s.stock.wrong = Some((format!("{b}:price"), "a <b>".into(), "That is not a number.".into())); let h = dialog(&s, &What::Spools).1; assert!(h.contains(r#"value="a &lt;b&gt;" aria-invalid"#) && h.contains(r#"role="alert""#)); sound(&h, "wrong"); s.stock.wrong = None;
        s.stock.say = "Taken back: <b>\"x".into(); s.stock.lost = true; s.stock.limits = true; sound(&dialog(&s, &What::Spools).1, "limits"); s.stock.limits = false;
        let r = ask(&s, json!({"do": "new", "filament": filament(&s, 1)})); s.stock.form = Some(Form { slot: 2, color: "#D32F2F".into(), price: "\"<b>".into(), full: "1000".into(), count: 3, answer: r, wrong: Some(("price".into(), "That is not a price.".into())), ..Form::default() }); let h = dialog(&s, &What::Spools).1; assert!(h.contains("Add 3 of these") && h.contains("One of them is loaded in slot 2 now")); sound(&h, "form"); s.stock.form = None;
        for n in [1, 2] { sound(&dialog(&s, &What::Pick(n)).1, "pick") } assert!(dialog(&s, &What::Pick(1)).1.contains("another material")); assert!(at_slot(&s, 1).contains(">2<") && at_slot(&s, 0).contains("No spool is chosen for slot 1"));
    }
    #[test]
    fn what_is_missing_is_said_and_the_costs_know_the_spool() {
        let mut s = at(1); let a = add(&s, filament(&s, 0), 2); ask(&s, json!({"do": "hang", "printer": "Creality K1C", "slot": 1, "id": a})); ask(&s, json!({"do": "set", "field": format!("{a}:left"), "text": "7.5"})); assert_eq!(of_plate(&s), json!({})); assert_eq!(note(&s), "");
        s.result = json!({"state": "done", "cost_facts": {"time": 3600, "printer": {"model": "Creality K1C"}, "filaments": [{"slot": 1, "preset": "Inland PLA+ @Creality K1C", "brand": "Inland", "type": "PLA", "color": "#26A69A", "price": 20, "grams": 14.5}]}});
        let p = of_plate(&s); assert_eq!(p["short"][0]["text"], "Needs 14.5 g, 7.5 g left on spool 1 (Inland PLA+)."); assert!(note(&s).contains("Change the spool")); let other = p["short"][0]["others"][0]["id"].as_str().unwrap().to_string();
        let h = dialog(&s, &What::Short("save".into(), BTreeMap::from([(1, other)]))).1; assert!(h.contains("Change the spool and save") && h.contains("Save anyway") && h.contains(" checked>")); sound(&h, "short"); let h = dialog(&s, &What::Short("net:print".into(), BTreeMap::new())).1; assert!(h.contains("Print anyway") && !h.contains("short-change")); sound(&h, "short, no other");
        let c = crate::costs::report(&s); assert_eq!((c["items"][0]["source"].as_str(), c["items"][0]["amount"].as_str()), (Some("price of spool 1"), Some("$0.29"))); s.costs.open = "filament:0".into(); let h = crate::costs::dialog(&s); assert!(h.contains("Open spool 1") && h.contains("Not enough on the spool")); sound(&h, "cost");
    }
}
