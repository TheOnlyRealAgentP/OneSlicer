//! The tools of Intermediate and Pro: the bar over the 3D view, the box of the tool that is open, the plates, and the list of parts.
use crate::{
    draw::icon,
    middle::fixed,
    state::State,
    view::part_name,
    words::{escape as esc, number},
    units::{self, Unit},
};
use serde_json::Value;
use std::fmt::Write;

/// (the engine's name of the tool, ours, icon). "Mirror" is only a box of ours: the engine has no tool for it.
pub const TOOLS: [(&str, &str, &str); 10] = [
    ("Move", "Move", "move"), ("Rotate", "Turn", "turn"), ("Scale", "Size", "size"), ("Lay on face", "On a face", "layflat"), ("Cut", "Cut", "cut"), ("Mirror", "Mirror", "mirror"), (crate::heights::TOOL, "Layers", "layers"),
    ("Support painting", "Supports", "supports"), ("Seam painting", "Seam", "seam"), ("Color painting", "Colors", "brush"),
];
pub fn painting(tool: &str) -> bool {
    tool.ends_with("painting") || tool == crate::texture::TOOL
}
const AXES: [&str; 3] = ["X", "Y", "Z"];

fn n(v: &Value, digits: usize) -> String {
    let t = fixed(v.as_f64().unwrap_or(0.), digits);
    if t.trim_start_matches(['\u{2212}', '0', '.']).is_empty() { fixed(0., digits) } else { t }
}
fn button(id: &str, does: &str, ic: &str, name: &str, off: bool) -> String {
    format!(r#"<button id="{id}" data-do="{does}" title="{name}"{}>{}<span>{name}</span></button>"#, if off { " disabled" } else { "" }, icon(ic))
}

/// The bar over the plate.
pub fn bar(s: &State) -> String {
    let p = &s.project;
    let mut o = String::from(r#"<div class="tools all" role="toolbar" aria-label="Tools"><div>"#);
    if !s.phone {
        o += &button("tool-undo", "undo", "undo", "Undo", p["can_undo"] != true);
        o += &button("tool-redo", "redo", "redo", "Redo", p["can_redo"] != true);
        o += "</div><div>";
    }
    o += &button("tool-open", "open", "plus", "Add", false);
    o += &button("tool-arrange", "arrange", "arrange", "Arrange", false);
    o += &button("tool-laydown", "laydown", "onplate", "Lay flat", false);
    o += "</div><div>";
    for (tool, name, ic) in TOOLS {
        if tool == "Support painting" { o += "</div><div>"; }
        if tool == "Color painting" && crate::colors::SHOWN { let _ = write!(o, r#"<button id="tool-colors" data-do="colors:{}" aria-pressed="{}" title="Colors">{}<span>Colors</span></button>"#, if s.tool == crate::colors_box::TOOL { "done" } else { "open" }, s.tool == crate::colors_box::TOOL, icon("brush")); if s.slots().len() < 2 { continue } }
        let _ = write!(o, r#"<button id="tool-{}" data-do="tool:{tool}" aria-pressed="{}" title="{name}">{}<span>{name}</span></button>"#, tool.split(' ').next().unwrap_or("").to_lowercase(), s.tool == tool, icon(ic));
    }
    o += &crate::extra::bar(s);
    o += "</div><div>";
    o += &button("tool-split", "split:objects", "split", "Split", false);
    o += &button("tool-copy", "copy", "copies", "Copy", false);
    o += &button("tool-edit", "d-edit", "sketch", "Edit", false);
    o += &button("tool-delete", "delete", "trash", "Remove", false);
    o + "</div></div>"
}

/// The plates, at the edge of the view and above the list of parts; `change`: with buttons for one more and one less.
pub fn plates(s: &State, id: &str, change: bool) -> String {
    let l = s.project["plates"].as_array().cloned().unwrap_or_default();
    let mut o = format!(r#"<div class="plates-bar" id="{id}" role="group" aria-label="Plates">"#);
    for (i, p) in l.iter().enumerate() {
        let name = p["name"].as_str().filter(|t| !t.is_empty()).map_or(format!("Plate {}", i + 1), esc);
        let _ = write!(o, r#"<button id="{id}-{i}" data-do="plate-go:{i}" aria-pressed="{}">{name}<small>{}</small></button>"#, i == s.plate(), if p["sliced"] == true { "sliced".into() } else { p["count"].to_string() });
    }
    if s.used_plates().len() > 1 { let _ = write!(o, r#"<button id="{id}-all" data-do="slice-all"{}>{}Slice all</button>"#, if s.slicing.is_some() || s.used_plates().iter().all(|p| p.1) { " disabled" } else { "" }, icon("slice")); }
    if !change { return o + "</div>" }
    let _ = write!(o, r#"<button class="square" id="{id}-add" data-do="plate-add" aria-label="Add a plate" title="Add a plate">{}</button>"#, icon("plus"));
    let _ = write!(o, r#"<button class="square" id="{id}-set" data-do="x:plate:open" aria-label="Plate menu" title="Plate menu">{}</button>"#, icon("gear"));
    let _ = write!(o, r#"<button class="square" id="{id}-inside" data-do="tool:{0}" aria-pressed="{1}" aria-label="{0}" title="{0}">{2}</button>"#, crate::inside::TOOL, s.inside > 0. || s.tool == crate::inside::TOOL, icon("hollow"));
    if l.len() > 1 { let _ = write!(o, r#"<button class="square" id="{id}-del" data-do="plate-del" aria-label="Remove this plate" title="Remove this plate">{}</button>"#, icon("trash")); }
    o + "</div>"
}

fn numbers(title: &str, field: &str, values: &Value, digits: usize, unit: &str) -> String {
    row(title, field, |i| n(&values[i], digits), unit, "decimal")
}
/// Lengths: shown and typed in what the person measures in.
fn lengths(s: &State, title: &str, field: &str, values: &Value) -> String {
    row(title, field, |i| length(s, values[i].as_f64().unwrap_or(0.)), s.unit().name(), keys(s))
}
fn row(title: &str, field: &str, value: impl Fn(usize) -> String, unit: &str, keys: &str) -> String {
    let mut o = format!(r#"<fieldset class="xyz"><legend>{title}, {unit}</legend>"#);
    for (i, a) in AXES.iter().enumerate() {
        let _ = write!(o, r#"<label class="num"><b class="a{i}">{a}</b><input id="give-{field}-{i}" data-do="give:{field}:{i}" inputmode="{keys}" value="{}" aria-label="{title}, {a}, {unit}" autocomplete="off"></label>"#, value(i));
    }
    o + "</fieldset>"
}
/// A length for a field.
pub fn length(s: &State, mm: f64) -> String {
    if s.unit() == Unit::Mm { fixed(mm, 2) } else { units::short(mm, Unit::Inch, 2).replace('-', "\u{2212}") }
}
/// The keys a phone shows: those for numbers have no sign for a fraction or an inch.
pub fn keys(s: &State) -> &'static str {
    if s.unit() == Unit::Mm { "decimal" } else { "text" }
}
/// The switch between mm and inches, where sizes are shown or typed. `id`: which of its places this is.
pub fn unit_switch(s: &State, id: &str) -> String {
    let one = |u: Unit, name: &str| format!(r#"<label title="{name}"><input type="radio" name="{id}" id="{id}-{0}" data-do="unit:{0}" aria-label="{name}"{1}><span>{0}</span></label>"#, u.name(), if s.unit() == u { " checked" } else { "" });
    format!(r#"<div class="seg units" role="radiogroup" aria-label="Sizes in">{}{}</div>"#, one(Unit::Mm, "Millimeters"), one(Unit::Inch, "Inches"))
}
pub fn wide(id: &str, does: &str, ic: &str, name: &str) -> String {
    format!(r#"<button class="wide" id="{id}" data-do="{does}">{}<span>{name}</span></button>"#, if ic.is_empty() { String::new() } else { icon(ic) })
}
fn tick(id: &str, does: &str, name: &str, on: bool) -> String {
    format!(r#"<label class="check"><span>{name}</span><span class="tick"><input type="checkbox" id="{id}" data-do="{does}"{}></span></label>"#, if on { " checked" } else { "" })
}
fn seg(name: &str, label: &str, items: &[(&str, &str)], now: &str, does: &str) -> String {
    let mut o = format!(r#"<div class="seg" role="radiogroup" aria-label="{label}">"#);
    for (id, t) in items { let _ = write!(o, r#"<label><input type="radio" name="{name}" id="{name}-{id}" data-do="{does}:{id}"{}><span>{t}</span></label>"#, if *id == now { " checked" } else { "" }); }
    o + "</div>"
}
/// A slider for a length: its steps are those of a ruler, its value stays in mm.
pub(crate) fn length_slider(s: &State, id: &str, name: &str, (from, to, step): (f64, f64, f64), v: f64) -> String {
    let (u, k) = (s.unit(), units::step(step, s.unit()));
    let (from, to) = if u == Unit::Mm { (from, to) } else { ((from / k).ceil() * k, (to / k).floor() * k) };
    let said = units::said(v, u, 2);
    format!(r#"<label class="slide"><span>{name}<output id="{id}-text">{said}</output></span><input type="range" id="{id}" data-do="{id}" data-length min="{from}" max="{to}" step="{k}" value="{v}" aria-label="{name}" aria-valuetext="{said}"></label>"#)
}
pub(crate) fn slider(id: &str, does: &str, name: &str, unit: &str, (from, to, step): (f64, f64, f64), v: f64) -> String {
    format!(r#"<label class="slide"><span>{name}<output id="{id}-text">{} {unit}</output></span><input type="range" id="{id}" data-do="{does}" min="{from}" max="{to}" step="{step}" value="{v}" aria-label="{name}" aria-valuetext="{} {unit}"></label>"#, number(v, 2), number(v, 2))
}

/// The box of the tool that is open; nothing when none is.
pub fn toolbox(s: &State) -> String {
    let Some((tool, name, ic)) = TOOLS.iter().find(|t| t.0 == s.tool).map(|t| (t.0, t.1, t.2)).or_else(|| (s.tool == crate::inside::TOOL).then_some((crate::inside::TOOL, crate::inside::TOOL, "hollow"))).or_else(|| crate::extra::head(&s.tool).map(|h| (s.tool.as_str(), h.0, h.1))) else { return String::new() };
    let i = &s.info;
    let sized = ["Move", "Scale", "Cut", "Text shape", "SVG", "Measure", crate::texture::TOOL].contains(&tool) || tool == crate::heights::TOOL && s.heights_by_hand == Some(true);
    let mut o = format!(r#"<header>{}<h2>{name}</h2>{}<button class="done" id="tool-done" data-do="tool:">Done</button></header>"#, icon(ic), if sized { unit_switch(s, "tool-unit") } else { String::new() });
    let nothing = !(0..s.parts().len()).any(|k| s.chosen(k));
    if nothing && !crate::extra::free(tool) { return o + r#"<p class="q" role="status">Press a part on the plate to choose it.</p>"#; }
    match tool {
        crate::inside::TOOL => o += &crate::inside::view(s),
        t if crate::extra::head(t).is_some() => o += &crate::extra::body(s, t),
        "Move" => {
            o += &lengths(s, "Place on the plate", "position", &i["world"]["position"]);
            o += &format!(r#"<div class="two">{}{}</div>"#, wide("center", "center", "crosshair", "To the middle"), wide("drop", "give:drop:2", "down", "Onto the plate"));
            o += r#"<p class="q">Or pull the arrows in the picture.</p>"#;
        }
        "Rotate" => {
            let own = &i["world"]["absolute_rotation"];
            if own.is_array() { o += &numbers("Angle", "absolute_rotation", own, 1, "\u{b0}"); }
            o += r#"<div class="xyz turns" role="group" aria-label="A quarter turn">"#;
            for (k, a) in AXES.iter().enumerate() { let _ = write!(o, r#"<button id="turn-{k}" data-do="turn-by:{k}:90" aria-label="A quarter turn around {a}"><b class="a{k}">{a}</b>+90&#176;</button>"#); }
            o += "</div>";
            if own.is_array() { o += &wide("turn-reset", "give:reset_rotation:0", "reset", "As it was in the file"); }
            o += r#"<p class="q">Or pull the rings in the picture.</p>"#;
        }
        "Scale" => {
            o += &lengths(s, "Size", "size", &i["world"]["size"]);
            if i["own"]["single"] == true { o += &numbers("Part of the size in the file", "scale", &i["own"]["scale"], 1, "%"); }
            o += &tick("uniform", "uniform", "Keep the proportions", s.uniform);
            o += &format!(r#"<div class="two">{}{}</div>"#, wide("scale-fit", "scale-fit", "sizes", "Fill the plate"), wide("scale-inch", "resize:2540", "ruler", "Was in inches"));
            if i["own"]["single"] == true { o += &wide("scale-reset", "give:reset_scale:0", "reset", "As it was in the file"); }
        }
        "Lay on face" => { o += r#"<p>Press the face in the picture that shall lie on the plate.</p>"#; o += &wide("face-auto", "laydown", "onplate", "Let the program choose"); }
        "Mirror" => {
            for (k, t) in ["Left and right", "Front and back", "Top and bottom"].iter().enumerate() { o += &wide(&format!("mirror-{k}"), &format!("mirror:{k}"), "", &format!("{t} ({})", AXES[k])); }
        }
        "Cut" => o += &cut(s),
        crate::heights::TOOL => o += &crate::heights::toolbox(s),
        _ => o += &paint(s, tool),
    }
    o
}

fn cut(s: &State) -> String {
    let c = &s.info["cut"];
    if c["valid"] != true { return r#"<p class="q" role="status">Choose one whole part to cut it.</p>"#.into() }
    let f = |k: &str| c[k].as_f64().unwrap_or(0.);
    let (low, high, z) = (f("min_z"), f("max_z"), f("z"));
    let pins = c["editing"] == true;
    let count = c["connectors"].as_u64().unwrap_or(0);
    let on = |k: &str, usual: bool| s.cut[k].as_bool().unwrap_or(usual);
    let mut o = String::new();
    if !pins {
        let _ = write!(o, r#"<label class="line-num"><span>Height of the cut</span><span class="num"><input id="cut-z-now" data-do="cut-z" inputmode="{}" value="{}" autocomplete="off"><small>{}</small></span></label><input type="range" class="plain" id="cut-z" data-do="cut-z" min="{low:.2}" max="{high:.2}" step="{}" value="{z:.2}" aria-label="Height of the cut" aria-valuetext="{}">"#, keys(s), length(s, z), s.unit().name(), units::step(0.1, s.unit()), units::said(z, s.unit(), 2));
        o += r#"<p class="q">Rings and arrow in the picture tilt and move it.</p>"#;
        o += &crate::groove::rows(s, c);
        if c["initial"] == false || count > 0 { o += &wide("cut-reset", "cut-reset", "reset", "Level, through the middle"); }
        if c["groove"]["mode"] != 1 { o += &wide("pins", "pins:on", "bolt", &if count > 0 { format!("Pins: {count}") } else { "Add pins to join the halves".into() }); }
        if count == 0 {
            o += &tick("cut-upper", "cut-opt:keep_upper", "Keep the upper half", on("keep_upper", true));
            o += &tick("cut-lower", "cut-opt:keep_lower", "Keep the lower half", on("keep_lower", true));
        }
        o += &tick("cut-place", "cut-opt:place_upper", "Upper half on its cut face", on("place_upper", true));
        o += &tick("cut-flip", "cut-opt:flip_lower", "Turn the lower half over", on("flip_lower", false));
        let none = count == 0 && !on("keep_upper", true) && !on("keep_lower", true);
        let _ = write!(o, r#"<button class="main" id="cut-go" data-do="cut-go"{}>{}<span>Cut</span></button>"#, if none { " disabled" } else { "" }, icon("cut"));
        o += &crate::groove::hint(c);
    } else {
        let p = &c["params"];
        let _ = write!(o, r#"<p>Press the cut face where a pin shall be. {}</p>"#, match count { 0 => "None yet.".to_string(), 1 => "1 pin.".into(), n => format!("{n} pins.") });
        o += &seg("pin-kind", "Kind of pin", &[("0", "Fixed"), ("1", "Loose"), ("2", "Snaps in")], &p["type"].to_string(), "pin:type");
        o += &length_slider(s, "pin-size", "Width", (1., 20., 0.5), p["size"].as_f64().unwrap_or(2.5));
        o += &length_slider(s, "pin-depth", "Depth", (1., 20., 0.5), p["depth"].as_f64().unwrap_or(3.));
        o += &format!(r#"<div class="two">{}{}</div>"#, wide("pins-clear", "pins:clear", "trash", "Remove all"), wide("pins-done", "pins:off", "check", "Pins are done"));
    }
    o
}

pub(crate) fn paint(s: &State, tool: &str) -> String {
    let p = &s.info["paint"];
    let (mode, brush) = (p["mode"].to_string(), p["tool"].as_str().unwrap_or("circle"));
    let mut o = String::new();
    match tool {
        "Support painting" => {
            o += &seg("paint-mode", "What is painted", &[("0", "Hold up"), ("1", "Leave free"), ("2", "Erase")], &mode, "paint-mode");
            if !s.supports() { let _ = write!(o, r#"<p class="why">{} Supports are off, so nothing painted is printed.</p>{}"#, icon("info"), wide("paint-supports", "supports:on", "supports", "Turn on supports")); }
        }
        "Fuzzy skin painting" => o += &seg("paint-mode", "What is painted", &[("0", "Add fuzzy skin"), ("1", "Remove fuzzy skin")], &mode, "paint-mode"),
        "Ironing painting" => o += &seg("paint-mode", "What is painted", &[("0", "Iron here"), ("1", "Not here"), ("2", "Erase")], &mode, "paint-mode"),
        "Seam painting" => o += &seg("paint-mode", "What is painted", &[("0", "Seam here"), ("1", "Not here"), ("2", "Erase")], &mode, "paint-mode"),
        _ => {
            o += r#"<div class="swatches" role="radiogroup" aria-label="Color">"#;
            for (i, f) in s.slots().iter().enumerate() {
                let _ = write!(o, r#"<label style="--c:{}"><input type="radio" name="paint-color" id="paint-color-{i}" data-do="paint-color:{}"{} aria-label="Material {}, {}"><span>{}</span></label>"#, esc(f["color"].as_str().unwrap_or("#888888")), i, if mode != "2" && p["extruder"].as_u64() == Some(i as u64) { " checked" } else { "" }, i + 1, esc(f["type"].as_str().unwrap_or("")), i + 1);
            }
            let _ = write!(o, r#"<label class="none"><input type="radio" name="paint-color" id="paint-color-none" data-do="paint-mode:2"{} aria-label="Erase"><span>{}</span></label></div>"#, if mode == "2" { " checked" } else { "" }, icon("close"));
        }
    }
    let kinds: &[(&str, &str)] = if tool == "Color painting" { &[("circle", "Brush"), ("smart_fill", "Fill"), ("height_range", "Band"), ("gap_fill", "Gaps")] } else if tool == "Fuzzy skin painting" || tool == "Ironing painting" { &[("circle", "Brush"), ("sphere", "Ball"), ("smart_fill", "Fill")] } else if tool == "Seam painting" { &[("circle", "Brush"), ("sphere", "Ball")] } else { &[("circle", "Brush"), ("sphere", "Ball"), ("smart_fill", "Fill")] };
    o += &seg("brush", "Brush", kinds, brush, "brush");
    match brush {
        "gap_fill" => o += &crate::groove::gaps(s),
        "smart_fill" => o += &slider("paint-angle", "paint-angle", "Fill up to an edge of", "\u{b0}", (0., 90., 1.), p["smart_fill_angle"].as_f64().unwrap_or(30.)),
        "height_range" => o += &length_slider(s, "paint-height", "Height of the band", (0.1, 8., 0.1), p["height"].as_f64().unwrap_or(1.)),
        _ => o += &length_slider(s, "paint-radius", "Size", (0.4, 8., 0.2), p["radius"].as_f64().unwrap_or(2.)),
    }
    if tool == "Support painting" { o += &tick("paint-overhangs", "paint-overhangs", "Only where it hangs over", p["overhangs_only"] == true); }
    o += &wide("paint-clear", "paint-clear", "trash", "Erase everything");
    o + r#"<p class="q">Paint on the part. Beside it the picture turns.</p>"#
}

/// The parts, plate by plate; each can have settings, a material and a name of its own.
pub fn list(s: &State) -> String {
    let parts = s.parts();
    if parts.is_empty() { return format!(r#"<p class="q">Nothing on the plate yet.</p>{}{}<p class="q">STL, 3MF, STEP, OBJ, AMF or ZIP. It stays on this device.</p>"#, wide("open", "open", "folder", "Open a model"), if s.mode() == crate::state::Mode::Pro { crate::extra::button("add-ready", "x:menu:plate", "Add shapes and ready models", true) } else { String::new() }) }
    let slots = s.slots();
    let slot = |i: usize, v: i64, e: u64, name: &str| -> String {
        if slots.len() < 2 { return String::new() }
        let c = slots.get((e.max(1) - 1) as usize).and_then(|f| f["color"].as_str()).unwrap_or("#888888");
        let opts: String = (if v >= 0 { 0 } else { 1 }..=slots.len() as u64).map(|k| format!(r#"<option value="{k}"{}>{}</option>"#, if e.max(if v >= 0 { 0 } else { 1 }) == k { " selected" } else { "" }, if k == 0 { "as the part".to_string() } else { format!("{k} {}", esc(slots[k as usize - 1]["type"].as_str().unwrap_or(""))) })).collect();
        let id = if v >= 0 { format!("{i}-{v}") } else { i.to_string() };
        format!(r#"<label class="slot"><i style="background:{}"></i><select id="part-slot-{id}" data-do="part-slot:{}" aria-label="Material of {name}">{opts}</select></label>"#, esc(c), if v >= 0 { format!("{i}:{v}") } else { i.to_string() })
    };
    let own = |i: usize, v: i64, x: &Value, name: &str| {
        let k = x["categories"].as_array().map_or(0, Vec::len);
        format!(r#"<button class="quiet square" id="own-set-{i}-{v}" data-do="own:{i}:{v}" aria-label="Settings only for {name}{}" title="Settings only for this">{}{}</button>"#, if k > 0 { ", it has some" } else { "" }, icon("gear"), if k > 0 { r#"<i class="dot"></i>"# } else { "" })
    };
    let mut o = String::new();
    for (k, _) in s.project["plates"].as_array().into_iter().flatten().enumerate().map(|(k, p)| (k as i64, p)).chain(std::iter::once((-1, &Value::Null))) {
        let mut rows = String::new();
        for (i, p) in parts.iter().enumerate() {
            let at = p["instances"][0]["plate"].as_i64().unwrap_or(-1);
            if at != k { continue }
            let name = part_name(p);
            let copies = p["instances"].as_array().map_or(1, Vec::len);
            let tags: Vec<&str> = [("supports_painted", "supports painted"), ("seam_painted", "seam painted"), ("mm_painted", "colors painted"), ("ironing_painted", "ironing painted")].iter().filter(|t| p[t.0] == true).map(|t| t.1).collect();
            let _ = write!(rows, r#"<li{}><button class="name" id="part-{i}" data-do="pick:{i}" aria-pressed="{}"><b>{name}</b><small>{}{}{}</small></button>{}{}<button class="quiet square" id="part-del-{i}" data-do="remove:{i}" aria-label="Remove {name}">{}</button></li>"#,
                if s.chosen(i) { r#" class="on""# } else { "" }, s.chosen(i), s.size(&p["size"], 1.), if copies > 1 { format!(", {copies} times") } else { String::new() }, if tags.is_empty() { String::new() } else { format!(", {}", tags.join(", ")) },
                slot(i, -1, p["extruder"].as_u64().unwrap_or(0), &name), own(i, -1, p, &name) + &crate::part_menu::row(s, i, p, &name), icon("trash"));
            let vols = p["volumes"].as_array().cloned().unwrap_or_default();
            if vols.len() > 1 {
                for (v, x) in vols.iter().enumerate() {
                    let name = part_name(x);
                    let _ = write!(rows, r#"<li class="sub"><span class="name"><b>{name}</b>{}</span>{}{}</li>"#, match x["type"].as_str() { Some("part") | None => String::new(), Some(t) => format!("<small>{}</small>", esc(&t.replace('_', " "))) }, slot(i, v as i64, x["extruder"].as_u64().unwrap_or(0), &name), own(i, v as i64, x, &name));
                }
            }
        }
        if rows.is_empty() { continue }
        if s.plates() > 1 || k < 0 { let _ = write!(o, "<h3>{}</h3>", if k < 0 { "Beside the plate".to_string() } else { format!("Plate {}", k + 1) }); }
        let _ = write!(o, r#"<ul class="parts">{rows}</ul>"#);
    }
    let one = (0..parts.len()).find(|&i| s.chosen(i));
    if let Some(i) = one {
        let name = part_name(&parts[i]);
        let _ = write!(o, r#"<div class="two"><button class="wide" id="part-name" data-do="name-part:{i}">{}<span>Name</span></button><button class="wide" id="part-split" data-do="split:parts" aria-label="Split {name} into pieces that stay together">{}<span>Split into pieces</span></button></div>"#, icon("pencil"), icon("split"));
    }
    if s.mode() == crate::state::Mode::Pro { o += &crate::extra::button("add-ready", "x:menu:plate", "Add shapes and ready models", true); let _ = write!(o, r#"<div class="two">{}{}</div>"#, crate::extra::button("export-all", "x:export:all", "Export all as one STL", true), crate::extra::button("export-each", "x:export:stls", "Export as STLs", true)); }
    o += &crate::extra::button("parts-table", "table:open", "All parts in one table", true);
    o += &crate::extra::button("leaflet", "leaflet:open", "Notes and pictures", true);
    o + &wide("open", "open", "folder", "Add a model")
}

/// What stands above the settings when they are those of one part.
pub fn scope(s: &State, obj: usize, vol: i64) -> String {
    let p = &s.project["objects"][obj];
    let name = part_name(if vol >= 0 { &p["volumes"][vol as usize] } else { p });
    let k = s.changes("print").len();
    format!(r#"<div class="scope"><button class="quiet square" id="own-back" data-do="own-back" aria-label="Back to the parts">{}</button><span><small>Settings only for</small><b>{name}</b></span>{}</div>"#, icon("left"),
        if k > 0 { format!(r#"<button class="back" id="own-reset" data-do="own-reset">{}<span>As all others</span></button>"#, icon("reset")) } else { String::new() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{Mode, tests::sample};
    use crate::view::tests::sound;
    use serde_json::json;

    fn state() -> State {
        let mut s = sample();
        s.choice.mode = "middle".into();
        assert_eq!(s.mode(), Mode::Middle);
        s.project["selection"] = json!([{"obj": 0, "inst": -1, "vol": -1}]);
        s.project["plates"] = json!([{"name": "", "count": 1}, {"name": "<b>", "count": 0, "sliced": true}]);
        s.info = json!({"world": {"position": [128.0, 127.999, 0.0], "size": [72, 40, 30], "absolute_rotation": [0, -0.0, 90], "single": true}, "own": {"single": true, "scale": [100, 100, 100]},
            "cut": {"valid": true, "z": 15.0, "min_z": 0, "max_z": 30, "initial": true, "editing": false, "connectors": 0, "params": {"type": 0, "size": 2.5, "depth": 3}},
            "obj": 0, "ranges": [], "vlh": {"enabled": true, "object": 0, "adaptive_quality": 0.5},
            "paint": {"mode": 0, "tool": "circle", "radius": 2.0, "extruder": 0}});
        s
    }

    #[test]
    fn every_tool_has_its_box() {
        let mut s = state();
        sound(&bar(&s));
        sound(&plates(&s, "plates", true));
        assert!(!plates(&s, "plates", true).contains("Slice all"), "only one plate has something on it");
        s.project["plates"][1]["count"] = json!(2);
        let h = plates(&s, "plates", false);
        sound(&h);
        assert!(h.contains("Slice all") && !h.contains("-add"));
        for (t, name, _) in TOOLS {
            s.tool = t.into();
            let h = toolbox(&s);
            sound(&h);
            assert!(h.contains(&format!("<h2>{name}</h2>")) && h.len() > 400, "{t}");
        }
        for kind in ["smart_fill", "height_range", "sphere"] { s.info["paint"]["tool"] = json!(kind); sound(&toolbox(&s)); }
        s.tool = "Cut".into();
        s.info["cut"]["editing"] = json!(true);
        assert!(toolbox(&s).contains("Pins are done"));
        s.info["cut"]["valid"] = json!(false);
        assert!(toolbox(&s).contains("Choose one whole part"));
        s.project["selection"] = json!([]);
        assert!(toolbox(&s).contains("Press a part"));
        s.tool = "nothing".into();
        assert_eq!(toolbox(&s), "");
    }

    #[test]
    fn numbers_as_people_write_them() {
        let mut s = state();
        s.tool = "Move".into();
        let h = toolbox(&s);
        assert!(h.contains(r#"value="128.00""#) && !h.contains("\u{2212}0.0"), "{h}");
        s.tool = "Rotate".into();
        assert!(toolbox(&s).contains(r#"value="0.0""#) && toolbox(&s).contains(r#"value="90.0""#));
    }

    #[test]
    fn the_list_of_parts() {
        let mut s = state();
        let h = list(&s);
        sound(&h);
        assert!(h.contains("&lt;b&gt;part") && h.contains("Plate 1") && !h.contains("Plate 2"));
        s.project["objects"][0]["volumes"] = json!([{"name": "a", "type": "part"}, {"name": "b", "type": "negative_volume", "categories": ["Strength"]}]);
        s.presets["filaments"] = json!([{"type": "PLA", "color": "#112233"}, {"type": "PETG", "color": "#445566"}]);
        s.project["objects"][0]["instances"] = json!([{"plate": -1}, {"plate": -1}]);
        let h = list(&s);
        sound(&h);
        assert!(h.contains("Beside the plate") && h.contains("negative volume") && h.contains("as the part") && h.contains("2 times") && h.contains("it has some"), "{h}");
        sound(&scope(&s, 0, 1));
        s.project["objects"] = json!([]);
        assert!(list(&s).contains("Open a model"));
    }
}
