//! The examples on the Models page: the shelf of useful objects, and the guided examples with their card. What there is, what a step needs and
//! what gives everything back is decided in `examples` (the engine's src/examples), the same for the app; here it gets its look and its place.
use crate::{
    draw::icon,
    examples,
    models::Browser,
    state::{Mode, State, Tab},
    words::escape as esc,
};
use serde_json::{Map, Value, json};

/// What the Models page knows about the examples.
#[derive(Clone, Debug, Default)]
pub struct Shelf {
    /// how many objects there are; they themselves are fetched when the shelf is opened
    pub count: usize,
    /// what is unfolded: nothing, until it is pressed
    pub objects: bool,
    pub guides: bool,
    /// the list of objects, their pictures and models; null before it was fetched
    pub entries: Value,
    pub failed: bool,
    pub group: String,
    pub search: String,
    /// the engine's list of makers, for the ones of one's own
    pub own: Value,
    /// "Make this a maker": what of the open design could stay open, while that is asked
    pub candidates: Value,
    /// where the pictures and models lie
    pub base: String,
}

/// The guided example that runs. The step after the last one is the word at the end.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Guide {
    pub id: String,
    pub step: usize,
    /// what "leave" needs, and how things were when this step began
    pub keep: Value,
    pub start: Value,
    /// it was closed: is everything to be put back?
    pub closing: bool,
}

fn ask(q: Value) -> Value {
    serde_json::from_str(&examples::ask(&q.to_string())).unwrap_or_default()
}
/// Guides that need what the page does not have: none.
const NOT_HERE: [&str; 0] = [];
/// The guided examples, and the settings they touch.
pub fn all() -> (Vec<Value>, Vec<String>) {
    let l = ask(json!({"op": "list"}));
    let whole = l["examples"].as_array().cloned().unwrap_or_default();
    let here = |e: &Value| !NOT_HERE.iter().any(|n| e["id"] == *n);
    // the one after this, passing over what is not here
    let follows = |e: &Value| { let mut id = e["next"].clone(); for _ in 0..whole.len() { match whole.iter().find(|x| x["id"] == id) { Some(x) if !here(x) => id = x["next"].clone(), _ => break } } id };
    (whole.iter().filter(|e| here(e)).map(|e| { let mut x = e.clone(); x["next"] = follows(e); x }).collect(), l["keys"].as_array().into_iter().flatten().filter_map(|k| k.as_str().map(str::to_string)).collect())
}
pub fn one(id: &str) -> Option<Value> {
    all().0.into_iter().find(|e| e["id"] == id)
}
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

// ---- what the crate is asked --------------------------------------------------------------------------------------------------------------

/// The settings an example may touch, as they are now.
pub fn settings(s: &State) -> Value {
    let read = |k: &String| { let v = &s.conf["print"]["values"][k.as_str()]; s.values[k.as_str()]["v"].as_str().or(v.as_str()).or(v[0].as_str()).map(|v| (k.clone(), json!(v))) };
    Value::Object(all().1.iter().filter_map(read).collect::<Map<_, _>>())
}
/// How things are, for the question whether a step is done.
pub fn now(s: &State) -> Value {
    let height = s.check["parts"].as_array().into_iter().flatten().filter_map(|p| p["height"].as_f64()).fold(0., f64::max);
    let outside = s.parts().iter().filter(|p| s.here(p) || s.nowhere(p)).any(|p| p["instances"].as_array().is_some_and(|l| l.iter().any(|i| i["outside"] == true)));
    let varied = s.parts().iter().filter(|p| s.here(p)).any(|p| p["variable_layer_height"] == true);
    json!({"outside": outside, "varied": varied, "changes": crate::changes::here(s).len(), "sliced": s.sliced(), "slices": s.slices, "saves": s.saves, "height": height, "parts": s.parts().iter().filter(|p| s.here(p) || s.nowhere(p)).count(), "settings": settings(s),
        "designing": s.tab == Tab::Design && s.design.v["empty"] == false})
}
pub fn open(s: &State, id: &str, file: &str, guided: bool) -> Value {
    ask(json!({"op": "open", "id": id, "file": file, "guided": guided, "plates": s.plates(), "plate": s.plate(), "objects": s.parts(), "settings": settings(s)}))
}
pub fn done(s: &State, g: &Guide) -> bool {
    ask(json!({"op": "check", "id": g.id, "step": g.step, "start": g.start, "now": now(s)}))["done"] == true
}
/// The commands that give back what was there: only what the example brought goes.
pub fn leave(s: &State, keep: &Value) -> Vec<(String, Value)> {
    ask(json!({"op": "leave", "keep": keep, "plates": s.plates(), "objects": s.parts(), "settings": settings(s)}))["commands"].as_array().into_iter().flatten().filter_map(|c| Some((c[0].as_str()?.to_string(), c[1].clone()))).collect()
}

/// A part that is longer than the plate reaches over the one before it, and the engine counts it there. So it is moved until it only reaches over
/// the free side of its own: which part, and how far in mm.
pub fn aside(s: &State) -> Option<(usize, f64)> {
    let parts = s.parts();
    let (i, p) = parts.iter().enumerate().next_back()?;
    if s.here(p) || s.plate() == 0 { return None }
    let left = s.check["origin"][0].as_f64()? + s.check["bed"][0].as_f64()?;
    let now = p["instances"][0]["offset"][0].as_f64()? - p["size"][0].as_f64()? / 2.;
    Some((i, left - 10. - now))
}

// ---- the shelf ----------------------------------------------------------------------------------------------------------------------------

pub(crate) fn shown(s: &State) -> Value {
    ask(json!({"op": "shelf", "entries": s.shelf.entries, "group": s.shelf.group, "search": s.shelf.search, "own": s.shelf.own, "favorites": s.choice.favorites, "recent": s.choice.recent}))
}
/// The object with this id, and its file.
pub fn object(s: &State, id: &str) -> Option<(Value, String)> {
    let e = s.shelf.entries.as_array()?.iter().find(|e| e["id"] == id)?;
    Some((e.clone(), e["model"].as_str()?.to_string()))
}

fn fold(id: &str, name: &str, line: &str, ic: &str, open: bool) -> String {
    format!(r#"<button class="fold" id="fold-{id}" data-do="fold:{id}" aria-expanded="{open}" aria-controls="{id}">{}<span><b>{name}</b><small>{line}</small></span>{}</button>"#, icon(ic), icon(if open { "up" } else { "down" }))
}
fn picture(s: &State, file: &str) -> String {
    if file.is_empty() { format!(r#"<span class="none">{}</span>"#, icon("layers")) } else { format!(r#"<img src="{}{}" alt="" loading="lazy" decoding="async" width="320" height="240">"#, if file.starts_with("data:") { String::new() } else { esc(&s.shelf.base) }, esc(file)) }
}

pub fn section(s: &State) -> String {
    let x = &s.shelf;
    let mut o = String::from(r#"<section class="examples" aria-labelledby="h-examples"><h2 id="h-examples">Examples</h2><div class="folds">"#);
    if x.count > 0 { o += &fold("objects", "Useful objects", &format!("{} things to print, or made from your photo or text", x.count), "box", x.objects); }
    let (guides, _) = all();
    let learned = guides.iter().filter(|g| s.choice.learned.iter().any(|d| g["id"] == d.as_str())).count();
    o += &fold("guides", "Learn", &if learned > 0 { format!("{} guided examples, {learned} done", guides.len()) } else { format!("{} guided examples of a few minutes", guides.len()) }, "learn", x.guides);
    o += &fold("calib", "Calibration", "9 test prints that find the right values", "gauge", s.calib.open).replace("data-do=\"fold:calib\"", "data-do=\"calib:fold\"");
    o += "</div>";
    if s.calib.open { o += &crate::calib::list(s); }
    if x.count > 0 && x.objects { o += &format!(r#"<div id="objects">{}</div>"#, objects(s)); }
    if x.guides {
        o += r#"<div id="guides"><p class="q">An example comes onto a plate of its own, and a card leads through it step by step. When you leave, your plate and your settings are as they were.</p><ul class="shelf">"#;
        for g in &guides {
            let id = text(g, "id");
            let done = s.choice.learned.iter().any(|d| d == id);
            o += &format!(r#"<li>{}<b>{}</b><p>{}</p><small>{} minutes{}</small><div class="acts"><button class="wide" id="learn-{id}" data-do="learn:{id}" aria-label="Start {1}">Start</button><button class="quiet" id="plain-{id}" data-do="learn-plain:{id}" aria-label="{1}: only the part, without the guide">Only the part</button></div></li>"#,
                picture(s, &format!("examples/{id}.png")), esc(text(g, "name")), esc(text(g, "line")), g["minutes"], if done { ", done" } else { "" });
        }
        o += "</ul></div>";
    }
    o + "</section>"
}

/// The search and the groups stay where they are while something is typed; `hits` alone changes.
fn objects(s: &State) -> String {
    let x = &s.shelf;
    if x.failed { return r#"<p class="q" role="alert">The list could not be fetched. Is there a network?</p><button class="wide" id="objects-again" data-do="objects-again">Try again</button>"#.into() }
    if x.entries.is_null() { return r#"<p class="q" aria-busy="true">Fetching the list</p>"#.into() }
    let l = shown(s);
    let group = |id: &str, name: &str, n: &Value| format!(r#"<button class="chip" id="shelf-{}" data-do="shelf:{id}" aria-pressed="{}">{}<b>{n}</b></button>"#, if id.is_empty() { "all" } else { id }, x.group == id, esc(name));
    let mine = if x.group != "maker" { String::new() } else {
        format!(r#"<div class="chips"><button class="chip" id="own-ask" data-do="own-ask">Make this a maker</button><button class="chip" id="own-add" data-do="own-add">Add a maker file</button></div>{}"#, own_maker(&x.candidates, s.unit()))
    };
    format!(r#"<div class="seek"><label class="find">{}<input type="search" id="shelf-search" data-do="shelf-search" value="{}" placeholder="Hook, box, clip" aria-label="Search the useful objects" autocomplete="off" enterkeyhint="search"></label></div><div class="chips" role="group" aria-label="Groups">{}{}<button class="chip" id="shelf-surprise" data-do="surprise">Surprise me</button></div>{mine}<div id="shelf-hits">{}</div>"#,
        icon("search"), esc(&x.search), group("", "All", &l["all"]), l["groups"].as_array().into_iter().flatten().map(|g| group(text(g, "id"), text(g, "name"), &g["count"])).collect::<String>(), hits(s))
}

/// "Make this a maker": which sizes and texts of the open design stay open, what they are called and how far they go.
fn own_maker(candidates: &Value, unit: crate::units::Unit) -> String {
    let Some(l) = candidates.as_array() else { return String::new() };
    let rows: String = l.iter().map(|q| {
        let key = esc(text(q, "key"));
        // lengths are shown and typed in the unit that is set
        let size = q["kind"] == "size";
        let shown = |k: &str| q[k].as_f64().map_or_else(String::new, |v| if size { crate::units::short(v, unit, 2).trim_end_matches(" mm").trim_end_matches(" in").to_string() } else { v.to_string() });
        let value = match q["value"].as_f64() { Some(v) if size => crate::units::short(v, unit, 2), Some(v) => v.to_string(), None => text(q, "value").to_string() };
        let limits = if q["kind"] == "text" { String::new() } else { format!(r#"<label class="line-num"><span>Smallest</span><input id="own-min-{key}" inputmode="decimal" value="{}"></label><label class="line-num"><span>Largest</span><input id="own-max-{key}" inputmode="decimal" value="{}"></label>"#, esc(&shown("min")), esc(&shown("max"))) };
        format!(r#"<li><label class="switch"><span><b>{}</b><small>{}</small></span><input type="checkbox" role="switch" id="own-open-{key}"><i></i></label><div class="limits"><label class="typed"><span>Called</span><input type="text" id="own-label-{key}" value="{}" maxlength="40"></label>{limits}</div></li>"#, esc(text(q, "label")), esc(&value), esc(text(q, "label")))
    }).collect();
    format!(r#"<div class="own-maker"><h3>What may be changed in your maker?</h3><label class="typed"><span>Name of the maker</span><input type="text" id="own-name" maxlength="40" autocomplete="off"></label><ul>{rows}</ul><div class="acts"><button class="wide" id="own-save" data-do="own-save">Save the maker</button><button class="quiet" id="own-cancel" data-do="own-cancel">Cancel</button></div></div>"#)
}

/// The links below a card: mark it, and for one's own maker share or remove it.
fn marks_of(s: &State, e: &Value) -> String {
    let id = esc(text(e, "id"));
    let on = s.choice.favorites.iter().any(|f| f == text(e, "id"));
    let own = if e["own"] == true { format!(r#"<button class="cardlink" id="own-share-{id}" data-do="own-share:{id}">Share</button><button class="cardlink" id="own-remove-{id}" data-do="own-remove:{id}">Remove</button>"#) } else { String::new() };
    format!(r#"<div class="cardlinks"><button class="cardlink" id="fav-{id}" data-do="fav:{id}" aria-pressed="{on}">{}</button>{own}</div>"#, if on { "Remove from favorites" } else { "Add to favorites" })
}

/// A maker begins with a question, so its card has one button.
fn maker_card(s: &State, e: &Value) -> String {
    format!(r#"<li>{}<b>{}</b><p>{}</p>{4}<div class="acts"><button class="wide" id="make-{3}" data-do="m-open:{3}" aria-label="Make it: {1}">Make it</button></div></li>"#, picture(s, text(e, "picture")), esc(text(e, "name")), esc(text(e, "line")), esc(text(e, "id")), marks_of(s, e))
}
pub fn hits(s: &State) -> String {
    let l = shown(s);
    let found = l["objects"].as_array().cloned().unwrap_or_default();
    if found.is_empty() { return r#"<p class="q" role="status">Nothing like that here. The sites below have millions of models.</p>"#.into() }
    let mut o = String::from(r#"<ul class="shelf">"#);
    for e in &found {
        if e["maker"] == true { o += &maker_card(s, e); continue }
        let id = text(e, "id");
        let open = crate::sizes::any(e) && s.sizes.open == id;
        let sizes = if crate::sizes::any(e) { format!(r#"<button class="quiet square" id="get-sizes-{id}" data-do="sizes:open:{id}" aria-expanded="{open}" aria-label="Other sizes: {}" title="Other sizes">{}</button>"#, esc(text(e, "name")), icon("ruler")) } else { String::new() };
        let change = if e["design"].is_string() { format!(r#"<button class="quiet" id="get-change-{id}" data-do="d-object:{id}" aria-label="Change it: {}">Change it</button>"#, esc(text(e, "name"))) } else { String::new() };
        let links = marks_of(s, e);
        o += &format!(r#"<li{}>{}<b>{}</b><p>{}</p><small>{}</small>{}{links}<div class="acts"><button class="wide" id="get-print-{id}" data-do="get:print:{id}" aria-label="Print it: {2}">Print it</button>{change}{sizes}<button class="quiet square" id="get-plate-{id}" data-do="get:plate:{id}" aria-label="Put on the plate: {2}" title="Put on the plate">{}</button></div></li>"#,
            if open { r#" class="open""# } else { "" }, picture(s, text(e, "picture")), esc(text(e, "name")), esc(text(e, "line")), if e["size"].as_array().is_some_and(|l| l.len() == 3) { s.size(&e["size"], 1.) } else { String::new() }, if open { crate::sizes::fields(s, e) } else { String::new() }, icon("onplate"));
    }
    o + "</ul>"
}

// ---- the card of the guide ------------------------------------------------------------------------------------------------------------------

/// Title and text of a step as they are right here: with a mouse, and with this printer.
fn said(s: &State, id: &str, step: &Value) -> (String, String) {
    let (title, words) = (text(step, "title").to_string(), text(step, "text").to_string());
    match (text(step, "target"), id) {
        ("", "first_print") if !matches!(s.browser, Browser::Android | Browser::Apple) => (title, "Drag to look around it. The wheel zooms, and with the right button the view moves.".into()),
        ("export", _) => (title, if s.bambu() { "Save it to the microSD card and choose it on the printer, or print it over your network. Nothing starts by itself." } else { "Save it to the card or stick of your printer, or print it over your network. Nothing starts by itself." }.into()),
        // where things are here
        ("hold", _) => (title, "In Intermediate, under Plate, choose a brim around the outside. It holds small and tall parts.".into()),
        ("mode", _) => (title, "In Intermediate, under Special, switch Vase on. Accept what it changes.".into()),
        (t, "change") if t.starts_with("change:") => (title, "Open Useful objects on the Models page, and press Change it on Shelf bracket.".into()),
        ("", "change") => (title, "Change a size in the panel, and the whole part follows. The lessons of the design tool go further: press New part to see them.".into()),
        ("tool:orient", _) => (title, "Press Lay flat. Flat on the plate they print quickly and stand firm.".into()),
        ("layers", _) => (title, "Drag the top handle of the layer ruler down until only the letters are left. Press the plus beside it and choose Pause here, or another filament.".into()),
        ("tool:heights", _) => (title, "In Intermediate, choose Layers and press Fit the layers to the shape.".into()),
        ("tool:cut", _) => (title, "In Intermediate, choose Cut, add pins if you like, and keep both halves.".into()),
        _ => (title, words),
    }
}

/// A setting in Pro: its row, else the page it is on, else the tab of the print settings.
fn pro_row(s: &State, key: &str) -> Vec<String> {
    let rows = s.rows("print");
    let at = rows.iter().position(|r| r.key == key);
    let mut l: Vec<String> = at.map(|i| format!("#raw-print-{i}")).into_iter().collect();
    if let Some(i) = at { l.push(format!("#page-{}", rows[i].page.to_lowercase().replace(' ', "-"))); }
    // another kind of settings is shown: its page of the same name is not the one that is meant
    if crate::panel::tab(s) != "print" { l.clear(); }
    l.push("#kind-print".into());
    l
}
/// Where the control of a step is, the best place first: the page marks the first one that can be seen. What lies behind another tab, group or page
/// is reached through that.
pub fn marks(s: &State) -> Vec<String> {
    let Some(g) = &s.guide else { return vec![] };
    if g.closing || s.slicing.is_some() || s.dialog.is_some() { return vec![] }
    let Some(e) = one(&g.id) else { return vec![] };
    let target = text(&e["steps"][g.step], "target");
    let tab = |t: &str| vec![format!("#tab-{t}"), format!("#foot-{t}")];
    let setting = |easy: &str, key: &str, group: &str| -> Vec<String> {
        if s.tab != Tab::Prepare { return tab("prepare") }
        match s.mode() {
            Mode::Easy => vec![easy.into()],
            Mode::Middle => vec![format!("#set-{key}"), format!("#group-{group}")],
            Mode::Pro => pro_row(s, key),
        }
    };
    match target {
        "slice" => vec!["#go[data-do=slice]".into(), "#go2[data-do=slice]".into()],
        "export" => if s.sliced() { vec!["#go[data-do=save]".into(), "#go2[data-do=save]".into()] } else { vec!["#go".into(), "#go2".into()] },
        "layers" if s.tab == Tab::Preview => vec!["#at-layer".into(), "#scale".into()],
        "preview" | "layers" => if s.tab == Tab::Preview { vec!["#scale".into()] } else { tab("preview") },
        "supports" => setting(".switch:has(#supports)", "enable_support", "supports"),
        "strength" => setting(".card:has(#strength-strong)", "wall_loops", "walls"),
        "mode" => if s.mode() == Mode::Easy && s.tab == Tab::Prepare { vec!["#mode-now".into(), ".modes label:has(#mode-middle)".into()] } else { setting("", "spiral_mode", "special") },
        "tool:cut" => if s.tab != Tab::Prepare { tab("prepare") } else if s.mode() == Mode::Easy { vec!["#mode-now".into(), ".modes label:has(#mode-middle)".into()] } else { vec!["#cut-go".into(), "#tool-cut".into()] },
        "tool:heights" => if s.tab != Tab::Prepare { tab("prepare") } else if s.mode() == Mode::Easy { vec!["#mode-now".into(), ".modes label:has(#mode-middle)".into()] } else { vec!["#heights-fit".into(), "#tool-variable".into()] },
        "arrange" => if s.tab != Tab::Prepare { tab("prepare") } else { vec!["#tool-arrange".into()] },
        "material" => if s.tab != Tab::Prepare { tab("prepare") } else { vec!["#mat-0".into()] },
        "hold" => if s.mode() == Mode::Easy && s.tab == Tab::Prepare { vec!["#mode-now".into(), ".modes label:has(#mode-middle)".into()] } else { setting("", "brim_type", "plate") },
        // the way is the button in the note about it
        "" if e["steps"][g.step]["waits"] == true => if s.tab != Tab::Prepare { tab("prepare") } else { vec![".note [data-do=arrange]".into(), "#tool-arrange".into()] },
        t if t.starts_with("change:") => if s.tab != Tab::Models { tab("models") } else if !s.shelf.objects { vec!["#fold-objects".into()] } else { vec![format!("#get-change-{}", &t[7..])] },
        "tool:layflat" | "tool:orient" => if s.tab != Tab::Prepare { tab("prepare") } else { vec!["#tool-laydown".into()] },
        _ => vec![],
    }
}

pub fn card(s: &State) -> String {
    let Some(g) = &s.guide else { return crate::calib::card(s) };
    let Some(e) = one(&g.id) else { return String::new() };
    let steps = e["steps"].as_array().cloned().unwrap_or_default();
    let name = esc(text(&e, "name"));
    let frame = |at: &str, title: &str, words: &str, acts: &str, close: bool| format!(r#"<p class="at"><b>{name}</b><small>{at}</small></p><div class="said"><h2>{}</h2><p>{}</p></div><div class="acts">{acts}</div>{}"#, esc(title), esc(words),
        if close { format!(r#"<button class="quiet square" id="guide-close" data-do="guide:close" aria-label="Leave this example">{}</button>"#, icon("close")) } else { String::new() });
    if g.closing {
        return frame("Leave", "Leave this example?", "Its part goes, and your plate and settings are as they were before.", r#"<button class="wide" id="guide-leave" data-do="guide:leave">Leave</button><button class="wide" id="guide-keep" data-do="guide:keep">Keep the part</button><button class="quiet" id="guide-stay" data-do="guide:stay">Go on</button>"#, false)
    }
    let Some(step) = steps.get(g.step) else {
        let next = one(text(&e, "next")).filter(|n| n["id"] != g.id.as_str());
        let next = next.map_or(String::new(), |n| format!(r#"<button class="wide" id="guide-go" data-do="learn:{}">Next: {}</button>"#, esc(text(&n, "id")), esc(text(&n, "name"))));
        return frame("Done", "That was it", text(&e, "learned"), &format!(r#"{next}<button class="wide" id="guide-leave" data-do="guide:leave">Clear up and close</button><button class="quiet" id="guide-keep" data-do="guide:keep">Keep the part</button>"#), false)
    };
    let (title, words) = said(s, &g.id, step);
    let back = format!(r#"<button class="quiet" id="guide-back" data-do="guide:back"{}>Back</button>"#, if g.step == 0 { " disabled" } else { "" });
    // a step that waits for something goes on by itself when it is done; nobody has to do it
    let next = if step["waits"] == true { r#"<button class="quiet" id="guide-next" data-do="guide:next">Skip</button>"# } else { r#"<button class="wide" id="guide-next" data-do="guide:next">Next</button>"# };
    frame(&format!("{} of {}", g.step + 1, steps.len()), &title, &words, &format!("{back}{next}"), true)
}
/// The same for a screen reader.
pub fn spoken(s: &State) -> String {
    let Some((g, e)) = s.guide.as_ref().and_then(|g| Some((g, one(&g.id)?))) else { return String::new() };
    match e["steps"].get(g.step) { Some(step) => { let (t, w) = said(s, &g.id, step); format!("Step {}: {t}. {w}", g.step + 1) } None => format!("Done. {}", text(&e, "learned")) }
}

/// While a guide runs its own words count: hints about the plate that say the same wait. What is really wrong is said all the same.
pub fn holds_back(s: &State) -> bool {
    s.guide.as_ref().is_some_and(|g| !g.closing && one(&g.id).is_some_and(|e| !e["steps"][g.step].is_null()))
}

/// The line under the empty plate, until an example was opened or the line closed.
pub fn invitation(s: &State) -> String {
    if s.choice.invited || s.guide.is_some() { return String::new() }
    format!(r#"<p class="invite"><button class="quiet" id="invite" data-do="invite">New here? Try an example</button><button class="quiet square" id="invite-no" data-do="invite-no" aria-label="Do not show this again">{}</button></p>"#, icon("close"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;
    use crate::view::tests::sound;

    fn shelf() -> State {
        let mut s = sample();
        s.tab = Tab::Models;
        s.shelf.count = 2;
        s.shelf.entries = json!([
            {"id": "hook", "group": "home", "name": "Hook <b>", "line": "Holds a coat", "words": ["hanger"], "model": "objects/hook/model.stl", "picture": "objects/hook/picture.png", "size": [20.0, 12.34, 60.0]},
            {"id": "clip", "group": "desk", "name": "Clip", "line": "Holds a cable", "model": "objects/clip/model.stl", "size": [3.5, 9.0, 8.0]}]);
        s
    }

    #[test]
    fn folded_until_it_is_pressed() {
        let mut s = shelf();
        let h = section(&s);
        sound(&h);
        assert!(!h.contains("<img") && !h.contains("learn:") && h.matches("aria-expanded=\"false\"").count() == 3, "{h}");
        s.shelf.objects = true;
        s.shelf.guides = true;
        s.shelf.base = "v-1/".into();
        let h = section(&s);
        sound(&h);
        assert!(h.contains("src=\"v-1/objects/hook/picture.png\"") && h.contains("Hook &lt;b&gt;") && h.contains("20 \u{d7} 12.3 \u{d7} 60 mm") && h.contains("get:print:hook"));
        for e in all().0 { assert!(h.contains(&format!("data-do=\"learn:{}\"", e["id"].as_str().unwrap())) && !e["steps"].as_array().unwrap().is_empty()); }
        // no objects in this page: no shelf
        s.shelf.count = 0;
        assert!(!section(&s).contains("Useful objects"));
    }

    #[test]
    fn found_by_word_and_group() {
        let mut s = shelf();
        s.shelf.search = "HANGER".into();
        assert!(hits(&s).contains("Hook") && !hits(&s).contains("Clip"));
        s.shelf.search.clear();
        s.shelf.group = "desk".into();
        assert!(!hits(&s).contains("Hook") && hits(&s).contains("3.5 \u{d7} 9 \u{d7} 8 mm"));
        assert_eq!(object(&s, "clip").unwrap().1, "objects/clip/model.stl");
        s.shelf.search = "nothing of that kind".into();
        assert!(hits(&s).contains("Nothing like that here"));
        assert!(object(&s, "../x").is_none() && object(&sample(), "clip").is_none());
    }

    #[test]
    fn only_examples_that_can_be_gone_through_here() {
        let l = all().0;
        let ids: Vec<&str> = l.iter().map(|e| e["id"].as_str().unwrap()).collect();
        assert!(ids.len() >= 7 && NOT_HERE.iter().all(|n| !ids.contains(n)));
        for e in &l { assert!(ids.contains(&e["next"].as_str().unwrap()), "{} leads to {}", e["id"], e["next"]); }
        // the note about what hangs waits while the guide speaks of it, a part that is too tall does not
        let mut s = running("supports", 1);
        assert!(holds_back(&s));
        s.guide.as_mut().unwrap().closing = true;
        assert!(!holds_back(&s) && !holds_back(&sample()) && !holds_back(&running("supports", 5)));
    }

    #[test]
    fn a_long_part_belongs_to_its_own_plate() {
        let mut s = sample();
        let part = |plate: i64| json!({"name": "Rail", "size": [420, 24, 8], "instances": [{"plate": plate, "offset": [435.2, 128, 4]}]});
        s.project = json!({"objects": [{"name": "Mine", "instances": [{"plate": 0}]}, part(0)], "plates": [{}, {}], "current_plate": 1});
        s.check = json!({"origin": [307.2, 0], "bed": [0, 0, 256, 256]});
        let (i, x) = aside(&s).unwrap();
        // its left end lies 10 mm before the plate, 41 mm behind the one before
        assert!(i == 1 && (435.2 + x - 210. - 297.2).abs() < 1e-9);
        s.project["objects"][1] = part(1);
        assert_eq!(aside(&s), None);
    }

    fn running(id: &str, step: usize) -> State {
        let mut s = sample();
        s.guide = Some(Guide { id: id.into(), step, keep: json!({"id": id, "plates": 1, "plate": 0, "empty": true, "settings": {}}), ..Default::default() });
        s
    }

    #[test]
    fn every_step_has_a_card_and_a_place() {
        for e in all().0 {
            let (id, steps) = (e["id"].as_str().unwrap(), e["steps"].as_array().unwrap());
            for n in 0..=steps.len() {
                let mut s = running(id, n);
                for mode in ["easy", "middle", "pro"] {
                    s.choice.mode = mode.into();
                    for tab in [Tab::Prepare, Tab::Preview, Tab::Models, Tab::Design] {
                        s.tab = tab;
                        let h = card(&s);
                        sound(&h);
                        assert!(h.contains(e["name"].as_str().unwrap()) && !spoken(&s).is_empty());
                        // what waits for something to be done has a control that is marked
                        if steps.get(n).is_some_and(|x| x["waits"] == true) { assert!(!marks(&s).is_empty(), "{id} {n} {mode} {tab:?}"); }
                    }
                }
                if n == steps.len() { assert!(card(&s).contains("guide:leave") && card(&s).contains(&crate::words::escape(e["learned"].as_str().unwrap())) && marks(&s).is_empty()); }
                s.guide.as_mut().unwrap().closing = true;
                assert!(card(&s).contains("Leave this example?") && marks(&s).is_empty());
            }
        }
        assert_eq!(card(&sample()), "");
        assert_eq!(card(&running("no such one", 0)), "");
        assert!(card(&running("first_print", 3)).contains("microSD card"));
    }

    #[test]
    fn only_what_came_with_it_goes() {
        let mut s = running("supports", 1);
        let part = |name: &str, plate: i64| json!({"name": name, "instances": [{"plate": plate}]});
        s.conf = json!({"print": {"values": {"enable_support": "1"}}});
        s.values["enable_support"]["v"] = json!("1");
        s.project = json!({"objects": [part("Mine.stl", 0)], "plates": [{}], "current_plate": 0});
        let q = open(&s, "supports", "/in/Supports.stl", true);
        let names = |l: &[(String, Value)]| l.iter().map(|c| c.0.clone()).collect::<Vec<_>>();
        assert_eq!(q["commands"].as_array().unwrap().iter().map(|c| c[0].as_str().unwrap()).collect::<Vec<_>>(), ["plate.add", "config.set", "project.load", "object.rename"]);
        s.values["enable_support"]["v"] = json!("0");
        s.project = json!({"objects": [part("Mine.stl", 0), part("Supports", 1)], "plates": [{}, {}], "current_plate": 1});
        let l = leave(&s, &q["keep"]);
        assert_eq!(names(&l), ["config.set", "selection.set", "selection.delete", "plate.delete", "plate.select"]);
        assert_eq!(l[1].1, json!({"items": [{"obj": 1, "inst": -1, "vol": -1}]}));
        // something of the person's own lies on the plate of the example by now
        s.project["objects"] = json!([part("Mine.stl", 0), part("Supports", 1), part("Box", 1)]);
        assert_eq!(names(&leave(&s, &q["keep"])), ["config.set", "selection.set", "selection.delete", "plate.select"]);
    }

    #[test]
    fn a_step_is_done_when_it_happened() {
        let mut s = running("supports", 2);
        assert!(!done(&s, s.guide.as_ref().unwrap()));
        s.values["enable_support"]["v"] = json!("1");
        assert!(done(&s, s.guide.as_ref().unwrap()));
        s.guide = Some(Guide { id: "supports".into(), step: 3, start: now(&s), ..Default::default() });
        assert!(s.sliced() && !done(&s, s.guide.as_ref().unwrap()), "the slice of before does not count");
        s.slices += 1;
        assert!(done(&s, s.guide.as_ref().unwrap()));
    }
}
