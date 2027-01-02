//! "Make this a maker": a design of the design tool with some of its named sizes and texts left open becomes a maker file, and the files people
//! made themselves are kept beside the ones of the program. A file holds data only, and is read the same way as ours.
use crate::design::{Design, What};
use crate::recipe::Recipe;
use crate::text::Text;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Mutex;

/// Most makers of one's own.
const MOST: usize = 200;

/// What is to stay open: a named size, or "text:" and the step of a text.
#[derive(Deserialize)]
pub struct Pick {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub min: f64,
    #[serde(default)]
    pub max: f64,
}

/// A value that is nothing but a number and maybe a unit: the number in mm, and whether it is a length.
pub(crate) fn plain_value(formula: &str) -> Option<(f64, bool)> {
    let t = formula.trim();
    let (n, times, length) = if let Some(n) = t.strip_suffix("mm") { (n, 1.0, true) } else if let Some(n) = t.strip_suffix("in") { (n, 25.4, true) } else { (t, 1.0, false) };
    let v: f64 = n.trim().parse().ok().filter(|v: &f64| v.is_finite())?;
    Some((v * times, length))
}
fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// A number as people read it: 80, not 80.0.
fn shown(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 1e12 { json!(v as i64) } else { json!(v) }
}

/// What in this design could stay open, with limits to begin with.
pub fn candidates(d: &Design) -> Vec<Value> {
    let sizes = d.names.iter().filter_map(|(name, formula)| {
        let (v, length) = plain_value(formula)?;
        let label = d.labels.iter().find(|l| l.0 == *name).map_or_else(|| { let mut c = name.replace('_', " "); if let Some(f) = c.get_mut(0..1) { f.make_ascii_uppercase() } c }, |l| l.1.clone());
        let whole = !length && v.fract() == 0.0 && v >= 1.0;
        let (min, max) = if whole { (1.0, (v * 2.0).max(10.0)) } else { (round(v * 0.5), round((v * 2.0).max(v + 1.0))) };
        Some(json!({ "key": name, "label": label, "value": shown(round(v)), "kind": if length { "size" } else if whole { "count" } else { "slider" }, "min": shown(min), "max": shown(max) }))
    });
    let texts = d.steps.iter().filter_map(|s| match &s.what {
        What::Shape { text, .. } if !text.trim().is_empty() => Some(json!({ "key": format!("text:{}", s.id), "label": "Words", "value": text, "kind": "text" })),
        _ => None,
    });
    sizes.chain(texts).collect()
}

/// The maker file of this design.
pub fn write(d: &Design, name: &str, line: &str, picks: &[Pick]) -> Result<String, Text> {
    let name: String = name.trim().chars().filter(|c| !c.is_control()).take(40).collect();
    if name.is_empty() { return Err(Text::new("Give it a name.")) }
    if picks.is_empty() { return Err(Text::new("Leave at least one size or text open.")) }
    let all = candidates(d);
    let (mut questions, mut texts) = (Vec::new(), Vec::new());
    for p in picks {
        let c = all.iter().find(|c| c["key"] == p.key.as_str()).ok_or(Text::new("That is not in the design any more."))?;
        let label: String = p.label.trim().chars().take(40).collect();
        let label = if label.is_empty() { c["label"].as_str().unwrap_or("").to_string() } else { label };
        if let Some(step) = p.key.strip_prefix("text:").and_then(|s| s.parse::<u32>().ok()) {
            let key = format!("words{step}");
            questions.push(json!({ "key": key, "name": label, "section": "What it says", "kind": "text", "value": c["value"], "max": 100 }));
            texts.push(json!([step, key]));
            continue;
        }
        let value = c["value"].as_f64().unwrap_or(0.0);
        let (min, max) = if p.max > p.min { (p.min, p.max) } else { (c["min"].as_f64().unwrap_or(0.0), c["max"].as_f64().unwrap_or(0.0)) };
        // (a limit that was typed in inches is a hair beside the millimeters it means)
        let (min, max) = if min <= value + 0.02 && value - 0.02 <= max { (min.min(value), max.max(value)) } else { (min, max) };
        if !(min <= value && value <= max) { return Err(Text::new("\"%1%\" is %2% now: the limits have to take that in.").with(&label).with(value)) }
        questions.push(json!({ "key": p.key, "name": label, "section": "Size", "kind": c["kind"], "value": value.to_string(), "min": min, "max": max }));
    }
    // (the same design and name are the same maker)
    let design = serde_json::to_string(d).map_err(|_| Text::new("This design can't be written."))?;
    let id = design.bytes().chain(name.bytes()).fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    let line: String = line.trim().chars().filter(|c| !c.is_control()).take(100).collect();
    let file = json!({ "format": 1, "id": format!("own_{id:016x}"), "name": name, "line": if line.is_empty() { "A maker of your own".into() } else { line }, "words": [],
        "questions": questions, "variants": [{ "design": d, "texts": texts }] }).to_string();
    Recipe::read(file.as_bytes())?;
    Ok(file)
}

static OWN: Mutex<Vec<&'static Recipe>> = Mutex::new(Vec::new());
fn list_of() -> std::sync::MutexGuard<'static, Vec<&'static Recipe>> {
    OWN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Takes a file in, and says its id. One with the same id is replaced.
pub fn add(data: &[u8]) -> Result<&'static str, Text> {
    let r = Recipe::read(data)?;
    // (ours can't be taken over by a file)
    if crate::recipe::built_in().iter().any(|b| b.id == r.id) || makers::maker(r.id).is_some() { return Err(Text::new("A maker of that id is part of the program.")) }
    let mut own = list_of();
    let at = own.iter().position(|o| o.id == r.id);
    if at.is_none() && own.len() >= MOST { return Err(Text::new("There is no room for more makers of your own.")) }
    let r: &'static Recipe = Box::leak(Box::new(r));
    match at { Some(i) => own[i] = r, None => own.push(r) }
    Ok(r.id)
}
pub fn forget(id: &str) {
    list_of().retain(|o| o.id != id);
}
pub fn all() -> Vec<&'static Recipe> {
    list_of().clone()
}
