//! What a change of color throws away: "Clean or Thrifty" for everyone, and in Pro the amount for each pair of colors. The sums are the app's own
//! (`purge`, from lookkit), the amounts and what is typed into the table are kept by the engine.
use crate::{draw::icon, state::{Mode, State}, words::{Notice, Tone, escape as esc, number}};
use serde_json::Value;
use std::fmt::Write;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Purging {
    /// what `purge::ask` makes of the engine's numbers, with `semm` (one nozzle for several colors) and `changes` beside it
    pub sums: Value,
    /// the engine's table: `flush_volume_matrixs` and `default_matrixs` for each nozzle, `flush_multiplier`, the smallest and the largest amount
    pub table: Value,
    /// the ways of purging, for printers that have several
    pub ways: Value,
    pub nozzle: usize,
    pub open: bool,
    /// the box was opened to choose where the old color goes: that comes first
    pub place: bool,
    /// what was wrong with the last thing typed
    pub said: String,
}

const NAMES: [(&str, &str, &str); 2] = [("clean", "Clean", "Each color comes out pure."), ("thrifty", "Thrifty", "Purges 70 % less, as new projects do. A light color after a dark one may be tinted.")];
fn name(s: &State) -> &'static str {
    let now = s.purging.sums["now"].as_str().unwrap_or("");
    NAMES.iter().find(|n| n.0 == now).map_or("Own amount", |n| n.1)
}
fn amount(v: &Value) -> Option<String> {
    let (g, min) = (v["grams"].as_f64()?, v["minutes"].as_f64()?);
    Some(format!("{} g{}", number(g, usize::from(g < 9.95)), if min >= 0.5 { format!(", {min:.0} min") } else { String::new() }))
}
/// one nozzle prints several colors, so what was in it has to go when the color changes
pub fn matters(s: &State) -> bool {
    s.slots().len() > 1 && s.purging.sums["semm"] == true
}

/// Below the materials.
pub fn row(s: &State) -> String {
    if !matters(s) { return String::new() }
    let sum = if s.sliced() { amount(&s.purging.sums[s.purging.sums["now"].as_str().unwrap_or("")]) } else { None };
    format!(r#"<button class="row" id="purging" data-do="purging:open">{}<span><small>Color changes</small><b>{}{}</b></span>{}</button>"#, icon("drop"), name(s), sum.map_or(String::new(), |a| format!(" \u{b7} {a}")), icon("right")) + &place_row(s)
}
/// where it goes, with what every way costs as far as it is known (`crate::old_color::row`)
fn where_to(s: &State) -> Value {
    let facts = if s.sliced() { s.result["cost_facts"].clone() } else { Value::Null };
    crate::old_color::row(&serde_json::json!({"inside": s.purging.sums["inside"], "facts": facts, "rows": if s.tries.kind == "old_color" { &s.tries.rows[..] } else { &[] }, "tag": s.costs.tag}))
}
/// "Old color: into a tower": whoever looks for "no purge tower" finds it here
fn place_row(s: &State) -> String {
    let w = where_to(s); if w.is_null() { return String::new() }; let t = |k: &str| esc(w[k].as_str().unwrap_or(""));
    format!(r#"<button class="row" id="old-color" data-do="purging:place">{}<span><small>Old color</small><b>{}</b>{}</span>{}</button>"#, icon("tower"), t("name"), if w["note"] == "" { String::new() } else { format!("<small>{}</small>", t("note")) }, icon("right"))
}
/// In the preview, when colors change in this print.
pub fn notice(s: &State) -> Option<Notice> {
    let sum = amount(&s.purging.sums[s.purging.sums["now"].as_str()?])?;
    (matters(s) && s.purging.sums["changes"].as_u64()? > 0).then(|| Notice::new(Tone::Info, &format!("Color changes throw away {sum}"), format!("Set to {}.", name(s)), &[("purging:open", "Choose"), ("purging:place", "Where it goes")]))
}

/// What a cell shows: the engine keeps the amount without the factor.
fn shown(raw: f64, factor: f64, most: f64) -> f64 {
    (raw * factor).round().clamp(0., most)
}
/// A typed amount, from nothing to the largest one, or none.
pub fn typed(t: &str, most: f64) -> Option<f64> {
    let v: f64 = t.trim().trim_end_matches("mm\u{b3}").trim().replace(',', ".").parse().ok()?;
    (0. ..=most).contains(&v).then_some(v)
}
struct Table<'a> { n: usize, now: &'a Value, usual: &'a Value, factor: f64, least: f64, most: f64 }
fn table(s: &State) -> Option<Table<'_>> {
    let (t, k) = (&s.purging.table, s.purging.nozzle);
    let n = t["filament_colors"].as_array()?.len();
    Some(Table { n, now: &t["flush_volume_matrixs"][k], usual: &t["default_matrixs"][k], factor: t["flush_multiplier"][k].as_f64()?, least: t["min_flush_volumes"][k].as_f64().unwrap_or(0.), most: t["max_flush_volumes"][k].as_f64().unwrap_or(900.) }).filter(|t| n > 1 && t.now.as_array().is_some_and(|l| l.len() == n * n))
}

pub fn dialog(s: &State) -> (String, String) {
    let p = &s.purging;
    let mut o = String::from(r#"<div class="for purging">"#);
    let places = inside(&p.sums["inside"], &where_to(s), s.tries.running); if p.place { o += &places; o += "<h3>How much is purged</h3>"; }
    for (id, name, line) in NAMES {
        let sum = amount(&p.sums[id]).map(|a| format!("{}{a}", if p.sums[id]["estimate"] == true { "about " } else { "" })).unwrap_or_default();
        let _ = write!(o, r#"<button class="card" id="purging-{id}" data-do="purging:set:{id}" aria-pressed="{}"><span><b>{name}</b><small>{line}</small></span><b>{sum}</b></button>"#, p.sums["now"] == id);
    }
    if p.sums["now"] == "own" { let _ = write!(o, r#"<p>Now: your own factor, {} times the full amount.</p>"#, number(p.sums["multiplier"].as_f64().unwrap_or(1.), 2)); }
    let changes = p.sums["changes"].as_u64().unwrap_or(0);
    let line = if p.sums["clean"].is_object() { format!("Plastic thrown away on this plate, with {changes} change{}.{}", if changes == 1 { "" } else { "s" }, if NAMES.iter().any(|n| p.sums[n.0]["estimate"] == true) { " \u{201c}About\u{201d}: the exact number comes with the next slice." } else { "" }) }
        else if p.sums["not_set_here"] == true { "The print file of this plate does not set how much is purged: the printer or its box does, or the prime tower is off.".into() }
        else { "Slice the plate to see grams and minutes.".into() };
    let _ = write!(o, r#"<p class="q">{line}</p>"#);
    if !p.place { o += &places; }
    if let Some(ways) = p.ways["options"].as_array() {
        let _ = write!(o, r#"<h3>How the printer purges</h3>"#);
        for w in ways { let _ = write!(o, r#"<button class="card" id="purging-way-{0}" data-do="purging:way:{0}" aria-pressed="{1}"><span><b>{2}</b><small>{3}</small></span></button>"#, w["mode"], w["mode"] == p.ways["mode"], esc(w["title"].as_str().unwrap_or("")), esc(w["text"].as_str().unwrap_or(""))); }
    }
    if s.mode() == Mode::Pro && let Some(t) = table(s) {
        let _ = write!(o, r#"<button class="wide" id="purging-table" data-do="purging:table" aria-expanded="{}"><span>The amount for each change</span>{}</button>"#, p.open, icon(if p.open { "up" } else { "down" }));
        if p.open { o += &cells(s, &t); }
    }
    ("Color changes".into(), o + "</div>")
}
/// Where the old color goes: into a tower, or into the part (`crate::old_color`).
fn inside(v: &Value, row: &Value, busy: bool) -> String {
    let Some(places) = row["places"].as_array() else { return String::new() };
    let t = |v: &Value| esc(v.as_str().unwrap_or(""));
    let mut o = String::from("<h3>Where the old color goes</h3>");
    for p in places { let _ = write!(o, r#"<button class="card" id="purging-to-{0}" data-do="purging:to:{0}" aria-pressed="{1}"{4}><span><b>{2}</b><small>{3}</small>{5}</span></button>"#, t(&p["id"]), p["on"] == true, t(&p["name"]), t(&p["line"]), if p["off"] == true { " disabled" } else { "" }, p["cost"].as_str().map_or(String::new(), |c| format!("<small class=\"takes-all\">{}</small>", esc(c)))); }
    if places.iter().filter(|p| p["off"] != true).count() > 1 { let _ = write!(o, r#"<button class="wide" id="purging-compare" data-do="compare:old_color"{}>{}<span>Compare these ways</span></button>"#, if busy { " disabled" } else { "" }, icon("compare")); }
    let f = &v["by_file"];
    if f.is_object() { let _ = write!(o, r#"<button class="card" id="purging-by-file" data-do="purging:by_file" aria-pressed="{}"{}><span><b>{}</b><small>{}</small></span></button>"#, f["on"] == true, if f["off"] == true { " disabled" } else { "" }, t(&f["name"]), t(&f["line"])); }
    if v["on"] != true { return o }
    let _ = write!(o, r#"<p id="purging-inside">{}{}</p>"#, t(&v["line"]), v["rest"].as_str().map_or(String::new(), |r| format!(" {}", esc(r))));
    for k in ["warn", "through"] { if let Some(w) = v[k].as_str() { let _ = write!(o, r#"<p class="why">{} {}</p>"#, icon("warn"), esc(w)); } }
    for c in v["choices"].as_array().into_iter().flatten() { let _ = write!(o, r#"<button class="card" id="purging-do-{0}" data-do="purging:do:{0}"><span><b>{1}</b><small>{2}</small></span></button>"#, t(&c["id"]), t(&c["name"]), t(&c["line"])); }
    o
}
fn cells(s: &State, t: &Table) -> String {
    let p = &s.purging;
    let colors: Vec<&str> = p.table["filament_colors"].as_array().into_iter().flatten().map(|c| c.as_str().filter(|c| c.len() >= 7).map_or("#888888", |c| &c[..7])).collect();
    let mut o = String::new();
    let nozzles = p.table["flush_multiplier"].as_array().map_or(1, Vec::len);
    if nozzles > 1 {
        o += r#"<div class="seg" role="radiogroup" aria-label="Nozzle">"#;
        for k in 0..nozzles { let _ = write!(o, r#"<label><input type="radio" name="purging-nozzle" id="purging-nozzle-{k}" data-do="purging:nozzle:{k}"{}><span>{}</span></label>"#, if k == p.nozzle { " checked" } else { "" }, match (nozzles, p.table[format!("name_{k}")].as_str()) { (2, Some(n)) => esc(n), _ => format!("Nozzle {}", k + 1) }); }
        o += "</div>";
    }
    let dot = |k: usize| format!(r#"<i style="background:{}"></i>{}"#, colors[k], k + 1);
    let _ = write!(o, r#"<div class="grid"><table><caption class="sr">mm³ for each change, from the color of the row to the color of the column</caption><tr><th scope="col">from \ to</th>{}</tr>"#, (0..t.n).map(|k| format!(r#"<th scope="col">{}</th>"#, dot(k))).collect::<String>());
    let (mut low, mut own) = (false, false);
    for i in 0..t.n {
        let _ = write!(o, r#"<tr><th scope="row">{}</th>"#, dot(i));
        for j in 0..t.n {
            if i == j { o += "<td></td>"; continue }
            let at = |m: &Value| shown(m[i * t.n + j].as_f64().unwrap_or(0.), t.factor, t.most);
            let (v, usual) = (at(t.now), at(t.usual));
            (low, own) = (low || v < t.least, own || v != usual);
            let _ = write!(o, r#"<td><input id="purging-{i}-{j}" data-do="purging:cell:{i}:{j}" inputmode="numeric" autocomplete="off" value="{v}"{} aria-label="From color {} to color {}, mm³"{}></td>"#, if v < t.least { r#" class="low""# } else if v != usual { r#" class="its""# } else { "" }, i + 1, j + 1, if t.factor == 0. { " disabled" } else { "" });
        }
        o += "</tr>";
    }
    let _ = write!(o, r#"</table></div><p class="said" role="status">{}</p>"#, esc(&p.said));
    if low { let _ = write!(o, r#"<p class="q">Less than {} mm³ may not push all of the old color out.</p>"#, number(t.least, 0)); }
    let _ = write!(o, r#"<label class="line">Factor for all of them<input id="purging-factor" data-do="purging:factor" inputmode="decimal" autocomplete="off" value="{}"></label>"#, number(t.factor, 2));
    let _ = write!(o, r#"<button class="wide" id="purging-calc" data-do="purging:calc"{}><span>Work them out from the colors again</span></button>"#, if own { "" } else { " disabled" });
    o + r#"<p class="q">In mm³, with the factor in it. When a color or material changes, the amounts for it are worked out anew.</p>"#
}
/// The table with one amount changed; the engine wants all of it. `None`: nothing to change.
pub fn with_cell(t: &Value, nozzle: usize, i: usize, j: usize, v: f64) -> Option<Value> {
    let (n, factor) = (t["filament_colors"].as_array()?.len(), t["flush_multiplier"][nozzle].as_f64().filter(|f| *f > 0.)?);
    let mut m = t["flush_volume_matrixs"].clone();
    if i == j || i >= n || j >= n || !m[nozzle][i * n + j].is_number() { return None }
    m[nozzle][i * n + j] = serde_json::json!((v / factor * 100.).round() / 100.);
    Some(m)
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, put_on, sums};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{page::{call, dialog, job, refresh, render, with}, state::Dialog};
    use serde_json::json;

    /// Asked for with everything else after each change; with one material there is nothing to ask.
    pub async fn sums(slots: usize) -> Result<Value, String> {
        if slots < 2 { return Ok(Value::Null) }
        let r = call("colors.purge", json!({})).await?;
        let mut o = crate::purge::ask(&r);
        for k in ["semm", "changes", "factors", "amounts"] { o[k] = r[k].clone(); }
        if r["semm"] == true { let mut i = call("colors.inside", json!({})).await?; i["firmware"] = json!(with(|a| crate::feeding::firmware(&a.s))); o["inside"] = crate::old_color::ask(&i); }
        Ok(o)
    }
    /// As they were at the last visit; when the materials are other ones by now they stay as they are worked out.
    pub async fn put_on(c: &crate::state::Choice) -> Result<(), String> {
        if !c.amounts.is_empty() { call("colors.purge_put", json!({"factors": c.factors, "amounts": c.amounts})).await?; }
        Ok(())
    }
    async fn load() -> Result<(), String> {
        let ways = if call("filaments.state", json!({})).await?["purge_mode"] == true { call("purge_mode.get", json!({})).await? } else { Value::Null };
        let r = call("purge_table.get", json!({})).await?;
        let mut t = r["table"].clone();
        for k in 0..2 { t[format!("name_{k}")] = r["text"][format!("extruder_label_{k}")].clone(); }
        with(|a| { let p = &mut a.s.purging; let n = t["flush_multiplier"].as_array().map_or(1, Vec::len); p.nozzle = p.nozzle.min(n.max(1) - 1); p.table = t; p.ways = ways; });
        Ok(())
    }
    /// The whole table goes back, with what was changed.
    fn store(matrix: Value, factor: Value) {
        job("", async move {
            let n = factor.as_array().map_or(1, Vec::len);
            call("purge_table.set", json!({"number_of_extruders": n, "raw_matrix": matrix, "flush_multiplier": factor})).await?;
            load().await?;
            refresh().await
        });
    }
    fn wrong(value: &str, wants: String) {
        with(|a| { a.s.purging.said = format!("\u{201c}{}\u{201d} is not taken over. It takes {wants}.", value.trim()); });
        crate::page::dialog_anew();
        render();
    }
    pub fn act(rest: &str, value: &str) {
        let (verb, rest) = rest.split_once(':').unwrap_or((rest, ""));
        let (table, k) = with(|a| { a.s.purging.said.clear(); (a.s.purging.table.clone(), a.s.purging.nozzle) });
        match verb {
            "open" | "place" => { let first = verb == "place"; with(|a| { a.s.purging.open = false; a.s.purging.place = first; }); job("", async { load().await?; refresh().await?; dialog(Some(Dialog::Purging)); Ok(()) }) }
            "set" => { let m = with(|a| a.s.purging.sums[format!("{rest}_multiplier")].clone()); job("", async move { call("colors.purge_set", json!({"multiplier": m})).await?; load().await?; refresh().await }) }
            "way" => { let m: i64 = rest.parse().unwrap_or(0); job("", async move { call("purge_mode.set", json!({"mode": m})).await?; load().await?; refresh().await }) }
            "to" | "do" | "by_file" => {
                let l = with(|a| { let v = &a.s.purging.sums["inside"]; if verb == "by_file" { return Some(v["by_file"]["set"].clone()) } v[if verb == "to" { "places" } else { "choices" }].as_array().into_iter().flatten().find(|c| c["id"] == rest).map(|c| c["set"].clone()) });
                let Some(Value::Object(set)) = l else { return };
                job("", async move {
                    for (k, v) in set {
                        // the one amount for all changes belongs to the project, who decides to the printer, the others to the print settings
                        if k == "flush_multiplier" { call("colors.purge_set", json!({"multiplier": v.as_str().and_then(|t| t.parse::<f64>().ok())})).await?; } else { call("config.set", json!({"type": if k == "purge_by_file" { "printer" } else { "print" }, "key": k, "value": v})).await?; }
                    }
                    load().await?;
                    refresh().await
                })
            }
            "table" => { with(|a| a.s.purging.open = !a.s.purging.open); render() }
            "nozzle" => { with(|a| a.s.purging.nozzle = rest.parse().unwrap_or(0)); render() }
            "cell" => {
                let most = table["max_flush_volumes"][k].as_f64().unwrap_or(900.);
                let Some((i, j)) = rest.split_once(':').and_then(|(i, j)| Some((i.parse().ok()?, j.parse().ok()?))) else { return };
                let Some(v) = typed(value, most) else { return wrong(value, format!("a number from 0 to {} mm³", number(most, 0))) };
                if let Some(m) = with_cell(&table, k, i, j, v) { store(m, table["flush_multiplier"].clone()); }
            }
            "factor" => {
                let most = table["max_flush_multiplier"].as_f64().unwrap_or(3.);
                let Some(v) = typed(value, most) else { return wrong(value, format!("a number from 0 to {}", number(most, 1))) };
                let mut f = table["flush_multiplier"].clone();
                f[k] = json!(v);
                store(table["flush_volume_matrixs"].clone(), f);
            }
            "calc" => {
                let (mut m, usual) = (table["flush_volume_matrixs"].clone(), table["default_matrixs"][k].clone());
                m[k] = usual;
                store(m, table["flush_multiplier"].clone());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};
    use serde_json::json;

    fn two() -> State {
        let mut s = sample();
        s.presets["filaments"] = json!([{"name": "A", "color": "#101010"}, {"name": "B", "color": "#FFFFFF"}]);
        s.purging.sums = json!({"semm": true, "changes": 12, "now": "thrifty", "multiplier": 0.3, "clean": {"grams": 41.2, "minutes": 40.4, "estimate": true}, "thrifty": {"grams": 9.94, "minutes": 0.2, "estimate": false}});
        s.purging.table = json!({"filament_colors": ["#101010", "#FFFFFF<"], "flush_multiplier": [0.3], "flush_volume_matrixs": [[0, 600, 200, 0]], "default_matrixs": [[0, 600, 280, 0]], "min_flush_volumes": [107], "max_flush_volumes": [900], "max_flush_multiplier": 3});
        s
    }

    #[test]
    fn what_is_thrown_away_is_said() {
        let mut s = two();
        assert!(row(&s).contains("Thrifty"));
        let n = notice(&s).unwrap();
        assert_eq!((n.title.as_str(), n.text.as_str()), ("Color changes throw away 9.9 g", "Set to Thrifty."));
        let (_, o) = dialog(&s);
        sound(&o);
        assert!(o.contains("about 41 g, 40 min") && o.contains("with 12 changes") && !o.contains("purging-table"), "{o}");
        // where it goes, and what to do when there is no room
        assert!(!o.contains("Where the old color goes"));
        s.purging.sums["inside"] = crate::old_color::ask(&json!({"on": true, "wanted": true, "changes": 12, "inside": 900., "short": [{"z": 0.2, "need": 200., "left": 90.}], "density_most": 60., "multiplier": 0.3, "shines": 9., "shines_names": ["A <b>", "B"]}));
        let (_, o) = dialog(&s);
        sound(&o);
        assert!(o.contains(r#"id="purging-to-inside" data-do="purging:to:inside" aria-pressed="true""#) && o.contains("purging-do-tower") && o.contains("A &lt;b") && o.matches("class=\"why\"").count() == 2, "{o}");
        // a nozzle for each color, one color, nothing sliced
        s.purging.sums["semm"] = json!(false);
        assert!(row(&s).is_empty() && notice(&s).is_none());
        let mut s = two();
        s.purging.sums = json!({"semm": true, "now": "own", "multiplier": 0.8, "changes": 0});
        assert!(notice(&s).is_none() && row(&s).contains("Own amount") && dialog(&s).1.contains("0.8 times"));
        s.purging.sums = Value::Null;
        assert!(row(&s).is_empty() && notice(&s).is_none());
        sound(&dialog(&s).1);
    }

    #[test]
    fn the_table() {
        let mut s = two();
        s.choice.mode = "pro".into();
        s.purging.open = true;
        let (_, o) = dialog(&s);
        sound(&o);
        // with the factor in it; the second one is less than the printer needs
        assert!(o.contains(r#"id="purging-0-1" data-do="purging:cell:0:1" inputmode="numeric" autocomplete="off" value="180" aria"#), "{o}");
        assert!(o.contains(r#"value="60" class="low""#) && o.contains("Less than 107") && !o.contains("#FFFFFF<"));
        let t = &s.purging.table;
        assert_eq!(with_cell(t, 0, 1, 0, 120.).unwrap()[0], json!([0, 600, 400.0, 0]));
        assert!(with_cell(t, 0, 1, 1, 5.).is_none() && with_cell(t, 0, 2, 0, 5.).is_none() && with_cell(t, 1, 0, 1, 5.).is_none());
        assert_eq!([typed(" 120 ", 900.), typed("12,5 mm\u{b3}", 900.), typed("-1", 900.), typed("901", 900.), typed("x", 900.), typed("nan", 900.)], [Some(120.), Some(12.5), None, None, None, None]);
        s.purging.table["flush_multiplier"] = json!([0.3, 1.0]);
        s.purging.nozzle = 1;
        sound(&dialog(&s).1);
    }
}
