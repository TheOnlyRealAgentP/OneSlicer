//! The object tools the app has beside Move, Turn and the rest: what their boxes share, and the few places where the page asks for them.
//! Each tool is a file of its own (`text`, `svg`, `measure`, `simplify`, `combine`, `groove`, `part_menu`, `plate_box`, `arrange_box`, `export`, `code`).
use crate::{draw::icon, state::{Mode, State}, units::{self, Unit}, words::escape as esc};
use serde_json::Value;
use std::fmt::Write;

/// (the engine's name of the tool, ours, icon, the mode it starts in). The first eight have a button over the plate; `Simplify` and `SVG`
/// are reached through the menu of a part.
pub const TOOLS: [(&str, &str, &str, Mode); 10] = [
    ("Text shape", "Text", "text", Mode::Middle), (crate::texture::TOOL, "Texture", "pattern", Mode::Middle), ("Measure", "Measure", "measure", Mode::Pro), ("Mesh boolean", "Combine", "combine", Mode::Pro),
    ("Fuzzy skin painting", "Fuzzy", "fuzzy", Mode::Pro), ("Ironing painting", "Ironing", "surface", Mode::Pro), ("Brim ears", "Brim ears", "brim", Mode::Pro), ("Assemble", "Assemble", "package", Mode::Pro),
    ("Simplify", "Simplify", "layers", Mode::Pro), ("SVG", "SVG", "sketch", Mode::Middle),
];
const IN_BAR: usize = 7 + crate::texture::ON as usize;
/// Those that are there.
pub fn tools() -> impl Iterator<Item = &'static (&'static str, &'static str, &'static str, Mode)> { TOOLS.iter().filter(|t| crate::texture::ON || t.0 != crate::texture::TOOL) }

pub fn level(m: Mode) -> u8 {
    match m { Mode::Easy => 0, Mode::Middle => 1, Mode::Pro => 2 }
}
pub fn head(tool: &str) -> Option<(&'static str, &'static str)> {
    tools().find(|t| t.0 == tool).map(|t| (t.1, t.2))
}
/// These work without a part being chosen first: they make one, or look at whatever is pressed.
pub fn free(tool: &str) -> bool {
    matches!(tool, "Text shape" | "Measure" | "SVG" | "Assemble" | crate::inside::TOOL)
}
/// Their buttons for the bar over the plate.
pub fn bar(s: &State) -> String {
    let mut o = String::new();
    for (tool, name, ic, from) in tools().take(IN_BAR) {
        if level(s.mode()) < level(*from) { continue }
        let _ = write!(o, r#"<button id="tool-{}" data-do="tool:{tool}" aria-pressed="{}" title="{name}">{}<span>{name}</span></button>"#, name.split(' ').next().unwrap_or("").to_lowercase(), s.tool == *tool, icon(ic));
    }
    if o.is_empty() { o } else { format!("</div><div>{o}") }
}
pub fn body(s: &State, tool: &str) -> String {
    match tool {
        "Text shape" => crate::text::view(s),
        "SVG" => crate::svg::view(s),
        crate::texture::TOOL => crate::texture::view(s),
        "Measure" | "Assemble" => crate::measure::view(s),
        "Fuzzy skin painting" | "Ironing painting" => crate::tools::paint(s, tool),
        "Brim ears" => crate::brim::view(s),
        "Mesh boolean" => crate::combine::view(s),
        "Simplify" => crate::simplify::view(s),
        _ => String::new(),
    }
}
/// Title and contents of a box in the middle of the page.
pub fn dialog(s: &State, kind: &str, v: &Value) -> (String, String) {
    match kind {
        "mix" => crate::mixing::dialog(v),
        "apart" => crate::apart::dialog(v),
        "menu" => crate::part_menu::dialog(v),
        "prompt" => crate::part_menu::prompt(v),
        "plate" => crate::plate_box::dialog(v),
        "platemenu" => crate::plate_box::menu(v),
        "shape" => crate::part_menu::shape(s, v),
        "arrange" => crate::arrange_box::dialog(s, v),
        "taken" => crate::takeover::dialog(v),
        "speed" => crate::speed::dialog(v),
        "doctor" => crate::doctor_box::dialog(s, v),
        "textures" => crate::texture::library(s, v),
        "texadjust" => crate::texture::adjusting(s),
        _ => Default::default(),
    }
}

// ---- what the boxes are made of ------------------------------------------------------------------------------------------------

pub fn button(id: &str, does: &str, name: &str, on: bool) -> String {
    format!(r#"<button class="wide" id="{id}" data-do="{does}"{}><span>{}</span></button>"#, if on { "" } else { " disabled" }, esc(name))
}
/// The one thing the box is for.
pub fn main_button(id: &str, does: &str, name: &str, on: bool) -> String {
    format!(r#"<button class="main" id="{id}" data-do="{does}"{}><span>{}</span></button>"#, if on { "" } else { " disabled" }, esc(name))
}
pub fn check(id: &str, does: &str, name: &str, on: bool, can: bool) -> String {
    format!(r#"<label class="check"><span>{}</span><span class="tick"><input type="checkbox" id="{id}" data-do="{does}"{}{}></span></label>"#, esc(name), if on { " checked" } else { "" }, if can { "" } else { " disabled" })
}
/// One of a few: (value, words).
pub fn seg(id: &str, label: &str, does: &str, items: &[(String, String)], now: &str) -> String {
    let mut o = format!(r#"<div class="seg" role="radiogroup" aria-label="{}">"#, esc(label));
    for (v, t) in items { let _ = write!(o, r#"<label><input type="radio" name="{id}" id="{id}-{v}" data-do="{does}:{v}"{}><span>{}</span></label>"#, if v == now { " checked" } else { "" }, esc(t)); }
    o + "</div>"
}
/// A list to choose from, by number.
pub fn select(id: &str, does: &str, label: &str, items: &[String], now: i64) -> String {
    let mut o = format!(r#"<label class="pick"><span>{}</span><select id="{id}" data-do="{does}">"#, esc(label));
    for (i, t) in items.iter().enumerate() { let _ = write!(o, r#"<option value="{i}"{}>{}</option>"#, if i as i64 == now { " selected" } else { "" }, esc(t)); }
    o + "</select></label>"
}
/// A field with a number and what it is counted in.
pub fn field(id: &str, does: &str, label: &str, value: &str, unit: &str) -> String {
    format!(r#"<label class="line-num"><span>{0}</span><span class="num"><input id="{id}" data-do="{does}" inputmode="{1}" value="{value}" aria-label="{0}" autocomplete="off"><small>{unit}</small></span></label>"#, esc(label), if unit == "in" { "text" } else { "decimal" })
}
/// A length the engine holds in mm, shown and typed in what the person measures in.
pub fn length(s: &State, id: &str, does: &str, label: &str, mm: f64) -> String {
    field(id, does, label, &shown(s, mm), s.unit().name())
}
pub fn shown(s: &State, mm: f64) -> String {
    let u = s.unit();
    units::short(mm, u, if u == Unit::Mm { 2 } else { 3 }).replace('-', "\u{2212}")
}
pub fn slider(id: &str, does: &str, label: &str, said: &str, (from, to, step): (f64, f64, f64), v: f64, can: bool) -> String {
    format!(r#"<label class="slide"><span>{0}<output id="{id}-text">{said}</output></span><input type="range" id="{id}" data-do="{does}" min="{from}" max="{to}" step="{step}" value="{v}" aria-label="{0}" aria-valuetext="{said}"{1}></label>"#, esc(label), if can { "" } else { " disabled" })
}
pub fn warning(text: &str) -> String {
    format!(r#"<p class="why">{} {}</p>"#, icon("info"), esc(&text.replace('\n', " ")))
}
pub fn t<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
pub fn f(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.)
}
pub fn b(v: &Value, k: &str) -> bool {
    v[k].as_bool().unwrap_or(false)
}
/// A list of words, or of things that have a name.
pub fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().map(|x| x.as_str().map_or_else(|| x["name"].as_str().unwrap_or("").to_string(), str::to_string)).collect()
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    //! What the tools share with the page: files from the person, files for the person, and where a press goes.
    use crate::page::*;
    use js_sys::{Array, Uint8Array};
    use serde_json::{Value, json};
    use std::future::Future;
    use wasm_bindgen::{JsCast, prelude::*};
    use web_sys::{File, HtmlInputElement};

    /// `data-do="x:tool:verb:rest"`; `done`: the person is finished with it (a slider let go, a field left), not still at it.
    pub fn act(what: &str, value: &str, done: bool) {
        let (tool, verb) = what.split_once(':').unwrap_or((what, ""));
        let (verb, rest) = verb.split_once(':').unwrap_or((verb, ""));
        match tool {
            "text" => crate::text::run::act(verb, rest, value, done),
            "svg" => crate::svg::run::act(verb, rest, value, done),
            "measure" => crate::measure::run::act(verb, rest, value),
            "combine" => crate::combine::run::act(verb, rest, value),
            "simplify" if verb == "use_count" => crate::simplify::run::way(rest == "true"),
            "simplify" => crate::simplify::run::act(verb, value, done),
            "groove" => crate::groove::run::act(verb, rest, value),
            "menu" => crate::part_menu::run::act(verb, rest, value),
            "plate" => crate::plate_box::run::act(verb, rest, value),
            "arrange" => crate::arrange_box::run::act(verb, value),
            "brim" => crate::brim::run::act(verb, value, done),
            "export" => crate::export::run::act(verb),
            "code" => crate::code::run::act(verb),
            "inside" => crate::inside::run::act(verb, value, done),
            "open" => crate::cut_open::run::act(verb, value, done),
            "taken" => crate::takeover::run::act(verb, rest, value, done),
            "texture" => crate::texture::run::act(verb, rest, value, done),
            "uv" => crate::uv::run::act(verb, rest),
            _ => {}
        }
    }
    /// What the box of an open tool shows.
    pub async fn info(tool: &str) -> Result<Option<Value>, String> {
        Ok(Some(match tool {
            "Text shape" => crate::text::run::with_faces(call("text.state", json!({})).await?).await?,
            "SVG" => call("svg.state", json!({})).await?,
            crate::texture::TOOL => crate::texture::run::info().await?,
            "Measure" | "Assemble" => crate::measure::run::info().await?,
            "Brim ears" => call("brim_ears.state", json!({})).await?,
            "Fuzzy skin painting" | "Ironing painting" => json!({"paint": call("paint.state", json!({})).await?}),
            "Mesh boolean" => call("boolean.state", json!({})).await?,
            "Simplify" => crate::simplify::run::info().await?,
            _ => return Ok(None),
        }))
    }
    /// Before the engine is told that a tool is open.
    pub async fn ready_for(tool: &str) -> Result<(), String> {
        if tool == "Text shape" { crate::text::run::fonts().await?; }
        if tool == crate::texture::TOOL { crate::texture::run::ready().await?; }
        Ok(())
    }
    /// A press on the picture while one of these tools is open. True: it was taken.
    pub fn tap(tool: &str, x: f64, y: f64) -> bool {
        if tool == "Brim ears" { crate::brim::run::tap(x, y, false); return true }
        let cmd = match tool { "Measure" | "Assemble" => "measure.tap", "Mesh boolean" => "boolean.tap", _ => return false };
        job("", async move { call(cmd, json!({"x": x, "y": y})).await?; tool_info().await?; render(); Ok(()) });
        true
    }

    /// Asks for files. Nothing happens when the person closes the question.
    pub fn choose<F: Future<Output = Result<(), String>> + 'static>(accept: &str, many: bool, busy: &'static str, then: impl FnOnce(Vec<File>) -> F + 'static) {
        let i: HtmlInputElement = doc().create_element("input").unwrap().unchecked_into();
        i.set_type("file");
        i.set_hidden(true);
        i.set_accept(accept);
        i.set_multiple(many);
        if let Some(old) = el("extra-file") { old.remove(); }
        i.set_id("extra-file");
        let _ = doc().body().unwrap().append_child(&i);
        let c = Closure::once_into_js(move |e: web_sys::Event| {
            let i: HtmlInputElement = e.target().unwrap().unchecked_into();
            let l: Vec<File> = i.files().map(|l| (0..l.length()).filter_map(|k| l.get(k)).collect()).unwrap_or_default();
            e.stop_propagation();   // it is not one of the page's own file fields
            i.remove();
            if !l.is_empty() { job(busy, then(l)); }
        });
        i.set_onchange(Some(c.unchecked_ref()));
        i.click();
    }
    pub fn file_name(f: &File) -> String {
        f.name().chars().map(|c| if c.is_alphanumeric() || " .-_()+,&".contains(c) { c } else { '_' }).collect()
    }
    /// Puts a file of the person where the engine can read it, and says where.
    pub async fn write(f: &File, folder: &str) -> Result<String, String> {
        let buf = wasm_bindgen_futures::JsFuture::from(f.array_buffer()).await.map_err(|_| format!("{} could not be read.", f.name()))?;
        let path = format!("/in/{folder}{}", file_name(f));
        ask(vec![("type", "write".into()), ("path", path.as_str().into()), ("data", buf.clone())], Some(buf)).await?;
        Ok(path)
    }
    /// Takes away what was put there, once the engine has read it: "Reload from disk" then asks for the file, instead of reading the old
    /// copy and calling it new.
    pub async fn forget(path: &str) {
        let _ = ask(vec![("type", "remove".into()), ("path", path.into())], None).await;
    }
    /// A file the engine wrote, taken out of it.
    pub async fn read(path: &str) -> Result<Vec<u8>, String> {
        Ok(Uint8Array::new(&ask(vec![("type", "read".into()), ("path", path.into()), ("remove", true.into())], None).await?).to_vec())
    }
    pub fn save(bytes: &[u8], name: &str) -> Result<(), String> {
        let a = Array::of1(&Uint8Array::from(bytes));
        download(&a.get(0), name)
    }
}
