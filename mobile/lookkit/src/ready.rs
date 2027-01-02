//! "Everything fits": what stands in the way of the print on this plate, and a button for each that puts it right. Before slicing, from what the engine
//! can tell at once (`look.check`, `look.ways`). Every platform shows the same words: they are made here.
//!
//! Question: {"check": `look.check`, "ways": `look.ways` or nothing, "supports": on, "hold": the edge around is on, "printer": its name, "for": a use of
//! `purpose.rs`, "part": the slot of the parts, "filaments": [kinds], "owned": [{"id", "number", "kind"}] (`stock.rs`), "pull": what an earlier answer said, "skip": [ids that were left], "unit",
//! "found": what the look through the finished print file found (`print_file.found`), while the plate is as it was sliced; its texts in the person's unit}.
//! With "act": {"pull": "x" | "y" | "z" | "", "obj"} the answer has the new "pull" to keep.
//!
//! Answer: {"good", "title", "line", "items": [{"id", "tone", "title", "text", "fixes": [{"do", "text", "main"}]}], "need": [parts to ask `look.ways`
//! for], "pull": {...} or null, "pulls": which of the three ways it pulls now}.
use crate::{purpose::{self, Loaded, Owned}, units::{self, Unit}};
use serde_json::{Value, json};

type V = [f64; 3];
fn dot(a: V, b: V) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn unit(a: V) -> Option<V> { let l = dot(a, a).sqrt(); (l.is_finite() && l > 1e-9).then(|| a.map(|v| v / l)) }
fn vector(v: &Value) -> Option<V> { let l = v.as_array()?; (l.len() == 3).then(|| [0, 1, 2].map(|i| l[i].as_f64().unwrap_or(0.))) }
type M = [V; 3];
fn matrix(v: &Value) -> Option<M> { let l = v.as_array()?; (l.len() == 9).then(|| [0, 1, 2].map(|r| [0, 1, 2].map(|c| l[r * 3 + c].as_f64().unwrap_or(0.)))) }
fn turned(m: &M, v: V) -> V { m.map(|r| dot(r, v)) }
/// the vector that `m` turns into `v`
fn before(m: &M, v: V) -> Option<V> {
    let cross = |a: V, b: V| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let (x, y, z) = (cross(m[1], m[2]), cross(m[2], m[0]), cross(m[0], m[1]));
    let d = dot(m[0], x);
    (d.abs() > 1e-12).then(|| [0, 1, 2].map(|i| (x[i] * v[0] + y[i] * v[1] + z[i] * v[2]) / d))
}

/// A part that lies on this side of it: where that side looks to now.
fn lying(n: V) -> &'static str {
    let big = |i: usize| n[i].abs() > 0.9;
    if big(2) { return if n[2] > 0. { "upside down" } else { "as it is" } }
    if big(1) { return if n[1] > 0. { "on its back" } else { "on its front" } }
    if big(0) { "on its side" } else { "on another side" }
}
/// how steeply it pulls across the layers: 0 along them, 1 straight up
const ALONG: f64 = 0.27;    // 15 degrees
const ACROSS: f64 = 0.5;    // 30 degrees
/// what hangs is worth a word from here on, in mm²: bridges and narrow ledges are left out before
pub const HANGS: f64 = 100.;

struct Part<'a> { obj: u64, name: &'a str, v: &'a Value }
impl Part<'_> {
    fn n(&self, k: &str) -> f64 { self.v[k].as_f64().unwrap_or(0.) }
}
#[derive(Clone, Copy)]
struct Way { to: V, hangs: f64, height: f64, foot: f64, wide: Option<[f64; 2]> }
fn ways(q: &Value, obj: u64) -> Option<Vec<Way>> {
    let l = q["ways"]["parts"].as_array()?.iter().find(|p| p["obj"] == obj)?;
    Some(l["ways"].as_array()?.iter().filter_map(|w| { let n = |k: &str| w[k].as_f64().unwrap_or(0.); Some(Way { to: unit(vector(&w["to"])?)?, hangs: n("hangs"), height: n("height"), foot: n("foot"), wide: w["wide"][0].as_f64().zip(w["wide"][1].as_f64()).map(|w| [w.0, w.1]) }) }).collect())
}

pub fn ask(q: &Value) -> Value {
    let u = Unit::of(q["unit"] == "in");
    let long = |mm: f64, places: usize| units::said(mm, u, places);
    let area = |mm2: f64| { let (n, a) = units::area(mm2, u); format!("{n} {a}") };
    let check = &q["check"];
    let parts: Vec<Part> = check["parts"].as_array().into_iter().flatten().filter(|p| p["inst"].as_u64().unwrap_or(0) == 0 || p["outside"] == true)
        .map(|v| Part { obj: v["obj"].as_u64().unwrap_or(0), name: v["name"].as_str().filter(|t| !t.is_empty()).unwrap_or("The part").trim_end_matches(".stl"), v }).collect();
    if parts.is_empty() { return json!({"good": true, "title": "", "line": "", "items": [], "need": [], "pull": null, "pulls": ""}) }
    let many = parts.iter().map(|p| p.obj).collect::<std::collections::BTreeSet<_>>().len() > 1;
    let who = |p: &Part| if many { p.name.to_string() } else { "It".into() };
    let printer = q["printer"].as_str().filter(|t| !t.is_empty()).unwrap_or("this printer");
    let (max, supports) = (check["height"].as_f64().unwrap_or(0.), q["supports"] == true);
    let bed = check["bed"].as_array().filter(|b| b.len() == 4).map(|b| { let n = |i: usize| b[i].as_f64().unwrap_or(0.); [n(2) - n(0), n(3) - n(1)] });
    let used = q["for"].as_str().unwrap_or("");
    let skipped = |id: &str| q["skip"].as_array().into_iter().flatten().any(|s| s == id);

    // where it pulls, kept in the part's own directions so that it turns with it
    let on = |p: &Value| parts.iter().find(|x| p["obj"] == x.obj && p["name"] == x.v["name"]).and_then(|x| Some((x, matrix(&x.v["turn"])?)));
    let pull = match q["act"]["pull"].as_str() {
        Some(t) => "xyz".find(t).filter(|_| t.len() == 1).and_then(|i| {
            let x = parts.iter().find(|x| q["act"]["obj"].is_null() || q["act"]["obj"] == x.obj)?;
            let mut v = [0.; 3]; v[i] = 1.;
            Some(json!({"obj": x.obj, "name": x.v["name"], "to": unit(before(&matrix(&x.v["turn"])?, v)?)?}))
        }).unwrap_or(Value::Null),
        None => if on(&q["pull"]).is_some() { q["pull"].clone() } else { Value::Null },
    };
    let pulled = on(&pull).and_then(|(x, m)| Some((x.obj, unit(turned(&m, vector(&pull["to"])?))?)));
    let pulls = pulled.map_or("", |(_, v)| ["x", "y", "z"][(0..3).max_by(|a, b| v[*a].abs().total_cmp(&v[*b].abs())).unwrap_or(0)]);

    let mut items: Vec<(u8, Value)> = vec![];
    let mut need: Vec<u64> = vec![];
    let fix = |does: String, text: String, main: bool| json!({"do": does, "text": text, "main": main});
    let lay = |p: &Part, w: &Way| fix(format!("lay:{}:{:.5},{:.5},{:.5}", p.obj, w.to[0], w.to[1], w.to[2]), if lying(w.to) == "upside down" { "Turn it over".into() } else { format!("Lay it {}", lying(w.to)) }, false);
    let mut add = |rank: u8, id: String, tone: &str, title: String, text: String, fixes: Vec<Value>| items.push((rank, json!({"id": id, "tone": tone, "title": title, "text": text, "fixes": fixes})));
    let mut seen = std::collections::BTreeSet::new();
    let mut along = false;
    for p in &parts {
        if p.v["outside"] == true {
            let size = vector(&p.v["size"]);
            let large = match (size, bed) { (Some(s), Some(b)) => s[0].max(s[1]) > b[0].max(b[1]) || s[0].min(s[1]) > b[0].min(b[1]), _ => false };
            let tall = max > 1. && p.n("height") > max + 0.01;
            if large { add(1, format!("large:{}", p.obj), "bad", format!("Too large for the {printer}"), format!("{} is {} x {} wide.", who(p), long(size.unwrap_or_default()[0], 0), long(size.unwrap_or_default()[1], 0)), vec![fix(format!("fit:{}", p.obj), "Make it fit".into(), false)]); }
            else if !tall { add(1, format!("outside:{}", p.obj), "bad", "Not fully on the plate".into(), format!("{} reaches over the edge.", who(p)), vec![fix("arrange".into(), "Move it onto the plate".into(), true)]); }
        }
        if !seen.insert(p.obj) { continue }
        let tall = max > 1. && p.n("height") > max + 0.01;
        let hangs = p.n("hangs") > HANGS;
        let pull = pulled.filter(|x| x.0 == p.obj).map(|x| x.1);
        let lean = |to: V| pull.map_or(0., |v| dot(v, to).abs());
        let bad_pull = used == "load" && pull.is_some() && lean([0., 0., 1.]) > ACROSS;
        if used == "load" && pull.is_some() && !bad_pull { along = true; }
        let others = if tall || hangs || bad_pull { let w = ways(q, p.obj); if w.is_none() { need.push(p.obj); } w.unwrap_or_default() } else { vec![] };
        // lying down has to be worth it: it stays in reach of the nozzle and stands on something
        let on_plate = |w: &Way| match (w.wide, bed) { (Some(w), Some(b)) => w[0].max(w[1]) <= b[0].max(b[1]) && w[0].min(w[1]) <= b[0].min(b[1]), _ => true };
        let fits = |w: &&Way| on_plate(w) && (max <= 1. || w.height <= max) && w.foot >= (p.n("foot") / 4.).clamp(20., 100.) && lying(w.to) != "as it is";
        let best = |l: &mut dyn Iterator<Item = &Way>| l.min_by(|a, b| (a.hangs.max(HANGS), a.height).partial_cmp(&(b.hangs.max(HANGS), b.height)).unwrap_or(std::cmp::Ordering::Equal)).copied();
        if tall {
            let share = (max / p.n("height") * 100.).floor();
            let mut f = vec![];
            if let Some(w) = best(&mut others.iter().filter(fits)) { f.push(lay(p, &w)); }
            if p.n("height") <= max * 2. { f.push(fix(format!("halve:{}", p.obj), "Cut it in two, with pins".into(), false)); }
            f.push(fix(format!("shrink:{}:{share}", p.obj), format!("Make it {share} %"), false));
            add(0, format!("tall:{}", p.obj), "bad", format!("{} too tall for the {printer}", long(p.n("height") - max, 0)), format!("{} is {} high, the printer prints up to {}.", who(p), long(p.n("height"), 0), long(max, 0)), f);
            continue;
        }
        let mut both = false;   // one turn puts the pull right and what hangs as well
        if bad_pull {
            match best(&mut others.iter().filter(fits).filter(|w| lean(w.to) <= ALONG)) {
                Some(w) if !skipped(&format!("pull:{}", p.obj)) => { both = hangs && w.hangs <= HANGS; add(3, format!("pull:{}", p.obj), "warn", "It pulls the layers apart".into(), format!("That is where a print is weakest. {} the pull runs along them{}.", if lying(w.to) == "upside down" { "Turned over,".into() } else { format!("Lying {}", lying(w.to)) }, if both { ", and nothing hangs in the air" } else if w.hangs > HANGS && !hangs { ", but part of it hangs then" } else { "" }), vec![lay(p, &w), fix(format!("leave:pull:{}", p.obj), "Leave it".into(), false)]) },
                None if !others.is_empty() && !skipped(&format!("pull:{}", p.obj)) => add(3, format!("pull:{}", p.obj), "warn", "It pulls the layers apart".into(), "That is where a print is weakest, and it cannot lie any other way here. More strength helps a little.".into(), vec![fix(format!("leave:pull:{}", p.obj), "Leave it".into(), false)]),
                _ => {}
            }
        }
        let flatter = best(&mut others.iter().filter(fits).filter(|w| w.hangs < p.n("hangs") / 4. && (!along || lean(w.to) <= ALONG || pull.is_none())));
        if both {
        } else if hangs && !supports {
            let mut f = vec![fix("supports:on".into(), "Turn on supports".into(), true)];
            if let Some(w) = flatter { f.push(lay(p, &w)); }
            add(2, format!("hangs:{}", p.obj), "warn", "Part of it hangs in the air".into(), format!("From {} up there is nothing under {} of {}. Its first lines would fall.", long(p.n("from"), 0), area(p.n("hangs")), if many { p.name } else { "it" }), f);
        } else if hangs && let Some(w) = flatter && !skipped(&format!("way:{}", p.obj)) && !bad_pull {
            let l = lay(p, &w);
            add(5, format!("way:{}", p.obj), "info", l["text"].as_str().unwrap_or("").into(), if w.hangs <= HANGS { "Nothing hangs in the air then, and it needs no supports.".into() } else { format!("Then {} hang in the air, not {}.", area(w.hangs), area(p.n("hangs"))) }, vec![json!({"do": l["do"], "text": "Turn it", "main": false}), fix(format!("leave:way:{}", p.obj), "Leave it".into(), false)]);
        }
        // a small foot under something tall comes loose
        if p.n("foot") < 100. && p.n("height") > 4. * p.n("foot").max(4.).sqrt() && q["hold"] != true && !skipped(&format!("foot:{}", p.obj)) {
            add(4, format!("foot:{}", p.obj), "warn", "It stands on very little".into(), format!("{} touches the plate with {}. An edge around the first layer holds it.", who(p), area(p.n("foot"))), vec![fix("hold:on".into(), "Add the edge".into(), false), fix(format!("leave:foot:{}", p.obj), "Leave it".into(), false)]);
        }
        if p.n("open") > 0. && !skipped(&format!("open:{}", p.obj)) {
            add(6, format!("open:{}", p.obj), "info", "The model is not closed".into(), format!("{} has {} open edges. They are closed for the print as well as it goes: look at the layers after slicing.", who(p), p.n("open")), vec![fix(format!("leave:open:{}", p.obj), "I know".into(), false)]);
        }
    }
    let kinds: Vec<&str> = q["filaments"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let part = (q["part"].as_u64().unwrap_or(1).max(1) as usize).min(kinds.len().max(1));
    let loaded: Vec<Loaded> = kinds.iter().enumerate().map(|(i, k)| Loaded { slot: i + 1, kind: k }).collect();
    let stands = loaded.get(part - 1).and_then(|l| purpose::stands(used, l.kind));
    let owned: Vec<Owned> = q["owned"].as_array().into_iter().flatten().map(|o| Owned { id: o["id"].as_str().unwrap_or(""), number: o["number"].as_u64().unwrap_or(0), kind: o["kind"].as_str().unwrap_or("") }).collect();
    if let Some(w) = loaded.get(part - 1).and_then(|l| purpose::wrong(used, l, &loaded, &owned)).filter(|_| !skipped("filament")) {
        let t = |k: &str| w[k].as_str().unwrap_or("").to_string();
        add(2, "filament".into(), "warn", t("title"), t("text"), vec![fix(t("do"), if t("better").is_empty() { "Choose a filament".into() } else { format!("Take {}", t("better")) }, false), fix("leave:filament".into(), "Leave it".into(), false)]);
    }
    // a finished file that should not be printed comes before all, and beside "Everything fits" nothing of it may stand
    for (i, t) in q["found"]["troubles"].as_array().into_iter().flatten().enumerate() {
        let s = |k: &str| t[k].as_str().unwrap_or("").to_string();
        let ways = t["set"].as_object().into_iter().flatten().filter_map(|(k, v)| Some(fix(format!("check-set:{k}:{}", v.as_str()?), s("do"), true))).collect();
        if t["stop"] == true { add(0, format!("file:{i}"), "bad", "Don't print this yet".into(), s("text"), ways); } else { add(1, format!("file:{i}"), "warn", "Worth a look before you print".into(), s("text"), ways); }
    }
    items.sort_by_key(|i| i.0);
    items.truncate(5);
    let items: Vec<Value> = items.into_iter().map(|i| i.1).collect();
    let bad = items.iter().filter(|i| i["tone"] != "info").count();
    let mut good: Vec<String> = vec![];
    good.push(if parts.iter().all(|p| p.n("foot") >= 100.) { "flat on the plate".into() } else { "on the plate".into() });
    good.push(if parts.iter().all(|p| p.n("hangs") <= HANGS) { "nothing hangs".into() } else if supports { "supports where it hangs".into() } else { "part of it hangs".into() });
    if along { good.push("the pull runs along the layers".into()); }
    if let Some((purpose::Stand::Good, _)) = stands && !["", "test", "decoration"].contains(&used) { good.push(format!("{} suits it", kinds[part - 1])); }
    if parts.iter().all(|p| p.v["open"] == 0) && good.len() < 4 { good.push("closed model".into()); }
    let mut line = good.join(", "); if let Some(c) = line.get(..1).map(str::to_uppercase) { line.replace_range(..1, &c); }
    json!({"good": bad == 0, "title": if bad == 0 { "Everything fits" } else { "" }, "line": if bad == 0 { line } else { String::new() }, "items": items, "need": need, "pull": pull, "pulls": pulls})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_finished_file_that_is_not_good() {
        let mut a = q(json!({}));
        a["found"] = json!({"stop": false, "troubles": []});
        assert_eq!(ask(&a)["good"], true);
        a["found"]["troubles"] = json!([{"stop": false, "text": "The skirt lies up to 3.5 mm beside the plate.", "set": {"skirt_loops": "0"}, "do": "No skirt"}]);
        let r = ask(&a);
        assert_eq!((&r["good"], r["title"].as_str(), ids(&r), does(&r, 0)), (&json!(false), Some(""), vec!["file:0"], vec!["check-set:skirt_loops:0"]));
        a["found"]["troubles"] = json!([{"stop": true, "text": "The nozzle is off while it prints.", "set": null, "do": ""}]);
        assert_eq!((ask(&a)["items"][0]["tone"].as_str(), ask(&a)["items"][0]["title"].as_str()), (Some("bad"), Some("Don't print this yet")));
    }
    const SAME: [f64; 9] = [1., 0., 0., 0., 1., 0., 0., 0., 1.];
    fn q(part: Value) -> Value {
        let mut p = json!({"obj": 0, "inst": 0, "name": "Bracket", "foot": 400., "hangs": 0., "from": 0., "height": 40., "size": [60., 30., 40.], "outside": false, "open": 0, "turn": SAME});
        for (k, v) in part.as_object().unwrap() { p[k] = v.clone(); }
        json!({"check": {"parts": [p], "height": 250., "bed": [0., 0., 220., 220.]}, "supports": false, "printer": "K1C", "filaments": ["PLA"], "part": 1})
    }
    fn ids(a: &Value) -> Vec<&str> { a["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap()).collect() }
    fn does(a: &Value, i: usize) -> Vec<&str> { a["items"][i]["fixes"].as_array().unwrap().iter().map(|f| f["do"].as_str().unwrap()).collect() }
    fn way(to: V, foot: f64, hangs: f64, height: f64) -> Value { json!({"to": to, "foot": foot, "hangs": hangs, "height": height}) }

    #[test]
    fn nothing_wrong() {
        let a = ask(&q(json!({})));
        assert_eq!((a["good"].as_bool(), a["title"].as_str(), a["line"].as_str(), a["need"].as_array().unwrap().len()), (Some(true), Some("Everything fits"), Some("Flat on the plate, nothing hangs, closed model"), 0));
        assert_eq!(ask(&json!({}))["items"], json!([])); assert_eq!(ask(&json!({"check": {"parts": []}}))["title"], "");
        // an older engine does not say whether the model is closed: then nobody claims it
        assert_eq!(ask(&q(json!({"open": null})))["line"], "Flat on the plate, nothing hangs");
    }
    #[test]
    fn too_tall() {
        let mut x = q(json!({"height": 284., "outside": true}));
        let a = ask(&x); assert_eq!((ids(&a), a["need"].clone()), (vec!["tall:0"], json!([0])), "not also over the edge");
        assert_eq!((a["items"][0]["title"].as_str(), a["items"][0]["text"].as_str(), does(&a, 0)), (Some("34 mm too tall for the K1C"), Some("It is 284 mm high, the printer prints up to 250 mm."), vec!["halve:0", "shrink:0:88"]));
        x["ways"] = json!({"parts": [{"obj": 0, "ways": [way([0., 1., 0.], 900., 0., 60.), way([1., 0., 0.], 2., 0., 50.)]}]});
        let a = ask(&x); assert_eq!((a["items"][0]["fixes"][0]["text"].as_str(), a["need"].clone()), (Some("Lay it on its back"), json!([])));
        // lying down it would reach over the plate
        let mut y = x.clone(); y["ways"]["parts"][0]["ways"][0]["wide"] = json!([60., 284.]); assert_eq!(does(&ask(&y), 0), ["halve:0", "shrink:0:88"]);
        x["check"]["parts"][0]["height"] = json!(700.); assert_eq!(does(&ask(&x), 0), ["lay:0:0.00000,1.00000,0.00000", "shrink:0:35"], "two halves would be too tall as well");
        x["unit"] = json!("in"); assert!(ask(&x)["items"][0]["text"].as_str().unwrap().contains(" in high"));
    }
    #[test]
    fn too_large_or_over_the_edge() {
        assert_eq!(does(&ask(&q(json!({"outside": true}))), 0), ["arrange"]);
        let a = ask(&q(json!({"outside": true, "size": [300., 20., 10.]}))); assert_eq!((ids(&a), does(&a, 0)), (vec!["large:0"], vec!["fit:0"]));
    }
    #[test]
    fn what_hangs_and_another_way_up() {
        let mut x = q(json!({"hangs": 2400., "from": 12.}));
        let a = ask(&x); assert_eq!((a["good"].as_bool(), does(&a, 0), a["need"].clone()), (Some(false), vec!["supports:on"], json!([0])));
        assert_eq!(a["items"][0]["text"], "From 12 mm up there is nothing under 24 cm\u{b2} of it. Its first lines would fall.");
        x["ways"] = json!({"parts": [{"obj": 0, "ways": [way([0., 0., -1.], 400., 2400., 40.), way([0., 0., 1.], 900., 0., 40.), way([0., 1., 0.], 900., 90., 30.)]}]});
        let a = ask(&x); assert_eq!(does(&a, 0), ["supports:on", "lay:0:0.00000,1.00000,0.00000"], "both need none, this one is lower");
        x["supports"] = json!(true);
        let a = ask(&x); assert_eq!((a["good"].as_bool(), ids(&a), a["items"][0]["title"].as_str(), a["line"].as_str()), (Some(true), vec!["way:0"], Some("Lay it on its back"), Some("Flat on the plate, supports where it hangs, closed model")));
        x["skip"] = json!(["way:0"]); assert!(ids(&ask(&x)).is_empty());
    }
    #[test]
    fn where_it_pulls_turns_with_the_part() {
        let mut x = q(json!({})); x["for"] = json!("load"); x["filaments"] = json!(["PETG"]);
        x["act"] = json!({"pull": "z"});
        let a = ask(&x); assert_eq!((a["pulls"].as_str(), a["need"].clone()), (Some("z"), json!([0])));
        x["act"] = Value::Null; x["pull"] = a["pull"].clone();
        x["ways"] = json!({"parts": [{"obj": 0, "ways": [way([0., 1., 0.], 900., 0., 30.), way([0., 0., 1.], 900., 0., 40.)]}]});
        let a = ask(&x); assert_eq!((ids(&a), does(&a, 0)), (vec!["pull:0"], vec!["lay:0:0.00000,1.00000,0.00000", "leave:pull:0"]));
        // lying on its back: y looks down, so z looks along the plate
        x["check"]["parts"][0]["turn"] = json!([1., 0., 0., 0., 0., 1., 0., -1., 0.]);
        let a = ask(&x); assert_eq!((a["good"].as_bool(), a["pulls"].as_str(), a["line"].as_str()), (Some(true), Some("y"), Some("Flat on the plate, nothing hangs, the pull runs along the layers, PETG suits it")));
        // standing again, and an arm hangs: one turn puts both right, so it is said once
        let mut y = x.clone(); y["check"]["parts"][0]["turn"] = json!(SAME); y["check"]["parts"][0]["hangs"] = json!(1700.); y["check"]["parts"][0]["from"] = json!(75.);
        let a = ask(&y); assert_eq!((ids(&a), a["items"][0]["text"].as_str()), (vec!["pull:0"], Some("That is where a print is weakest. Lying on its back the pull runs along them, and nothing hangs in the air.")));
        y["skip"] = json!(["pull:0"]); assert_eq!(ids(&ask(&y)), ["hangs:0"]);
        // another part has its place now
        x["check"]["parts"][0]["name"] = json!("Other"); assert!(ask(&x)["pull"].is_null());
        x["act"] = json!({"pull": ""}); assert!(ask(&x)["pull"].is_null());
        x["act"] = json!({"pull": "x"}); x["check"]["parts"][0]["turn"] = json!([0., 0., 0., 0., 0., 0., 0., 0., 0.]); assert!(ask(&x)["pull"].is_null(), "no such part");
    }
    #[test]
    fn the_filament_and_the_foot() {
        let mut x = q(json!({"foot": 12., "height": 60.})); x["for"] = json!("outdoors"); x["filaments"] = json!(["PLA", "PETG"]);
        let a = ask(&x); assert_eq!((ids(&a), does(&a, 0), does(&a, 1)), (vec!["filament", "foot:0"], vec!["filament:2", "leave:filament"], vec!["hold:on", "leave:foot:0"]));
        x["part"] = json!(2); x["hold"] = json!(true); let a = ask(&x); assert_eq!((a["good"].as_bool(), a["line"].as_str()), (Some(true), Some("On the plate, nothing hangs, closed model")), "PETG is good enough, but nobody says that it is made for that");
        x["filaments"][1] = json!("ASA"); assert_eq!(ask(&x)["line"], "On the plate, nothing hangs, ASA suits it, closed model");
        x["filaments"] = json!(["PLA"]); x["part"] = json!(1); assert_eq!(does(&ask(&x), 0), ["filament:0", "leave:filament"]);
        // small things stand on little and stand well
        assert!(ids(&ask(&q(json!({"foot": 30., "height": 6.})))).is_empty());
    }
    #[test]
    fn many_parts_have_their_names() {
        let mut x = q(json!({"hangs": 300., "from": 5.})); let p = x["check"]["parts"][0].clone();
        for i in 1..9 { let mut p = p.clone(); p["obj"] = json!(i); p["name"] = json!(format!("Part {i}.stl")); x["check"]["parts"].as_array_mut().unwrap().push(p); }
        let a = ask(&x); assert_eq!(ids(&a).len(), 5); assert!(a["items"][1]["text"].as_str().unwrap().contains("of Part 1. Its"));
    }
}
