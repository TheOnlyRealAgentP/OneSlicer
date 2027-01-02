//! "No tower: old color goes inside" in words: what was put inside, what found no room, and what one can do about it. The plan itself is the
//! engine's (toolpaths, inside.rs); `colors.inside` tells what came out.
use crate::{cost::clock, purge::THRIFTY};
use serde_json::{Value, json};

/// From here on one sees it beside a clean wall. A guess, like the number itself.
const SEEN: f64 = 5.;
/// cm³ of a usual filament weigh this much
const GRAMS: f64 = 1.24 / 1000.;

struct Short { z: f64, need: f64, left: f64, layer: Option<usize> }

fn grams(mm3: f64) -> String { let g = mm3 * GRAMS; if g < 0.95 { "less than 1 g".into() } else { format!("{g:.0} g") } }
fn times(n: usize) -> String { if n == 1 { "1 color change".into() } else { format!("{n} color changes") } }
fn mm(z: f64) -> String { let t = format!("{z:.1}"); t.trim_end_matches(".0").to_string() }

/// "on the lowest 2 and the top 3 layers", and by height what lies between. Without numbers of the layers: by height.
fn at(short: &[Short], layers: usize) -> String {
    let high = |l: &[&Short]| { let (a, b) = (l.iter().map(|s| s.z).fold(f64::MAX, f64::min), l.iter().map(|s| s.z).fold(0., f64::max)); if b - a < 0.05 { format!("at {} mm", mm(a)) } else { format!("between {} and {} mm", mm(a), mm(b)) } };
    let all: Vec<&Short> = short.iter().collect();
    let mut l: Vec<usize> = match short.iter().map(|s| s.layer).collect::<Option<Vec<_>>>() { Some(l) if layers > 0 => l, _ => return high(&all) };
    l.sort_unstable(); l.dedup();
    // from the plate upward and from the top downward as long as no layer is missing
    let low = l.iter().enumerate().take_while(|(i, v)| *i == **v).count();
    let top = l[low..].iter().rev().enumerate().take_while(|(i, v)| layers > *i && layers - 1 - *i == **v).count();
    let between: Vec<&Short> = short.iter().filter(|s| s.layer.is_some_and(|v| l[low..l.len() - top].contains(&v))).collect();
    let some = |n: usize, w: &str| if n == 1 { format!("the {w} layer") } else { format!("the {w} {n} layers") };
    let ends = match (low, top) { (0, 0) => String::new(), (_, 0) => some(low, "lowest"), (0, _) => some(top, "top"), (1, 1) => "the lowest and the top layer".into(), (a, b) => format!("{} and {}", some(a, "lowest").trim_end_matches(" layers").trim_end_matches(" layer"), some(b, "top")) };
    match (ends.is_empty(), between.is_empty()) { (false, true) => format!("on {ends}"), (true, _) => format!("on {} {}", layers_of(l.len()), high(&between)), _ => format!("on {ends}, and on {} {}", layers_of(l.len() - low - top), high(&between)) }
}
fn layers_of(n: usize) -> String { if n == 1 { "1 layer".into() } else { format!("{n} layers") } }

/// What one way takes more or less than it is now, from the two of them sliced (rows as in `compare::table`): (grams, seconds)
fn price(q: &Value, id: &str) -> Option<(f64, f64)> {
    let of = |is: &dyn Fn(&Value) -> bool| { let r = q["rows"].as_array()?.iter().find(|r| r["state"] == "done" && is(r))?; Some((r["facts"]["filaments"].as_array()?.iter().filter_map(|f| f["grams"].as_f64()).sum::<f64>(), r["facts"]["time"].as_f64()?)) };
    let (now, then) = (of(&|r| r["now"] == true)?, of(&|r| r["id"] == id)?);
    Some((then.0 - now.0, then.1 - now.1))
}
fn said((g, s): (f64, f64)) -> String {
    let (grams, minutes) = (g.abs().round(), (s.abs() / 60.).round());
    let g = if grams < 1. { "The same weight".into() } else { format!("{grams:.0} g {}", if g > 0. { "more" } else { "less" }) };
    let m = if minutes < 1. { "the same time".into() } else { format!("{} {}", clock(minutes * 60.), if s > 0. { "longer" } else { "shorter" }) };
    format!("{g}, {m}.")
}

/// From this firmware on the K2 Plus takes a change of filament step by step. https://wiki.creality.com/en/software/6-0/t-command
const FIRMWARE: [u32; 4] = [1, 1, 4, 8];
/// `None`: not a version one can read
pub fn firmware_fits(text: &str) -> Option<bool> {
    let n: Vec<u32> = text.trim().trim_start_matches(['V', 'v']).split('.').map(|p| p.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()).collect::<Option<_>>()?;
    (n.len() >= 3).then(|| n.iter().copied().chain([0; 4]).take(4).cmp(FIRMWARE) != std::cmp::Ordering::Less)
}
/// The choice of printers that can be told how much to purge but are not yet: null for all others. Its setting is one of the printer.
fn by_file(q: &Value) -> Value {
    let Some(on) = q["by_file"].as_bool() else { return Value::Null };
    let f = q["firmware"].as_str().unwrap_or("").trim();
    let (own, old) = match firmware_fits(f) { Some(true) => (format!(" Yours has {f}."), false), Some(false) => (format!(" Yours has {f}: update it first."), true), None => (String::new(), false) };
    json!({"on": on, "name": "The print file decides how much is purged", "line": format!("Needs firmware 1.1.4.8 or later.{own} Nobody has tried it on a printer yet: stay beside it for the first print."), "off": old && !on, "set": {"purge_by_file": if on { "0" } else { "1" }}})
}

/// The places the old color can go to: (id, name, what it means, its settings). The last one is for printers that purge by themselves.
const PLACES: [(&str, &str, &str, &[(&str, &str)]); 3] = [
    ("tower", "Into a tower", "Every color comes out pure. A tower grows beside the parts.", &[("enable_prime_tower", "1"), ("purge_inside", "0")]),
    ("inside", "Into the part, no tower", "Infill and supports take it, where nobody sees it. Infill is printed before the walls.", &[("enable_prime_tower", "0"), ("purge_inside", "1")]),
    ("own", "Thrown out by the printer", "No tower. The printer drops all of it beside the plate.", &[("enable_prime_tower", "0"), ("purge_inside", "0")]),
];
fn places(q: &Value) -> Value {
    let now = if q["tower"] == true { "tower" } else if q["wanted"] == true { "inside" } else { "own" };
    let itself = q["itself"] == true;
    PLACES.iter().filter(|p| p.0 != "own" || q["chute"] == true || itself || now == "own").map(|(id, name, line, set)| {
        let off = if itself && *id == "inside" { if q["by_file"] == false { "This printer decides by itself how much it purges. First let the print file decide, below." } else { "This printer decides by itself how much it purges, so there is nothing to put into the part." } } else { "" };
        let line = if *id == "own" && q["chute"] != true && !itself { "No tower, and nothing else takes it: walls get a tint of the color before." } else { line };
        json!({"id": id, "name": name, "line": if off.is_empty() { line } else { off }, "on": *id == now, "off": !off.is_empty(), "set": set.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>()})
    }).collect()
}

/// `q`: {"on", "changes", "inside", "left", "short": [{"z", "need", "left"}], "chute", "density_most", "multiplier", "shines", "shines_names":
/// [what is inside, whose wall], "tower", "wanted", "itself"}; amounts in mm³, the density in percent. "tower" and "wanted" are the two settings, "on" says
/// whether the sliced plate was printed this way. "chute": the printer purges what it is told, "itself": it always does and can't be told.
/// The answer: "line" for the preview, "warn" when color can get into a visible wall, "through" when one shines through, and "choices"
/// [{id, name, line, set: {key: text}, fits}], the best first. Nothing of that while it is off. "places" are always there: the same without "fits",
/// with "on".
/// "short" may have "layer", counted from 0, and `q` "layers", how many there are: then the places are told by layer. "rows": the choices sliced
/// beside the project (`compare::tries` with kind "old_color" and these choices as "ways"): each line then ends with its grams and its time.
/// "by_file": whether the print file decides how much is purged, null when this printer has no such choice; "firmware": what the printer says it has.
pub fn ask(q: &Value) -> Value {
    if q["on"] != true { return json!({"on": false, "places": places(q), "by_file": by_file(q)}) }
    let n = |k: &str| q[k].as_f64().filter(|v| v.is_finite()).unwrap_or(0.);
    let changes = n("changes") as usize;
    let short: Vec<Short> = q["short"].as_array().into_iter().flatten().map(|s| { let f = |k: &str| s[k].as_f64().unwrap_or(0.).max(0.); Short { z: f("z"), need: f("need"), left: f("left"), layer: s["layer"].as_u64().map(|v| v as usize) } }).filter(|s| s.left > 1. && s.need > 0.).collect();
    let chute = q["chute"] == true;
    let left: f64 = short.iter().map(|s| s.left).sum();
    let line = if changes == 0 { "No color change on this plate.".to_string() }
        else if short.is_empty() { format!("All {} go into the part, {} in all. Nothing is thrown away.", if changes == 1 { "of the color change".into() } else { times(changes) }, grams(n("inside"))) }
        else { format!("{} of old color go into the part. After {} some finds no room, {} in all.", grams(n("inside")), times(short.len()), grams(left)) };
    let line = line.replace("All of the color change go", "The old color goes");
    let mut out = json!({"on": true, "line": line, "warn": null, "through": null, "choices": [], "places": places(q), "by_file": by_file(q)});
    if let Some(worst) = short.iter().max_by(|a, b| a.left.total_cmp(&b.left)) {
        let at = at(&short, n("layers") as usize);
        if chute { out["rest"] = json!(format!("The printer's own purge takes the rest: {}, {at}.", grams(left))); }
        else { out["warn"] = json!(format!("On this printer nothing else takes the rest. Walls {at} would get a tint of the color before.")); }
        let mut choices: Vec<Value> = vec![];
        // as dense as the worst layer needs; what fits grows with the density
        let most = n("density_most");
        let needed = short.iter().filter(|s| s.need > s.left).map(|s| most * s.need / (s.need - s.left)).fold(0., f64::max);
        let none = short.iter().any(|s| s.need <= s.left);
        if most > 0. && most < 95. {
            let to = if none || needed > 95. { 95. } else { (needed / 5.).ceil() * 5. };
            let fits = !none && needed <= 95.;
            choices.push(json!({"id": "denser", "name": "Denser infill there", "line": format!("Up to {to:.0} %, only on the layers that need it.{}", if fits { " Then all of it fits." } else { " It helps, but is not enough." }), "set": {"purge_inside_density": format!("{to:.0}%")}, "fits": fits}));
        }
        let now = n("multiplier");
        if now > THRIFTY + 0.005 {
            let still = short.iter().filter(|s| s.need * THRIFTY / now - (s.need - s.left) > 1.).count();
            choices.push(json!({"id": "thrifty", "name": "Purge less", "line": format!("Thrifty: colors blend a little longer.{}", if still == 0 { " Then all of it fits.".into() } else { format!(" {} would still be short.", times(still)) }), "set": {"flush_multiplier": format!("{THRIFTY}")}, "fits": still == 0}));
        }
        choices.push(json!({"id": "tower", "name": "A tower as well", "line": "It stays small, because most of the old color still goes into the infill.", "set": {"purge_inside": "0", "enable_prime_tower": "1", "flush_into_infill": "1"}, "fits": true}));
        // what solves it comes first, then what takes less
        let costs: Vec<Option<(f64, f64)>> = choices.iter().map(|c| price(q, c["id"].as_str().unwrap_or(""))).collect();
        for (c, p) in choices.iter_mut().zip(&costs) { if let Some(p) = p { c["line"] = json!(format!("{} {}", c["line"].as_str().unwrap_or(""), said(*p))); c["grams"] = json!(p.0); c["seconds"] = json!(p.1) } }
        if costs.iter().all(Option::is_some) { choices.sort_by(|a, b| { let g = |c: &Value, k: &str| c[k].as_f64().unwrap_or(0.); g(a, "grams").total_cmp(&g(b, "grams")).then(g(a, "seconds").total_cmp(&g(b, "seconds"))) }) }
        choices.sort_by_key(|c| c["fits"] != true);
        out["choices"] = choices.into();
        out["worst"] = json!({"z": worst.z, "left": worst.left});
    }
    let through = n("shines");
    if through >= SEEN {
        let name = |i: usize| q["shines_names"][i].as_str().filter(|t| !t.is_empty()).unwrap_or(["A darker color", "a light wall"][i]).to_string();
        out["through"] = json!(format!("{} may shine through the walls of {}. {}", name(0), name(1), if through > 3. * SEEN { "Two more walls help." } else { "One more wall helps." }));
    }
    out
}

/// (thrown away, all of it, seconds) of a slice, in grams
fn facts(f: &Value) -> Option<(f64, f64, f64)> {
    let l = f["filaments"].as_array()?; let n = |k: &str| l.iter().filter_map(|x| x[k].as_f64()).filter(|v| v.is_finite()).sum::<f64>(); let t = f["time"].as_f64().filter(|t| *t > 0.)?;
    Some((n("purge") + n("tower"), n("grams"), t))
}
/// The row below the filaments, and what each way costs as far as it is known. `q`: {"inside": an answer of `ask`, "facts": of the slice of this plate, null
/// when it is not sliced or changed since, "rows": the tries of Compare with kind "old_color", "tag": the country}.
/// The answer: {"name": where it goes, "note": what that throws away, "places": as they were, each with "cost"}. Null when there is no choice here.
pub fn row(q: &Value) -> Value {
    let Some(places) = q["inside"]["places"].as_array().filter(|l| !l.is_empty()) else { return Value::Null };
    let local = crate::cost::Local::of(q["tag"].as_str().unwrap_or("")); let g = |v: f64| format!("{} g", local.short(v, if v < 10. { 1 } else { 0 }));
    let now = places.iter().find(|p| p["on"] == true).or(places.first()); let id = |v: &Value| v["id"].as_str().unwrap_or("").to_string(); let is = now.map(id).unwrap_or_default();
    let own = facts(&q["facts"]); let tried = |id: &str| q["rows"].as_array().into_iter().flatten().filter(|r| r["state"] == "done").find(|r| r["id"] == id).and_then(|r| facts(&r["facts"]));
    // the tries are for this plate as it is only when the way that is set now came out as it did there
    let fit = own.zip(tried(&is)).is_some_and(|(a, b)| (a.1 - b.1).abs() <= 0.01 * a.1 + 0.02 && (a.2 - b.2).abs() <= 0.01 * a.2 + 2.);
    let cost = |id: &str| if id == is { own } else if fit { tried(id) } else { None };
    let thrown = |v: f64| if v < 0.05 { "Nothing is thrown away".to_string() } else { format!("{} thrown away", g(v)) };
    let places: Vec<Value> = places.iter().map(|p| { let mut p = p.clone(); if let Some((waste, all, time)) = cost(&id(&p)) { p["cost"] = json!(format!("{}. {} and {} in all", thrown(waste), g(all), clock(time))); } p }).collect();
    json!({"name": now.map_or("", |p| p["name"].as_str().unwrap_or("")), "note": own.map_or(String::new(), |o| thrown(o.0)), "places": places})
}
/// For Compare: the places a printer can do, as tries.
pub fn ways(places: &Value) -> Vec<Value> { places.as_array().into_iter().flatten().filter(|p| p["off"] != true).cloned().collect() }

#[cfg(test)]
mod tests {
    use super::*;

    fn q(short: Value, more: Value) -> Value {
        let mut q = json!({"on": true, "changes": 40, "inside": 8000., "left": 0., "short": short, "chute": true, "density_most": 60., "multiplier": 1., "shines": 0.});
        q.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        q
    }

    #[test]
    fn everything_fits() {
        let a = ask(&q(json!([]), json!({})));
        assert_eq!(a["line"], "All 40 color changes go into the part, 10 g in all. Nothing is thrown away.");
        assert!(a["warn"].is_null() && a["through"].is_null() && a["choices"].as_array().unwrap().is_empty());
        assert_eq!(ask(&q(json!([]), json!({"changes": 1})))["line"], "The old color goes into the part, 10 g in all. Nothing is thrown away.");
        assert_eq!(ask(&json!({"on": false}))["on"], false);
        assert_eq!(ask(&json!(null))["on"], false);
        assert_eq!(ask(&q(json!([]), json!({"changes": 0})))["line"], "No color change on this plate.");
    }

    #[test]
    fn when_room_is_short() {
        let l = json!([{"z": 0.4, "need": 200., "left": 50.}, {"z": 12., "need": 200., "left": 20.}]);
        let a = ask(&q(l.clone(), json!({})));
        assert!(a["line"].as_str().unwrap().contains("2 color changes") && a["rest"].as_str().unwrap().contains("between 0.4 and 12 mm") && a["warn"].is_null());
        let ids = |a: &Value| a["choices"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(ids(&a), ["denser", "thrifty", "tower"]);
        assert_eq!(a["choices"][0]["set"]["purge_inside_density"], "80%");
        // a printer that can't purge: it is a warning, and never silent
        assert!(ask(&q(l, json!({"chute": false})))["warn"].as_str().unwrap().contains("tint"));
        // nothing fits at all: what solves it comes first
        let a = ask(&q(json!([{"z": 3., "need": 500., "left": 500.}]), json!({})));
        assert_eq!(ids(&a), ["tower", "denser", "thrifty"]);
        assert!(a["choices"][1]["line"].as_str().unwrap().contains("not enough") && a["choices"][2]["line"].as_str().unwrap().contains("1 color change would"));
        // thrifty already, and as dense as it goes: only the tower is left
        assert_eq!(ids(&ask(&q(json!([{"z": 3., "need": 90., "left": 30.}]), json!({"density_most": 95., "multiplier": 0.3})))), ["tower"]);
    }

    #[test]
    fn where_it_can_go() {
        let on = |q: Value| { let a = ask(&q); let l = a["places"].as_array().unwrap().clone(); (l.iter().map(|p| p["id"].as_str().unwrap().to_string()).collect::<Vec<_>>().join(" "), l.iter().find(|p| p["on"] == true).map(|p| p["id"].as_str().unwrap().to_string()).unwrap()) };
        let is = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(on(json!({"tower": true, "wanted": true, "chute": false})), is("tower inside", "tower"));
        assert_eq!(on(json!({"tower": false, "wanted": true, "chute": true})), is("tower inside own", "inside"));
        assert_eq!(on(json!({"tower": false, "wanted": false, "chute": false})), is("tower inside own", "own"));
        assert!(ask(&json!({"tower": false, "chute": false}))["places"][2]["line"].as_str().unwrap().contains("tint"));
        let a = ask(&json!({"tower": true, "itself": true}));
        assert!(a["places"][1]["off"] == true && a["places"][1]["line"].as_str().unwrap().contains("decides by itself") && a["places"][2]["line"].as_str().unwrap().contains("drops all"));
        assert_eq!(ask(&json!({"on": true, "wanted": true}))["places"][1]["set"], json!({"enable_prime_tower": "0", "purge_inside": "1"}));
    }

    #[test]
    fn what_shines_through() {
        let a = ask(&q(json!([]), json!({"shines": 8., "shines_names": ["Black PLA", "White PLA"]})));
        assert_eq!(a["through"], "Black PLA may shine through the walls of White PLA. One more wall helps.");
        assert!(ask(&q(json!([]), json!({"shines": 40.})))["through"].as_str().unwrap().ends_with("Two more walls help."));
        assert!(ask(&q(json!([]), json!({"shines": 2.})))["through"].is_null());
    }

    #[test]
    fn where_it_is_short() {
        let l = |v: &[usize]| v.iter().map(|k| json!({"z": (k + 1) as f64 * 0.2, "need": 200., "left": 50., "layer": k})).collect::<Vec<_>>();
        let warn = |v: &[usize]| ask(&q(json!(l(v)), json!({"chute": false, "layers": 100})))["warn"].as_str().unwrap().to_string();
        for (v, text) in [(&[0usize, 1, 97, 98, 99][..], "Walls on the lowest 2 and the top 3 layers would"), (&[0], "Walls on the lowest layer would"), (&[99], "on the top layer would"), (&[0, 99], "on the lowest and the top layer would"), (&[1, 2], "on 2 layers between 0.4 and 0.6 mm would"),
            (&[0, 1, 40, 99], "on the lowest 2 and the top layer, and on 1 layer at 8.2 mm would"), (&[0, 0, 1, 1, 98, 99, 99], "on the lowest 2 and the top 2 layers would")] { assert!(warn(v).contains(text), "{}", warn(v)) }
        // all layers of a flat print, and numbers that make no sense
        let all: Vec<usize> = (0..100).collect(); assert!(warn(&all).contains("on the lowest 100 layers"));
        assert!(warn(&[500]).contains("on 1 layer at"));
    }

    #[test]
    fn what_each_way_takes() {
        let l = json!([{"z": 0.4, "need": 200., "left": 50.}]); let row = |id: &str, g: f64, t: f64| json!({"id": id, "now": id == "now", "state": "done", "facts": {"time": t, "filaments": [{"grams": g}]}});
        let r = json!({"rows": [row("now", 100., 36000.), row("denser", 103.2, 36720.), row("thrifty", 98., 36000.), row("tower", 120., 41000.)]});
        let a = ask(&q(l.clone(), r)); let lines: Vec<&str> = a["choices"].as_array().unwrap().iter().map(|c| c["line"].as_str().unwrap()).collect();
        assert!(lines[0].starts_with("Thrifty") && lines[0].ends_with("fits. 2 g less, the same time."), "{lines:?}");
        assert!(lines[1].ends_with("3 g more, 12 min longer."), "{lines:?}"); assert!(lines[2].contains("20 g more, 1 h 23 min longer."), "{lines:?}");
        // one of them is not sliced yet: nothing changes its place
        let a = ask(&q(l, json!({"rows": [row("now", 100., 36000.), row("thrifty", 98., 36000.), {"id": "denser", "state": "slicing"}]}))); assert_eq!(a["choices"][0]["id"], "denser"); assert!(a["choices"][1]["line"].as_str().unwrap().contains("2 g less"));
    }

    #[test]
    fn who_decides_about_the_purge() {
        assert_eq!(["1.1.4.8", "V1.1.8.2", "1.1.4.7", "1.1.5", "2.0.0.1", "1.0.9.9", "1.1.4.8-beta", "", "new", "1.1"].map(firmware_fits), [Some(true), Some(true), Some(false), Some(true), Some(true), Some(false), Some(true), None, None, None]);
        let a = |q: Value| ask(&q)["by_file"].clone();
        assert!(a(json!({"by_file": null})).is_null() && a(json!({})).is_null());
        let x = a(json!({"by_file": false, "itself": true})); assert!(x["on"] == false && x["off"] == false && x["set"]["purge_by_file"] == "1" && !x["line"].as_str().unwrap().contains("Yours"));
        let x = a(json!({"by_file": false, "firmware": "1.1.8.2"})); assert!(x["line"].as_str().unwrap().contains("Yours has 1.1.8.2. Nobody") && x["off"] == false);
        let x = a(json!({"by_file": false, "firmware": "1.1.2.1"})); assert!(x["line"].as_str().unwrap().contains("update it first") && x["off"] == true);
        assert!(ask(&json!({"by_file": false, "itself": true}))["places"][1]["line"].as_str().unwrap().contains("First let the print file decide"));
    }

    #[test]
    fn the_row_says_where_and_what_it_costs() {
        let f = |purge: f64, tower: f64, all: f64, t: f64| json!({"time": t, "filaments": [{"grams": all - 20., "purge": purge, "tower": tower}, {"grams": 20., "purge": 0., "tower": 0.}]});
        let inside = ask(&json!({"tower": true, "chute": true})); let r = |id: &str, f: Value| json!({"id": id, "state": "done", "facts": f});
        let a = row(&json!({"inside": inside})); assert_eq!((a["name"].as_str(), a["note"].as_str()), (Some("Into a tower"), Some(""))); assert!(a["places"].as_array().unwrap().iter().all(|p| p["cost"].is_null()));
        // sliced: this way is known, and the others after Compare
        let mut q = json!({"inside": inside, "facts": f(4., 8.4, 92., 7200.)}); let a = row(&q); assert_eq!((a["note"].as_str(), a["places"][0]["cost"].as_str(), a["places"][1]["cost"].is_null()), (Some("12 g thrown away"), Some("12 g thrown away. 92 g and 2 h in all"), true));
        q["rows"] = json!([r("tower", f(4., 8.4, 92., 7200.)), r("inside", f(0., 0., 80., 6600.)), {"id": "own", "state": "error"}]); let a = row(&q); assert_eq!(a["places"][1]["cost"], "Nothing is thrown away. 80 g and 1 h 50 min in all"); assert!(a["places"][2]["cost"].is_null());
        // something else was changed since: what was tried then does not count
        q["facts"] = f(4., 8.4, 120., 9000.); assert!(row(&q)["places"][1]["cost"].is_null()); q["facts"] = Value::Null; assert!(row(&q)["places"][1]["cost"].is_null());
        for bad in [json!({}), json!({"inside": {"places": []}}), json!(null)] { assert!(row(&bad).is_null()); }
        let w = ways(&ask(&json!({"tower": true, "itself": true}))["places"]); assert_eq!(w.iter().map(|p| p["id"].as_str().unwrap()).collect::<Vec<_>>(), ["tower", "own"]);
    }
}
