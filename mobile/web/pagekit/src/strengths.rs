//! The strengths and extras on the page: cards in Easy, one line that opens in Intermediate. What they are, every word and every number is
//! `lookkit/src/easy.rs`, the same as in the app; the engine keeps the choice with the project (core/src/Strength.cpp).
use crate::{draw::{icon, picture}, drawings::{Draw, Shown}, state::{Mode, State}, words::escape as esc};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt::Write};

#[derive(Clone, Debug, Default)]
pub struct View {
    /// what the engine says: `strength.values`
    pub values: Value,
    pub open: bool,
    /// a number that was typed and is none: which line, and why
    pub wrong: Option<(usize, String)>,
    /// time and grams of this plate with each strength it was sliced with; any other change ends them
    pub known: BTreeMap<String, (f64, f64)>,
    pub known_for: String,
}

impl State {
    fn question(&self, act: Value) -> Value {
        let values = |home: &str| -> Value { Value::Object(self.values.as_object().into_iter().flatten().filter(|(k, _)| *k != "#").filter(|(_, v)| v["home"].as_str().unwrap_or("print") == home).map(|(k, v)| (k.clone(), v.clone())).collect()) };
        // before the engine has answered: what is known of the preset anyway
        let mut state = if self.strengths.values.is_object() { self.strengths.values.clone() } else { json!({"print": values("print"), "filaments": [{"name": "", "values": values("filament")}]}) };
        // a material that has a value of its own for one of them says so with the engine's values
        for (k, v) in state["print"].as_object_mut().into_iter().flatten() { if let Some(t) = self.values[k.as_str()]["own"].as_str() { v["own"] = json!(t); } }
        let facts: BTreeMap<&String, Value> = if self.strengths.known_for == self.plate_now() { self.strengths.known.iter().map(|(k, v)| (k, json!({"time": v.0, "grams": v.1}))).collect() } else { BTreeMap::new() };
        json!({"choice": state["choice"], "state": state, "tag": self.costs.tag, "facts": facts, "act": act})
    }
    /// the cards, extras, lines and sentences
    pub fn told(&self) -> Value { crate::easy::profile(&self.question(Value::Null)) }
    /// what the engine gets when somebody chooses something
    pub fn acted(&self, act: Value) -> Value { crate::easy::profile(&self.question(act)) }
    /// which strength is on; none: it is none of the five
    pub fn strength(&self) -> Option<String> { self.told()["strength"].as_str().filter(|t| !t.is_empty()).map(str::to_string) }
    /// the settings that have their value from the choice now
    pub fn of_strength(&self) -> Vec<String> { self.told()["lines"].as_array().into_iter().flatten().filter(|l| l["state"] == "on").filter_map(|l| l["key"].as_str().map(str::to_string)).collect() }
    /// what lies on the plate, and which extras are on: time and grams stand for that only
    pub fn plate_now(&self) -> String {
        let parts: Vec<Value> = self.parts().iter().map(|p| json!([p["name"], p["facets"], p["size"], p["extruder"], p["settings"], p["instances"]])).collect();
        format!("{} {} {}", self.plate(), self.strengths.values["choice"].as_str().and_then(|t| t.split_once('+')).map_or(String::new(), |t| t.1.split('+').filter(|w| !w.starts_with("for")).collect::<Vec<_>>().join("+")), Value::from(parts))
    }
    /// The plate was sliced with this strength; Compare tells it too.
    pub fn sliced_with(&mut self, id: &str, facts: &Value) {
        let (time, grams) = (facts["time"].as_f64().unwrap_or(0.), facts["filaments"].as_array().into_iter().flatten().filter_map(|f| f["grams"].as_f64()).sum());
        if time <= 0. { return }
        let now = self.plate_now();
        if self.strengths.known_for != now { self.strengths.known.clear(); self.strengths.known_for = now; }
        self.strengths.known.insert(id.into(), (time, grams));
    }
}

fn text(v: &Value) -> String { esc(v.as_str().unwrap_or("")) }
fn list(v: &Value) -> &[Value] { v.as_array().map_or(&[], |l| l) }
fn drawing(c: &Value, w: f64, h: f64) -> String {
    crate::draw::piece(Draw::Strength, Shown { value: c["walls"].as_f64().unwrap_or(0.), choice: c["pattern"].as_i64().unwrap_or(0), second: c["infill"].as_f64().unwrap_or(0.), text: &format!("{} %", c["infill"].as_f64().unwrap_or(0.)), ..Shown::default() }, w, h, "draw")
}
fn extra_drawing(i: usize) -> String { picture(Draw::Extra, Shown { choice: i as i64, ..Shown::default() }, 52., 40., false, "draw") }
/// the drawings have the order of all extras, also when one is not offered
fn place(id: &str) -> usize { crate::easy::EXTRAS.iter().position(|e| e.0 == id).unwrap_or(0) }
fn notes(t: &Value, at: &str) -> String { list(&t["notes"]).iter().filter(|n| n["at"] == at).map(|n| format!(r#"<p class="hint">{}<span>{}</span></p>"#, icon("info"), text(&n["text"]))).collect() }
fn with_unit(v: &str, unit: &str) -> String { if unit.is_empty() || v.parse::<f64>().is_err() { esc(v) } else { format!("{}<small> {}</small>", esc(v), esc(unit)) } }

/// Easy: five cards and Compare.
pub fn easy(s: &State) -> String {
    let t = s.told(); let off = text(&t["strengths_off"]); let dis = if off.is_empty() { "" } else { " disabled" };
    let mut cards = String::new();
    for c in list(&t["cards"]) {
        let id = text(&c["id"]);
        let _ = write!(cards, r#"<label class="card"><input type="radio" name="strength" id="strength-{id}" data-do="strength:{id}"{}{dis}>{}<b>{}</b><span>{}</span>{}</label>"#, if c["on"] == true { " checked" } else { "" }, drawing(c, 88., 76.), text(&c["name"]), text(&c["line"]), if c["known"] == "" { String::new() } else { format!(r#"<span class="known">{}</span>"#, text(&c["known"])) });
    }
    // the sixth place: what each of the five would take on this plate
    let all = format!(r#"<button class="all" id="strength-compare" data-do="compare:strengths"{}>{}<b>Compare</b><span>Time, weight and cost</span></button>"#, if off.is_empty() && !s.parts().is_empty() { "" } else { " disabled" }, icon("compare"));
    let now = if t["own"].is_null() && t["strength"] == "" && off.is_empty() && t["lines"].is_array() && s.values["wall_loops"].is_object() { format!(r#"<p class="q">Now: {}</p>"#, text(&t["title"])) } else { String::new() };
    let o = format!(r#"<section class="stand"><h2 id="h-strength">Strength <small>What it has to withstand</small>{}</h2>{}<div class="cards five" role="radiogroup" aria-labelledby="h-strength">{cards}{all}</div>{now}{}{}</section>"#,
        if t["changed"] == true && t["strength"] != "" { format!(r#"<i class="tag">{}</i>"#, text(&t["name"])) } else { String::new() }, if off.is_empty() { String::new() } else { format!(r#"<p class="hint">{}<span>{off}</span></p>"#, icon("info")) }, notes(&t, "strength"), own(&t));
    o
}
/// Parts that bring their own walls and infill (own.rs): the strengths say nothing about them until one is chosen.
fn own(t: &Value) -> String {
    let x = &t["own"]; if x.is_null() { return String::new() }
    format!(r#"<p class="hint" id="strength-own">{}<span>{}</span></p>{}"#, icon("info"), text(&x["text"]), x["button"].as_str().map_or(String::new(), |b| format!(r#"<button class="wide" id="strength-too" data-do="strength:{}">{}</button>"#, text(&x["strength"]), esc(b))))
}

/// Easy: the extras, and what all of it changes.
pub fn extras(s: &State) -> String {
    let t = s.told(); let mut o = String::new();
    let mut extras = String::new();
    for x in list(&t["extras"]) {
        let (id, off) = (text(&x["id"]), text(&x["off"]));
        let line = if !off.is_empty() { off.clone() } else if x["on"] == true && x["note"] != "" { text(&x["note"]) } else { text(&x["line"]) };
        let _ = write!(extras, r#"<label class="card extra"><input type="checkbox" id="extra-{id}" data-do="extra:{id}"{}{}>{}<span><b>{}</b><small>{line}</small></span><i class="box-of">{}</i></label>"#, if x["on"] == true { " checked" } else { "" }, if off.is_empty() { "" } else { " disabled" }, extra_drawing(place(&id)), text(&x["name"]), icon("check"));
    }
    let _ = write!(o, r#"<section class="stand"><h2 id="h-extras">Extras <small>As many as you need</small></h2><div class="extras" role="group" aria-labelledby="h-extras">{extras}</div>{}</section>"#, notes(&t, "extras"));
    o
}
/// Easy: every setting that comes from the strength and the extras, folded.
pub fn what_changes(s: &State) -> String {
    let t = s.told(); let mut o = String::new();
    if !list(&t["lines"]).is_empty() {
        let count = if t["count"] == "" { "Nothing: all of it is switched off".into() } else { text(&t["count"]) };
        let _ = write!(o, r#"<button class="row fold" id="what-changes" data-do="strengths-open" aria-expanded="{}"><span><b>What changes</b><small>{count}</small></span>{}</button>"#, s.strengths.open, icon(if s.strengths.open { "up" } else { "down" }));
        if s.strengths.open { o += r#"<ul class="what">"#; for l in list(&t["lines"]) { o += &read_line(l); } let _ = write!(o, "</ul>{}", notes(&t, "lines")); }
    }
    if o.is_empty() { o } else { format!(r#"<section class="stand">{o}</section>"#) }
}
fn read_line(l: &Value) -> String {
    let (by, unit) = (text(&l["by"]), l["unit"].as_str().unwrap_or("")); let v = |k: &str| with_unit(l[k].as_str().unwrap_or(""), unit);
    let from = match l["state"].as_str() { Some("on") => format!("From {by}"), Some("off") => format!("{by} is switched off here"), _ => format!("Set by hand, {by} has {}", v("to")) };
    let own = if l["own"] == "" { String::new() } else { format!(r#"<small class="own-of">{}</small>"#, text(&l["own"])) };
    format!(r#"<li><span><b>{}</b><small>{from}</small>{own}</span>{}</li>"#, text(&l["name"]), if l["state"] == "off" { format!(r#"<span class="was">{}</span>"#, v("was")) } else { format!(r#"<span class="was">{}</span>{}<b class="new">{}</b>"#, v("was"), icon("go"), v("now")) })
}

/// How supports come off: below the switch for them in Easy, above their settings in Intermediate. Nothing without supports.
pub fn ways(s: &State) -> String {
    let t = s.told(); let l = list(&t["come"]); if l.is_empty() { return String::new() }
    let mut o = format!(r#"<div class="ways"><h3 id="h-come">How supports come off{}</h3><div class="cards{}" role="radiogroup" aria-labelledby="h-come">"#, if t["come_changed"] == true { r#"<i class="tag">changed</i>"# } else { "" }, if l.len() > 3 { " two" } else { "" });
    for x in l {
        let id = x["id"].as_str().unwrap_or("");
        let (what, shown) = match id { "easy" => (Draw::Tips, Shown { choice: 1, ..Shown::default() }), "balanced" => (Draw::Tips, Shown::default()), "smooth" => (Draw::SupportFace, Shown { value: 3., ..Shown::default() }), _ => (Draw::SupportGap, Shown::default()) };
        let _ = write!(o, r#"<label class="card"><input type="radio" name="come" id="come-{id}" data-do="come:{id}"{}>{}<b>{}</b></label>"#, if x["on"] == true { " checked" } else { "" }, picture(what, shown, 96., 50., false, "draw"), text(&x["name"]));
    }
    o += "</div>";
    if let Some(x) = l.iter().find(|x| x["on"] == true) { let _ = write!(o, r#"<p class="q">{}</p>"#, text(&x["line"])); }
    o + &notes(&t, "come") + "</div>"
}

/// Intermediate: one line above the groups. A touch opens the choice and every setting that comes from it, in place.
pub fn bar(s: &State) -> String {
    let t = s.told(); let v = &s.strengths; let off = text(&t["strengths_off"]);
    let on = list(&t["cards"]).iter().find(|c| c["on"] == true).or(list(&t["cards"]).get(1)).map(|c| drawing(c, 46., 38.)).unwrap_or_default();
    let mut o = format!(r#"<section class="box stand-bar{}{}" aria-label="Strength and extras"><button class="row" id="strengths" data-do="strengths-open" aria-expanded="{}">{on}<span><b>{}</b><small>{}</small></span>{}</button>"#,
        if v.open { " open" } else { "" }, if t["changed"] == true { " changed" } else { "" }, v.open, text(&t["title"]), if t["count"] == "" { "What it has to withstand, and what else".into() } else { text(&t["count"]) }, icon(if v.open { "up" } else { "down" }));
    if v.open {
        o += r#"<div class="five small" role="radiogroup" aria-label="Strength">"#;
        for c in list(&t["cards"]) { let id = text(&c["id"]); let _ = write!(o, r#"<label class="card" title="{}"><input type="radio" name="strength" id="strength-{id}" data-do="strength:{id}"{}{}>{}<span>{}</span></label>"#, text(&c["line"]), if c["on"] == true { " checked" } else { "" }, if off.is_empty() { "" } else { " disabled" }, drawing(c, 52., 38.), text(&c["name"])); }
        o += "</div>";
        if let Some(c) = list(&t["cards"]).iter().find(|c| c["on"] == true) { let _ = write!(o, r#"<p class="q">{}{}</p>"#, text(&c["line"]), if c["known"] == "" { String::new() } else { format!(" \u{b7} {}", text(&c["known"])) }); }
        if !off.is_empty() { let _ = write!(o, r#"<p class="hint">{}<span>{off}</span></p>"#, icon("info")); }
        o += &notes(&t, "strength");
        o += &own(&t);
        o += r#"<div class="chips" role="group" aria-label="Extras">"#;
        for x in list(&t["extras"]) { let id = text(&x["id"]); let _ = write!(o, r#"<label class="card chip-of" title="{}"><input type="checkbox" id="extra-{id}" data-do="extra:{id}"{}{}>{}<span>{}</span></label>"#, text(if x["off"] == "" { &x["line"] } else { &x["off"] }), if x["on"] == true { " checked" } else { "" }, if x["off"] == "" { "" } else { " disabled" }, extra_drawing(place(&id)), text(&x["name"])); }
        o += "</div>";
        o += &notes(&t, "extras");
        for x in list(&t["extras"]).iter().filter(|x| x["on"] == true && x["note"] != "") { let _ = write!(o, r#"<p class="hint">{}<span>{}: {}</span></p>"#, icon("info"), text(&x["name"]), text(&x["note"])); }
        if !list(&t["lines"]).is_empty() { let _ = write!(o, r#"<h3>What changes <small>{}</small></h3><ul class="what live">"#, text(&t["count"])); for (i, l) in list(&t["lines"]).iter().enumerate() { o += &live_line(i, l, v.wrong.as_ref().filter(|w| w.0 == i).map(|w| w.1.as_str())); } o += "</ul>"; }
        o += &notes(&t, "lines");
    }
    o + "</section>"
}
fn live_line(i: usize, l: &Value, wrong: Option<&str>) -> String {
    let (by, unit, state) = (text(&l["by"]), l["unit"].as_str().unwrap_or(""), l["state"].as_str().unwrap_or("")); let off = state == "off";
    let name = l["plain"].as_str().map_or_else(|| text(&l["name"]), esc); let to = with_unit(l["to"].as_str().unwrap_or(""), unit);
    let from = match state { "on" => by, "off" => format!("Off, {by} has {to}"), _ => format!("By hand, {by} has {to}") };
    let now = l["now"].as_str().unwrap_or("");
    let value = if l["number"] == true && !now.contains('/') { format!(r#"<span class="num"><input id="line-now-{i}" data-do="strengths-line:{i}" aria-label="{name}" inputmode="decimal" autocomplete="off" value="{}"{}><small>{}</small></span>"#, esc(now), if wrong.is_some() { r#" aria-invalid="true""# } else { "" }, esc(unit)) } else { format!(r#"<b class="new">{}</b>"#, esc(now)) };
    format!(r#"<li class="{state}"><label class="tick"><input type="checkbox" id="line-on-{i}" data-do="strengths-turn:{i}" aria-label="{name}: from the choice"{}></label><button class="name" id="line-go-{i}" data-do="strengths-find:{i}"><b>{name}</b><small>{from}</small></button>{}{value}{}</li>"#,
        if off { "" } else { " checked" }, if off { String::new() } else { format!(r#"<span class="was">{}</span>{}"#, text(&l["was"]), icon("go")) },
        wrong.map(|w| format!(r#"<p class="why bad">{}</p>"#, esc(w))).unwrap_or_else(|| if l["own"] == "" { String::new() } else { format!(r#"<p class="why">{}</p>"#, text(&l["own"])) }))
}

/// Before values that were set by hand are replaced. `act`: what the person pressed.
pub fn replace(s: &State, act: &str) -> String {
    let r = s.acted(serde_json::from_str(act).unwrap_or(Value::Null)); let lost = list(&r["lost"]);
    let mut o = format!(r#"<p class="q">{}</p><ul class="what">"#, text(&r["asks"]));
    for l in lost { let unit = l["unit"].as_str().unwrap_or(""); let _ = write!(o, r#"<li><span><b>{}</b></span><span class="was">{}</span>{}<b class="new">{}</b></li>"#, text(&l["name"]), with_unit(l["from"].as_str().unwrap_or(""), unit), icon("go"), with_unit(l["to"].as_str().unwrap_or(""), unit)); }
    o + &format!(r#"</ul><div class="answers"><button id="replace-yes" data-do="strengths-replace"><span>{}</span></button><button id="replace-no" data-do="close"><span>Keep mine</span></button></div>"#, if lost.len() == 1 { "Replace it" } else { "Replace them" })
}

/// where a line's setting is: its group in Intermediate, else a search in Pro
pub fn find(s: &mut State, i: usize) {
    let t = s.told(); let l = &t["lines"][i]; let Some(key) = l["key"].as_str() else { return };
    s.strengths.open = false; s.only_changed = false; s.parts_shown = false;
    if let (Some(g), Mode::Middle) = (l["group"].as_str(), s.mode()) { s.choice.group = g.into(); s.open = key.into(); s.search.clear(); }
    else { s.choice.mode = "pro".into(); s.choice.kind = if l["of"] == "" { "print" } else { "filament" }.into(); s.search = key.into(); s.open.clear(); }
}

/// What has to be set so that the engine's values are again those of before; nothing when they are.
pub fn difference(was: &Value, now: &Value) -> Option<Value> {
    let of = |was: &Value, now: &Value| -> serde_json::Map<String, Value> { was.as_object().into_iter().flatten().filter(|(k, x)| !x["v"].is_null() && x["v"] != now[k.as_str()]["v"]).map(|(k, x)| (k.clone(), x["v"].clone())).collect() };
    if !was["choice"].is_string() { return None }
    let print = of(&was["print"], &now["print"]);
    let mut filaments = serde_json::Map::new();
    for f in list(&was["filaments"]) {
        let (Some(name), Some(n)) = (f["name"].as_str(), list(&now["filaments"]).iter().find(|n| n["name"] == f["name"])) else { continue };
        let l = of(&f["values"], &n["values"]);
        if !l.is_empty() { filaments.insert(name.into(), Value::Object(l)); }
    }
    let parts = was["parts"].as_array().filter(|l| !l.is_empty() && was["parts"] != now["parts"]);
    (!print.is_empty() || !filaments.is_empty() || was["choice"] != now["choice"] || parts.is_some()).then(|| { let mut q = json!({"print": print, "filaments": filaments, "choice": was["choice"]}); if let Some(l) = parts { q["parts"] = json!(l); } q })
}
#[cfg(target_arch = "wasm32")]
pub use on_page::*;
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{page::{call, dialog, job, refresh, render, with}, state::Dialog};

    /// the engine does what the choice says
    async fn send(r: Value) -> Result<(), String> {
        let mut q = r["set"].clone(); q["choice"] = r["text"].clone();
        call("strength.set", q).await.map(|_| ())
    }
    pub async fn read() -> Result<Value, String> { call("strength.values", crate::easy::asked()).await }
    /// the person chose something; values set by hand that would go are asked about first
    pub fn press(act: Value, sure: bool) {
        let r = with(|a| { a.s.strengths.wrong = None; a.s.acted(act.clone()) });
        if let Some(e) = r["error"].as_str() { let i = act["i"].as_u64().unwrap_or(0) as usize; with(|a| a.s.strengths.wrong = Some((i, e.into()))); return render() }
        if !sure && r["lost"].as_array().is_some_and(|l| !l.is_empty()) {
            // the card that was pressed is not on yet
            with(|a| a.anew = true);
            return dialog(Some(Dialog::Replace(act.to_string())))
        }
        let only = act["strength"].is_string();
        let name = name_of(&act);
        job(if only { "Changing the strength" } else { "" }, async move {
            with(|a| { a.strength_only = only; if name != "line" { a.s.remember_step(&name) } });
            // a use can have a quality of its own: thick layers for a test
            let quality = r["quality"].as_str().and_then(|q| with(|a| a.s.qualities().iter().find(|x| x.id == q).map(|x| x.preset.clone()))).filter(|p| with(|a| a.s.prints["selected"] != p.as_str()));
            send(r).await?; if let Some(p) = quality { select(json!({"type": "print", "name": p})).await?; } refresh().await
        });
    }
    /// "Back: Outdoors": what was pressed, in the words of its card
    fn name_of(act: &Value) -> String {
        let is = |l: &[(&str, &str, &str)], id: &Value| l.iter().find(|x| *id == x.0).map_or(String::new(), |x| x.1.to_string());
        if let Some(id) = act["for"].as_str() { return crate::purpose::of(id).map_or_else(|| "What it is for".into(), |p| p.name.into()) }
        if act["strength"].is_string() { return is(&crate::easy::STRENGTHS, &act["strength"]) }
        if act["extra"].is_string() { return is(&crate::easy::EXTRAS, &act["extra"]) }
        if act["come"].is_string() { return "Supports".into() }
        "line".into()
    }
    /// Other presets come: what the choice set goes before ("take") and comes back for the new ones ("put"), so that it belongs to them.
    pub async fn step(what: &str) -> Result<(), String> {
        let v = read().await?;
        if v["choice"].as_str().unwrap_or("").is_empty() { return Ok(()) }
        let r = crate::easy::profile(&json!({"state": v, "choice": v["choice"], "act": {what: true}}));
        if r["set"]["print"].as_object().is_some_and(|m| !m.is_empty()) || r["set"]["filaments"].as_object().is_some_and(|m| !m.is_empty()) { send(r).await?; }
        Ok(())
    }
    /// another preset, with that around it
    pub async fn select(q: Value) -> Result<Value, String> { step("take").await?; let r = call("presets.select", q).await; step("put").await?; r }
    /// how supports come off; what hangs in the air decides which kind does it best
    pub fn way(id: &str) {
        let (flat, below) = with(|a| { let l = list(&a.s.check["parts"]).to_vec(); (l.iter().filter_map(|p| p["flat"].as_f64()).fold(0., f64::max), l.iter().filter_map(|p| p["plate_below"].as_bool()).reduce(|a, b| a && b) == Some(true)) });
        press(json!({"come": id, "flat": flat, "plate_below": below}), false);
    }
    /// nothing is chosen any more: everything goes back to the presets
    pub async fn forget() -> Result<(), String> { step("take").await?; call("strength.set", json!({"choice": ""})).await.map(|_| ()) }
    /// After a guided example: the strength and its settings as they were before it. The example itself only knows the one setting it is about, but a
    /// strength that was chosen in it sets more.
    pub async fn back(was: &Value) -> Result<(), String> {
        let Some(q) = super::difference(was, &read().await?) else { return Ok(()) };
        call("strength.set", q).await.map(|_| ())
    }
    /// "Use this one" in Compare: as on its card
    pub async fn take(id: &str) -> Result<(), String> { let v = read().await?; with(|a| a.strength_only = true); send(crate::easy::profile(&json!({"state": v, "choice": v["choice"], "act": {"strength": id}}))).await }
    /// The choice of another time, on settings that are back already: only the materials that are not shown get theirs again.
    pub async fn again(choice: &str) -> Result<(), String> {
        if choice.is_empty() || choice == "own" || choice == "standard" { return Ok(()) }
        call("strength.set", json!({"choice": choice})).await?;
        let v = read().await?;
        let mut r = crate::easy::profile(&json!({"state": v, "choice": v["choice"], "act": {"put": true}}));
        r["set"]["print"] = json!({});
        let shown: Vec<&str> = list(&v["filaments"]).iter().filter(|f| f["shown"] == true).filter_map(|f| f["name"].as_str()).collect();
        if let Some(m) = r["set"]["filaments"].as_object_mut() { for n in shown { m.remove(n); } }
        send(r).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;
    use crate::view::tests::sound;

    fn with(choice: &str) -> State {
        let mut s = sample(); let one = |v: &str| json!({"v": v, "p": v});
        s.strengths.values = json!({"choice": choice, "own": 2, "print": {"wall_loops": one("2"), "sparse_infill_density": one("15%"), "sparse_infill_pattern": one("grid"), "layer_height": one("0.2"), "top_shell_layers": one("5"), "bottom_shell_layers": one("3"), "outer_wall_speed": one("200"), "staggered_inner_seams": one("0"), "infill_wall_overlap": one("15%"), "spiral_mode": one("0")},
            "filaments": [{"name": "Generic PLA", "type": "PLA", "values": {"nozzle_temperature": one("220"), "nozzle_temperature_range_high": one("240")}}]});
        s
    }
    /// what the engine does with an answer
    fn put(s: &mut State, act: Value) {
        let r = s.acted(act); assert!(r["error"].is_null() && r["lost"] == json!([]), "{r}");
        for (k, v) in r["set"]["print"].as_object().unwrap() { s.strengths.values["print"][k]["v"] = v[0].clone(); }
        for (_, m) in r["set"]["filaments"].as_object().unwrap() { for (k, v) in m.as_object().unwrap() { s.strengths.values["filaments"][0]["values"][k]["v"] = v[0].clone(); } }
        s.strengths.values["choice"] = r["text"].clone();
    }

    #[test]
    fn after_an_example_all_is_as_it_was() {
        let v = |walls: &str, infill: &str, flow: &str, choice: &str| json!({"print": {"wall_loops": {"v": walls, "p": "2"}, "sparse_infill_density": {"v": infill, "p": "15%"}}, "filaments": [{"name": "PLA", "values": {"filament_flow_ratio": {"v": [flow], "p": ["1"]}}}], "choice": choice});
        assert_eq!(difference(&v("2", "15%", "1", ""), &v("2", "15%", "1", "")), None);
        assert_eq!(difference(&v("2", "20%", "1", "light"), &v("4", "25%", "0.98", "strong")), Some(json!({"print": {"wall_loops": "2", "sparse_infill_density": "20%"}, "filaments": {"PLA": {"filament_flow_ratio": ["1"]}}, "choice": "light"})));
        assert_eq!(difference(&Value::Null, &v("4", "25%", "1", "strong")), None, "an example of an older version of the page");
    }

    #[test]
    fn easy_has_five_cards_and_the_extras() {
        let mut s = with(""); let h = easy(&s) + &what_changes(&s) + &extras(&s); sound(&h);
        assert_eq!((h.matches("name=\"strength\"").count(), h.matches("data-do=\"extra:").count()), (5, 4), "no Tall and thin: this engine has no such setting");
        assert!(h.contains(r#"id="strength-standard" data-do="strength:standard" checked"#) && !h.contains("What changes"));
        put(&mut s, json!({"strength": "impact"})); put(&mut s, json!({"extra": "water", "on": true}));
        s.sliced_with("impact", &json!({"time": 5880.0, "filaments": [{"grams": 33.2}]}));
        s.strengths.open = true; let h = easy(&s) + &what_changes(&s) + &extras(&s); sound(&h);
        for t in ["What changes", "9 settings changed", "PLA breaks without warning.", "Not for food or drink.", "2 parts have values of their own", "1 h 38 min \u{b7} 33 g", "Nozzle temperature", "From Watertight"] { assert!(h.contains(t), "{t}: {h}"); }
        // the plate changed: the numbers are not those of this one
        s.project["objects"][0]["size"] = json!([1.0, 2.0, 3.0]); assert!(!easy(&s).contains("33 g"));
    }

    #[test]
    fn intermediate_has_one_line_that_opens() {
        let mut s = with(""); s.choice.mode = "middle".into(); let h = bar(&s); sound(&h); assert!(h.contains("Standard strength, no extras") && !h.contains("strength-strong"));
        put(&mut s, json!({"strength": "strong"})); assert!(bar(&s).contains("2 settings changed"));
        s.strengths.open = true; s.strengths.values["print"]["wall_loops"]["v"] = json!("5"); let h = bar(&s); sound(&h);
        for t in ["Strong, changed", "By hand, Strong has 4", r#"id="line-now-0" data-do="strengths-line:0""#, "Number of walls"] { assert!(h.contains(t), "{t}: {h}"); }
        s.strengths.wrong = Some((1, "From 0 to 100%.".into())); let h = bar(&s); sound(&h); assert!(h.contains("From 0 to 100%.") && h.contains("aria-invalid"));
        let q = replace(&s, r#"{"strength": "extra"}"#); sound(&q); assert!(q.contains("Replace it") && q.contains("Keep mine") && q.contains("Extra strong replaces a value"));
        find(&mut s, 1); assert_eq!((s.choice.group.as_str(), s.open.as_str(), s.strengths.open), ("infill", "sparse_infill_density", false));
        put(&mut s, json!({"extra": "water", "on": true})); let i = s.told()["lines"].as_array().unwrap().iter().position(|l| l["key"] == "staggered_inner_seams").unwrap(); find(&mut s, i); assert_eq!((s.choice.mode.as_str(), s.search.as_str()), ("pro", "staggered_inner_seams"));
        assert_eq!(s.of_strength().contains(&"wall_loops".to_string()), false, "set by hand, so it goes along to another preset");
    }

    #[test]
    fn how_supports_come_off() {
        let mut s = with("strong"); assert!(ways(&s).is_empty(), "no supports");
        for (k, v) in [("enable_support", "1"), ("support_type", "tree(auto)"), ("support_style", "default"), ("support_top_z_distance", "0.2"), ("support_interface_top_layers", "2")] { s.strengths.values["print"][k] = json!({"v": v, "p": if k == "enable_support" { "0" } else if k == "support_type" { "normal(auto)" } else { v }}); }
        let h = ways(&s); sound(&h); assert_eq!(h.matches("name=\"come\"").count(), 3); assert!(h.contains(r#"id="come-balanced" data-do="come:balanced" checked"#));
        put(&mut s, json!({"come": "easy"})); let h = ways(&s); sound(&h); assert!(h.contains(r#"id="come-easy" data-do="come:easy" checked"#) && h.contains("Thin tips that touch the part little"), "{h}"); assert!(what_changes(&s).contains("What changes"));
        s.strengths.values["filaments"] = json!([s.strengths.values["filaments"][0], {"name": "Generic PETG", "type": "PETG", "values": {}}]); assert!(ways(&s).contains("From the other filament"));
    }

    #[test]
    fn nothing_yet_is_no_reason_to_fall() {
        for s in [State::default(), sample()] { sound(&easy(&s)); sound(&bar(&s)); assert!(replace(&s, "nonsense").contains("Keep mine")); }
        let mut s = State::default(); find(&mut s, 7); assert!(s.search.is_empty());
    }
}
