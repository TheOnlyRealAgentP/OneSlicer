//! "Compare": the same plate with several settings, sliced one after the other beside the project: time, grams and cost of each, and the
//! difference to how it is now. Which settings are tried, and every text of the table, are made here for the app and the web page.
//!
//! A try is a preset (none: the one that is set) and values on top of it. Whoever takes one sets exactly that, so what comes out is what was
//! compared. What the person changed by hand goes along when only the quality is tried, except the layer height: that is what is tried.
use crate::{cost::{self, Local, Money, clock}, easy};
use serde_json::{Map, Value, json};

/// how many of one's own presets can be tried at once
pub const MOST: usize = 6;
/// what makes the quality: these come from the preset that is tried
fn of_quality(k: &str) -> bool { k.contains("layer_height") || k == "initial_layer_print_height" }

fn short(name: &str) -> &str { name.split(" @").next().unwrap_or(name).trim() }

/// `kind`: "quality", "strength", "old_color" or "own"; `presets`, `nozzle`, `selected` as for Easy; `state` and `choice` as for `easy::profile`; `changed`: what differs from the preset now, {key: text}; `own`: names of presets.
pub fn tries(q: &Value) -> Value {
    let selected = q["selected"].as_str().unwrap_or(""); let changed = q["changed"].as_object().cloned().unwrap_or_default();
    let presets: Vec<easy::Preset> = serde_json::from_value(q["presets"].clone()).unwrap_or_default(); let layer = |name: &str| presets.iter().find(|p| p.name == name).map(|p| p.layer); let mm = |v: f64| format!("{v:.2} mm");
    let one = |id: String, name: &str, about: String, preset: &str, values: Map<String, Value>| {
        // the same as it is now: nothing has to be sliced for it when the plate is
        let now = preset == selected && values == changed;
        json!({"id": id, "name": name, "about": about, "preset": preset, "values": values, "now": now})
    };
    let mut l: Vec<Value> = match q["kind"].as_str().unwrap_or("") {
        "strength" => easy::tries(&q["state"], &q["choice"]).into_iter().map(|(id, name, about, values, now)| json!({"id": id, "name": name, "about": about, "preset": "", "values": values, "now": now, "drop": crate::own::drop(&q["state"], ["wall_loops", "sparse_infill_density", "sparse_infill_pattern"].into_iter())})).collect(),
        // where the old color can go, and what one can do when it finds no room: `ways` are the "places" or the "choices" of old_color::ask
        "old_color" => q["ways"].as_array().into_iter().flatten().take(MOST).map(|w| json!({"id": w["id"], "name": w["name"], "about": if w["on"].is_boolean() { w["line"].as_str().unwrap_or("") } else { "" }, "preset": "", "values": w["set"], "now": w["on"] == true})).collect(),
        "own" => q["own"].as_array().into_iter().flatten().filter_map(Value::as_str).take(MOST).map(|p| one(format!("preset:{p}"), short(p), layer(p).map(mm).unwrap_or_default(), p, Map::new())).collect(),
        _ => { let keep: Map<String, Value> = changed.iter().filter(|(k, _)| !of_quality(k)).map(|(k, v)| (k.clone(), v.clone())).collect(); easy::qualities(&presets, q["nozzle"].as_f64().unwrap_or(0.4)).iter().map(|x| one(format!("quality:{}", x.id), x.name, mm(x.layer), &x.preset, keep.clone())).collect() }
    };
    l.dedup_by(|a, b| a["preset"] == b["preset"] && a["values"] == b["values"]);
    if !l.iter().any(|x| x["now"] == true) { l.insert(0, json!({"id": "now", "name": "Current settings", "about": short(selected), "preset": "", "values": {}, "now": true})) }
    json!({"list": l})
}

fn signed(v: f64, text: impl Fn(f64) -> String) -> String { if v == 0.0 { "same".into() } else { format!("{}{}", if v > 0.0 { "+" } else { "\u{2212}" }, text(v.abs())) } }

/// `rows`: the tries, each with `state` (waiting, slicing, done, error, canceled), `percent`, `text`, and `facts` when it is done; `prices`,
/// `hung`, `tag`, `inches` as for the costs.
pub fn table(q: &Value) -> Value {
    let local = Local::of(q["tag"].as_str().unwrap_or("")); let prices: cost::Prices = serde_json::from_value(q["prices"].clone()).unwrap_or_default(); let money = Money::named(&prices.currency, local); let inches = q["inches"] == true;
    let grams = |g: f64| { let t = format!("{} g", local.short(g, if g < 100.0 { 1 } else { 0 })); if inches { format!("{t} ({})", crate::units::pounds(g, |v, n| local.short(v, n.min(1)))) } else { t } };
    struct N { time: f64, grams: f64, cost: Option<f64>, open: bool }
    let rows = q["rows"].as_array().cloned().unwrap_or_default();
    let numbers: Vec<Option<N>> = rows.iter().map(|r| {
        let f = &r["facts"]; if r["state"] != "done" || !f["filaments"].is_array() { return None }
        let c = cost::page(&json!({"facts": f, "prices": q["prices"], "hung": q["hung"], "tag": q["tag"]})); let open = c["missing"].as_str().is_some_and(|t| !t.is_empty());
        // minutes and tenths of a gram, as they are shown: a difference is then the difference of what stands there
        Some(N { time: (f["time"].as_f64().unwrap_or(0.0) / 60.0).round() * 60.0, grams: (f["filaments"].as_array().into_iter().flatten().filter_map(|x| x["grams"].as_f64()).sum::<f64>() * 10.0).round() / 10.0, cost: c["number"].as_f64().filter(|v| *v > 0.0 || !open), open })
    }).collect();
    let now = rows.iter().zip(&numbers).find(|(r, _)| r["now"] == true).and_then(|(_, n)| n.as_ref());
    let least = |f: &dyn Fn(&N) -> f64| { let l: Vec<f64> = numbers.iter().flatten().map(f).collect(); if l.len() < 2 { return None } let m = l.iter().copied().fold(f64::MAX, f64::min); (l.iter().filter(|v| **v == m).count() < l.len()).then_some(m) };
    let (fast, light, cheap) = (least(&|n| n.time), least(&|n| n.grams), least(&|n| n.cost.unwrap_or(f64::MAX)));
    let out: Vec<Value> = rows.iter().zip(&numbers).map(|(r, n)| {
        let me = r["now"] == true; let mut o = json!({"id": r["id"], "name": r["name"], "about": r["about"], "now": me, "state": r["state"].as_str().unwrap_or("waiting"), "percent": r["percent"].as_f64().unwrap_or(0.0).clamp(0.0, 100.0).round() as i64, "text": r["text"].as_str().unwrap_or("")});
        if let Some(n) = n {
            let diff = |v: Option<f64>, w: Option<f64>, t: &dyn Fn(f64) -> String| match (me, v, w) { (false, Some(v), Some(w)) => signed(v - w, t), _ => String::new() };
            let cents = |v: f64| (v * 10f64.powi(money.places as i32)).round() / 10f64.powi(money.places as i32);
            o["time"] = json!(clock(n.time)); o["grams"] = json!(grams(n.grams)); o["cost"] = json!(n.cost.map_or("\u{2013}".into(), |c| format!("{}{}", if n.open { "from " } else { "" }, money.say(c))));
            o["time_diff"] = json!(diff(Some(n.time), now.map(|w| w.time), &|v| clock(v))); o["grams_diff"] = json!(diff(Some(n.grams), now.map(|w| w.grams), &|v| format!("{} g", local.short((v * 10.0).round() / 10.0, 1)))); o["cost_diff"] = json!(diff(n.cost.map(cents), now.and_then(|w| w.cost).map(cents), &|v| money.say(cents(v))));
            o["best"] = json!({"time": Some(n.time) == fast, "grams": Some(n.grams) == light, "cost": n.cost.is_some() && n.cost == cheap});
        }
        o
    }).collect();
    let left = rows.iter().filter(|r| matches!(r["state"].as_str(), None | Some("waiting" | "slicing"))).count();
    json!({"rows": out, "left": left, "of": rows.len(), "say": if left > 0 { format!("{} of {} done. Your project stays unchanged until you choose one.", rows.len() - left, rows.len()) } else { "Your project stays unchanged until you choose one.".into() }})
}

pub fn ask(q: &Value) -> Value { if q["rows"].is_array() { table(q) } else { tries(q) } }

#[cfg(test)]
mod tests {
    use super::*;
    fn q(kind: &str) -> Value { json!({"kind": kind, "presets": [{"name": "0.12mm Fine @K1C", "layer": 0.12, "system": true}, {"name": "0.20mm Standard @K1C", "layer": 0.2, "system": true}, {"name": "0.28mm Fast @K1C", "layer": 0.28, "system": true}, {"name": "mine", "layer": 0.2}], "nozzle": 0.4, "selected": "0.20mm Standard @K1C", "changed": {}, "state": {"print": {"wall_loops": {"v": "2", "p": "2"}, "sparse_infill_density": {"v": "15%", "p": "15%"}}}}) }
    fn is(v: &Value) -> Vec<(String, bool)> { v["list"].as_array().unwrap().iter().map(|x| (x["id"].as_str().unwrap().into(), x["now"] == true)).collect() }

    #[test]
    fn what_is_tried() {
        assert_eq!(is(&tries(&q("quality"))), [("quality:fine".into(), false), ("quality:standard".into(), true), ("quality:fast".into(), false)]);
        // changed by hand: it goes along, but for the layer height; and what is there now is a row of its own only when it is none of the three
        let mut x = q("quality"); x["changed"] = json!({"wall_loops": "4"}); let r = tries(&x); assert_eq!(is(&r)[1], ("quality:standard".into(), true)); assert_eq!(r["list"][0]["values"], json!({"wall_loops": "4"}));
        x["changed"] = json!({"wall_loops": "4", "layer_height": "0.16"}); let r = tries(&x); assert_eq!(is(&r)[0], ("now".into(), true)); assert_eq!(r["list"].as_array().unwrap().len(), 4); assert_eq!(r["list"][1]["values"], json!({"wall_loops": "4"})); assert_eq!(r["list"][0]["values"], json!({}));
        x["selected"] = json!("mine"); x["changed"] = json!({}); assert_eq!(is(&tries(&x))[0], ("now".into(), true));
        let r = tries(&q("strength")); assert_eq!(is(&r), [("strength:light".into(), false), ("strength:standard".into(), true), ("strength:strong".into(), false), ("strength:extra".into(), false), ("strength:impact".into(), false)]); assert_eq!(r["list"][2]["values"], json!({"wall_loops": "4", "sparse_infill_density": "30%"})); assert_eq!(r["list"][2]["about"], "4 walls, 30 % infill");
        let mut x = q("strength"); x["state"]["print"]["wall_loops"]["v"] = json!("3"); assert_eq!(is(&tries(&x))[0], ("now".into(), true)); // light and standard are the same for a preset that is light already
        let mut x = q("strength"); x["state"]["print"]["sparse_infill_density"] = json!({"v": "10%", "p": "10%"}); assert_eq!(tries(&x)["list"].as_array().unwrap().len(), 4);
        let mut x = q("own"); x["own"] = json!(["mine", "0.20mm Standard @K1C", 7]); let r = tries(&x); assert_eq!(is(&r), [("preset:mine".into(), false), ("preset:0.20mm Standard @K1C".into(), true)]); assert_eq!((r["list"][0]["name"].as_str(), r["list"][1]["name"].as_str(), r["list"][0]["about"].as_str()), (Some("mine"), Some("0.20mm Standard"), Some("0.20 mm")));
        let r = tries(&json!({"kind": "old_color", "ways": [{"id": "denser", "name": "Denser infill there", "set": {"purge_inside_density": "80%"}}]})); assert_eq!(is(&r), [("now".into(), true), ("denser".into(), false)]); assert_eq!(r["list"][1]["values"]["purge_inside_density"], "80%");
        assert_eq!(is(&tries(&json!({}))), [("now".into(), true)]); assert!(is(&tries(&json!({"kind": "own", "own": (0..50).map(|i| i.to_string()).collect::<Vec<_>>()}))).len() <= MOST + 1);
    }
    #[test]
    fn the_table_and_its_differences() {
        let f = |t: f64, g: f64| json!({"time": t, "printer": {"model": "K1C"}, "filaments": [{"slot": 1, "preset": "PLA", "brand": "Inland", "type": "PLA", "grams": g}]}); let mut x = json!({"rows": [{"id": "a", "name": "Fine", "about": "0.12 mm", "state": "done", "facts": f(7230.0, 21.04)}, {"id": "b", "name": "Standard", "now": true, "state": "done", "facts": f(4260.0, 20.0)}, {"id": "c", "state": "slicing", "percent": 41.6}, {"id": "d"}, {"id": "e", "state": "error", "text": "It does not fit."}], "prices": {"kinds": {"Inland|PLA": {"price": 20.0}}, "kwh": 0.0}, "tag": "en-US"});
        let r = table(&x); let t = |i: usize, k: &str| r["rows"][i][k].as_str().unwrap_or("").to_string(); assert_eq!((t(0, "time"), t(0, "time_diff"), t(0, "grams"), t(0, "grams_diff"), t(0, "cost"), t(0, "cost_diff")), ("2 h 1 min".into(), "+50 min".into(), "21 g".into(), "+1 g".into(), "$0.42".into(), "+$0.02".into())); assert_eq!((t(1, "time_diff"), t(1, "cost")), (String::new(), "$0.40".into()));
        assert_eq!((r["rows"][1]["best"]["time"].as_bool(), r["rows"][0]["best"]["grams"].as_bool(), r["rows"][2]["percent"].as_i64(), t(4, "text")), (Some(true), Some(false), Some(42), "It does not fit.".into())); assert_eq!((r["left"].as_u64(), r["say"].as_str().unwrap()), (Some(2), "3 of 5 done. Your project stays unchanged until you choose one."));
        // faster, the same weight, and nothing to compare with
        x["rows"][0]["facts"] = f(1200.0, 20.0); let r = table(&x); assert_eq!((r["rows"][0]["time_diff"].as_str(), r["rows"][0]["grams_diff"].as_str(), r["rows"][0]["best"]["grams"].as_bool()), (Some("\u{2212}51 min"), Some("same"), Some(false))); x["rows"][1]["state"] = json!("waiting"); assert_eq!(table(&x)["rows"][0]["time_diff"], "");
        assert_eq!(table(&json!({"rows": [1, null, "x"]}))["rows"].as_array().unwrap().len(), 3); assert_eq!(ask(&json!({"rows": []}))["left"], 0);
    }
}
