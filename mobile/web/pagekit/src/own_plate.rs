//! A printer that is in no list: its firmware, the size and shape of its plate, its height and its nozzle. And for every printer the plate by
//! itself: another shape, a picture on it, a model of it. What comes out is a preset of the person's own.
use crate::{state::State, words::escape as esc};
use serde_json::Value;
use std::fmt::Write;

/// The pictures and models of plates lie here in the engine.
pub const FOLDER: &str = "/data/plates/";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Shape {
    #[default]
    Square,
    Round,
    /// an outline taken from a model
    Own,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Plate {
    pub shape: Shape,
    /// mm; for a round one the first is the diameter
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    /// where 0, 0 is: in the middle, or at the front left corner
    pub middle: bool,
    pub outline: Vec<[f64; 2]>,
}
impl Default for Plate {
    fn default() -> Plate { Plate { shape: Shape::Square, width: 220., depth: 220., height: 250., middle: false, outline: vec![] } }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Own {
    /// a new printer; else the plate of the one that is set
    pub new: bool,
    pub name: String,
    /// which of `bases`, and which of its nozzles
    pub base: usize,
    pub nozzle: String,
    pub plate: Plate,
    /// files of the person for the plate: (its name, where the engine finds it)
    pub picture: (String, String),
    pub model: (String, String),
    pub said: String,
}

/// The plain printers of the program, by their firmware: (brand, model, its nozzles, what it is called here).
pub fn bases(s: &State) -> Vec<(String, String, Vec<String>, String)> {
    const NAMES: [(&str, &str); 4] = [("Generic Klipper Printer", "Klipper"), ("Generic Marlin Printer", "Marlin"), ("Generic RRF Printer", "RepRapFirmware (Duet)"), ("Generic Repetier Printer", "Repetier")];
    let Some(b) = s.brands.iter().find(|b| b.id == "Custom") else { return vec![] };
    NAMES.iter().filter_map(|(model, name)| b.models.iter().find(|m| m.0 == *model).map(|m| (b.id.clone(), m.0.clone(), m.1.clone(), name.to_string()))).collect()
}

/// The name the person gave it, when the printer that is set is one of these.
pub fn name(s: &State) -> Option<&str> {
    (s.choice.brand == "Custom" && s.conf["printer"]["is_user"] == true).then(|| s.conf["printer"]["preset"].as_str().unwrap_or("")).filter(|n| !n.is_empty())
}

/// The outline as the engine writes it: "0x0,220x0,220x220,0x220". A round one has 128 corners, as in the app.
pub fn outline(p: &Plate) -> Vec<[f64; 2]> {
    let r = |v: f64| (v * 1000.).round() / 1000.;
    match p.shape {
        Shape::Square => { let (x, y) = if p.middle { (-p.width / 2., -p.depth / 2.) } else { (0., 0.) }; [[x, y], [x + p.width, y], [x + p.width, y + p.depth], [x, y + p.depth]].map(|q| q.map(r)).to_vec() }
        Shape::Round => { let (c, half) = (if p.middle { 0. } else { p.width / 2. }, p.width / 2.); (0..128).map(|i| { let a = f64::from(i) * std::f64::consts::TAU / 128.; [r(c + half * a.cos()), r(c + half * a.sin())] }).collect() }
        Shape::Own => p.outline.clone(),
    }
}
pub fn written(points: &[[f64; 2]]) -> String {
    points.iter().map(|p| format!("{}x{}", p[0], p[1])).collect::<Vec<_>>().join(",")
}
/// The other way: what the settings of a printer say.
pub fn read(area: &Value, height: f64) -> Plate {
    let t = match area { Value::String(t) => t.clone(), Value::Array(l) => l.iter().map(|p| p.as_str().map_or_else(|| format!("{}x{}", p[0], p[1]), str::to_string)).collect::<Vec<_>>().join(","), _ => String::new() };
    let pts: Vec<[f64; 2]> = t.split(',').filter_map(|p| { let (x, y) = p.trim().split_once('x')?; Some([x.parse().ok()?, y.parse().ok()?]) }).collect();
    if pts.len() < 3 { return Plate { height, ..Plate::default() } }
    let (lo, hi) = (|k: usize| pts.iter().map(|p| p[k]).fold(f64::MAX, f64::min), |k: usize| pts.iter().map(|p| p[k]).fold(f64::MIN, f64::max));
    let (w, d, c) = (hi(0) - lo(0), hi(1) - lo(1), [(hi(0) + lo(0)) / 2., (hi(1) + lo(1)) / 2.]);
    let middle = c[0].abs() < 1. && c[1].abs() < 1.;
    let p = Plate { shape: Shape::Own, width: w, depth: d, height, middle, outline: pts.clone() };
    let same = |q: &Plate| { let o = outline(q); o.len() == pts.len() && o.iter().all(|a| pts.iter().any(|b| (a[0] - b[0]).abs() < 0.05 && (a[1] - b[1]).abs() < 0.05)) };
    for shape in [Shape::Square, Shape::Round] { let q = Plate { shape, outline: vec![], ..p.clone() }; if same(&q) { return q } }
    p
}
/// What cannot be a plate.
pub fn wrong(p: &Plate) -> Option<&'static str> {
    if p.shape != Shape::Own && !((20. ..=3000.).contains(&p.width) && (p.shape == Shape::Round || (20. ..=3000.).contains(&p.depth))) { return Some("A plate measures between 20 and 3000 mm.") }
    if !(10. ..=3000.).contains(&p.height) { return Some("The height is between 10 and 3000 mm.") }
    None
}

/// The start of a print in the plain presets draws a line along the front of a plate of 250 mm. On another plate it is drawn where that one has room;
/// on a round one, or one with an outline of its own, it is left out, because there is no straight front.
pub fn start_code(code: &str, p: &Plate) -> String {
    let (x0, y0) = if p.middle { (-p.width / 2., -p.depth / 2.) } else { (0., 0.) };
    let mut out = vec![];
    for line in code.lines() {
        let plain = line.split(';').next().unwrap_or("");
        let words: Vec<&str> = plain.split_whitespace().collect();
        let axis = |w: &str| w.starts_with(['X', 'Y']) && w[1..].parse::<f64>().is_ok();
        if !words.first().is_some_and(|w| matches!(*w, "G0" | "G1")) || !words.iter().any(|w| axis(w)) { out.push(line.to_string()); continue }
        if p.shape != Shape::Square { continue }
        let new: Vec<String> = words.iter().map(|w| if !axis(w) { w.to_string() } else {
            let (v, from, room) = (w[1..].parse::<f64>().unwrap_or(0.), if w.starts_with('X') { x0 } else { y0 }, if w.starts_with('X') { p.width } else { p.depth });
            format!("{}{}", &w[..1], crate::words::number(from + v.min(room - 5.).max(0.), 2))
        }).collect();
        out.push(new.join(" "));
    }
    out.join("\n")
}

fn number(id: &str, name: &str, s: &State, mm: f64) -> String {
    format!(r#"<label class="line-num"><span>{name}</span><span class="num"><input id="own-{id}" data-do="ownp:{id}" inputmode="{}" autocomplete="off" value="{}"><small>{}</small></span></label>"#, crate::tools::keys(s), crate::tools::length(s, mm), s.unit().name())
}
fn either(name: &str, label: &str, items: &[(&str, &str, bool)]) -> String {
    format!(r#"<div class="seg" role="radiogroup" aria-label="{label}">{}</div>"#, items.iter().map(|(id, t, on)| format!(r#"<label><input type="radio" name="own-{name}" id="own-{name}-{id}" data-do="ownp:{name}:{id}"{}><span>{t}</span></label>"#, if *on { " checked" } else { "" })).collect::<String>())
}
fn file(id: &str, name: &str, kinds: &str, now: &str) -> String {
    let mut o = format!(r#"<div class="line-num"><span>{name}<small>{}</small></span><button class="wide" id="own-{id}" data-do="ownp:{id}"><span>{}</span></button>"#, if now.is_empty() { kinds.to_string() } else { esc(now) }, if now.is_empty() { "Choose" } else { "Another" });
    if !now.is_empty() { let _ = write!(o, r#"<button class="quiet square" id="own-{id}-off" data-do="ownp:{id}:off" aria-label="Take away: {name}">{}</button>"#, crate::draw::icon("trash")); }
    o + "</div>"
}

/// The box for both.
pub fn dialog(s: &State) -> (String, String) {
    let (p, own) = (&s.own_plate.plate, &s.own_plate);
    let mut o = String::from(r#"<div class="for own-plate">"#);
    let bases = bases(s);
    if own.new {
        o += r#"<p class="q">For a printer that is in no list. It begins with plain settings for its firmware, and all of them can be changed later.</p>"#;
        let _ = write!(o, r#"<label class="line">Name<input id="own-name" data-do="ownp:name" value="{}" autocomplete="off" maxlength="60" placeholder="My printer"></label>"#, esc(&own.name));
        let _ = write!(o, r#"<label class="line-num"><span>Firmware<small>The maker or its display says which</small></span><select id="own-base" data-do="ownp:base">{}</select></label>"#, bases.iter().enumerate().map(|(i, b)| format!(r#"<option value="{i}"{}>{}</option>"#, if i == own.base { " selected" } else { "" }, esc(&b.3))).collect::<String>());
        if let Some(b) = bases.get(own.base) {
            let mut l = b.2.clone();
            l.sort_by(|a, b| a.parse::<f64>().unwrap_or(0.).total_cmp(&b.parse().unwrap_or(0.)));
            let _ = write!(o, r#"<label class="line-num"><span>Nozzle{}</span><select id="own-nozzle" data-do="ownp:nozzle">{}</select></label>"#, if l.len() < 2 { "<small>The plain settings know only this one</small>" } else { "" }, l.iter().map(|n| format!(r#"<option{}>{}</option>"#, if *n == own.nozzle { " selected" } else { "" }, esc(n))).collect::<String>());
        }
        o += "<h3>Its plate</h3>";
    }
    o += &either("shape", "Shape of the plate", &[("square", "Rectangle", p.shape == Shape::Square), ("round", "Round", p.shape == Shape::Round), ("own", "Own outline", p.shape == Shape::Own)]);
    match p.shape {
        Shape::Square => { o += &number("width", "Width, left to right", s, p.width); o += &number("depth", "Depth, front to back", s, p.depth); }
        Shape::Round => o += &number("width", "Diameter", s, p.width),
        Shape::Own => { let _ = write!(o, "<p>{} \u{d7} {} {}, {} corners, taken from a model.</p>{}", crate::tools::length(s, p.width), crate::tools::length(s, p.depth), s.unit().name(), p.outline.len(), crate::extra::button("own-outline", "ownp:outline", "From another model (STL)", true)); }
    }
    o += &number("height", "Height it can print", s, p.height);
    if p.shape != Shape::Own { let _ = write!(o, r#"<p class="line">Where 0, 0 is</p>{}"#, either("zero", "Where 0, 0 is", &[("corner", "At the front left", !p.middle), ("middle", "In the middle", p.middle)])); }
    o += "<h3>How it looks</h3>";
    o += &file("picture", "Picture on the plate", "PNG or SVG", &own.picture.0);
    o += &file("model", "Shape of the plate below", "STL", &own.model.0);
    let _ = write!(o, r#"<p class="said" role="status">{}</p><button class="main" id="own-go" data-do="ownp:go"><span>{}</span></button></div>"#, esc(&own.said), if own.new { "Make this printer" } else { "Take it over" });
    (if own.new { "A printer of your own".into() } else { "The plate of this printer".into() }, o)
}
/// What the start of the print would do outside the plate, for a printer whose code is its own: that is not changed, only said.
pub fn goes_outside(code: &str, p: &Plate) -> bool {
    let (x0, y0) = if p.middle { (-p.width / 2., -p.depth / 2.) } else { (0., 0.) };
    code.lines().filter(|l| l.trim_start().starts_with(['G', 'g'])).any(|l| {
        let l = l.split(';').next().unwrap_or("");
        matches!(l.split_whitespace().next(), Some("G0" | "G1")) && l.split_whitespace().any(|w| { let v = w.get(1..).and_then(|t| t.parse::<f64>().ok()); match (w.chars().next(), v) { (Some('X'), Some(v)) => v > x0 + p.width, (Some('Y'), Some(v)) => v > y0 + p.depth, _ => false } })
    })
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub(crate) use on_page::store;
#[cfg(target_arch = "wasm32")]
pub use on_page::{act, put_back};
#[cfg(target_arch = "wasm32")]
pub(crate) use on_page as run;
#[cfg(target_arch = "wasm32")]
pub(crate) mod on_page {
    use super::*;
    use crate::{
        extra::run::{choose, forget, write},
        page::{ask, box_of, call, dialog as show, dialog_anew, keep_presets, job, later, look, lost, refresh, render, set_printer, with, with_note},
        state::{Along, Dialog},
        words::{Notice, Tone},
    };
    use js_sys::Array;
    use serde_json::json;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    /// The browser's storage of them between visits.
    use super::FOLDER;
    const BOX: &str = "oneslicer-plates";

    fn at(folder: &str, name: &str) -> JsValue { format!("./{folder}/{}", js_sys::encode_uri_component(name)).into() }
    /// Before the first picture of the plate: the files of earlier visits are there again.
    pub async fn put_back() { put_back_into(BOX, FOLDER).await }
    /// The files that lie in one of the browser's boxes, into a folder of the engine.
    pub(crate) async fn put_back_into(from: &str, folder: &str) {
        let _ = async {
            // asking for a box makes one: who has no plate of their own gets none
            let caches = js_sys::Reflect::get(&crate::page::window(), &"caches".into()).ok()?;
            if later(&caches, "has", &Array::of1(&from.into())).await? != true { return None }
            let b = box_of(from).await?;
            let keys: Array = later(&b, "keys", &Array::new()).await?.dyn_into().ok()?;
            for k in keys.iter() {
                let r: web_sys::Response = later(&b, "match", &Array::of1(&k)).await?.dyn_into().ok()?;
                let data = JsFuture::from(r.array_buffer().ok()?).await.ok()?;
                let url = js_sys::Reflect::get(&k, &"url".into()).ok()?.as_string()?;
                let name = js_sys::decode_uri_component(url.rsplit('/').next()?).ok()?.as_string()?;
                let _ = ask(vec![("type", "write".into()), ("path", format!("{folder}{name}").into()), ("data", data.clone())], Some(data)).await;
            }
            Some(())
        }.await;
    }
    async fn keep(f: &web_sys::File) -> Result<(String, String), String> {
        let name = crate::extra::run::file_name(f);
        let data = JsFuture::from(f.array_buffer()).await.map_err(|_| format!("{name} could not be read."))?;
        store(name, data).await
    }
    /// Into the engine, and into the browser's storage for the next visit: (name, path in the engine).
    pub(crate) async fn store(name: String, data: JsValue) -> Result<(String, String), String> {
        keep_in(BOX, &name, data.clone()).await;
        let path = format!("{FOLDER}{name}");
        ask(vec![("type", "write".into()), ("path", path.as_str().into()), ("data", data.clone())], Some(data)).await?;
        Ok((name, path))
    }
    pub(crate) async fn keep_in(into: &str, name: &str, data: JsValue) {
        let _ = async { let to = Array::of1(&at(if into == BOX { "plates" } else { "kept" }, name)); to.push(&web_sys::Response::new_with_opt_buffer_source(Some(data.unchecked_ref())).ok()?.into()); later(&box_of(into).await?, "put", &to).await }.await;
    }
    fn say_so(t: &str) {
        with(|a| a.s.own_plate.said = t.into());
        dialog_anew();
        render();
    }
    fn text(key: &str) -> String {
        with(|a| match &a.s.conf["printer"]["values"][key] { Value::String(t) => t.clone(), Value::Array(l) => l.first().and_then(Value::as_str).unwrap_or("").to_string(), v => v.to_string() })
    }
    fn file_of(path: &str) -> (String, String) {
        if path.starts_with(FOLDER) { (path[FOLDER.len()..].to_string(), path.to_string()) } else { Default::default() }
    }

    pub fn act(rest: &str, value: &str) {
        let (verb, rest) = rest.split_once(':').unwrap_or((rest, ""));
        with(|a| a.s.own_plate.said.clear());
        let mm = |least: f64| with(|a| crate::units::read(value, a.s.unit())).filter(|v| *v >= least);
        match verb {
            "new" => {
                with(|a| a.s.own_plate = Own { new: true, nozzle: "0.4".into(), ..Own::default() });
                show(Some(Dialog::OwnPlate));
            }
            // the same printer with another nozzle: its plate is taken along
            "another" => {
                let (picture, model, height) = (file_of(&text("bed_custom_texture")), file_of(&text("bed_custom_model")), text("printable_height").parse().unwrap_or(250.));
                with(|a| {
                    let (l, c) = (bases(&a.s), a.s.choice.clone());
                    let base = l.iter().position(|b| b.1 == c.model).unwrap_or(0);
                    let nozzle = l.get(base).and_then(|b| b.2.iter().find(|n| **n != c.nozzle).or(b.2.first())).cloned().unwrap_or_default();
                    a.s.own_plate = Own { new: true, name: format!("{} {nozzle}", c.own_printer), base, nozzle, plate: read(&a.s.conf["printer"]["values"]["printable_area"], height), picture, model, ..Own::default() };
                });
                show(Some(Dialog::OwnPlate));
            }
            "edit" => {
                let (picture, model, height) = (file_of(&text("bed_custom_texture")), file_of(&text("bed_custom_model")), text("printable_height").parse().unwrap_or(250.));
                with(|a| a.s.own_plate = Own { new: false, plate: read(&a.s.conf["printer"]["values"]["printable_area"], height), picture, model, ..Own::default() });
                show(Some(Dialog::OwnPlate));
            }
            "name" => with(|a| a.s.own_plate.name = value.trim().into()),
            "base" => { with(|a| { let l = bases(&a.s); let o = &mut a.s.own_plate; o.base = value.parse().unwrap_or(0); if let Some(b) = l.get(o.base).filter(|b| !b.2.contains(&o.nozzle)) { o.nozzle = b.2.first().cloned().unwrap_or_default(); } }); render() }
            "nozzle" => { with(|a| a.s.own_plate.nozzle = value.into()); render() }
            "shape" if rest == "own" && with(|a| a.s.own_plate.plate.outline.is_empty()) => { dialog_anew(); render(); outline_from() }
            "shape" => { with(|a| a.s.own_plate.plate.shape = match rest { "round" => Shape::Round, "own" => Shape::Own, _ => Shape::Square }); render() }
            "zero" => { with(|a| a.s.own_plate.plate.middle = rest == "middle"); render() }
            "width" | "depth" | "height" => {
                let Some(v) = mm(1.) else { return say_so("That is no length: a number, or one with its unit.") };
                with(|a| { let p = &mut a.s.own_plate.plate; *(match verb { "width" => &mut p.width, "depth" => &mut p.depth, _ => &mut p.height }) = v; });
                render()
            }
            "outline" => outline_from(),
            "picture" | "model" if rest == "off" => { with(|a| { let o = &mut a.s.own_plate; *(if verb == "picture" { &mut o.picture } else { &mut o.model }) = Default::default(); }); render() }
            "picture" | "model" => {
                let picture = verb == "picture";
                choose(if picture { ".png,.svg" } else { ".stl" }, false, "", move |l| async move {
                    let (f, ends) = (&l[0], l[0].name().to_lowercase());
                    if !(if picture { ends.ends_with(".png") || ends.ends_with(".svg") } else { ends.ends_with(".stl") }) { say_so(if picture { "A picture for the plate is a PNG or SVG file." } else { "The shape of the plate is an STL file." }); return Ok(()) }
                    if f.size() > 20e6 { say_so("This file is larger than 20 MB, too much for a plate."); return Ok(()) }
                    let kept = keep(f).await?;
                    with(|a| { let o = &mut a.s.own_plate; *(if picture { &mut o.picture } else { &mut o.model }) = kept; });
                    render();
                    Ok(())
                });
            }
            "go" => go(),
            _ => {}
        }
    }
    fn outline_from() {
        choose(".stl", false, "", |l| async move {
            let path = write(&l[0], "outline/").await?;
            let r = call("bedshape.load_stl", json!({"path": path, "name": l[0].name()})).await;
            forget(&path).await;
            match r {
                Ok(pts) => {
                    let mut p = read(&pts, with(|a| a.s.own_plate.plate.height));
                    p.outline = if p.outline.is_empty() { super::outline(&p) } else { p.outline };
                    p.shape = Shape::Own;
                    with(|a| a.s.own_plate.plate = p);
                    render();
                }
                Err(e) => say_so(&e),
            }
            Ok(())
        });
    }
    fn go() {
        let own = with(|a| a.s.own_plate.clone());
        if let Some(t) = wrong(&own.plate) { return say_so(t) }
        if own.new && own.name.is_empty() { return say_so("It needs a name.") }
        if with(|a| a.s.phase == crate::state::Phase::Starting) { return say_so("The slicing engine is still on its way. Press once more in a moment.") }
        // what was changed and not saved would go with the printer that is set now
        if own.new && lost(&["printer", "filament", "print"], "ownp:go", "") { return }
        let base = with(|a| bases(&a.s).get(own.base).cloned());
        job(if own.new { "Making the printer" } else { "Changing the plate" }, async move {
            if own.new {
                let said = call("presets.validate_name", json!({"type": "printer", "name": own.name})).await?;
                if said["level"] == "error" { show(Some(Dialog::OwnPlate)); say_so(said["info"].as_str().unwrap_or("This name cannot be used.")); return Ok(()) }
            }
            show(None);
            if let Some((brand, model, _, _)) = base.filter(|_| own.new) { set_printer(brand, model, own.nozzle.clone(), None, Along::Nozzle).await?; }
            let mut l = vec![("printable_area", json!(written(&super::outline(&own.plate)))), ("printable_height", json!(own.plate.height.to_string())), ("bed_custom_texture", json!(own.picture.1)), ("bed_custom_model", json!(own.model.1))];
            let code = text("machine_start_gcode");
            if own.new { l.push(("machine_start_gcode", json!(start_code(&code, &own.plate)))); }
            for (k, v) in l { call("config.set", json!({"type": "printer", "key": k, "value": v})).await?; }
            let mut kept = true;
            if own.new { call("presets.save", json!({"type": "printer", "name": own.name})).await?; kept = keep_presets().await?; }
            refresh().await?;
            look(json!({"do": "zoom_to", "name": "plate"}));
            if own.new {
                with_note(Notice::new(Tone::Info, &format!("{} is ready", own.name), if kept { "It is kept in this browser under \u{201c}My presets\u{201d}. Before the first print look at its start code: Pro, Printer, Machine G-code." } else { "This browser does not let the page keep it: save it as a file under \u{201c}My presets\u{201d}." }, &[("own-presets", "My presets")]));
            } else if goes_outside(&code, &own.plate) {
                with_note(Notice::new(Tone::Warn, "The start code goes beyond this plate", "The code this printer begins with moves to places outside the new plate. Change it before you print: Pro, Printer, Machine G-code.", &[]));
            }
            Ok(())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::{Brand, tests::sample}, view::tests::sound};
    use serde_json::json;

    fn plate(shape: Shape, width: f64, depth: f64, middle: bool) -> Plate { Plate { shape, width, depth, middle, ..Plate::default() } }

    #[test]
    fn an_outline_there_and_back() {
        assert_eq!(written(&outline(&plate(Shape::Square, 180., 200.5, false))), "0x0,180x0,180x200.5,0x200.5");
        assert_eq!(written(&outline(&plate(Shape::Square, 180., 200., true))), "-90x-100,90x-100,90x100,-90x100");
        for p in [plate(Shape::Square, 180., 200.5, false), plate(Shape::Square, 256., 256., true), plate(Shape::Round, 200., 200., true), plate(Shape::Round, 260., 260., false)] {
            let q = read(&json!(written(&outline(&p))), 250.);
            assert_eq!((q.shape, q.middle), (p.shape, p.middle), "{p:?}");
            assert!((q.width - p.width).abs() < 0.1 && (q.depth - p.depth).abs() < 0.1);
        }
        // from the engine as a list; an outline of its own; nothing to read
        assert_eq!(read(&json!(["0x0", "250x0", "250x250", "0x250"]), 200.), Plate { width: 250., depth: 250., height: 200., ..Plate::default() });
        let own = read(&json!([[0, 0], [100, 0], [120, 50], [0, 100]]), 200.);
        assert_eq!((own.shape, own.outline.len(), own.width, own.depth), (Shape::Own, 4, 120., 100.));
        assert_eq!(read(&json!(""), 99.).height, 99.);
        assert!(wrong(&plate(Shape::Square, 5., 100., false)).is_some() && wrong(&plate(Shape::Round, 100., 0., true)).is_none() && wrong(&Plate { height: 0., ..Plate::default() }).is_some());
    }

    #[test]
    fn the_first_line_stays_on_the_plate() {
        let code = "G28 ; home all\nG1 Y1.0 Z0.3 F1000 ; move print head up\nM190 S60\nG1 X205.0 E19 F1000\nG1 X5.0 E19 F1000\nG92 E0.0";
        assert_eq!(start_code(code, &plate(Shape::Square, 120., 120., false)), "G28 ; home all\nG1 Y1 Z0.3 F1000\nM190 S60\nG1 X115 E19 F1000\nG1 X5 E19 F1000\nG92 E0.0");
        assert_eq!(start_code("G1 X205.0 Y1", &plate(Shape::Square, 200., 200., true)), "G1 X95 Y-99");
        assert_eq!(start_code(code, &plate(Shape::Round, 200., 200., true)), "G28 ; home all\nM190 S60\nG92 E0.0");
        assert!(goes_outside(code, &plate(Shape::Square, 120., 120., false)) && !goes_outside(code, &plate(Shape::Square, 220., 220., false)) && !goes_outside("PRINT_START X=900\n; G1 X900", &Plate::default()));
    }

    #[test]
    fn both_boxes_are_sound() {
        let mut s = sample();
        s.brands.push(Brand { id: "Custom".into(), name: "Custom Printer".into(), models: vec![("Generic Klipper Printer".into(), vec!["0.4".into(), "0.2".into()]), ("Generic Marlin Printer".into(), vec!["0.4".into()])], ..Default::default() });
        assert_eq!(bases(&s).iter().map(|b| b.3.as_str()).collect::<Vec<_>>(), ["Klipper", "Marlin"]);
        for (new, shape) in [(true, Shape::Square), (true, Shape::Round), (false, Shape::Own), (false, Shape::Square)] {
            s.own_plate = Own { new, name: "a<b".into(), nozzle: "0.4".into(), plate: Plate { shape, outline: vec![[0., 0.]; 5], ..Plate::default() }, picture: ("x<y.png".into(), "/p".into()), ..Own::default() };
            let (_, o) = dialog(&s);
            sound(&o);
            assert!(!o.contains("a<b") && !o.contains("x<y") && o.contains("own-go") && o.contains("own-base") == new);
        }
    }
}
