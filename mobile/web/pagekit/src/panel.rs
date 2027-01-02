//! The settings of Intermediate and Pro, and the parts of the panel both have: printer, materials, presets.
use crate::{
    draw::{icon, large, tile},
    drawings::Shown,
    middle::{self, Def, Kind as What},
    settings::{self, Kind, Row, TABS},
    state::{Mode, State},
    words::{escape as esc, number, printer_name, short_preset},
};
use std::fmt::Write;

fn on(yes: bool) -> &'static str {
    if yes { "true" } else { "false" }
}
fn tool(id: &str, does: &str, ic: &str, name: &str) -> String {
    format!(r#"<button class="square" id="{id}" data-do="{does}" aria-label="{name}" title="{name}">{}</button>"#, icon(ic))
}
/// "3 changed", in the main color; nothing when nothing is
fn count(n: usize) -> String {
    if n == 0 { String::new() } else { format!(r#"<small class="n">{n} changed</small>"#) }
}

pub fn panel(s: &State) -> String {
    let (pro, n) = (s.mode() == Mode::Pro, s.parts().len());
    // what is shown below: the settings (in Pro of what), or the parts
    let mut what = r#"<div class="seg what" role="radiogroup" aria-label="Shown below">"#.to_string();
    let mut one = |id: &str, name: &str, now: bool, more: String| { let _ = write!(what, r#"<label><input type="radio" name="what" id="kind-{id}" data-do="kind:{id}"{}><span>{name}{more}</span></label>"#, if now { " checked" } else { "" }); };
    if pro {
        for (id, name) in TABS { one(id, name, !s.parts_shown && tab(s) == id, if s.changes(id).is_empty() { String::new() } else { DOT.into() }); }
    } else {
        one("all", "Settings", !s.parts_shown, String::new());
    }
    one("parts", "Parts", s.parts_shown, if n > 0 { format!(" <small>{n}</small>") } else { String::new() });
    what += "</div>";
    if let Some((obj, vol)) = s.scope { return process(s, &crate::tools::scope(s, obj, vol)) }
    printer(s) + &materials(s) + &if s.parts_shown { format!(r#"<section class="box process" aria-label="Shown below">{what}</section><section class="box">{}{}</section>"#, crate::tools::plates(s, "plate-of", true), crate::tools::list(s)) } else { process(s, &what) }
}
const DOT: &str = r#" <i class="dot"></i><span class="hide">changed</span>"#;

// ---- printer, materials --------------------------------------------------------------------------------------------------------------

/// the nozzle and the surface of the plate
pub fn printer_choices(s: &State) -> String {
    let model = s.brands.iter().find(|b| b.id == s.choice.brand).and_then(|b| b.models.iter().find(|m| m.0 == s.choice.model));
    let nozzles: String = model.map(|m| m.1.iter().map(|n| format!(r#"<option{}>{}</option>"#, if *n == s.choice.nozzle { " selected" } else { "" }, esc(n))).collect()).unwrap_or_default();
    // a printer of the person's own has one nozzle: with another one it would be the maker's plain printer again, with that one's plate
    let own = crate::own_plate::name(s).is_some();
    let nozzles = if own { format!(r#"<option selected>{}</option><option value="+">Another</option>"#, esc(&s.choice.nozzle)) } else { nozzles };
    let mut o = format!(r#"<div class="pair"><label>Nozzle<select id="nozzle" data-do="nozzle">{nozzles}</select></label>"#);
    let bed = &s.presets["printer"]["bed_type"];
    if bed["enabled"] == true && bed["types"].as_array().is_some_and(|t| t.len() > 1) {
        let types: String = bed["types"].as_array().into_iter().flatten().map(|t| format!(r#"<option value="{}"{}>{}</option>"#, t["value"], if t["value"] == bed["value"] { " selected" } else { "" }, esc(t["label"].as_str().unwrap_or("")))).collect();
        o += &format!(r#"<label>Plate type<select id="bed" data-do="bed">{types}</select></label>"#);
    }
    o + "</div>"
}
fn printer(s: &State) -> String {
    let name = s.presets["printer"]["name"].as_str().unwrap_or("");
    let shown = if let Some(n) = crate::own_plate::name(s) { n.to_string() } else if s.choice.model.is_empty() { printer_name(name).0 } else { s.choice.model.clone() };
    let sub = if crate::own_plate::name(s).is_some() { esc(&s.choice.model) } else if s.conf["printer"]["is_user"] == true { esc(short_preset(name)) } else { "Printer".into() };
    format!(r#"<section class="box" aria-label="Printer"><button class="row" id="printer" data-do="printer">{}<span><small>{sub}</small><b>{}</b></span>{}{}</button>{}</section>"#, icon("printer"), esc(&shown), count(s.changes("printer").len()), icon("right"), printer_choices(s) + &crate::feeding::asks(s) + &crate::feeding::row(s))
}
fn materials(s: &State) -> String {
    let slots = s.materials();
    let mut o = String::from(r#"<section class="box mats" aria-label="Materials">"#);
    for (i, f) in slots.iter().map(|(i, f)| (*i, f)) {
        let color = f["color"].as_str().filter(|c| c.len() == 7).unwrap_or("#888888");
        let _ = write!(o, r#"<div class="mat"><input type="color" id="color-{i}" data-do="color:{i}" value="{}" aria-label="Color of material {}"><button class="row" id="mat-{i}" data-do="material:{i}"><span><small>{}</small><b>{}</b></span>{}{}</button>{}{}{}</div>"#,
            esc(color), i + 1, if slots.len() > 1 { format!("Material {}", i + 1) } else { "Material".into() }, esc(short_preset(f["label"].as_str().unwrap_or(""))), if s.choice.edit == i { count(s.changes("filament").len()) } else { String::new() }, icon("right"), crate::stock_box::at_slot(s, i),
            if slots.len() > 1 { tool(&format!("mat-del-{i}"), &format!("slot-remove:{i}"), "minus", &format!("Remove material {}", i + 1)) } else { String::new() },
            if i + 1 == slots.len() && i < 15 { tool("slot-add", "slot-add", "plus", "Add a material") } else { String::new() });
    }
    o + &crate::mixing::rows(s) + &crate::purging::row(s) + &crate::feeding::below(s) + "</section>"
}

// ---- how it is printed -----------------------------------------------------------------------------------------------------------------

fn process(s: &State, what: &str) -> String {
    let pro = s.mode() == Mode::Pro;
    let part = s.scope.is_some();
    let kind = if pro && !part { tab(s) } else { "print" };
    let mut body = what.to_string();
    if !part { body += &format!(r#"<div class="preset">{}{}{}</div>"#, presets(s, kind), tool("save-preset", &format!("save-preset:{kind}"), "save", "Save as a preset of my own"), tool("own-presets", "own-presets", "folder", "My presets")); }
    // in Intermediate what differs from the maker's preset counts, as it is marked in the list
    let n = if pro && part { s.changes("print").len() } else if pro { TABS.iter().map(|t| s.changes(t.0).len()).sum() } else { middle::GROUPS.iter().flat_map(|g| defs(s, g)).filter(|d| now(s, d).changed).count() };
    // Intermediate: the strengths and extras stand between the preset they are worked out from and the settings
    let above = if pro || part { String::new() } else { format!(r#"<section class="box" aria-label="Preset">{}</section>{}"#, std::mem::take(&mut body), crate::strengths::bar(s)) };
    let _ = write!(body, r#"<div class="seek"><label class="find">{}<input type="search" id="search" data-do="search" value="{}" placeholder="{}" aria-label="Find a setting" autocomplete="off" spellcheck="false" aria-controls="settings"></label>{}</div>"#, icon("search"), esc(&s.search), if pro { "Find any setting" } else { "Find a setting" },
        if n > 0 || s.only_changed { format!(r#"<button class="chip" id="only-changed" data-do="only-changed" aria-pressed="{}">Changed <b>{n}</b></button>"#, on(s.only_changed)) } else { String::new() });
    // what stands between the two marks is replaced alone while something is typed into the search (page.rs)
    format!(r#"{above}<section class="box process" aria-label="Settings">{body}</section><div id="settings" class="{}">{LIST}{}{LIST}</div>"#, if pro { "raws" } else { "sets" }, list(s))
}
pub const LIST: &str = "<!--list-->";

/// The presets of a kind that fit: the person's own first.
fn presets(s: &State, kind: &str) -> String {
    let now = s.conf[kind]["preset"].as_str().unwrap_or("");
    let several = s.slots().len() > 1;
    match kind {
        "print" => {
            let all: Vec<(&str, &str, bool)> = s.prints["presets"].as_array().into_iter().flatten().map(|p| (p["name"].as_str().unwrap_or(""), p["label"].as_str().unwrap_or(""), p["system"] == true)).collect();
            let opts = |system: bool| -> String { all.iter().filter(|p| p.2 == system).map(|p| format!(r#"<option value="{}"{}>{}</option>"#, esc(p.0), if p.0 == now { " selected" } else { "" }, esc(short_preset(p.1)))).collect() };
            let (own, makers) = (opts(false), opts(true));
            format!(r#"<select id="preset" data-do="preset:print" aria-label="Print preset">{}</select>"#, if own.is_empty() { makers } else { format!(r#"<optgroup label="My own">{own}</optgroup><optgroup label="From the maker">{makers}</optgroup>"#) })
        }
        "filament" if several => format!(r#"<select id="preset" data-do="edit" aria-label="Settings of which material">{}</select>"#, s.slots().iter().enumerate().map(|(i, f)| format!(r#"<option value="{i}"{}>{}: {}</option>"#, if i == s.choice.edit { " selected" } else { "" }, i + 1, esc(short_preset(f["label"].as_str().unwrap_or(""))))).collect::<String>()),
        "filament" => format!(r#"<button class="wide" id="preset" data-do="material:0"><span>{}</span></button>"#, esc(short_preset(now))),
        _ => format!(r#"<button class="wide" id="preset" data-do="printer"><span>{}</span></button>"#, esc(now)),
    }
}

/// What stands below: also shown alone while something is typed into the search.
pub fn list(s: &State) -> String {
    crate::easy_box::found(s) + &if s.mode() == Mode::Pro { units_found(s) + &pro(s) } else { middle_list(s) }
}

// ---- Intermediate --------------------------------------------------------------------------------------------------------------------------

/// The engine's plate types (BedType) by their number.
const BEDS: [&str; 8] = ["Default Plate", "Cool Plate", "Engineering Plate", "High Temp Plate", "Textured PEI Plate", "Textured Cool Plate", "Supertack Plate", "Epoxy Resin Plate"];
/// what the person reads, the engine's word
fn options(s: &State, d: &Def) -> Vec<(String, String)> {
    if d.key() != "curr_bed_type" { return d.options.iter().map(|o| (o.0.to_string(), o.1.to_string())).collect() }
    s.presets["printer"]["bed_type"]["types"].as_array().into_iter().flatten().filter_map(|t| Some((t["label"].as_str()?.to_string(), BEDS.get(t["value"].as_u64()? as usize)?.to_string()))).collect()
}
/// what is said to the engine when the option with this number is chosen; for a plate its number
pub fn option(s: &State, d: &Def, i: usize) -> Option<String> {
    let word = options(s, d).get(i)?.1.clone();
    if d.key() == "curr_bed_type" { BEDS.iter().position(|b| *b == word).map(|b| b.to_string()) } else { Some(word) }
}

/// what a setting is now
pub struct Now {
    pub text: String,
    pub preset: String,
    pub changed: bool,
    pub off: Option<String>,
}
pub fn now(s: &State, d: &Def) -> Now {
    let keys = d.keys_on(s.bed());
    let get = |w: &str| s.values[keys[0]][w].as_str().unwrap_or("").to_string();
    let (mut text, mut preset) = (get("v"), get("p"));
    if s.scope.is_some() {
        // of one part: what it has, against what all have
        let of = |home: &str| { let v = &s.conf[home]["values"][keys[0]]; v.as_str().or(v[0].as_str()).unwrap_or("").to_string() };
        return Now { text: of("part"), preset: of("print"), changed: keys.iter().any(|k| s.changes("print").iter().any(|c| c == k)), off: s.off(d.home, keys[0]) }
    }
    let differs = keys.iter().any(|k| !settings::same(s.values[*k]["v"].as_str().unwrap_or(""), s.values[*k]["p"].as_str().unwrap_or("")));
    let off = if d.home == "project" { (s.presets["printer"]["bed_type"]["enabled"] != true).then(|| "This printer has one kind of plate.".to_string()) } else { s.off(d.home, keys[0]) };
    // a material that leaves it to the printer or to the print settings: what they have
    let printers = |t: String| if t != "nil" { t } else { let v = keys[0].strip_prefix("filament_print_").map_or_else(|| &s.conf["printer"]["values"][keys[0].trim_start_matches("filament_")], |k| &s.conf["print"]["values"][k]); v.as_str().or(v[0].as_str()).unwrap_or("").to_string() };
    // the engine calls that off, because there is no value of its own yet; here one gives it one by changing it
    let left = d.home == "filament" && { let v = &s.conf["filament"]["values"][keys[0]]; text == "nil" || v == "nil" || v[0] == "nil" };
    let off = if left { None } else { off };
    (text, preset) = (printers(text), printers(preset));
    Now { changed: differs && d.home != "project" && !preset.is_empty(), text, preset, off }
}
fn unit(s: &State, d: &Def, value: &str) -> String {
    if d.unit.is_empty() { String::new() } else { format!(" <small>{}</small>", warmth(s, d.unit, value)) }
}
/// \u{b0}C stays; who measures in inches sees \u{b0}F small beside it
fn warmth(s: &State, unit: &str, value: &str) -> String {
    match value.trim().parse::<f64>() { Ok(c) if ["\u{b0}C", "\u{2103}"].contains(&unit) => crate::view::beside(&esc(unit), s, || format!("{} \u{b0}F", crate::units::fahrenheit(c))), _ => esc(unit) }
}
/// The search also finds the switch for what sizes are shown in.
fn units_found(s: &State) -> String {
    crate::calib::found(s) + &units_only(s)
}
fn units_only(s: &State) -> String {
    let q = s.search.trim().to_lowercase();
    if q.len() < 2 || !["units", "inches", "metric", "imperial", "millimeters", "us sizes", "measurement"].iter().any(|w| w.starts_with(&q)) && q != "mm" { return String::new() }
    format!(r#"<div class="line">Sizes in{}</div>"#, crate::tools::unit_switch(s, "found-unit"))
}
/// The drawing of a setting at a value. The amount of infill is drawn in its pattern.
fn shown<'a>(s: &State, d: &Def, value: &str, text: &'a str) -> Shown<'a> {
    let v = d.read(value).unwrap_or(match value { "Engineering Plate" => 1., "Supertack Plate" => 2., _ => 0. });
    let second = if d.key() == "sparse_infill_density" { middle::def("sparse_infill_pattern").map_or(0., |_| crate::infill::index(s.now("sparse_infill_pattern")) as f64) } else { 0. };
    let choice = if d.kind == What::Number { i64::from(d.draw == crate::drawings::Draw::Brim && s.now("brim_type") != "no_brim") } else if d.draw == crate::drawings::Draw::InfillPattern { crate::infill::index(value) as i64 } else { v as i64 };
    Shown { value: v, choice, second, text, dot: 0. }
}
/// While a scale is dragged: (tile, large drawing, the number in the field, how far along the scale in percent).
pub fn draft(s: &State, d: &Def, value: f64) -> (String, String, String, f64) {
    let t = d.write(value);
    let text = format!("{} {}", d.say(&t), d.unit);
    (tile(d.draw, shown(s, d, &t, ""), 46.), large(d.draw, shown(s, d, &t, text.trim())), d.say(&t), along(d, value))
}
fn along(d: &Def, v: f64) -> f64 {
    ((v - d.from) / (d.to - d.from) * 100.).clamp(0., 100.)
}

/// the settings of a group that are shown: a part has not all of them
fn defs<'a>(s: &'a State, g: &'a middle::Group) -> impl Iterator<Item = &'a Def> {
    g.defs.iter().filter(|d| s.scope.is_none() || !s.conf["part"]["values"][d.key()].is_null())
}
fn middle_list(s: &State) -> String {
    let mut o = String::new();
    let looking = !s.search.trim().is_empty() || s.only_changed;
    let has: Vec<&middle::Group> = middle::GROUPS.iter().filter(|g| defs(s, g).next().is_some()).collect();
    let Some(group) = has.iter().find(|g| g.id == s.choice.group).or(has.first()) else { return String::new() };
    o += r#"<nav class="rail" aria-label="Groups of settings">"#;
    for g in &has {
        let n = defs(s, g).filter(|d| now(s, d).changed).count();
        let _ = write!(o, r#"<button id="group-{}" data-do="group:{}" aria-pressed="{}">{}<span>{}</span>{}</button>"#, g.id, g.id, on(!looking && g.id == group.id), icon(g.icon), g.name, if n > 0 { format!(r#"<i class="dot" title="{n} changed"></i><span class="hide">{n} changed</span>"#) } else { String::new() });
    }
    o += "</nav><div class=\"list\">";
    if looking {
        let all: Vec<&Def> = has.iter().flat_map(|g| defs(s, g)).filter(|d| !s.only_changed || now(s, d).changed).collect();
        let found: Vec<&Def> = if s.search.trim().is_empty() { all } else {
            let list: Vec<crate::find::Entry> = all.iter().map(|d| crate::find::Entry { name: d.name, key: d.key(), place: "", help: d.note }).collect();
            crate::find::find(&s.search, &list).into_iter().map(|i| all[i]).collect()
        };
        let units = units_found(s);
        o += &units;
        if found.is_empty() && units.is_empty() { o += &format!(r#"<p class="q" role="status">{}</p>"#, if s.search.trim().is_empty() { "Nothing is changed." } else { "Not among these settings. Pro has all of them." }); }
        for d in found { o += &setting(s, d); }
    } else {
        let _ = write!(o, "<h3>{}</h3>", group.name);
        if group.id == "heat" {
            let _ = write!(o, r#"<p class="q">For {}.</p>"#, esc(short_preset(s.conf["filament"]["preset"].as_str().unwrap_or("the first material"))));
            if s.slots().len() > 1 { o += &format!(r#"<label class="line">Material {}</label>"#, presets(s, "filament").replace("id=\"preset\"", "id=\"edit\"")); }
        }
        if group.id == "supports" && s.scope.is_none() { o += &crate::strengths::ways(s); }
        for d in defs(s, group) { o += &setting(s, d); }
    }
    o + "</div>"
}

fn setting(s: &State, d: &Def) -> String {
    let (n, key) = (now(s, d), d.key());
    let is_open = s.open == key && d.kind != What::Switch;
    let class = format!("set{}{}{}", if is_open { " open" } else { "" }, if n.changed { " changed" } else { "" }, if n.off.is_some() { " off" } else { "" });
    let small = format!(r#"<span id="pic-{key}">{}</span>"#, tile(d.draw, shown(s, d, &n.text, ""), 46.));
    let back = |o: &mut String| if n.changed { let _ = write!(o, r#"<button class="back" id="back-{key}" data-do="back:{key}">{}<span>Back to {}{}</span></button>"#, icon("reset"), esc(&d.say(&n.preset)), if d.unit.is_empty() { String::new() } else { format!(" {}", d.unit) }); };
    let mut o = String::new();
    if d.kind == What::Switch {
        let _ = write!(o, r#"<div class="{class}" id="set-{key}"><label class="switch">{small}<span><b>{}</b><small>{}</small></span><input type="checkbox" role="switch" id="now-{key}" data-do="set:{key}"{}{}><i></i></label>"#, d.name, esc(n.off.as_deref().unwrap_or(d.note)), if n.text == "1" { " checked" } else { "" }, if n.off.is_some() { " disabled" } else { "" });
        back(&mut o);
        return o + "</div>";
    }
    let options = options(s, d);
    let say = esc(&if d.kind == What::Choice { options.iter().find(|o| o.1.eq_ignore_ascii_case(&n.text)).map_or(d.say(&n.text), |o| o.0.clone()) } else { d.say(&n.text) });
    let typed = is_open && d.kind == What::Number && n.off.is_none();
    let _ = write!(o, r#"<div class="{class}" id="set-{key}"><div class="top"><button class="name" id="open-{key}" data-do="open-set:{key}" aria-expanded="{}">{small}<b>{}</b>{}</button>{}</div>"#, on(is_open), d.name,
        if typed { String::new() } else { format!(r#"<span class="val" id="val-{key}">{say}{}</span>{}"#, unit(s, d, &n.text), icon(if is_open { "up" } else { "down" })) },
        if typed { format!(r#"<span class="num"><input id="now-{key}" data-do="set:{key}" inputmode="decimal" value="{say}" aria-label="{}" autocomplete="off"><small>{}</small></span>"#, d.name, warmth(s, d.unit, &n.text)) } else { String::new() });
    if is_open {
        let text = format!("{} {}", d.say(&n.text), d.unit);
        let _ = write!(o, r#"<div class="body"><div id="big-{key}">{}</div><p>{} {}</p>"#, large(d.draw, shown(s, d, &n.text, text.trim())), d.note, crate::wiki::of_setting(key));
        if let Some(own) = s.values[key]["own"].as_str() { let _ = write!(o, r#"<p class="why">{} {}</p>"#, icon("info"), esc(&own.replace(" (modified)", "")).replace('\n', "<br>")); }
        if let Some(w) = &n.off { let _ = write!(o, r#"<p class="why">{} {}</p>"#, icon("info"), esc(w)); }
        else if d.kind == What::Number { o += &scale(d, &n); }
        else {
            let now = options.iter().position(|o| o.1.eq_ignore_ascii_case(&n.text));
            let few = options.len() <= 3 && options.iter().all(|o| o.0.len() < 16);
            let _ = write!(o, r#"<div class="{}" role="radiogroup" aria-label="{}">"#, if few { "seg" } else { "picks" }, d.name);
            for (i, (name, word)) in options.iter().enumerate() {
                let _ = write!(o, r#"<label><input type="radio" name="now-{key}" id="now-{key}-{i}" data-do="pick-set:{key}:{i}"{}>{}<span>{}</span></label>"#, if now == Some(i) { " checked" } else { "" }, if few { String::new() } else { tile(d.draw, shown(s, d, word, ""), 34.) }, esc(name));
            }
            // a word of the engine that has no name of ours is shown as it is, never as something else
            if now.is_none() && !n.text.is_empty() { let _ = write!(o, r#"<label><input type="radio" name="now-{key}" id="now-{key}-own" checked><span>{say}</span></label>"#); }
            o += "</div>";
        }
        back(&mut o);
        o += "</div>";
    } else if n.changed { back(&mut o); }
    o + "</div>"
}

/// A scale like on a caliper: ticks, a needle, and a small mark where the preset has it.
fn scale(d: &Def, n: &Now) -> String {
    let steps = ((d.to - d.from) / d.step).round() as usize;
    let v = d.read(&n.text).unwrap_or(d.from);
    let whole = d.step * d.label as f64 >= 1. && d.from.fract() == 0.;
    let mut o = format!(r#"<div class="scale" id="scale-{}" style="--at:{:.2}">"#, d.key(), along(d, v));
    for i in 0..=steps.min(200) {
        let long = i % d.label == 0;
        let x = d.from + i as f64 * d.step;
        let _ = write!(o, r#"<i style="--at:{:.2}"{}>{}</i>"#, i as f64 / steps as f64 * 100., if long { r#" class="long""# } else { "" }, if long { format!("<b>{}</b>", middle::fixed(x, if whole { 0 } else { d.decimals })) } else { String::new() });
    }
    if let Some(p) = d.read(&n.preset) { let _ = write!(o, r#"<u style="--at:{:.2}"></u>"#, along(d, p)); }
    o + &format!(r#"<s></s><input type="range" id="drag-{key}" data-do="drag:{key}" min="{}" max="{}" step="{}" value="{}" aria-label="{}" aria-valuetext="{} {}"></div>"#, d.from, d.to, d.step, v.clamp(d.from, d.to), d.name, d.say(&n.text), d.unit, key = d.key())
}

// ---- Pro ---------------------------------------------------------------------------------------------------------------------------------------

pub fn tab(s: &State) -> &str {
    TABS.iter().map(|t| t.0).find(|t| *t == s.choice.kind).unwrap_or("print")
}

fn pro(s: &State) -> String {
    if s.layout.is_null() || s.schema.is_null() { return r#"<p class="q" aria-busy="true">Fetching the list of all settings</p>"#.into() }
    let mut o = String::new();
    if !s.search.trim().is_empty() || s.only_changed {
        // over everything, wherever it is
        let mut all: Vec<(&str, usize, Row)> = vec![];
        for (t, _) in TABS.into_iter().filter(|t| s.scope.is_none() || t.0 == "print") { all.extend(s.rows(t).into_iter().enumerate().map(|(i, r)| (t, i, r)).filter(|r| !s.only_changed || r.2.changed)); }
        let found: Vec<usize> = if s.search.trim().is_empty() { (0..all.len()).collect() } else {
            let places: Vec<String> = all.iter().map(|(t, _, r)| format!("{} {} {}", TABS.iter().find(|x| x.0 == *t).map_or("", |x| x.1), r.page, r.group)).collect();
            let list: Vec<crate::find::Entry> = all.iter().zip(&places).map(|((_, _, r), p)| crate::find::Entry { name: &r.name, key: &r.key, place: p, help: &r.help }).collect();
            let mut l = crate::find::find(&s.search, &list);
            // the engine's own name of a setting, typed or pasted, leads to that one
            l.sort_by_key(|&i| all[i].2.key != s.search.trim());
            l
        };
        if found.is_empty() { return format!(r#"<p class="q" role="status">{}</p>"#, if s.search.trim().is_empty() { "Nothing is changed." } else { "No setting with that name." }) }
        let _ = write!(o, r#"<p class="q" role="status">{} found{}</p>"#, found.len(), if found.len() > 60 { ", the first 60 are shown" } else { "" });
        let mut last = String::new();
        for i in found.into_iter().take(60) {
            let (t, n, r) = &all[i];
            let place = format!("{} \u{203a} {} \u{203a} {}", TABS.iter().find(|x| x.0 == *t).map_or("", |x| x.1), r.page, r.group);
            if place != last { let _ = write!(o, "<h3>{}</h3>", esc(&place)); last = place; }
            o += &row(s, t, *n, r);
        }
        return o;
    }
    let t = if s.scope.is_some() { "print" } else { tab(s) };
    let rows = s.rows(t);
    let pages = settings::pages(&rows);
    let page = s.choice.pages.get(t).map(String::as_str).filter(|p| pages.contains(p)).or(pages.first().copied()).unwrap_or("");
    let _ = write!(o, r#"<div class="pages" role="tablist" aria-label="Pages">"#);
    for p in &pages {
        let n = rows.iter().any(|r| r.changed && r.page == *p && r.hidden.is_none());
        let _ = write!(o, r#"<button role="tab" id="page-{0}" data-do="page:{t}:{1}" aria-selected="{2}">{1}{3}</button>"#, p.to_lowercase().replace(' ', "-"), esc(p), on(*p == page), if n { DOT } else { "" });
    }
    o += "</div>";
    if t == "printer" && s.conf["printer"]["extruders"].as_u64().unwrap_or(1) > 1 {
        let _ = write!(o, r#"<label class="line">Nozzle number<select id="nozzle-of" data-do="nozzle-of">{}</select></label>"#, (0..s.conf["printer"]["extruders"].as_u64().unwrap_or(1) as usize).map(|i| format!(r#"<option value="{i}"{}>{}</option>"#, if i == s.nozzle { " selected" } else { "" }, i + 1)).collect::<String>());
    }
    if t == "printer" && pages.first() == Some(&page) { o += &crate::extra::button("own-edit", "ownp:edit", "The plate: size, shape and picture", true); }
    let mut last = "";
    for (i, r) in rows.iter().enumerate().filter(|(_, r)| r.page == page && r.hidden.is_none()) {
        if r.group != last { let _ = write!(o, "<h3>{}</h3>", esc(&r.group)); last = &r.group; }
        o += &row(s, t, i, r);
    }
    o
}

/// what the drawing of a row says
fn row_drawing(s: &State, r: &Row, text: &str, big: bool) -> Option<String> {
    let (d, value, choice, mut second) = middle::drawing(&r.key, &r.value)?;
    if d == crate::drawings::Draw::InfillAmount { second = crate::infill::index(s.now("sparse_infill_pattern")) as f64 }
    let sh = Shown { value, choice, second, text, dot: 0. };
    Some(if big { large(d, sh) } else { tile(d, sh, 30.) })
}
/// how a value reads
pub fn say(r: &Row, v: &str) -> String {
    match r.kind {
        Kind::Switch => if v == "1" || v == "true" { "On".into() } else { "Off".into() },
        Kind::Choice => r.options.iter().find(|o| o.1 == v).map_or(v.into(), |o| o.0.clone()),
        _ => v.lines().next().unwrap_or("").chars().take(40).collect(),
    }
}

fn row(s: &State, tab: &str, i: usize, r: &Row) -> String {
    let id = format!("{tab}-{i}");
    let is_open = s.open == id;
    // one that is left to the printer is not off: its tick is there to change that
    let off = !r.enabled && r.none != Some(true) || r.hidden.is_some();
    let dis = if off || r.none == Some(true) { " disabled" } else { "" };
    let name = esc(&r.name);
    let mut o = format!(r#"<div class="raw{}{}{}" id="raw-{id}"><button class="name" id="open-{id}" data-do="open-set:{id}" aria-expanded="{}">{}<span>{name}</span></button>"#, if is_open { " open" } else { "" }, if r.changed { " changed" } else { "" }, if off { " off" } else { "" }, on(is_open), row_drawing(s, r, "", false).unwrap_or_default());
    if let Some(none) = r.none { let _ = write!(o, r#"<label class="own"><input type="checkbox" id="use-{id}" data-do="use:{tab}:{i}"{}{} aria-label="{name}: a value of its own for this material"></label>"#, if none { "" } else { " checked" }, if r.hidden.is_some() { " disabled" } else { "" }); }
    let v = if r.none == Some(true) { String::new() } else { esc(&r.value) };
    let does = format!(r#"id="raw-now-{id}" data-do="raw:{tab}:{i}" aria-label="{name}"{dis}"#);
    o += &match r.kind {
        Kind::Switch => format!(r#"<label class="tick"><input type="checkbox" {does}{}></label>"#, if r.value == "1" { " checked" } else { "" }),
        Kind::Choice => format!(r#"<select {does}>{}</select>"#, r.options.iter().map(|(n, w)| format!(r#"<option value="{}"{}>{}</option>"#, esc(w), if *w == r.value { " selected" } else { "" }, esc(n))).collect::<String>()),
        Kind::Color => format!(r#"<input type="color" {does} value="{}">"#, if r.value.len() == 7 && r.value.starts_with('#') { v.as_str() } else { "#888888" }),
        Kind::Code => format!(r#"<button class="edit" id="raw-now-{id}" data-do="code:{tab}:{i}" aria-label="{name}: edit"{dis}>{} <span>{}</span></button>"#, icon("pencil"), if r.value.trim().is_empty() { "empty".to_string() } else { format!("{} lines", r.value.lines().count()) }),
        Kind::Own => format!(r#"<span class="fix">{}</span>"#, if r.value.is_empty() { "all".into() } else { esc(&say(r, &r.value)) }),
        Kind::Number => format!(r#"<span class="num"><input {does} inputmode="{}" value="{v}"{} autocomplete="off"><small>{}</small></span>"#, if r.free { "text" } else { "decimal" }, if r.none == Some(true) { format!(r#" placeholder="{}""#, crate::settings::first(&esc(&r.instead), "–")) } else { String::new() }, if r.unit.is_empty() && r.free { "% or mm".into() } else { warmth(s, &r.unit, &r.value) }),
        Kind::Text => format!(r#"<span class="num text"><input {does} value="{v}" autocomplete="off" spellcheck="false"><small>{}</small></span>"#, esc(&r.unit)),
    };
    o += &if r.changed { format!(r#"<button class="square" id="raw-back-{id}" data-do="raw-back:{tab}:{i}" aria-label="{name}: back to the preset" title="Back to the preset">{}</button>"#, icon("reset")) } else { String::new() };
    if let Some(w) = r.hidden.as_ref().or(r.why.as_ref()).filter(|_| r.hidden.is_some() || is_open) { let _ = write!(o, r#"<p class="why">{} {}</p>"#, icon("info"), esc(w)); }
    if is_open {
        let said = format!("{} {}", say(r, &r.value), r.unit).trim().to_string();
        o += r#"<div class="body">"#;
        if r.none == Some(true) { let _ = write!(o, r#"<p class="q">{}{}. Tick it to give this material a value of its own.</p>"#, if r.by_print { "The print settings decide" } else { "The printer decides" }, if r.instead.is_empty() { String::new() } else { format!(": {}", esc(format!("{} {}", say(r, &r.instead), r.unit).trim())) }); }
        if let Some(d) = row_drawing(s, r, if r.none == Some(true) { "" } else { &said }, true) { let _ = write!(o, "<div>{d}</div>"); }
        if !r.help.is_empty() { let _ = write!(o, "<p>{}</p>", esc(&r.help).replace('\n', "<br>")); }
        if r.changed { let one = format!("{}#{}", r.key, r.at); let all = &s.conf["print"]["values"][r.key.as_str()]; let old = if s.scope.is_some() { all.as_str().or(all[r.at].as_str()) } else { s.before[tab][one.as_str()].as_str().or(s.before[tab][r.key.as_str()].as_str()) }; if let Some(old) = old { let _ = write!(o, r#"<p class="q">{} {}{}.</p>"#, if s.scope.is_some() { "All others have" } else { "The preset has" }, esc(&say(r, old)), if r.unit.is_empty() { String::new() } else { format!(" {}", esc(&r.unit)) }); } }
        if r.kind == Kind::Own { o += r#"<p class="q">This one has a window of its own in the program; here it can only be read.</p>"#; }
        let _ = write!(o, r#"<p class="q key"><code>{}</code> {}</p></div>"#, esc(&r.key), crate::wiki::of_setting(&r.key));
    }
    o + "</div>"
}

/// Easy does not show what was changed in the other modes: it says that there is something.
pub fn customized(s: &State) -> String {
    if !s.customized() { return String::new() }
    let mine = s.told_keys();
    let more: Vec<String> = s.changes("print").into_iter().filter(|k| !crate::state::EASY_KEYS.contains(&k.as_str()) && !mine.contains(k)).collect();
    let n = more.len() + s.changes("filament").iter().filter(|k| !mine.contains(k)).count() + s.changes("printer").len();
    let names: Vec<&str> = more.iter().filter_map(|k| middle::GROUPS.iter().flat_map(|g| g.defs).find(|d| d.keys.contains(&k.as_str())).map(|d| d.name)).take(3).collect();
    format!(r#"<section class="custom"><h2>Customized</h2><p class="q">{} more {} the presets{}.</p><div class="two"><button class="wide" id="show-changed" data-do="show-changed"><span>Show</span></button><button class="wide" id="all-back" data-do="all-back">{}<span>Back to the presets</span></button></div></section>"#,
        number(n as f64, 0), if n == 1 { "setting differs from" } else { "settings differ from" }, if names.is_empty() { String::new() } else { format!(": {}{}", names.join(", "), if n > names.len() { " and others" } else { "" }) }, icon("reset"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::tests::real;
    use crate::state::tests::sample;
    use crate::view::tests::sound;
    use serde_json::{Value, json};

    /// Intermediate or Pro with the engine's real answers
    pub fn with(mode: &str) -> State {
        let d = real();
        let mut s = sample();
        s.choice.mode = mode.into();
        s.conf = json!({"print": d["print"], "filament": d["filament"], "printer": d["printer"]});
        (s.layout, s.schema, s.lists) = (d["layout"].clone(), d["schema"].clone(), d["lists"].clone());
        let (asked, mut v) = (crate::state::asked(), serde_json::Map::new());
        for home in ["print", "filament"] { for k in asked[home].as_array().unwrap() { let k = k.as_str().unwrap(); let x = &d[home]["values"][k]; let x = if let Some(a) = x.as_array() { a[0].clone() } else { x.clone() }; v.insert(k.into(), json!({"v": x, "p": x, "home": home})); } }
        v.insert("curr_bed_type".into(), json!({"v": "Textured PEI Plate", "p": "Textured PEI Plate"}));
        v.insert("#".into(), json!({"v": "1"}));
        s.values = Value::Object(v);
        s
    }

    #[test]
    fn every_group_and_every_setting_of_intermediate() {
        let mut s = with("middle");
        for g in middle::GROUPS {
            s.choice.group = g.id.into();
            for d in g.defs {
                assert!(!now(&s, d).text.is_empty() || d.home == "project", "{} has no value", d.key());
                s.open = d.key().into();
                let h = panel(&s);
                sound(&h);
                assert!(h.contains(&format!("id=\"set-{}\"", d.key())) && h.contains(d.name), "{}", d.key());
                if d.kind != What::Switch { assert!(h.contains("class=\"large\"") && h.contains(d.note), "{}", d.key()); }
            }
        }
    }

    #[test]
    fn what_is_changed_shows_and_can_go_back() {
        let mut s = with("middle");
        s.choice.group = "infill".into();
        assert!(!panel(&s).contains("Back to"));
        s.values["sparse_infill_density"]["v"] = "40%".into();
        let h = panel(&s);
        sound(&h);
        assert!(h.contains("Back to 15 %") && h.contains("set changed"), "{h}");
        s.only_changed = true;
        assert!(list(&s).matches("id=\"set-").count() == 1);
        // the temperature of the plate is that of the plate which is on the printer
        s.only_changed = false;
        s.choice.group = "heat".into();
        s.values["textured_plate_temp"]["v"] = "77".into();
        assert!(panel(&s).contains(">77 <small>\u{b0}C"));
        s.values["curr_bed_type"]["v"] = "High Temp Plate".into();
        assert!(!panel(&s).contains(">77 <small>"));
    }

    #[test]
    fn a_material_that_leaves_it_to_the_printer() {
        let mut s = with("middle");
        s.choice.group = "heat".into();
        assert_eq!(s.values["filament_retraction_length"]["v"], "nil");
        let d = middle::def("filament_retraction_length").unwrap();
        let n = now(&s, d);
        assert_eq!((n.text.as_str(), n.changed, n.off), ("0.8", false, None));
        // the engine says what holds instead, and that the setting has no value of its own
        s.values["filament_retraction_length"] = json!({"v": "0.8", "p": "0.8", "home": "filament"});
        s.conf["filament"]["values"]["filament_retraction_length"] = json!(["nil"]);
        s.conf["filament"]["enabled"]["filament_retraction_length"] = json!(false);
        let n = now(&s, d);
        assert_eq!((n.text.as_str(), n.changed, n.off), ("0.8", false, None));
        s.values["filament_retraction_length"]["v"] = "1.6".into();
        assert!(now(&s, d).changed && panel(&s).contains("Back to 0.8 mm"));
    }

    /// a material's own number of walls: what holds without it, and the print setting says that it does not decide
    #[test]
    fn a_material_with_print_settings_of_its_own() {
        let mut s = with("middle");
        s.choice.group = "heat".into();
        let d = middle::def("filament_print_wall_loops").unwrap();
        assert_eq!(now(&s, d).text, s.conf["print"]["values"]["wall_loops"].as_str().unwrap());
        s.values["filament_print_wall_loops"]["v"] = "4".into();
        assert!(now(&s, d).changed && panel(&s).contains("id=\"back-filament_print_wall_loops\""));
        s.choice.group = "walls".into();
        s.open = "wall_loops".into();
        assert!(!panel(&s).contains("class=\"why\""));
        s.values["wall_loops"]["own"] = "Soft <one> has a value of its own: 4.".into();
        assert!(panel(&s).contains("Soft &lt;one> has a value of its own: 4.") || panel(&s).contains("Soft &lt;one&gt; has a value of its own: 4."));
        // Pro: the line of the material shows what holds until it is ticked
        let r = |by_print, instead: &str| Row { key: "filament_print_wall_loops".into(), at: 0, index: 0, page: String::new(), group: String::new(), name: "Wall loops".into(), help: String::new(), unit: String::new(), kind: Kind::Number, value: "nil".into(), options: vec![], changed: false, enabled: false, hidden: None, why: None, none: Some(true), instead: instead.into(), by_print, free: false };
        s.open = "filament-3".into();
        let h = row(&s, "filament", 3, &r(true, "2"));
        assert!(h.contains("placeholder=\"2\"") && h.contains("The print settings decide: 2.") && !h.contains("nil"), "{h}");
        assert!(row(&s, "filament", 3, &r(false, "")).contains("The printer decides. Tick it"));
    }

    #[test]
    fn what_is_off_says_why() {
        let mut s = with("middle");
        s.choice.group = "supports".into();
        s.open = "support_type".into();
        let h = panel(&s);
        assert!(h.contains("set open off") && h.contains("class=\"why\""), "{}", &h[h.find("id=\"set-support_type").unwrap()..][..600]);
    }

    #[test]
    fn the_searches() {
        let mut s = with("middle");
        s.search = "infil".into();
        let h = list(&s);
        assert!(h.contains("Amount of infill") && !h.contains("Layer height"), "{h}");
        s.search = "xyzzy".into();
        assert!(list(&s).contains("Pro has all of them"));
        let mut s = with("pro");
        s.search = "ironing speed".into();
        let h = list(&s);
        assert!(h.contains("ironing_speed") || h.contains("Ironing speed"), "{}", &h[..400.min(h.len())]);
        sound(&panel(&s));
        s.search = "xyzzy".into();
        assert!(list(&s).contains("No setting with that name"));
    }

    #[test]
    fn every_page_of_pro_is_sound() {
        let mut s = with("pro");
        for (t, _) in TABS {
            s.choice.kind = t.into();
            let rows = s.rows(t);
            for p in settings::pages(&rows) {
                s.choice.pages.insert(t.into(), p.into());
                let h = panel(&s);
                sound(&h);
                assert!(h.matches("id=\"raw-").count() > 0 && !h.contains("undefined"), "{t} {p}");
            }
            for i in (0..rows.len()).step_by(7) { s.open = format!("{t}-{i}"); s.choice.pages.insert(t.into(), rows[i].page.clone()); sound(&panel(&s)); }
        }
    }

    #[test]
    fn easy_says_that_more_was_changed() {
        let mut s = with("easy");
        assert_eq!(customized(&s), "");
        s.conf["print"]["dirty"] = json!(["wall_loops"]);
        assert_eq!(customized(&s), "");
        s.conf["print"]["dirty"] = json!(["wall_loops", "seam_position", "outer_wall_speed#0", "outer_wall_speed#1"]);
        let h = customized(&s);
        assert!(h.contains("2 more settings differ") && h.contains("Seam"), "{h}");
        sound(&h);
    }

    #[test]
    fn a_drag_shows_the_new_value_at_once() {
        let s = with("middle");
        let d = middle::def("sparse_infill_density").unwrap();
        let (small, big, text, at) = draft(&s, d, 40.);
        assert!(small.contains("tile") && big.contains("40 %") && text == "40" && at == 40.);
    }
}
