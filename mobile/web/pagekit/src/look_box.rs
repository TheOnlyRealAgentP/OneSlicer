//! "Look": presets as small pictures of the program, one's own looks, and the builder beside the page. What a look is and what follows from it is
//! decided in lookkit/src/theme.rs, the same as in the app; here it is shown, kept and handed on.
use crate::{draw::icon, scheme::Lines, state::{Choice, State}, theme::{self, Letters, Theme}, words::escape as esc};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// What is kept beside the chosen look.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Looks {
    pub mine: Vec<Theme>,
    /// the look for the dark hours, where day and night have one of their own
    pub night: String,
    /// from and to which hour it is light
    pub dawn: u8,
    pub dusk: u8,
}
impl Default for Looks { fn default() -> Self { Looks { mine: vec![], night: String::new(), dawn: 7, dusk: 19 } } }

/// What the open box shows; nothing of it is kept.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// which half is being chosen where light and dark change by themselves
    pub night: Option<bool>,
    /// steps back in the builder, and what was changed last: one step is one thing, not every dot of a slider
    pub past: Vec<Theme>,
    pub last: String,
    /// the colors as they are now
    pub dark: bool,
    pub said: String,
}

pub fn light_at(hour: u32, dawn: u8, dusk: u8) -> bool { let (h, a, b) = (hour, u32::from(dawn), u32::from(dusk)); if a <= b { h >= a && h < b } else { h >= a || h < b } }

impl Choice {
    /// light and dark change by themselves: with the device, or by the clock
    pub fn turns(&self) -> bool { self.shade == "device" || self.shade == "clock" }
    pub fn look_id(&self, dark: bool) -> &str { let id = if dark && self.turns() && !self.looks.night.is_empty() { &self.looks.night } else { &self.scheme }; if id.is_empty() { "graphite" } else { id } }
    pub fn look(&self, dark: bool) -> Theme { let id = self.look_id(dark); self.looks.mine.iter().find(|t| t.id == id).cloned().or_else(|| theme::preset(id)).unwrap_or_else(|| theme::preset("graphite").unwrap_or_default()) }
    fn free(&self) -> String { format!("m{}", self.looks.mine.iter().filter_map(|t| t.id.strip_prefix('m')?.parse::<u32>().ok()).max().unwrap_or(0) + 1) }
    /// One touch changes everything at once; dark stays dark and light stays light.
    pub fn choose(&mut self, id: &str, night: bool) {
        if self.turns() { if night { self.looks.night = id.into(); } else { if self.looks.night.is_empty() { self.looks.night = if self.scheme.is_empty() { "graphite".into() } else { self.scheme.clone() }; } self.scheme = id.into(); } return }
        self.scheme = id.into();
    }
    pub fn add_look(&mut self, from: Theme, name: &str) -> String { let id = self.free(); let begun = if from.from.is_empty() { from.id.clone() } else { from.from.clone() }; self.looks.mine.push(Theme { from: begun, id: id.clone(), name: name.into(), note: String::new(), ..from }.sound()); id }
}

/// Everything of a look beside its colors, for the style sheet.
pub fn form(t: &Theme) -> String {
    let c = t.corner;
    format!("--r:{c}px;--rm:{}px;--rc:{}px;--rs:{}px;--lw:{}px;--iw:{};--rows:{};{}", (c / 2.).min(5.), c * 4. / 3., (c * 2.).clamp(6., 28.), t.line, t.icons, [0.86, 1., 1.14][usize::from(t.rows.min(2))],
        match t.letters { Letters::Sans => "", Letters::Narrow => "--face:PlexNarrow, Plex, system-ui, sans-serif;", Letters::Mono => "--face:PlexMono, ui-monospace, monospace;" })
}

/// The small picture in the colors of its own look, not in those of the page.
fn picture(t: &Theme, dark: bool) -> String { theme::svg(t, dark, 240., 150., &format!("look-{}-{}", t.id, u8::from(dark))) }

/// The box with all looks.
pub fn all(s: &State) -> String {
    let (c, v) = (&s.choice, &s.look); let dark = if c.turns() { v.night.unwrap_or(v.dark) } else { v.dark }; let chosen = c.look_id(dark);
    let mut o = format!(r#"<div class="looks"><div class="seg shades" role="radiogroup" aria-label="Light or dark">{}</div>"#, [("dark", "Dark"), ("light", "Light"), ("device", r#"<u>As the device</u><u class="brief">Device</u>"#), ("clock", r#"<u>By the clock</u><u class="brief">Clock</u>"#)].map(|(id, n)| format!(r#"<label><input type="radio" name="shades" id="shade-{}" data-do="shaded:{id}"{}><span>{n}</span></label>"#, id, if c.shade == id || c.shade.is_empty() && id == "device" { " checked" } else { "" })).concat());
    if c.turns() {
        let _ = write!(o, r#"<div class="when"><div class="seg" role="radiogroup" aria-label="Which look is chosen">{}</div>"#, [(false, "By day"), (true, "By night")].map(|(n, t)| format!(r#"<label><input type="radio" name="half" id="half-{}" data-do="look:half:{n}"{}><span>{t}</span></label>"#, if n { "night" } else { "day" }, if n == dark { " checked" } else { "" })).concat());
        if c.shade == "clock" { let _ = write!(o, r#"<label>Light from <select id="dawn" data-do="look:dawn">{}</select></label><label>to <select id="dusk" data-do="look:dusk">{}</select></label>"#, hours(c.looks.dawn), hours(c.looks.dusk)); }
        o += "</div>";
    }
    let card = |t: &Theme, more: bool| {
        let d = dark;
        let (id, name) = (esc(&t.id), esc(&t.name));
        format!(r#"<div class="look{}"><label class="card"><input type="radio" name="look" id="look-{id}" data-do="look:pick:{id}"{}>{}<b>{name}</b></label>{}</div>"#, if more { " own" } else { "" }, if t.id == chosen { " checked" } else { "" }, picture(t, d),
            if more { format!(r#"<div class="with">{}{}{}{}</div>"#, act(&format!("look-edit-{id}"), &format!("look:edit:{id}"), "pencil", &format!("Change {name}")), act(&format!("look-copy-{id}"), &format!("look:copy:{id}"), "copies", &format!("Copy {name}")), act(&format!("look-save-{id}"), &format!("look:save:{id}"), "share", &format!("Save {name} as a file")), act(&format!("look-drop-{id}"), &format!("look:drop:{id}"), "trash", &format!("Delete {name}"))) } else { String::new() })
    };
    let _ = write!(o, r#"<div class="cards-of" role="radiogroup" aria-label="Ready-made looks">{}</div><h3>My looks</h3><div class="cards-of" role="group" aria-label="My looks">{}<div class="make"><b>Make your own</b><span>Begins as a copy of {}.</span>{}{}<input type="file" id="look-file" accept=".json" hidden></div></div>{}</div>"#,
        theme::presets().iter().map(|t| card(t, false)).collect::<String>(), c.looks.mine.iter().map(|t| card(t, true)).collect::<String>(), esc(&c.look(dark).name), crate::tools::wide("look-make", "look:make", "plus", "Begin"), crate::tools::wide("look-open", "look:open", "folder", "Open a file"),
        if v.said.is_empty() { String::new() } else { format!(r#"<p class="hint">{}<span>{}</span></p>"#, icon("info"), esc(&v.said)) });
    o
}
fn act(id: &str, does: &str, ic: &str, name: &str) -> String { format!(r#"<button class="square" id="{id}" data-do="{does}" aria-label="{name}" title="{name}">{}</button>"#, icon(ic)) }
fn hours(now: u8) -> String { (0..24).map(|h| format!(r#"<option value="{h}"{}>{h}:00</option>"#, if h == now { " selected" } else { "" })).collect() }

/// The builder, beside the page: every change is seen where it counts.
pub fn builder(s: &State) -> String {
    let t = s.choice.look(s.look.dark); let dark = s.look.dark;
    if !t.id.starts_with('m') || theme::preset(&t.id).is_some() { return String::new() }
    let color = |key: &str, name: &str, about: &str, now: Option<&String>, none: &str| {
        let value = now.cloned().unwrap_or_else(|| match key { "part" => "#B9BFC6".into(), "sky" => t.tint.clone(), _ => t.main.clone() });
        format!(r#"<label class="tone"><input type="color" id="look-{key}" data-do="look-live:{key}" value="{}"><span><b>{name}</b><small>{}</small></span></label>{}"#, value.to_lowercase(), if now.is_none() { none } else { about },
            if now.is_some() && !none.is_empty() { format!(r#"<button class="quiet none" id="look-none-{key}" data-do="look:none:{key}">{none}</button>"#) } else { String::new() })
    };
    let slide = |key: &str, name: &str, v: f64, from: f64, to: f64, step: f64, ends: (&str, &str)| format!(r#"<label class="slide ends"><span>{}<em>{name}</em><b>{}</b></span><input type="range" id="look-{key}" data-do="look-live:{key}" min="{from}" max="{to}" step="{step}" value="{v}" aria-label="{name}"></label>"#, ends.0, ends.1);
    let base = theme::preset(&t.from).unwrap_or_default();
    let from_preset = |key: &str, name: &str, v: f64, was: f64, ends: (&str, &str)| { let s = theme::to_slide(v, was); format!(r#"<label class="slide ends"><span>{}<em>{name}{}</em><b>{}</b></span><input type="range" id="look-{key}" data-do="look-live:{key}" min="-1" max="1" step="0.1" value="{s}" aria-label="{name}" aria-valuetext="{}"></label>"#, ends.0, if s == 0. { ": as the preset" } else { "" }, ends.1, if s == 0. { "as the preset".into() } else { format!("{:.0} % to {}", s.abs() * 100., if s < 0. { ends.0 } else { ends.1 }) }) };
    let pick = |key: &str, name: &str, now: &str, l: &[(&str, &str)]| format!(r#"<div class="line">{name}<div class="seg" role="radiogroup" aria-label="{name}">{}</div></div>"#, l.iter().map(|(v, n)| format!(r#"<label><input type="radio" name="look-{key}" id="look-{key}-{v}" data-do="look:set:{key}:{v}"{}><span>{n}</span></label>"#, if *v == now { " checked" } else { "" })).collect::<String>());
    let word = |v: &dyn erased::Word| v.word();
    let notes: String = t.notes(dark).iter().map(|n| format!(r#"<p class="hint">{}<span>{n}</span></p>"#, icon("info"))).collect();
    let lines: String = [(Lines::Standard, "standard", "Standard", "Each kind of line has its own hue"), (Lines::Safe, "safe", "Safe for color blindness", "Apart also without red, green or blue"), (Lines::Vivid, "vivid", "Vivid", "Louder, for bright rooms"), (Lines::Soft, "soft", "Soft", "Quieter, close to each other")].into_iter().map(|(l, id, name, about)| {
        let r = Theme { lines: l, ..t.clone() }.colors(dark);
        format!(r#"<label class="card lines-of"><input type="radio" name="look-lines" id="look-lines-{id}" data-do="look:set:lines:{id}"{}><span><b>{name}</b><small>{about}</small></span><i>{}</i></label>"#, if t.lines == l { " checked" } else { "" }, [r.pathOuter, r.pathInner, r.pathSolid, r.pathInfill, r.pathBridge, r.pathSupport].map(|c| format!(r#"<s style="background:{}"></s>"#, c.hex())).concat())
    }).collect();
    format!(r#"<div class="builder"><div class="row-of"><input id="look-name" data-do="look-live:name" value="{}" maxlength="32" aria-label="Name" autocomplete="off"><button class="square" id="look-back" data-do="look:back" aria-label="Back one step" title="Back one step"{}>{}</button></div>{notes}
<h3>Colors</h3>{}{}{}{}{}{}
<h3>Shape and letters</h3>{}{}{}{}{}<p class="q">The size of the text follows the zoom of your browser.</p>
<h3>3D view</h3>{}{}{}
<h3>Lines in the preview</h3>{lines}
<p class="answers"><button id="look-save" data-do="look:save:{}">Save as a file</button><button id="look-all" data-do="look">All looks</button></p></div>"#,
        esc(&t.name), if s.look.past.is_empty() { " disabled" } else { "" }, icon("undo"),
        color("main", "Main color", "The button that matters most", Some(&t.main), ""), color("second", "Marks", "What is chosen, and links", t.second.as_ref(), "As the main color"), color("tint", "Ground", "The tint of all surfaces", Some(&t.tint), ""),
        from_preset("warmth", "Warmth", t.warmth, base.warmth, ("Cool", "Warm")), from_preset("level", "Brightness", t.level, base.level, if dark { ("Black", "Raised") } else { ("Dim", "White") }), from_preset("contrast", "Contrast", t.contrast.min(1.), base.contrast.min(1.), ("Soft", "Strong")),
        slide("corner", "Corners", t.corner, 0., 16., 1., ("Square", "Round")), slide("line", "Outlines", t.line, 1., 3., 0.25, ("Thin", "Thick")), slide("icons", "Icons", t.icons, 0.7, 1.5, 0.1, ("Thin", "Thick")),
        pick("rows", "Rows", &t.rows.to_string(), &[("0", "Compact"), ("1", "Normal"), ("2", "Large")]), pick("letters", "Letters", &word(&t.letters), &[("sans", "Plain"), ("narrow", "Narrow"), ("mono", "Typewriter")]),
        color("sky", "Sky", "What the background turns into", t.sky.as_ref(), "Plain background"), slide("grid", "Grid on the plate", t.grid, 0., 2., 0.1, ("None", "Strong")), color("part", "Parts", "Until they have a filament with a color", t.part.as_ref(), "Gray"), esc(&t.id))
}
mod erased {
    /// how serde writes a word of the look
    pub trait Word { fn word(&self) -> String; }
    impl Word for crate::theme::Letters { fn word(&self) -> String { serde_json::to_value(self).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default() } }
}

/// One value of a look, as the builder gives it.
pub fn with(t: &Theme, key: &str, value: &str) -> Theme {
    let known = t.lines();
    let text: String = known.lines().map(|l| if l.split_once('=').is_some_and(|(k, _)| k == key) { format!("{key}={}\n", value.replace(['\n', '\r'], " ")) } else { format!("{l}\n") }).collect();
    theme::from_lines(&text)
}

#[cfg(target_arch = "wasm32")]
pub use run::{act as acted, live, read_file};
#[cfg(target_arch = "wasm32")]
mod run {
    use super::*;
    use crate::{page::{dark, dialog as open_box, download, el, recolor, recolor_now, render, with as app}, state::Dialog};
    use wasm_bindgen::{JsCast, JsValue};

    fn change(f: impl FnOnce(&mut Theme)) {
        app(|a| { let d = a.s.look.dark; let id = a.s.choice.look_id(d).to_string(); if let Some(t) = a.s.choice.looks.mine.iter_mut().find(|t| t.id == id) { f(t) } });
    }
    fn put(key: &str, value: &str) {
        // these three sliders are measured from the preset the look began as
        let value = &app(|a| { let t = a.s.choice.look(a.s.look.dark); let b = theme::preset(&t.from).unwrap_or_default(); match (key, value.parse::<f64>()) { ("warmth", Ok(s)) => theme::from_slide(s, b.warmth).to_string(), ("level", Ok(s)) => theme::from_slide(s, b.level).to_string(), ("contrast", Ok(s)) => theme::from_slide(s, b.contrast.min(1.)).to_string(), _ => value.to_string() } });
        app(|a| { let t = a.s.choice.look(a.s.look.dark); if a.s.look.last != key { a.s.look.past.push(t); if a.s.look.past.len() > 100 { a.s.look.past.remove(0); } a.s.look.last = key.into(); } });
        change(|t| *t = super::with(t, key, value));
    }
    /// while a slider is dragged or a color chosen: only the colors follow, the box stays as it is
    pub fn live(key: &str, value: &str, done: bool) { put(key, value); if done { recolor() } else { recolor_now() } }

    pub fn act(what: &str, value: &str) {
        let (verb, rest) = what.split_once(':').unwrap_or((what, "")); let now = dark();
        match verb {
            "" => { app(|a| { a.s.look.dark = now; a.s.look.night = None; a.s.look.said.clear(); }); open_box(Some(Dialog::Look)) }
            "half" => { app(|a| a.s.look.night = Some(rest == "true")); render() }
            "dawn" | "dusk" => { let h = value.parse().unwrap_or(7); app(|a| if verb == "dawn" { a.s.choice.looks.dawn = h } else { a.s.choice.looks.dusk = h }); recolor() }
            "pick" => { app(|a| { let night = a.s.look.night.unwrap_or(now); a.s.choice.choose(rest, night) }); recolor() }
            "make" | "copy" => {
                app(|a| { let night = a.s.look.night.unwrap_or(now); let from = if verb == "copy" { a.s.choice.looks.mine.iter().find(|t| t.id == rest).cloned() } else { None }.unwrap_or_else(|| a.s.choice.look(night)); let name = if verb == "copy" { format!("{} 2", from.name) } else { format!("My look {}", a.s.choice.looks.mine.len() + 1) }; let id = a.s.choice.add_look(from, &name); a.s.choice.choose(&id, night); a.s.look.past.clear(); a.s.look.last.clear(); });
                recolor(); open_box(Some(Dialog::LookOwn))
            }
            "edit" => { act(&format!("pick:{rest}"), ""); app(|a| { a.s.look.past.clear(); a.s.look.last.clear(); }); open_box(Some(Dialog::LookOwn)) }
            "drop" => { app(|a| { let c = &mut a.s.choice; c.looks.mine.retain(|t| t.id != rest); if c.scheme == rest { c.scheme = "graphite".into() } if c.looks.night == rest { c.looks.night.clear() } }); recolor() }
            "save" => if let Some(t) = app(|a| a.s.choice.looks.mine.iter().find(|t| t.id == rest).cloned()) { let name: String = t.name.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect(); let _ = download(&JsValue::from_str(&t.write()), &format!("{}.look.json", if name.trim_matches('-').is_empty() { "look" } else { name.trim_matches('-') })); },
            "open" => if let Some(i) = el("look-file") { i.unchecked_into::<web_sys::HtmlElement>().click() },
            "set" => if let Some((k, v)) = rest.split_once(':') { put(k, v); recolor() },
            "none" => { put(rest, ""); recolor() }
            "back" => { if let Some(old) = app(|a| { a.s.look.last.clear(); a.s.look.past.pop() }) { change(|t| *t = Theme { id: t.id.clone(), ..old }); } recolor() }
            _ => {}
        }
    }
    /// a look out of a file: it goes among one's own, and is on at once
    pub fn read_file(text: &str) {
        match theme::read(text) {
            Ok(t) => { let (now, light, name) = (dark(), t.light, t.name.clone()); app(|a| { let night = a.s.look.night.unwrap_or(now); let id = a.s.choice.add_look(t, &name); a.s.choice.choose(&id, night); if !a.s.choice.turns() { a.s.choice.shade = if light { "light" } else { "dark" }.into(); } a.s.look.said.clear(); }); recolor() }
            Err(e) => { app(|a| a.s.look.said = e.into()); render() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};

    #[test]
    fn the_box_and_the_builder_are_sound() {
        let mut s = sample();
        for shade in ["dark", "light", "", "device", "clock"] { s.choice.shade = shade.into(); for dark in [true, false] { s.look.dark = dark; let h = all(&s); sound(&h); assert_eq!(h.matches(r#"name="look""#).count(), 16); assert_eq!(h.matches(" checked").count(), if s.choice.turns() { 3 } else { 2 }); } }
        assert!(builder(&s).is_empty(), "nothing of one's own is chosen");
        for t in theme::presets() { let id = s.choice.add_look(t, "<b>\"mine\""); s.choice.shade = "dark".into(); s.choice.choose(&id, false); for dark in [true, false] { s.look.dark = dark; let h = builder(&s); sound(&h); assert!(!h.contains("<b>\"") && h.contains("look-lines-safe")); } }
        sound(&all(&s));
    }

    #[test]
    fn a_choice_for_day_and_one_for_night() {
        let mut c = Choice { shade: "clock".into(), scheme: "graphite".into(), ..Choice::default() };
        c.choose("arctic", false);
        assert_eq!((c.look_id(false), c.look_id(true)), ("arctic", "graphite"));
        c.choose("midnight", true);
        assert_eq!((c.look_id(false), c.look_id(true), c.shade.as_str()), ("arctic", "midnight", "clock"));
        // fixed: dark stays dark
        c.shade = "dark".into(); c.choose("paper", false);
        assert_eq!((c.look_id(true), c.look_id(false), c.shade.as_str()), ("paper", "paper", "dark"));
        for (h, light) in [(6, false), (7, true), (18, true), (19, false), (0, false)] { assert_eq!(light_at(h, 7, 19), light, "{h}"); }
        assert!(light_at(23, 20, 4) && light_at(2, 20, 4) && !light_at(12, 20, 4));
    }

    #[test]
    fn what_was_kept_before_is_read() {
        let c: Choice = serde_json::from_str(r#"{"scheme":"forest","shade":"light"}"#).unwrap();
        assert_eq!((c.look(false).id.as_str(), c.looks.dawn), ("forest", 7));
        let gone: Choice = serde_json::from_str(r#"{"scheme":"m9"}"#).unwrap();
        assert_eq!(gone.look(true).id, "graphite");
        let t = with(&theme::preset("neon").unwrap(), "corner", "12");
        assert_eq!((t.corner, t.main.as_str()), (12., "#FF4FC3"));
        assert_eq!(with(&t, "sky", "").sky, None);
        assert_eq!(with(&t, "letters", "mono").letters, Letters::Mono);
        assert!(form(&t).contains("--r:12px"));
    }
}
