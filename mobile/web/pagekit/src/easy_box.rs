//! What Easy has beside quality and strength on the page: what the part is for, whether everything fits, the fold, ready by, and the last choice taken
//! back. The rules and the words are `lookkit/src/purpose.rs`, `ready.rs`, `more.rs` and `by.rs`, the same as in the app.
use crate::{drawings::{Draw, Shown}, draw::{icon, picture}, state::{Dialog, Mode, State, Tab}, units::Unit, words::escape as esc};
use serde_json::{Value, json};
use std::fmt::Write;

/// One thing that was chosen in Easy. `then`: the settings before it; or, when the model was changed, how many steps the project had after it.
#[derive(Clone, Debug)]
pub struct Step { pub name: String, pub then: Option<Value>, pub preset: String, pub steps: u64 }

#[derive(Clone, Debug, Default)]
pub struct View {
    pub open: bool,
    /// what stood outside of the fold when it was opened: nothing moves under the finger while it is open
    pub outside: Vec<String>,
    /// on which sides the parts can lie (`look.ways`), for the check it was asked for
    pub ways: Value,
    /// where it pulls, in the part's own directions (ready.rs)
    pub pull: Value,
    /// what somebody left as it is
    pub left: Vec<String>,
    pub steps: Vec<Step>,
    /// the person's own steps while a guided example runs
    pub kept: Vec<Step>,
    /// the use that is looked at in the box, before it is taken
    pub pick: Option<String>,
    /// the time it has to be ready, in minutes of the day
    pub by: f64,
    pub by_on: bool,
    pub now: f64, pub h12: bool,
}

fn t<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn list(v: &Value) -> &[Value] { v.as_array().map_or(&[], |l| l) }

impl State {
    /// a setting of the print now ("v") or as the preset has it ("p")
    fn of_print(&self, key: &str, what: &str) -> String { match &self.strengths.values["print"][key][what] { Value::Array(l) => l.first().and_then(Value::as_str).unwrap_or("").into(), Value::String(t) => t.clone(), _ => String::new() } }
    /// the part that is meant when none is chosen: the first on the plate
    pub fn meant(&self) -> usize { (0..self.parts().len()).find(|i| self.chosen(*i)).or_else(|| self.check["parts"][0]["obj"].as_u64().map(|o| o as usize)).unwrap_or(0) }
    fn about_plate(&self, act: Value) -> Value {
        let hold = self.of_print("brim_type", "v");
        json!({"check": self.check, "ways": self.easy.ways, "supports": self.supports(), "hold": !hold.is_empty() && !["auto_brim", "no_brim"].contains(&hold.as_str()),
            "printer": crate::own_plate::name(self).map_or_else(|| crate::words::printer_name(self.presets["printer"]["name"].as_str().unwrap_or("")).0, str::to_string),
            "for": self.told()["for"], "part": self.strengths.values["part"], "filaments": list(&self.strengths.values["filaments"]).iter().map(|f| f["type"].clone()).collect::<Vec<_>>(), "owned": crate::stock_box::owned(self),
            "pull": self.easy.pull, "skip": self.easy.left, "found": self.found(), "unit": if self.unit() == Unit::Inch { "in" } else { "mm" }, "act": act})
    }
    /// What is wrong with the finished file, while the plate is as it was sliced; in the person's unit.
    fn found(&self) -> Value {
        if !self.sliced() { return Value::Null }
        let mut f = self.result["check"].clone();
        for t in f["troubles"].as_array_mut().into_iter().flatten() { t["text"] = crate::words::measured(t["text"].as_str().unwrap_or(""), self.unit()).into(); }
        f
    }
    pub fn ready(&self, act: Value) -> Value { crate::ready::ask(&self.about_plate(act)) }
    pub fn more(&self) -> Value {
        let told = self.told(); let obj = self.meant(); let mut parts: Vec<u64> = list(&self.check["parts"]).iter().filter_map(|p| p["obj"].as_u64()).collect(); parts.dedup();
        let by = list(&told["lines"]).iter().find(|l| l["key"] == "seam_position" && l["state"] == "on").map_or("", |l| t(l, "by")).to_string();
        let copies = list(&self.project["objects"][obj]["instances"]).iter().filter(|i| i["plate"].as_u64() == Some(self.plate() as u64)).count();
        crate::more::ask(&json!({"check": self.check, "supports": {"on": self.supports(), "usual": self.of_print("enable_support", "p") == "1"}, "hold": {"now": self.of_print("brim_type", "v"), "usual": self.of_print("brim_type", "p")},
            "seam": {"now": self.of_print("seam_position", "v"), "usual": self.of_print("seam_position", "p"), "by": by}, "extras": list(&told["extras_on"]).len(), "copies": copies, "parts": parts.len(), "obj": obj, "unit": if self.unit() == Unit::Inch { "in" } else { "mm" }}))
    }
    pub fn turn_fold(&mut self) { if !self.easy.open { self.easy.outside = list(&self.more()["out"]).iter().filter_map(Value::as_str).map(str::to_string).collect(); } self.easy.open = !self.easy.open; }
    pub fn copies(&self) -> usize { list(&self.project["objects"][self.meant()]["instances"]).iter().filter(|i| i["plate"].as_u64() == Some(self.plate() as u64)).count() }
    /// Before something is chosen in Easy: how it was, so that it can be taken back by its name.
    pub fn remember_step(&mut self, name: &str) {
        if self.mode() != Mode::Easy || !self.strengths.values["print"].is_object() || name.is_empty() { return }
        let step = Step { name: name.into(), then: Some(self.strengths.values.clone()), preset: self.prints["selected"].as_str().unwrap_or("").into(), steps: 0 };
        self.easy.steps.push(step); if self.easy.steps.len() > 20 { self.easy.steps.remove(0); }
    }
    /// A guided example begins: what the person chose before waits until it is over.
    pub fn steps_aside(&mut self) { self.easy.kept = std::mem::take(&mut self.easy.steps); }
    /// It is over. `stays`: with its part and its settings, so what was chosen in it can be taken back too.
    pub fn steps_again(&mut self, stays: bool) { let own = std::mem::take(&mut self.easy.kept); let its = std::mem::replace(&mut self.easy.steps, own); if stays { self.easy.steps.extend(its); } }
    fn taken(&self) -> u64 { self.project["taken"].as_u64().unwrap_or(0) }
    /// the newest that can still be taken back: a change of the model only when nothing came after it
    pub fn last_step(&self) -> Option<&Step> { self.easy.steps.iter().rev().find(|s| s.then.is_some() || s.steps == self.taken()) }
    /// "Ready by": what the tries of Compare (`state.tries`) say about the time
    pub fn by_answer(&self) -> Value {
        let rows: Vec<Value> = if self.easy.by_on { self.tries.rows.iter().filter(|r| t(r, "id").starts_with("quality:")).map(|r| json!({"id": r["id"], "name": r["name"], "state": r["state"], "percent": r["percent"], "minutes": r["facts"]["time"].as_f64().unwrap_or(0.) / 60.})).collect() } else { vec![] };
        crate::by::ask(&json!({"now": self.easy.now, "by": self.easy.by, "h12": self.easy.h12, "rows": rows}))
    }
}

/// "What is it for?", or what was answered, and for a load where it pulls
pub fn purpose(s: &State) -> String {
    let told = s.told(); let on = list(&told["uses"]).iter().find(|u| u["on"] == true);
    let mut o = match on {
        None => format!(r#"<button class="row use" id="use" data-do="easy-uses">{}<span><b>What is it for?</b><small>Picks strength, filament and way up for you</small></span>{}</button>"#, icon("crosshair"), icon("right")),
        Some(u) => format!(r#"<button class="row use on" id="use" data-do="easy-uses">{}<span><b>{}</b><small>{}</small></span><em>Change</em></button>"#, icon(t(u, "icon")), esc(t(u, "name")), esc(t(&told, "use_line"))),
    };
    if on.is_some_and(|u| u["id"] == "load") && !s.parts().is_empty() {
        let now = s.ready(Value::Null); let now = t(&now, "pulls");
        let _ = write!(o, r#"<div class="pulls"><b id="h-pull">Which way does it pull?</b><p class="q">A print is weakest where its layers are pulled apart.</p><div class="seg" role="radiogroup" aria-labelledby="h-pull">{}</div></div>"#,
            [("x", "Sideways"), ("y", "To the front"), ("z", "Up")].iter().map(|(id, name)| format!(r#"<label><input type="radio" name="pull" id="pull-{id}" data-do="easy-pull:{id}"{}><span>{name}</span></label>"#, if now == *id { " checked" } else { "" })).collect::<String>());
    }
    format!("<section>{o}</section>")
}

/// Everything fits, or what does not, with the buttons that put it right.
pub fn ready(s: &State) -> String {
    let r = s.ready(Value::Null); let title = t(&r, "title");
    // a guided example says itself what comes next: only what stops it is said beside it
    let items: Vec<&Value> = list(&r["items"]).iter().filter(|x| x["tone"] == "bad" || !crate::learn::holds_back(s)).collect();
    if title.is_empty() && items.is_empty() { return String::new() }
    let mut o = String::new();
    if !title.is_empty() { let _ = write!(o, r#"<div class="good">{}<div><b>{}</b><small>{}</small></div></div>"#, icon("good"), esc(title), esc(t(&r, "line"))); }
    for (i, x) in items.iter().enumerate() {
        let tone = t(x, "tone");
        let fixes: String = list(&x["fixes"]).iter().enumerate().map(|(k, f)| format!(r#"<button id="put-{i}-{k}" data-do="easy-fix:{}"{}>{}</button>"#, esc(t(f, "do")), if t(f, "do").starts_with("leave:") { r#" class="quiet""# } else { "" }, esc(t(f, "text")))).collect();
        let _ = write!(o, r#"<div class="{tone}" data-find="{}"{}>{}<div><b>{}</b><small>{}</small><p>{fixes}</p></div></div>"#, esc(t(x, "id")), if tone == "bad" { r#" role="alert""# } else { "" }, icon(match tone { "bad" => "bad", "warn" => "warn", _ => "info" }), esc(t(x, "title")), esc(t(x, "text")));
    }
    format!(r#"<section class="ready-of" aria-label="Does everything fit?">{o}</section>"#)
}

fn supports(s: &State, note: &str) -> String {
    format!(r#"<section><label class="switch"><span><b>Supports where needed</b><small>{}</small></span><input type="checkbox" role="switch" id="supports" data-do="supports"{}><i></i></label></section>"#, esc(if note.is_empty() { "Under what would print in the air" } else { note }), if s.supports() { " checked" } else { "" })
        + &format!("<section class=\"stand\">{}</section>", crate::strengths::ways(s)).replace("<section class=\"stand\"></section>", "")
}
fn hold(s: &State, note: &str) -> String {
    let now = s.of_print("brim_type", "v"); if now.is_empty() { return String::new() }
    let now = match now.as_str() { "auto_brim" => 1, "no_brim" => 0, _ => 2 };
    format!(r#"<section class="stand"><h2 id="h-hold">Hold on the plate <small>{}</small></h2><div class="cards" role="radiogroup" aria-labelledby="h-hold">{}</div></section>"#, esc(note),
        [(1, "auto", "Auto"), (0, "off", "Off"), (2, "on", "Always")].iter().map(|(i, id, name)| format!(r#"<label class="card"><input type="radio" name="hold" id="hold-{id}" data-do="easy-hold:{id}"{}>{}<span>{name}</span></label>"#, if now == *i { " checked" } else { "" }, picture(Draw::Brim, Shown { value: f64::from(*i), choice: i64::from(*i), ..Shown::default() }, 96., 50., false, "draw"))).collect::<String>())
}
fn line(id: &str, ic: &str, name: &str, note: &str, end: &str) -> String { format!(r#"<div class="more-row" id="more-{id}">{}<span><b>{name}</b><small>{}</small></span>{end}</div>"#, icon(ic), esc(note)) }

/// What most prints do not need, folded. What this part needs, or what is on, stands before the fold.
pub fn more(s: &State) -> String {
    let m = s.more(); let out: Vec<&str> = if s.guide.is_some() { vec![] } else if s.easy.open { s.easy.outside.iter().map(String::as_str).collect() } else { list(&m["out"]).iter().filter_map(Value::as_str).collect() };
    let part = |id: &str| match id { "extras" => crate::strengths::extras(s), "supports" => supports(s, t(&m, "supports")), _ => hold(s, t(&m, "hold")) };
    // a guided example leads to something in the fold: it is open then
    let open = s.easy.open || s.guide.is_some();
    let mut o: String = ["extras", "supports", "hold"].iter().filter(|i| out.contains(i)).map(|i| part(i)).collect();
    let _ = write!(o, r#"<section><button class="row fold more-of{}" id="more-part" data-do="easy-more" aria-expanded="{open}">{}<span><b>More for this part</b><small>{}</small></span>{}</button></section>"#, if m["marked"] == true && !open { " marked" } else { "" }, icon("plus"), esc(t(&m, "line")), icon(if open { "up" } else { "down" }));
    if !open { return o }
    if !s.parts().is_empty() {
        o += &crate::colors_box::row(s);
        let (n, fits) = (s.copies(), m["copies"]["fit"].as_u64().unwrap_or(0) as usize);
        let end = format!(r#"{}<span class="count"><button id="copies-less" data-do="easy-copies:-1" aria-label="One copy less"{}>{}</button><b>{n}</b><button id="copies-more" data-do="easy-copies:1" aria-label="One copy more">{}</button></span>"#, if fits > n { r#"<button class="quiet" id="copies-fill" data-do="easy-fill">Fill it</button>"# } else { "" }, if n > 1 { "" } else { " disabled" }, icon("minus"), icon("plus"));
        o += &line("copies", "copies", "Copies", t(&m["copies"], "note"), &end);
        o += &line("by", "timer", "Ready by", "Finds the finest quality that is done in time", r#"<button id="by" data-do="easy-by">Choose a time</button>"#);
    }
    if !s.of_print("seam_position", "v").is_empty() {
        let seg: String = list(&m["seam"]["options"]).iter().filter(|x| x["id"] != "paint").map(|x| format!(r#"<label><input type="radio" name="seam" id="seam-{0}" data-do="easy-seam:{0}"{1}><span>{2}</span></label>"#, t(x, "id"), if x["on"] == true { " checked" } else { "" }, t(x, "name"))).collect();
        o += &line("seam", "seam", "Seam", t(&m["seam"], "note"), &format!(r#"<div class="seg" role="radiogroup" aria-label="Seam">{seg}</div>"#));
    }
    o += &["extras", "supports", "hold"].iter().filter(|i| !out.contains(i)).map(|i| part(i)).collect::<String>();
    o + &format!(r#"<section><button class="row" id="wrong" data-do="doctor:open">{}<span><b>What went wrong?</b><small>A print failed? Say what it looks like</small></span>{}</button></section>"#, icon("bulb"), icon("right"))
}

/// the last thing that was chosen, and the way back
pub fn back(s: &State) -> String { s.last_step().map_or(String::new(), |x| format!(r#"<button class="quiet" id="easy-back" data-do="easy-back">{}<span>Back: {}</span></button>"#, icon("undo"), esc(&x.name))) }

/// The eight uses. What one of them would choose is said before it is taken.
pub fn uses(s: &State) -> String {
    let told = s.told(); let l = list(&told["uses"]); let now = l.iter().find(|u| u["on"] == true); let pick = s.easy.pick.as_deref(); let x = l.iter().find(|u| pick == u["id"].as_str());
    let cards: String = l.iter().map(|u| format!(r#"<label class="card"><input type="radio" name="use" id="use-{0}" data-do="easy-pick:{0}"{1}>{2}<span><b>{3}</b><small>{4}</small></span></label>"#, t(u, "id"), if pick == u["id"].as_str() { " checked" } else { "" }, icon(t(u, "icon")), t(u, "name"), t(u, "line"))).collect();
    let say = x.map_or_else(|| "Choose one, and the strength, the extras and the filament follow it. Everything can be changed afterwards.".to_string(), |x| format!("With this: {}. {}", t(x, "with"), t(x, "filament")));
    format!(r#"<div class="uses"><div class="use-cards" role="radiogroup" aria-label="What is it for?">{cards}</div><p class="hint{}">{}<span>{}</span></p></div><div class="answers">{}<button class="main" id="use-take" data-do="easy-take"{}><span>Take it</span></button></div>"#,
        if x.is_some_and(|x| x["poor"] == true) { " poor" } else { "" }, icon(if x.is_some_and(|x| x["poor"] == true) { "warn" } else { "info" }), esc(say.trim()),
        if now.is_some() { r#"<button id="use-none" data-do="easy-none"><span>None of these</span></button>"# } else { "" }, if x.is_some() && x.map(|x| &x["id"]) != now.map(|x| &x["id"]) { "" } else { " disabled" })
}

/// The time it has to be ready, and the finest quality that is.
pub fn by(s: &State) -> String {
    let r = s.by_answer(); let (e, running) = (&s.easy, s.easy.by_on && s.tries.running); let off = if running { " disabled" } else { "" };
    let mut o = format!(r#"<div class="by"><p class="q">When do you need it? Every quality is sliced, and the finest that is done in time is offered.</p><div class="count big"><button id="by-less" data-do="easy-by-at:-30" aria-label="Half an hour earlier"{off}>{}</button><b>{}</b><button id="by-more" data-do="easy-by-at:30" aria-label="Half an hour later"{off}>{}</button></div>"#, icon("minus"), crate::by::at(e.by, e.h12), icon("plus"));
    let rows = list(&r["rows"]);
    if rows.iter().any(|x| x["state"] != "waiting") {
        o += r#"<ul class="what">"#;
        for x in rows {
            let end = match t(x, "state") { "done" => format!("<small>done at {}</small>{}", t(x, "at"), if x["fits"] == true { icon("check") + r#"<span class="sr">In time</span>"# } else { icon("minus") + r#"<span class="sr">Too late</span>"# }), "slicing" => format!("<small>{} %</small>", x["percent"].as_f64().unwrap_or(0.) as i64), "error" => "<small>could not be sliced</small>".into(), _ => "<small>\u{2013}</small>".into() };
            let _ = write!(o, "<li><span><b>{}</b></span>{end}</li>", esc(t(x, "name")));
        }
        o += "</ul>";
    }
    if !t(&r, "say").is_empty() { let _ = write!(o, r#"<p class="say"><b>{}</b><small>{}</small></p>"#, esc(t(&r, "say")), t(&r, "note")); }
    if !s.tries.trouble.is_empty() && e.by_on { let _ = write!(o, r#"<p class="q">{}</p>"#, esc(&s.tries.trouble)); }
    o += r#"</div><div class="answers">"#;
    if running { o += r#"<button id="by-stop" data-do="easy-by-stop"><span>Stop</span></button>"#; } else if t(&r, "take").is_empty() { o += r#"<button class="main" id="by-go" data-do="easy-by-go"><span>Find it</span></button>"#; }
    if !t(&r, "take").is_empty() { let _ = write!(o, r#"<button class="main" id="by-take" data-do="easy-by-take"><span>Take {}</span></button>"#, esc(t(&r, "name"))); }
    o + "</div>"
}

/// what of Easy the search in the other modes found
pub fn found(s: &State) -> String {
    let l = if s.search.trim().is_empty() || s.scope.is_some() { Value::Null } else { crate::more::search(&json!({"q": s.search, "colors": crate::purging::matters(s)})) }; if list(&l).is_empty() { return String::new() }
    format!(r#"<section class="in-easy" aria-label="In Easy"><h3>In Easy</h3>{}</section>"#, list(&l).iter().map(|x| format!(r#"<button class="row" id="easy-go-{0}" data-do="easy-go:{1}"><span><b>{2}</b><small>{3}</small></span>{4}</button>"#, t(x, "do").replace(':', "-"), t(x, "do"), t(x, "name"), t(x, "note"), icon("go"))).collect::<String>())
}

/// what of it the box over the picture says already is not said a second time there
pub fn instead_of_notes(s: &State) -> bool { s.mode() == Mode::Easy && s.tab == Tab::Prepare && s.strengths.values["print"].is_object() }
pub fn is_by(d: &Option<Dialog>) -> bool { matches!(d, Some(Dialog::ReadyBy)) }

#[cfg(target_arch = "wasm32")]
pub use on_page::*;
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::page::{call, dialog, job, put, refresh, render, say, with};

    /// the plate was looked at again: for what is in the way the engine is asked how else the parts could lie
    pub async fn checked() -> Result<(), String> {
        let need = with(|a| { a.s.easy.ways = Value::Null; if a.s.mode() == Mode::Easy { a.s.ready(Value::Null)["need"].clone() } else { Value::Null } });
        if need.as_array().is_some_and(|l| !l.is_empty()) { let w = call("look.ways", json!({"objs": need})).await?; with(|a| a.s.easy.ways = w); }
        Ok(())
    }
    /// a change of the model: one step back by its name
    fn model(name: &'static str, what: &str, order: Vec<(&'static str, Value)>) {
        job(what, async move {
            let mut last = Value::Null; for (cmd, q) in order { last = call(cmd, q).await?; }
            refresh().await?; with(|a| { let steps = a.s.project["taken"].as_u64().unwrap_or(0); a.s.easy.steps.push(Step { name: name.into(), then: None, preset: String::new(), steps }); });
            if let Some(n) = last["pins"].as_u64() { say(match n { 0 => "Cut in two. There was no room for pins: glue the halves.", 1 => "Cut in two, with a pin that holds the halves together.", _ => "Cut in two, with 2 pins that hold the halves together." }); }
            Ok(())
        });
    }
    fn only(obj: usize) -> Value { json!({"items": [{"obj": obj, "inst": -1, "vol": -1}], "add": false}) }
    /// a setting of the print that Easy has a button for
    fn set(name: &str, key: &'static str, to: &'static str) { let n = name.to_string(); job("", async move { with(|a| a.s.remember_step(&n)); put("print", key, to).await?; refresh().await }); }
    fn back() {
        let Some((name, then, preset)) = with(|a| { let x = a.s.last_step().cloned()?; while let Some(y) = a.s.easy.steps.pop() { if y.then.is_some() == x.then.is_some() && y.steps == x.steps && y.name == x.name { break } } Some((x.name, x.then, x.preset)) }) else { return };
        job("Taking it back", async move {
            let _ = name;
            match then {
                None => { call("project.undo", json!({})).await?; }
                Some(v) => { if !preset.is_empty() && with(|a| a.s.prints["selected"] != preset.as_str()) { crate::strengths::select(json!({"type": "print", "name": preset})).await?; } crate::strengths::back(&v).await?; }
            }
            refresh().await
        });
    }
    fn clock() { let d = js_sys::Date::new_0(); let h12 = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &{ let o = js_sys::Object::new(); let _ = js_sys::Reflect::set(&o, &"hour".into(), &"numeric".into()); o }).resolved_options(); let h12 = js_sys::Reflect::get(&h12, &"hour12".into()).ok().and_then(|v| v.as_bool()).unwrap_or(false); with(|a| { a.s.easy.now = f64::from(d.get_hours() * 60 + d.get_minutes()); a.s.easy.h12 = h12; }); }

    pub fn act(verb: &str, rest: &str) {
        let obj = with(|a| a.s.meant());
        match verb {
            "easy-uses" => { with(|a| a.s.easy.pick = a.s.told()["for"].as_str().filter(|t| !t.is_empty()).map(str::to_string)); dialog(Some(Dialog::WhatFor)) }
            "easy-pick" => { with(|a| a.s.easy.pick = Some(rest.into())); render() }
            "easy-take" => if let Some(id) = with(|a| a.s.easy.pick.take()) { dialog(None); crate::strengths::press(json!({"for": id}), false) },
            "easy-none" => { dialog(None); crate::strengths::press(json!({"for": ""}), false) }
            "easy-pull" => { with(|a| { let r = a.s.ready(json!({"pull": rest, "obj": obj})); a.s.easy.pull = r["pull"].clone(); a.s.easy.left.retain(|l| !l.starts_with("pull:")); }); job("", async { checked().await }) }
            "easy-go" => {
                // these are in every mode
                if let Some(what) = rest.strip_prefix("colors:") { with(|a| a.s.search.clear()); render(); return crate::purging::act(if what == "place" { "place" } else { "open" }, "") }
                let (to, which) = rest.split_once(':').unwrap_or((rest, "")); with(|a| { a.s.choice.mode = "easy".into(); a.s.search.clear(); if !a.s.easy.open && ["copies", "seam", "supports", "hold", "extra"].contains(&to) { a.s.turn_fold() } });
                crate::page::remember(); match to { "for" => { act("easy-uses", ""); if !which.is_empty() { act("easy-pick", which) } } "by" => act("easy-by", ""), "wrong" => crate::doctor_box::act("open"), _ => render() }
            }
            "easy-more" => { with(|a| a.s.turn_fold()); render() }
            "easy-back" => back(),
            "easy-copies" => { let n: i64 = rest.parse().unwrap_or(0); model("Copies", "Copying", vec![("selection.set", only(obj)), ("objects.instances", json!({"delta": n}))]) }
            "easy-fill" => model("Fill the plate", "Filling the plate", vec![("selection.set", only(obj)), ("fill_bed", json!({}))]),
            "easy-seam" => set("Seam", "seam_position", if rest == "aligned" { "aligned" } else { "aligned_back" }),
            "easy-hold" => set("Hold on the plate", "brim_type", match rest { "auto" => "auto_brim", "off" => "no_brim", _ => "outer_only" }),
            "easy-by" => { clock(); with(|a| { let e = &mut a.s.easy; if e.by <= 0. { e.by = ((e.now + 269.) / 30.).floor() * 30. % 1440.; } e.by_on = false; }); dialog(Some(Dialog::ReadyBy)) }
            "easy-by-at" => { with(|a| a.s.easy.by = (a.s.easy.by + rest.parse::<f64>().unwrap_or(0.)).rem_euclid(1440.)); render() }
            "easy-by-go" => { clock(); with(|a| a.s.easy.by_on = true); crate::compare_box::find() }
            "easy-by-stop" => crate::compare_box::act("stop"),
            "easy-by-take" => { let i = with(|a| { let id = a.s.by_answer()["take"].clone(); a.s.remember_step("Ready by"); a.s.tries.rows.iter().position(|r| r["id"] == id) }); if let Some(i) = i { crate::compare_box::act(&format!("use:{i}")) } }
            "easy-fix" => fix(rest),
            _ => {}
        }
    }
    fn fix(id: &str) {
        let w: Vec<&str> = id.splitn(3, ':').collect(); let n = |i: usize| w.get(i).and_then(|t| t.parse::<usize>().ok()).unwrap_or(0); let plate = with(|a| a.s.plate());
        match w[0] {
            "leave" => { let what = id["leave:".len()..].to_string(); with(|a| a.s.easy.left.push(what)); render() }
            "lay" => { let to: Vec<f64> = w.get(2).unwrap_or(&"").split(',').filter_map(|v| v.parse().ok()).collect(); model("Turn it", "Turning it", vec![("look.lay", json!({"obj": n(1), "to": to}))]) }
            "halve" => model("Cut in two", "Cutting it in two", vec![("look.halve", json!({"obj": n(1)}))]),
            "fit" => model("Make it fit", "Changing the size", vec![("selection.set", only(n(1))), ("object.scale_to_fit", json!({}))]),
            "shrink" => model("Make it smaller", "Changing the size", vec![("look.scale", json!({"obj": n(1), "percent": w.get(2).and_then(|v| v.parse::<f64>().ok()).unwrap_or(100.)}))]),
            "filament" => if n(1) == 0 { dialog(Some(Dialog::Material(with(|a| a.s.strengths.values["part"].as_u64().unwrap_or(1).max(1) as usize - 1)))) } else { model("Filament", "Changing the filament", vec![("look.filament", json!({"plate": plate, "slot": n(1)}))]) },
            "spool" => crate::stock_box::hang_here(w.get(1).unwrap_or(&""), with(|a| a.s.strengths.values["part"].as_u64().unwrap_or(1).max(1) as usize)),
            "hold" => set("Hold on the plate", "brim_type", "outer_only"),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;
    use crate::view::tests::sound;
    fn with(choice: &str, part: Value) -> State {
        let mut s = sample(); let one = |v: &str| json!({"v": v, "p": v});
        s.strengths.values = json!({"choice": choice, "own": 0, "part": 1, "print": {"wall_loops": one("2"), "sparse_infill_density": one("15%"), "sparse_infill_pattern": one("grid"), "layer_height": one("0.2"), "brim_type": one("auto_brim"), "seam_position": one("aligned"), "enable_support": one("0")}, "filaments": [{"name": "Generic PLA", "type": "PLA", "values": {}}]});
        let mut p = json!({"obj": 0, "inst": 0, "name": "Hanger <b>", "foot": 400., "hangs": 0., "from": 0., "height": 80., "size": [30., 65., 80.], "outside": false, "open": 0, "turn": [1., 0., 0., 0., 1., 0., 0., 0., 1.]}); for (k, v) in part.as_object().unwrap() { p[k] = v.clone(); }
        s.check = json!({"parts": [p], "height": 250., "bed": [0., 0., 220., 220.]}); s
    }
    #[test]
    fn the_uses() {
        let mut s = with("", json!({})); let h = purpose(&s); sound(&h); assert!(h.contains("What is it for?") && !h.contains("Which way"));
        let h = uses(&s); sound(&h); assert_eq!(h.matches("name=\"use\"").count(), 8); assert!(h.contains("Just a test") && h.contains(r#"id="use-take" data-do="easy-take" disabled"#) && !h.contains("use-none"));
        s.easy.pick = Some("outdoors".into()); let h = uses(&s); sound(&h); assert!(h.contains("With this: Strong, 4 walls. PLA is a poor choice for it.") && h.contains(r#"data-do="easy-take">"#));
        s.strengths.values["choice"] = json!("strong+forload"); let h = purpose(&s); sound(&h); assert!(h.contains("Carries a load") && h.contains("Which way does it pull?") && h.contains("easy-pull:z"));
    }
    #[test]
    fn the_box() {
        let h = ready(&with("", json!({}))); sound(&h); assert!(h.contains("Everything fits") && h.contains("Flat on the plate, nothing hangs, closed model"));
        let mut s = with("strong+foroutdoors", json!({"hangs": 1700., "from": 75.})); s.easy.ways = json!({"parts": [{"obj": 0, "ways": [{"to": [1., 0., 0.], "foot": 700., "hangs": 0., "height": 30.}]}]}); let h = ready(&s); sound(&h);
        for t in ["Part of it hangs in the air", "easy-fix:supports:on", "easy-fix:lay:0:1.00000,0.00000,0.00000", "Lay it on its side", "PLA is a poor choice outdoors", "easy-fix:leave:filament"] { assert!(h.contains(t), "{t}: {h}"); }
        assert!(ready(&State::default()).is_empty());
    }
    #[test]
    fn the_fold() {
        let mut s = with("", json!({})); let h = more(&s); sound(&h); assert!(h.contains(r#"id="more-part" data-do="easy-more" aria-expanded="false""#) && h.contains("opies, a time to be ready, seam") && !h.contains("id=\"supports\""));
        s.turn_fold(); let h = more(&s); sound(&h); for t in ["id=\"supports\"", "id=\"hold-auto\" data-do=\"easy-hold:auto\" checked", "extra:smooth", "easy-seam:aligned_back", "What went wrong?", "easy-by"] { assert!(h.contains(t), "{t}"); }
        // turned on in there it stays in there, until the fold is closed
        s.strengths.values["choice"] = json!("standard+fit"); let h = more(&s); assert!(h.find("extra:fit").unwrap() > h.find("more-part").unwrap()); s.turn_fold(); let h = more(&s); assert!(h.find("extra:fit").unwrap() < h.find("more-part").unwrap() && !h.contains("id=\"supports\""));
        // what the part needs is before the fold
        let s = with("", json!({"hangs": 1700., "from": 75.})); let h = more(&s); assert!(h.find("id=\"supports\"").unwrap() < h.find("more-part").unwrap());
    }
    #[test]
    fn the_search_leads_to_easy() {
        let mut s = with("", json!({})); s.choice.mode = "pro".into(); assert!(found(&s).is_empty()); s.search = "outdoors".into(); let h = found(&s); sound(&h); assert!(h.contains("easy-go:for:outdoors"));
    }
    #[test]
    fn back_by_its_name() {
        let mut s = with("", json!({})); assert!(back(&s).is_empty()); s.remember_step("Outdoors"); assert!(back(&s).contains("Back: Outdoors"));
        // an example in between names its own, and after it the person's own is there again
        s.steps_aside(); assert!(back(&s).is_empty()); s.remember_step("Supports"); assert!(back(&s).contains("Back: Supports")); s.steps_again(false); assert!(back(&s).contains("Back: Outdoors")); assert_eq!(s.easy.steps.len(), 1);
        s.steps_aside(); s.remember_step("Supports"); s.steps_again(true); assert!(back(&s).contains("Back: Supports")); assert_eq!(s.easy.steps.len(), 2); s.easy.steps.pop();
        s.project["taken"] = json!(7); s.easy.steps.push(Step { name: "Turn it".into(), then: None, preset: String::new(), steps: 7 }); assert!(back(&s).contains("Back: Turn it"));
        // the model was changed in another way after that: Undo is for that, not this
        s.project["taken"] = json!(8); assert!(back(&s).contains("Back: Outdoors")); s.choice.mode = "pro".into(); s.remember_step("Seam"); assert_eq!(s.easy.steps.len(), 2);
    }
    #[test]
    fn a_time_to_be_ready() {
        let mut s = with("", json!({})); s.easy.now = 840.; s.easy.by = 1080.; let h = by(&s); sound(&h); assert!(h.contains("18:00") && h.contains("easy-by-go") && !h.contains("easy-by-take"));
        s.easy.by_on = true; s.tries.rows = vec![json!({"id": "quality:fine", "name": "Fine", "state": "done", "facts": {"time": 24000.}}), json!({"id": "quality:standard", "name": "Standard", "state": "done", "facts": {"time": 12000.}})];
        let h = by(&s); sound(&h); assert!(h.contains("Standard is the finest that is done by 18:00: at 17:20.") && h.contains("Take Standard") && h.contains("In time") && h.contains("Too late"));
    }
}
