//! What Easy means: three qualities out of the presets a printer has, five strengths, five extras, and which of them are on now.
//!
//! A strength or an extra is a list of settings worked out from the preset of the maker, never fixed numbers: `rules`. Where several set the
//! same thing `Take` says which wins, in this one place. Intermediate, Compare and the web page use the same rules through `profile`.
//!
//! Nobody has broken a printed part of ours. Where a number comes from stands beside it: "source" is a measurement or a maker's preset,
//! "guess" is ours. The wiki page "Strength and time" names the sources.
use crate::{come_off, cost::{Local, clock}, middle, own, purpose};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize)]
pub struct Preset {
    pub name: String,
    pub layer: f64,
    #[serde(default)]
    pub system: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Quality {
    pub id: String,
    pub name: &'static str,
    pub layer: f64,
    pub preset: String,
}

/// Fine, Standard and Fast: the presets nearest to 0.3, 0.5 and 0.7 of the nozzle. Fewer when the printer has fewer; the
/// maker's presets go before one's own, and among equals the one without an extra word in its name.
pub fn qualities(presets: &[Preset], nozzle: f64) -> Vec<Quality> {
    let nozzle = if nozzle.is_finite() && nozzle > 0. { nozzle } else { 0.4 };
    let mut left: Vec<&Preset> = presets.iter().filter(|p| p.layer.is_finite() && p.layer > 0.).collect();
    if left.iter().any(|p| p.system) {
        left.retain(|p| p.system);
    }
    let mut out: Vec<Quality> = vec![];
    // Standard chooses first: it is the one most people want
    for (id, name, part) in [("standard", "Standard", 0.5), ("fine", "Fine", 0.3), ("fast", "Fast", 0.7)] {
        let std = out.iter().find(|q| q.id == "standard").map(|q| q.layer);
        let fits = |p: &&&Preset| match (id, std) {
            ("fine", Some(s)) => p.layer < s - 1e-6,
            ("fast", Some(s)) => p.layer > s + 1e-6,
            _ => true,
        };
        let far = |p: &Preset| ((p.layer - part * nozzle).abs() * 1e4).round() as i64;
        if let Some(p) = left.iter().filter(fits).min_by_key(|p| (far(p), p.name.len(), p.name.clone())) {
            out.push(Quality { id: id.into(), name, layer: p.layer, preset: p.name.clone() });
        }
    }
    out.sort_by(|a, b| a.layer.total_cmp(&b.layer));
    out
}

/// (id, name, what it is for)
pub const STRENGTHS: [(&str, &str, &str); 5] = [
    ("light", "Light", "Display and drafts"),
    ("standard", "Standard", "Everyday things"),
    ("strong", "Strong", "Hooks and brackets"),
    ("extra", "Extra strong", "Heavy loads"),
    ("impact", "Impact", "Takes knocks and drops"),
];
pub const EXTRAS: [(&str, &str, &str); 5] = [
    ("smooth", "Smooth look", "Even walls, seam at the back"),
    ("fit", "Exact fit", "Holes and pegs that fit"),
    ("water", "Watertight", "Planters and boxes that hold water"),
    ("quiet", "Quiet", "Gentle and slow, for the night"),
    ("tall", "Tall and thin", "Slower where it would swing"),
];
pub(crate) fn named(id: &str) -> &'static str {
    STRENGTHS.iter().chain(&EXTRAS).find(|x| x.0 == id).map_or("", |x| x.1)
}

/// The words for each setting that takes part: the engine's own, as Pro shows them. (key, name, unit, lowest and highest that can be typed)
const WORDS: [(&str, &str, &str, f64, f64); 39] = [
    ("wall_loops", "Wall loops", "", 1., 40.),
    ("sparse_infill_density", "Sparse infill density", "%", 0., 100.),
    ("sparse_infill_pattern", "Sparse infill pattern", "", 0., 0.),
    ("top_shell_layers", "Top shell layers", "", 0., 200.),
    ("bottom_shell_layers", "Bottom shell layers", "", 0., 200.),
    ("infill_wall_overlap", "Infill/wall overlap", "%", 0., 100.),
    ("staggered_inner_seams", "Staggered inner seams", "", 0., 0.),
    ("seam_position", "Seam position", "", 0., 0.),
    ("seam_slope_type", "Scarf joint seam (beta)", "", 0., 0.),
    ("fuzzy_skin", "Fuzzy skin", "", 0., 0.),
    ("precise_outer_wall", "Precise wall", "", 0., 0.),
    ("elefant_foot_compensation", "Elephant foot compensation", "mm", 0., 1.),
    ("outer_wall_speed", "Outer wall speed", "mm/s", 1., 1000.),
    ("inner_wall_speed", "Inner wall speed", "mm/s", 1., 1000.),
    ("sparse_infill_speed", "Sparse infill speed", "mm/s", 1., 1000.),
    ("internal_solid_infill_speed", "Internal solid infill speed", "mm/s", 1., 1000.),
    ("top_surface_speed", "Top surface speed", "mm/s", 1., 1000.),
    ("travel_speed", "Travel speed", "mm/s", 1., 1000.),
    ("default_acceleration", "Normal printing acceleration", "mm/s\u{b2}", 0., 50000.),
    ("outer_wall_acceleration", "Outer wall acceleration", "mm/s\u{b2}", 0., 50000.),
    ("inner_wall_acceleration", "Inner wall acceleration", "mm/s\u{b2}", 0., 50000.),
    ("top_surface_acceleration", "Top surface acceleration", "mm/s\u{b2}", 0., 50000.),
    ("travel_acceleration", "Travel acceleration", "mm/s\u{b2}", 0., 50000.),
    ("tall_slowdown", "Slow down tall prints", "", 0., 0.),
    // how supports come off (come_off.rs)
    ("support_type", "Support type", "", 0., 0.),
    ("support_style", "Support style", "", 0., 0.),
    ("support_thin_tips", "Thin tips", "", 0., 0.),
    ("support_thin_tip_diameter", "Tip diameter", "mm", 0.1, 5.),
    ("support_top_z_distance", "Top Z distance", "mm", 0., 2.),
    ("support_bottom_z_distance", "Bottom Z distance", "mm", 0., 2.),
    ("support_object_xy_distance", "Support/object XY distance", "mm", 0., 10.),
    ("support_interface_top_layers", "Top interface layers", "", 0., 20.),
    ("support_interface_spacing", "Top interface spacing", "mm", 0., 10.),
    ("support_interface_pattern", "Interface pattern", "", 0., 0.),
    ("support_remove_small_overhang", "Ignore small overhangs", "", 0., 0.),
    ("support_on_build_plate_only", "On build plate only", "", 0., 0.),
    ("support_interface_filament", "Support/raft interface filament", "", 0., 0.),
    ("support_filament", "Support/raft base filament", "", 0., 0.),
    ("independent_support_layer_height", "Independent support layer height", "", 0., 0.),
];
const MATERIAL: [(&str, &str, &str, f64, f64); 3] = [
    ("nozzle_temperature", "Nozzle temperature", "\u{b0}C", 150., 500.),
    ("fan_min_speed", "Min fan speed", "%", 0., 100.),
    ("additional_cooling_fan_speed", "Auxiliary fan speed", "%", 0., 100.),
];
/// read beside those that are set: what the rules look at
const READ: [&str; 6] = ["top_shell_thickness", "bottom_shell_thickness", "layer_height", "spiral_mode", "enable_support", "brim_type"];
const READ_MATERIAL: [&str; 4] = ["nozzle_temperature_range_high", "filament_is_support", "filament_soluble", "filament_adhesiveness_category"];
const SWITCHES: [&str; 6] = ["staggered_inner_seams", "precise_outer_wall", "support_thin_tips", "support_remove_small_overhang", "support_on_build_plate_only", "independent_support_layer_height"];
/// the engine's words that a rule or a preset can have here, as Pro says them
const SAID: [(&str, &str); 36] = [
    ("normal(auto)", "Normal (auto)"), ("tree(auto)", "Tree (auto)"), ("normal(manual)", "Normal (manual)"), ("tree(manual)", "Tree (manual)"), ("default", "Default"), ("snug", "Snug"), ("organic", "Organic"), ("tree_slim", "Tree Slim"), ("tree_strong", "Tree Strong"), ("tree_hybrid", "Tree Hybrid"),
    ("auto", "Default"), ("concentric", "Concentric"), ("spiralinset", "Spiral Inset"), ("rectilinear_interlaced", "Rectilinear Interlaced"),
    ("aligned_back", "Aligned back"), ("aligned", "Aligned"), ("nearest", "Nearest"), ("back", "Back"), ("random", "Random"), ("gyroid", "Gyroid"), ("grid", "Grid"), ("cubic", "Cubic"), ("line", "Line"),
    ("rectilinear", "Rectilinear"), ("zigzag", "Zig Zag"), ("crosszag", "Cross Zag"), ("lockedzag", "Locked Zag"), ("triangles", "Triangles"), ("tri-hexagon", "Tri-hexagon"), ("adaptivecubic", "Adaptive Cubic"),
    ("honeycomb", "Honeycomb"), ("crosshatch", "Cross Hatch"), ("none", "None"), ("external", "Contour"), ("off", "Off"), ("thin", "Thin parts"),
];

/// the settings of the print that a strength or an extra can set
pub fn keys() -> impl Iterator<Item = &'static str> { WORDS.iter().map(|w| w.0) }
/// what the engine is asked for: {"print": [keys], "filament": [keys]}
pub fn asked() -> Value {
    json!({"print": WORDS.iter().map(|w| w.0).chain(READ).collect::<Vec<_>>(), "filament": MATERIAL.iter().map(|w| w.0).chain(READ_MATERIAL).collect::<Vec<_>>()})
}

/// A setting as the engine has it: a text for each nozzle or kind of nozzle, most have one.
type Texts = Vec<String>;
pub(crate) fn texts(v: &Value) -> Texts {
    match v {
        Value::Array(l) => l.iter().map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_string)).collect(),
        Value::String(t) => vec![t.clone()],
        Value::Null => vec![],
        x => vec![x.to_string()],
    }
}
fn num(t: &str) -> Option<f64> {
    t.trim_end_matches('%').trim().parse().ok().filter(|v: &f64| v.is_finite())
}
/// "15%", "15 %" and "15.0" are the same
fn alike(a: &Texts, b: &Texts) -> bool {
    let one = |a: &str, b: &str| match (num(a), num(b)) { (Some(a), Some(b)) => (a - b).abs() < 1e-6, _ => a == b };
    // a list of one stands for all
    let n = a.len().max(b.len());
    !a.is_empty() && !b.is_empty() && (0..n).all(|i| one(a.get(i).unwrap_or(&a[0]), b.get(i).unwrap_or(&b[0])))
}
fn plain(v: f64) -> String {
    let t = format!("{v:.3}");
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// One of the engine's lists of settings: that of the print, or that of one material.
struct Set<'a>(&'a Value);
impl Set<'_> {
    fn preset(&self, k: &str) -> Texts {
        // the switch of Easy turns on trees: they are what the supports start from then
        let k_now = |k: &str| texts(&self.0[k]["v"]).first().cloned().unwrap_or_default();
        if k == "support_type" && k_now("enable_support") == "1" && k_now(k) == "tree(auto)" { return vec!["tree(auto)".into()] }
        texts(&self.0[k]["p"])
    }
    fn now(&self, k: &str) -> Texts { texts(&self.0[k]["v"]) }
    fn first(&self, k: &str) -> Option<f64> { self.preset(k).first().and_then(|t| num(t)) }
}

/// What a rule does with a number when another one wants it too. More walls beat fewer, slower beats faster, hotter beats colder, less air beats
/// more. `Is` belongs to one rule only (there is a test for that).
/// So Watertight wins over Light: it needs its four walls and the closed bottom, only the infill stays light. And Quiet wins over the quality
/// Fast: its speeds are parts of that preset's, the thick layers stay.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Take { More, Less, Is }

struct Rule { key: &'static str, take: Take, to: Texts, by: &'static str }

/// each number of the preset made to another one; nothing when one of them is none
fn each(p: &Texts, f: impl Fn(f64) -> f64) -> Option<Texts> {
    if p.is_empty() { return None }
    p.iter().map(|t| num(t).map(|v| format!("{}{}", plain(f(v)), if t.ends_with('%') { "%" } else { "" }))).collect()
}
/// a part of the speed, not below `least`, never faster than it was
fn slower(part: f64, least: f64, step: f64) -> impl Fn(f64) -> f64 {
    move |v| v.min(((v * part / step).round() * step).max(least))
}

/// infill that is about equally strong whichever way it is hit
const ALL_WAYS: [&str; 11] = ["gyroid", "cubic", "adaptivecubic", "quartercubic", "3dhoneycomb", "crosshatch", "tpmsd", "tpmsfk", "lateral-honeycomb", "lateral-lattice", "supportcubic"];

/// the pattern a strength prints with: Impact takes one that is strong from every side, unless the preset has such a one
fn pattern_of(id: &str, p: &Set) -> usize {
    let has = p.preset("sparse_infill_pattern").first().cloned().unwrap_or_default();
    crate::infill::index(if id == "impact" && !ALL_WAYS.contains(&has.as_str()) { "gyroid" } else { &has })
}

fn walls_of(id: &str, w: f64) -> f64 {
    match id { "light" => w.clamp(1., 2.), "strong" | "impact" => (w + 2.).max(4.), "extra" => (w + 4.).max(6.), _ => w }
}
fn infill_of(id: &str, i: f64) -> f64 {
    let strong = (i * 2.).clamp(30., 60.).max(i);
    match id {
        "light" => i.min(10.),
        "strong" => strong,
        // guess: the makers' own have 20 to 30 %; more than Strong it has to be
        "extra" => ((i * 2.5 / 5.).round() * 5.).clamp(40., 70.).max(strong),
        // source for "much": 60 % took half to twice as much energy as 30 % (Charpy, PLA, ABS, PC); guess: that it is these numbers
        "impact" => (i * 4.).clamp(50., 60.).max(i),
        _ => i,
    }
}

/// The settings of one strength or extra for the print. Nothing is ever weaker than the maker's preset, but for Light.
fn rules(id: &'static str, p: &Set) -> Vec<Rule> {
    let mut l: Vec<Rule> = vec![];
    let vase = p.now("spiral_mode").first().is_some_and(|t| t == "1");
    let mut add = |key: &'static str, take: Take, to: Option<Texts>| if let Some(to) = to { l.push(Rule { key, take, to, by: id }); };
    let speed = |key: &str, part: f64, least: f64| each(&p.preset(key), slower(part, least, 5.));
    // an acceleration of 0 stands for the usual one, one in % follows another
    let gentle = |key: &str, part: f64| {
        let l = p.preset(key);
        if l.iter().any(|t| t.ends_with('%')) { return None }
        let usual = p.preset("default_acceleration");
        let l: Texts = l.iter().enumerate().map(|(i, t)| if num(t) == Some(0.) { usual.get(i).or(usual.first()).cloned().unwrap_or_default() } else { t.clone() }).collect();
        each(&l, slower(part, 500., 100.)).filter(|t| t.iter().all(|t| num(t).is_some_and(|v| v > 0.)))
    };
    // Layers the engine really prints: it adds some until the thickness is reached. None at all is meant so, and hundreds mean "all solid".
    let layer = p.first("layer_height").filter(|h| *h > 0.01).unwrap_or(0.2);
    let closed = |key: &str| p.first(key).filter(|n| *n > 0. && *n < 100.).map(|n| n.max((p.first(&key.replace("layers", "thickness")).unwrap_or(0.) / layer - 1e-6).ceil()));
    let whole = |v: f64| Some(vec![plain(v)]);

    // with the vase on there is one wall and no infill
    if !vase {
        match id {
            "light" | "strong" | "extra" | "impact" => {
                let take = if id == "light" { Take::Is } else { Take::More };
                add("wall_loops", take, each(&p.preset("wall_loops"), |w| walls_of(id, w)));
                add("sparse_infill_density", take, each(&p.preset("sparse_infill_density"), |i| infill_of(id, i)));
            }
            // source: Prusa's leak test. PLA and PETG held with four walls, ABS and ASA with two
            "water" => add("wall_loops", Take::More, each(&p.preset("wall_loops"), |w| w.max(4.))),
            _ => {}
        }
        // guess, near the makers' own: Elegoo's strong preset has 6 and 5 layers for 5 and 3
        if id == "extra" || id == "impact" { add("top_shell_layers", Take::More, closed("top_shell_layers").and_then(|n| whole(n + 1.))); }
        if id == "impact" && infill_of(id, p.first("sparse_infill_density").unwrap_or(0.)) < 95. && !p.preset("sparse_infill_pattern").first().is_none_or(|t| ALL_WAYS.contains(&t.as_str())) {
            // guess: a knock comes from any side
            add("sparse_infill_pattern", Take::Is, Some(vec!["gyroid".into()]));
        }
        if id == "smooth" { add("top_shell_layers", Take::More, closed("top_shell_layers").and_then(|n| whole(n.max((1. / layer - 1e-6).ceil())))); }   // source: what Bambu's presets have, 1.0 mm
        if id == "smooth" && !p.preset("seam_position").first().is_none_or(|t| t.contains("back")) { add("seam_position", Take::Is, Some(vec!["aligned_back".into()])); }
        if id == "water" {
            // source: Prusa, it leaks at the seams, and where closed layers meet the walls ("25 to 35 %")
            add("infill_wall_overlap", Take::More, each(&p.preset("infill_wall_overlap"), |v| v.max(25.)));
            if !p.preset("staggered_inner_seams").is_empty() { add("staggered_inner_seams", Take::Is, Some(vec!["1".into()])); }
        }
        if id == "fit" {
            // the engine takes it with inner walls first only; Classic and Arachne both
            if p.preset("precise_outer_wall").len() == 1 { add("precise_outer_wall", Take::Is, Some(vec!["1".into()])); }
            // what works against it, if the preset has it on
            if p.preset("seam_slope_type").first().is_some_and(|t| t == "all") { add("seam_slope_type", Take::Is, Some(vec!["external".into()])); }
        }
    }
    if ["extra", "impact", "water"].contains(&id) { add("bottom_shell_layers", Take::More, closed("bottom_shell_layers").and_then(|n| whole((n + if id == "water" { 0. } else { 2. }).max(5.)))); }
    match id {
        // source: PLA printed upright lost 15 to 22 % from 20 to 80 mm/s; half is what Creality's strong preset does, Bambu goes down to 60
        "extra" | "impact" => { add("outer_wall_speed", Take::Less, speed("outer_wall_speed", 0.5, 50.)); if !vase { add("inner_wall_speed", Take::Less, speed("inner_wall_speed", 2. / 3., 50.)); } }
        // source: the "High Quality" presets of Bambu (60 mm/s, 2000 mm/s², upper surface 150)
        "smooth" => { add("outer_wall_speed", Take::Less, speed("outer_wall_speed", 0.3, 50.)); add("outer_wall_acceleration", Take::Less, gentle("outer_wall_acceleration", 0.4)); if !vase { add("top_surface_speed", Take::Less, speed("top_surface_speed", 0.75, 50.)); } }
        // source: Creality's "High Quality" (80)
        "fit" => {
            add("outer_wall_speed", Take::Less, speed("outer_wall_speed", 0.4, 50.)); add("outer_wall_acceleration", Take::Less, gentle("outer_wall_acceleration", 0.4));
            // the maker knows the first layer of the printer; guess where there is nothing
            if p.first("elefant_foot_compensation") == Some(0.) { add("elefant_foot_compensation", Take::More, whole(0.1)); }
            if p.preset("fuzzy_skin").first().is_some_and(|t| !["none", "disabled_fuzzy"].contains(&t.as_str())) { add("fuzzy_skin", Take::Is, Some(vec!["none".into()])); }
        }
        // guess. The one preset for this among all makers' (LH Stinger) moves at 200 mm/s
        "quiet" => {
            for k in ["outer_wall_speed", "inner_wall_speed", "sparse_infill_speed", "internal_solid_infill_speed", "top_surface_speed"] { add(k, Take::Less, speed(k, 0.5, 40.)); }
            add("travel_speed", Take::Less, speed("travel_speed", 0.4, 100.));
            for k in ["default_acceleration", "outer_wall_acceleration", "inner_wall_acceleration", "top_surface_acceleration", "travel_acceleration"] {
                // 0 follows the usual one, which gets gentler itself
                if p.preset(k).iter().all(|t| num(t).is_some_and(|v| v > 0.)) { add(k, Take::Less, gentle(k, 0.4)); }
            }
        }
        "tall" => if !p.preset("tall_slowdown").is_empty() { add("tall_slowdown", Take::Is, Some(vec!["thin".into()])) },
        _ => {}
    }
    l
}

/// Where layers hold together best, as far as somebody measured it (source: CNC Kitchen, standing samples of PLA and PETG; ABS from a curve
/// through samples between 220 and 260 °C). Hotter than that they hold worse. Nothing is known here for the others.
fn best_heat(kind: &str) -> Option<f64> {
    let is = |t: &str| kind == t || kind.starts_with(&format!("{t}-")) || kind.starts_with(&format!("{t} "));
    if is("PLA") { Some(230.) } else if is("PETG") { Some(245.) } else if is("ABS") { Some(231.) } else { None }
}
/// `others`: the most that another loaded material stands. The engine refuses to print two together when one is hotter than the other may get.
fn rules_of_material(id: &'static str, p: &Set, kind: &str, others: f64) -> Vec<Rule> {
    let mut l: Vec<Rule> = vec![];
    let mut add = |key: &'static str, take: Take, to: Option<Texts>| if let Some(to) = to { l.push(Rule { key, take, to, by: id }); };
    let kind = kind.to_uppercase();
    // not past the best that was measured nor past what the filament stands, and never colder than the maker's
    let hotter = |by: f64| { let top = best_heat(&kind)?.min(p.first("nozzle_temperature_range_high").filter(|v| *v > 0.)?).min(others); each(&p.preset("nozzle_temperature"), |v| v.max((v + by).min(top))) };
    match id {
        "impact" => {
            add("nozzle_temperature", Take::More, hotter(10.));
            // Guess: half. (Measured is only PLA: 10 to 12 % more across the layers without a fan, but its overhangs need the air.)
            // This is the fan of long layers. Below `slow_down_layer_time` the engine takes `fan_max_speed` (CoolingBuffer.cpp, "layer_time <
            // slow_down_layer_time"), and overhangs and bridges have `overhang_fan_speed`: both stay as they are.
            if ["PETG", "ABS", "ASA"].iter().any(|t| kind.starts_with(t)) { add("fan_min_speed", Take::Less, each(&p.preset("fan_min_speed"), |v| (v / 2.).floor())); }
        }
        "water" => add("nozzle_temperature", Take::More, hotter(5.)),   // source: Prusa, "5 to 10 °C more"
        // the loud one beside the plate. Slower prints need less of it. Guess: half
        "quiet" => if kind.starts_with("PLA") { add("additional_cooling_fan_speed", Take::Less, each(&p.preset("additional_cooling_fan_speed"), |v| (v / 2.).round())) },
        _ => {}
    }
    l
}

/// What comes out of all that is chosen: key -> (values, which choice they come from). The strength comes first.
type Wanted = BTreeMap<&'static str, (Texts, &'static str)>;
fn join(all: Vec<Rule>, p: &Set) -> Wanted {
    let mut out: Wanted = BTreeMap::new();
    for r in all {
        let Some((is, by)) = out.get_mut(r.key) else { out.insert(r.key, (r.to, r.by)); continue };
        let n = is.len().max(r.to.len());
        let at = |l: &Texts, i: usize| l.get(i).or(l.first()).cloned().unwrap_or_default();
        let new: Texts = (0..n).map(|i| {
            let (a, b) = (at(is, i), at(&r.to, i));
            match (r.take, num(&a), num(&b)) { (Take::More, Some(x), Some(y)) => if y > x { b } else { a }, (Take::Less, Some(x), Some(y)) => if y < x { b } else { a }, _ => b }
        }).collect();
        if !alike(&new, is) { (*is, *by) = (new, r.by); }
    }
    // what the preset does already is no change
    out.retain(|k, x| !p.preset(k).is_empty() && !alike(&x.0, &p.preset(k)));
    out
}

/// What the person chose. No strength: nobody said, or it is none of the five.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub strength: String,
    pub extras: Vec<String>,
    /// What it is for (purpose.rs), or nothing. It chose a strength and extras once; what is chosen after that counts.
    pub purpose: String,
    /// How supports come off: "easy" ("easyflat" when it was chosen for a large flat underside, "easyplate" when everything that hangs has the
    /// plate below it, "easyflatplate"), "smooth", "other2" (from filament 2), or nothing: as the preset. What the shape was like stays in it:
    /// another part on the plate must not change what was chosen.
    pub come: String,
}
impl Choice {
    pub fn read(v: &Value) -> Choice {
        let known = |l: &[(&str, &str, &str)], t: &str| l.iter().any(|x| x.0 == t);
        // "impact+water", as the project keeps it, or the two apart
        let (all, on): (&str, Vec<&str>) = match v.as_str() { Some(t) => (t.split('+').next().unwrap_or(""), t.split('+').collect()), None => (v["strength"].as_str().unwrap_or(""), v["extras"].as_array().into_iter().flatten().filter_map(Value::as_str).collect()) };
        let used = match v.as_str() { Some(t) => t.split('+').find_map(|w| w.strip_prefix("for")).unwrap_or(""), None => v["for"].as_str().unwrap_or("") };
        let come = match v.as_str() { Some(t) => t.split('+').find_map(|w| w.strip_prefix("come")).unwrap_or(""), None => v["come"].as_str().unwrap_or("") };
        let come = if ["easy", "easyflat", "easyplate", "easyflatplate", "smooth"].contains(&come) || come.strip_prefix("other").is_some_and(|n| n.parse::<usize>().is_ok_and(|n| n > 0 && n < 100)) { come } else { "" };
        Choice { come: come.into(), purpose: purpose::of(used).map_or("", |p| p.id).into(), strength: Some(all).filter(|t| known(&STRENGTHS, t)).unwrap_or("").into(), extras: EXTRAS.iter().filter(|x| on.contains(&x.0)).map(|x| x.0.into()).collect() }
    }
    fn write(&self) -> Value { let mut v = json!({"strength": self.strength, "extras": self.extras}); if !self.come.is_empty() { v["come"] = json!(self.come); } if !self.purpose.is_empty() { v["for"] = json!(self.purpose); } v }
    pub fn text(&self) -> String {
        let (come, used) = (format!("come{}", self.come), format!("for{}", self.purpose));
        std::iter::once(&self.strength).chain(&self.extras).chain((!self.come.is_empty()).then_some(&come)).chain((!self.purpose.is_empty()).then_some(&used)).map(String::as_str).collect::<Vec<_>>().join("+")
    }
    /// which of the ways of come_off.rs
    fn way(&self) -> &'static str { match self.come.as_str() { "" => "balanced", "smooth" => "smooth", t if t.starts_with("easy") => "easy", _ => "other" } }
    fn ids(&self) -> impl Iterator<Item = &'static str> {
        STRENGTHS.iter().filter(|x| x.0 == self.strength).chain(EXTRAS.iter().filter(|x| self.extras.iter().any(|e| e == x.0))).map(|x| x.0)
    }
    /// "Strong + Watertight"
    fn said(&self) -> String {
        self.ids().map(named).collect::<Vec<_>>().join(" + ")
    }
}

/// All settings the choice asks for: of the print (material None), and of each material. Only what differs from the preset.
struct Lists<'a> { print: Set<'a>, materials: Vec<(&'a str, &'a str, Set<'a>)>, state: &'a Value }

/// (id of come_off.rs or "other", name): what a line of the supports comes from
const OTHER: &str = "From the other filament";
fn way_name(way: &str) -> &'static str { come_off::WAYS.iter().find(|w| w.0 == way).map_or(OTHER, |w| w.1) }
impl<'a> Lists<'a> {
    fn of(state: &'a Value) -> Lists<'a> {
        let mut materials: Vec<(&str, &str, Set)> = vec![];
        for f in state["filaments"].as_array().into_iter().flatten() {
            let name = f["name"].as_str().unwrap_or("");
            // the same material in several slots is one
            if !materials.iter().any(|m| m.0 == name) { materials.push((name, f["type"].as_str().unwrap_or(""), Set(&f["values"]))); }
        }
        Lists { print: Set(&state["print"]), materials, state }
    }
    /// the filament in a slot, from 1, as come_off.rs wants it
    fn filament(&self, slot: usize) -> Option<come_off::Filament> {
        let f = self.state["filaments"].get(slot.checked_sub(1)?)?;
        let p = |k: &str| texts(&f["values"][k]["p"]).first().cloned().unwrap_or_default();
        Some(come_off::Filament { kind: f["type"].as_str().unwrap_or("").into(), support: p("filament_is_support") == "1", soluble: p("filament_soluble") == "1", family: num(&p("filament_adhesiveness_category")).unwrap_or(0.) as i64 })
    }
    /// the slot of the parts, and another one whose material comes off it, if there is one
    fn part(&self) -> usize { self.state["part"].as_u64().filter(|n| *n > 0).unwrap_or(1) as usize }
    fn other(&self) -> Option<usize> {
        let part = self.filament(self.part())?;
        (1..=self.state["filaments"].as_array().map_or(0, Vec::len)).find(|n| *n != self.part() && self.filament(*n).is_some_and(|f| come_off::pair(&part, &f) == come_off::Pair::Apart))
    }
    fn come(&self, c: &Choice) -> Vec<Rule> {
        if c.come.is_empty() { return vec![] }
        let of = |k: &str| if k == "nozzle_diameter" { self.state["nozzle"].as_f64().map(plain) } else { self.print.preset(k).first().cloned() };
        let shape = come_off::Shape { flat: c.come.contains("flat").then_some(f64::MAX), plate_below: c.come.ends_with("plate").then_some(true) };
        let other = c.come.strip_prefix("other").and_then(|n| n.parse::<usize>().ok()).and_then(|n| Some((n, self.filament(n)?)));
        if c.way() == "other" && other.is_none() { return vec![] }   // that filament is not loaded any more
        let part = self.filament(self.part()).unwrap_or_default();
        come_off::rules(if c.way() == "other" { "smooth" } else { c.way() }, &of, &part, shape, other.as_ref().map(|o| (o.0, &o.1))).into_iter().map(|w| Rule { key: w.key, take: Take::Is, to: vec![w.to], by: way_name(c.way()) }).collect()
    }
    fn wanted(&self, c: &Choice) -> Vec<Wanted> {
        let mut l = vec![join(c.ids().flat_map(|id| rules(id, &self.print)).chain(self.come(c)).collect(), &self.print)];
        l.extend(self.materials.iter().map(|m| {
            // one that is too hot for another already is none of our business
            let now = m.2.first("nozzle_temperature").unwrap_or(0.);
            let others = self.materials.iter().filter(|o| o.0 != m.0).filter_map(|o| o.2.first("nozzle_temperature_range_high")).filter(|h| *h >= now).fold(f64::MAX, f64::min);
            join(c.ids().flat_map(|id| rules_of_material(id, &m.2, m.1, others)).collect(), &m.2)
        }));
        l
    }
    fn set(&self, i: usize) -> &Set<'a> { if i == 0 { &self.print } else { &self.materials[i - 1].2 } }
}

fn words(i: usize, key: &str) -> Option<&'static (&'static str, &'static str, &'static str, f64, f64)> {
    if i == 0 { WORDS.iter().find(|w| w.0 == key) } else { MATERIAL.iter().find(|w| w.0 == key) }
}
pub(crate) fn say(key: &str, t: &Texts) -> String {
    let one = |t: &str| {
        if SWITCHES.contains(&key) { return if t == "1" || t == "true" { "On".to_string() } else { "Off".into() } }
        if let Some(v) = num(t) { return plain(v) }
        SAID.iter().find(|s| s.0 == t).map_or_else(|| t.replace(['_', '-'], " "), |s| s.1.into())
    };
    let mut l: Vec<String> = t.iter().map(|t| one(t)).collect();
    l.dedup();
    l.join(" / ")
}

/// The strength that the numbers are, when nobody said it: a project of another program, or of a version before this one.
fn guess(all: &Lists) -> String {
    let is = |id: &str| {
        let w = all.wanted(&Choice { strength: id.into(), ..Choice::default() });
        ["wall_loops", "sparse_infill_density"].iter().all(|k| alike(&all.print.now(k), w[0].get(k).map_or(&all.print.preset(k), |x| &x.0)))
            && w.iter().enumerate().all(|(i, w)| w.iter().all(|(k, x)| alike(&all.set(i).now(k), &x.0)))
    };
    ["standard", "strong", "light", "extra", "impact"].into_iter().find(|id| is(id)).unwrap_or("").into()
}

/// Everything about the strengths and extras. `q`: {"state": what the engine said (`strength.values`), "choice": {"strength", "extras"}, "facts":
/// {strength: {"time", "grams"}} of this plate as far as it is known, "tag": the country, "act": what the person does, or nothing}.
///
/// "choice" may also be one text, "impact+water": that is how the project keeps it ("text" in the answer to an act).
///
/// The answer: the cards, the extras, the lines of "What changes", the sentence for the folded row, and notes (`at`: under the strengths, the extras or the lines). With an act also "set": what the
/// engine gets, "choice": what is chosen then, and "lost": values set by hand that go with it (the person is asked first).
///
/// Acts: {"strength": id}; {"extra": id, "on"}; {"line": key, "of": material or "", "to": "on" | "off" | a number}; {"come": "easy" | "balanced" | "smooth" | "other2", "flat": the
/// largest level underside in the air in mm², "plate_below": only the plate is under what hangs}; {"put": true}: the choice again on other presets; {"take": true}: its values away before other presets come.
pub fn profile(q: &Value) -> Value {
    let all = Lists::of(&q["state"]);
    let said = Choice::read(&q["choice"]);
    let vase = all.print.now("spiral_mode").first().is_some_and(|t| t == "1");
    let chosen = if said.strength.is_empty() && !vase { Choice { strength: guess(&all), ..said } } else { said };
    let wanted = all.wanted(&chosen);
    let mut out = shown(&all, &chosen, &wanted, vase, q);
    let act = &q["act"];
    if act.is_object() {
        match acted(&all, &chosen, &wanted, act) {
            Ok(a) => for (k, v) in a.as_object().into_iter().flatten() { out[k] = v.clone(); },
            Err(e) => out["error"] = json!(e),
        }
    }
    out
}

/// the engine puts " (modified)" before the name of a changed preset; here every line says that something is changed
fn plain_name_of(t: &str) -> String { t.replace(" (modified)", "") }

fn lines(all: &Lists, wanted: &[Wanted]) -> Vec<Value> {
    let many = all.materials.len() > 1;
    let mut l = vec![];
    for (i, w) in wanted.iter().enumerate() {
        let order = |k: &str| if i == 0 { WORDS.iter().position(|w| w.0 == k) } else { MATERIAL.iter().position(|w| w.0 == k) };
        let mut keys: Vec<_> = w.iter().collect();
        keys.sort_by_key(|(k, _)| order(k));
        for (key, (to, by)) in keys {
            let (set, Some(word)) = (all.set(i), words(i, key)) else { continue };
            let (now, was) = (set.now(key), set.preset(key));
            let state = if alike(&now, to) { "on" } else if alike(&now, &was) { "off" } else { "hand" };
            let of = if i == 0 { "" } else { all.materials[i - 1].0 };
            let plain_name = middle::GROUPS.iter().flat_map(|g| g.defs.iter().map(move |d| (g.id, d))).find(|(_, d)| d.keys.contains(key));
            l.push(json!({"key": key, "of": of, "name": if many && i > 0 { format!("{}, {}", word.1, of.split(" @").next().unwrap_or(of)) } else { word.1.into() }, "plain": plain_name.map(|(g, d)| if g == "speed" { format!("{}, speed", d.name) } else { d.name.to_string() }), "group": plain_name.map(|(g, _)| g),
                "was": say(key, &was), "to": say(key, to), "now": say(key, &now), "unit": word.2, "number": word.4 > 0., "by": if named(by).is_empty() { by } else { named(by) }, "come": key.starts_with("support_") || *key == "independent_support_layer_height", "state": state,
                // a material can say something for itself, and then that is what is printed
                "own": plain_name_of(all.set(i).0[*key]["own"].as_str().unwrap_or(""))}));
        }
    }
    l
}

fn shown(all: &Lists, c: &Choice, wanted: &[Wanted], vase: bool, q: &Value) -> Value {
    let one_wall = "With the vase on there is one wall and no infill.";
    let local = Local::of(q["tag"].as_str().unwrap_or(""));
    // parts that bring their own walls and infill: none of the five is what is printed
    let (every, mine) = (!vase && own::every(&q["state"]), if vase { Value::Null } else { own::said(&q["state"], &c.strength) });
    let cards: Vec<Value> = STRENGTHS.iter().map(|(id, name, line)| {
        let f = &q["facts"][*id];
        let known = match (f["time"].as_f64(), f["grams"].as_f64()) { (Some(t), Some(g)) if t > 0. => format!("{} \u{b7} {} g", clock(t), local.short(g, if g < 10. { 1 } else { 0 })), _ => String::new() };
        json!({"id": id, "name": name, "line": line, "walls": walls_of(id, all.print.first("wall_loops").unwrap_or(0.)), "infill": infill_of(id, all.print.first("sparse_infill_density").unwrap_or(0.)), "pattern": pattern_of(id, &all.print), "on": !vase && !every && c.strength == *id, "known": known})
    }).collect();
    let extras: Vec<Value> = EXTRAS.iter().filter(|x| x.0 != "tall" || !all.print.preset("tall_slowdown").is_empty()).map(|(id, name, line)| {
        let on = c.extras.iter().any(|e| e == id);
        let nothing = Choice { extras: vec![(*id).into()], ..Choice::default() };
        let off = if vase && *id == "water" { one_wall } else { "" };
        let done = off.is_empty() && all.wanted(&nothing).iter().all(BTreeMap::is_empty);
        json!({"id": id, "name": name, "line": line, "on": on, "off": off, "note": if done { "The preset does all of this already." } else { "" }})
    }).collect();
    let lines = lines(all, wanted);
    let come_changed = lines.iter().any(|l| l["come"] == true && l["state"] != "on");
    let changed = lines.iter().any(|l| l["come"] != true && l["state"] != "on") || c.strength == "standard" && ["wall_loops", "sparse_infill_density"].iter().any(|k| !vase && !wanted[0].contains_key(k) && !alike(&all.print.now(k), &all.print.preset(k)));
    let count = lines.iter().filter(|l| l["state"] != "off").count();
    let settings = |n: usize| format!("{n} {} changed", if n == 1 { "setting" } else { "settings" });
    let name = if c.strength.is_empty() && !vase { format!("{} walls, {} % infill", say("wall_loops", &all.print.now("wall_loops")), say("sparse_infill_density", &all.print.now("sparse_infill_density"))) } else { named(&c.strength).to_string() };
    let title = if vase { if c.extras.is_empty() { "Vase: one wall, no infill".to_string() } else { format!("Vase + {}", Choice { extras: c.extras.clone(), ..Choice::default() }.said()) } }
        else if c.extras.is_empty() && c.strength == "standard" && c.come.is_empty() && !changed { "Standard strength, no extras".into() }
        else { let more = Choice { extras: c.extras.clone(), ..Choice::default() }.said(); format!("{name}{}{more}{}", if more.is_empty() { "" } else { " + " }, if changed && !c.strength.is_empty() { ", changed" } else { "" }) };
    let (title, name) = if every { let t = mine["short"].as_str().unwrap_or("").to_string(); (if c.extras.is_empty() { t.clone() } else { format!("{t} + {}", Choice { extras: c.extras.clone(), ..Choice::default() }.said()) }, t) } else { (title, name) };
    let supports = own::supports(&q["state"], all.print.now("enable_support").first().is_some_and(|t| t == "1"));
    let title = if c.come.is_empty() || !supports { title } else { format!("{title} + {}{}", way_name(c.way()), if come_changed { ", changed" } else { "" }) };
    let mut notes: Vec<Value> = vec![];
    let mut note = |at: &str, text: String| notes.push(json!({"at": at, "text": text}));
    let brittle = all.materials.iter().any(|m| m.1.to_uppercase().starts_with("PLA"));
    if c.strength == "impact" && !vase && brittle { note("strength", "PLA breaks without warning. PETG, ASA or TPU takes knocks much better.".into()); }
    if c.extras.iter().any(|e| e == "water") && !vase {
        if c.strength == "light" { note("extras", "Watertight needs its walls, so Light only saves infill here.".into()); }
        note("extras", "Try it with water before you rely on it. Not for food or drink.".into());
    }
    match c.way() {
        "easy" if c.come.contains("flat") => note("come", "The underside is large and flat, so it gets straight supports with an open top.".into()),
        "easy" => note("come", "The underside gets a little rougher than with a closed layer.".into()),
        "other" => note("come", "Each layer with both filaments needs a change, which takes time and material.".into()),
        _ => {}
    }
    match q["state"]["own"].as_u64().filter(|_| mine.is_null()).unwrap_or(0) { 0 => {}, 1 => note("lines", "1 part has values of its own and keeps them.".into()), n => note("lines", format!("{n} parts have values of their own and keep them.")) }
    // how supports come off: only when there are some. The fourth way only with a second filament that doesn't weld to the first
    let mut ways: Vec<Value> = come_off::WAYS.iter().map(|(id, name, line)| json!({"id": id, "name": name, "line": line, "on": c.way() == *id})).collect();
    if let Some(n) = c.come.strip_prefix("other").and_then(|n| n.parse().ok()).filter(|n| all.filament(*n).is_some()).or_else(|| all.other()) {
        let kind = |n: usize| all.filament(n).map(|f| f.kind).unwrap_or_default();
        ways.push(json!({"id": format!("other{n}"), "name": OTHER, "line": if all.filament(n).is_some_and(|f| f.soluble) { format!("{}, filament {n}: it dissolves", kind(n)) } else { format!("{}, filament {n}: it doesn't weld to {}", kind(n), kind(all.part())) }, "on": c.way() == "other"}));
    }
    // what it is for: what each use would choose, and how the filament of the parts stands it
    let kind = all.filament(all.part()).map(|f| f.kind).unwrap_or_default();
    let with = |strength: &str, extras: &[String]| { let w = if vase { 1. } else { walls_of(strength, all.print.first("wall_loops").unwrap_or(0.)) }; format!("{}, {} {}{}", named(strength), plain(w), if w == 1. { "wall" } else { "walls" }, extras.iter().map(|e| format!(", {}", named(e).to_lowercase())).collect::<String>()) };
    let uses: Vec<Value> = purpose::PURPOSES.iter().map(|p| {
        let of = purpose::stands(p.id, &kind);
        let filament = of.map_or(String::new(), |(s, why)| match s { purpose::Stand::Poor => format!("{kind} is a poor choice for it. {why}"), _ if why.is_empty() => String::new(), _ => format!("{kind}: {}{}", why[..1].to_lowercase(), &why[1..]) });
        json!({"id": p.id, "name": p.name, "line": p.line, "icon": p.icon, "on": c.purpose == p.id, "with": format!("{}{}", with(p.strength, &p.extras.iter().map(|e| e.to_string()).collect::<Vec<_>>()), if p.quality == "fast" { ", thick layers" } else { "" }), "filament": filament, "poor": of.is_some_and(|x| x.0 == purpose::Stand::Poor)})
    }).collect();
    let use_line = if c.purpose.is_empty() { String::new() } else { format!("{}{}", if c.strength.is_empty() { name.to_string() } else { with(&c.strength, &c.extras) }, if purpose::stands(&c.purpose, &kind).is_some_and(|x| x.0 == purpose::Stand::Poor) { format!(". Not with {kind}") } else { String::new() }) };
    json!({"for": c.purpose, "uses": uses, "use_line": use_line, "come": if supports { json!(ways) } else { json!([]) }, "come_changed": come_changed, "supports": supports, "own": mine, "strength": if every { "" } else { &c.strength }, "extras_on": c.extras, "cards": cards, "strengths_off": if vase { one_wall } else { "" }, "extras": extras, "lines": lines, "changed": changed, "title": title, "name": format!("{name}{}", if changed { ", changed" } else { "" }),
        "count": if count == 0 { String::new() } else { settings(count) }, "notes": notes})
}

fn acted(all: &Lists, c: &Choice, wanted: &[Wanted], act: &Value) -> Result<Value, String> {
    let mut to: Vec<BTreeMap<String, Texts>> = vec![BTreeMap::new(); wanted.len()];
    let mut next = c.clone();
    let mut lost: Vec<Value> = vec![];
    let is = |i: usize, k: &str, t: &Texts| alike(&all.set(i).now(k), t);
    let preset = |i: usize, k: &str| all.set(i).preset(k);
    if let Some(key) = act["line"].as_str() {
        let of = act["of"].as_str().unwrap_or("");
        let i = if of.is_empty() { 0 } else { 1 + all.materials.iter().position(|m| m.0 == of).ok_or("That material is not loaded any more.")? };
        let ours = wanted[i].get(key);
        let t = match act["to"].as_str().unwrap_or("") {
            "on" => ours.map(|x| x.0.clone()).ok_or("That is not set by a choice any more.")?,
            "off" => preset(i, key),
            text => {
                let w = words(i, key).filter(|w| w.4 > 0.).ok_or("That is not a number.")?;
                let v = num(&text.trim().replace(',', ".")).ok_or("That is not a number.")?;
                if v < w.3 || v > w.4 { return Err(format!("From {} to {}{}{}.", plain(w.3), plain(w.4), if w.2.is_empty() || w.2 == "%" { "" } else { " " }, w.2)) }
                each(&preset(i, key), |_| v).ok_or("That is not a number.")?
            }
        };
        if !is(i, key, &t) { to[i].insert(key.into(), t); }
        return Ok(json!({"set": sent(all, &to), "choice": c.write(), "text": c.text(), "lost": []}));
    }
    let again = act["put"] == true;
    let away = act["take"] == true;
    let used = act["for"].as_str().map(|id| purpose::of(id).map_or("standard", |p| p.strength));
    let picked = act["strength"].as_str().or(used);
    let way = act["come"].is_string();
    let mut quality = Value::Null;
    if let Some(id) = act["for"].as_str() {
        let (was, new) = (purpose::of(&next.purpose), purpose::of(id));
        if new.is_none() && !id.is_empty() { return Err("There is no such use.".into()) }
        // the extras of the use before go with it, those that somebody chose stay
        next.extras.retain(|e| !was.is_some_and(|w| w.extras.contains(&e.as_str())));
        next.strength = new.map_or("standard", |n| n.strength).into();
        for e in new.map_or(&[][..], |n| n.extras) { if !next.extras.iter().any(|x| x == e) { next.extras.push((*e).into()); } }
        next.purpose = id.into();
        next = Choice::read(&next.write());
        // fast layers for a test only: the next use has the usual ones again
        quality = match (was.map_or("", |w| w.quality), new.map_or("", |n| n.quality)) { ("fast", "") => json!("standard"), (_, q) if !q.is_empty() => json!(q), _ => Value::Null };
    }
    if let Some(id) = act["strength"].as_str() { next.strength = STRENGTHS.iter().find(|s| s.0 == id).ok_or("There is no such strength.")?.0.into(); }
    if let Some(id) = act["extra"].as_str() {
        if !EXTRAS.iter().any(|e| e.0 == id) { return Err("There is no such extra.".into()) }
        next.extras.retain(|e| e != id);
        if act["on"] == true { next.extras.push(id.into()); }
        next = Choice::read(&next.write());   // in their order
    }
    if let Some(id) = act["come"].as_str() {
        // a large flat underside sags between thin tips; from 600 mm² on come_off.rs has another way for it
        next.come = match id {
            "balanced" => String::new(),
            "easy" => format!("easy{}{}", if act["flat"].as_f64().is_some_and(|a| a > 600.) { "flat" } else { "" }, if act["plate_below"] == true { "plate" } else { "" }),
            t => t.into(),
        };
        next.come = Choice::read(&next.write()).come;
        if next.come.is_empty() && id != "balanced" { return Err("There is no such way.".into()) }
    }
    let new = if away { vec![BTreeMap::new(); wanted.len()] } else { all.wanted(&next) };
    for i in 0..wanted.len() {
        let mut keys: Vec<&str> = wanted[i].keys().chain(new[i].keys()).copied().collect();
        // the card of a way again brings back what it set
        let of_way = |k: &str| way && i == 0 && (k.starts_with("support_") || k == "independent_support_layer_height");
        if i == 0 && picked.is_some() { keys.extend(["wall_loops", "sparse_infill_density"]); }
        keys.sort_unstable();
        keys.dedup();
        for k in keys {
            if all.set(i).now(k).is_empty() { continue }
            let was = wanted[i].get(k).map_or_else(|| preset(i, k), |x| x.0.clone());
            let t = new[i].get(k).map_or_else(|| preset(i, k), |x| x.0.clone());
            let own = !is(i, k, &was) && !is(i, k, &preset(i, k));
            // an extra more or less leaves alone what it does not touch, and other presets keep what was set by hand
            if (again || away) && own || !again && picked.is_none() && !of_way(k) && !away && alike(&was, &t) { continue }
            // a strength leaves the supports alone
            if picked.is_some() && !again && !away && k.starts_with("support_") && alike(&was, &t) { continue }
            if is(i, k, &t) { continue }
            if own { let w = words(i, k); lost.push(json!({"name": w.map_or(k, |w| w.1), "from": say(k, &all.set(i).now(k)), "to": say(k, &t), "unit": w.map_or("", |w| w.2)})); }
            to[i].insert(k.into(), t);
        }
    }
    // parts that bring values of their own: what somebody chooses takes their place, and an extra only where it sets something else than before
    let chosen = act["strength"].is_string() || act["for"].as_str().is_some_and(|t| !t.is_empty());
    let drop = own::drop(all.state, new[0].iter().filter(|(k, v)| chosen || act["on"] == true && !wanted[0].get(*k).is_some_and(|w| alike(&w.0, &v.0))).map(|(k, _)| *k).chain(if chosen { &["wall_loops", "sparse_infill_density", "sparse_infill_pattern"][..] } else { &[] }.iter().copied()).filter(|k| *k != "enable_support"));
    let mut set = sent(all, &to); if !drop.is_empty() { set["parts_drop"] = json!(drop); }
    Ok(json!({"set": set, "choice": next.write(), "text": next.text(), "quality": quality, "lost": lost, "asks": if lost.is_empty() { String::new() } else { asks(&lost, picked, act) }}))
}
fn asks(lost: &[Value], picked: Option<&str>, act: &Value) -> String {
    let who = act["for"].as_str().and_then(purpose::of).map(|p| p.name).or_else(|| picked.map(named)).filter(|n| !n.is_empty()).or_else(|| act["extra"].as_str().map(named)).or_else(|| act["come"].as_str().map(way_name)).unwrap_or("It");
    if lost.len() == 1 { format!("{who} replaces a value that you set by hand:") } else { format!("{who} replaces {} values that you set by hand:", lost.len()) }
}
/// for the engine (`strength.set`): {"print": {key: [texts]}, "filaments": {name: {key: [texts]}}}
fn sent(all: &Lists, to: &[BTreeMap<String, Texts>]) -> Value {
    let map = |m: &BTreeMap<String, Texts>| Value::Object(m.iter().map(|(k, v)| (k.clone(), json!(v))).collect::<Map<_, _>>());
    json!({"print": map(&to[0]), "filaments": Value::Object(all.materials.iter().zip(&to[1..]).filter(|(_, m)| !m.is_empty()).map(|(f, m)| (f.0.to_string(), map(m))).collect())})
}
/// What has to be set so that everything is as it was `then` (both are answers of `strength.values`): a guided example gives back with it what was
/// chosen and set by hand before it. Values of another preset, or of a material that is not loaded any more, are left alone. Nothing to do: {}.
pub fn back(then: &Value, now: &Value) -> Value {
    let same = |a: &Value, b: &Value| { let (a, b) = (texts(a), texts(b)); a.is_empty() && b.is_empty() || alike(&a, &b) };
    let differ = |then: &Value, now: &Value| -> Map<String, Value> { then.as_object().into_iter().flatten().filter(|(k, t)| { let n = &now[k.as_str()]; n.is_object() && same(&t["p"], &n["p"]) && !same(&t["v"], &n["v"]) }).map(|(k, t)| (k.clone(), json!(texts(&t["v"])))).collect() };
    let print = differ(&then["print"], &now["print"]);
    let mut materials = Map::new();
    for f in then["filaments"].as_array().into_iter().flatten() {
        let (Some(name), Some(n)) = (f["name"].as_str(), now["filaments"].as_array().into_iter().flatten().find(|n| n["name"] == f["name"])) else { continue };
        let d = differ(&f["values"], &n["values"]);
        if !d.is_empty() { materials.insert(name.into(), Value::Object(d)); }
    }
    let (was, is) = (then["choice"].as_str().unwrap_or(""), now["choice"].as_str().unwrap_or(""));
    // what the parts brought with them
    let parts = then["parts"].as_array().filter(|l| !l.is_empty() && then["parts"] != now["parts"]);
    if print.is_empty() && materials.is_empty() && was == is && parts.is_none() { return json!({}) }
    let mut set = json!({"print": print, "filaments": materials, "choice": was}); if let Some(l) = parts { set["parts"] = json!(l); } set
}
/// For Compare: each strength with the extras that are on: (id, name, about, the engine's values, is it how it is now). `values` has the settings of
/// the materials as lists over the slots, as the engine wants them for a try.
pub fn tries(state: &Value, choice: &Value) -> Vec<(String, &'static str, String, Map<String, Value>, bool)> {
    let all = Lists::of(state);
    let c = Choice::read(choice);
    let slots: Vec<&Value> = state["filaments"].as_array().into_iter().flatten().collect();
    // everything that one of them, or what is chosen now, touches
    let mut each: Vec<(&str, &'static str, Vec<Wanted>)> = STRENGTHS.iter().map(|s| (s.0, s.1, all.wanted(&Choice { strength: s.0.into(), ..c.clone() }))).collect();
    let now = all.wanted(&if c.strength.is_empty() { Choice { strength: guess(&all), ..c.clone() } } else { c.clone() });
    each.dedup_by(|a, b| a.2.iter().zip(&b.2).all(|(x, y)| x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| alike(&v.0, &w.0)))));
    let touched = |i: usize| -> Vec<&'static str> { let mut l: Vec<&str> = each.iter().map(|e| &e.2[i]).chain([&now[i]]).flat_map(|w| w.keys().copied()).chain(if i == 0 { vec!["wall_loops", "sparse_infill_density"] } else { vec![] }).collect(); l.sort_unstable(); l.dedup(); l };
    each.iter().map(|(id, name, w)| {
        // with values of its own on a part none of them is what is printed now
        let mut values = Map::new(); let mut same = own::said(state, "").is_null();
        for k in touched(0) {
            if all.print.now(k).is_empty() { continue }
            let t = w[0].get(k).map_or_else(|| all.print.preset(k), |x| x.0.clone());
            same &= alike(&t, &all.print.now(k));
            values.insert(k.into(), if t.len() == 1 { json!(t[0]) } else { json!(t) });
        }
        let mut of: Vec<&str> = (1..w.len()).flat_map(&touched).collect(); of.sort_unstable(); of.dedup();
        for k in of {
            let mut list: Texts = vec![];
            for f in &slots {
                let Some(i) = all.materials.iter().position(|m| f["name"] == m.0) else { continue };
                let t = w[i + 1].get(k).map_or_else(|| all.materials[i].2.preset(k), |x| x.0.clone());
                // what another strength does not touch stays as it was set by hand
                let hand = !now[i + 1].contains_key(k) && !w[i + 1].contains_key(k);
                let t = if hand { all.materials[i].2.now(k) } else { t };
                same &= alike(&t, &all.materials[i].2.now(k));
                list.extend(t);
            }
            values.insert(k.into(), json!(list));
        }
        let text = |k: &str| say(k, &w[0].get(k).map_or_else(|| all.print.preset(k), |x| x.0.clone()));
        (format!("strength:{id}"), *name, format!("{} walls, {} % infill", text("wall_loops"), text("sparse_infill_density")), values, same)
    }).collect()
}

/// One question, one answer, both JSON. A question that makes no sense gets {"error": ...}.
pub fn ask(what: &str, q: &Value) -> Value {
    match what {
        "qualities" => {
            let Ok(presets) = serde_json::from_value::<Vec<Preset>>(q["presets"].clone()) else { return json!({"error": "no presets"}) };
            json!(qualities(&presets, q["nozzle"].as_f64().unwrap_or(0.4)))
        }
        "profile" => profile(q),
        "profile_keys" => asked(),
        "look" => crate::theme::ask(q),
        "profile_back" => back(&q["then"], &q["now"]),
        "cost" => crate::cost::ask(q),
        "come_off" => crate::come_off::ask(q),
        "compare" => crate::compare::ask(q),
        "find" => crate::find::ask(q),
        "units" => crate::units::ask(q),
        "update" => crate::updates::ask(q),
        "order" => crate::order::ask(q),
        "purge" => crate::purge::ask(q),
        "old_color" => crate::old_color::ask(q),
        "old_color_row" => crate::old_color::row(q),
        "old_color_ways" => crate::old_color::ways(&q["places"]).into(),
        "by" => crate::by::ask(q),
        "colors" => crate::colors::ask(q),
        "ready" => crate::ready::ask(q),
        "more" => crate::more::ask(q),
        "easy_find" => crate::more::search(q),
        "doctor" => crate::doctor::ask(q),
        "presets" => crate::preset_files::ask(q),
        _ => json!({"error": format!("unknown question {what}")}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(name: &str, layer: f64, system: bool) -> Preset {
        Preset { name: name.into(), layer, system }
    }
    fn names(q: &[Quality]) -> Vec<(&str, &str)> {
        q.iter().map(|q| (q.id.as_str(), q.preset.as_str())).collect()
    }

    #[test]
    fn a_printer_with_the_usual_presets() {
        let l = [p("0.08", 0.08, true), p("0.12", 0.12, true), p("0.16", 0.16, true), p("0.20", 0.20, true), p("0.20 Strong", 0.20, true), p("0.24", 0.24, true), p("0.28", 0.28, true), p("mine", 0.2, false)];
        assert_eq!(names(&qualities(&l, 0.4)), [("fine", "0.12"), ("standard", "0.20"), ("fast", "0.28")]);
        // a 0.6 nozzle wants thicker layers
        assert_eq!(names(&qualities(&l, 0.6)), [("fine", "0.16"), ("standard", "0.28")]);
    }

    #[test]
    fn few_presets_give_few_choices() {
        assert_eq!(names(&qualities(&[p("one", 0.2, true)], 0.4)), [("standard", "one")]);
        assert_eq!(names(&qualities(&[p("a", 0.2, false), p("b", 0.3, false)], 0.4)), [("standard", "a"), ("fast", "b")]);
        assert!(qualities(&[], 0.4).is_empty());
        assert!(qualities(&[p("bad", f64::NAN, true), p("zero", 0., true)], 0.4).is_empty());
        assert_eq!(qualities(&[p("one", 0.2, true)], f64::NAN).len(), 1);
    }

    /// what the engine would say of presets with these values, nothing changed
    fn state(print: Value, filaments: &[(&str, &str, Value)]) -> Value {
        let both = |v: &Value| Value::Object(v.as_object().unwrap().iter().map(|(k, v)| (k.clone(), json!({"v": v, "p": v}))).collect());
        json!({"print": both(&print), "filaments": filaments.iter().map(|(n, t, v)| json!({"name": n, "type": t, "values": both(v)})).collect::<Vec<_>>()})
    }
    fn k1c() -> Value {
        let mut a = json!({"layer_height": "0.2", "wall_loops": "2", "sparse_infill_density": "15%", "sparse_infill_pattern": "grid", "top_shell_layers": "5", "top_shell_thickness": "0.8", "bottom_shell_layers": "3", "bottom_shell_thickness": "0", "outer_wall_speed": ["200"],
            "inner_wall_speed": ["250"], "sparse_infill_speed": ["270"], "internal_solid_infill_speed": ["250"], "top_surface_speed": ["200"], "travel_speed": ["500"], "default_acceleration": ["10000"], "outer_wall_acceleration": ["3000"], "inner_wall_acceleration": ["3000"],
            "top_surface_acceleration": ["2000"], "travel_acceleration": ["10000"], "seam_position": "aligned", "seam_slope_type": "none", "fuzzy_skin": "none", "precise_outer_wall": "0", "elefant_foot_compensation": "0.15", "staggered_inner_seams": "0", "infill_wall_overlap": "15%", "spiral_mode": "0", "tall_slowdown": "off"});
        let b = json!({"enable_support": "0", "support_type": "normal(auto)", "support_style": "default", "support_thin_tips": "0", "support_thin_tip_diameter": "0.8", "support_top_z_distance": "0.2", "support_bottom_z_distance": "0.2", "support_object_xy_distance": "0.35", "support_interface_top_layers": "2",
            "support_interface_spacing": "0.5", "support_interface_pattern": "auto", "support_remove_small_overhang": "1", "support_on_build_plate_only": "0", "support_interface_filament": "0", "support_filament": "0", "independent_support_layer_height": "1"});
        for (k, v) in b.as_object().unwrap() { a[k] = v.clone(); }
        a
    }
    /// the switch of Easy: supports on, as trees
    fn on(s: &mut Value) { s["print"]["enable_support"]["v"] = json!("1"); s["print"]["support_type"]["v"] = json!("tree(auto)"); }
    fn pla() -> Value { json!({"nozzle_temperature": ["220"], "nozzle_temperature_range_high": ["240"], "fan_min_speed": ["100"], "additional_cooling_fan_speed": ["80"]}) }
    fn petg() -> Value { json!({"nozzle_temperature": ["255"], "nozzle_temperature_range_high": ["270"], "fan_min_speed": ["40"], "additional_cooling_fan_speed": ["0"]}) }
    fn start() -> Value { state(k1c(), &[("Generic PLA", "PLA", pla())]) }
    /// as the engine does it
    fn put(state: &mut Value, set: &Value) {
        // a setting with one value for all nozzles is a text there, not a list
        for (k, v) in set["print"].as_object().unwrap() { let one = state["print"][k]["p"].is_string(); state["print"][k]["v"] = if one { assert_eq!(v.as_array().unwrap().len(), 1); v[0].clone() } else { v.clone() }; }
        for (name, m) in set["filaments"].as_object().unwrap() { for f in state["filaments"].as_array_mut().unwrap() { if f["name"] == name.as_str() { for (k, v) in m.as_object().unwrap() { f["values"][k]["v"] = v.clone(); } } } }
    }
    fn act(state: &mut Value, choice: &mut Value, act: Value) -> Value {
        let r = profile(&json!({"state": state, "choice": choice, "act": act}));
        assert!(r["error"].is_null(), "{}", r["error"]);
        put(state, &r["set"]);
        *choice = r["choice"].clone();
        r
    }
    fn is_preset(state: &Value) -> bool {
        let same = |m: &Value| m.as_object().unwrap().values().all(|x| alike(&texts(&x["v"]), &texts(&x["p"])));
        same(&state["print"]) && state["filaments"].as_array().unwrap().iter().all(|f| same(&f["values"]))
    }
    fn now(state: &Value, k: &str) -> String { let v = if state["print"][k].is_object() { &state["print"][k] } else { &state["filaments"][0]["values"][k] }; texts(&v["v"]).join(",") }
    /// all 6 x 32 choices, "" is none
    fn all_choices() -> Vec<Value> {
        STRENGTHS.iter().flat_map(|s| (0..1 << EXTRAS.len()).map(move |b| json!({"strength": s.0, "extras": EXTRAS.iter().enumerate().filter(|(i, _)| b >> i & 1 == 1).map(|(_, e)| e.0).collect::<Vec<_>>()}))).collect()
    }

    #[test]
    fn a_strength_takes_the_place_of_what_a_part_brings() {
        // the shelf bracket: as long as nobody chooses it stays as it is, and no card says that it was this one
        let mut s = start(); s["parts"] = json!([{"id": 7, "vol": -1, "name": "Shelf bracket", "values": {"wall_loops": "4", "sparse_infill_density": "30%", "enable_support": "0"}}]); s["on_plate"] = json!(1);
        let r = profile(&json!({"state": s, "choice": ""})); assert!(r["cards"].as_array().unwrap().iter().all(|c| c["on"] == false) && r["strength"] == "" && r["supports"] == false); assert_eq!(r["title"], "Its own: 4 walls, 30 % infill"); assert!(r["own"]["text"].as_str().unwrap().starts_with("Shelf bracket has its own"));
        let act = |a: Value| profile(&json!({"state": s, "choice": "", "act": a}))["set"]["parts_drop"].clone();
        for a in [json!({"strength": "strong"}), json!({"strength": "standard"}), json!({"strength": "light"}), json!({"for": "load"})] { let d = act(a.clone()); let d: Vec<&str> = d.as_array().unwrap_or_else(|| panic!("{a}")).iter().map(|k| k.as_str().unwrap()).collect(); assert_eq!(d, ["sparse_infill_density", "wall_loops"], "{a}"); }
        // an extra only what it sets itself; off, and everything that is not a choice of a strength: nothing
        assert_eq!(act(json!({"extra": "water", "on": true})), json!(["wall_loops"])); for a in [json!({"extra": "water", "on": false}), json!({"put": true}), json!({"take": true}), json!({"for": ""}), json!({"come": "easy"})] { assert!(act(a.clone()).is_null(), "{a}"); }
        // Compare: none of the five is how it is now, and each is tried without them
        let t = crate::compare::tries(&json!({"kind": "strength", "state": s, "choice": ""})); let t = t["list"].as_array().unwrap(); assert_eq!((t[0]["id"].as_str(), t.len()), (Some("now"), 6)); assert!(t[0]["drop"].is_null() && t[1..].iter().all(|x| x["now"] == false && x["drop"] == json!(["sparse_infill_density", "wall_loops"])));
        // and back by its name
        let mut then = s.clone(); then["choice"] = json!(""); let mut now = then.clone(); now["parts"] = json!([]); assert_eq!(back(&then, &now)["parts"], then["parts"]); assert_eq!(back(&then, &then), json!({}));
    }
    #[test]
    fn the_five_for_a_k1c() {
        let with = |id: &str| { let (mut s, mut c) = (start(), json!({})); act(&mut s, &mut c, json!({"strength": id})); s };
        let l = |s: &Value| ["wall_loops", "sparse_infill_density", "top_shell_layers", "bottom_shell_layers", "outer_wall_speed", "inner_wall_speed", "nozzle_temperature", "fan_min_speed"].map(|k| now(s, k)).join(" ");
        assert_eq!(l(&with("light")), "2 10% 5 3 200 250 220 100");
        assert_eq!(l(&with("standard")), "2 15% 5 3 200 250 220 100");
        assert_eq!(l(&with("strong")), "4 30% 5 3 200 250 220 100");
        assert_eq!(l(&with("extra")), "6 40% 6 5 100 165 220 100");
        assert_eq!(l(&with("impact")), "4 60% 6 5 100 165 230 100");
        assert_eq!(now(&with("impact"), "sparse_infill_pattern"), "gyroid");
    }

    #[test]
    fn the_extras_and_who_wins() {
        let with = |c: Value| { let (mut s, mut ch) = (start(), json!({})); act(&mut s, &mut ch, json!({"strength": c["strength"]})); for e in c["extras"].as_array().unwrap() { act(&mut s, &mut ch, json!({"extra": e, "on": true})); } s };
        let one = |e: &str, k: &str| now(&with(json!({"strength": "standard", "extras": [e]})), k);
        assert_eq!((one("smooth", "outer_wall_speed"), one("smooth", "outer_wall_acceleration"), one("smooth", "top_surface_speed"), one("smooth", "seam_position")), ("60".into(), "1200".into(), "150".into(), "aligned_back".into()));
        assert_eq!((one("fit", "outer_wall_speed"), one("fit", "precise_outer_wall"), one("fit", "elefant_foot_compensation")), ("80".into(), "1".into(), "0.15".into()));
        assert_eq!((one("water", "wall_loops"), one("water", "bottom_shell_layers"), one("water", "infill_wall_overlap"), one("water", "staggered_inner_seams"), one("water", "nozzle_temperature")), ("4".into(), "5".into(), "25%".into(), "1".into(), "225".into()));
        assert_eq!((one("quiet", "travel_speed"), one("quiet", "inner_wall_speed"), one("quiet", "travel_acceleration"), one("quiet", "additional_cooling_fan_speed")), ("200".into(), "125".into(), "4000".into(), "40".into()));
        assert_eq!(one("tall", "tall_slowdown"), "thin");
        // Watertight wins over Light, but for the infill; of two speeds the slower one counts, of two temperatures the hotter one
        let s = with(json!({"strength": "light", "extras": ["water"]}));
        assert_eq!((now(&s, "wall_loops"), now(&s, "sparse_infill_density"), now(&s, "bottom_shell_layers")), ("4".into(), "10%".into(), "5".into()));
        let s = with(json!({"strength": "impact", "extras": ["water", "quiet", "smooth"]}));
        assert_eq!((now(&s, "outer_wall_speed"), now(&s, "inner_wall_speed"), now(&s, "nozzle_temperature"), now(&s, "wall_loops")), ("60".into(), "125".into(), "230".into(), "4".into()));
        // a preset with six walls: Light alone takes them away, with Watertight four stay, as many as it needs
        let mut six = k1c(); six["wall_loops"] = json!("6");
        let (mut s, mut c) = (state(six, &[]), json!({}));
        act(&mut s, &mut c, json!({"strength": "light"})); assert_eq!(now(&s, "wall_loops"), "2");
        act(&mut s, &mut c, json!({"extra": "water", "on": true})); assert_eq!(now(&s, "wall_loops"), "6");
    }

    /// `Take::Is` has no order: two rules that want different things there would depend on who comes last
    #[test]
    fn a_word_is_set_by_one_only() {
        let mut p = k1c(); (p["fuzzy_skin"], p["seam_slope_type"], p["elefant_foot_compensation"]) = (json!("external"), json!("all"), json!("0"));
        let s = state(p, &[("a", "PLA", pla()), ("b", "PETG", petg())]); let all = Lists::of(&s);
        let mut seen: BTreeMap<&str, &str> = BTreeMap::new(); let mut n = 0;
        for id in STRENGTHS.iter().chain(&EXTRAS).map(|x| x.0) {
            for r in rules(id, &all.print).into_iter().chain(all.materials.iter().flat_map(|m| rules_of_material(id, &m.2, m.1, f64::MAX))) {
                if r.take != Take::Is || id == "light" { continue }
                n += 1; assert!(seen.insert(r.key, r.by).is_none(), "{} is set by two", r.key);
            }
        }
        assert_eq!(n, 7);
    }

    #[test]
    fn hotter_only_where_it_was_measured() {
        let heat = |kind: &str, v: &str, high: &str| { let mut m = petg(); (m["nozzle_temperature"], m["nozzle_temperature_range_high"]) = (json!([v]), json!([high])); let s = state(k1c(), &[("x", kind, m)]); let (mut s, mut c) = (s, json!({})); act(&mut s, &mut c, json!({"strength": "impact"})); (texts(&s["filaments"][0]["values"]["nozzle_temperature"]["v"]).join(","), texts(&s["filaments"][0]["values"]["fan_min_speed"]["v"]).join(",")) };
        let t = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(heat("PLA", "220", "240"), t("230", "40"));
        assert_eq!(heat("PLA-CF", "225", "228"), t("228", "40"));   // not past what the filament stands
        assert_eq!(heat("PLA", "240", "250"), t("240", "40"));      // and not colder
        assert_eq!(heat("PLA", "200", "0"), t("200", "40"));        // the filament doesn't say how hot
        assert_eq!(heat("PETG", "255", "270"), t("255", "20"));
        assert_eq!(heat("PETG", "230", "270"), t("240", "20"));
        assert_eq!(heat("ABS", "260", "280"), t("260", "20"));
        assert_eq!(heat("ASA", "240", "280"), t("240", "20"));
        assert_eq!(heat("PCTG", "240", "280"), t("240", "40"));     // nobody measured it here
        assert_eq!(heat("TPU", "220", "250"), t("220", "40"));
        // two in one print: not hotter than the other one stands
        let two = |high: &str| { let mut other = pla(); other["nozzle_temperature_range_high"] = json!([high]); let (mut s, mut c) = (state(k1c(), &[("a", "PLA", pla()), ("b", "TPU", other)]), json!({})); act(&mut s, &mut c, json!({"strength": "impact"})); now(&s, "nozzle_temperature") };
        assert_eq!((two("250"), two("226"), two("210")), ("230".into(), "226".into(), "230".into()));
    }

    #[test]
    fn back_to_the_preset_from_every_choice() {
        let mut a1 = k1c(); (a1["inner_wall_acceleration"], a1["top_shell_thickness"], a1["outer_wall_speed"]) = (json!(["0", "0"]), json!("1.0"), json!(["200", "150"]));
        for base in [start(), state(a1, &[("Generic PLA", "PLA", pla()), ("Generic PETG", "PETG", petg()), ("Generic PLA", "PLA", pla())])] {
            for from in all_choices() {
                let (mut s, mut c) = (base.clone(), json!({}));
                act(&mut s, &mut c, json!({"strength": from["strength"]}));
                for e in from["extras"].as_array().unwrap() { let r = act(&mut s, &mut c, json!({"extra": e, "on": true})); assert_eq!(r["lost"], json!([]), "{from}"); }
                assert_eq!(c, from);
                let shown = profile(&json!({"state": s, "choice": c}));
                assert_eq!((shown["changed"].as_bool(), shown["lines"].as_array().unwrap().iter().all(|l| l["state"] == "on")), (Some(false), true), "{from}: {shown}");
                // to another strength and back is the same again
                let before = s.clone();
                act(&mut s, &mut c, json!({"strength": "extra"})); act(&mut s, &mut c, json!({"strength": from["strength"]})); assert_eq!(s.to_string(), before.to_string(), "{from}");
                for e in from["extras"].as_array().unwrap() { act(&mut s, &mut c, json!({"extra": e, "on": false})); }
                act(&mut s, &mut c, json!({"strength": "standard"}));
                assert!(is_preset(&s), "{from}: {s}");
                // and in one go, as before another preset is chosen
                let mut s = before; let mut c = from.clone(); let r = act(&mut s, &mut c, json!({"take": true})); assert!(is_preset(&s) && c == from && r["lost"] == json!([]), "{from}");
                act(&mut s, &mut c, json!({"put": true})); assert_eq!(profile(&json!({"state": s, "choice": c}))["changed"], false, "{from}");
            }
        }
    }

    #[test]
    fn values_set_by_hand() {
        let (mut s, mut c) = (start(), json!({}));
        act(&mut s, &mut c, json!({"strength": "strong"}));
        let r = profile(&json!({"state": s, "choice": c})); assert_eq!((r["title"].as_str(), r["name"].as_str(), r["count"].as_str()), (Some("Strong"), Some("Strong"), Some("2 settings changed")));
        s["print"]["wall_loops"]["v"] = json!("5");
        let r = profile(&json!({"state": s, "choice": c})); assert_eq!((r["name"].as_str(), r["cards"][2]["on"].as_bool(), r["lines"][0]["state"].as_str(), r["lines"][0]["now"].as_str()), (Some("Strong, changed"), Some(true), Some("hand"), Some("5")));
        // an extra beside it leaves the five walls alone and nobody is asked
        let r = act(&mut s, &mut c, json!({"extra": "water", "on": true})); assert_eq!((r["lost"].clone(), now(&s, "wall_loops"), now(&s, "bottom_shell_layers")), (json!([]), "5".into(), "5".into()));
        // the card again brings its own back, after a question
        let r = act(&mut s, &mut c, json!({"strength": "strong"})); assert_eq!((r["lost"].clone(), now(&s, "wall_loops")), (json!([{"name": "Wall loops", "from": "5", "to": "4", "unit": ""}]), "4".into())); assert_eq!(r["asks"], "Strong replaces a value that you set by hand:");
        // one line off, on, and typed
        act(&mut s, &mut c, json!({"line": "sparse_infill_density", "to": "off"})); assert_eq!(now(&s, "sparse_infill_density"), "15%"); let r = profile(&json!({"state": s, "choice": c})); assert_eq!((r["name"].as_str(), r["count"].as_str()), (Some("Strong, changed"), Some("5 settings changed")));
        act(&mut s, &mut c, json!({"line": "sparse_infill_density", "to": "on"})); assert_eq!(now(&s, "sparse_infill_density"), "30%");
        act(&mut s, &mut c, json!({"line": "sparse_infill_density", "to": "42,5"})); assert_eq!(now(&s, "sparse_infill_density"), "42.5%");
        for (t, e) in [("x", "That is not a number."), ("900", "From 0 to 100%.")] { assert_eq!(profile(&json!({"state": s, "choice": c, "act": {"line": "sparse_infill_density", "to": t}}))["error"], e); }
        act(&mut s, &mut c, json!({"line": "nozzle_temperature", "of": "Generic PLA", "to": "228"})); assert_eq!(now(&s, "nozzle_temperature"), "228");
        // other presets: what was set by hand stays, the rest comes and goes
        let r = act(&mut s, &mut c, json!({"take": true})); assert_eq!((r["lost"].clone(), now(&s, "wall_loops"), now(&s, "sparse_infill_density"), now(&s, "nozzle_temperature")), (json!([]), "2".into(), "42.5%".into(), "228".into()));
        // back to the preset takes everything of the choice, by hand or not
        act(&mut s, &mut c, json!({"put": true})); act(&mut s, &mut c, json!({"extra": "water", "on": false})); act(&mut s, &mut c, json!({"strength": "standard"})); assert!(is_preset(&s), "{s}");
        // nobody chose, and it is none of them: as it was before this version
        let mut s = start(); s["print"]["wall_loops"]["v"] = json!("3");
        let r = profile(&json!({"state": s, "choice": {}})); assert_eq!((r["strength"].as_str(), r["title"].as_str(), r["cards"].as_array().unwrap().iter().any(|c| c["on"] == true)), (Some(""), Some("3 walls, 15 % infill"), false));
        let r = profile(&json!({"state": s, "choice": {"strength": "standard"}})); assert_eq!(r["name"], "Standard, changed");
        // a project of 0.14 with Strong is known by its numbers
        (s["print"]["wall_loops"]["v"], s["print"]["sparse_infill_density"]["v"]) = (json!("4"), json!("30%")); assert_eq!(profile(&json!({"state": s}))["strength"], "strong");
        assert_eq!(profile(&json!({"state": start()}))["title"], "Standard strength, no extras");
    }

    #[test]
    fn the_vase_and_other_notes() {
        let mut p = k1c(); (p["spiral_mode"], p["wall_loops"], p["sparse_infill_density"], p["top_shell_layers"]) = (json!("1"), json!("1"), json!("0%"), json!("0"));
        let s = state(p, &[("Generic PLA", "PLA", pla())]);
        for c in all_choices() { for l in profile(&json!({"state": s, "choice": c}))["lines"].as_array().unwrap() { assert!(!["wall_loops", "sparse_infill_density", "top_shell_layers", "sparse_infill_pattern"].contains(&l["key"].as_str().unwrap()), "{c} {l}"); } }
        let r = profile(&json!({"state": s, "choice": {"strength": "strong", "extras": ["quiet"]}})); assert_eq!((r["strengths_off"].as_str(), r["extras"][2]["off"].as_str(), r["extras"][3]["off"].as_str(), r["title"].as_str()), (Some("With the vase on there is one wall and no infill."), Some("With the vase on there is one wall and no infill."), Some(""), Some("Vase + Quiet")));
        let note = |s: &Value, c: Value| profile(&json!({"state": s, "choice": c}))["notes"].to_string();
        assert!(note(&start(), json!({"strength": "impact"})).contains("PLA breaks") && !note(&start(), json!({"strength": "extra"})).contains("PLA"));
        assert!(!note(&state(k1c(), &[("p", "PETG", petg())]), json!({"strength": "impact"})).contains("PLA"));
        let mut s = start(); s["own"] = json!(3); assert!(note(&s, json!({})).contains("3 parts have values of their own and keep them."));
        // an engine without "Slow down tall prints" has no such extra
        let mut p = k1c(); p.as_object_mut().unwrap().remove("tall_slowdown"); let r = profile(&json!({"state": state(p, &[]), "choice": {"extras": ["tall"]}})); assert_eq!((r["extras"].as_array().unwrap().len(), r["lines"].as_array().unwrap().len()), (4, 0));
        // time and grams only where they are known
        let r = profile(&json!({"state": start(), "facts": {"strong": {"time": 7230.0, "grams": 21.4}}, "tag": "en-US"})); assert_eq!((r["cards"][2]["known"].as_str(), r["cards"][3]["known"].as_str()), (Some("2 h 1 min \u{b7} 21 g"), Some("")));
    }

    #[test]
    fn everything_as_before_an_example() {
        // own settings with two filaments: Impact and Quiet, one value by hand, one line off
        let (mut s, mut c) = (state(k1c(), &[("Generic PLA", "PLA", pla()), ("Generic PETG", "PETG", petg())]), json!({}));
        act(&mut s, &mut c, json!({"strength": "impact"})); act(&mut s, &mut c, json!({"extra": "quiet", "on": true})); s["print"]["sparse_infill_density"]["v"] = json!("22%"); act(&mut s, &mut c, json!({"line": "nozzle_temperature", "of": "Generic PLA", "to": "off"}));
        s["choice"] = json!(Choice::read(&c).text()); let then = s.clone(); assert_eq!(back(&then, &s), json!({}));
        // the example sets its walls, and the person chooses Strong, as it says
        s["print"]["wall_loops"]["v"] = json!("2"); let r = act(&mut s, &mut c, json!({"strength": "strong"})); s["choice"] = r["text"].clone(); assert_ne!(s, then);
        let d = back(&then, &s); put(&mut s, &d); s["choice"] = d["choice"].clone(); assert_eq!(s, then); assert_eq!(back(&then, &s), json!({}));
        // from nothing chosen, and with another preset or material in between: only what is still the same thing
        let mut s = start(); let then = { s["choice"] = json!(""); s.clone() }; let mut c = json!({}); act(&mut s, &mut c, json!({"strength": "strong"})); s["choice"] = json!("strong"); let d = back(&then, &s); assert_eq!(d["choice"], ""); put(&mut s, &d); assert!(is_preset(&s));
        s["print"]["wall_loops"] = json!({"v": "5", "p": "3"}); s["filaments"][0]["name"] = json!("another"); assert_eq!(back(&then, &s)["print"], json!({})); assert_eq!((back(&json!(null), &s)["print"].clone(), back(&json!({}), &json!({}))), (json!({}), json!({})));
    }

    #[test]
    fn what_it_is_for() {
        let (mut s, mut c) = (start(), json!({}));
        let told = |s: &Value, c: &Value| profile(&json!({"state": s, "choice": c}));
        let t = told(&s, &c); assert_eq!((t["for"].as_str(), t["use_line"].as_str(), t["uses"].as_array().unwrap().len()), (Some(""), Some(""), 8));
        let r = act(&mut s, &mut c, json!({"for": "outdoors"})); assert_eq!((r["text"].as_str(), now(&s, "wall_loops").as_str(), &r["quality"]), (Some("strong+foroutdoors"), "4", &Value::Null));
        let t = told(&s, &c); assert_eq!((t["strength"].as_str(), t["use_line"].as_str()), (Some("strong"), Some("Strong, 4 walls. Not with PLA")));
        assert!(t["uses"].as_array().unwrap().iter().any(|u| u["id"] == "outdoors" && u["on"] == true && u["poor"] == true && u["filament"].as_str().unwrap().starts_with("PLA is a poor choice for it. It goes soft")), "{}", t["uses"]);
        // more strength is one's own business, the use stays
        act(&mut s, &mut c, json!({"strength": "extra"})); assert_eq!(told(&s, &c)["use_line"], "Extra strong, 6 walls. Not with PLA");
        // the extras of a use go with it, one's own stay
        act(&mut s, &mut c, json!({"extra": "quiet", "on": true})); let r = act(&mut s, &mut c, json!({"for": "fits"})); assert_eq!(r["text"], "standard+fit+quiet+forfits");
        let r = act(&mut s, &mut c, json!({"for": "test"})); assert_eq!((r["text"].as_str(), r["quality"].as_str()), (Some("light+quiet+fortest"), Some("fast")));
        let r = act(&mut s, &mut c, json!({"for": "household"})); assert_eq!((r["text"].as_str(), r["quality"].as_str()), (Some("standard+quiet+forhousehold"), Some("standard")));
        act(&mut s, &mut c, json!({"extra": "quiet", "on": false})); let r = act(&mut s, &mut c, json!({"for": ""})); assert_eq!(r["text"], "standard"); assert!(is_preset(&s));
        assert_eq!(profile(&json!({"state": s, "choice": c, "act": {"for": "the moon"}}))["error"], "There is no such use.");
        // a value set by hand is asked about, with the name of the use
        s["print"]["wall_loops"]["v"] = json!("7"); let r = profile(&json!({"state": s, "choice": c, "act": {"for": "load"}})); assert_eq!((r["asks"].as_str(), r["lost"][0]["from"].as_str()), (Some("Carries a load replaces a value that you set by hand:"), Some("7")));
    }

    #[test]
    fn the_choice_as_one_text() {
        for c in all_choices() { let t = Choice::read(&c).text(); assert_eq!(Choice::read(&json!(t)).write(), c, "{t}"); }
        for (t, s, n) in [("", "", 0), ("impact+water", "impact", 1), ("+quiet", "", 1), ("nonsense+water+water+x", "", 1), ("quiet", "", 1)] { let c = Choice::read(&json!(t)); assert_eq!((c.strength.as_str(), c.extras.len()), (s, n), "{t}"); }
    }

    #[test]
    fn how_supports_come_off() {
        let two = || state(k1c(), &[("Generic PLA", "PLA", pla()), ("Generic PETG", "PETG", petg())]);
        let ids = |r: &Value| r["come"].as_array().unwrap().iter().map(|w| w["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let shown = |s: &Value, c: &Value| profile(&json!({"state": s, "choice": c}));
        // only when there are supports, and the fourth way only with a second filament that comes off
        assert!(ids(&shown(&two(), &json!({}))).is_empty());
        let (mut s, mut c) = (two(), json!({"strength": "strong", "extras": ["quiet"]})); act(&mut s, &mut c, json!({"put": true})); on(&mut s); let before = s.clone();
        let r = shown(&s, &c); assert_eq!((ids(&r), r["come"][1]["on"].as_bool(), r["come"][3]["line"].as_str()), (vec!["easy".into(), "balanced".into(), "smooth".into(), "other2".into()], Some(true), Some("PETG, filament 2: it doesn't weld to PLA")));
        let mut one = start(); on(&mut one); assert_eq!(ids(&shown(&one, &json!({}))), ["easy", "balanced", "smooth"]);
        let mut same = state(k1c(), &[("a", "PLA", pla()), ("b", "PLA-CF", pla())]); on(&mut same); assert_eq!(ids(&shown(&same, &json!({}))).len(), 3);
        // each way and back: the strength and the extras stay as they are, and nobody is asked
        for (id, key, to) in [("easy", "support_style", "tree_slim"), ("smooth", "support_interface_top_layers", "3"), ("other2", "support_interface_filament", "2")] {
            let r = act(&mut s, &mut c, json!({"come": id})); assert_eq!((r["lost"].clone(), now(&s, key), now(&s, "wall_loops")), (json!([]), to.into(), "4".into()), "{id}");
            let r = shown(&s, &c); assert_eq!((r["changed"].as_bool(), r["come_changed"].as_bool()), (Some(false), Some(false)), "{r}"); assert!(r["come"].as_array().unwrap().iter().all(|w| w["on"] == (w["id"] == id)), "{id}");
            assert!(r["title"].as_str().unwrap().starts_with("Strong + Quiet + "), "{}", r["title"]);
            act(&mut s, &mut c, json!({"come": "balanced"})); assert_eq!(s.to_string(), before.to_string(), "{id}");
        }
        // one to the next, a strength beside it, a value by hand, and the card again
        act(&mut s, &mut c, json!({"come": "easy"})); act(&mut s, &mut c, json!({"come": "smooth"})); assert_eq!((now(&s, "support_style"), now(&s, "support_top_z_distance"), now(&s, "support_thin_tips")), ("default".into(), "0.1".into(), "0".into()));
        s["print"]["support_top_z_distance"]["v"] = json!("0.15"); let r = act(&mut s, &mut c, json!({"strength": "impact"})); assert_eq!((r["lost"].clone(), now(&s, "support_top_z_distance"), now(&s, "wall_loops")), (json!([]), "0.15".into(), "4".into()));
        let r = shown(&s, &c); assert_eq!((r["name"].as_str(), r["come_changed"].as_bool(), r["changed"].as_bool()), (Some("Impact"), Some(true), Some(false))); assert!(r["title"].as_str().unwrap().ends_with("Smooth underside, changed"), "{}", r["title"]);
        let r = act(&mut s, &mut c, json!({"come": "smooth"})); assert_eq!((r["lost"][0]["from"].as_str(), now(&s, "support_top_z_distance"), r["asks"].as_str()), (Some("0.15"), "0.1".into(), Some("Smooth underside replaces a value that you set by hand:")));
        // a large flat underside gets another way, and the choice remembers which
        act(&mut s, &mut c, json!({"come": "easy", "flat": 1600.0})); assert_eq!((c["come"].as_str(), now(&s, "support_type"), now(&s, "support_thin_tips")), (Some("easyflat"), "normal(auto)".into(), "0".into())); assert_eq!(shown(&s, &c)["come"][0]["on"], true); assert_eq!(shown(&s, &c)["come_changed"], false);
        act(&mut s, &mut c, json!({"come": "easy", "plate_below": true})); assert_eq!((c["come"].as_str(), now(&s, "support_on_build_plate_only")), (Some("easyplate"), "1".into()));
        // everything back
        act(&mut s, &mut c, json!({"come": "balanced"})); act(&mut s, &mut c, json!({"extra": "quiet", "on": false})); act(&mut s, &mut c, json!({"strength": "standard"})); (s["print"]["enable_support"]["v"], s["print"]["support_type"]["v"]) = (json!("0"), json!("normal(auto)")); assert!(is_preset(&s), "{s}");   // (what the switch itself had set)
        // as one text, and what is none
        for t in ["strong+quiet+comeeasy", "+comeother2", "impact+comeeasyflat", "impact+comeeasyflatplate", "light+comeeasyplate"] { assert_eq!(Choice::read(&json!(t)).text(), t); }
        for t in ["strong+comeother", "strong+comeother0", "strong+comewhat", "strong+come"] { assert_eq!(Choice::read(&json!(t)).text(), "strong", "{t}"); }
        assert_eq!(profile(&json!({"state": two(), "choice": {}, "act": {"come": "nonsense"}}))["error"], "There is no such way.");
        // the second filament is gone: nothing comes from it any more
        let mut s = start(); on(&mut s); assert_eq!(shown(&s, &json!("strong+comeother2"))["lines"].as_array().unwrap().iter().filter(|l| l["come"] == true).count(), 0);
        // supports from it beside other materials, and Compare keeps them in every try
        let mut s = two(); on(&mut s); let mut c = json!({}); act(&mut s, &mut c, json!({"come": "other2"})); assert!(tries(&s, &c).iter().all(|t| t.3["support_interface_filament"] == "2") && tries(&s, &c)[1].4);
    }

    #[test]
    fn every_setting_has_its_words() {
        for s in [start(), state(k1c(), &[("a", "PETG", petg()), ("b", "PLA", pla())])] {
            for c in all_choices().into_iter().chain([json!({"come": "easy"}), json!({"come": "smooth"}), json!({"come": "other2"}), json!({"come": "easyflat"})]) { for l in profile(&json!({"state": s, "choice": c}))["lines"].as_array().unwrap() {
                for k in ["name", "was", "to", "now", "by"] { let t = l[k].as_str().unwrap(); assert!(!t.is_empty() && !t.contains('_'), "{l}"); }
            } }
        }
        let mut s = start(); s["print"]["wall_loops"]["own"] = json!(" (modified)Generic PLA has a value of its own: 3."); assert_eq!(profile(&json!({"state": s, "choice": {"strength": "strong"}}))["lines"][0]["own"], "Generic PLA has a value of its own: 3.");
        let r = profile(&json!({"state": state(k1c(), &[("Generic PETG @K1C", "PETG", petg()), ("b", "PLA", pla())]), "choice": {"strength": "impact"}})); assert!(r["lines"].to_string().contains("Min fan speed, Generic PETG\""), "{}", r["lines"]);
    }

    /// Every print preset and every filament of every maker that comes along, with each strength and each extra.
    #[test]
    fn the_presets_of_all_makers() {
        let root = ["../../work/orca/resources/profiles", "../../../work/orca/resources/profiles", "../../resources/profiles", "../../../resources/profiles"].iter().map(|p| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(p)).find(|p| p.join("BBL.json").exists()).expect("the makers' presets");
        fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) { for e in std::fs::read_dir(d).unwrap().flatten() { let p = e.path(); if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|x| x == "json") { out.push(p) } } }
        type All = std::collections::HashMap<(String, String), Value>;
        fn full(all: &All, common: &All, kind: &str, name: &str, deep: usize) -> Map<String, Value> {
            let key = (kind.to_string(), name.to_string());
            let Some(v) = all.get(&key).or_else(|| common.get(&key)).filter(|_| deep < 20) else { return Map::new() };
            let mut out = v["inherits"].as_str().filter(|n| !n.is_empty()).map(|n| full(all, common, kind, n, deep + 1)).unwrap_or_default();
            for n in v["include"].as_array().into_iter().flatten().filter_map(Value::as_str) { out.extend(full(all, common, kind, n, deep + 1)); }
            out.extend(v.as_object().unwrap().clone()); out
        }
        let load = |maker: &std::path::Path| -> All { let mut l = vec![]; walk(maker, &mut l); l.iter().filter_map(|p| serde_json::from_str::<Value>(&std::fs::read_to_string(p).ok()?).ok()).filter(|v| v["name"].is_string() && v["type"].is_string()).map(|v| ((v["type"].as_str().unwrap().to_string(), v["name"].as_str().unwrap().to_string()), v)).collect() };
        let common = load(&root.join("OrcaFilamentLibrary"));
        // what a preset does not say is the engine's own default
        let filled = |m: Map<String, Value>| { let mut p = k1c(); for (k, v) in m { if !p[&k].is_null() { p[&k] = v; } } p };
        let (mut prints, mut filaments) = (0, 0);
        let number = |l: &Texts, i: usize| num(l.get(i).unwrap_or(&l[0]));
        for maker in std::fs::read_dir(&root).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
            let all = load(&maker);
            for ((kind, name), v) in &all {
                if v["instantiation"] != "true" { continue }
                if kind == "process" {
                    prints += 1;
                    let s = state(filled(full(&all, &common, kind, name, 0)), &[]); let l = Lists::of(&s); let p = &l.print;
                    for id in STRENGTHS.iter().chain(&EXTRAS).map(|x| x.0) {
                        let c = if named(id) != "" && STRENGTHS.iter().any(|x| x.0 == id) { json!({"strength": id}) } else { json!({"strength": "standard", "extras": [id]}) };
                        for (k, (to, _)) in &l.wanted(&Choice::read(&c))[0] {
                            let was = p.preset(k); let w = words(0, k).unwrap();
                            for i in 0..was.len().max(to.len()) {
                                let (Some(a), Some(b)) = (number(&was, i), number(to, i)) else { continue };
                                let at = format!("{} {name}: {id} {k} {a} -> {b}", maker.display());
                                if SWITCHES.contains(k) { continue }
                                assert!(b >= w.3 && b <= w.4.max(a), "{at}");   // (one maker says 2000 mm/s for the upper surface: a part of that is still less)
                                if k.contains("speed") || k.contains("acceleration") { assert!(b > 0. && (b <= a || a == 0.), "{at}"); } else if id == "light" { assert!(b <= a.max(1.), "{at}"); } else { assert!(b >= a, "{at}"); }
                            }
                        }
                    }
                    let (w, i) = (p.first("wall_loops").unwrap(), p.first("sparse_infill_density").unwrap());
                    let order = |f: fn(&str, f64) -> f64, v: f64, l: &[&str]| l.windows(2).all(|x| f(x[0], v) <= f(x[1], v));
                    assert!(order(walls_of, w, &["light", "standard", "strong", "extra"]) || w == 0., "{name}"); assert!(order(infill_of, i, &["light", "standard", "strong", "extra"]), "{name}"); assert!(infill_of("impact", i) >= infill_of("strong", i).min(60.), "{name}");
                    if w > 0. {
                        let mut s2 = s.clone(); on(&mut s2); let with = s2.clone(); let mut c = json!({});
                        for way in ["easy", "smooth", "easy"] { act(&mut s2, &mut c, json!({"come": way, "flat": if way == "easy" { 900.0 } else { 0.0 }})); assert_eq!(profile(&json!({"state": s2, "choice": c}))["come_changed"], false, "{name} {way}"); }
                        act(&mut s2, &mut c, json!({"come": "balanced"})); s2["print"]["support_type"]["v"] = with["print"]["support_type"]["v"].clone(); assert_eq!(s2.to_string(), with.to_string(), "{name}");
                        for from in [json!({"strength": "impact", "extras": ["smooth", "fit", "water", "quiet", "tall"]}), json!({"strength": "light", "extras": ["water"]}), json!({"strength": "extra", "extras": []})] {
                            let (mut s, mut c) = (s.clone(), json!({}));
                            act(&mut s, &mut c, json!({"strength": from["strength"]})); for e in from["extras"].as_array().unwrap() { act(&mut s, &mut c, json!({"extra": e, "on": true})); }
                            assert_eq!(profile(&json!({"state": s, "choice": c}))["changed"], false, "{name} {from}");
                            for e in from["extras"].as_array().unwrap() { act(&mut s, &mut c, json!({"extra": e, "on": false})); } act(&mut s, &mut c, json!({"strength": "standard"})); assert!(is_preset(&s), "{name} {from}");
                        }
                    }
                } else if kind == "filament" {
                    let m = full(&all, &common, kind, name, 0); let of = |k: &str| m.get(k).cloned().unwrap_or(json!([]));
                    if texts(&of("nozzle_temperature")).is_empty() { continue }
                    filaments += 1;
                    let v = json!({"nozzle_temperature": of("nozzle_temperature"), "nozzle_temperature_range_high": of("nozzle_temperature_range_high"), "fan_min_speed": of("fan_min_speed"), "additional_cooling_fan_speed": of("additional_cooling_fan_speed")});
                    let kind = texts(&of("filament_type")).first().cloned().unwrap_or_default(); let s = state(k1c(), &[(name, &kind, v)]); let l = Lists::of(&s); let set = &l.materials[0].2;
                    let high = set.first("nozzle_temperature_range_high").unwrap_or(0.);
                    for c in [json!({"strength": "impact"}), json!({"strength": "impact", "extras": ["water", "quiet"]})] {
                        for (k, (to, _)) in &l.wanted(&Choice::read(&c))[1] { for i in 0..to.len() {
                            let (a, b) = (number(&set.preset(k), i).unwrap(), number(to, i).unwrap());
                            if *k == "nozzle_temperature" { assert!(b >= a && b <= a.max(high) && b <= a + 10., "{name} {a} {b}"); } else { assert!(b <= a && b >= 0., "{name} {k} {a} {b}"); }
                        } }
                    }
                }
            }
        }
        assert!(prints > 3000 && filaments > 3000, "{prints} print presets, {filaments} filaments");
    }

    #[test]
    fn the_tries_of_compare() {
        let s = state(k1c(), &[("Generic PLA", "PLA", pla()), ("Generic PETG", "PETG", petg()), ("Generic PLA", "PLA", pla())]);
        let l = tries(&s, &json!({}));
        assert_eq!(l.iter().map(|x| (x.0.as_str(), x.4)).collect::<Vec<_>>(), [("strength:light", false), ("strength:standard", true), ("strength:strong", false), ("strength:extra", false), ("strength:impact", false)]);
        assert_eq!((l[4].3["nozzle_temperature"].clone(), l[4].3["fan_min_speed"].clone(), l[1].3["fan_min_speed"].clone()), (json!(["230", "255", "230"]), json!(["100", "20", "100"]), json!(["100", "40", "100"])));
        assert_eq!((l[4].2.as_str(), l[3].3["wall_loops"].as_str()), ("4 walls, 60 % infill", Some("6")));
        // with an extra on, each of the five has it; what the extra and nobody else sets is in all of them
        let l = tries(&s, &json!({"strength": "standard", "extras": ["quiet"]})); assert!(l.iter().all(|x| x.3["travel_speed"] == "200") && l.iter().all(|x| !x.4));
        // Light and Standard are the same for a light preset
        let mut p = k1c(); p["sparse_infill_density"] = json!("10%"); assert_eq!(tries(&state(p, &[]), &json!({})).len(), 4);
    }

    #[test]
    fn nonsense_gets_an_answer_too() {
        assert!(ask("qualities", &json!({"presets": 7}))["error"].is_string());
        assert!(ask("cheese", &json!({}))["error"].is_string());
    }
}
