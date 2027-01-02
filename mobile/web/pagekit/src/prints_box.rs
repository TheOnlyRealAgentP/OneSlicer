//! "Prints" on the page: what was printed and how it went, sums, and the hours of the printers. What is asked and every sentence is
//! `lookkit/src/stock.rs`, as in the app; the lists are kept with "My spools" (`stock_box.rs`), the small pictures beside them.
use crate::{draw::icon, state::State, stock_box::{ask, bar_of, button, color, field, list, text}, words::escape as esc};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::HashMap, fmt::Write};

thread_local! {
    /// the pictures that were read already, as addresses the browser can show
    static PICTURES: RefCell<HashMap<String, String>> = RefCell::default();
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Part { #[default] List, Sums, Printers }

#[derive(Clone, Debug, Default)]
pub struct View {
    pub part: Part, pub by: String, pub open: String, pub filter: String, pub search: String, pub count: usize,
    /// a new reminder is written for this printer: what, and after how many hours
    pub remind: Option<(String, String, String)>,
}

fn sign(tone: &str) -> &'static str { match tone { "good" => "good", "bad" => "failed", "warn" => "stop", "info" => "play", _ => "help" } }
fn picture(r: &Value) -> String {
    let id = text(&r["id"]); if r["picture"] != true { return format!(r#"<i class="shot">{}</i>"#, icon("onplate")) }
    PICTURES.with_borrow(|p| p.get(&id).map_or_else(|| format!(r#"<i class="shot" data-picture="{id}">{}</i>"#, icon("onplate")), |u| format!(r#"<i class="shot"><img src="{}" alt=""></i>"#, esc(u))))
}
fn said(r: &Value) -> String { let tone = r["tone"].as_str().unwrap_or("ask"); format!(r#"<span class="went {tone}">{}<b>{}</b></span>"#, icon(sign(tone)), text(&r["word"])) }

fn row(s: &State, r: &Value) -> String {
    let id = text(&r["id"]); let dots: String = list(&r["colors"]).iter().take(5).map(|c| format!(r#"<i class="dot-of" style="background:{}"></i>"#, color(c))).collect();
    let facts = [&r["grams"], &r["cost"], &r["pieces"]].iter().map(|t| text(t)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
    let ask = if r["tone"] == "ask" { format!(r#"<span class="tell"><small>How did it go?</small><button class="quiet square good" id="good-{id}" data-do="prints:state:{id}:good" aria-label="Mark as good">{0}</button><button class="quiet square bad" id="bad-{id}" data-do="prints:state:{id}:failed" aria-label="Mark as failed">{1}</button></span>"#, icon("good"), icon("failed")) } else { String::new() };
    format!(r#"<li><button class="spool" id="print-{id}" data-do="prints:open:{id}"{}>{}<span><b>{}</b><small>{}</small><small class="facts-of">{dots}{facts}</small></span>{}</button>{ask}</li>"#, if s.made.open == id { r#" aria-current="true""# } else { "" }, picture(r), text(&r["title"]), text(&r["about"]), if ask.is_empty() { said(r) } else { String::new() })
}

pub fn rows(s: &State) -> String {
    let v = &s.made; let l = ask(s, json!({"do": "prints", "filter": v.filter, "search": v.search, "count": v.count.max(100)})); if let Some(t) = l["none"].as_str().filter(|t| !t.is_empty()) { return format!(r#"<p class="ask">{}</p>"#, esc(t)) }
    let mut o = String::new(); let mut day = "";
    for r in list(&l["rows"]) { let d = r["day"].as_str().unwrap_or(""); if d != day { if !o.is_empty() { o += "</ul>"; } let mut c = d.chars(); let _ = write!(o, "<h4>{}{}</h4><ul>", c.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default(), esc(c.as_str())); day = d; } o += &row(s, r); }
    if !o.is_empty() { o += "</ul>"; } let (n, all) = (list(&l["rows"]).len() as u64, l["total"].as_u64().unwrap_or(0)); if all > n { o += &button("prints-more", "prints:more", "down", &format!("Show more ({})", all - n)); } o
}

/// One print: how it went is said here, and which spools it took from.
fn one(s: &State) -> String {
    let id = &s.made.open; let d = ask(s, json!({"do": "print", "id": id})); let r = &d["row"]; if r.is_null() { return format!(r#"<p class="ask nothing">{}Touch a print to say how it went.</p>"#, icon("history")) }
    let state = r["state"].as_str().unwrap_or("");
    let mut o = format!(r#"<header class="top">{}<div><h3>{}</h3>{}{}</div></header>"#, picture(r), text(&r["title"]), if text(&r["pieces"]).is_empty() { String::new() } else { format!(r#"<p class="about">{}</p>"#, text(&r["pieces"])) }, said(r));
    if state != "printing" {
        let _ = write!(o, r#"<h4 id="how-went">How did it go?</h4><div class="seg" role="radiogroup" aria-labelledby="how-went">{}</div>"#, [("good", "Good"), ("failed", "Failed"), ("stopped", "Stopped"), ("unknown", "Not rated")].iter().map(|(k, n)| format!(r#"<label><input type="radio" name="went" id="went-{k}" data-do="prints:state:{id}:{k}"{}><span>{n}</span></label>"#, if *k == state { " checked" } else { "" }, id = esc(id))).collect::<String>());
        if state == "failed" { let _ = write!(o, r#"<p class="usual">{}</p>"#, list(&d["reasons"]).iter().map(|x| format!(r#"<button class="wide" id="why-{0}" data-do="prints:reason:{0}" aria-pressed="{2}"><span>{1}</span></button>"#, text(&x[0]), text(&x[1]), x[0] == d["reason"])).collect::<String>()); }
        if state == "failed" || state == "stopped" { let _ = write!(o, r#"<label class="line-num"><span>How much was printed?<small>That share is taken off the spool as an estimate</small></span><select id="print-part" data-do="prints:part">{}</select></label>"#, { let now = d["part"].as_f64().unwrap_or(50.0) as i64; let mut l = vec![10, 25, 50, 75, 100]; if !l.contains(&now) { l.push(now); l.sort_unstable() } l.iter().map(|n| format!(r#"<option value="{n}"{}>{n} %</option>"#, if *n == now { " selected" } else { "" })).collect::<String>() }); }
        else if state == "unknown" { o += r#"<p class="q">Its filament is taken off the spools when you say that it was printed.</p>"#; }
    }
    o += "<h4>Filament</h4>"; let spools = ask(s, json!({"do": "spools", "count": 2000, "sort": "number"}));
    for u in list(&d["used"]) {
        let slot = &u["slot"]; let now = u["spool"].as_str().unwrap_or(""); let known = list(&spools["rows"]).iter().any(|x| x["id"] == now);
        let _ = write!(o, r#"<div class="line-num"><span><b><i class="dot-of" style="background:{}"></i>{}</b><small>{} · {}</small></span><select id="print-spool-{slot}" data-do="prints:spool:{slot}" aria-label="Printed from which spool?"><option value="">Not one of my spools</option>{}{}</select></div>"#, color(&u["color"]), text(&u["name"]), text(&u["grams"]), text(&u["from"]), if known || now.is_empty() { String::new() } else { format!(r#"<option value="{}" selected>Another spool</option>"#, esc(now)) },
            list(&spools["rows"]).iter().map(|x| format!(r#"<option value="{}"{}>{}  {}, {}</option>"#, text(&x["id"]), if x["id"] == now { " selected" } else { "" }, x["number"], text(&x["title"]), text(&x["about"]))).collect::<String>());
    }
    o += r#"<h4>What it was</h4><dl class="it-was">"#; for f in list(&d["facts"]) { let _ = write!(o, "<dt>{}</dt><dd>{}</dd>", text(&f[0]), text(&f[1])); } o += "</dl>";
    o + &field(s, &d["note"], "prints:note") + &format!(r#"<p class="q">To print it again, open the project or the model: the page keeps no projects, so save yours as a file.</p><p class="answers">{}</p>"#, button("print-delete", "prints:delete", "trash", "Delete this print"))
}

fn sums(s: &State) -> String {
    let by = if s.made.by.is_empty() { "month" } else { &s.made.by }; let l = ask(s, json!({"do": "sums", "by": by}));
    let mut o = format!(r#"<div class="seg by" role="radiogroup" aria-label="Totals by">{}</div>"#, [("month", "Month"), ("printer", "Printer"), ("material", "Material")].iter().map(|(k, n)| format!(r#"<label><input type="radio" name="sums-by" id="by-{k}" data-do="prints:by:{k}"{}><span>{n}</span></label>"#, if *k == by { " checked" } else { "" })).collect::<String>());
    if list(&l["rows"]).is_empty() { return o + r#"<p class="ask">Totals stand here when something was printed.</p>"# }
    o += r#"<table class="sums"><thead><tr><th></th><th>Hours</th><th>Filament</th><th>Cost</th></tr></thead><tbody>"#;
    for (i, x) in list(&l["rows"]).iter().enumerate() { let _ = write!(o, r#"<tr><td><button id="sum-{i}" data-do="prints:filter:{}"><b>{}</b><small>{}</small></button></td><td>{}</td><td>{}</td><td><b>{}</b></td></tr>"#, text(&x["id"]), text(&x["name"]), text(&x["about"]), text(&x["hours"]), text(&x["grams"]), text(&x["cost"])); } o + "</tbody></table>"
}

fn printers(s: &State) -> String {
    let p = &s.presets["printer"]; let l = ask(s, json!({"do": "machines", "printer": p["model"].as_str().unwrap_or("")})); let mut o = String::from(r#"<div class="machines">"#); if list(&l["rows"]).is_empty() { o += r#"<p class="ask">The hours of each printer stand here when something was printed.</p>"#; }
    for (i, m) in list(&l["rows"]).iter().enumerate() {
        let name = text(&m["name"]); let _ = write!(o, r#"<section><header>{}<h3>{name}</h3><b>{}</b></header>"#, icon("printer"), text(&m["hours"]));
        for (k, z) in list(&m["nozzles"]).iter().enumerate() { let _ = write!(o, r#"<div class="line-num"><span>{}</span><button class="wide" id="nozzle-{i}-{k}" data-do="prints:nozzle:{}:{name}">{}<span>Replaced</span></button></div>"#, text(&z["text"]), text(&z["size"]), icon("check")); }
        for r in list(&m["reminders"]) { let id = text(&r["id"]); let _ = write!(o, r#"<div class="todo{}"><p>{}<b>{}</b><small>{}</small></p><button class="wide" id="done-{id}" data-do="prints:done:{id}">{}<span>Done</span></button><button class="quiet square" id="forget-{id}" data-do="prints:forget:{id}" aria-label="Delete this reminder">{}</button>{}{}</div>"#, if r["due"] == true { " due" } else { "" }, if r["due"] == true { icon("warn") } else { String::new() }, text(&r["text"]), text(&r["about"]), icon("check"), icon("trash"), bar_of(r["share"].as_f64().unwrap_or(0.0), if r["due"] == true { " low" } else { "" }), field(s, &r["hours"], &format!("prints:every-{id}"))); }
        match s.made.remind.as_ref().filter(|r| esc(&r.0) == name) {
            None => { let _ = write!(o, r#"<p class="answers">{}</p>"#, button(&format!("remind-{i}"), &format!("prints:remind:{name}"), "timer", "Add a reminder")); }
            Some((_, what, hours)) => { let _ = write!(o, r#"<div class="new-todo"><p class="usual">{}</p><label class="line-num"><span>What is to be done</span><input type="text" id="todo-what" data-do="prints:todo-what" value="{}"></label><label class="line-num"><span>Every</span><span class="num"><input id="todo-hours" data-do="prints:todo-hours" inputmode="decimal" value="{}"><small>h</small></span></label><p class="go"><button class="quiet" id="todo-no" data-do="prints:todo-no">Not now</button><button class="main" id="todo-yes" data-do="prints:todo-yes">Remind me</button></p></div>"#,
                list(&l["ideas"]).iter().enumerate().map(|(k, x)| format!(r#"<button class="wide" id="idea-{k}" data-do="prints:idea:{}:{}" aria-pressed="{}"><span>{1}</span></button>"#, x[1], text(&x[0]), x[0] == what.as_str())).collect::<String>(), esc(what), esc(hours)); }
        }
        o += "</section>";
    }
    o + "</div>"
}

pub fn dialog(s: &State) -> String {
    let v = &s.made; let l = ask(s, json!({"do": "prints", "filter": v.filter, "count": 1})); let some = list(&l["filters"]).iter().any(|f| f["count"].as_u64() > Some(0)); let undo = l["undo"].as_str();
    let mut o = format!(r#"<div class="stock prints{}{}"><section class="all-of">"#, if v.part == Part::List && !v.open.is_empty() { " shows" } else { "" }, if v.part != Part::List || !some { " empty" } else { "" });
    if s.stock.lost { o += r#"<div class="say warn"><p><b>This browser keeps nothing for the page</b></p><p>Save a copy before you close it, and take it in again the next time.</p></div>"#; }
    if l["newer"] == true { o += r#"<div class="say warn"><p><b>Only to be looked at</b></p><p>A newer version of the page has written this list. Reload the page to change it.</p></div>"#; }
    if !s.stock.say.is_empty() { let _ = write!(o, r#"<div class="say heard" role="status"><p>{}</p><button class="quiet square" id="stock-heard" data-do="stock:heard" aria-label="Close this message">{}</button></div>"#, esc(&s.stock.say), icon("close")); }
    for d in list(&l["due"]) { let id = text(&d["id"]); let _ = write!(o, r#"<div class="say warn"><p><b>{}</b></p><p>{}</p><p class="answers"><button id="due-{id}" data-do="prints:done:{id}">Done</button></p></div>"#, text(&d["text"]), text(&d["about"])); }
    let _ = write!(o, r#"<div class="tools-of"><span class="seg" role="radiogroup" aria-label="Show">{}</span>{}<button class="quiet square" id="stock-undo" data-do="stock:undo" aria-label="{}"{}>{}</button></div>"#, [("list", "List", Part::List), ("sums", "Totals", Part::Sums), ("printers", "Printers", Part::Printers)].iter().map(|(k, n, p)| format!(r#"<label><input type="radio" name="prints-part" id="part-{k}" data-do="prints:show:{k}"{}><span>{n}</span></label>"#, if v.part == *p { " checked" } else { "" })).collect::<String>(),
        if v.part == Part::List && some { format!(r#"<label class="find">{}<input type="search" id="print-search" data-do="prints:search" value="{}" placeholder="Name, printer, filament or note" aria-label="Name, printer, filament or note" autocomplete="off" spellcheck="false"></label>"#, icon("search"), esc(&v.search)) } else { r#"<span class="gap"></span>"#.into() }, esc(&undo.map_or("Take back".into(), |u| format!("Take back: {u}"))), if undo.is_none() { " disabled" } else { "" }, icon("undo"));
    match v.part {
        Part::List => {
            if some { let _ = write!(o, r#"<div class="chips" role="group" aria-label="Show">{}</div>"#, list(&l["filters"]).iter().map(|f| { let id = text(&f["id"]); format!(r#"<button id="prints-{}" data-do="prints:filter:{id}" aria-pressed="{}">{} <small>{}</small></button>"#, id.replace([' ', ':'], "_"), v.filter == id || v.filter.is_empty() && id == "all", text(&f["name"]), f["count"]) }).collect::<String>()); }
            let _ = write!(o, r#"<div id="spool-rows">{}</div>"#, if some { rows(s) } else { format!(r#"<div class="first">{}<h3>What was printed</h3><p>{}</p></div>"#, icon("history"), text(&l["none"])) });
        }
        Part::Sums => { let _ = write!(o, r#"<div id="spool-rows">{}</div>"#, sums(s)); }
        Part::Printers => { let _ = write!(o, r#"<div id="spool-rows">{}</div>"#, printers(s)); }
    }
    let mut first = vec![button("prints-spools", "stock:spools", "spool", "My spools")]; let mut more = vec![]; if some { first.push(button("prints-csv", "prints:csv", "download", "Save as a table (CSV)")); more.push(button("prints-delete", "prints:delete-all", "trash", "Delete all")) }
    let _ = write!(o, "<footer>{}</footer></section>", crate::stock_box::row_of("prints-rest", &first, &more));
    if v.part == Part::List && some { let _ = write!(o, r#"<section class="one"><button class="quiet back" id="prints-back" data-do="prints:back">{}<span>All prints</span></button>{}</section>"#, icon("back"), one(s)); }
    o + "</div>"
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, saved, sent, show_pictures, started, Sent};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{page::{ask as engine, box_of, call, dialog as open_box, download, el, later, render, with}, state::Dialog, stock_box::{BOX, What, change, keep, printer}};
    use js_sys::Array;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::{JsFuture, spawn_local};

    /// so many pictures are kept; an older print then has none
    const MOST: usize = 200;
    fn at(id: &str) -> Array { Array::of1(&format!("./stock/pictures/{id}.png").into()) }

    /// Pictures of the rows that were just drawn are fetched, one after the other, and put in where they belong.
    pub fn show_pictures() {
        let Some(l) = el("dialog").and_then(|d| d.query_selector_all("[data-picture]").ok()) else { return }; let ids: Vec<String> = (0..l.length()).filter_map(|i| l.get(i)?.dyn_into::<web_sys::Element>().ok()?.get_attribute("data-picture")).collect(); if ids.is_empty() { return }
        spawn_local(async move {
            let Some(b) = box_of(BOX).await else { return };
            for id in ids {
                if PICTURES.with_borrow(|p| p.contains_key(&id)) { continue }
                let blob = async { let r: web_sys::Response = later(&b, "match", &at(&id)).await?.dyn_into().ok()?; JsFuture::from(r.blob().ok()?).await.ok()?.dyn_into::<web_sys::Blob>().ok() }.await;
                let Some(u) = blob.and_then(|b| web_sys::Url::create_object_url_with_blob(&b).ok()) else { continue };
                if let Some(d) = el("dialog") && let Ok(l) = d.query_selector_all(&format!("[data-picture=\"{id}\"]")) { for i in 0..l.length() { if let Some(e) = l.get(i).and_then(|e| e.dyn_into::<web_sys::Element>().ok()) { e.set_inner_html(&format!(r#"<img src="{}" alt="">"#, esc(&u))); let _ = e.remove_attribute("data-picture"); } } }
                PICTURES.with_borrow_mut(|p| p.insert(id, u));
            }
        });
    }

    /// The picture of a print is there now. Only its places are filled: an open menu stays open, and what is being typed stays.
    fn arrived(id: &str) {
        let row = el(&format!("print-{id}")); let top = with(|a| a.s.made.open == id).then(|| el("dialog").and_then(|d| d.query_selector(".prints .one .top").ok().flatten())).flatten();
        for e in [row.map(|e| e.unchecked_into::<web_sys::Element>()), top].into_iter().flatten() { if let Ok(Some(x)) = e.query_selector(".shot") { let _ = x.set_attribute("data-picture", id); } } show_pictures()
    }

    /// The plate that goes out, as it is at that moment. The answer can come minutes later, when another one lies there and is sliced.
    #[derive(Clone, Debug)]
    pub struct Sent { nr: Value, plate: usize, ask: Value }
    pub fn sent() -> Option<Sent> {
        with(|a| {
            let (s, c) = (&a.s, crate::costs::report(&a.s)); let x = &s.result["cost_facts"]; if x["filaments"].is_null() { return None }
            let open = c["missing"].as_str().is_some_and(|t| !t.is_empty()); let cost = c["number"].as_f64().filter(|v| *v > 0.0 || !open);
            let nozzle = s.presets["printer"]["nozzle_diameter"].as_f64().map(|v| v.to_string()).unwrap_or_default(); let on = x["printer"]["model"].as_str().filter(|t| !t.is_empty()).map_or_else(|| printer(s), str::to_string);
            Some(Sent { nr: s.result["nr"].clone(), plate: s.plate(), ask: json!({"do": "start", "filaments": x["filaments"], "print": {"plate": s.plate() + 1, "printer": on, "nozzle": nozzle, "time": x["time"], "cost": cost, "currency": c["currency"], "cost_open": open, "parts": x["objects"].as_array().map_or(0, Vec::len)}}) })
        })
    }
    /// Writes a print down when it starts, or when its file is saved. `job`: the mark of the printer or of the station; the same one never makes two
    /// prints. `reported_by`: who tells Spoolman of it, when that is not this page.
    /// `of`: what was known when its file went out.
    pub async fn started(how: &str, name: &str, job: &str, state: &str, reported_by: &str, of: Option<Sent>) -> Option<String> {
        let Sent { nr, plate, ask: mut q } = of.or_else(sent)?;
        // the engine only knows the plate as it is now
        let still = || with(|a| a.s.sliced() && a.s.plate() == plate && a.s.result["nr"] == nr);
        let f = if still() { call("print.facts", json!({"plate": plate})).await.unwrap_or(json!({})) } else { json!({}) };
        let clean = [".gcode.3mf", ".gcode", ".3mf"].iter().find_map(|e| name.strip_suffix(e)).unwrap_or(name);
        for (k, v) in [("name", json!(clean)), ("how", json!(how)), ("job", json!(job)), ("state", json!(state)), ("reported_by", json!(reported_by)), ("spots", json!(f["spots"].as_array().filter(|_| still()).cloned().unwrap_or_default()))] { q["print"][k] = v; }
        let r = with(|a| ask(&a.s, q));
        let id = r["id"].as_str()?.to_string(); keep(); if with(|a| ask(&a.s, json!({"do": "print", "id": id}))["row"]["picture"] == true) { return Some(id) }
        // the picture comes after it: drawing one can take a while, and the print is written down without it as well
        if !still() { return Some(id) }
        let path = "/out/print.png"; let f = call("print.facts", json!({"plate": plate, "picture": path})).await.unwrap_or(json!({}));
        let shot = if f["picture"] == true && still() { engine(vec![("type", "read".into()), ("path", path.into()), ("remove", true.into())], None).await.ok() } else { None };
        if let Some(d) = shot && let Some(b) = box_of(BOX).await {
            if let Ok(p) = web_sys::Response::new_with_opt_buffer_source(d.dyn_ref()) { let to = at(&id); to.push(&p); if later(&b, "put", &to).await.is_some() { with(|a| ask(&a.s, json!({"do": "print_set", "id": id, "field": "picture", "text": "1"}))); keep(); arrived(&id) } }
            if let Some(l) = later(&b, "keys", &Array::new()).await.and_then(|l| l.dyn_into::<Array>().ok()) { let l: Vec<JsValue> = l.iter().filter(|r| js_sys::Reflect::get(r, &"url".into()).ok().and_then(|u| u.as_string()).is_some_and(|u| u.contains("/stock/pictures/"))).collect(); for r in l.iter().take(l.len().saturating_sub(MOST)) { later(&b, "delete", &Array::of1(r)).await; } }
        }
        Some(id)
    }
    /// A print file that was saved; again on the same day it is the same print.
    pub fn saved(name: String, of: Option<Sent>) {
        let mark = with(|a| { let t = a.s.result["cost_facts"].to_string(); let h = t.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)); format!("file-{}-{h:016x}", js_sys::Date::new_0().to_iso_string().as_string().unwrap_or_default().chars().take(10).collect::<String>()) });
        spawn_local(async move { started("file", &name, &mark, "unknown", "", of).await; });
    }

    pub fn act(what: &str, value: &str) {
        crate::stock_box::shut();
        let (verb, rest) = what.split_once(':').unwrap_or((what, "")); let id = with(|a| a.s.made.open.clone());
        match verb {
            "" => { with(|a| { a.s.made = View::default(); a.s.stock.say.clear() }); open_box(Some(Dialog::Stock(What::Prints))) }
            "show" => { with(|a| { let v = &mut a.s.made; v.part = match rest { "sums" => Part::Sums, "printers" => Part::Printers, _ => Part::List }; v.remind = None }); render() }
            "by" => { with(|a| a.s.made.by = rest.into()); render() }
            "open" => { with(|a| { a.s.made.open = rest.into(); a.s.stock.say.clear(); a.s.stock.wrong = None }); render() } "back" => { with(|a| a.s.made.open.clear()); render() }
            "search" => { with(|a| a.s.made.search = value.into()); if let Some(e) = el("spool-rows") { e.set_inner_html(&with(|a| rows(&a.s))) } crate::page::drawn_dialog(); show_pictures() }
            "filter" => { with(|a| { let v = &mut a.s.made; v.filter = rest.into(); v.part = Part::List; v.count = 100 }); render() } "more" => { with(|a| a.s.made.count = a.s.made.count.max(100) + 200); render() }
            "state" => { let (i, st) = rest.rsplit_once(':').unwrap_or((rest, "unknown")); if st == "failed" { with(|a| a.s.made.open = i.into()) } change(json!({"do": "state", "id": i, "state": st})); }
            "reason" => { change(json!({"do": "state", "id": id, "state": "failed", "reason": rest})); }
            "part" => { let (st, why) = with(|a| { let d = ask(&a.s, json!({"do": "print", "id": id})); (d["row"]["state"].clone(), d["reason"].clone()) }); change(json!({"do": "state", "id": id, "state": st, "part": value.parse::<f64>().unwrap_or(50.0) / 100.0, "reason": why})); }
            "spool" => { change(json!({"do": "print_spool", "id": id, "slot": rest.parse::<u32>().unwrap_or(0), "spool": value})); }
            "note" => { change(json!({"do": "print_set", "id": id, "field": "note", "text": value})); }
            "delete" => { if change(json!({"do": "print_delete", "id": id}))["ok"] == true { with(|a| { a.s.made.open.clear(); a.s.stock.say = "The print is deleted from the list.".into() }); render() } }
            "delete-all" => { if change(json!({"do": "prints_delete"}))["ok"] == true { with(|a| { a.s.made.open.clear(); a.s.stock.say = "All prints are deleted from the list. This can be taken back until the next change.".into() }); render() } }
            "csv" => { let r = with(|a| ask(&a.s, json!({"do": "prints_csv"}))); let b: JsValue = js_sys::Uint8Array::from(r["text"].as_str().unwrap_or("").as_bytes()).into(); let ok = r["text"].is_string() && download(&b, "prints.csv").is_ok(); with(|a| a.s.stock.say = if ok { "Saved.".into() } else { "It could not be saved.".into() }); render() }
            "nozzle" => { let (size, on) = rest.split_once(':').unwrap_or((rest, "")); change(json!({"do": "nozzle_new", "printer": on, "nozzle": size})); }
            "done" => { change(json!({"do": "remind_done", "id": rest})); } "forget" => { change(json!({"do": "remind_delete", "id": rest})); }
            "remind" => { with(|a| a.s.made.remind = Some((rest.into(), String::new(), "200".into()))); render() } "todo-no" => { with(|a| a.s.made.remind = None); render() }
            "idea" => { let (h, t) = rest.split_once(':').unwrap_or(("200", rest)); with(|a| if let Some(r) = &mut a.s.made.remind { (r.1, r.2) = (t.into(), h.into()) }); render() }
            "todo-what" => with(|a| if let Some(r) = &mut a.s.made.remind { r.1 = value.into() }), "todo-hours" => with(|a| if let Some(r) = &mut a.s.made.remind { r.2 = value.into() }),
            "todo-yes" => { let Some((on, t, h)) = with(|a| a.s.made.remind.clone()) else { return }; if change(json!({"do": "remind", "printer": on, "text": t, "hours": h}))["ok"] == true { with(|a| a.s.made.remind = None); render() } }
            _ if verb.starts_with("every-") => { change(json!({"do": "remind_set", "field": format!("{}:hours", &verb[6..]), "text": value})); }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stock_box::tests::{at, sound};
    #[test]
    fn everything_is_written_safely() {
        let mut s = at(2); sound(&dialog(&s), "empty"); assert!(dialog(&s).contains("Nothing printed yet"));
        let spool = ask(&s, json!({"do": "add", "filament": {"brand": "Inland", "type": "PLA", "color": "#112233"}}))["ids"][0].as_str().unwrap().to_string(); let nasty = "<b>\"x\" <img src=x>";
        let start = |s: &State, name: &str, state: &str, at: i64| ask(s, json!({"do": "start", "print": {"name": name, "printer": "Creality K1C", "nozzle": "0.4", "how": "sent", "time": 7200.0, "cost": 1.6, "currency": "USD", "parts": 8, "state": state, "at": at, "picture": true, "used": [{"slot": 1, "preset": nasty, "kind": "PLA", "color": "#112233", "grams": 80.0, "spool": spool}, {"slot": 2, "kind": "PETG", "color": "red;}", "grams": 1.0, "spool": "gone"}]}}))["id"].as_str().unwrap().to_string();
        let a = start(&s, nasty, "unknown", 1_798_690_000); let b = start(&s, "Hook", "good", 1_798_600_000); ask(&s, json!({"do": "skip", "id": b, "names": [nasty]})); ask(&s, json!({"do": "print_set", "id": a, "field": "note", "text": nasty})); ask(&s, json!({"do": "remind", "printer": "Creality K1C", "text": nasty, "hours": "1", "now": 1_000_000}));
        for open in ["", &a, &b, "nobody"] { s.made.open = open.to_string(); for st in ["failed", "stopped", "good", "unknown"] { if !open.is_empty() && open != "nobody" { ask(&s, json!({"do": "state", "id": open, "state": st})); } sound(&dialog(&s), &format!("{open} {st}")) } }
        s.made.open = b.clone(); let h = dialog(&s); assert!(h.contains("7 of 8 parts") && h.contains("Today") && h.contains(">Done</button>") && h.contains("How did it go?"), "{h}");
        s.made.filter = "month:2026-12".into(); let h = dialog(&s); assert!(h.contains("December 2026")); sound(&h, "month"); for (p, by) in [(Part::Sums, "month"), (Part::Sums, "printer"), (Part::Sums, "material"), (Part::Printers, "")] { s.made.part = p; s.made.by = by.into(); sound(&dialog(&s), by) }
        s.made.remind = Some(("Creality K1C".into(), "Clean the nozzle".into(), "2\"0".into())); let h = dialog(&s); assert!(h.contains(r#"value="2&quot;0""#) && h.contains(r#"aria-pressed="true"><span>Clean the nozzle"#)); sound(&h, "remind");
    }
}
