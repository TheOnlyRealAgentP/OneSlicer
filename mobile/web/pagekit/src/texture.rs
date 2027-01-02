//! "Texture displacement": a picture becomes a relief on the painted part of a surface (`TextureDisplacementPanel.kt`). The engine does the work
//! (`texdisp.*`); here are its box, the choice of a texture, "Adjust image", and the frame through which a picture is projected.
//! The editor for an unwrapped surface is in `uv`.
use crate::{draw::icon, extra::*, state::{Mode, State}, units, words::{escape as esc, number}};
use serde_json::Value;
use std::{collections::HashMap, fmt::Write};

pub const TOOL: &str = "Texture displacement";
/// The one switch: false takes the tool away from the bar, the keys and the lists.
pub const ON: bool = true;
/// where the engine keeps the pictures of the person
pub const MINE: &str = "/data/textures/displacement";

#[derive(Clone, Debug, Default)]
pub struct Texture {
    /// the engine's file of a picture, and its small copy in the page
    pub small: HashMap<String, String>,
    /// the picture that is being adjusted, as the engine wrote it last
    pub adjusted: String,
    /// the picture that was chosen, for the engine's question which one to import
    pub chosen: Option<String>,
    /// the editor for an unwrapped surface: what it shows, and whether a press adds to what is chosen
    pub uv: Value,
    pub add: bool,
}

/// How a slider counts.
#[derive(Clone, Copy, PartialEq)]
enum In { Mm, Degrees, Plain, Percent, Thousands }
/// (the engine's word for it, the program's, from, to, grows by factors instead of by steps, step, counts in, digits)
type Range = (&'static str, &'static str, f64, f64, bool, f64, In, usize);
/// The same ranges as in the app, sorted by the command that takes them.
const RANGES: [(&str, &[Range]); 5] = [
    ("layer", &[
        ("depth", "Depth", 0.01, 10., true, 0., In::Mm, 3), ("tile_size", "Tile size", 0.2, 200., true, 0., In::Mm, 2), ("rotation", "Rotation", 0., 360., false, 1., In::Degrees, 0),
        ("midlevel", "Midlevel", 0., 10., false, 0.05, In::Plain, 2), ("smoothing", "Smoothing", 0., 1., false, 0.01, In::Plain, 2), ("edge_amount", "Edge fade", 0.02, 1., false, 0.01, In::Plain, 2),
    ]),
    ("options", &[
        ("mix_count", "Mixed colors", 1., 16., false, 1., In::Plain, 0), ("despeckle", "Denoise", 0., 6., false, 1., In::Plain, 0), ("smooth_strength", "Strength", 0.01, 1., false, 0.01, In::Percent, 0),
        ("smooth_iterations", "Passes", 1., 10., false, 1., In::Plain, 0), ("budget_k", "Budget", 0., 4000., false, 10., In::Thousands, 0),
    ]),
    ("prepare", &[
        ("target", "Target edge", 0.001, 20., true, 0., In::Mm, 3), ("detail", "Detail", 0.001, 1., true, 0., In::Mm, 3), ("min_edge", "Min edge", 0.001, 20., true, 0., In::Mm, 3),
        ("border", "Edge detail", 0., 5., false, 0.01, In::Mm, 3), ("color", "Color detail", 0., 5., false, 0.01, In::Mm, 3), ("steps", "Steps", 0., 5., false, 1., In::Plain, 0),
        ("remesh_edge", "Target edge", 0.1, 20., true, 0., In::Mm, 2), ("sharp_angle", "Keep sharp edges", 5., 90., false, 1., In::Degrees, 0),
    ]),
    ("adjust", &[
        ("brightness", "Brightness", -1., 1., false, 0.01, In::Plain, 2), ("contrast", "Contrast", -1., 1., false, 0.01, In::Plain, 2), ("sharpness", "Sharpness", 0., 1., false, 0.01, In::Plain, 2),
        ("blur", "Blur", 0., 1., false, 0.01, In::Plain, 2), ("hue", "Hue", -180., 180., false, 1., In::Degrees, 0),
    ]),
    ("projector", &[("opacity", "Opacity", 20., 255., false, 1., In::Plain, 0)]),
];
/// A slider that grows by factors has this many places.
const PLACES: f64 = 400.;

fn range(cmd: &str, key: &str) -> Option<&'static Range> {
    RANGES.iter().find(|r| r.0 == cmd)?.1.iter().find(|r| r.0 == key)
}
fn place(r: &Range, v: f64) -> f64 {
    let v = v.clamp(r.2, r.3);
    if r.4 { ((v / r.2).ln() / (r.3 / r.2).ln() * PLACES).round() } else { v }
}
fn value_at(r: &Range, at: f64) -> f64 {
    if r.4 { (r.2 * (r.3 / r.2).powf(at.clamp(0., PLACES) / PLACES)).clamp(r.2, r.3) } else { at.clamp(r.2, r.3) }
}
fn said(s: &State, r: &Range, v: f64) -> String {
    match r.6 {
        In::Mm => units::said(v, s.unit(), r.7),
        In::Degrees => format!("{}\u{b0}", number(v, r.7)),
        In::Plain => crate::middle::fixed(v, r.7),
        In::Percent => format!("{} %", number(v * 100., 0)),
        In::Thousands => format!("{} k", number(v, 0)),
    }
}
/// What a slider says at a place, and what the engine is told: the engine wants whole numbers where only those make sense.
pub fn at(s: &State, cmd: &str, key: &str, place: f64) -> Option<(String, Value)> {
    let r = range(cmd, key)?;
    let v = value_at(r, place);
    let whole = r.5 >= 1. && matches!(r.6, In::Plain | In::Thousands);
    Some((said(s, r, v), if whole { (v.round() as i64).into() } else { v.into() }))
}
fn id_of(cmd: &str, key: &str) -> String {
    if cmd == "prepare" { format!("tx-mesh-{key}") } else { format!("tx-{key}") }
}
fn sliding(s: &State, cmd: &str, key: &str, v: f64, can: bool) -> String {
    let r = range(cmd, key).expect("a slider of the table");
    named(s, cmd, r, r.1, r.3, v, &said(s, r, v), can)
}
#[allow(clippy::too_many_arguments)]
fn named(_: &State, cmd: &str, r: &Range, name: &str, to: f64, v: f64, words: &str, can: bool) -> String {
    let ends = if r.4 { (0., PLACES, 1.) } else { (r.2, to, r.5) };
    slider(&id_of(cmd, r.0), &format!("x:texture:slide:{cmd}:{}", r.0), name, words, ends, place(r, v), can)
}
fn tick(cmd: &str, key: &str, name: &str, on: bool, can: bool) -> String {
    check(&id_of(cmd, key), &format!("x:texture:tick:{cmd}:{key}"), name, on, can)
}
fn press(id: &str, does: &str, name: &str, can: bool) -> String {
    button(&format!("tx-{id}"), &format!("x:texture:{does}"), name, can)
}
fn small(id: &str, does: &str, ic: &str, name: &str, can: bool) -> String {
    format!(r#"<button class="quiet square" id="tx-{id}" data-do="x:texture:{does}" aria-label="{name}" title="{name}"{}>{}</button>"#, if can { "" } else { " disabled" }, icon(ic))
}
fn words(l: &[(&str, &str)]) -> Vec<(String, String)> {
    l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}
fn heading(t: &str, more: &str) -> String {
    format!(r#"<h3 class="tx-h">{}<small>{}</small></h3>"#, esc(t), esc(more))
}
/// A picture, small; a sign for one that is not there yet.
fn thumb(s: &State, path: &str) -> String {
    match s.texture.small.get(path) { Some(u) if !u.is_empty() => format!(r#"<img src="{}" alt="">"#, esc(u)), _ => format!("<i>{}</i>", icon("pattern")) }
}

const MAPPINGS: [(&str, &str); 6] = [("triplanar", "Triplanar (blended)"), ("cylindrical", "Cylindrical"), ("spherical", "Spherical"), ("lscm", "Unwrap (LSCM)"), ("view", "From view"), ("model_uv", "Model UV")];
const BLENDS: [&str; 5] = ["Add", "Subtract", "Multiply", "Divide", "Override"];
/// The ways to lay a picture on that this part has: "Model UV" only when the file brought one.
pub fn mappings(i: &Value) -> Vec<(&'static str, &'static str)> {
    MAPPINGS.into_iter().filter(|m| m.0 != "model_uv" || b(i, "has_uv")).collect()
}
pub fn active(i: &Value) -> Option<&Value> {
    i["layers"].as_array()?.iter().find(|l| l["slot"] == i["active"])
}

pub fn view(s: &State) -> String {
    let i = &s.info;
    if i["layers"].is_null() { return r#"<p class="q" role="status">Fetching the textures</p>"#.into() }
    if !b(i, "has_volume") { return r#"<p class="q" role="status">Select an object first.</p>"#.into() }
    let (now, busy) = (active(i), b(i, "busy"));
    let none = vec![];
    let layers = i["layers"].as_array().unwrap_or(&none);
    let mut o = heading("Paint", &now.map_or("add a layer to paint".into(), |l| format!("into {}", t(l, "name"))));
    o += &seg("tx-erase", "Paint or erase", "x:texture:options:erase", &words(&[("false", "Paint"), ("true", "Erase")]), if b(i, "erase") { "true" } else { "false" });
    let brush = i["paint"]["tool"].as_str().unwrap_or("circle");
    let round = matches!(brush, "circle" | "sphere");
    o += &seg("tx-brush", "Brush", "x:texture:brush", &words(&[(if round { brush } else { "circle" }, "Brush"), ("pointer", "Face"), ("smart_fill", "Connected area")]), brush);
    if round {
        o += &crate::tools::length_slider(s, "paint-radius", "Size", (0.4, 8., 0.2), i["paint"]["radius"].as_f64().unwrap_or(2.));
        o += &seg("tx-round", "Shape of the brush", "x:texture:brush", &words(&[("circle", "Circle"), ("sphere", "Sphere")]), brush);
    } else if brush == "smart_fill" {
        o += &crate::tools::slider("paint-angle", "paint-angle", "Angle threshold", "\u{b0}", (0., 90., 1.), i["paint"]["smart_fill_angle"].as_f64().unwrap_or(30.));
    } else { o += r#"<p class="q">Click a triangle to paint it.</p>"#; }
    let _ = write!(o, r#"<div class="two">{}{}</div>"#, press("all", "all:true", "Select whole model", !busy && now.is_some()), press("nothing", "all:false", "Erase whole model", !busy && now.is_some_and(|l| b(l, "painted"))));

    let unwrap = now.is_some_and(|l| t(l, "projection") == "lscm");
    o += &heading("View", "");
    let shown = i["view"].as_i64().unwrap_or(0).to_string();
    o += &seg("tx-view", "View", "x:texture:view", &words(if unwrap { &[("0", "Normal"), ("1", "Fast"), ("2", "Checker"), ("3", "Distortion")] } else { &[("0", "Normal"), ("1", "Fast")] }), &shown);
    o += &format!(r#"<p class="q">{}</p>"#, match shown.as_str() { "1" => "The relief is only shaded on, not built, and only for the layer you are working on.", "2" => "A test grid instead of the texture. Where the squares stay square, the texture is not stretched.", "3" => "How much the texture is stretched, from blue to red.", _ => "The real geometry, exactly what Bake will produce. Slower to update." });
    let _ = write!(o, r#"<div class="two">{}{}</div>"#, tick("options", "wireframe", "Wireframe", b(i, "wireframe"), true), tick("options", "auto", "Auto", b(i, "auto"), true));

    let most = i["max_layers"].as_u64().unwrap_or(8) as usize;
    o += &heading("Texture layers", &format!("{} / {most}", layers.len()));
    for (k, l) in layers.iter().enumerate() { o += &if l["slot"] == i["active"] { card(s, l, k, layers.len(), busy) } else { row(s, l) }; }
    o += &press("add", "add", "+ Add layer", !busy && layers.len() < most);
    if s.mode() == Mode::Pro || b(i, "pro") {
        o += &tick("options", "pro", "Pro", b(i, "pro"), true);
        if b(i, "pro") { o += &prepare(s, busy); o += &result(s); } else { o += r#"<p class="q">Prepare the mesh yourself, and choose how the result is made.</p>"#; }
    }
    if f(i, "coarser") > 0. { o += &warning(&format!("This device does not have the memory for the finest relief on a part of this size. It is made with edges of {}.", units::said(f(i, "coarser"), s.unit(), 2))); }
    let painted = b(i, "painted");
    let _ = write!(o, r#"<div class="tx-go">{}{}</div>"#, if painted { "" } else { r#"<p class="q">Nothing is painted yet.</p>"# }, main_button("tx-bake", "x:texture:bake", if busy { "Baking..." } else { "Bake" }, !busy && painted));
    o
}

/// A layer that is not worked on: a press makes it the one that is.
fn row(s: &State, l: &Value) -> String {
    let more = if b(l, "painted") { units::said(f(l, "depth"), s.unit(), 3) } else { "not painted".into() };
    format!(r#"<button class="tx-row" id="tx-row-{0}" data-do="x:texture:activate:{0}">{1}<b>{2}</b><small>{3}</small></button>"#, l["slot"], thumb(s, t(l, "image")), esc(t(l, "name")), esc(&more))
}

/// The layer that is worked on, with its settings.
fn card(s: &State, l: &Value, k: usize, count: usize, busy: bool) -> String {
    let (i, slot) = (&s.info, &l["slot"]);
    let kind = t(l, "projection");
    let mut o = format!(r#"<div class="tx-card"><div class="tx-head"><button class="tx-row" id="tx-pick" data-do="x:texture:pick:{slot}" title="Choose a texture">{}<b>{}</b><small>{}</small></button></div><div class="tx-acts">"#,
        thumb(s, t(l, "image")), esc(t(l, "name")), if b(l, "painted") { "" } else { "not painted" });
    o += &small("adjust", &format!("adjust:{slot}"), "gear", "Adjust image", !busy && !t(l, "image").is_empty());
    o += &small("up", &format!("move:{slot}:{}", k as i64 - 1), "up", "Move up", !busy && k > 0);
    o += &small("down", &format!("move:{slot}:{}", k + 2), "down", "Move down", !busy && k + 1 < count);
    o += &small("remove", &format!("remove:{slot}"), "trash", "Remove", !busy);
    o += "</div>";
    o += &sliding(s, "layer", "depth", f(l, "depth"), true);
    o += &sliding(s, "layer", "tile_size", f(l, "tile_size"), kind != "model_uv");
    o += &sliding(s, "layer", "rotation", f(l, "rotation"), true);
    let open = b(l, "expanded");
    if open {
        o += &sliding(s, "layer", "midlevel", f(l, "midlevel"), true);
        if f(l, "midlevel") > 0. && f(l, "depth") > 1. { o += &warning("Deep inward displacement may self-intersect."); }
        o += &sliding(s, "layer", "smoothing", f(l, "smoothing"), true);
        o += &tick("layer", "edge_smoothing", "Edge fade", b(l, "edge_smoothing"), true);
        if b(l, "edge_smoothing") { let r = range("layer", "edge_amount").unwrap(); o += &named(s, "layer", r, "Width of the fade", r.3, f(l, "edge_amount"), &said(s, r, f(l, "edge_amount")), true); }
        let _ = write!(o, r#"<div class="two">{}{}</div>"#, tick("layer", "invert", "Invert", b(l, "invert"), true), tick("layer", "color", "Colors", b(l, "color"), b(l, "has_color")));
        if b(l, "color") {
            let x = &i["options"];
            o += &tick("options", "mix", "Mix filaments", b(x, "mix"), true);
            if b(x, "mix") {
                let (r, v) = (range("options", "mix_count").unwrap(), f(x, "mix_count"));
                o += &named(s, "options", r, r.1, f(i, "max_mixes").max(2.), v, &said(s, r, v), true);
                let _ = write!(o, r#"<p class="q">{}</p>"#, esc(t(i, "palette_text")));
            }
            o += &sliding(s, "options", "despeckle", f(x, "despeckle"), true);
        }
        let ways = mappings(i);
        o += &select("tx-mapping", "x:texture:mapping", "Mapping", &ways.iter().map(|w| w.1.to_string()).collect::<Vec<_>>(), ways.iter().position(|w| w.0 == kind).unwrap_or(0) as i64);
        if kind == "lscm" { let _ = write!(o, r#"{}<p class="q">{}</p>"#, press("uv", "view:open", "Open UV editor", true), esc(t(i, "unwrap_text"))); }
        if kind == "view" { o += &from_view(s, l); }
        o += &tick("layer", "tile", "Tile", b(l, "tile"), true);
        if b(l, "tile") { o += &seg("tx-tiles", "How it repeats", "x:texture:choose:tile_method", &words(&[("0", "Repeat"), ("1", "Mirrored repeat")]), &l["tile_method"].to_string()); }
        // the first layer always adds
        if k > 0 { o += &select("tx-blend", "x:texture:blend", "Blend", &BLENDS.map(String::from), l["blend"].as_i64().unwrap_or(0)); }
        let on = b(i, "adjust_placement");
        let _ = write!(o, r#"<button class="wide" id="tx-place" data-do="x:texture:placing:{}" aria-pressed="{on}">{}<span>Adjust placement</span></button>"#, !on, icon("move"));
        if on { o += r#"<p class="q">Pull the handles in the picture.</p>"#; }
    }
    let _ = write!(o, r#"<button class="tx-more" id="tx-more" data-do="x:texture:set:expanded:{}">{}</button></div>"#, !open, if open { "Fewer settings" } else { "More settings" });
    o
}

/// The picture thrown onto the part from where one looks at it.
fn from_view(s: &State, l: &Value) -> String {
    let i = &s.info;
    let mut o = press("capture", "capture", "Capture current view", true);
    o += &check("tx-visible", "x:texture:visible", "Project only on visible", b(i, "only_visible"), true);
    let open = b(&i["projector"], "open");
    o += &tick("projector", "open", "Projection frame", open, true);
    if open {
        o += &sliding(s, "projector", "opacity", f(&i["projector"], "opacity"), true);
        o += r#"<p class="q">Move the frame over the part. What shows through it gets the texture.</p>"#;
        o += &press("frame-apply", "frame:apply", "Apply projection frame", true);
    }
    if b(l, "projective") { let _ = write!(o, r#"<p class="q">Placed by projection frame.</p>{}"#, press("frame-clear", "frame:clear", "Clear", true)); }
    o
}

/// Pro: the mesh is made finer or even before the relief.
fn prepare(s: &State, busy: bool) -> String {
    let p = &s.info["prep"];
    let v = |k: &str| f(p, k);
    let mut o = heading("Subdivision", "");
    let (adaptive, feature) = (b(p, "adaptive"), b(p, "feature"));
    o += &tick("prepare", "adaptive", "Only painted area (adaptive)", adaptive, true);
    if adaptive {
        o += &tick("prepare", "feature", "Follow texture detail", feature, true);
        let r = range("prepare", "target").unwrap();
        o += &named(s, "prepare", r, if feature { "Max edge" } else { r.1 }, r.3, v("target"), &said(s, r, v("target")), true);
        if feature { o += &sliding(s, "prepare", "detail", v("detail"), true); o += &sliding(s, "prepare", "min_edge", v("min_edge"), true); }
        o += &sliding(s, "prepare", "border", v("border"), true);
        if b(p, "any_colors") { o += &sliding(s, "prepare", "color", v("color"), true); }
    } else {
        let (r, most) = (range("prepare", "steps").unwrap(), steps(v("triangles"), s.limit));
        if most < 1. { o += &warning("This part has too many triangles to be divided evenly on this device."); }
        else { o += &named(s, "prepare", r, r.1, most, v("steps").min(most), &said(s, r, v("steps").min(most)), true);
            if b(&s.info, "painted") { o += r#"<p class="q">Dividing the whole part evenly takes the painting away: paint afterwards.</p>"#; } }
    }
    if b(p, "editing") && v("preview_tris") > 0. { let _ = write!(o, "<p>{}</p>", esc(t(&s.info, "preview_tris_text"))); }
    let some = if adaptive { v("target") > 0. } else { v("steps") >= 1. };
    let _ = write!(o, r#"<div class="two">{}{}</div>"#, press("sub-look", "prepare:preview", if b(p, "editing") { "Hide preview" } else { "Preview subdivision" }, !busy), press("sub", "prepare:subdivide", "Subdivide", !busy && some));
    o += &heading("Remeshing", "");
    o += &sliding(s, "prepare", "remesh_edge", v("remesh_edge"), true);
    o += &tick("prepare", "keep_sharp", "Keep sharp edges", b(p, "keep_sharp"), true);
    if b(p, "keep_sharp") { let r = range("prepare", "sharp_angle").unwrap(); o += &named(s, "prepare", r, "Sharper than", r.3, v("sharp_angle"), &said(s, r, v("sharp_angle")), true); }
    o + &press("remesh", "prepare:remesh", "Remesh", !busy)
}
/// How often every triangle can be cut into four before there are more than the device can slice: at most five times, as in the app.
pub fn steps(triangles: f64, limit: f64) -> f64 {
    (0..=5).map(f64::from).take_while(|n| triangles * 4f64.powf(*n) <= crate::words::triangles_that_fit(limit).0).last().unwrap_or(0.)
}

/// Pro: how the result is made.
fn result(s: &State) -> String {
    let x = &s.info["options"];
    let mut o = heading("Result", "");
    o += &tick("options", "displace_border", "Displace up to the border", b(x, "displace_border"), true);
    o += &tick("options", "smooth", "Smooth result", b(x, "smooth"), true);
    if b(x, "smooth") {
        for k in ["smooth_strength", "smooth_iterations"] { o += &sliding(s, "options", k, f(x, k), true); }
        o += &tick("options", "smooth_skip_border", "Ignore outer ring", b(x, "smooth_skip_border"), true);
        o += &press("smooth-now", "prepare:smooth", "Smooth baked mesh now", !b(&s.info, "busy"));
    }
    o += &tick("options", "classic", "Experimental: classic bake pipeline", b(x, "classic"), true);
    if !b(x, "classic") {
        let (r, k) = (range("options", "budget_k").unwrap(), f(x, "budget_k"));
        let v = if k < 0. { 750. } else { k };
        o += &named(s, "options", r, r.1, r.3, v, &if k < 0. { format!("{} (auto)", said(s, r, v)) } else { said(s, r, v) }, true);
    }
    o
}

// ---- its two boxes in the middle -----------------------------------------------------------------------------------------------

/// The textures of the program, and those of the person.
pub fn library(s: &State, v: &Value) -> (String, String) {
    let slot = &v["slot"];
    let now = s.info["layers"].as_array().into_iter().flatten().find(|l| l["slot"] == *slot).map_or("", |l| t(l, "image"));
    let mut o = String::from(r#"<div class="for">"#);
    let (mut n, all) = (0, s.info["library"].as_array().cloned().unwrap_or_default());
    for (source, title) in [(1, "My textures"), (0, "Built-in")] {
        let _ = write!(o, r#"<h3>{title}</h3><ul class="tx-lib">"#);
        if source == 1 { let _ = write!(o, r#"<li><button id="tx-import" data-do="x:texture:import:{slot}"><i>{}</i><small>Add a picture</small></button></li>"#, icon("plus")); }
        for e in all.iter().filter(|e| e["source"] == source) {
            let (path, name) = (esc(t(e, "path")), esc(t(e, "name")));
            let _ = write!(o, r#"<li><button id="tx-take-{n}" data-do="x:texture:take:{slot}:{path}" aria-pressed="{}" title="{name}">{}<small>{name}</small></button>{}</li>"#, t(e, "path") == now, thumb(s, t(e, "path")),
                if source == 1 { format!(r#"<button class="quiet square" id="tx-drop-{n}" data-do="x:texture:drop:{path}" aria-label="Remove {name}" title="Remove">{}</button>"#, icon("close")) } else { String::new() });
            n += 1;
        }
        o += "</ul>";
        if source == 1 { o += r#"<p class="q">PNG, JPG or BMP. It is converted to a height map: bright is high, dark is low. It stays on this device.</p>"#; }
    }
    ("Choose a texture".into(), o + "</div>")
}

/// The picture of a layer, brighter, sharper or in another color.
pub fn adjusting(s: &State) -> (String, String) {
    let a = &s.info["adjust"];
    let mut o = String::from(r#"<div class="for tx-adjust"><div class="tx-shot">"#);
    if !s.texture.adjusted.is_empty() { let _ = write!(o, r#"<img src="{}" alt="The picture as it is now">"#, esc(&s.texture.adjusted)); }
    o += "</div>";
    for k in ["brightness", "contrast", "sharpness", "blur"] { o += &sliding(s, "adjust", k, f(a, k), true); }
    o += &sliding(s, "adjust", "hue", f(a, "hue"), b(a, "has_color"));
    if !b(a, "has_color") { o += r#"<p class="q">This texture is grayscale, so it has no hue to shift.</p>"#; }
    o += r#"<p class="q">The model updates when you release a slider. Save as copy writes the adjusted image to your texture library and points this layer at it.</p>"#;
    let changed = !b(a, "identity");
    let _ = write!(o, r#"<div class="two">{}{}</div>{}</div>"#, press("adjust-reset", "adjusting:reset", "Reset", changed), press("adjust-no", "adjusting:cancel", "Cancel", true), main_button("tx-adjust-save", "x:texture:adjusting:save", "Save as copy", changed));
    ("Adjust image".into(), o)
}

/// What the memory of the page allows: (triangles while the relief is worked out, thousands of triangles of the result).
/// A triangle takes about 1.1 KB while it is worked out, and what lies in the engine anyway has its place, too. What is free again afterwards lies in
/// pieces, and the slicing that follows cannot use all of them: 100 MB are left for that (measured with a Benchy and the limit of a device with 2 GB).
pub fn relief_that_fits(limit: f64) -> (f64, f64) {
    (((limit - 480.) * 1e6 / 1100.).max(1e5).floor(), (crate::words::triangles_that_fit(limit).0 / 1000.).max(50.).floor())
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use super::*;
    use crate::{page::{dialog as show_box, *}, state::{Dialog, Tab}};
    use js_sys::{Array, Function, Uint8Array};
    use serde_json::json;
    use std::{cell::{Cell, RefCell}, collections::VecDeque};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::spawn_local;
    use web_sys::{HtmlElement, PointerEvent};

    /// the pictures of the person, in the browser's own storage
    const BOX: &str = "oneslicer-textures";
    const PACK: &str = "textures";
    thread_local! {
        /// small pictures are being made; one is made after the other
        static MAKING: Cell<bool> = const { Cell::new(false) };
        static MISSING: RefCell<VecDeque<String>> = const { RefCell::new(VecDeque::new()) };
        /// where the frame is, in points of the page: left, top, width, height
        static FRAME: Cell<[f64; 4]> = const { Cell::new([0.; 4]) };
    }

    // ---- opening -------------------------------------------------------------------------------------------------------------------

    /// Before the engine opens the tool: its textures, those of the person, and how much memory there is.
    pub async fn ready() -> Result<(), String> {
        if !with(|a| a.packs.iter().any(|p| p == PACK)) {
            with(|a| a.s.busy = Some("Fetching the textures".into()));
            render();
            ask(vec![("type", "pack".into()), ("name", PACK.into())], None).await.map_err(|_| "The textures could not be fetched. Is there a network?".to_string())?;
            with(|a| a.packs.push(PACK.into()));
            crate::own_plate::run::put_back_into(BOX, &format!("{MINE}/")).await;
            // without threads the true relief would hold up every stroke of the brush
            if with(|a| a.kind != "mt") { call("texdisp.options", json!({"auto": false})).await?; }
        }
        limits().await
    }
    async fn limits() -> Result<(), String> {
        let (refined, kept) = with(|a| { let there: f64 = a.s.parts().iter().map(|p| f(p, "facets")).sum(); relief_that_fits(a.s.limit - there * 4e-4) });
        call("texdisp.limits", json!({"refined": refined as u64, "kept_k": kept as i64})).await.map(|_| ())
    }
    /// What the box shows, when it is opened and after a stroke.
    pub async fn info() -> Result<Value, String> {
        let st = call("texdisp.state", json!({})).await?;
        after(&st);
        Ok(st)
    }
    /// The engine's answer to an order: the new state.
    async fn take(st: Value) {
        after(&st);
        with(|a| if a.s.tool == TOOL { a.s.info = st });
        look(json!({"do": "redraw"}));
        render();
    }
    /// What goes with a new state: pictures, the box for a picture that is adjusted, the drawing of the unwrapped surface.
    fn after(st: &Value) {
        let shown = with(|a| matches!(&a.s.dialog, Some(Dialog::Extra(k, _)) if k == "texadjust"));
        if st["adjust"].is_object() {
            if !shown { with(|a| { a.s.texture.adjusted.clear(); a.s.dialog = Some(Dialog::Extra("texadjust".into(), Value::Null)); }); }
            let path = t(&st["adjust"], "image").to_string();
            spawn_local(async move { if let Some(u) = whole(&path).await { let old = with(|a| std::mem::replace(&mut a.s.texture.adjusted, u)); let _ = web_sys::Url::revoke_object_url(&old); render(); } });
        } else if shown { with(|a| a.s.dialog = None); }
        let l: Vec<String> = st["layers"].as_array().into_iter().flatten().map(|l| t(l, "image").to_string()).collect();
        pictures(l);
        if st["uv"].is_object() { spawn_local(async { sleep(0).await; crate::uv::run::anew(); }); }
    }
    fn put(busy: &'static str, cmd: &'static str, args: Value) {
        job(busy, async move { let st = call(cmd, args).await?; take(st).await; Ok(()) });
    }

    // ---- pictures --------------------------------------------------------------------------------------------------------------------

    async fn content(path: &str) -> Option<web_sys::Blob> {
        let data = ask(vec![("type", "read".into()), ("path", path.into())], None).await.ok()?;
        web_sys::Blob::new_with_u8_array_sequence(&Array::of1(&Uint8Array::new(&data))).ok()
    }
    async fn whole(path: &str) -> Option<String> {
        web_sys::Url::create_object_url_with_blob(&content(path).await?).ok()
    }
    /// A picture of the engine, ready to be drawn.
    pub async fn picture(path: &str) -> Option<JsValue> {
        later(&window(), "createImageBitmap", &Array::of1(&content(path).await?.into())).await
    }
    async fn small_of(path: &str) -> Option<String> {
        let p = picture(path).await?;
        let of = |k: &str| js_sys::Reflect::get(&p, &k.into()).ok().and_then(|v| v.as_f64());
        let (w, h) = (of("width")?, of("height")?);
        const SIDE: f64 = 128.;
        let by = (SIDE / w).max(SIDE / h);
        let c = web_sys::OffscreenCanvas::new(SIDE as u32, SIDE as u32).ok()?;
        let g: JsValue = c.get_context("2d").ok()??.into();
        js_sys::Reflect::set(&g, &"imageSmoothingQuality".into(), &"high".into()).ok()?;
        let paint: Function = js_sys::Reflect::get(&g, &"drawImage".into()).ok()?.dyn_into().ok()?;
        paint.apply(&g, &Array::of5(&p, &((SIDE - w * by) / 2.).into(), &((SIDE - h * by) / 2.).into(), &(w * by).into(), &(h * by).into())).ok()?;
        let b: web_sys::Blob = later(&c, "convertToBlob", &Array::new()).await?.dyn_into().ok()?;
        web_sys::Url::create_object_url_with_blob(&b).ok()
    }
    /// Makes the small pictures that are missing, a few at a time; those of the library only when it is looked at.
    fn pictures(more: Vec<String>) {
        with(|a| for p in more { if !p.is_empty() && !a.s.texture.small.contains_key(&p) { a.s.texture.small.insert(p.clone(), String::new()); MISSING.with_borrow_mut(|m| m.push_back(p)); } });
        if MAKING.replace(true) { return }
        spawn_local(async {
            let mut done = 0;
            while let Some(p) = MISSING.with_borrow_mut(VecDeque::pop_front) {
                if let Some(u) = small_of(&p).await { with(|a| a.s.texture.small.insert(p, u)); }
                done += 1;
                if done % 8 == 0 { render(); }
            }
            MAKING.set(false);
            if done % 8 != 0 { render(); }
        });
    }
    fn show_library(slot: i64) {
        show_box(Some(Dialog::Extra("textures".into(), json!({"slot": slot}))));
        pictures(with(|a| a.s.info["library"].as_array().into_iter().flatten().map(|e| t(e, "path").to_string()).collect()));
    }
    /// The person's own pictures as they are in the engine now are kept for the next visit.
    async fn keep() {
        let _ = async {
            let b = box_of(BOX).await?;
            let keys: Array = later(&b, "keys", &Array::new()).await?.dyn_into().ok()?;
            let have: Vec<(String, JsValue)> = keys.iter().filter_map(|k| { let u = js_sys::Reflect::get(&k, &"url".into()).ok()?.as_string()?; Some((js_sys::decode_uri_component(u.rsplit('/').next()?).ok()?.as_string()?, k)) }).collect();
            let names: Array = have.iter().map(|h| JsValue::from_str(&h.0)).collect();
            let now = ask(vec![("type", "folder".into()), ("root", MINE.into()), ("have", names.into())], None).await.ok()?;
            for (name, k) in &have { if !js_sys::Reflect::has(&now, &name.into()).unwrap_or(true) { later(&b, "delete", &Array::of1(k)).await; } }
            for e in js_sys::Object::entries(now.unchecked_ref()).iter() {
                let e: Array = e.unchecked_into();
                if !e.get(1).is_null() { crate::own_plate::run::keep_in(BOX, &e.get(0).as_string()?, e.get(1)).await; }
            }
            Some(())
        }.await;
    }
    /// The engine asks for the file to import: the one that was chosen before it was told to import one.
    pub fn file() -> Option<Value> {
        with(|a| a.s.texture.chosen.clone()).map(|p| json!({"path": p}))
    }

    // ---- presses ------------------------------------------------------------------------------------------------------------------------

    pub fn act(verb: &str, rest: &str, value: &str, done: bool) {
        let slot = with(|a| a.s.info["active"].clone());
        let (one, two) = rest.split_once(':').unwrap_or((rest, ""));
        let first = |v: &str| v.parse::<i64>().unwrap_or(0);
        if verb == "slide" {
            let Some((said, v)) = with(|a| at(&a.s, one, two, value.parse().unwrap_or(0.))) else { return };
            if !done { let id = id_of(one, two); for (id, k) in [(format!("{id}-text"), None), (id, Some("aria-valuetext"))] { if let Some(e) = el(&id) { if let Some(k) = k { let _ = e.set_attribute(k, &said); } else { e.set_text_content(Some(&said)); } } } if two == "opacity" { opacity(v.as_f64().unwrap_or(140.)); } return }
            let mut q = json!({"slot": slot});
            q[two] = v;
            return put("", command(one), q)
        }
        if !done { return }
        let yes = value == "true";
        match verb {
            "tick" => { let mut q = json!({"slot": slot}); q[two] = json!(yes); put("", command(one), q) }
            "set" => { let mut q = json!({"slot": slot}); q[one] = json!(two == "true"); put("", "texdisp.layer", q) }
            "choose" => { let mut q = json!({"slot": slot}); q[one] = json!(first(two)); put("", "texdisp.layer", q) }
            "options" => { let mut q = json!({}); q[one] = json!(two == "true"); put("", "texdisp.options", q) }
            "mapping" => if let Some(m) = with(|a| mappings(&a.s.info).get(first(value) as usize).map(|m| m.0)) { put("", "texdisp.layer", json!({"slot": slot, "projection": m})) },
            "blend" => put("", "texdisp.layer", json!({"slot": slot, "blend": first(value)})),
            "brush" => { let q = json!({"tool": rest}); job("", async move { call("paint.set", q).await?; take(call("texdisp.state", json!({})).await?).await; Ok(()) }) }
            "all" => put("", "texdisp.select_all", json!({"paint": rest == "true"})),
            "view" => put("", "texdisp.uv", if rest == "open" { json!({"open": true}) } else if first(rest) > 1 { json!({"open": true, "view": first(rest)}) } else { json!({"view": first(rest)}) }),
            "add" => put("", "texdisp.add_layer", json!({})),
            "activate" => put("", "texdisp.activate", json!({"slot": first(rest)})),
            "move" => put("", "texdisp.move_layer", json!({"slot": first(one), "to": first(two)})),
            "remove" => put("", "texdisp.remove_layer", json!({"slot": first(rest)})),
            "adjust" => put("", "texdisp.adjust", json!({"action": "open", "slot": first(rest)})),
            "adjusting" => { let save = rest == "save"; let q = json!({"action": rest}); job("", async move { take(call("texdisp.adjust", q).await?).await; if save { keep().await; } Ok(()) }) }
            "pick" => show_library(first(rest)),
            "take" => { let q = json!({"slot": first(one), "path": two}); show_box(None); put("", "texdisp.set_texture", q) }
            "drop" => { let (q, slot) = (json!({"path": rest}), slot.as_i64().unwrap_or(0)); show_box(None); job("", async move { take(call("texdisp.remove_texture", q).await?).await; keep().await; show_library(slot); Ok(()) }) }
            "import" => { let slot = first(rest); choose_picture(slot) }
            "capture" => put("", "texdisp.capture_view", json!({})),
            "visible" => put("", "texdisp.capture_view", json!({"only_visible": yes})),
            "placing" => put("", "texdisp.adjust_placement", json!({"on": rest == "true"})),
            "frame" => { let q = json!({"action": rest, "rect": seen()}); put("", "texdisp.projector", q) }
            "prepare" => {
                let q = json!({"action": rest});
                let look = rest == "preview";
                job(if look { "" } else { "Preparing the mesh" }, async move { let st = call("texdisp.prepare", q).await?; if !look { refresh().await?; } take(st).await; Ok(()) })
            }
            "bake" => job("Baking", async { limits().await?; let st = call("texdisp.bake", json!({})).await?; refresh().await?; take(st).await; Ok(()) }),
            _ => {}
        }
    }
    fn command(of: &str) -> &'static str {
        match of { "layer" => "texdisp.layer", "options" => "texdisp.options", "prepare" => "texdisp.prepare", "adjust" => "texdisp.adjust", _ => "texdisp.projector" }
    }
    fn choose_picture(slot: i64) {
        crate::extra::run::choose(".png,.jpg,.jpeg,.bmp", false, "Reading the picture", move |l| async move {
            let path = crate::extra::run::write(&l[0], "texture/").await?;
            with(|a| { a.s.texture.chosen = Some(path.clone()); a.s.dialog = None; });
            let st = call("texdisp.import_texture", json!({"slot": slot})).await;
            with(|a| a.s.texture.chosen = None);
            crate::extra::run::forget(&path).await;
            take(st?).await;
            keep().await;
            Ok(())
        });
    }
    /// One of the two boxes was closed without a button of ours.
    pub fn closed(kind: &str) {
        if kind == "texadjust" && with(|a| a.s.info["adjust"].is_object()) { put("", "texdisp.adjust", json!({"action": "cancel"})) }
    }

    // ---- the frame that a picture is projected through ------------------------------------------------------------------------------------

    fn frame() -> Option<HtmlElement> { el("tx-frame")?.dyn_into().ok() }
    fn opacity(v: f64) {
        if let Some(i) = frame().and_then(|e| e.query_selector("img").ok().flatten()) { let _ = i.set_attribute("style", &format!("opacity:{:.3}", v / 255.)); }
    }
    /// Its place in points of the picture, as the engine counts them.
    fn seen() -> Vec<f64> {
        let k = size().2;
        FRAME.get().iter().map(|v| v * k).collect()
    }
    fn place_it(r: [f64; 4]) {
        let (w, h, k) = size();
        let (w, h) = (f64::from(w) / k, f64::from(h) / k);
        let (fw, fh) = (r[2].clamp(48., w.max(48.)), r[3].clamp(48., h.max(48.)));
        // a corner of it can always be taken hold of
        let r = [r[0].clamp(48. - fw, w - 48.), r[1].clamp(48. - fh, h - 48.), fw, fh];
        FRAME.set(r);
        if let Some(e) = frame() { let _ = e.set_attribute("style", &format!("left:{:.1}px;top:{:.1}px;width:{:.1}px;height:{:.1}px", r[0], r[1], r[2], r[3])); }
    }
    /// The frame and the editor are there exactly while they are open.
    pub fn follow() {
        crate::uv::run::follow();
        let image = with(|a| {
            let i = &a.s.info;
            (a.s.tool == TOOL && a.s.tab == Tab::Prepare && b(&i["projector"], "open")).then(|| active(i).filter(|l| t(l, "projection") == "view").map(|l| (t(l, "image").to_string(), f(&i["projector"], "opacity")))).flatten()
        });
        let there = frame();
        let Some((path, o)) = image else { if let Some(e) = there { e.remove(); } return };
        if there.is_none() {
            let e = doc().create_element("div").unwrap();
            e.set_id("tx-frame");
            for (k, v) in [("tabindex", "0"), ("role", "group"), ("aria-label", "Projection frame. Arrow keys move it, with Shift they change its size.")] { let _ = e.set_attribute(k, v); }
            e.set_inner_html(r#"<img alt="" draggable="false"><i></i>"#);
            let _ = el("stage").unwrap().append_child(&e);
            let (w, h, k) = size();
            let (w, h) = (f64::from(w) / k, f64::from(h) / k);
            place_it([w / 4., h / 4., w / 2., h / 2.]);
            for k in ["pointerdown", "pointermove", "pointerup", "pointercancel"] { listen(&e, k, false, move |e| hold(k, e.unchecked_ref())); }
            listen(&e, "keydown", false, |e| {
                let e: &web_sys::KeyboardEvent = e.unchecked_ref();
                let d = match e.key().as_str() { "ArrowLeft" => (-8., 0.), "ArrowRight" => (8., 0.), "ArrowUp" => (0., -8.), "ArrowDown" => (0., 8.), _ => return };
                e.prevent_default();
                e.stop_propagation();
                let r = FRAME.get();
                place_it(if e.shift_key() { [r[0], r[1], r[2] + d.0, r[3] + d.1] } else { [r[0] + d.0, r[1] + d.1, r[2], r[3]] });
            });
        }
        let e = frame().unwrap();
        if e.get_attribute("data-of").as_deref() != Some(&path) {
            let _ = e.set_attribute("data-of", &path);
            spawn_local(async move { if let (Some(u), Some(i)) = (whole(&path).await, frame().and_then(|e| e.query_selector("img").ok().flatten())) { let old = i.get_attribute("src"); let _ = i.set_attribute("src", &u); if let Some(o) = old { let _ = web_sys::Url::revoke_object_url(&o); } } });
        }
        opacity(o);
    }
    thread_local! { static HELD: Cell<Option<(i32, f64, f64, bool, [f64; 4])>> = const { Cell::new(None) }; }
    fn hold(kind: &str, e: &PointerEvent) {
        let (x, y) = (f64::from(e.client_x()), f64::from(e.client_y()));
        match (kind, HELD.get()) {
            ("pointerdown", None) => {
                let on: web_sys::Element = e.target().unwrap().unchecked_into();
                let _ = frame().unwrap().set_pointer_capture(e.pointer_id());
                e.prevent_default();
                HELD.set(Some((e.pointer_id(), x, y, on.tag_name() == "I", FRAME.get())));
            }
            ("pointermove", Some((id, fx, fy, corner, r))) if id == e.pointer_id() => place_it(if corner { [r[0], r[1], r[2] + x - fx, r[3] + y - fy] } else { [r[0] + x - fx, r[1] + y - fy, r[2], r[3]] }),
            ("pointerup" | "pointercancel", Some((id, ..))) if id == e.pointer_id() => HELD.set(None),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};
    use serde_json::json;

    fn open() -> State {
        let mut s = sample();
        s.choice.mode = "middle".into();
        s.tool = TOOL.into();
        s.limit = 4096.;
        let layer = |slot: i64, name: &str| json!({"slot": slot, "name": name, "image": "/res/a<.png", "painted": slot == 0, "expanded": true, "depth": 0.4, "tile_size": 20.0, "rotation": 0.0, "midlevel": 0.5, "smoothing": 0.0, "edge_smoothing": true, "edge_amount": 0.5,
            "invert": false, "has_color": true, "color": true, "projection": "view", "tile": true, "tile_method": 1, "blend": 0, "projective": true});
        s.info = json!({"open": true, "has_volume": true, "active": 0, "layers": [layer(0, "Wood <1>"), layer(1, "Bricks")], "max_layers": 8, "painted": true, "pro": false, "view": 0, "erase": false, "auto": true, "busy": false, "coarser": 0.0,
            "paint": {"tool": "circle", "radius": 2.0}, "options": {"mix": true, "mix_count": 3, "despeckle": 2, "smooth": true, "smooth_strength": 0.5, "smooth_iterations": 3, "budget_k": -1, "classic": false}, "max_mixes": 5, "palette_text": "3 printable colors from 2 filaments",
            "projector": {"open": true, "opacity": 140}, "prep": {"adaptive": true, "feature": true, "target": 0.5, "detail": 0.02, "min_edge": 0.1, "border": 0.2, "color": 0.3, "any_colors": true, "steps": 2, "triangles": 12, "remesh_edge": 1.0, "keep_sharp": true, "sharp_angle": 30.0},
            "library": [{"name": "Wood", "path": "/res/a<.png", "source": 0}, {"name": "Mine & yours", "path": "/data/textures/displacement/m.png", "source": 1}], "adjust": null, "uv": null});
        s.info["layers"][1]["expanded"] = json!(false);
        s.project["selection"] = json!([{"obj": 0, "inst": -1, "vol": -1}]);
        s
    }
    #[test]
    fn the_box_shows_every_part_of_the_tool() {
        let mut s = open();
        // switched off it is in no bar and has no box; what it would show is looked at all the same
        assert_eq!(crate::extra::tools().any(|t| t.0 == TOOL), ON);
        assert_eq!(crate::tools::toolbox(&s).contains("tx-bake"), ON);
        let h = view(&s);
        sound(&h);
        for t in ["into Wood &lt;1&gt;", "Select whole model", "2 / 8", "0.4 mm", "Mirrored repeat", "Capture current view", "Placed by projection frame.", "3 printable colors", "Adjust placement", "Fewer settings", "x:texture:activate:1", "not painted"] { assert!(h.contains(t), "{t}: {h}"); }
        assert!(!h.contains("Distortion") && !h.contains("Model UV") && !h.contains("Remesh") && !h.contains("tx-blend"), "only what this layer can do, and the first one always adds");
        s.info["layers"][0]["projection"] = json!("lscm");
        s.info["has_uv"] = json!(true);
        s.info["active"] = json!(1);
        s.info["layers"][1]["expanded"] = json!(true);
        s.info["layers"][1]["projection"] = json!("lscm");
        let h = view(&s);
        sound(&h);
        for t in ["Distortion", "Model UV", "Open UV editor", "tx-blend", "Override"] { assert!(h.contains(t), "{t}"); }
        s.info["coarser"] = json!(0.31);
        assert!(view(&s).contains("edges of 0.31 mm"), "the person is told when the memory is short");
        s.info["busy"] = json!(true);
        assert!(view(&s).contains("Baking...") && view(&s).split(r#"id="tx-bake""#).nth(1).unwrap().split('>').next().unwrap().contains("disabled"));
        for (k, v) in [("has_volume", json!(false)), ("layers", Value::Null)] { let mut s = open(); s.info[k] = v; sound(&view(&s)); }
        let mut s = open();
        s.info["layers"] = json!([]);
        s.info["painted"] = json!(false);
        assert!(view(&s).contains("add a layer to paint") && view(&s).contains("Nothing is painted yet."));
    }
    #[test]
    fn pro_prepares_the_mesh() {
        let mut s = open();
        s.choice.mode = "pro".into();
        assert!(view(&s).contains(r#"id="tx-pro""#) && !view(&s).contains("Remeshing"));
        s.info["pro"] = json!(true);
        let h = view(&s);
        sound(&h);
        for t in ["Max edge", "Min edge", "Color detail", "Keep sharp edges", "Smooth baked mesh now", "750 k (auto)", "50 %"] { assert!(h.contains(t), "{t}"); }
        s.info["prep"]["adaptive"] = json!(false);
        assert!(view(&s).contains(r#"max="5""#));
        s.info["painted"] = json!(true);
        assert!(view(&s).contains("takes the painting away"));
        s.info["painted"] = json!(false);
        assert!(!view(&s).contains("takes the painting away"));
        s.info["prep"]["triangles"] = json!(225154);
        s.limit = 1280.;
        let h = view(&s);
        assert!(!h.contains(r#"id="tx-mesh-steps""#) || h.contains(r#"max="0""#) || h.contains("too many triangles"), "a large part is not cut into four again and again on a phone: {h}");
    }
    #[test]
    fn sliders_count_as_in_the_app() {
        let s = open();
        for (cmd, l) in RANGES { for r in l {
            let (low, high) = if r.4 { (0., PLACES) } else { (r.2, r.3) };
            for (at, v) in [(low, r.2), (high, r.3)] { assert!((value_at(r, at) - v).abs() < 1e-9 && (place(r, v) - at).abs() < 1e-9, "{cmd} {}", r.0); }
        } }
        let (t, v) = at(&s, "layer", "depth", place(range("layer", "depth").unwrap(), 0.4)).unwrap();
        assert!((v.as_f64().unwrap() - 0.4).abs() < 0.004 && t.ends_with("mm"), "{t}");
        assert_eq!(at(&s, "options", "smooth_iterations", 4.).unwrap().1, json!(4));
        assert_eq!(at(&s, "layer", "nothing", 4.), None);
        let mut s = open();
        s.choice.inches = Some(true);
        assert!(at(&s, "layer", "tile_size", 200.).unwrap().0.ends_with("in"));
    }
    #[test]
    fn the_boxes_in_the_middle() {
        let mut s = open();
        s.texture.small.insert("/res/a<.png".into(), "blob:1".into());
        let (_, h) = library(&s, &json!({"slot": 0}));
        sound(&h);
        assert!(h.contains(r#"x:texture:take:0:/res/a&lt;.png"#) && h.contains(r#"aria-pressed="true" title="Wood""#) && h.contains("Mine &amp; yours") && h.contains(r#"id="tx-drop-0""#) && !h.contains(r#"id="tx-drop-1""#), "{h}");
        s.info["adjust"] = json!({"slot": 0, "brightness": 0.2, "contrast": 0, "sharpness": 0, "blur": 0, "hue": 0, "has_color": false, "identity": false});
        let (_, h) = adjusting(&s);
        sound(&h);
        assert!(h.contains("no hue to shift") && h.contains("Save as copy"));
    }
    #[test]
    fn what_fits_into_the_memory() {
        // measured: 3DBenchy, painted all over, ends the engine at 1280 MB when it is made as fine as the app does it
        let (a, b, c) = (relief_that_fits(900.), relief_that_fits(1280.), relief_that_fits(4096.));
        assert!(a.0 < 5e5 && b.0 < 8.5e5 && c.0 > 3.1e6 && a.1 < b.1 && b.1 < c.1 && c.1 >= 750., "{a:?} {b:?} {c:?}");
        assert_eq!((steps(12., 4096.), steps(4e5, 1280.), steps(9e6, 900.)), (5., 0., 0.));
    }
}
