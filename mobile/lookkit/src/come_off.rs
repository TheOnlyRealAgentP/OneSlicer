//! How supports come off: three ways, and supports from the other filament. The rules only; the screens show them, the engine gets the settings.
//!
//! Like the strengths in easy.rs a way is a short list of settings, worked out from the preset, the layer height, the nozzle, the material and
//! the shape, never fixed numbers. Nobody has taken off a printed support of ours: what is not taken from somewhere is marked as a guess
//! (`Want::guess`), and the wiki says so (supports.md, not-tested.md).
use serde_json::{Value, json};

/// (id, name, what it is for)
pub const WAYS: [(&str, &str, &str); 3] = [
    ("easy", "Easy to remove", "Thin tips that touch the part little"),
    ("balanced", "Balanced", "As the preset has it"),
    ("smooth", "Smooth underside", "A closed layer close under the part"),
];

/// The settings of the print that a way reads or sets, for the question to the engine.
pub const KEYS: [&str; 20] = [
    "support_type", "support_style", "support_thin_tips", "support_thin_tip_diameter", "support_top_z_distance", "support_bottom_z_distance", "support_object_xy_distance", "support_interface_top_layers",
    "support_interface_spacing", "support_interface_pattern", "support_remove_small_overhang", "support_on_build_plate_only", "support_interface_filament", "support_filament", "independent_support_layer_height",
    "enable_support", "layer_height", "nozzle_diameter", "support_threshold_angle", "spiral_mode",
];

/// What is known about the shape on the plate. Nothing known: the careful choice.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    /// the largest flat underside that hangs in the air, in mm²
    pub flat: Option<f64>,
    /// everything that hangs has the plate below it, nothing would have to stand on the part
    pub plate_below: Option<bool>,
}

/// A loaded filament, as the engine has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filament {
    /// "PLA", "PETG-CF"
    pub kind: String,
    /// made for supports, or it dissolves
    pub support: bool,
    pub soluble: bool,
    /// the maker's number for what sticks to each other (filament_adhesiveness_category), 0: not said
    pub family: i64,
}

/// One setting of a way.
#[derive(Clone, Debug, PartialEq)]
pub struct Want { pub key: &'static str, pub to: String, pub why: &'static str, pub guess: bool }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pair { Apart, Sticks, Unknown }

fn num(t: &str) -> Option<f64> { t.trim_end_matches('%').trim().parse().ok().filter(|v: &f64| v.is_finite()) }
fn plain(v: f64) -> String { let t = format!("{v:.2}"); t.trim_end_matches('0').trim_end_matches('.').to_string() }

/// The families of Bambu Lab's own presets (filament_adhesiveness_category), for filaments whose preset says nothing.
fn family(f: &Filament) -> i64 {
    if f.family > 0 { return f.family }
    let kind = f.kind.to_uppercase();
    let is = |t: &str| kind == t || kind.starts_with(&format!("{t}-")) || kind.starts_with(&format!("{t} "));
    // the longer names first: PETG is no PET, and PA-CF is no PLA
    for (names, n) in [(&["PLA"][..], 100), (&["ABS", "ASA"], 200), (&["PETG", "PCTG"], 300), (&["PA", "PA6", "PA12", "PAHT", "NYLON"], 400), (&["PC"], 500), (&["TPU", "TPE"], 600), (&["PET"], 800), (&["PPS"], 801), (&["PE"], 901), (&["PP"], 902)] {
        if names.iter().any(|t| is(t)) { return n }
    }
    0
}

/// Do two filaments come apart when one is printed on the other?
pub fn pair(part: &Filament, other: &Filament) -> Pair {
    let (a, b) = (family(part), family(other));
    if a == b && a > 0 && part.soluble == other.soluble && part.support == other.support { return Pair::Sticks }
    // made for it: what dissolves goes away whatever it stuck to
    if other.soluble || other.support { return Pair::Apart }
    match (a.min(b), a.max(b)) {
        // source: known everywhere, and Bambu Lab sells one support material for both
        (100, 300) => Pair::Apart,
        // source: OrcaSlicer's own advice takes PLA as support for TPU
        (100, 600) if b == 100 => Pair::Apart,
        // guess: TPU welds to most others while it is hot
        (_, 600) => Pair::Sticks,
        // source: sold as one blend, PC-ABS
        (200, 500) => Pair::Sticks,
        _ => Pair::Unknown,
    }
}

/// The settings of a way, only those that differ from the preset. `of` gives the preset's text for a key, `part` is the material of the part,
/// `other` the one for the closed layers under it (its slot, from 1), if the supports are to come from another one.
pub fn rules(way: &str, of: &dyn Fn(&str) -> Option<String>, part: &Filament, shape: Shape, other: Option<(usize, &Filament)>) -> Vec<Want> {
    let first = |k: &str| of(k).and_then(|t| num(t.split(',').next().unwrap_or("")));
    let (layer, nozzle) = (first("layer_height").filter(|h| *h > 0.01).unwrap_or(0.2), first("nozzle_diameter").filter(|n| *n > 0.05).unwrap_or(0.4));
    let mut l: Vec<Want> = vec![];
    let mut add = |key: &'static str, to: String, why: &'static str, guess: bool| l.push(Want { key, to, why, guess });
    let kind = of("support_type").unwrap_or_default();
    // "by hand" stays by hand
    let named = |t: &str| format!("{t}({})", if kind.contains("manual") { "manual" } else { "auto" });
    let gap = first("support_top_z_distance").unwrap_or(layer);
    if let Some((slot, f)) = other {
        // source: what OrcaSlicer itself recommends when a support material is chosen: no gap, no spacing, crossed lines, layers together
        add("support_interface_filament", slot.to_string(), "The layers that touch the part are made of the other filament.", false);
        if f.soluble && !part.soluble { add("support_filament", slot.to_string(), "All of it dissolves.", false); }
        add("support_top_z_distance", "0".into(), "The two don't weld together, so no gap is needed.", false);
        add("support_bottom_z_distance", "0".into(), "The two don't weld together, so no gap is needed.", true);
        add("support_interface_spacing", "0".into(), "A closed layer gives a smooth underside.", false);
        add("support_interface_pattern", "rectilinear_interlaced".into(), "Crossed lines come off in one piece.", false);
        add("support_interface_top_layers", plain(first("support_interface_top_layers").unwrap_or(2.).max(3.)), "Thick enough to come off in one piece.", true);
        add("independent_support_layer_height", "0".into(), "Both filaments end on the same height.", false);
        add("support_thin_tips", "0".into(), "A closed layer needs a wide top.", false);
    } else if way == "easy" {
        let sticky = family(part) == 300 || family(part) == 600;
        // A large flat underside sags between single tips. There, straight supports with an open top come off best.
        if shape.flat.is_some_and(|a| a > 600.) {
            add("support_type", named("normal"), "The underside is large and flat: tips alone would let it sag.", true);
            add("support_thin_tips", "0".into(), "Straight supports have no tips.", false);
            add("support_interface_spacing", plain(first("support_interface_spacing").unwrap_or(0.5).max(0.5)), "An open top layer holds on less.", true);
        } else {
            // source: our own comparison of a plate 40 x 40 mm: 90 places touch it instead of 340 with organic trees
            add("support_type", named("tree"), "Trees touch the part only where they have to.", false);
            add("support_style", "tree_slim".into(), "Slim trees touch the part in the fewest places.", false);
            add("support_thin_tips", "1".into(), "They end in thin points that break off.", false);
            add("support_thin_tip_diameter", plain(2. * nozzle), "Two lines: the thinnest that prints well.", true);
        }
        // guess: a quarter more than one layer, half more for what sticks to itself. More lets the underside sag
        add("support_top_z_distance", plain(gap.max((layer * if sticky { 1.5 } else { 1.25 }).min(0.4))), "A wider gap to the part.", true);
        add("support_object_xy_distance", plain(first("support_object_xy_distance").map_or(0.5, |v| v.max((v * 1.4).min(0.8)))), "More room beside the walls.", true);
        add("support_remove_small_overhang", "1".into(), "Small places hold without.", false);
        if shape.plate_below == Some(true) { add("support_on_build_plate_only", "1".into(), "Nothing stands on the part and leaves marks there.", false); }
    } else if way == "smooth" {
        add("support_thin_tips", "0".into(), "A closed layer needs a wide top.", false);
        add("support_interface_top_layers", plain(first("support_interface_top_layers").unwrap_or(2.).max(3.)), "Closed layers carry the underside evenly.", true);
        add("support_interface_spacing", "0".into(), "No gaps between the lines under the part.", false);
        // guess: half a layer, at least 0.08; less and it welds
        add("support_top_z_distance", plain(gap.min((layer * 0.5).max(0.08))), "As close as it still comes off.", true);
    }
    // what the preset has already is no change; a setting this engine does not know is left out
    l.retain(|w| of(w.key).is_some_and(|p| { let p = p.split(',').next().unwrap_or("").to_string(); match (num(&p), num(&w.to)) { (Some(a), Some(b)) => (a - b).abs() > 1e-6, _ => p != w.to } }));
    l
}

fn filament(v: &Value) -> Filament {
    let on = |k: &str| v[k] == true || v[k].as_str() == Some("1");
    Filament { kind: v["type"].as_str().unwrap_or("").into(), support: on("support"), soluble: on("soluble"), family: v["family"].as_i64().unwrap_or(0) }
}

/// `q`: {"values": {key: {"v": now, "p": the preset's}}, "part": slot of the part's material from 1, "filaments": [{"slot", "name", "type",
/// "support", "soluble", "family"}], "shape": {"flat", "plate_below"}, "way": id, "other": slot or nothing}.
/// The answer: "ways" [{id, name, line, on, count}], "set" for the way that is asked for [{key, to, was, why, guess}], "back": what another way
/// had set and this one does not, back to the preset's, "others" [{slot, name, comes_off: "apart" | "sticks" | "unknown", "text"}], "notes".
pub fn ask(q: &Value) -> Value {
    let text = |k: &str, which: &str| match &q["values"][k][which] { Value::String(t) => Some(t.clone()), Value::Null => None, Value::Array(l) => l.first().and_then(|v| v.as_str().map(str::to_string)), v => Some(v.to_string()) };
    let of = |k: &str| text(k, "p");
    let shape = Shape { flat: q["shape"]["flat"].as_f64(), plate_below: q["shape"]["plate_below"].as_bool() };
    let slot = q["part"].as_u64().unwrap_or(1) as usize;
    let all: Vec<(usize, String, Filament)> = q["filaments"].as_array().into_iter().flatten().enumerate().map(|(i, f)| (f["slot"].as_u64().map_or(i + 1, |s| s as usize), f["name"].as_str().unwrap_or("").to_string(), filament(f))).collect();
    let part = all.iter().find(|f| f.0 == slot).map_or_else(Filament::default, |f| f.2.clone());
    let other = q["other"].as_u64().and_then(|s| all.iter().find(|f| f.0 == s as usize && f.0 != slot));
    let same = |a: &str, b: &str| match (num(a), num(b)) { (Some(a), Some(b)) => (a - b).abs() < 1e-6, _ => a == b };
    let settings = |way: &str, other: Option<&(usize, String, Filament)>| rules(way, &of, &part, shape, other.map(|o| (o.0, &o.2)));
    // all that any way touches; whatever a way does not name has to be as in the preset for it to be on
    let every: Vec<Vec<Want>> = WAYS.iter().map(|w| settings(w.0, None)).chain(all.iter().filter(|o| o.0 != slot).map(|o| settings("smooth", Some(o)))).collect();
    let mut touched: Vec<&'static str> = every.iter().flatten().map(|w| w.key).collect();
    touched.sort_unstable();
    touched.dedup();
    let is = |l: &[Want]| touched.iter().all(|k| { let to = l.iter().find(|w| w.key == *k).map(|w| w.to.clone()).or_else(|| of(k)); match (to, text(k, "v")) { (Some(a), Some(b)) => same(&a, b.split(',').next().unwrap_or("")), _ => true } });
    let ways: Vec<Value> = WAYS.iter().zip(&every).map(|((id, name, line), l)| json!({"id": id, "name": name, "line": line, "on": is(l), "count": l.len()})).collect();
    let others: Vec<Value> = all.iter().filter(|o| o.0 != slot).map(|o| {
        let p = pair(&part, &o.2);
        let say = match p {
            Pair::Apart if o.2.soluble => format!("{} dissolves.", o.2.kind),
            Pair::Apart => format!("{} and {} don't weld together.", part.kind, o.2.kind),
            Pair::Sticks => format!("{} sticks to {}. Supports made of it don't come off.", o.2.kind, part.kind),
            Pair::Unknown => format!("Whether {} comes off {} nobody has told us. Try it on a small part.", o.2.kind, part.kind),
        };
        json!({"slot": o.0, "name": o.1, "comes_off": match p { Pair::Apart => "apart", Pair::Sticks => "sticks", Pair::Unknown => "unknown" }, "text": say, "on": is(&settings("smooth", Some(o)))})
    }).collect();
    let way = q["way"].as_str().unwrap_or("");
    let mut out = json!({"ways": ways, "others": others, "notes": []});
    if !WAYS.iter().any(|w| w.0 == way) && other.is_none() { return out }
    let l = settings(way, other);
    let back: Vec<Value> = touched.iter().filter(|k| !l.iter().any(|w| w.key == **k)).filter_map(|k| { let (v, p) = (text(k, "v")?, of(k)?); (!same(&v, &p)).then(|| json!({"key": k, "to": p})) }).collect();
    let mut notes: Vec<String> = vec![];
    if let Some(o) = other {
        if pair(&part, &o.2) == Pair::Sticks { notes.push(format!("{} sticks to {}. Supports made of it don't come off.", o.2.kind, part.kind)); }
        notes.push("Each layer with both filaments needs a change, which takes time and material.".into());
    }
    if way == "easy" && other.is_none() {
        notes.push(if shape.flat.is_some_and(|a| a > 600.) { "The underside is large and flat, so it gets straight supports with an open top.".into() } else { "The underside gets a little rougher than with a closed layer.".to_string() });
    }
    out["set"] = l.iter().map(|w| json!({"key": w.key, "to": w.to, "was": of(w.key), "why": w.why, "guess": w.guess})).collect();
    out["back"] = back.into();
    out["notes"] = notes.into();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preset(k: &str) -> Option<String> {
        Some(match k {
            "support_type" => "normal(auto)", "support_style" => "default", "support_thin_tips" => "0", "support_thin_tip_diameter" => "0.8", "support_top_z_distance" => "0.2", "support_bottom_z_distance" => "0.2",
            "support_object_xy_distance" => "0.35", "support_interface_top_layers" => "2", "support_interface_spacing" => "0.5", "support_interface_pattern" => "auto", "support_remove_small_overhang" => "1",
            "support_on_build_plate_only" => "0", "support_interface_filament" => "0", "support_filament" => "0", "independent_support_layer_height" => "1", "layer_height" => "0.2", "nozzle_diameter" => "0.4", _ => return None,
        }.into())
    }
    fn of(kind: &str) -> Filament { Filament { kind: kind.into(), ..Default::default() } }
    fn to<'a>(l: &'a [Want], k: &str) -> Option<&'a str> { l.iter().find(|w| w.key == k).map(|w| w.to.as_str()) }

    #[test]
    fn easy_has_tips_and_a_wider_gap() {
        let l = rules("easy", &preset, &of("PLA"), Shape::default(), None);
        assert_eq!((to(&l, "support_type"), to(&l, "support_style"), to(&l, "support_thin_tips")), (Some("tree(auto)"), Some("tree_slim"), Some("1")));
        assert_eq!((to(&l, "support_top_z_distance"), to(&l, "support_object_xy_distance")), (Some("0.25"), Some("0.49")));
        // what the preset has is no change, and what nobody knows is not promised
        assert!(to(&l, "support_remove_small_overhang").is_none() && to(&l, "support_thin_tip_diameter").is_none() && to(&l, "support_on_build_plate_only").is_none());
        assert_eq!(to(&rules("easy", &preset, &of("PETG"), Shape::default(), None), "support_top_z_distance"), Some("0.3"));
        let l = rules("easy", &preset, &of("PLA"), Shape { flat: Some(1600.), plate_below: Some(true) }, None);
        assert_eq!((to(&l, "support_type"), to(&l, "support_thin_tips"), to(&l, "support_on_build_plate_only")), (None, None, Some("1")));
        // supports painted by hand stay so
        let by_hand = |k: &str| if k == "support_type" { Some("normal(manual)".into()) } else { preset(k) };
        assert_eq!(to(&rules("easy", &by_hand, &of("PLA"), Shape::default(), None), "support_type"), Some("tree(manual)"));
    }

    #[test]
    fn it_follows_the_preset() {
        let fine = |k: &str| match k { "layer_height" => Some("0.08".into()), "nozzle_diameter" => Some("0.2,0.2".into()), "support_top_z_distance" => Some("0.08".into()), _ => preset(k) };
        let l = rules("easy", &fine, &of("PLA"), Shape::default(), None);
        assert_eq!((to(&l, "support_thin_tip_diameter"), to(&l, "support_top_z_distance")), (Some("0.4"), Some("0.1")));
        // never closer than the preset for Easy, never farther for Smooth
        let wide = |k: &str| if k == "support_top_z_distance" { Some("0.35".into()) } else { preset(k) };
        assert!(to(&rules("easy", &wide, &of("PLA"), Shape::default(), None), "support_top_z_distance").is_none());
        let l = rules("smooth", &preset, &of("PLA"), Shape::default(), None);
        assert_eq!((to(&l, "support_top_z_distance"), to(&l, "support_interface_top_layers"), to(&l, "support_interface_spacing"), to(&l, "support_type")), (Some("0.1"), Some("3"), Some("0"), None));
        assert!(rules("balanced", &preset, &of("PLA"), Shape::default(), None).is_empty());
        // an engine without thin tips is not asked for them
        let old = |k: &str| if k.contains("thin") { None } else { preset(k) };
        assert!(rules("easy", &old, &of("PLA"), Shape::default(), None).iter().all(|w| !w.key.contains("thin")));
    }

    #[test]
    fn what_comes_apart() {
        assert_eq!(pair(&of("PLA"), &of("PETG")), Pair::Apart);
        assert_eq!(pair(&of("PETG-CF"), &of("PLA-CF")), Pair::Apart);
        assert_eq!(pair(&of("PLA"), &of("PLA-CF")), Pair::Sticks);
        assert_eq!(pair(&of("ABS"), &of("ASA")), Pair::Sticks);
        assert_eq!((pair(&of("TPU"), &of("PLA")), pair(&of("PLA"), &of("TPU"))), (Pair::Apart, Pair::Sticks));
        assert_eq!(pair(&of("ABS"), &of("PETG")), Pair::Unknown);
        assert_eq!(pair(&of("WOOD"), &of("WOOD")), Pair::Unknown);
        assert_eq!(pair(&of("PLA"), &Filament { kind: "PVA".into(), soluble: true, ..Default::default() }), Pair::Apart);
        assert_eq!(pair(&Filament { family: 100, ..of("PLA") }, &Filament { kind: "PLA".into(), support: true, family: 702, ..Default::default() }), Pair::Apart);
        // the maker's own number counts before the name
        assert_eq!(pair(&Filament { family: 300, ..of("PLA") }, &of("PETG")), Pair::Sticks);
    }

    #[test]
    fn from_the_other_filament() {
        let l = rules("smooth", &preset, &of("PLA"), Shape::default(), Some((2, &of("PETG"))));
        assert_eq!((to(&l, "support_interface_filament"), to(&l, "support_top_z_distance"), to(&l, "support_interface_spacing"), to(&l, "support_interface_pattern"), to(&l, "independent_support_layer_height")), (Some("2"), Some("0"), Some("0"), Some("rectilinear_interlaced"), Some("0")));
        assert!(to(&l, "support_filament").is_none());
        let pva = Filament { kind: "PVA".into(), soluble: true, ..Default::default() };
        assert_eq!(to(&rules("smooth", &preset, &of("PLA"), Shape::default(), Some((3, &pva))), "support_filament"), Some("3"));
    }

    #[test]
    fn question_and_answer() {
        let values = |now: &dyn Fn(&str) -> Option<String>| Value::Object(KEYS.iter().filter_map(|k| Some((k.to_string(), json!({"v": now(k)?, "p": preset(k)?})))).collect());
        let ask_of = |now: &dyn Fn(&str) -> Option<String>, more: Value| { let mut q = json!({"values": values(now), "part": 1, "filaments": [{"slot": 1, "name": "Basic", "type": "PLA"}, {"slot": 2, "name": "HF", "type": "PETG"}, {"slot": 3, "name": "Matte", "type": "PLA"}]}); q.as_object_mut().unwrap().extend(more.as_object().unwrap().clone()); ask(&q) };
        let a = ask_of(&preset, json!({}));
        assert_eq!(a["ways"].as_array().unwrap().iter().map(|w| w["on"].as_bool().unwrap()).collect::<Vec<_>>(), [false, true, false]);
        assert!(a["set"].is_null());
        assert_eq!(a["others"].as_array().unwrap().iter().map(|o| o["comes_off"].as_str().unwrap()).collect::<Vec<_>>(), ["apart", "sticks"]);
        // what the answer says is put in: that way is on then, and another one takes it back
        let a = ask_of(&preset, json!({"way": "easy"}));
        let put = a["set"].as_array().unwrap().clone();
        let now = |k: &str| put.iter().find(|s| s["key"] == k).map(|s| s["to"].as_str().unwrap().to_string()).or_else(|| preset(k));
        let b = ask_of(&now, json!({"way": "smooth"}));
        assert_eq!((b["ways"][0]["on"].clone(), b["ways"][1]["on"].clone()), (json!(true), json!(false)));
        assert!(b["back"].as_array().unwrap().iter().any(|x| x["key"] == "support_type" && x["to"] == "normal(auto)"), "{b}");
        assert!(ask_of(&now, json!({"way": "balanced"}))["back"].as_array().unwrap().len() >= put.len() - 1);
        let c = ask_of(&preset, json!({"way": "smooth", "other": 3}));
        assert!(c["notes"][0].as_str().unwrap().contains("sticks"));
        for q in [json!(null), json!({"way": "easy"}), json!({"values": 5, "filaments": {}, "way": "smooth", "other": 9})] { assert!(ask(&q)["ways"].is_array()) }
        // each sentence is one, and no way sets a thing twice
        for w in ["easy", "smooth"] { for s in [Shape::default(), Shape { flat: Some(900.), plate_below: Some(true) }] {
            let l = rules(w, &preset, &of("PLA"), s, None);
            assert!(l.iter().all(|x| x.why.ends_with('.') && KEYS.contains(&x.key)) && l.iter().enumerate().all(|(i, x)| l[..i].iter().all(|y| y.key != x.key)));
        } }
    }
}
