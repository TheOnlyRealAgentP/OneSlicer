//! "Compare": the plate that is shown with several settings, sliced one after the other beside the project, as a table: time, grams and cost, and the
//! difference to now. What is tried and what the table says is `lookkit/src/compare.rs`, as in the app; the engine slices (`Slicer::compare`).
use crate::{draw::icon, state::State, stock_box::{list, text}, units::Unit, words::{escape as esc, short_preset}};
use serde_json::{Value, json};
use std::fmt::Write;

#[derive(Clone, Debug, Default)]
pub struct View {
    /// "quality", "strength", "old_color" or "own"
    pub kind: String,
    /// the tries as compare.rs made them, with their state and what came of them
    pub rows: Vec<Value>,
    /// for "own": the presets
    pub chosen: Vec<String>,
    pub running: bool, pub stopping: bool,
    /// the settings as they are now: what the tries are made from
    pub facts: Value,
    pub trouble: String,
}

const KINDS: [(&str, &str); 4] = [("quality", "Quality"), ("strength", "Strength"), ("old_color", "Old color"), ("own", "My choice")];
/// where the old color can go, when there is a choice
fn ways(s: &State) -> Vec<Value> { crate::old_color::ways(&s.purging.sums["inside"]["places"]) }

fn table(s: &State) -> Value {
    crate::compare::ask(&json!({"rows": s.tries.rows, "prices": s.costs.prices, "hung": crate::stock_box::of_plate(s)["prices"], "tag": s.costs.tag, "inches": s.unit() == Unit::Inch}))
}
fn value(name: &str, r: &Value, key: &str) -> String {
    let best = r["best"][key] == true; let diff = text(&r[format!("{key}_diff")]);
    format!(r#"<td data-name="{name}"><b{}>{}{}</b><small>{diff}</small></td>"#, if best { r#" class="best""# } else { "" }, if best { icon("check") + r#"<span class="sr">the least, </span>"# } else { String::new() }, text(&r[key]))
}

pub fn dialog(s: &State) -> String {
    let v = &s.tries; let kind = if v.kind.is_empty() { "quality" } else { &v.kind }; let t = table(s); let some = v.rows.iter().any(|r| r["state"] != "done");
    let mut o = format!(r#"<div class="tries"><div class="seg" role="radiogroup" aria-label="What is compared">{}</div>"#, KINDS.iter().filter(|k| k.0 != "old_color" || kind == "old_color" || crate::purging::matters(s) && ways(s).len() > 1).map(|(k, n)| format!(r#"<label><input type="radio" name="tries" id="tries-{k}" data-do="compare:kind:{k}"{}><span>{n}</span></label>"#, if *k == kind { " checked" } else { "" })).collect::<String>());
    if kind == "own" { let _ = write!(o, r#"<p class="usual">{}</p>"#, list(&v.facts["presets"]).iter().enumerate().map(|(i, p)| { let n = p["name"].as_str().unwrap_or(""); format!(r#"<button class="wide" id="try-{i}" data-do="compare:pick:{i}" aria-pressed="{}"{}><span>{}</span></button>"#, v.chosen.iter().any(|c| c == n), if v.running { " disabled" } else { "" }, esc(short_preset(p["label"].as_str().unwrap_or(n)))) }).collect::<String>());
        if v.chosen.is_empty() { o += r#"<p class="q">Choose the presets to compare, up to six.</p>"#; } }
    if !v.trouble.is_empty() { let _ = write!(o, r#"<div class="say bad"><p>{}</p></div>"#, esc(&v.trouble)); }
    o += "<table><thead><tr><th></th><th>Time</th><th>Filament</th><th>Cost</th><th></th></tr></thead><tbody>";
    for (i, r) in list(&t["rows"]).iter().enumerate() {
        let _ = write!(o, r#"<tr><th scope="row"><b>{}</b>{}<small>{}</small></th>"#, text(&r["name"]), if r["now"] == true { r#" <i class="is-now">now</i>"# } else { "" }, text(&r["about"]));
        match r["state"].as_str() {
            Some("done") => for (n, k) in [("Time", "time"), ("Filament", "grams"), ("Cost", "cost")] { o += &value(n, r, k) },
            Some("slicing") => { let _ = write!(o, r#"<td colspan="3" class="doing">Slicing, {0} %<progress max="100" value="{0}" aria-label="Slicing"></progress></td>"#, r["percent"]); }
            Some("error") => { let _ = write!(o, r#"<td colspan="3" class="doing">{}{}</td>"#, icon("warn"), esc(&crate::words::for_here(r["text"].as_str().unwrap_or("")))); }
            _ => { let _ = write!(o, r#"<td colspan="3" class="doing">{}</td>"#, if v.running { "Waits" } else { "" }); }
        }
        let _ = write!(o, "<td>{}</td></tr>", if r["now"] == true { String::new() } else { format!(r#"<button class="wide" id="use-{i}" data-do="compare:use:{i}"{}>Use this one</button>"#, if r["state"] == "done" { "" } else { " disabled" }) });
    }
    o += "</tbody></table>"; let _ = write!(o, r#"<p class="q">{}</p><p class="go">{}</p></div>"#, text(&t["say"]),
        if v.running { format!(r#"<button class="main stop" id="tries-stop" data-do="compare:stop"{}><span>{}</span></button>"#, if v.stopping { " disabled" } else { "" }, if v.stopping { "Stops after this one" } else { "Stop" }) }
        else { format!(r#"<button class="main" id="tries-go" data-do="compare:start"{}>{}<span>{}</span></button>"#, if some && v.rows.len() > 1 { "" } else { " disabled" }, icon("compare"), if some || v.rows.is_empty() { "Compare" } else { "All compared" }) });
    o
}

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, event, find};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{page::{call, dialog as open_box, job, refresh, render, say, slice_this, threads, with}, state::Dialog, stock_box::What};
    use wasm_bindgen_futures::spawn_local;

    /// what is tried, made anew; what was compared already stays, and the plate as it is now need not be sliced again
    fn fill() {
        // until the engine has said what the settings are there is nothing to compare: "Strong" would be made of zero walls
        if with(|a| a.s.tries.facts.is_null()) { return render() }
        with(|a| {
            let done = (a.s.sliced()).then(|| a.s.result["cost_facts"].clone()).filter(|f| f["filaments"].is_array()); let ways = ways(&a.s); let v = &mut a.s.tries;
            let mut q = v.facts.clone(); q["ways"] = json!(ways); q["kind"] = json!(if v.kind.is_empty() { "quality" } else { &v.kind }); q["own"] = json!(v.chosen); let new = crate::compare::ask(&q)["list"].as_array().cloned().unwrap_or_default();
            v.rows = new.into_iter().map(|mut r| {
                if let Some(o) = v.rows.iter().find(|o| o["id"] == r["id"] && (o["state"] == "done" || v.running && o["state"] == "slicing")) { return o.clone() }
                if r["now"] == true && let Some(f) = &done { r["state"] = json!("done"); r["facts"] = f.clone() } else { r["state"] = json!("waiting") } r
            }).collect();
        });
        render();
    }
    fn open() {
        with(|a| a.s.tries = View { kind: std::mem::take(&mut a.s.tries.kind), ..View::default() }); open_box(Some(Dialog::Stock(What::Compare))); facts(false);
    }
    fn facts(go: bool) {
        job("", async move {
            let (p, c) = (call("look.presets", json!({})).await?, call("compare.changed", json!({})).await?); let v = crate::strengths::read().await?;
            with(|a| a.s.tries.facts = json!({"presets": p["presets"], "nozzle": p["nozzle"], "selected": c["preset"], "changed": c["changed"], "choice": v["choice"], "state": v}));
            fill(); if go { act("start") } Ok(())
        });
    }
    /// The next one that waits, until all are done or somebody stops.
    fn next() {
        let enough = with(|a| crate::easy_box::is_by(&a.s.dialog) && a.s.by_answer()["take"].as_str().is_some_and(|t| !t.is_empty()));
        let one = with(|a| { let plate = a.s.plate(); let v = &mut a.s.tries; if v.stopping || enough { v.running = false; v.stopping = false; return None } let r = v.rows.iter_mut().find(|r| r["state"] == "waiting"); match r { Some(r) => { r["state"] = json!("slicing"); r["percent"] = json!(0); Some(json!({"plate": plate, "id": r["id"], "preset": r["preset"], "values": r["values"], "drop": r["drop"]})) } None => { v.running = false; None } } });
        render(); let Some(q) = one else { return };
        spawn_local(async move { let r = call("compare.slice", q).await; if r != Ok(json!(true)) { with(|a| { let v = &mut a.s.tries; v.running = false; if let Err(e) = r { v.trouble = crate::words::for_here(&e) } for x in &mut v.rows { if x["state"] == "slicing" { x["state"] = json!("waiting") } } }); render() } });
    }
    /// What the engine tells of the try that is sliced now.
    pub fn event(e: &Value) {
        // the cards of Easy show what a strength takes
        if let (Some(id), "done") = (e["id"].as_str().and_then(|i| i.strip_prefix("strength:")), e["state"].as_str().unwrap_or("")) { with(|a| a.s.sliced_with(id, &e["cost_facts"])); }
        let end = with(|a| { let v = &mut a.s.tries; let Some(r) = v.rows.iter_mut().find(|r| r["id"] == e["id"] && r["state"] == "slicing") else {
                // another kind of tries was chosen meanwhile, and its row is gone: it has ended all the same
                return v.running && e["state"] != "progress"
            };
            match e["state"].as_str() { Some("progress") => { r["percent"] = e["percent"].clone(); false } Some("done") => { r["state"] = json!("done"); r["facts"] = e["cost_facts"].clone(); true } Some("canceled") => { r["state"] = json!("waiting"); v.stopping = true; true } _ => { r["state"] = json!("error"); r["text"] = e["text"].clone(); true } } });
        if end { next() } else { render() }
    }
    /// "Ready by": the qualities one after the other, until the finest that is done in time is known
    pub fn find() {
        with(|a| a.s.tries = View { kind: "quality".into(), ..View::default() }); facts(true);
    }
    fn stop() { if !with(|a| a.s.tries.running) { return } with(|a| a.s.tries.stopping = true); render(); if threads() { spawn_local(async { let _ = call("slice.cancel", json!({})).await; }) } }

    pub fn act(what: &str) {
        let (verb, rest) = what.split_once(':').unwrap_or((what, "")); let i = rest.parse::<usize>().unwrap_or(0);
        match verb {
            "" => open(),
            // from the cards of Easy
            "strengths" => { with(|a| { let v = &mut a.s.tries; if v.kind != "strength" { v.kind = "strength".into(); v.rows.clear() } }); open() }
            // from the box of the color changes
            "old_color" => { with(|a| { let v = &mut a.s.tries; if v.kind != "old_color" { v.kind = "old_color".into(); v.rows.clear() } }); open() }
            "closed" => stop(),
            "kind" => { stop(); with(|a| { a.s.tries.kind = rest.into(); a.s.tries.rows.retain(|r| r["state"] == "done") }); fill() }
            "pick" => { with(|a| { let v = &mut a.s.tries; if let Some(n) = v.facts["presets"][i]["name"].as_str().map(str::to_string) { if let Some(k) = v.chosen.iter().position(|c| *c == n) { v.chosen.remove(k); } else if v.chosen.len() < crate::compare::MOST { v.chosen.push(n) } } }); fill() }
            "start" => { if with(|a| a.s.tries.running || a.s.slicing.is_some()) { return } with(|a| { let v = &mut a.s.tries; v.running = true; v.stopping = false; v.trouble.clear(); for r in &mut v.rows { if r["state"] == "error" { r["state"] = json!("waiting") } } }); next() }
            "stop" => stop(),
            "use" => {
                let Some(r) = with(|a| a.s.tries.rows.get(i).cloned()) else { return }; stop(); let sliced = with(|a| a.s.sliced() || a.s.old_picture()); open_box(None); let name = r["name"].as_str().unwrap_or("").to_string();
                job("Taking it over", async move { match r["id"].as_str().and_then(|i| i.strip_prefix("strength:")) { Some(id) => crate::strengths::take(id).await?, None => { call("compare.use", json!({"preset": r["preset"], "values": r["values"]})).await?; } } refresh().await?; crate::page::remember(); say(&format!("{name} is set")); if sliced { slice_this() } Ok(()) })
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_state_is_drawn_and_written_safely() {
        let mut s = crate::stock_box::tests::at(1); let sound = crate::stock_box::tests::sound; let f = |t: f64, g: f64| json!({"time": t, "printer": {"model": "K1C"}, "filaments": [{"slot": 1, "preset": "PLA", "brand": "Inland", "type": "PLA", "price": 20.0, "grams": g}]});
        sound(&dialog(&s), "empty"); s.tries.facts = json!({"presets": [{"name": "<b>\"x\"", "label": "<img src=x>"}, {"name": "b", "label": "b"}]}); s.tries.rows = vec![json!({"id": "a", "name": "<b>\"x\"", "about": "<img src=x>", "now": true, "state": "done", "facts": f(3600.0, 20.0)}), json!({"id": "b", "name": "Fine", "state": "done", "facts": f(7200.0, 22.0)}), json!({"id": "c", "state": "slicing", "percent": 41.7}), json!({"id": "d", "state": "error", "text": "In&land <img"}), json!({"id": "e", "state": "waiting"})];
        for (run, stop, kind) in [(false, false, ""), (true, false, "own"), (true, true, "strength")] { (s.tries.running, s.tries.stopping, s.tries.kind) = (run, stop, kind.into()); let h = dialog(&s); assert!(h.contains("+1 h") && h.contains("+2 g") && h.contains("Slicing, 42 %") && h.contains(">now<"), "{h}"); sound(&h, kind) }
        s.tries.rows.truncate(2); s.tries.running = false; assert!(dialog(&s).contains("All compared"));
    }
}
