//! Mixed colors: a slot that prints two or three materials in thin layers over each other, so that they look like one color, or that goes from one
//! to the other over the height. The engine asks for the recipe (`mixed_filament`) and works out the color; this is its box. And joining two
//! materials: whatever had the one gets the other.
use crate::{draw::icon, extra::{button, strings}, state::State, words::escape as esc};
use serde_json::{Value, json};
use std::fmt::Write;

/// The least share of a component: less is not seen, and cannot be printed evenly.
const LEAST: i64 = 10;

/// One share is typed: the others keep their proportions and fill up to 100.
pub fn share(r: &[i64], i: usize, v: i64) -> Vec<i64> {
    let n = r.len();
    if i >= n || n < 2 { return r.to_vec() }
    let v = v.clamp(LEAST, 100 - (n as i64 - 1) * LEAST);
    let (rest, sum) = (100 - v, r.iter().enumerate().filter(|x| x.0 != i).map(|x| x.1.max(&0)).sum::<i64>());
    let mut out: Vec<i64> = r.iter().enumerate().map(|(k, x)| if k == i { v } else if sum > 0 { ((rest * x.max(&0)) as f64 / sum as f64).round().max(LEAST as f64) as i64 } else { (rest / (n as i64 - 1)).max(LEAST) }).collect();
    // rounding and the least share: the largest of the others gives or takes what is left
    while out.iter().sum::<i64>() != 100 {
        let more = out.iter().sum::<i64>() < 100;
        let k = (0..n).filter(|k| *k != i).max_by_key(|k| out[*k]).unwrap_or(0);
        out[k] += if more { 1 } else { -1 };
    }
    out
}
fn list(v: &Value) -> Vec<i64> {
    v.as_array().into_iter().flatten().filter_map(Value::as_i64).collect()
}
/// Which materials can be the `i`th of the recipe: those of the same kind as the first, each only once.
pub fn choices(v: &Value, i: usize) -> Vec<i64> {
    let (types, comps) = (strings(&v["types"]), list(&v["components"]));
    let kind = |c: i64| types.get((c - 1).max(0) as usize).map_or("", String::as_str);
    let first = comps.first().copied().unwrap_or(1);
    (1..=v["colors"].as_array().map_or(0, Vec::len) as i64).filter(|c| comps.get(i) == Some(c) || !comps.contains(c) && (i == 0 && types.iter().filter(|t| t.as_str() == kind(*c)).count() > 1 || i > 0 && kind(*c) == kind(first))).collect()
}
/// Another material in the recipe. When the first one is of another kind now, the others follow.
pub fn with_component(v: &Value, i: usize, to: i64) -> Value {
    let mut v = v.clone();
    let mut c = list(&v["components"]);
    if i >= c.len() { return v }
    c[i] = to;
    let types = strings(&v["types"]);
    let kind = |c: i64| types.get((c - 1).max(0) as usize).cloned().unwrap_or_default();
    if i == 0 {
        let mut free: Vec<i64> = (1..=types.len() as i64).filter(|k| *k != to && kind(*k) == kind(to)).collect();
        for k in 1..c.len() { if let Some(p) = free.iter().position(|f| *f == c[k]) { free.remove(p); } else { c[k] = if free.is_empty() { 0 } else { free.remove(0) }; } }
        c.retain(|k| *k > 0);
    }
    if c.len() != list(&v["ratios"]).len() { v["ratios"] = json!(even(c.len())); }
    v["components"] = json!(c);
    v
}
fn even(n: usize) -> Vec<i64> {
    match n { 3 => vec![34, 33, 33], 2 => vec![50, 50], _ => vec![100] }
}

fn color(v: &Value, c: i64) -> String {
    v["colors"][(c - 1).max(0) as usize].as_str().filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())).unwrap_or("#888888").to_string()
}
pub fn dialog(v: &Value) -> (String, String) {
    let (comps, shares, fade) = (list(&v["components"]), list(&v["ratios"]), v["gradient"] == true);
    let mut o = String::from(r#"<div class="for mixing">"#);
    let look = if let Some(r) = crate::curve::ramp(v).filter(|_| fade) { r } else { color(&json!({"colors": [v["mix"]]}), 1) };
    let _ = write!(o, r#"<div class="mixture" style="background:{look}" role="img" aria-label="{}"></div>"#, if fade { "How the color changes from the plate to the top" } else { "The mixed color, about" });
    if fade && comps.len() == 2 { o += &crate::curve::part(v, [color(v, comps[0]), color(v, comps[1])]); }
    let names = strings(&v["names"]);
    for (i, c) in comps.iter().enumerate() {
        let opts: String = choices(v, i).iter().map(|k| format!(r#"<option value="{k}"{}>{k} {}</option>"#, if k == c { " selected" } else { "" }, esc(names.get((*k - 1).max(0) as usize).map_or("", String::as_str)))).collect();
        let _ = write!(o, r#"<div class="part-of"><i style="background:{}"></i><select id="mix-of-{i}" data-do="mix:of:{i}" aria-label="Material {}">{opts}</select>"#, color(v, *c), i + 1);
        if !fade { let _ = write!(o, r#"<span class="num"><input id="mix-share-{i}" data-do="mix:share:{i}" inputmode="numeric" autocomplete="off" value="{}" aria-label="Share of material {}"><small>%</small></span>"#, shares.get(i).copied().unwrap_or(0), i + 1); }
        if comps.len() > 2 { let _ = write!(o, r#"<button class="quiet square" id="mix-less-{i}" data-do="mix:less:{i}" aria-label="Without material {}">{}</button>"#, i + 1, icon("minus")); }
        o += "</div>";
    }
    if comps.len() == 2 && !fade && choices(v, 2).iter().any(|c| !comps.contains(c)) { o += &button("mix-third", "mix:third", "A third one", true); }
    if comps.len() == 2 {
        let _ = write!(o, r#"<label class="switch"><span>From one to the other over the height</span><input type="checkbox" role="switch" id="mix-fade" data-do="mix:fade"{}><i></i></label>"#, if fade { " checked" } else { "" });
        if fade {
            o += &button("mix-turn", "mix:turn", "The other way around", true);
            let _ = write!(o, r#"<label class="switch"><span>For each piece of a part anew</span><input type="checkbox" role="switch" id="mix-each" data-do="mix:each"{}><i></i></label>"#, if v["per_part"] == true { " checked" } else { "" });
        }
    }
    o += if fade { "<p class=\"q\">For this every layer is split in two, one for each material: the setting \u{201c}Mixed color sublayer\u{201d} is turned on. That takes two changes of material in every layer.</p>" } else { "<p class=\"q\">The layers take turns between the materials. From a little way off they look like one color, and nearly every layer costs a change of material.</p>" };
    let _ = write!(o, r#"<p class="answers"><button id="mix-ok" data-do="mix:ok"{}>Take it over</button><button id="mix-no" data-do="mix:no">Cancel</button></p></div>"#, if comps.len() < 2 { " disabled" } else { "" });
    ("A mixed color".into(), o)
}

/// Below the materials: the mixed ones, and a way to a new one where two materials of one kind are there.
pub fn rows(s: &State) -> String {
    let mut o = String::new();
    for (k, m) in s.mixed.as_array().into_iter().flatten().enumerate() {
        let n = m["index"].as_u64().unwrap_or(0) + 1;
        let fade = m["gradient"] == true;
        let ramp: Vec<String> = strings(&m["ramp"]);
        let look = if fade && !ramp.is_empty() { format!("linear-gradient(0deg, {})", ramp.join(", ")) } else { m["color"].as_str().unwrap_or("#888888").to_string() };
        let of = list(&m["components"]).iter().zip(m["ratios"].as_array().into_iter().flatten()).map(|(c, r)| if fade { c.to_string() } else { format!("{:.0} % of {c}", r.as_f64().unwrap_or(0.) * 100.) }).collect::<Vec<_>>().join(if fade { " to " } else { " + " });
        let of = if fade { format!("From {of}") } else { of };
        let _ = write!(o, r#"<div class="mat"><i class="swatch" style="background:{}"></i><button class="row" id="mix-{k}" data-do="mix:edit:{k}"><span><small>Color {n}, mixed</small><b>{}</b></span>{}</button><button class="quiet square" id="mix-del-{k}" data-do="mix:del:{k}" aria-label="Remove the mixed color {n}">{}</button></div>"#,
            esc(&look), if m["broken"] == true { "A material of it is missing".into() } else { esc(&of) }, icon("right"), icon("minus"));
    }
    let kinds: Vec<String> = s.materials().iter().map(|f| f.1["type"].as_str().unwrap_or("").to_string()).collect();
    if s.mode() != crate::state::Mode::Easy && kinds.iter().any(|k| kinds.iter().filter(|x| *x == k).count() > 1) && s.slots().len() < 16 { let _ = write!(o, r#"<button class="wide" id="mix-add" data-do="mix:add">{}<span>Mix a color</span></button>"#, icon("drop")); }
    o
}
/// In the box of a material, when there are several.
pub fn join(s: &State, slot: usize) -> String {
    let l = s.materials();
    if l.len() < 2 || !l.iter().any(|m| m.0 == slot) { return String::new() }
    format!(r#"<label class="line-num join"><span>Join with another one<small>What was printed with material {} is printed with that</small></span><select id="mat-join" data-do="mix:join:{slot}"><option value="">Choose</option>{}</select></label>"#, slot + 1,
        l.iter().filter(|m| m.0 != slot).map(|(i, f)| format!(r#"<option value="{i}">{} {}</option>"#, i + 1, esc(crate::words::short_preset(f["label"].as_str().unwrap_or(""))))).collect::<String>())
}

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, ask, now, put, show_it};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{page::{answer, call_beside, dialog as show, dialog_anew, job, refresh, render, with, call}, state::Dialog};

    /// The engine asks for a recipe: the box comes up with what it knows.
    pub fn ask(v: Value) { put(v); }
    /// The box with another recipe; its color comes from the engine a moment later.
    pub fn put(v: Value) {
        show_it(v);
        if ASKING.with(|a| a.replace(true)) { return }
        wasm_bindgen_futures::spawn_local(async { while let Some(v) = now() { if worked_out(v).await { break } } ASKING.with(|a| a.set(false)); });
    }
    thread_local! { static ASKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    /// The engine works out the colors of this recipe. False: it is another one by now, and is asked about next.
    async fn worked_out(v: Value) -> bool {
        let (comps, shares) = (list(&v["components"]), list(&v["ratios"]));
        let colors: Vec<String> = comps.iter().map(|c| color(&v, *c)).collect();
        let more = if v["gradient"] == true && colors.len() == 2 {
            call_beside("mixed.curve", json!({"curve": crate::curve::write(&crate::curve::read(&v)), "first": colors[0], "second": colors[1], "steps": 60})).await.map(|r| vec![("ramp", r["ramp"].clone()), ("ys", r["y"].clone())])
        } else { call_beside("mixed.blend", json!({"colors": colors, "weights": shares})).await.map(|r| vec![("mix", r)]) };
        let (Ok(more), Some(mut n)) = (more, now()) else { return true };
        if !["components", "ratios", "gradient", "direction", "curve"].iter().all(|k| n[k] == v[k]) { return false }
        for (k, x) in more { n[k] = x; }
        show_it(n);
        if crate::curve::held() { crate::curve::paint() } else { render() }
        true
    }
    pub fn show_it(v: Value) { with(|a| a.s.dialog = Some(Dialog::Extra("mix".into(), v))); }
    pub fn now() -> Option<Value> {
        with(|a| match &a.s.dialog { Some(Dialog::Extra(k, v)) if k == "mix" => Some(v.clone()), _ => None })
    }
    pub fn act(rest: &str, value: &str) {
        let (verb, rest) = rest.split_once(':').unwrap_or((rest, ""));
        let i: usize = rest.parse().unwrap_or(0);
        let cmd = |c: &'static str, q: Value| job("", async move { call(c, q).await?; with(|a| a.files.clear()); refresh().await });
        match verb {
            "add" => return cmd("mixed.add", json!({})),
            "edit" => return cmd("mixed.edit", json!({"index": i})),
            "del" => return cmd("mixed.delete", json!({"index": i})),
            "join" => { let Ok(to) = value.parse::<usize>() else { return }; show(None); return cmd("filaments.merge", json!({"from": i, "to": to})) }
            _ => {}
        }
        let Some(mut v) = now() else { return };
        match verb {
            "of" => v = with_component(&v, i, value.parse().unwrap_or(1)),
            "share" => { let Some(n) = value.trim().trim_end_matches('%').trim().replace(',', ".").parse::<f64>().ok().filter(|n| n.is_finite()) else { dialog_anew(); return render() }; v["ratios"] = json!(share(&list(&v["ratios"]), i, n.round() as i64)); dialog_anew(); }
            "third" => { let c = list(&v["components"]); if let Some(k) = choices(&v, 2).into_iter().find(|k| !c.contains(k)) { v["components"] = json!([c[0], c[1], k]); v["ratios"] = json!(even(3)); } }
            "less" => { let mut c = list(&v["components"]); if i < c.len() { c.remove(i); } v["ratios"] = json!(even(c.len())); v["components"] = json!(c); }
            "fade" => { v["gradient"] = json!(value == "true"); if value != "true" { v["per_part"] = json!(false); } }
            "each" => v["per_part"] = json!(value == "true"),
            "ok" | "no" => {
                show(None);
                // a gradient is only printed when each layer is split; plain mixtures take whole layers in turns
                let split = verb == "ok" && v["gradient"] == true && with(|a| a.s.conf["print"]["values"]["enable_mixed_color_sublayer"] != "1");
                if split { job("", async { call("config.set", json!({"type": "print", "key": "enable_mixed_color_sublayer", "value": "1"})).await?; refresh().await }); }
                return answer(if verb == "ok" { json!({"ok": true, "components": v["components"], "ratios": v["ratios"], "gradient": v["gradient"], "direction": v["direction"], "per_part": v["per_part"], "curve": v["curve"]}) } else { json!({"ok": false}) });
            }
            _ => if !crate::curve::order(&mut v, verb, i, value) { return } else if ["at", "part"].contains(&verb) { dialog_anew() },
        }
        put(v);
        render();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};

    #[test]
    fn shares_always_make_a_hundred() {
        assert_eq!(share(&[50, 50], 0, 30), [30, 70]);
        assert_eq!(share(&[50, 50], 1, 99), [10, 90]);
        assert_eq!(share(&[34, 33, 33], 0, 60), [60, 20, 20]);
        for i in 0..3 { for v in -5..120 { for r in [[34, 33, 33], [80, 10, 10], [10, 45, 45], [0, 0, 100]] { let s = share(&r, i, v); assert!(s.iter().sum::<i64>() == 100 && s.iter().all(|x| *x >= LEAST), "{r:?} {i} {v}: {s:?}"); } } }
    }

    #[test]
    fn a_recipe_is_of_one_kind() {
        let v = json!({"colors": ["#FF0000", "#00FF00", "#0000FF", "#FFFFFF", "#123456"], "types": ["PLA", "PETG", "PLA", "PLA", "PETG"], "names": ["a<", "b", "c", "d", "e"], "components": [1, 3], "ratios": [50, 50]});
        assert_eq!((choices(&v, 0), choices(&v, 1), choices(&v, 2)), (vec![1, 2, 4, 5], vec![3, 4], vec![4]));
        let w = with_component(&v, 0, 2);
        assert_eq!((w["components"].clone(), w["ratios"].clone()), (json!([2, 5]), json!([50, 50])));
        assert_eq!(with_component(&v, 1, 4)["components"], json!([1, 4]));
        // three of one kind, the first becomes one of which there are only two
        let mut x = v.clone();
        x["components"] = json!([1, 3, 4]); x["ratios"] = json!([34, 33, 33]);
        assert_eq!((with_component(&x, 0, 5)["components"].clone(), with_component(&x, 0, 5)["ratios"].clone()), (json!([5, 2]), json!([50, 50])));
        for (fade, comps) in [(false, json!([1, 3])), (true, json!([1, 3])), (false, json!([1, 3, 4]))] {
            let mut d = v.clone();
            d["gradient"] = json!(fade); d["components"] = comps; d["ratios"] = json!(even(d["components"].as_array().unwrap().len())); d["ramp"] = json!(["#FF0000", "red;x", "#0000FF"]);
            let (_, o) = dialog(&d);
            sound(&o);
            assert!(!o.contains("a<") && !o.contains("red;x") && o.contains("mix-ok"));
        }
    }

    #[test]
    fn listed_with_the_materials() {
        let mut s = sample();
        s.choice.mode = "middle".into();
        s.presets["filaments"] = json!([{"name": "A", "label": "A", "type": "PLA", "color": "#101010", "mixed": false}, {"name": "B", "label": "B<", "type": "PLA", "color": "#FFFFFF", "mixed": false}, {"name": "A", "type": "mixed", "color": "#888888", "mixed": true}]);
        s.mixed = json!([{"index": 2, "color": "#888888", "components": [1, 2], "ratios": [0.3, 0.7], "gradient": false, "broken": false}]);
        let o = rows(&s);
        sound(&o);
        assert!(o.contains("30 % of 1 + 70 % of 2") && o.contains("mix-add"), "{o}");
        assert_eq!((s.materials().len(), join(&s, 2)), (2, String::new()));
        assert!(join(&s, 0).contains("2 B&lt;"));
    }
}
