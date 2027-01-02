//! What a part brings with it: an object of the shelf has its walls, its infill and "no supports" on itself, and that wins over the settings of the plate.
//! It stays as long as nobody chooses anything; a strength that somebody chooses takes its place, and the screen says so before it is pressed.
//!
//! The engine tells it with `strength.values`: "parts": [{"id", "vol" (-1: the whole part), "name", "values": {key: text or texts}}], "on_plate": how many
//! parts are on this plate. `strength.set` takes it away with "parts_drop": [keys], and gives it back with "parts": the list as it was.
use crate::easy::{named, say, texts};
use serde_json::{Value, json};

const MAIN: [&str; 2] = ["wall_loops", "sparse_infill_density"];

fn parts(state: &Value) -> impl Iterator<Item = &Value> { state["parts"].as_array().into_iter().flatten() }
/// how many of the parts on the plate have a value for one of these on the whole part
fn count(state: &Value, is: impl Fn(&Value) -> bool) -> usize {
    let mut ids: Vec<u64> = parts(state).filter(|p| p["vol"].as_i64().unwrap_or(-1) < 0 && is(&p["values"])).filter_map(|p| p["id"].as_u64()).collect(); ids.sort_unstable(); ids.dedup(); ids.len()
}
/// all parts of the plate, and there is one
fn all(state: &Value, n: usize) -> bool { n > 0 && n as u64 >= state["on_plate"].as_u64().unwrap_or(u64::MAX) }

/// Whether supports are made: the switch of the plate can be on while every part says for itself that it needs none.
pub fn supports(state: &Value, plate: bool) -> bool { plate && !all(state, count(state, |v| texts(&v["enable_support"]).first().is_some_and(|t| t == "0"))) }

/// No part is as strong as the strength says: each has its own walls or infill.
pub fn every(state: &Value) -> bool { all(state, count(state, |v| MAIN.iter().any(|k| !v[*k].is_null()))) }

/// "Wall hook.stl" is called "Wall hook"
fn without_kind(n: &str) -> &str { n.rsplit_once('.').filter(|(a, k)| !a.is_empty() && ["stl", "3mf", "obj", "amf", "step", "stp", "svg", "dxf"].contains(&k.to_lowercase().as_str())).map_or(n, |x| x.0) }

/// {"text", "short", "button", "strength"}: what is said below the strengths, and the button that puts the strength that is on onto these parts too. Null
/// when no part has walls or infill of its own.
pub fn said(state: &Value, strength: &str) -> Value {
    let mine: Vec<&Value> = parts(state).filter(|p| MAIN.iter().any(|k| !p["values"][*k].is_null())).collect(); if mine.is_empty() { return Value::Null }
    let mut ids: Vec<u64> = mine.iter().filter_map(|p| p["id"].as_u64()).collect(); ids.sort_unstable(); ids.dedup();
    let what = |p: &Value| { let (w, i) = (texts(&p["values"][MAIN[0]]), texts(&p["values"][MAIN[1]])); [(!w.is_empty()).then(|| { let t = say(MAIN[0], &w); format!("{t} {}", if t == "1" { "wall" } else { "walls" }) }), (!i.is_empty()).then(|| format!("{} % infill", say(MAIN[1], &i)))].into_iter().flatten().collect::<Vec<_>>() };
    let same = mine.iter().all(|p| what(p) == what(mine[0])); let name = mine[0]["name"].as_str().filter(|n| !n.is_empty()).map_or("This part", without_kind);
    let whole = every(state); let of = what(mine[0]);
    let text = match ids.len() { 0 | 1 if same => format!("{name} has its own: {}.", of.join(" and ")), 0 | 1 => format!("{name} has walls and infill of its own."), n => format!("{n} parts have {} of their own{}.", if of.len() > 1 || !same { "walls and infill" } else if of[0].contains("infill") { "infill" } else { "walls" }, if same { format!(": {}", of.join(" and ")) } else { String::new() }) };
    let button = if whole || strength.is_empty() { Value::Null } else { json!(format!("Use {} for {} too", named(strength), if ids.len() > 1 { "them" } else { "it" })) };
    json!({"text": if whole { format!("{text} A strength that you choose takes {} place.", if ids.len() > 1 { "their" } else { "its" }) } else { text }, "short": if same { format!("Its own: {}", of.join(", ")) } else { "Their own walls and infill".into() }, "button": button, "strength": strength})
}

/// Those of `keys` that a part has for itself: for "parts_drop".
pub fn drop<'a>(state: &Value, keys: impl Iterator<Item = &'a str>) -> Vec<&'a str> { let mut l: Vec<&str> = keys.filter(|k| parts(state).any(|p| !p["values"][*k].is_null())).collect(); l.sort_unstable(); l.dedup(); l }

#[cfg(test)]
mod tests {
    use super::*;
    fn part(id: u64, name: &str, values: Value) -> Value { json!({"id": id, "vol": -1, "name": name, "values": values}) }
    #[test]
    fn what_it_brings_is_said() {
        let bracket = part(7, "Shelf bracket", json!({"wall_loops": "4", "sparse_infill_density": "30%", "enable_support": "0"}));
        let one = json!({"parts": [bracket], "on_plate": 1}); let s = said(&one, "standard");
        assert_eq!(s["text"], "Shelf bracket has its own: 4 walls and 30 % infill. A strength that you choose takes its place."); assert!(s["button"].is_null() && every(&one) && !supports(&one, true) && !supports(&one, false)); assert_eq!(s["short"], "Its own: 4 walls, 30 % infill");
        for (n, to) in [("Wall hook.stl", "Wall hook"), ("v1.2", "v1.2"), (".stl", ".stl"), ("Box 3.5.STEP", "Box 3.5")] { assert_eq!(without_kind(n), to); }
        // beside a part that has none
        let two = json!({"parts": [bracket], "on_plate": 2}); let s = said(&two, "strong"); assert!(!every(&two) && supports(&two, true)); assert_eq!((s["text"].as_str(), s["button"].as_str()), (Some("Shelf bracket has its own: 4 walls and 30 % infill."), Some("Use Strong for it too")));
        let l = json!({"parts": [bracket, part(8, "Hook", json!({"wall_loops": ["5"]}))], "on_plate": 2}); assert_eq!(said(&l, "")["text"], "2 parts have walls and infill of their own. A strength that you choose takes their place.");
        assert_eq!(drop(&l, ["wall_loops", "sparse_infill_pattern", "enable_support", "wall_loops"].into_iter()), ["enable_support", "wall_loops"]);
    }
    #[test]
    fn nothing_of_its_own() {
        for s in [json!({}), json!({"parts": [], "on_plate": 3}), json!({"parts": [part(1, "x", json!({"enable_support": "0"}))], "on_plate": 1})] { assert!(said(&s, "strong").is_null() && !every(&s)); }
        assert!(supports(&json!({}), true) && supports(&json!({"parts": [part(1, "x", json!({"enable_support": "1"}))], "on_plate": 1}), true) && !supports(&json!({}), false));
    }
}
