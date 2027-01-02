//! The makers: a photo, a text or a few numbers become something to print. Which there are, what can be chosen and what becomes of it is decided in the
//! engine (`src/makers`, `src/cadkit/src/maker.rs`); here it gets its look. The same words and order as in the app (`MakerPage.kt`). What a press does is
//! in `making.rs`.
use crate::{
    draw::icon,
    state::{Mode, State},
    words::{escape as esc, number},
};
use serde_json::Value;
use std::fmt::Write;

/// The maker that is open.
#[derive(Clone, Debug, Default)]
pub struct Make {
    /// what the engine said last ("make_show"), null before the first time
    pub v: Value,
    /// the picture as an address of its own (data:), and its number
    pub small: String,
    pub number: u64,
    /// what is going on, when it takes longer than a moment
    pub working: Option<String>,
}

fn t<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn on(yes: bool) -> &'static str {
    if yes { "true" } else { "false" }
}
fn takes_picture(v: &Value) -> bool {
    v["maker"]["takes_picture"] == true
}

/// "Print this".
pub fn main_action(s: &State, id: &str) -> String {
    let m = &s.make;
    format!(r#"<button class="main" id="go{id}" data-do="m-print"{}>{}<span>Print this</span></button>"#, if m.v["ready"] == true && m.working.is_none() && s.slicing.is_none() { "" } else { " disabled" }, icon("onplate"))
}
/// What a closed sheet of a phone still says.
pub fn info(s: &State) -> (String, String) {
    let v = &s.make.v;
    (esc(t(&v["maker"], "name")), size(s).unwrap_or_else(|| if takes_picture(v) && v["picture"].is_null() { "Choose a picture".into() } else { "What it is made of".into() }))
}
fn size(s: &State) -> Option<String> {
    let v = &s.make.v;
    let l: Vec<f64> = v["size"].as_array()?.iter().filter_map(Value::as_f64).collect();
    (l.len() == 3).then(|| crate::design::sizes(&v["size"], v["inches"] == true)).flatten()
}

/// The tools over the picture, and what there is to say.
pub fn over(s: &State) -> String {
    let (m, v) = (&s.make, &s.make.v);
    let b = |id: &str, does: &str, name: &str, ic: &str, extra: &str| format!(r#"<button id="m-{id}" data-do="m-{does}" title="{name}"{extra}>{}<span>{name}</span></button>"#, icon(ic));
    let mut groups = Vec::new();
    if takes_picture(v) {
        groups.push(b("choose", "choose", "Picture", "camera", ""));
        if v["picture"].is_object() { groups.push(b("left", "turn:left", "Turn left", "undo", "") + &b("right", "turn:right", "Turn right", "redo", "") + &b("mirror", "turn:mirror", "Mirror", "mirror", "")); }
    }
    groups.push(b("fit", "fit", "Fit", "fit", "") + &if v["light"].is_boolean() { b("light", "light", "Backlight", "bulb", &format!(r#" aria-pressed="{}""#, on(v["light"] == true))) } else { String::new() });
    let mut o = format!(r#"<div class="tools all designs" role="toolbar" aria-label="Tools">{}</div>"#, groups.iter().map(|g| format!("<div>{g}</div>")).collect::<String>());
    if takes_picture(v) && v["picture"].is_null() && m.working.is_none() {
        let _ = write!(o, r#"<div class="starts"><button class="drop" id="m-drop" data-do="m-choose">{}<b>{}</b><small>JPG, PNG or WebP. It stays on this device.</small></button><button class="wide" id="m-sample" data-do="m-sample">Try it with a sample picture</button></div>"#, icon("camera"), if s.phone { "Choose a picture" } else { "Choose a picture or drop it here" });
    } else if let Some(w) = m.working.clone().or_else(|| v["wrong"].is_object().then(|| crate::design::sentence(&v["wrong"]))) {
        let _ = write!(o, r#"<div class="told" id="m-told" role="status"{}><p>{}</p></div>"#, if m.working.is_some() { r#" aria-busy="true""# } else { "" }, esc(&w));
    }
    o
}

/// The picture with the part that is used, which can be dragged.
fn crop(m: &Make) -> String {
    let p = &m.v["picture"];
    if !p.is_object() { return String::new() }
    let c: Vec<f64> = p["crop"].as_array().map(|l| l.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    let [l, u, r, b] = c[..] else { return String::new() };
    let (w, h) = (p["w"].as_f64().unwrap_or(1.).max(1.), p["h"].as_f64().unwrap_or(1.).max(1.));
    format!(r#"<div class="crop" id="m-crop" style="aspect-ratio:{w}/{h};max-width:{:.0}px" role="group" aria-label="The picture, and the part of it that is used"><img src="{}" alt="" draggable="false"><i id="m-frame" style="left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%"></i></div>"#, 260. * (w / h).clamp(0.2, 8.), esc(&m.small), l * 100., u * 100., (r - l) * 100., (b - u) * 100.)
}

/// A line drawing of the maker's: SVG path data in a field of `w` x `h`.
fn drawn(d: &str, w: u32, h: u32, class: &str) -> String {
    format!(r#"<svg class="{class}" viewBox="0 0 {w} {h}" aria-hidden="true"><path d="{}"/></svg>"#, esc(d))
}

fn field(f: &Value, easy: bool) -> String {
    let (key, name, value, unit) = (esc(t(f, "key")), esc(t(f, "name")), esc(t(f, "value")), esc(t(f, "unit")));
    let note = if t(f, "note").is_empty() { String::new() } else { format!("<small>{}</small>", esc(t(f, "note"))) };
    match t(f, "kind") {
        "size" | "count" => format!(r#"<label class="line-num"><span>{name}{note}</span><span class="num"><input id="m-{key}" data-do="m-set:{key}" inputmode="{}" value="{value}" aria-label="{name}{}{unit}" autocomplete="off"><small>{unit}</small></span></label>"#, if unit == "in" { "text" } else { "decimal" }, if unit.is_empty() { "" } else { ", " }),
        "slider" => format!(r#"<label class="slide"><span>{name}<output id="m-{key}-now">{value} {unit}</output></span><input type="range" id="m-{key}" data-do="m-live:{key}" data-unit="{unit}" min="{}" max="{}" step="1" value="{value}" aria-label="{name}">{note}</label>"#, esc(t(f, "min")), esc(t(f, "max"))),
        "choice" => {
            let l: Vec<(&str, &str)> = f["options"].as_array().into_iter().flatten().filter_map(|x| Some((x[0].as_str()?, x[1].as_str()?))).collect();
            let head = if t(f, "name") == t(f, "section") { note.clone() } else { format!("<h3>{name}</h3>{note}") };
            // in Easy the choices that have a drawing show it, with their words under it
            if easy && f["drawings"].is_object() {
                return head + &format!(r#"<div class="pics" role="radiogroup" aria-label="{name}">{}</div>"#, l.iter().map(|(id, n)| format!(r#"<label><input type="radio" name="m-{key}" id="m-{key}-{0}" data-do="m-pick:{key}:{0}"{1}>{2}<span>{3}</span></label>"#, esc(id), if *id == t(f, "value") { " checked" } else { "" }, drawn(f["drawings"][*id].as_str().unwrap_or(""), 24, 24, "pic"), esc(n))).collect::<String>());
            }
            // many or long words: a list
            if l.iter().map(|x| x.1.len()).sum::<usize>() > 36 {
                return format!(r#"<label class="line-num"><span>{name}{note}</span><select id="m-{key}" data-do="m-set:{key}">{}</select></label>"#, l.iter().map(|(id, n)| format!(r#"<option value="{0}"{1}>{2}</option>"#, esc(id), if *id == t(f, "value") { " selected" } else { "" }, esc(n))).collect::<String>())
            }
            head + &crate::design::seg(&format!("m-{key}"), &name, &l, t(f, "value"), &format!("m-pick:{key}"))
        }
        "switch" => format!(r#"<label class="switch"><span><b>{name}</b>{note}</span><input type="checkbox" role="switch" id="m-{key}" data-do="m-set:{key}"{}><i></i></label>"#, if f["value"] == true { " checked" } else { "" }),
        "curve" => {
            let now = places(t(f, "value"));
            let chips: String = f["options"].as_array().into_iter().flatten().filter_map(|x| Some((x[0].as_str()?, x[1].as_str()?))).map(|(v, n)| format!(r#"<button id="m-{key}-{0}" data-do="m-pick:{key}:{1}" aria-pressed="{2}">{0}</button>"#, esc(n), esc(v), places(v) == now)).collect();
            format!(r#"<h3>{name}</h3>{note}<div class="curve" id="m-curve" data-key="{key}" data-value="{value}" role="img" aria-label="{name}">{}</div><div class="chips">{chips}</div>"#, curve(&now))
        }
        "color" => format!(r#"<label class="line-num"><span>{name}{note}</span><input type="color" id="m-{key}" data-do="m-set:{key}" value="{value}" aria-label="{name}"></label>"#),
        _ => format!(r#"<label class="typed"><span>{name}</span><input type="text" id="m-{key}" data-do="m-live:{key}" value="{value}" maxlength="{}" autocomplete="off" autocapitalize="off" spellcheck="false">{note}</label>"#, f["most"].as_u64().unwrap_or(100)),
    }
}

/// The numbers of a curve: how wide it is at each place, from the bottom up.
pub fn places(value: &str) -> Vec<f64> {
    value.split(',').filter_map(|x| x.parse().ok()).collect()
}

/// The curve as a vase seen from the side, in a square of 200: both outlines and a dot at each place.
pub fn curve(p: &[f64]) -> String {
    if p.len() < 2 { return String::new() }
    let n = p.len() - 1;
    // (the same smooth line that the vase is made with)
    let at = |t: f64| {
        let x = (t * n as f64).min(n as f64 - 1e-9);
        let (i, f) = (x as usize, x - x.floor());
        let v = |k: isize| p[k.clamp(0, n as isize) as usize];
        let (a, b, c, d) = (v(i as isize - 1), v(i as isize), v(i as isize + 1), v(i as isize + 2));
        (0.5 * (2. * b + (c - a) * f + (2. * a - 5. * b + 4. * c - d) * f * f + (3. * b - a - 3. * c + d) * f * f * f)).clamp(0.1, 1.)
    };
    let line = |way: f64| (0..=48).map(|k| { let t = f64::from(k) / 48.; format!("{:.1} {:.1}", 100. + way * at(t) * 90., 190. - t * 180.) }).collect::<Vec<_>>().join(" L");
    let dots: String = p.iter().enumerate().map(|(i, r)| format!(r#"<circle cx="{:.1}" cy="{:.1}" r="5"/>"#, 100. + r * 90., 190. - i as f64 / n as f64 * 180.)).collect();
    format!(r#"<svg viewBox="0 0 200 200" aria-hidden="true"><path class="axis" d="M100 4V196"/><path d="M{} M{} M{:.1} 190 L{:.1} 190"/>{dots}</svg>"#, line(1.), line(-1.), 100. - p[0] * 90., 100. + p[0] * 90.)
}

/// A finger at (x, y), in shares of the square: the place it is at is made as wide as that, and the ones it went past on the way.
pub fn drawn_to(p: &mut [f64], from: Option<usize>, x: f64, y: f64) -> usize {
    let n = p.len().saturating_sub(1);
    let k = (((190. - y * 200.) / 180. * n as f64).round().max(0.) as usize).min(n);
    let r = (((x * 200. - 100.).abs() / 90.).clamp(0.1, 1.) * 100.).round() / 100.;
    let was = from.unwrap_or(k);
    let old = p[was];
    for i in was.min(k)..=was.max(k) { p[i] = if was == k { r } else { old + (r - old) * (i as f64 - was as f64) / (k as f64 - was as f64) } }
    for v in p.iter_mut() { *v = (*v * 100.).round() / 100. }
    k
}

/// The panel beside the picture.
pub fn panel(s: &State) -> String {
    let (m, v) = (&s.make, &s.make.v);
    if !v["maker"].is_object() { return r#"<section class="wait" aria-busy="true"><p>One moment</p></section>"#.into() }
    let mut o = format!(r#"<header class="named"><h2 id="m-title">{}</h2><button class="quiet" id="m-close" data-do="m-close">{}<span>Close</span></button></header>"#, esc(t(&v["maker"], "name")), icon("close"));
    let picture = crop(m);
    if !picture.is_empty() { let _ = write!(o, "<section>{picture}</section>"); }
    if v["maker"]["secrets"] == true { o += r#"<section><p class="q" id="m-secrets">What you type is only in the code itself. It is not kept, and it is in no log.</p></section>"#; }
    let fields: Vec<&Value> = v["fields"].as_array().into_iter().flatten().filter(|f| s.mode() != Mode::Easy || f["more"] != true).collect();
    for l in fields.chunk_by(|a, b| a["section"] == b["section"]) {
        let _ = write!(o, "<section><h2>{}</h2>{}</section>", esc(t(l[0], "section")), l.iter().map(|f| field(f, s.mode() == Mode::Easy)).collect::<String>());
    }
    let grams = v["grams"].as_f64().map(|g| format!("about {} g", number(g, if g < 10. { 1 } else { 0 })));
    let get: Vec<String> = [size(s), grams].into_iter().flatten().collect();
    let _ = write!(o, r#"<section><h2>What you get</h2><b id="m-size">{}</b>{}</section>"#, if get.is_empty() { "Nothing yet".into() } else { esc(&get.join(", ")) }, v["notes"].as_array().into_iter().flatten().map(|n| format!(r#"<p class="q">{}</p>"#, esc(&crate::design::sentence(n)))).chain(v["sketches"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|d| drawn(d, 200, 60, "sketch"))).collect::<String>());
    if v["maker"]["design"] == true { o += r#"<section><button class="quiet" id="m-edit" data-do="m-edit">Edit in Design</button></section>"#; }
    o
}

/// What is said when it is on the plate.
pub fn said(made: &Value) -> Option<(&'static str, &'static str)> {
    if made["said"].as_array().is_some_and(|l| l.iter().any(|x| x == "no_pause")) { Some(("The color can't be changed on the way", "This printer's settings have no command for a pause. Choose two materials, or add the command in the printer's settings.")) }
    else if made["pauses"].as_u64().unwrap_or(0) > 0 { Some(("The print pauses where the color changes", "Put in the other filament there and go on.")) }
    else { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Tab;
    use serde_json::json;

    fn sample() -> State {
        let mut s = crate::state::tests::sample();
        s.tab = Tab::Make;
        s.make.v = json!({"maker": {"id": "lithophane", "name": "Lithophane", "line": "A photo", "takes_picture": true, "secrets": false}, "ready": true, "stale": false, "wrong": null, "light": true, "inches": false, "grams": 24.6, "size": [100.0, 4.0, 76.5],
            "picture": {"number": 3, "name": "a.jpg", "w": 80, "h": 60, "crop": [0.1, 0.2, 0.6, 1.0]}, "notes": [{"msg": "Print it in %1%.", "args": ["<white>"]}],
            "fields": [{"key": "bright", "name": "Brightness", "section": "Picture", "kind": "slider", "value": "-20", "unit": "%", "min": "-100", "max": "100"}, {"key": "invert", "name": "Swap light and dark", "section": "Picture", "kind": "switch", "value": true, "unit": ""},
                {"key": "shape", "name": "Shape", "section": "Shape", "kind": "choice", "value": "bent", "options": [["flat", "Flat"], ["bent", "Curved"]]}, {"key": "width", "name": "Width", "note": "The height follows", "section": "Shape", "kind": "size", "value": "100", "unit": "mm"},
                {"key": "rim_thick", "name": "Thickness of the frame", "section": "Frame", "kind": "size", "value": "4", "unit": "mm", "more": true}]});
        s.make.small = "data:image/png;base64,AAAA".into();
        s
    }

    #[test]
    fn a_maker_shows_its_fields() {
        let mut s = sample();
        s.choice.mode = "easy".into();
        let h = panel(&s);
        crate::view::tests::sound(&h);
        for x in [r#"data-do="m-live:bright" data-unit="%" min="-100" max="100" step="1" value="-20""#, r#"id="m-invert" data-do="m-set:invert" checked"#, r#"id="m-shape-bent" data-do="m-pick:shape:bent" checked"#, "The height follows", "100 × 4 × 76.5 mm, about 25 g", "Print it in &lt;white&gt;.", "left:10.00%;top:20.00%;width:50.00%;height:80.00%"] { assert!(h.contains(x), "{x}: {h}"); }
        assert!(!h.contains("Thickness of the frame"), "that is for Intermediate");
        s.choice.mode = "middle".into();
        assert!(panel(&s).contains("Thickness of the frame"));
        assert_eq!(info(&s), ("Lithophane".into(), "100 × 4 × 76.5 mm".into()));
        let o = over(&s);
        crate::view::tests::sound(&o);
        assert!(o.contains(r#"id="m-light" data-do="m-light" title="Backlight" aria-pressed="true""#) && o.contains("m-turn:mirror") && !o.contains("m-drop"));
        assert!(!main_action(&s, "").contains("disabled"));
    }

    #[test]
    fn a_curve_is_drawn_and_followed() {
        let f = json!({"key": "curve", "name": "Draw its outline", "section": "Shape", "kind": "curve", "value": "0.5,0.5,1", "options": [["0.5,0.5,1", "Cup"], ["1,1,1", "Straight"]]});
        let h = field(&f, true);
        crate::view::tests::sound(&h);
        assert!(h.contains(r#"data-do="m-pick:curve:1,1,1" aria-pressed="false">Straight"#) && h.contains(r#"aria-pressed="true">Cup"#) && h.contains(r#"cx="190.0" cy="10.0""#), "{h}");
        let mut p = places("0.5,0.5,0.5,0.5,0.5,0.5,0.5");
        // at the bottom right, then in one go to the top left
        assert_eq!(drawn_to(&mut p, None, 0.95, 0.95), 0);
        assert_eq!(drawn_to(&mut p, Some(0), 0.41, 0.05), 6);
        assert_eq!(p, [1.0, 0.87, 0.73, 0.6, 0.47, 0.33, 0.2]);
    }

    #[test]
    fn before_there_is_a_picture_and_while_it_works() {
        let mut s = sample();
        (s.make.v["picture"], s.make.v["ready"], s.make.v["size"], s.make.v["wrong"]) = (Value::Null, false.into(), Value::Null, json!({"msg": "Choose a picture first."}));
        let o = over(&s);
        crate::view::tests::sound(&o);
        assert!(o.contains("m-drop") && !o.contains("m-told") && !o.contains("m-turn") && main_action(&s, "2").contains("disabled"));
        s.make.working = Some("Reading the picture".into());
        assert!(over(&s).contains(r#"aria-busy="true"><p>Reading the picture"#));
        s.make = Make::default();
        assert!(panel(&s).contains("One moment"));
    }

    #[test]
    fn what_is_typed_into_a_code_is_text() {
        let mut s = sample();
        s.make.v["maker"]["secrets"] = true.into();
        s.make.v["fields"] = json!([{"key": "word", "name": "Password", "section": "What it says", "kind": "text", "secret": true, "most": 128, "value": "\"><img src=x>"},
            {"key": "what", "name": "Kind", "section": "What it says", "kind": "choice", "value": "wifi", "options": [["web", "Web address"], ["wifi", "Wi-Fi"], ["contact", "Contact of a person"], ["text", "Text"]]}, {"key": "light", "name": "Plate", "section": "Colors", "kind": "color", "value": "#FFFFFF"}]);
        let h = panel(&s);
        crate::view::tests::sound(&h);
        assert!(!h.contains("<img src=x>") && h.contains("It is not kept") && h.contains(r#"<select id="m-what""#) && h.contains(r#"type="color" id="m-light""#));
        assert!(said(&json!({"pauses": 1, "said": []})).unwrap().0.contains("pauses") && said(&json!({"pauses": 1, "said": ["no_pause"]})).unwrap().0.contains("can't") && said(&json!({"pauses": 0})).is_none());
    }
}
