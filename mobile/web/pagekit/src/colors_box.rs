//! "Colors" on the page: what is touched takes the color that is chosen. The engine cuts the part into sections (`core/src/Sections.cpp`), the words are
//! `lookkit/src/colors.rs`, as in the app.
use crate::{draw::icon, state::State, units::{self, Unit}, words::escape as esc};
use serde_json::{Value, json};
use std::fmt::Write;

/// the name of the tool (`State::tool`)
pub const TOOL: &str = "Colors";

#[derive(Clone, Debug)]
pub struct View {
    pub obj: usize,
    /// what the engine told of the sections, and of the cost
    pub cut: Value,
    pub costs: Value,
    pub busy: bool,
    pub angle: f64,
    /// the filament that the next touch gives, from 1
    pub slot: usize,
    /// "section", "height" or "part"
    pub way: String,
    pub listed: bool,
    /// only what looks up takes the color
    pub top: bool,
    pub picked: Vec<i64>,
    pub last: i64,
    pub from: f64,
    /// the word that the next touch lays into the surface, and how high it is in mm
    pub word: String,
    pub size: f64,
    pub steps: usize,
}
impl Default for View { fn default() -> Self { View { obj: 0, cut: Value::Null, costs: Value::Null, busy: false, angle: 30., slot: 2, way: "section".into(), listed: false, top: false, picked: vec![], last: -1, from: 0., word: String::new(), size: 10., steps: 0 } } }

fn t<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn list(v: &Value) -> &[Value] { v.as_array().map_or(&[], |l| l) }
impl State {
    fn words_of_colors(&self) -> Value {
        let c = &self.colors;
        crate::colors::ask(&json!({"cut": c.cut, "costs": c.costs, "slot": c.slot, "picked": c.picked, "last": c.last, "angle": c.angle, "printer": crate::feeding::slots(self), "unit": if self.unit() == Unit::Inch { "in" } else { "mm" }}))
    }
    /// how tall the part is, and a layer
    fn top_and_layer(&self) -> (f64, f64) {
        (self.parts().get(self.colors.obj).and_then(|p| p["size"][2].as_f64()).unwrap_or(1.), self.values["layer_height"]["v"].as_str().and_then(|v| v.parse::<f64>().ok()).filter(|v| *v > 0.).unwrap_or(0.2))
    }
    fn color_of(&self, slot: usize) -> String { self.slots().get(slot.wrapping_sub(1)).and_then(|f| f["color"].as_str().filter(|c| c.len() >= 7).map(|c| c[..7].to_string())).unwrap_or_else(|| "#888888".into()) }
}
/// black or white, whatever can be read on this color
fn ink(c: &str) -> &'static str { let n = |i: usize| u32::from_str_radix(c.get(i..i + 2).unwrap_or("88"), 16).unwrap_or(136); if n(1) * 299 + n(3) * 587 + n(5) * 114 > 140_000 { "#111" } else { "#fff" } }
fn square(s: &State, slot: usize, show: usize) -> String { let c = s.color_of(slot); format!(r#"<i class="sq" style="background:{c};color:{}">{}</i>"#, ink(&c), if show > 0 { show.to_string() } else { String::new() }) }
fn hint(h: &Value, id: &str) -> String { if h.is_null() { return String::new() } format!(r#"<div class="tip-of">{}<div><b>{}</b><small>{}</small><p><button id="colors-{id}" data-do="colors:hint:{}">{}</button></p></div></div>"#, icon("info"), esc(t(h, "title")), esc(t(h, "text")), esc(t(h, "do")), esc(t(h, "button"))) }

/// the row in "More for this part"
pub fn row(s: &State) -> String {
    if !crate::colors::SHOWN { return String::new() }
    let many = { let mut l: Vec<u64> = s.parts().iter().filter_map(|p| p["extruder"].as_u64()).map(|e| e.max(1)).collect(); l.sort_unstable(); l.dedup(); l.len() > 1 || s.parts().iter().any(|p| p["painted"] == true) };
    format!(r#"<div class="more-row" id="more-colors">{}<span><b>Colors</b><small>{}</small></span><button id="colors" data-do="colors:open">Color it</button></div>"#, icon("brush"), if many { "More than one color" } else { "One color. Touch a section or choose a height" })
}

/// the whole panel, in the place of the settings
pub fn panel(s: &State) -> String {
    let c = &s.colors; let w = s.words_of_colors();
    let mut o = format!(r#"<section class="head-of"><h2>Colors</h2><button class="quiet square" id="colors-undo" data-do="colors:undo" aria-label="One step back"{}>{}</button><button class="quiet" id="colors-done" data-do="colors:done">Done</button></section>"#, if c.steps > 0 { "" } else { " disabled" }, icon("undo"));
    let _ = write!(o, r#"<section class="chips-of" role="radiogroup" aria-label="Filament for the next touch">{}<button class="square" id="colors-add" data-do="slot-add" aria-label="One more filament">{}</button></section>"#,
        s.slots().iter().enumerate().map(|(i, f)| format!(r#"<label title="{}"><input type="radio" name="colors-slot" id="colors-slot-{1}" data-do="colors:slot:{1}"{2} aria-label="Filament {1}">{3}</label>"#, esc(f["label"].as_str().unwrap_or("")), i + 1, if i + 1 == c.slot { " checked" } else { "" }, square(s, i + 1, i + 1))).collect::<String>(), icon("plus"));
    if let Some(m) = w["missing"].as_str() { let _ = write!(o, r#"<p class="q missing-of" id="colors-missing">{}</p>"#, esc(m)); }
    if c.listed {
        let _ = write!(o, r#"<section class="count-of"><b>{}</b><button class="quiet" id="colors-alike" data-do="colors:alike"{}>All that look alike</button></section><div class="secs" role="group" aria-label="Sections">"#, t(&w, "count"), if c.picked.is_empty() { " disabled" } else { "" });
        let own = s.parts().get(c.obj).and_then(|p| p["extruder"].as_u64()).unwrap_or(1).max(1) as usize;
        for r in list(&w["rows"]) { let (n, slot) = (r["n"].as_i64().unwrap_or(0), r["slot"].as_i64().unwrap_or(0).max(0) as usize); let _ = write!(o, r#"<label class="sec"><input type="checkbox" id="sec-{n}" data-do="colors:pick:{n}"{}>{}<span><b>{}</b><small>{}</small></span><i class="box-of">{}</i></label>"#, if c.picked.contains(&n) { " checked" } else { "" }, square(s, if slot > 0 { slot } else { own }, slot), esc(t(r, "name")), esc(t(r, "note")), icon("check")); }
        let _ = write!(o, r#"</div><section class="two-of"><button class="wide" id="colors-back" data-do="colors:list">Back</button><button class="main" id="colors-go" data-do="colors:go"{}><span>{}</span></button></section>"#, if c.picked.is_empty() { " disabled" } else { "" }, t(&w, "go"));
        return o + &cost(&w)
    }
    let ways = [("section", "Section", "surface"), ("height", "Height", "layers"), ("letters", "Letters", "text"), ("part", "Whole part", "box")];
    let _ = write!(o, r#"<section><div class="seg ways-of" role="radiogroup" aria-label="What to color">{}</div>"#, ways.iter().filter(|w| w.0 != "letters" || crate::colors::LETTERS).map(|(id, name, ic)| format!(r#"<label><input type="radio" name="colors-way" id="colors-way-{id}" data-do="colors:way:{id}"{}><span>{}{name}</span></label>"#, if c.way == *id { " checked" } else { "" }, icon(ic))).collect::<String>());
    match c.way.as_str() {
        "height" => { let (top, step) = s.top_and_layer();
            let _ = write!(o, r#"<p class="q">Touch the part where the color begins, or move the slider. From there up all of it takes the color with the frame.</p><label class="slide"><span>From<b id="colors-from-said">{}</b></span><input type="range" id="colors-from" data-do="colors:from" min="0" max="{top:.3}" step="{step}" value="{:.3}"></label><button class="wide" id="colors-height" data-do="colors:height"{}>{}<span>Color from here up</span></button>"#, units::said(c.from, s.unit(), 1), c.from, if c.from > 0. { "" } else { " disabled" }, icon("layers")); }
        "letters" => { let _ = write!(o, r#"<p class="q">Type a word, then touch the part where it goes. It lies flush in the surface, in the color with the frame.</p><label class="typed"><span>Word</span><input type="text" id="colors-word" data-do="colors:word" maxlength="60" autocomplete="off" placeholder="A word or a number" value="{}"></label><label class="slide"><span>Size<b id="colors-size-said">{}</b></span><input type="range" id="colors-size" data-do="colors:size" min="5" max="50" step="1" value="{:.0}"></label>"#, esc(&c.word), units::said(c.size, s.unit(), 1), c.size); }
        "part" => { let _ = write!(o, r#"<p class="q">All of the part is printed with this filament. What you painted stays.</p><button class="wide" id="colors-part" data-do="colors:part">{}<span>Color the whole part</span></button>"#, icon("box")); }
        _ => {
            let _ = write!(o, r#"<p class="q">{}</p><label class="slide ends"><span>Edge angle<b id="colors-angle-said">{}</b></span><input type="range" id="colors-angle" data-do="colors:angle" min="5" max="80" step="1" value="{}"><small><i>soft edges too</i><i>sharp ones only</i></small></label><p class="q" id="colors-here">{}</p>{}{}"#,
                if c.busy && c.cut.is_null() { "Looking for the edges of the part." } else { "Touch the part. What lights up takes the color with the frame." }, t(&w, "angle"), c.angle, here(&w), if s.mode() == crate::state::Mode::Easy { String::new() } else { format!(r#"<label class="switch"><span><b>Only what looks up</b><small>The filament changes in the few layers below, not down the sides</small></span><input type="checkbox" role="switch" id="colors-top" data-do="colors:top"{}><i></i></label>"#, if c.top { " checked" } else { "" }) }, hint(&w["more"], "more"));
        }
    }
    let painted = list(&c.cut["list"]).iter().any(|x| x["slot"].as_i64().unwrap_or(0) != 0) || c.cut["words"].as_u64().unwrap_or(0) > 0;
    let _ = write!(o, r#"{}<div class="two-of"><button class="wide" id="colors-list" data-do="colors:list"{}>{}<span>Show all sections</span></button><button class="wide" id="colors-clear" data-do="colors:clear"{}>{}<span>Take the color off</span></button></div></section>"#, hint(&w["hint"], "hint"), if list(&w["rows"]).is_empty() { " disabled" } else { "" }, icon("faces"), if painted { "" } else { " disabled" }, icon("trash"));
    o + &cost(&w)
}
fn here(w: &Value) -> String { format!("{}{}", esc(t(w, "edges")), w["here"].as_str().map_or(String::new(), |h| format!("<br>{}", esc(h)))) }
fn cost(w: &Value) -> String {
    let (title, note) = (t(&w["cost"], "title"), t(&w["cost"], "note"));
    format!(r#"<section class="cost-of" aria-live="polite">{}<span><b>{}</b><small>{}</small></span>{}</section>"#, icon("coins"), esc(title), esc(note), if title.contains("change") && !title.starts_with("No") { r#"<button class="quiet" id="colors-old" data-do="purging:place">Old color</button>"# } else { "" })
}

#[cfg(target_arch = "wasm32")]
pub use on_page::*;
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::page::{call, job, refresh, render, with};

    /// One cut at a time: while the slider moves only the newest angle is asked for, as soon as the last one is there.
    fn find() {
        let go = with(|a| { let c = &mut a.s.colors; c.picked.clear(); c.last = -1; !std::mem::replace(&mut c.busy, true) }); if !go { return }
        wasm_bindgen_futures::spawn_local(async { loop {
            let (obj, angle) = with(|a| (a.s.colors.obj, a.s.colors.angle));
            if let Err(e) = call("colors.sections", json!({"obj": obj, "angle": angle})).await { with(|a| a.s.colors.busy = false); job("", async move { Err(e) }); return }
            if with(|a| { let c = &mut a.s.colors; let same = c.angle == angle && c.obj == obj; if same { c.busy = false } same }) { break }
        } render() });
    }
    /// a slider on its way: the panel stays as it is under the finger, only what is said about it changes
    pub fn slide(what: &str, value: &str) {
        if what == "word" { return with(|a| a.s.colors.word = value.into()) }
        let Ok(v) = value.parse::<f64>() else { return };
        if what == "size" { with(|a| { a.held = true; a.s.colors.size = v }); return said() }
        with(|a| { a.held = true; if what == "angle" { a.s.colors.angle = v } else { a.s.colors.from = v } });
        if what == "angle" { find() } else { show() } said();
    }
    /// while a height is chosen the part is seen as it would be
    fn show() {
        let q = with(|a| { let c = &a.s.colors; if c.way == "height" { json!({"from": c.from, "slot": c.slot}) } else { json!({}) } });
        wasm_bindgen_futures::spawn_local(async move { let _ = call("colors.show", q).await; });
    }
    fn said() {
        let (w, from, size) = with(|a| (a.s.words_of_colors(), units::said(a.s.colors.from, a.s.unit(), 1), units::said(a.s.colors.size, a.s.unit(), 1)));
        for (id, to) in [("colors-angle-said", esc(t(&w, "angle"))), ("colors-here", here(&w)), ("colors-from-said", esc(&from)), ("colors-size-said", esc(&size))] { if let Some(e) = crate::page::el(id) { e.set_inner_html(&to) } }
    }
    async fn count() -> Result<(), String> { let plate = with(|a| a.s.plate()); let v = call("colors.costs", json!({"plate": plate})).await?; with(|a| a.s.colors.costs = v); Ok(()) }
    fn did(v: Value) { with(|a| { if v["list"].is_array() { a.s.colors.cut = v } a.s.colors.steps += 1 }) }
    fn take(l: Vec<i64>) { job("Coloring", async move { let (slot, up) = with(|a| (a.s.colors.slot, a.s.colors.top)); did(call("colors.take", json!({"sections": l, "slot": slot, "up": up})).await?); refresh().await?; count().await }); }
    /// the engine has cut the part
    pub fn event(v: &Value) { with(|a| { let c = &mut a.s.colors; if v["obj"].as_u64() == Some(c.obj as u64) { c.cut = v.clone(); } }); if with(|a| a.held) { said() } else { render() } }

    /// the mouse over the part: what a click would color lights up. Not more often than the engine answers.
    pub fn over(x: f64, y: f64) {
        if !with(|a| { let c = &mut a.s.colors; let go = !c.busy && !c.listed && c.way == "section" && !a.looking; if go { a.looking = true } go }) { return }
        let slot = with(|a| a.s.colors.slot); wasm_bindgen_futures::spawn_local(async move { let _ = call("colors.at", json!({"x": x, "y": y, "slot": slot})).await; with(|a| a.looking = false); });
    }
    pub fn tap(x: f64, y: f64) {
        // for a height the finger says where it begins
        if with(|a| a.s.colors.way == "height") { return job("", async move {
            let v = call("colors.at", json!({"x": x, "y": y, "light": false})).await?;
            if let Some(z) = v["z"].as_f64() { with(|a| { let h = a.s.values["layer_height"]["v"].as_str().and_then(|v| v.parse::<f64>().ok()).filter(|v| *v > 0.).unwrap_or(0.2); a.s.colors.from = ((z / h).round() * h).max(0.); }); show(); render() } Ok(())
        }) }
        if with(|a| a.s.colors.way == "letters" && !a.s.colors.listed) { return job("Coloring", async move {
            let q = with(|a| { let c = &a.s.colors; json!({"text": c.word, "x": x, "y": y, "size": c.size, "slot": c.slot}) });
            let v = call("colors.letters", q).await?; if v.is_null() { return Ok(()) } did(v); refresh().await?; count().await
        }) }
        if with(|a| a.s.colors.busy || a.s.colors.way != "section") { return }
        job("", async move {
            let slot = with(|a| a.s.colors.slot); let v = call("colors.at", json!({"x": x, "y": y, "slot": slot, "light": false})).await?; let Some(n) = v["n"].as_i64() else { return Ok(()) };
            if with(|a| a.s.colors.listed) { act(&format!("pick:{n}")) } else { with(|a| a.s.colors.last = n); take(vec![n]) } Ok(())
        });
    }
    /// the finger moved on: it turns the view, and nothing is lit but what is chosen in the list
    pub fn away() { let (l, slot) = with(|a| (a.s.colors.picked.clone(), a.s.colors.slot)); wasm_bindgen_futures::spawn_local(async move { let _ = call("colors.lit", json!({"sections": l, "slot": slot})).await; }); }
    fn lit() { let (l, slot) = with(|a| (a.s.colors.picked.clone(), a.s.colors.slot)); job("", async move { call("colors.lit", json!({"sections": l, "slot": slot})).await.map(|_| ()) }); }

    pub fn act(what: &str) { done(what, "") }
    pub fn done(what: &str, value: &str) {
        let (verb, rest) = what.split_once(':').unwrap_or((what, "")); let n = rest.parse::<i64>().unwrap_or(-1);
        match verb {
            "open" => { with(|a| { let obj = a.s.meant(); let slots = a.s.slots().len(); a.s.colors = View { obj, slot: 2.min(slots + 1), ..View::default() }; a.s.tool = TOOL.into(); });
                job("", async { if with(|a| a.s.slots().len() < 2) { let c = crate::colors::ask(&json!({"have": with(|a| a.s.slots().iter().map(|s| s["color"].clone()).collect::<Vec<_>>())})); call("filaments.add", json!({})).await?;
                    call("presets.filament_color", json!({"slot": 1, "color": c["color"]})).await?; refresh().await?; } count().await }); find(); render(); if let Some(e) = crate::page::el("side") { e.set_scroll_top(0) } }
            "done" => { with(|a| a.s.tool.clear()); job("", async { call("colors.done", json!({})).await?; refresh().await }) }
            "slot" => { with(|a| a.s.colors.slot = n.max(1) as usize); if with(|a| a.s.colors.listed) { lit() } show(); render() }
            "top" => { with(|a| a.s.colors.top = value == "true"); render() }
            "way" => { with(|a| { a.s.colors.way = rest.into(); if rest == "height" && a.s.colors.from <= 0. { let (top, layer) = a.s.top_and_layer(); a.s.colors.from = (top / 2. / layer).round() * layer } }); show(); render() }
            "angle" => { let to = value.parse().unwrap_or(30.); if with(|a| { a.held = false; a.anew = true; std::mem::replace(&mut a.s.colors.angle, to) != to }) { find() } render() }
            "word" => with(|a| a.s.colors.word = value.into()),
            "size" => { with(|a| { a.held = false; a.anew = true; a.s.colors.size = value.parse().unwrap_or(10.); }); render() }
            "from" => { with(|a| { a.held = false; a.anew = true; a.s.colors.from = value.parse().unwrap_or(0.); }); render() }
            "list" => { with(|a| { let c = &mut a.s.colors; c.listed = !c.listed; c.picked.clear(); }); lit(); render() }
            "pick" => { with(|a| { let c = &mut a.s.colors; if let Some(i) = c.picked.iter().position(|p| *p == n) { c.picked.remove(i); } else { c.picked.push(n) } }); lit(); render() }
            "alike" => { let l = with(|a| a.s.colors.picked.clone()); job("", async move { for n in l { let v = call("colors.like", json!({"n": n, "what": "alike"})).await?; with(|a| for i in list(&v).iter().filter_map(Value::as_i64) { if !a.s.colors.picked.contains(&i) { a.s.colors.picked.push(i) } }); } lit(); Ok(()) }) }
            "go" => { let l = with(|a| std::mem::take(&mut a.s.colors.picked)); take(l) }
            "height" => { let q = with(|a| json!({"obj": a.s.colors.obj, "from": a.s.colors.from, "slot": a.s.colors.slot})); job("Coloring", async move { did(call("colors.height", q).await?); refresh().await?; count().await }) }
            "part" => { let q = with(|a| json!({"obj": a.s.colors.obj, "extruder": a.s.colors.slot})); job("Coloring", async move { call("object.extruder", q).await?; did(Value::Null); refresh().await?; count().await }); find() }
            "undo" => job("", async { let v = call("colors.again", json!({})).await?; with(|a| { let c = &mut a.s.colors; if v["list"].is_array() { c.cut = v } c.steps = c.steps.saturating_sub(1); c.last = -1; }); refresh().await?; count().await }),
            "clear" => job("", async { let v = call("colors.again", json!({"clear": true})).await?; with(|a| a.s.colors.last = -1); did(v); refresh().await?; count().await }),
            "hint" => { let w: Vec<String> = rest.split(':').map(str::to_string).collect(); let f = |i: usize| w.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.); let (a1, a2) = (f(1), f(2));
                if w[0] == "height" { let obj = with(|a| a.s.colors.obj); job("Coloring", async move { did(call("colors.height", json!({"obj": obj, "from": a1, "slot": a2 as i64, "instead": true})).await?); refresh().await?; count().await }) }
                else { let what = w[0].clone(); job("", async move { let v = call("colors.like", json!({"n": a1 as i64, "what": what})).await?; with(|a| a.s.colors.last = -1); take(list(&v).iter().filter_map(Value::as_i64).collect()); Ok(()) }) } }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;
    use crate::view::tests::sound;
    #[test]
    fn the_panel() {
        let mut s = sample(); s.tool = TOOL.into(); let h = panel(&s); sound(&h); assert!(h.contains("Edge angle") && h.contains("more than 30") && h.contains("colors:way:height") && h.contains("One color") && h.contains(r#"id="colors-list" data-do="colors:list" disabled"#));
        s.colors.cut = json!({"count": 2, "list": [{"n": 0, "kind": 0, "reach": [60., 31., 0.], "area": 1860., "alike": 1, "level": 0, "slot": 2}, {"n": 1, "kind": 1, "value": 5., "area": 410., "slot": 0}]}); s.colors.costs = json!({"changes": 96, "used": [1, 2], "purge": 8000., "density": 1.24, "load": 30., "flow": 12., "height": 3., "slot": 2}); s.colors.last = 0;
        let h = panel(&s); sound(&h); for t in ["1 more looks like it", "colors:hint:alike:0", "About 96 changes", "colors:hint:height:3.000:2", "Old color"] { assert!(h.contains(t), "{t}"); } s.colors.listed = true; s.colors.picked = vec![1]; let h = panel(&s); sound(&h); assert!(h.contains("2 sections") && h.contains("Tube, 10 mm") && h.contains("Color 1 section") && h.contains(r#"id="sec-1" data-do="colors:pick:1" checked"#));
        for w in ["height", "letters", "part"] { s.colors.listed = false; s.colors.way = w.into(); sound(&panel(&s)); } sound(&row(&s)); assert_eq!((ink("#F4C20D"), ink("#2F6DB5"), ink("x")), ("#111", "#fff", "#fff"));
    }
}
