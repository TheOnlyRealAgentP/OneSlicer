//! Filament units: AMS, CFS, MMU3 and the others. Chosen once for each printer as a picture, or recognized through the print station; the filaments of
//! the plate joined with the slots of the printer, with words for what is wrong; and their order, for printers that take it from the file. The table
//! of units and all rules are the app's own (`station::units`, `station::joining`).
use crate::{draw::icon, network::{Link, Net}, state::State, words::{escape as esc, number, short_preset}};
use serde_json::{Value, json};
use station::{joining::{Weight, called, heaviest}, units::{self, Has, Look, Order}, wire::{self, Filament, Printer, Slot}};
use std::fmt::Write;

/// What is open and half done.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feeding {
    /// the units as they are touched in the box, not taken over yet
    pub pick: Vec<(String, u8, u8)>,
    /// for each place the filament that comes there, in the box "Filaments and slots"
    pub order: Vec<usize>,
    /// for each filament of the plate the place it hangs in, in the box "Where the spools belong"
    pub card: Vec<usize>,
    /// "Take over what is loaded"
    pub taking: Vec<Take>,
    /// the settings to choose from there: name, kind of material
    pub known: Vec<(String, String)>,
    /// the question of the station that was answered with "Not now"
    pub later: String,
    /// what was in the slots when they were taken over, and of which printer
    pub then: Option<(String, Vec<Slot>)>,
}
/// A slot that is taken over: with which setting, or not at all.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Take { pub slot: Slot, pub preset: String, pub sure: bool, pub on: bool, /* another setting is being chosen */ pub open: bool }

/// What a person has touched and said yes to in the picture of a print; kept beside the slots of that print.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Touch {
    /// the filament that was touched and waits for its slot
    pub filament: Option<usize>,
    /// the warnings somebody has said yes to, in their words
    pub yes: Vec<String>,
    /// the empty slots are shown, too
    pub all: bool,
}

// ---- the picture -----------------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hang { Loaded, Empty, Unknown }
/// A filament on the left. `n`: its number from 0.
pub struct Want { pub n: usize, pub color: String, pub title: String, pub note: String, pub wrong: bool }
/// A slot on the right.
pub struct Place { pub label: String, pub name: String, pub colors: Vec<String>, pub share: f64, pub hang: Hang, pub title: String, pub note: String }

fn color(c: &str) -> &str { if c.len() >= 7 && c.starts_with('#') && c.as_bytes()[1..7].iter().all(u8::is_ascii_hexdigit) { &c[..7] } else { "#808080" } }
/// black or white, whichever can be read on it
fn ink(c: &str) -> &'static str {
    let part = |i: usize| f64::from(u8::from_str_radix(&color(c)[i..i + 2], 16).unwrap_or(128));
    if 0.299 * part(1) + 0.587 * part(3) + 0.114 * part(5) > 150. { "#000" } else { "#fff" }
}

/// A slot: its spool with every color it has and as full as it is, a dashed ring when it is empty, a question mark when nobody knows.
pub fn disc(colors: &[String], share: f64, hang: Hang) -> String {
    let inside = match hang {
        Hang::Empty => r#"<circle class="gap" cx="20" cy="20" r="18.5"/>"#.to_string(),
        Hang::Unknown => r#"<circle class="who" cx="20" cy="20" r="18.5"/><text x="20" y="26" text-anchor="middle">?</text>"#.into(),
        Hang::Loaded => {
            // the area of the ring is what is left; the last grams keep enough of it to see the color
            let r = (10.6f64.powi(2) + share.clamp(0., 1.) * (17.1f64.powi(2) - 10.6f64.powi(2))).sqrt();
            let n = colors.len().max(1);
            let mut o = format!(r#"<circle class="rim" cx="20" cy="20" r="19"/><circle cx="20" cy="20" r="{r:.1}" style="fill:{}"/>"#, color(colors.first().map_or("", String::as_str)));
            for (i, c) in colors.iter().enumerate().skip(1) {
                let at = |k: usize| { let a = std::f64::consts::TAU * k as f64 / n as f64; (20. + r * a.sin(), 20. - r * a.cos()) };
                let ((x, y), (to, down)) = (at(i), at(i + 1));
                let _ = write!(o, r#"<path class="part" d="M20 20L{x:.1} {y:.1}A{r:.1} {r:.1} 0 0 1 {to:.1} {down:.1}Z" style="fill:{}"/>"#, color(c));
            }
            o + r#"<circle class="hub" cx="20" cy="20" r="5.7"/>"#
        }
    };
    format!(r#"<svg class="disc" viewBox="0 0 40 40" aria-hidden="true">{inside}</svg>"#)
}

/// One row of the picture is so high, and the lines begin in its middle.
const ROW: usize = 56;

/// The filaments on the left, the slots on the right, and a line for each pair. `name`: whose picture it is; `chosen`: for each filament the number of its
/// place; `touched`: the filament that waits for its slot. `fixed`: nothing can be changed here.
pub fn picture(name: &str, wants: &[Want], places: &[Place], chosen: &[Option<usize>], touched: Option<usize>, fixed: bool, shot: Option<&str>) -> String {
    let at = |i: usize| chosen.get(i).copied().flatten().filter(|j| *j < places.len());
    let high = wants.len().max(places.len()) * ROW;
    let off = if fixed { " disabled" } else { "" };
    let mut o = format!(r#"<div class="join{}" data-join="{name}" style="--high:{high}px"><div class="wants">"#, if touched.is_some() { " waits" } else { "" });
    for (i, w) in wants.iter().enumerate() {
        let from = at(i).map_or("No slot chosen".to_string(), |j| format!("Comes from {}", places[j].name));
        let _ = write!(o, r#"<button class="want{}" id="{name}-{i}" data-do="feed:touch:{name}:{i}" aria-pressed="{}" aria-label="Filament {}, {}{}. {}"{off}><span><b>{}</b><small>{}</small></span><i style="background:{};color:{}">{}</i></button>"#,
            if w.wrong { " wrong" } else { "" }, touched == Some(i), w.n + 1, esc(&w.title), if w.note.is_empty() { String::new() } else { format!(", {}", esc(&w.note)) }, esc(&from), esc(&w.title), esc(&w.note), color(&w.color), ink(&w.color), w.n + 1);
    }
    // what is printed, in the room below the filaments
    if let Some(u) = shot.filter(|_| places.len() >= wants.len() + 2) { let _ = write!(o, r#"<img class="plate-shot" src="{}" alt="What is printed" style="height:{}px">"#, esc(u), (places.len() - wants.len()) * ROW - 6); }
    let _ = write!(o, r#"</div><svg viewBox="0 0 100 {high}" preserveAspectRatio="none" aria-hidden="true">"#);
    for (i, w) in wants.iter().enumerate() {
        let Some(j) = at(i) else { continue };
        let (a, b) = (i * ROW + 25, j * ROW + 25);
        // an edge around it, so that white and the color of the page can be seen, too
        for class in ["edge", "line"] { let _ = write!(o, r#"<path class="{class}" d="M0 {a}C55 {a} 45 {b} 100 {b}"{}/>"#, if class == "line" { format!(r#" style="stroke:{}""#, color(&w.color)) } else { String::new() }); }
    }
    o += r#"<path class="loose" d=""/></svg><div class="places">"#;
    for (j, p) in places.iter().enumerate() {
        let mine: Vec<String> = (0..wants.len()).filter(|i| at(*i) == Some(j)).map(|i| (wants[i].n + 1).to_string()).collect();
        let what = [p.name.as_str(), p.title.as_str(), p.note.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
        let mut first = what.chars();
        let what: String = first.next().map(|c| c.to_uppercase().chain(first).collect()).unwrap_or_default();
        let _ = write!(o, r#"<button class="place" id="{name}-to-{j}" data-do="feed:to:{name}:{j}" data-place="{j}" aria-label="{}{}"{off}>{}<span><b>{}</b> <small>{}</small><em>{}</em></span></button>"#, esc(&what),
            if mine.is_empty() { String::new() } else { format!(". For filament {}", mine.join(" and ")) }, disc(&p.colors, p.share, p.hang), esc(&p.label), esc(&p.note), esc(&p.title));
    }
    o + "</div></div>"
}

/// A slot of a printer for the picture.
pub fn place(s: &Slot) -> Place {
    let hang = match s.filled { Some(true) => Hang::Loaded, Some(false) => Hang::Empty, None => Hang::Unknown };
    let kind = &s.material;
    // a spool that was put there by name is more exact than what the printer makes of it
    let what = if let Some(m) = s.mine.as_ref().filter(|m| !m.title.is_empty()) { m.title.clone() } else if s.name.is_empty() { kind.clone() } else { short_preset(&s.name).to_string() };
    let left = s.grams.map(|g| format!("{} g", number(g, 0))).or(s.percent.map(|p| format!("{p:.0} %"))).unwrap_or_default();
    Place {
        label: if s.external { "Holder".into() } else { s.label.clone() },
        name: called(&s.label, s.external),
        colors: if s.colors.is_empty() { vec![s.color.clone()] } else { s.colors.clone() },
        share: s.grams.map(|g| g / 1000.).or(s.percent.map(|p| p / 100.)).unwrap_or(1.),
        hang,
        title: if !what.is_empty() { what.clone() } else if hang == Hang::Empty { "empty".into() } else { "unknown".into() },
        note: [if what.to_lowercase().contains(&kind.to_lowercase()) { "" } else { kind }, &left].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", "),
    }
}

/// What the sliced plate needs of each filament of the project.
pub fn grams(s: &State) -> Vec<f64> {
    let mut out = vec![0.; s.materials().len()];
    for f in s.result["cost_facts"]["filaments"].as_array().into_iter().flatten() {
        if let Some(x) = f["slot"].as_u64().and_then(|n| out.get_mut((n as usize).checked_sub(1)?)) { *x = f["grams"].as_f64().unwrap_or(0.); }
    }
    out
}

/// The slots that are shown for a print: most spool holders feed only a print with one filament.
pub fn offered<'a>(p: &'a Printer, used: &[bool]) -> Vec<&'a Slot> {
    let one = used.iter().filter(|u| **u).count() == 1;
    p.slots.iter().filter(|s| !s.external || s.beside || one).collect()
}
/// Those of them that are drawn: with several units there are many, and the empty ones come when they are asked for.
pub fn drawn<'a>(p: &'a Printer, used: &[bool], slots: &[Option<String>], touch: &Touch) -> Vec<&'a Slot> {
    let mut all = offered(p, used);
    if all.len() > 8 && !touch.all { all.retain(|s| s.filled != Some(false) || slots.iter().flatten().any(|id| *id == s.id)); }
    all
}

/// Before a print: which filament comes from which slot, and in words what is wrong with it. `grams`: what each filament needs, as far as it is known.
pub fn feeds(p: &Printer, filaments: &[Filament], used: &[bool], grams: &[f64], slots: &[Option<String>], touch: &Touch, name: &str, shot: Option<&str>) -> String {
    let words = wire::check(filaments, used, grams, p, slots);
    let need: Vec<usize> = (0..filaments.len()).filter(|i| used.get(*i) == Some(&true)).collect();
    let there = drawn(p, used, slots, touch);
    let wants: Vec<Want> = need.iter().map(|&i| Want { n: i, color: filaments[i].color.clone(), title: Some(&filaments[i].material).filter(|m| !m.is_empty()).map_or("unknown".into(), Clone::clone), note: grams.get(i).filter(|g| **g > 0.).map_or(String::new(), |g| format!("{} g", number(g.ceil(), 0))), wrong: open(&words, i, touch) }).collect();
    let chosen: Vec<Option<usize>> = need.iter().map(|&i| slots.get(i).and_then(|id| id.as_ref()).and_then(|id| there.iter().position(|s| s.id == *id))).collect();
    let places: Vec<Place> = there.iter().map(|s| place(s)).collect();
    let mut o = picture(name, &wants, &places, &chosen, touch.filament, false, shot);
    if there.len() < offered(p, used).len() { let _ = write!(o, r#"<button class="quiet" id="{name}-all" data-do="feed:all:{name}">Show the empty slots, too</button>"#); }
    if need.len() > 1 { o += r#"<p class="q">Drag a filament to its slot, or touch one after the other.</p>"#; }
    o += r#"<ul class="fed" role="status">"#;
    for &i in &need {
        for (k, w) in words[i].iter().enumerate() {
            let _ = write!(o, r#"<li class="{}"><b>{}</b><span>{}"#, w.weight.name(), i + 1, esc(&w.text));
            if w.weight == Weight::Ask { let _ = write!(o, r#"<label class="check"><input type="checkbox" id="{name}-yes-{i}-{k}" data-do="feed:yes:{name}:{i}:{k}"{}> Print it like this all the same</label>"#, if touch.yes.contains(&said(i, &w.text)) { " checked" } else { "" }); }
            o += "</span></li>";
        }
    }
    o += "</ul>";
    if p.refill == Some(true) { o += r#"<p class="q">When a spool runs out, the printer goes on with another one of the same filament.</p>"#; }
    o
}
fn said(i: usize, text: &str) -> String { format!("{i} {text}") }
/// Something about this filament keeps the print from starting.
fn open(words: &[Vec<station::joining::Word>], i: usize, touch: &Touch) -> bool {
    words.get(i).is_some_and(|l| l.iter().any(|w| w.weight == Weight::Stop || w.weight == Weight::Ask && !touch.yes.contains(&said(i, &w.text))))
}
/// Every filament has a slot that can print it, or the person has said yes to another one.
pub fn complete(p: &Printer, filaments: &[Filament], used: &[bool], slots: &[Option<String>], touch: &Touch) -> bool {
    let words = wire::check(filaments, used, &[], p, slots);
    heaviest(&words).is_none_or(|w| w < Weight::Ask) || !(0..words.len()).any(|i| open(&words, i, touch))
}
/// The words of the `k`th line about filament `i`, to be said yes to.
pub fn words_of(p: &Printer, filaments: &[Filament], used: &[bool], grams: &[f64], slots: &[Option<String>], i: usize, k: usize) -> Option<String> {
    wire::check(filaments, used, grams, p, slots).get(i)?.get(k).map(|w| said(i, &w.text))
}

// ---- the unit of the printer -------------------------------------------------------------------------------------------------------------------

/// What this printer has: as its presets say, or as it was chosen; `None` when nobody was asked yet.
pub fn has(s: &State) -> Option<Vec<Has>> {
    let model = &s.choice.model;
    let kept = s.choice.units.get(model).and_then(|t| units::read(t)).filter(|w| { let own = units::preset(model, w); own.is_empty() || own == model });
    kept.or_else(|| units::built_in(model))
}
/// The printer on the station these presets are for. The page lets the connection go when nobody looks at the printer: then it is what it told last.
fn here<'a>(n: &'a Net, model: &str) -> Option<&'a Printer> {
    if n.link == Link::Open { &n.printers } else { &n.last }.iter().find(|p| p.online && !p.model.is_empty() && !p.units.is_empty() && units::is_model(model, &p.model))
}
/// What that printer says about its software; "" when none of this model is there.
/// for `colors::not_loaded`: the slots of the printer as it tells them, null when it does not
pub fn slots(s: &State) -> serde_json::Value {
    here(&s.net, &s.choice.model).filter(|p| !p.slots.is_empty()).map_or(serde_json::Value::Null, |p| serde_json::json!({"slots": p.slots, "unit": p.slots.iter().map(|x| &x.unit).find(|u| !u.is_empty()), "filaments": s.slots().iter().map(|f| serde_json::json!({"type": f["type"], "color": f["color"]})).collect::<Vec<_>>()}))
}
pub fn firmware(s: &State) -> String { here(&s.net, &s.choice.model).map_or(String::new(), |p| p.firmware.clone()) }
/// What it has told about its units, as something that can be chosen; and whether it left the number of tools open.
fn told(p: &Printer) -> (Vec<Has>, bool) {
    let mut out: Vec<Has> = Vec::new();
    for u in &p.units {
        let Some(unit) = units::unit(&u.kind) else { continue };
        match out.iter_mut().find(|h| h.unit.id == u.kind) {
            Some(h) => h.count = h.count.saturating_add(1),
            None => out.push(Has { unit, count: 1, slots: if u.slots == 0 { unit.slots[0] } else { u.slots } }),
        }
    }
    (out, p.units.iter().any(|u| u.slots == 0))
}
/// "Your K2 Plus has 1 CFS with 4 spools. Use them?" Nothing when that is known already, or was answered.
pub fn question(s: &State) -> Option<String> {
    let p = here(&s.net, &s.choice.model)?;
    let (with, size_open) = told(p);
    let name = units::short(units::plain(&s.choice.model));
    let now = has(s);
    if with.is_empty() || now.as_deref() == Some(&with[..]) || size_open && now.is_some() { return None }
    let text = if size_open { format!("How many tools does your {name} have?") } else {
        let spools = p.slots.iter().filter(|x| !x.external && x.filled == Some(true)).count();
        if p.slots.is_empty() { format!("Your {name} has {}. Use it?", units::say(&with)) } else { units::question(name, &with, spools) }
    };
    (text != s.feeding.later).then_some(text)
}

fn fed(s: &State) -> bool { !s.choice.model.is_empty() && !units::offers(&s.choice.model).is_empty() }
/// What the printer has told about its units, as a question. Not in `row`: that one is folded away in a low window.
pub fn asks(s: &State) -> String {
    question(s).filter(|_| fed(s)).map_or(String::new(), |q| format!(r#"<div class="say" role="status"><b>{}</b><p class="answers"><button id="unit-use" data-do="feed:use">{}</button><button id="unit-later" data-do="feed:later">Not now</button></p></div>"#, esc(&q), if q.ends_with("have?") { "Choose" } else { "Use them" }))
}
/// Under the printer: what feeds it.
pub fn row(s: &State) -> String {
    if !fed(s) { return String::new() }
    let now = has(s);
    let says = match &now { None => "Choose what feeds it".into(), Some(w) if w.is_empty() => "None, one spool on the holder".into(), Some(w) => units::say(w) };
    let mut o = String::new();
    let fixed = units::offers(&s.choice.model).iter().all(|o| o.built_in);
    let _ = write!(o, r#"<button class="row" id="unit" data-do="feed:open"{}>{}<span><small>Filament unit</small><b>{}</b></span>{}</button>"#, if fixed { " disabled" } else { "" }, icon("spool"), esc(&says), icon("right"));
    o
}
/// Under the filaments: what is loaded can be taken over, and where the order of the filaments decides, it is made here.
pub fn below(s: &State) -> String {
    let mut o = String::new();
    // what was taken over is only how it was at that moment
    if let (Some(p), Some((id, then))) = (here(&s.net, &s.choice.model), &s.feeding.then) && p.id == *id {
        let l = wire::changed(then, &p.slots);
        if !l.is_empty() { let _ = write!(o, r#"<div class="say warn" role="status"><b>Other spools hang in the printer now</b><p>{}</p><p class="answers"><button id="unit-again" data-do="feed:take">Take them over again</button></p></div>"#, l.iter().map(|t| esc(t)).collect::<Vec<_>>().join("<br>")); }
    }
    if here(&s.net, &s.choice.model).is_some_and(|p| p.slots.iter().any(|x| !x.external && x.filled != Some(false))) {
        let _ = write!(o, r#"<button class="wide" id="unit-take" data-do="feed:take">{}<span>Take over what is loaded</span></button>"#, icon("printer"));
    }
    let Some(with) = has(s).filter(|w| !w.is_empty()) else { return o };
    let unit = with[0].unit;
    if s.materials().len() > 1 {
        let tools = unit.look == Look::Tools;
        if unit.order == Order::File { let _ = write!(o, r#"<button class="row" id="unit-order" data-do="feed:order">{}<span><b>{}</b><small>{}</small></span>{}</button>"#, icon("move"), if tools { "Filaments and tools" } else { "Filaments and slots" }, units::why(unit.order, unit.look), icon("right")); }
        else { let _ = write!(o, r#"<p class="q">{}</p>"#, units::why(unit.order, unit.look)); }
    }
    o
}

/// A line drawing of a unit; no maker's picture, the same hand as everything else.
pub fn drawing(look: Option<Look>, slots: u8) -> String {
    let n = f64::from(slots.clamp(1, 8));
    let ring = |x: f64, y: f64, r: f64| format!(r#"<circle cx="{x:.1}" cy="{y:.1}" r="{r:.1}"/><circle cx="{x:.1}" cy="{y:.1}" r="{:.1}"/>"#, r * 0.3);
    let at = |i: f64, step: f64| 60. + (i - (n - 1.) / 2.) * step;
    let each = |f: &dyn Fn(f64) -> String| (0..n as usize).map(|i| f(i as f64)).collect::<String>();
    let inside = match look {
        None => ring(60., 26., 18.) + r#"<path d="M60 32V58M46 58H74"/>"#,
        Some(Look::Box | Look::Single) => {
            let r = (96. / n / 2.5).min(15.);
            let w = r * 2.5 * n + r;
            format!(r#"<rect x="{:.1}" y="{:.1}" width="{w:.1}" height="{:.1}" rx="{:.1}"/>"#, 60. - w / 2., 32. - r * 1.55, r * 3.1, r * 0.5) + &each(&|i| ring(at(i, r * 2.5), 32., r))
        }
        Some(Look::Arms) => {
            let r = (108. / n / 2.4).min(14.);
            each(&|i| { let x = at(i, r * 2.4); ring(x, 23., r) + &format!(r#"<path d="M{x:.1} {:.1}V54"/>"#, 23. + r * 0.3) }) + &format!(r#"<path d="M{:.1} 54H{:.1}"/>"#, at(0., r * 2.4) - r * 0.6, at(n - 1., r * 2.4) + r * 0.6)
        }
        Some(Look::Tools) => {
            let b = (110. / n / 1.35).min(22.);
            format!(r#"<path d="M{:.1} 15H{:.1}"/>"#, at(0., b * 1.35) - b * 0.7, at(n - 1., b * 1.35) + b * 0.7)
                + &each(&|i| { let x = at(i, b * 1.35); format!(r#"<path d="M{:.1} 15h{b:.1}v{:.1}h-{b:.1}zM{:.1} {:.1}l{:.1} {:.1}h{:.1}l{:.1} -{:.1}"/>"#, x - b / 2., b * 0.95, x - b * 0.3, 15. + b * 0.95, b * 0.21, b * 0.4, b * 0.18, b * 0.21, b * 0.4) })
        }
    };
    format!(r#"<svg class="unit" viewBox="0 0 120 64" aria-hidden="true">{inside}</svg>"#)
}

fn picked(s: &State) -> Vec<Has> {
    s.feeding.pick.iter().filter_map(|(id, slots, count)| Some(Has { unit: units::unit(id)?, slots: *slots, count: *count })).collect()
}
/// A unit is touched: it is added to those it goes together with, takes the place of others, or is taken away.
pub fn touch(model: &str, pick: &mut Vec<(String, u8, u8)>, id: &str) {
    if id == "none" { return pick.clear() }
    if let Some(i) = pick.iter().position(|p| p.0 == id) { pick.remove(i); return }
    let Some(o) = units::offers(model).into_iter().find(|o| o.unit.id == id) else { return };
    let good = units::goes_with(model, id);
    if pick.iter().any(|p| !good.contains(&p.0.as_str())) { pick.clear() }
    pick.push((id.into(), o.unit.slots[0], 1));
}

/// "Filament unit": what the printer has, as pictures.
pub fn dialog(s: &State) -> (String, String) {
    let model = &s.choice.model;
    let (offers, now) = (units::offers(model), picked(s));
    let mut o = format!(r#"<div class="for units"><p>What feeds the filament into your {}?</p><div class="pictures" role="group" aria-label="Filament unit">"#, esc(units::short(units::plain(model))));
    let card = |id: &str, name: &str, note: &str, picture: String, on: bool| format!(r#"<button class="card" id="unit-{id}" data-do="feed:unit:{id}" aria-pressed="{on}">{picture}<b>{}</b><small>{note}</small></button>"#, esc(name));
    o += &card("none", "None", "One spool on the holder", drawing(None, 1), now.is_empty());
    for x in &offers {
        let mine = now.iter().find(|h| h.unit.id == x.unit.id);
        let mut sizes = x.unit.slots.to_vec();
        sizes.sort_unstable();
        let many = sizes.iter().map(u8::to_string).collect::<Vec<_>>().join(" or ");
        let what = if x.unit.look == Look::Tools { "tools" } else if sizes == [1] { "slot" } else { "slots" };
        o += &card(x.unit.id, x.unit.name, &format!("{many} {what}"), drawing(Some(x.unit.look), mine.map_or(x.unit.slots[0], |h| h.slots)), mine.is_some());
    }
    o += "</div>";
    let seg = |o: &mut String, id: &str, does: &str, name: &str, list: &[u8], now: u8| {
        let _ = write!(o, r#"<fieldset class="seg-of"><legend>{}</legend><div class="seg" role="radiogroup" aria-label="{0}">"#, esc(name));
        for n in list { let _ = write!(o, r#"<label><input type="radio" name="unit-{does}-{id}" id="unit-{does}-{id}-{n}" data-do="feed:{does}:{id}:{n}"{}><span>{n}</span></label>"#, if *n == now { " checked" } else { "" }); }
        *o += "</div></fieldset>";
    };
    for h in &now {
        let Some(x) = offers.iter().find(|x| x.unit.id == h.unit.id) else { continue };
        let mut sizes = h.unit.slots.to_vec();
        sizes.sort_unstable();
        if sizes.len() > 1 { seg(&mut o, h.unit.id, "size", if h.unit.look == Look::Tools { "How many tools?" } else { "How many slots?" }, &sizes, h.slots); }
        if x.most > 1 { seg(&mut o, h.unit.id, "count", &format!("How many {}?", h.unit.name), &(1..=x.most).collect::<Vec<_>>(), h.count); }
        if !h.unit.note.is_empty() { let _ = write!(o, r#"<p class="q">{}</p>"#, esc(h.unit.note)); }
    }
    let wrong = units::trouble(model, &now);
    if let Some(t) = &wrong { let _ = write!(o, r#"<p class="cost-wrong" role="alert">{}{}</p>"#, icon("warn"), esc(t)); }
    else if let Some(h) = now.first() { let _ = write!(o, "<p>{}</p>", units::why(h.unit.order, h.unit.look)); }
    let _ = write!(o, r#"<p class="answers"><button class="main" id="unit-ok" data-do="feed:ok"{}>Use it</button><button id="unit-cancel" data-do="close">Cancel</button></p></div>"#, if wrong.is_some() { " disabled" } else { "" });
    ("Filament unit".into(), o)
}

/// For printers that take the order from the file: the filaments of the project and the slots they come from.
pub fn order_dialog(s: &State) -> (String, String) {
    let with = has(s).unwrap_or_default();
    let (tools, labels, list) = (with.first().is_some_and(|h| h.unit.look == Look::Tools), units::labels(&with), s.materials());
    let order = &s.feeding.order;
    let text = |f: &Value, k: &str| f[k].as_str().unwrap_or("").to_string();
    let wants: Vec<Want> = list.iter().enumerate().map(|(i, (_, f))| Want { n: i, color: text(f, "color"), title: text(f, "type"), note: short_preset(&text(f, "label")).into(), wrong: false }).collect();
    let places: Vec<Place> = (0..labels.len().max(list.len())).map(|i| {
        let f = order.get(i).and_then(|k| list.get(*k)).map(|x| &x.1);
        let label = labels.get(i).cloned().unwrap_or("\u{2013}".into());
        Place { name: if tools { format!("tool {}", i + 1) } else { called(&label, false) }, colors: f.map(|f| text(f, "color")).into_iter().collect(), share: 1., hang: if f.is_some() { Hang::Loaded } else { Hang::Empty },
            title: if i >= labels.len() { "no slot".into() } else { f.map_or("free".into(), |f| text(f, "type")) }, note: String::new(), label }
    }).collect();
    let chosen: Vec<Option<usize>> = (0..list.len()).map(|i| order.iter().position(|k| *k == i)).collect();
    let mut o = format!(r#"<div class="for"><p>{}</p>{}<p class="q">Drag a filament to its slot, or touch one after the other.</p>"#, with.first().map_or("", |h| units::why(h.unit.order, h.unit.look)), picture("order", &wants, &places, &chosen, s.net.touch.filament, false, None));
    if list.len() > labels.len() { let _ = write!(o, r#"<p class="cost-wrong" role="alert">{}The project has more filaments than the printer has {}.</p>"#, icon("warn"), if tools { "tools" } else { "slots" }); }
    let same = order.iter().enumerate().all(|(i, k)| i == *k);
    let _ = write!(o, r#"<p>{} the spools like this. Everything that is printed from a filament moves along.</p><p class="answers"><button class="main" id="order-ok" data-do="feed:order-ok"{}>{}</button><button id="order-cancel" data-do="close">Cancel</button></p></div>"#,
        if tools { "Load" } else { "Hang" }, if same { " disabled" } else { "" }, if s.sliced() { "Slice again with this order" } else { "Use this order" });
    (if tools { "Filaments and tools" } else { "Filaments and slots" }.into(), o)
}
/// The filaments the sliced plate takes: their number from 0, and what the engine says about them.
fn of_plate(s: &State) -> Vec<(usize, Value)> {
    s.result["cost_facts"]["filaments"].as_array().into_iter().flatten().filter_map(|f| Some(((f["slot"].as_u64()? as usize).checked_sub(1)?, f.clone()))).collect()
}
/// A print that goes to the printer on a card can take several filaments out of a unit: then there is a picture for it.
pub fn for_card(s: &State) -> bool {
    has(s).is_some_and(|w| !w.is_empty()) && of_plate(s).len() > 1
}
/// Every filament at the place of its own number, which is what the file says.
pub fn start_card(s: &mut State) { s.feeding.card = of_plate(s).iter().map(|f| f.0).collect(); }
/// Without a connection: where the spools belong, by hand.
pub fn card_dialog(s: &State) -> (String, String) {
    let with = has(s).unwrap_or_default();
    let (labels, list) = (units::labels(&with), of_plate(s));
    let (file, tools) = (with.first().is_some_and(|h| h.unit.order == Order::File), with.first().is_some_and(|h| h.unit.look == Look::Tools));
    let text = |f: &Value, k: &str| f[k].as_str().unwrap_or("").to_string();
    let wants: Vec<Want> = list.iter().map(|(n, f)| Want { n: *n, color: text(f, "color"), title: text(f, "type"), note: f["grams"].as_f64().filter(|g| *g > 0.).map_or(String::new(), |g| format!("{} g", g.ceil())), wrong: false }).collect();
    let at = &s.feeding.card;
    let places: Vec<Place> = labels.iter().enumerate().map(|(i, label)| {
        let f = at.iter().position(|j| *j == i).and_then(|k| list.get(k)).map(|x| &x.1);
        Place { name: if tools { format!("tool {}", i + 1) } else { called(label, false) }, colors: f.map(|f| text(f, "color")).into_iter().collect(), share: 1., hang: if f.is_some() { Hang::Loaded } else { Hang::Empty },
            title: f.map_or("free".into(), |f| text(f, "type")), note: String::new(), label: label.clone() }
    }).collect();
    let chosen: Vec<Option<usize>> = at.iter().map(|j| Some(*j)).collect();
    let mut o = format!(r#"<div class="for"><p>{}</p>{}"#, with.first().map_or("", |h| units::why(h.unit.order, h.unit.look)), picture("card", &wants, &places, &chosen, s.net.touch.filament, file, None));
    if at.iter().any(|j| *j >= labels.len()) { let _ = write!(o, r#"<p class="cost-wrong" role="alert">{}The print has more filaments than the printer has {}.</p>"#, icon("warn"), if tools { "tools" } else { "slots" }); }
    o += if file { r#"<p class="q">Hang the spools like this.</p>"# } else { r#"<p class="q">Hang the spools like this, or move them in the picture to where they hang already. Then choose the same at the printer's screen.</p>"# };
    o += r#"<p class="answers"><button class="main" id="card-ok" data-do="close">OK</button>"#;
    if file { o += r#"<button id="card-order" data-do="feed:order">Another order</button>"#; }
    o += "</p></div>";
    ("Where the spools belong".into(), o)
}
/// Filament `i` of the plate hangs at `to`; the one that was there takes its place.
pub fn hang(card: &mut [usize], i: usize, to: usize) {
    let Some(from) = card.get(i).copied() else { return };
    if let Some(other) = card.iter().position(|j| *j == to) { card[other] = from; }
    card[i] = to;
}
/// Filament `i` comes to place `to`; what was there takes its place.
pub fn swap(order: &mut [usize], i: usize, to: usize) {
    if let Some(at) = order.iter().position(|k| *k == i).filter(|_| to < order.len()) { order.swap(at, to); }
}

/// What the slots hold, each with the setting for it. A slot nobody knows gets a guess: what the project has at this place, else its first filament.
pub fn takes(p: &Printer, known: &[(String, String)], off: &[(String, String)], now: &[Value]) -> Vec<Take> {
    fn list(known: &[(String, String)]) -> Vec<(&str, &str)> { known.iter().map(|k| (k.0.as_str(), k.1.as_str())).collect() }
    p.slots.iter().filter(|s| !s.external && s.filled != Some(false)).enumerate().map(|(i, s)| {
        let found = wire::preset_of_all(s, &list(known), &list(off)).map(|k| match k { Ok(k) => known[k].0.clone(), Err(k) => off[k].0.clone() });
        let guess = || now.get(i).or(now.first()).and_then(|f| f["name"].as_str()).unwrap_or("").to_string();
        Take { sure: found.is_some(), preset: found.unwrap_or_else(guess), on: s.filled == Some(true), slot: s.clone(), open: false }
    }).collect()
}
pub fn take_dialog(s: &State) -> (String, String) {
    let f = &s.feeding;
    let mut o = String::from(r#"<div class="for"><p>These become the filaments of the project, in this order. Look once whether the setting for each is right.</p><ul class="takes">"#);
    for (i, t) in f.taking.iter().enumerate() {
        let x = place(&t.slot);
        let _ = write!(o, r#"<li><label class="tick"><input type="checkbox" id="take-{i}" data-do="feed:take-on:{i}"{}><span class="sr">Take over {}</span></label>{}<span><b>{}</b> {}"#,
            if t.on { " checked" } else { "" }, esc(&x.name), disc(&x.colors, x.share, x.hang), esc(&x.label), esc(&x.title));
        // the setting is only named when it is called otherwise than the spool; the list comes when somebody wants another one, or has to choose
        let short = short_preset(&t.preset);
        let fits = t.sure && short.eq_ignore_ascii_case(&x.title);
        if t.on && !fits { let _ = write!(o, "<small>Setting: {}</small>", esc(short)); }
        o += "</span>";
        if !t.open && (t.sure || !t.on) {
            let _ = write!(o, r#"{}<button class="wide change" id="take-change-{i}" data-do="feed:take-open:{i}" aria-label="Change the setting for {}, {}"{}>Change</button></li>"#, if fits && t.on { format!(r#"<span class="fits">{}fits</span>"#, icon("check")) } else { "<span></span>".into() }, esc(&x.name), esc(short), if t.on { "" } else { " disabled" });
            continue
        }
        let _ = write!(o, r#"<label class="as"><span class="sr">Setting for {}</span><select id="take-as-{i}" data-do="feed:take-as:{i}">"#, esc(&x.name));
        if !f.known.iter().any(|k| k.0 == t.preset) { let _ = write!(o, r#"<option value="{0}" selected>{1}</option>"#, esc(&t.preset), esc(short_preset(&t.preset))); }
        for k in &f.known { let _ = write!(o, r#"<option value="{}"{}>{}</option>"#, esc(&k.0), if k.0 == t.preset { " selected" } else { "" }, esc(short_preset(&k.0))); }
        o += "</select></label>";
        if t.on && !t.sure { let _ = write!(o, r#"<small class="warns">{}</small>"#, if t.slot.material.is_empty() { "The printer does not know this one. Which filament is it?" } else { "There is no setting for this material yet. Choose the nearest." }); }
        o += "</li>";
    }
    let none = !f.taking.iter().any(|t| t.on);
    let _ = write!(o, r#"</ul><p class="q">This is how it {}. Before a print it is compared again.</p><p class="answers"><button class="main" id="take-ok" data-do="feed:take-ok"{}>Take over</button><button id="take-cancel" data-do="close">Cancel</button></p></div>"#, if s.net.link == Link::Open { "is now" } else { "was when the printer was asked last" }, if none { " disabled" } else { "" });
    ("Take over what is loaded".into(), o)
}
/// For the engine: which setting and color each filament of the project gets.
pub fn taken(f: &Feeding) -> Vec<Value> {
    f.taking.iter().filter(|t| t.on && !t.preset.is_empty()).map(|t| json!({"name": t.preset, "color": if t.slot.color.len() == 7 { json!(t.slot.color) } else { Value::Null }})).collect()
}

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, start};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{page::{call, dialog, doc, job, listen, refresh, render, reslice, set_unit, with}, state::Dialog};
    use wasm_bindgen::JsCast;
    use web_sys::{Element, PointerEvent};

    fn num(t: &str) -> usize { t.parse().unwrap_or(usize::MAX) }

    /// Filament `i` of this picture (counted as it is shown) is joined with place `j`.
    fn join(name: &str, i: usize, j: usize) {
        with(|a| {
            let n = &mut a.s.net;
            n.touch.filament = None;
            match name {
                "net-slot" => {
                    let Some((p, m)) = n.chosen().cloned().zip(n.made.clone()) else { return };
                    let k = (0..m.filaments.len()).filter(|k| m.used.get(*k) == Some(&true)).nth(i);
                    if let (Some(k), Some(s)) = (k, drawn(&p, &m.used, &n.slots, &n.touch).get(j)) && let Some(x) = n.slots.get_mut(k) { *x = Some(s.id.clone()); }
                }
                "queue-slot" => crate::queueing::join(n, i, j),
                "order" => swap(&mut a.s.feeding.order, i, j),
                "card" => hang(&mut a.s.feeding.card, i, j),
                _ => {}
            }
        });
        render();
    }

    pub fn act(rest: &str, value: &str) {
        let p: Vec<&str> = rest.split(':').collect();
        match p[0] {
            "touch" => { let i = num(p[2]); with(|a| { let t = &mut a.s.net.touch.filament; *t = if *t == Some(i) { None } else { Some(i) }; }); render() }
            "to" => {
                // with one filament there is nothing to touch first
                let only = doc().query_selector_all(&format!("[data-join=\"{}\"] .want", p[1])).is_ok_and(|l| l.length() == 1);
                if let Some(i) = with(|a| a.s.net.touch.filament).or(only.then_some(0)) { join(p[1], i, num(p[2])); }
            }
            "all" => { with(|a| a.s.net.touch.all = true); render() }
            "yes" => {
                let (i, k) = (num(p[2]), num(p[3]));
                with(|a| {
                    let n = &mut a.s.net;
                    let text = if p[1] == "queue-slot" { crate::queueing::words(n, i, k) } else { n.chosen().zip(n.made.as_ref()).and_then(|(p, m)| words_of(p, &m.filaments, &m.used, &m.grams, &n.slots, i, k)) };
                    if let Some(t) = text { if value == "true" { n.touch.yes.push(t) } else { n.touch.yes.retain(|y| *y != t) } }
                });
                render();
            }
            "open" => { with(|a| { let now = here(&a.s.net, &a.s.choice.model).map(|p| told(p).0).filter(|_| question(&a.s).is_some()).or(has(&a.s)).unwrap_or_default(); a.s.feeding.pick = now.iter().map(|h| (h.unit.id.into(), h.slots, h.count)).collect(); }); dialog(Some(Dialog::Unit)) }
            "unit" => { with(|a| touch(&a.s.choice.model.clone(), &mut a.s.feeding.pick, p[1])); render() }
            "size" | "count" => { let n = p[2].parse().unwrap_or(1); with(|a| if let Some(x) = a.s.feeding.pick.iter_mut().find(|x| x.0 == p[1]) { if p[0] == "size" { x.1 = n } else { x.2 = n } }); render() }
            "ok" => { let with_ = with(|a| picked(&a.s)); dialog(None); job("Setting up the filament unit", async move { set_unit(&with_, true).await }) }
            "use" => {
                let (list, open) = with(|a| here(&a.s.net, &a.s.choice.model).map(told).unwrap_or_default());
                if open { return act("open", "") }
                job("Setting up the filament unit", async move { set_unit(&list, false).await?; load().await })
            }
            "later" => { with(|a| a.s.feeding.later = question(&a.s).unwrap_or_default()); render() }
            "take" => job("", load()),
            "take-on" => { with(|a| if let Some(t) = a.s.feeding.taking.get_mut(num(p[1])) { t.on = value == "true" }); render() }
            "take-open" => { with(|a| if let Some(t) = a.s.feeding.taking.get_mut(num(p[1])) { t.open = true }); render() }
            "take-as" => { with(|a| if let Some(t) = a.s.feeding.taking.get_mut(num(p[1])) { t.preset = value.into(); (t.sure, t.open) = (true, false) }); render() }
            "take-ok" => {
                let list = with(|a| { let then = here(&a.s.net, &a.s.choice.model).map(|p| (p.id.clone(), p.slots.clone())); a.s.feeding.then = then; taken(&a.s.feeding) });
                dialog(None);
                job("Taking over the filaments", async move {
                    for (i, f) in list.iter().enumerate() {
                        if with(|a| a.s.materials().len()) <= i { call("filaments.add", json!({})).await?; refresh().await?; }
                        call("presets.select", json!({"type": "filament", "slot": i, "name": f["name"]})).await?;
                        if f["color"].is_string() { call("presets.filament_color", json!({"slot": i, "color": f["color"]})).await?; }
                    }
                    refresh().await
                })
            }
            "card" => { with(|a| { start_card(&mut a.s); a.s.net.touch.filament = None; }); dialog(Some(Dialog::Card)) }
            "order" => { with(|a| { a.s.feeding.order = (0..a.s.materials().len()).collect(); a.s.net.touch.filament = None; }); dialog(Some(Dialog::Order)) }
            "order-ok" => {
                let (order, again) = with(|a| (a.s.feeding.order.clone(), a.s.sliced()));
                dialog(None);
                job("Changing the order", async move {
                    let r = call("filaments.order", json!({"order": order})).await?;
                    if let Some(name) = r["unsaved"].as_str() { return Err(format!("Save your changes to {name} first, or discard them.")) }
                    refresh().await?;
                    if again { reslice(); }
                    Ok(())
                })
            }
            _ => {}
        }
    }
    /// The slots as they are now, with the settings there are for this printer.
    async fn load() -> Result<(), String> {
        let read = |list: Value| list.as_array().into_iter().flatten().filter_map(|f| Some((f["name"].as_str()?.to_string(), f["filament_type"].as_str().or(f["type"].as_str()).unwrap_or("").to_string()))).collect::<Vec<_>>();
        let known = read(call("presets.list", json!({"type": "filament"})).await?);
        // those that are not switched on, too: choosing one switches it on
        let off = read(call("presets.list", json!({"type": "filament", "hidden": true})).await?);
        with(|a| { let now = a.s.slots(); if let Some(t) = here(&a.s.net, &a.s.choice.model).map(|p| takes(p, &known, &off, &now)) { a.s.feeding.taking = t; } a.s.feeding.known = known; });
        dialog(Some(Dialog::Take));
        Ok(())
    }

    /// A filament can also be dragged to its slot, with a finger, a pen or the mouse.
    pub fn start() {
        use std::cell::RefCell;
        thread_local! { static DRAG: RefCell<Option<(Element, String, usize, f64, f64, bool)>> = const { RefCell::new(None) }; }
        let d = doc();
        listen(&d, "pointerdown", true, |e| {
            let e: PointerEvent = e.unchecked_into();
            let from = e.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|t| t.closest(".want").ok().flatten()).filter(|w| !w.has_attribute("disabled"));
            let Some(w) = from else { return };
            let does = w.get_attribute("data-do").unwrap_or_default();
            let mut p = does.split(':').skip(2);
            let (Some(name), Some(i), Ok(Some(all))) = (p.next(), p.next().and_then(|i| i.parse().ok()), w.closest(".join")) else { return };
            DRAG.replace(Some((all, name.into(), i, f64::from(e.client_x()), f64::from(e.client_y()), false)));
        });
        listen(&d, "pointermove", true, |e| {
            let e: PointerEvent = e.unchecked_into();
            DRAG.with_borrow_mut(|d| {
                let Some((all, _, i, x, y, on)) = d else { return };
                let (nx, ny) = (f64::from(e.client_x()), f64::from(e.client_y()));
                if !*on && ((nx - *x).abs() < 8. || (nx - *x).abs() < (ny - *y).abs()) { return }
                *on = true;
                let Ok(Some(svg)) = all.query_selector("svg:not(.disc)") else { return };
                let r = svg.get_bounding_client_rect();
                let (px, py) = ((nx - r.left()) / r.width().max(1.) * 100., ny - r.top());
                let a = *i * ROW + 25;
                if let Ok(Some(l)) = svg.query_selector(".loose") { let _ = l.set_attribute("d", &format!("M0 {a}C{0:.1} {a} {0:.1} {py:.1} {px:.1} {py:.1}", px / 2.)); }
                let _ = all.class_list().add_1("drags");
            });
        });
        for kind in ["pointerup", "pointercancel"] {
            listen(&d, kind, true, move |e| {
                let Some((all, name, i, _, _, on)) = DRAG.take() else { return };
                let e: PointerEvent = e.unchecked_into();
                let _ = all.class_list().remove_1("drags");
                if let Ok(Some(l)) = all.query_selector(".loose") { let _ = l.set_attribute("d", ""); }
                if !on || kind == "pointercancel" { return }
                let to = doc().element_from_point(e.client_x() as f32, e.client_y() as f32).and_then(|t| t.closest(".place").ok().flatten()).filter(|t| all.contains(Some(t)));
                if let Some(j) = to.and_then(|t| t.get_attribute("data-place")).and_then(|j| j.parse().ok()) { join(&name, i, j); }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};

    fn printer(slots: Value, units: Value) -> Printer {
        serde_json::from_value(json!({"id": "p1", "name": "Shed", "model": "K2 Plus", "family": "creality", "takes": "gcode", "online": true, "state": "idle", "can": ["start", "slots"], "slots": slots, "units": units})).unwrap()
    }
    fn cfs() -> Printer {
        printer(json!([{"id": "0-0", "label": "Spool holder", "material": "PLA", "color": "#FFFFFF", "external": true, "filled": true},
            {"id": "1-0", "label": "1A", "unit": "CFS", "material": "PLA", "name": "Hyper PLA", "color": "#FF0000", "percent": 3.0, "filled": true}, {"id": "1-1", "label": "1B", "unit": "CFS", "material": "PETG", "color": "#00FF00", "filled": true},
            {"id": "1-2", "label": "1C", "unit": "CFS", "filled": false}, {"id": "1-3", "label": "1D", "unit": "CFS"}]), json!([{"kind": "cfs", "label": "CFS", "slots": 4}]))
    }
    fn wants() -> Vec<Filament> { ["#FF0000", "#00FF00"].map(|c| Filament { material: "PLA".into(), color: c.into(), slot: None }).to_vec() }

    #[test]
    fn a_picture_and_its_words() {
        let (p, f, used) = (cfs(), wants(), [true, true]);
        let slots = [Some("1-0".to_string()), Some("1-1".to_string())];
        let mut t = Touch::default();
        let h = feeds(&p, &f, &used, &[40., 0.], &slots, &t, "net-slot", None);
        sound(&h);
        assert!(!h.contains("Holder"), "with two filaments the holder cannot feed them");
        assert!(h.contains(r#"aria-label="Filament 1, PLA, 40 g. Comes from slot 1A""#) && h.contains(r#"aria-label="Slot 1A, Hyper PLA, 3 %. For filament 1""#), "{h}");
        assert!(h.contains(r#"aria-label="Slot 1C, empty""#) && h.contains(r#"aria-label="Slot 1D, unknown""#));
        assert_eq!((h.matches(r#"class="line""#).count(), h.matches(r#"class="want wrong""#).count()), (2, 1));
        assert!(h.contains("Slot 1A may run out: 40 g needed, about 30 g left.") && h.contains("Slot 1B has PETG, the plate wants PLA."));
        // another material needs a yes, and only this one
        assert!(!complete(&p, &f, &used, &slots, &t));
        t.yes.push(words_of(&p, &f, &used, &[40., 0.], &slots, 1, 0).unwrap());
        assert!(complete(&p, &f, &used, &slots, &t));
        assert!(feeds(&p, &f, &used, &[], &slots, &t, "net-slot", None).contains(" checked"));
        assert!(!complete(&p, &f, &used, &[Some("1-1".into()), Some("1-1".into())], &t), "the first filament was not asked about");
        assert!(!complete(&p, &f, &used, &[Some("1-0".into()), None], &t) && !complete(&p, &f, &used, &[Some("1-0".into()), Some("1-2".into())], &t));
        // one filament may come from the holder
        let h = feeds(&p, &f[..1], &[true], &[], &[Some("0-0".into())], &Touch::default(), "x", None);
        assert!(h.contains("Comes from the spool holder") && h.contains("<b>Holder</b>"), "{h}");
        for hostile in ["<b>", "\"><i>"] {
            let q = printer(json!([{"id": hostile, "label": hostile, "material": hostile, "name": hostile, "color": hostile, "filled": true}]), json!([]));
            sound(&feeds(&q, &[Filament { material: hostile.into(), color: hostile.into(), slot: None }], &[true], &[], &[Some(hostile.into())], &Touch::default(), "x", None));
        }
    }

    #[test]
    fn spools_and_units_are_drawn() {
        for (colors, hang) in [(vec!["#FF0000".to_string()], Hang::Loaded), (vec!["#FF0000".into(), "#00FF00".into(), "#0000FF".into()], Hang::Loaded), (vec![], Hang::Empty), (vec![], Hang::Unknown), (vec![], Hang::Loaded)] {
            let h = disc(&colors, 0.4, hang);
            sound(&h);
            assert_eq!(h.matches(r#"class="part""#).count(), colors.len().saturating_sub(1));
        }
        for look in [None, Some(Look::Box), Some(Look::Arms), Some(Look::Single), Some(Look::Tools)] { for n in [1, 4, 8, 16] { let h = drawing(look, n); sound(&h); assert!(!h.contains("NaN") && !h.contains("--"), "{h}"); } }
        assert_eq!((ink("#FFFFFF"), ink("#101010"), ink("nonsense")), ("#000", "#fff", "#fff"));
    }

    #[test]
    fn the_unit_is_chosen_once() {
        let mut s = sample();
        s.choice.model = "Bambu Lab A1".into();
        assert!(has(&s).is_none() && row(&s).contains("Choose what feeds it"));
        let mut pick = vec![];
        for (id, want) in [("ams_lite", "ams_lite"), ("ams", "ams"), ("ams_ht", "ams,ams_ht"), ("ams_lite", "ams_lite"), ("ams_lite", ""), ("cfs", ""), ("ams", "ams"), ("none", "")] {
            touch(&s.choice.model, &mut pick, id);
            assert_eq!(pick.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(","), want, "{id}");
        }
        s.feeding.pick = vec![("ams".into(), 4, 3), ("ams_ht".into(), 1, 2)];
        let h = dialog(&s).1;
        sound(&h);
        assert!(h.contains("takes up to 4 units") && h.contains(r#"data-do="feed:ok" disabled"#) && h.contains("How many AMS HT?"));
        s.feeding.pick = vec![("ams_lite".into(), 4, 1)];
        assert!(dialog(&s).1.contains("The printer is told the slots when the print starts.") && !dialog(&s).1.contains("disabled"));
        s.choice.units.insert(s.choice.model.clone(), "ams_lite*1".into());
        assert!(row(&s).contains("1 AMS lite"));
        s.choice.units.insert(s.choice.model.clone(), "none".into());
        assert!(row(&s).contains("None, one spool on the holder"));
        // what the presets say counts more than an old choice
        s.choice.model = "Prusa CORE One INDX 8T".into();
        s.choice.units.insert(s.choice.model.clone(), "mmu3*1".into());
        assert!(row(&s).contains("8 tools"));
        s.choice.model = "Creality Ender-3 V3".into();
        assert_eq!(row(&s), "", "nothing to choose");
    }

    #[test]
    fn what_the_station_tells_is_asked_about_once() {
        let mut s = sample();
        s.choice.model = "Creality K2 Plus".into();
        assert!(question(&s).is_none());
        s.net.printers = vec![cfs()];
        s.net.link = Link::Open;
        assert_eq!(question(&s).as_deref(), Some("Your K2 Plus has 1 CFS with 2 spools. Use them?"));
        // its software, for what depends on it; never that of another model
        s.net.printers[0].firmware = "1.1.8.2".into();
        assert_eq!(firmware(&s), "1.1.8.2");
        s.choice.model = "Creality K1C".into();
        assert_eq!(firmware(&s), "");
        s.choice.model = "Creality K2 Plus".into();
        sound(&row(&s));
        sound(&asks(&s));
        // also in a low window, where the row about the unit is folded away
        assert!(asks(&s).contains("feed:use") && !row(&s).contains("feed:use"));
        s.choice.mode = "easy".into();
        let (folded, after) = { let h = crate::view::tests::panel_of(&s); let at = h.find("details folded").unwrap(); (h[at..].split_once("</button></div>").unwrap().0.to_string(), h) };
        assert!(folded.contains(r#"id="unit""#) && !folded.contains("unit-use") && after.contains("unit-use"));
        assert!(below(&s).contains("Take over what is loaded"));
        // the page has let the connection go: what was told last still counts
        (s.net.link, s.net.last) = (Link::Off, std::mem::take(&mut s.net.printers));
        assert!(question(&s).is_some() && below(&s).contains("Take over what is loaded"));
        (s.net.link, s.net.printers) = (Link::Open, std::mem::take(&mut s.net.last));
        s.feeding.later = question(&s).unwrap();
        assert!(question(&s).is_none());
        s.feeding.later.clear();
        s.choice.units.insert("Creality K2 Plus".into(), "cfs*1".into());
        assert!(question(&s).is_none());
        // what was taken over gets old when somebody changes a spool
        s.feeding.then = Some(("p1".into(), cfs().slots));
        assert!(!below(&s).contains("Other spools"));
        s.net.printers[0].slots[1].material = "ABS".into();
        assert!(below(&s).contains("Slot 1A had PLA, now it has ABS."));
        sound(&below(&s));
        s.choice.model = "Creality K2".into();
        assert!(question(&s).is_none() && !below(&s).contains("Take over") && !below(&s).contains("Other spools"), "another printer");
    }

    #[test]
    fn what_is_loaded_becomes_the_project() {
        let mut s = sample();
        s.feeding.known = [("Hyper PLA @K2 Plus-all", "PLA"), ("Generic PLA @K2 Plus-all", "PLA"), ("CR-PETG @K2 Plus-all", "PETG")].map(|k| (k.0.into(), k.1.into())).to_vec();
        s.feeding.taking = takes(&cfs(), &s.feeding.known, &[], &[json!({"name": "Mine <b>"})]);
        let got: Vec<_> = s.feeding.taking.iter().map(|t| (t.preset.as_str(), t.sure, t.on)).collect();
        assert_eq!(got, [("Hyper PLA @K2 Plus-all", true, true), ("CR-PETG @K2 Plus-all", true, true), ("Mine <b>", false, false)]);
        // a setting that is not switched on: only by its name
        let off = [("Hyper PLA @K2 Plus-all".to_string(), "PLA".to_string()), ("Generic PETG @K2 Plus-all".into(), "PETG".into())];
        let some = [("Generic PLA @K2 Plus-all".to_string(), "PLA".to_string())];
        let names: Vec<_> = takes(&cfs(), &some, &off, &[]).into_iter().map(|t| t.preset).collect();
        assert_eq!(names[..2], ["Hyper PLA @K2 Plus-all", "Generic PETG @K2 Plus-all"]);
        s.feeding.taking[2].on = true;
        let h = take_dialog(&s).1;
        sound(&h);
        assert!(h.contains("The printer does not know this one"));
        // what fits is only ticked, another name is told, and the list stands there when somebody has to choose
        assert_eq!((h.matches("fits</span>").count(), h.matches("<select").count(), h.matches(">Change</button>").count()), (1, 1, 2), "{h}");
        assert!(h.contains("Setting: CR-PETG"));
        s.feeding.taking[0].open = true;
        assert!(take_dialog(&s).1.contains(r#"<select id="take-as-0""#));
        assert_eq!(taken(&s.feeding)[0], json!({"name": "Hyper PLA @K2 Plus-all", "color": "#FF0000"}));
        assert_eq!((taken(&s.feeding).len(), &taken(&s.feeding)[2]["color"]), (3, &Value::Null));
        for t in &mut s.feeding.taking { t.on = false }
        assert!(take_dialog(&s).1.contains(r#"data-do="feed:take-ok" disabled"#));
    }

    /// For a card: the filaments of the plate at the places of their numbers, and by hand somewhere else.
    #[test]
    fn where_the_spools_belong() {
        let mut s = State::default();
        s.result = json!({"cost_facts": {"filaments": [{"slot": 1, "type": "PLA", "color": "#112233", "grams": 7.2}, {"slot": 3, "type": "PETG", "color": "#FF0000", "grams": 2.0}]}});
        assert!(!for_card(&s), "nothing is known about a unit");
        s.choice.model = "Creality K2 Plus".into();
        s.choice.units.insert("Creality K2 Plus".into(), "cfs*1".into());
        assert!(for_card(&s));
        start_card(&mut s);
        assert_eq!(s.feeding.card, [0, 2]);
        let (title, h) = card_dialog(&s);
        sound(&h);
        assert_eq!(title, "Where the spools belong");
        assert!(h.contains(r#"aria-label="Filament 1, PLA, 8 g. Comes from slot 1A""#) && h.contains(r#"aria-label="Filament 3, PETG, 2 g. Comes from slot 1C""#), "{h}");
        assert!(h.contains("at the printer's screen") && !h.contains("Another order"));
        hang(&mut s.feeding.card, 0, 2);
        assert_eq!(s.feeding.card, [2, 0], "they change places");
        hang(&mut s.feeding.card, 0, 3);
        assert_eq!(s.feeding.card, [3, 0]);
        hang(&mut s.feeding.card, 7, 1);
        assert_eq!(s.feeding.card, [3, 0]);
        // one filament needs no picture
        s.result["cost_facts"]["filaments"].as_array_mut().unwrap().pop();
        assert!(!for_card(&s));
    }

    #[test]
    fn many_empty_slots_wait_until_they_are_asked_for() {
        let mut p = cfs();
        let empty = |i: usize| Slot { id: format!("9-{i}"), label: format!("9{i}"), filled: Some(false), ..Slot::default() };
        let loaded = p.slots.iter().filter(|s| s.filled != Some(false)).count();
        p.slots.extend((0..8).map(empty));
        let (used, mut touch) = ([true, true], Touch::default());
        let h = feeds(&p, &[Filament::default(), Filament::default()], &used, &[], &[None, Some("9-3".into())], &touch, "net-slot", Some("blob:x"));
        assert_eq!(h.matches(r#"class="place""#).count(), loaded - usize::from(p.slots.iter().any(|s| s.external && s.filled != Some(false) && !s.beside)) + 1, "those with a spool, and the one that is chosen");
        assert!(h.contains("net-slot-all") && h.contains("plate-shot"), "room for two rows");
        assert!(!feeds(&p, &vec![Filament::default(); 4], &[true; 4], &[], &vec![None; 4], &touch, "net-slot", Some("blob:x")).contains("plate-shot"), "no room");
        touch.all = true;
        let h = feeds(&p, &[Filament::default(), Filament::default()], &used, &[], &[None, None], &touch, "net-slot", Some("blob:x"));
        assert!(h.contains(r#"<img class="plate-shot" src="blob:x""#), "room below two filaments");
        assert_eq!(drawn(&p, &used, &[], &touch).len(), offered(&p, &used).len());
    }

    #[test]
    fn the_order_of_the_file() {
        let mut order = vec![0, 1, 2, 3];
        swap(&mut order, 0, 2);
        assert_eq!(order, [2, 1, 0, 3]);
        swap(&mut order, 0, 0);
        assert_eq!(order, [0, 1, 2, 3], "and back");
        swap(&mut order, 9, 1); swap(&mut order, 1, 9);
        assert_eq!(order, [0, 1, 2, 3]);
        let mut s = sample();
        s.choice.model = "Prusa MK4S MMU3".into();
        s.presets["filaments"] = json!([{"name": "A", "label": "Generic PLA", "type": "PLA", "color": "#101010"}, {"name": "B", "label": "Generic PETG", "type": "PETG", "color": "#FFFFFF"}]);
        assert!(below(&s).contains("Filaments and slots") && below(&s).contains("filament 1 comes from slot 1"));
        s.feeding.order = vec![1, 0];
        let h = order_dialog(&s).1;
        sound(&h);
        assert!(h.contains(r#"aria-label="Slot 1, PETG. For filament 2""#) && h.contains(r#"aria-label="Slot 5, free""#) && h.contains("Slice again with this order") && !h.contains("order-ok\" disabled"), "{h}");
        s.feeding.order = vec![0, 1];
        assert!(order_dialog(&s).1.contains(r#"data-do="feed:order-ok" disabled"#));
    }
}
