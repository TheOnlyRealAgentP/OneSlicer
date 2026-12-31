//! The menu of a part, as the app has it in Pro: the engine says what is in it (`menu.get`) and does what is chosen (`menu.run`).
//! What the page cannot do is left out. `v`: {"items": the whole menu, "path": [the submenus that were opened]}.
use crate::{draw::icon, extra::*, state::{Mode, State}, words::escape as esc};
use serde_json::{Value, json};
use std::fmt::Write;

/// In the list of parts: whether it is printed (Intermediate and Pro) and its menu (Pro), as the app has them.
pub fn row(s: &State, i: usize, p: &Value, name: &str) -> String {
    if s.mode() == Mode::Easy { return String::new() }
    let shown = p["printable"] != false;
    let what = if shown { "Hide" } else { "Show" };
    let mut o = format!(r#"<button class="quiet square" id="part-show-{i}" data-do="x:menu:show:{i}" aria-pressed="{}" aria-label="{what} {name}" title="{what}">{}</button>"#, !shown, icon(if shown { "eye" } else { "hidden" }));
    if s.mode() == Mode::Pro { let _ = write!(o, r#"<button class="quiet square" id="part-menu-{i}" data-do="x:menu:open:{i}" aria-label="More for {name}" title="More">{}</button>"#, icon("more")); }
    o
}
/// Left out: the parameter table, and the layer ranges (the box of the layer heights has them).
fn out(id: &str) -> bool {
    matches!(id, "edit_table" | "height_range")
}
/// The menu without what is left out, without submenus that have nothing left, and without lines at the ends.
pub fn clean(items: &Value) -> Vec<Value> {
    let mut l: Vec<Value> = vec![];
    for x in items.as_array().into_iter().flatten() {
        if x["separator"] == true {
            if l.last().is_some_and(|y| y["separator"] != true) { l.push(x.clone()); }
            continue;
        }
        if out(t(x, "id")) { continue }
        let mut x = x.clone();
        if x["children"].is_array() {
            let c = clean(&x["children"]);
            if c.is_empty() { continue }
            x["children"] = Value::Array(c);
        }
        l.push(x);
    }
    if l.last().is_some_and(|y| y["separator"] == true) { l.pop(); }
    l
}
/// The submenu that is open, and what it is called.
pub fn open_at(v: &Value) -> (Vec<Value>, String) {
    let (mut l, mut name) = (clean(&v["items"]), String::new());
    for k in v["path"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
        let Some(x) = l.get(k as usize).filter(|x| x["children"].is_array()) else { break };
        name = t(x, "label").to_string();
        l = x["children"].as_array().cloned().unwrap_or_default();
    }
    (l, name)
}
pub fn dialog(v: &Value) -> (String, String) {
    let (l, name) = open_at(v);
    let mut o = r#"<ul class="menu" id="part-menu">"#.to_string();
    if !name.is_empty() { let _ = write!(o, r#"<li><button id="menu-back" data-do="x:menu:back">{}<span>Back</span></button></li>"#, icon("left")); }
    for (k, x) in l.iter().enumerate() {
        if x["separator"] == true { o += r#"<li class="rule" role="separator"></li>"#; continue }
        let more = x["children"].is_array();
        let _ = write!(o, r#"<li><button id="menu-{k}" data-do="x:menu:item:{k}"{}{}><span>{}</span>{}</button></li>"#,
            if x["enabled"] == false { " disabled" } else { "" }, x["checked"].as_bool().map_or(String::new(), |c| format!(r#" role="menuitemcheckbox" aria-checked="{c}""#)), esc(t(x, "label")),
            if more { icon("right") } else if x["checked"] == true { icon("check") } else { String::new() });
    }
    (if name.is_empty() { "Part".into() } else { esc(&name) }, o + "</ul>")
}
/// How large a new shape shall be (the app's `ShapeSizeDialog`). `v`: the engine's question.
pub fn shape(s: &State, v: &Value) -> (String, String) {
    let mut o = r#"<div class="for">"#.to_string();
    for (k, x) in v["fields"].as_array().into_iter().flatten().enumerate() {
        let typed = x["typed"].as_str().map_or_else(|| shown(s, f(x, "value")), str::to_string);
        o += &field(&format!("shape-{k}"), &format!("x:menu:size:{k}"), t(x, "label"), &esc(&typed), s.unit().name());
    }
    o += r#"<p class="answers"><button id="shape-ok" data-do="x:menu:shaped">OK</button><button id="shape-no" data-do="close">Cancel</button></p></div>"#;
    (esc(t(v, "title")), o)
}
/// A question with one field, or with two answers. `v["ui"]`: rename, number, clone, confirm or style.
pub fn prompt(v: &Value) -> (String, String) {
    let ui = t(v, "ui");
    let title = if !t(v, "title").is_empty() { t(v, "title") } else if ui == "rename" { "Renaming" } else { "One question" };
    let answers = |ok: &str, no: &str| format!(r#"<p class="answers"><button id="prompt-ok" data-do="x:menu:ok">{ok}</button><button id="prompt-no" data-do="close">{no}</button></p>"#);
    if ui == "confirm" { return (esc(title), format!(r#"<p class="ask">{}</p>{}"#, esc(t(v, "text")), answers("Yes", "No"))) }
    let label = if !t(v, "label").is_empty() { t(v, "label") } else if ui == "rename" { "Enter new name" } else { "Name" };
    let number = ui == "number" || ui == "clone";
    let value = v["value"].as_i64().map_or_else(|| t(v, "value").to_string(), |n| n.to_string());
    let mut o = format!(r#"<label class="pick"><span>{}</span><input id="query" data-do="query" value="{}" autocomplete="off" maxlength="200"{}></label>"#, esc(label), esc(&value), if number { r#" inputmode="numeric""# } else { "" });
    if ui == "clone" { o += &check("prompt-arrange", "x:menu:arrange", t(v, "arrange_label"), v["arrange"] != json!(false), true); }
    (esc(title), format!(r#"<div class="for">{o}{}</div>"#, answers("OK", "Cancel")))
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use crate::{extra::run::*, page::*, state::Dialog, words::{Notice, Tone}};
    use serde_json::{Value, json};
    use wasm_bindgen::JsCast;

    fn now() -> Option<(String, Value)> {
        match with(|a| a.s.dialog.clone()) { Some(Dialog::Extra(k, v)) => Some((k, v)), _ => None }
    }
    /// The menu of the part with this number (it is chosen first), or of what is chosen.
    pub fn open(part: Option<usize>) {
        job("", async move {
            if let Some(i) = part {
                if with(|a| !a.s.chosen(i)) { call("selection.set", json!({"items": [{"obj": i, "inst": -1, "vol": -1}]})).await?; refresh().await?; }
            }
            let m = call("menu.get", json!({})).await?;
            dialog(Some(Dialog::Extra("menu".into(), json!({"items": m["items"], "path": []}))));
            Ok(())
        });
    }
    pub fn prompt_for(mut v: Value) {
        with(|a| a.s.query = v["value"].as_i64().map_or_else(|| v["value"].as_str().unwrap_or("").to_string(), |n| n.to_string()));
        if v["ui"] == "clone" { v["arrange"] = json!(true); }
        dialog(Some(Dialog::Extra("prompt".into(), v)));
    }
    pub fn run(id: String, extra: Value) {
        job("", async move {
            let mut q = if extra.is_object() { extra } else { json!({}) };
            q["id"] = json!(id);
            // without threads the engine cannot wait for the size of a new shape: it gets its usual one, to be set with "Size"
            if id.starts_with("add:") && with(|a| a.kind == "st") { call("app.set", json!({"key": "enable_primitive_size_dialog", "value": "0"})).await?; }
            if id.starts_with("handy:") && with(|a| !a.packs.iter().any(|p| p == "handy")) {
                ask(vec![("type", "pack".into()), ("name", "handy".into())], None).await.map_err(|_| "The model could not be fetched. Check the network and try again.".to_string())?;
                with(|a| a.packs.push("handy".into()));
                keep_offline();
            }
            let r = call("menu.run", q).await?;
            after(r, &id).await
        });
    }
    /// What the engine leaves to the page: a question, files, a tool.
    async fn after(r: Value, id: &str) -> Result<(), String> {
        if r.is_object() { if let Some(n) = r["notice"].as_str().filter(|n| !n.is_empty()) { with(|a| a.s.notices.push(Notice::new(Tone::Warn, n, "", &[]))); } }
        with(|a| a.files.clear());
        let kind = r["type"].as_str().unwrap_or("").to_string();
        match r["ui"].as_str().unwrap_or("") {
            "rename" => {
                let name = with(|a| { let p = a.s.parts(); (0..p.len()).find(|&i| a.s.chosen(i)).map(|i| p[i]["name"].as_str().unwrap_or("").to_string()).unwrap_or_default() });
                prompt_for(json!({"ui": "rename", "value": name}));
            }
            "number" | "clone" | "confirm" => prompt_for(r),
            "import" => if let Some(i) = el("file") { i.unchecked_into::<web_sys::HtmlElement>().click() },
            "load_part" => load_part(kind),
            "replace" => replace(),
            "replace_all" => replace_all(),
            "reload" => reload(json!({})),
            "export" => crate::export::run::act(r["what"].as_str().unwrap_or("stl")),
            "objects_mode" => {
                let i = with(|a| (0..a.s.parts().len()).find(|&i| a.s.chosen(i)));
                if let Some(i) = i { self::act_page(&format!("own:{i}:-1")) }
            }
            "gizmo" => {
                let tool = r["gizmo"].as_str().unwrap_or("").to_string();
                if tool == "SVG" && !kind.is_empty() { crate::svg::run::add(kind) }
                else {
                    with(|a| { a.s.tool = tool.clone(); a.s.info = Value::Null; });
                    ready_for(&tool).await?;
                    let mut q = json!({"name": tool});
                    if !kind.is_empty() { q["type"] = json!(kind); }
                    call("gizmo.set", q).await?;
                }
            }
            // labels on the parts, tips and the rest need nothing more
            _ => if id == "show_labels" { look(json!({"do": "redraw"})) },
        }
        refresh().await
    }
    /// As if a control of the page with this `data-do` had been pressed.
    fn act_page(what: &str) {
        let Some(body) = doc().body() else { return };
        let Ok(b) = doc().create_element("button") else { return };
        let _ = b.set_attribute("data-do", what);
        let _ = b.set_attribute("hidden", "");
        let _ = body.append_child(&b);
        b.clone().unchecked_into::<web_sys::HtmlElement>().click();
        b.remove();
    }
    const MODELS: &str = ".stl,.3mf,.obj,.amf";
    fn load_part(kind: String) {
        choose(MODELS, true, "Adding the part", move |l| async move {
            let (mut paths, mut names) = (vec![], vec![]);
            for f in &l { paths.push(write(f, "").await?); names.push(f.name()); }
            let r = call("object.load_part", json!({"paths": paths, "names": names, "type": kind})).await;
            for p in &paths { forget(p).await; }
            r?;
            with(|a| a.files.clear());
            refresh().await
        });
    }
    fn replace() {
        choose(MODELS, false, "Replacing it", |l| async move {
            let path = write(&l[0], "").await?;
            let r = call("object.replace", json!({"path": path})).await;
            forget(&path).await;
            r?;
            with(|a| a.files.clear());
            refresh().await
        });
    }
    /// The browser gives no folders: the person chooses the files, and each part takes the one with its name.
    fn replace_all() {
        choose(MODELS, true, "Replacing them", |l| async move {
            let mut paths = vec![];
            for f in &l { paths.push(write(f, "replace/").await?); }
            let r = call("object.replace_all", json!({"dir": "/in/replace", "dir_name": "the files you chose"})).await;
            for p in &paths { forget(p).await; }
            let r = r?;
            if let Some(m) = r["message"].as_str() { with(|a| a.s.notices.push(Notice::new(Tone::Info, r["caption"].as_str().unwrap_or("Replaced"), m.trim(), &[]))); }
            with(|a| a.files.clear());
            refresh().await
        });
    }
    thread_local! { static WANTED: std::cell::RefCell<(Value, String)> = Default::default(); }
    /// The page has no folder to read again: the engine names each file it wants and the person chooses it.
    fn reload(located: Value) {
        job("", async move {
            let r = call("object.reload", json!({"located": located})).await?;
            let Some(missing) = r["missing"][0].as_object().cloned() else {
                for p in located.as_object().into_iter().flatten().filter_map(|x| x.1.as_str()) { forget(p).await; }
                with(|a| a.files.clear());
                return refresh().await
            };
            let (source, name) = (missing["source"].as_str().unwrap_or("").to_string(), missing["name"].as_str().unwrap_or("").to_string());
            with_note(Notice::new(Tone::Info, "Choose the file again", &name, &[("x:menu:locate", "Choose it")]));
            WANTED.with(|w| *w.borrow_mut() = (located, source));
            Ok(())
        });
    }
    fn locate() {
        choose(MODELS, false, "Reading it again", |l| async move {
            let (mut located, source) = WANTED.with(|w| w.borrow().clone());
            if !located.is_object() { located = json!({}); }
            located[source] = json!(write(&l[0], "reload/").await?);
            with(|a| a.s.notices.retain(|n| n.title != "Choose the file again"));
            reload(located);
            Ok(())
        });
    }
    pub fn act(verb: &str, rest: &str, value: &str) {
        match verb {
            "open" => open(rest.parse().ok()),
            // the menu of the plate itself: what the app offers with nothing chosen
            "plate" => job("", async {
                call("selection.set", json!({"items": []})).await?;
                let m = call("menu.get", json!({})).await?;
                dialog(Some(Dialog::Extra("menu".into(), json!({"items": m["items"], "path": []}))));
                refresh().await
            }),
            "show" => {
                let i: usize = rest.parse().unwrap_or(0);
                let shown = with(|a| a.s.parts().get(i).is_some_and(|p| p["printable"] != false));
                job("", async move { call("object.printable", json!({"obj": i, "printable": !shown})).await?; with(|a| a.files.clear()); refresh().await });
            }
            "back" => if let Some((k, mut v)) = now() { if let Some(p) = v["path"].as_array_mut() { p.pop(); } dialog(Some(Dialog::Extra(k, v))); },
            "item" => {
                let Some((kind, mut v)) = now() else { return };
                let k: usize = rest.parse().unwrap_or(0);
                let Some(x) = super::open_at(&v).0.get(k).cloned() else { return };
                if x["children"].is_array() {
                    if let Some(p) = v["path"].as_array_mut() { p.push(json!(k)); }
                    return dialog(Some(Dialog::Extra(kind, v)));
                }
                dialog(None);
                run(x["id"].as_str().unwrap_or("").to_string(), Value::Null);
            }
            "arrange" => if let Some((k, mut v)) = now() { v["arrange"] = json!(value == "true"); dialog(Some(Dialog::Extra(k, v))); },
            "ok" => {
                let Some((_, v)) = now() else { return };
                let text = with(|a| a.s.query.trim().to_string());
                let id = v["id"].as_str().unwrap_or("").to_string();
                match v["ui"].as_str().unwrap_or("") {
                    "confirm" => { dialog(None); run(id, json!({"confirmed": true})) }
                    "number" | "clone" => match text.parse::<i64>().ok().filter(|n| (0..=1000).contains(n)) {
                        Some(n) => { dialog(None); run(id, json!({"value": n, "arrange": v["arrange"] != json!(false)})) }
                        None => say("A number from 0 to 1000"),
                    },
                    "style" => { dialog(None); if !text.is_empty() { crate::text::run::style(json!({"what": v["what"], "name": text})) } }
                    "rename" => {
                        dialog(None);
                        if text.is_empty() { return }
                        job("", async move {
                            let p = call("project.state", json!({})).await?;
                            let (obj, vol) = (p["selection"][0]["obj"].as_i64().unwrap_or(-1), p["selection"][0]["vol"].as_i64().unwrap_or(-1));
                            if obj >= 0 { call("object.rename", json!({"obj": obj, "vol": vol, "name": text})).await?; }
                            with(|a| a.files.clear());
                            refresh().await
                        });
                    }
                    _ => dialog(None),
                }
            }
            "locate" => locate(),
            // typed text is only noted: drawing the box anew would take the button away from under the pointer
            "size" => if let Some((k, mut v)) = now() { let n: usize = rest.parse().unwrap_or(0); v["fields"][n]["typed"] = json!(value); with(|a| a.s.dialog = Some(Dialog::Extra(k, v))) },
            "shaped" => {
                let Some((_, v)) = now() else { return };
                let unit = with(|a| a.s.unit());
                let sizes: Option<Vec<f64>> = v["fields"].as_array().into_iter().flatten().map(|x| match x["typed"].as_str() { Some(t) => crate::units::read(t, unit).filter(|v| *v > 0. && *v < 1e5), None => x["value"].as_f64() }).collect();
                let Some(sizes) = sizes else { return say("A length larger than 0") };
                dialog(None);
                tell("answer", &[("data", js(&json!({"ok": true, "values": sizes})))]);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::sound;
    fn menu() -> Value {
        json!({"items": [{"label": "Clone", "id": "clone", "enabled": true}, {"separator": true}, {"label": "Add Handy models", "children": [{"label": "3DBenchy", "id": "handy:3dbenchy"}]},
            {"label": "Add Part", "children": [{"label": "Load...", "id": "add:part:load", "enabled": true}]}, {"label": "Printable", "id": "printable", "checked": true}, {"separator": true}, {"label": "Edit in Parameter Table", "id": "edit_table"}], "path": []})
    }
    #[test]
    fn what_the_page_cannot_do_is_left_out() {
        let l = clean(&menu()["items"]);
        assert_eq!(l.iter().map(|x| t(x, "label")).collect::<Vec<_>>(), ["Clone", "", "Add Handy models", "Add Part", "Printable"]);
        let (_, h) = dialog(&menu());
        sound(&h);
        assert!(h.contains("aria-checked=\"true\"") && h.contains("Handy") && !h.contains("Table") && !h.contains("menu-back"), "{h}");
        let mut v = menu();
        v["path"] = json!([3]);
        let (title, h) = dialog(&v);
        assert!(title == "Add Part" && h.contains("Load...") && h.contains("menu-back"));
        let (title, h) = prompt(&json!({"ui": "clone", "title": "Clone", "label": "Number of copies:", "value": 1, "arrange_label": "Arrange:"}));
        sound(&h);
        assert!(title == "Clone" && h.contains("prompt-arrange") && h.contains(r#"value="1""#));
        sound(&prompt(&json!({"ui": "confirm", "text": "<b>?"})).1);
        let (title, h) = shape(&crate::state::tests::sample(), &json!({"title": "Cylinder", "fields": [{"label": "Diameter", "value": 20.0}, {"label": "Height", "value": 20.0}]}));
        sound(&h);
        assert!(title == "Cylinder" && h.contains("shape-1") && h.contains(r#"value="20""#), "{h}");
    }
}
