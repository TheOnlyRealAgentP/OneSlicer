//! The keyboard shortcuts of the app, in the page. Which key means what comes from the engine (`shortcuts.table`, `shortcuts.pages`), so both are the
//! same; here is what each of them does in the page. Those the page has nothing for, and those a browser keeps for itself, are not in the list.
use crate::{state::State, words::escape as esc};
use serde_json::Value;
use std::fmt::Write;

/// said after "Delete All", until something is there again
pub const EMPTIED: &str = "Everything was removed";

/// What the page does with a shortcut: `Act` is what a press on a control with this order would do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Act(&'static str),
    Tool(&'static str),
    View(&'static str),
    Brush(&'static str),
    /// a command of the engine about what is chosen
    Chosen(&'static str),
    Move(i32, i32),
    Turn(f64),
    Zoom(f64),
    Layer(i64),
    Moves(i64),
    Search,
    List,
}

/// `None`: the page has nothing for it, or the browser keeps this key. Ctrl+0 is one of those: it brings the size of the letters back.
pub fn does(key: &str) -> Option<Does> {
    use Does::*;
    Some(match key {
        "import_model" | "open_project" => Act("open"),
        "save_project" | "save_project_as" => Act("save-project"),
        "export_sliced_file" => Act("save"),
        "print_plate" => Act("net:start"),
        "search" => Search,
        "keyboard_shortcuts" => List,
        "view_top" => View("top"), "view_bottom" => View("bottom"), "view_front" => View("front"), "view_rear" => View("rear"), "view_left" => View("left"), "view_right" => View("right"),
        "view_plate" => View("plate"),
        "select_all" => Chosen("selection.all"), "select_all_plates" => Chosen("all plates"), "copy" => Chosen("clipboard.copy"), "cut" => Chosen("clipboard.cut"), "paste" => Chosen("clipboard.paste"),
        "add_instance" => Chosen("one more"), "remove_instance" => Chosen("one less"), "toggle_printable" => Chosen("printable"),
        "undo" => Act("undo"), "redo" => Act("redo"), "delete_selected" => Act("delete"), "delete_all" => Act("empty-plate"), "clone_selected" => Act("copy"),
        "arrange" => Act("arrange"), "orient" => Act("laydown"),
        "move_selection_left" => Move(-1, 0), "move_selection_right" => Move(1, 0), "move_selection_up" => Move(0, 1), "move_selection_down" => Move(0, -1),
        "rotate_selection_left" => Turn(45.), "rotate_selection_right" => Turn(-45.),
        "gizmo_move" => Tool("Move"), "gizmo_rotate" => Tool("Rotate"), "gizmo_scale" => Tool("Scale"), "gizmo_flatten" => Tool("Lay on face"), "gizmo_cut" => Tool("Cut"), "gizmo_mesh_boolean" => Tool("Mesh boolean"),
        "gizmo_fdm_supports" => Tool("Support painting"), "gizmo_seam" => Tool("Seam painting"), "gizmo_mmu_segmentation" => Tool("Color painting"), "gizmo_emboss" => Tool("Text shape"), "gizmo_measure" => Tool("Measure"),
        "gizmo_fuzzy_skin" => Tool("Fuzzy skin painting"), "gizmo_displacement" => Tool(crate::texture::TOOL), "gizmo_brim_ears" => Tool("Brim ears"), "gizmo_assembly" => Tool("Assemble"),
        "paint_tool_circle" => Brush("circle"), "paint_tool_sphere" => Brush("sphere"), "paint_tool_height_range" => Brush("height_range"), "paint_tool_fill" => Brush("smart_fill"), "paint_tool_gap_fill" => Brush("gap_fill"),
        "zoom_in" => Zoom(1.2), "zoom_out" => Zoom(1. / 1.2),
        "layer_slider_up" => Layer(1), "layer_slider_down" => Layer(-1), "moves_slider_left" => Moves(-1), "moves_slider_right" => Moves(1), "moves_slider_start" => Moves(i64::MIN), "moves_slider_end" => Moves(i64::MAX),
        _ => return None,
    })
}
/// The page's own words, where the desktop's name something that is called differently here. Empty: the same as another one, not listed.
fn words(key: &str) -> Option<String> {
    Some(match key {
        "open_project" => "Open a model or a project", "import_model" | "save_project_as" => "", "save_project" => "Save the project", "export_sliced_file" => "Save the print file", "print_plate" => "Print", "search" => "Find a setting",
        "keyboard_shortcuts" => "This list",
        "view_top" => "View from above", "view_bottom" => "View from below", "view_front" => "View from the front", "view_rear" => "View from behind", "view_left" => "View from the left", "view_right" => "View from the right", "view_plate" => "The whole plate",
        "select_all" => "Choose all parts of this plate", "select_all_plates" => "Choose all parts of all plates", "copy" => "Copy", "cut" => "Cut out, to paste it again", "paste" => "Paste", "delete_selected" => "Remove", "delete_all" => "Remove everything", "clone_selected" => "A copy beside it",
        "add_instance" => "One more of it", "remove_instance" => "One less of it", "toggle_printable" => "Print it, or leave it out", "arrange" => "Arrange", "orient" => "Lay flat",
        "move_selection_left" => "Move 10 mm to the left (with Shift 1 mm)", "move_selection_right" => "Move 10 mm to the right", "move_selection_up" => "Move 10 mm to the back", "move_selection_down" => "Move 10 mm to the front",
        "rotate_selection_left" => "Turn 45\u{b0} to the left", "rotate_selection_right" => "Turn 45\u{b0} to the right",
        "paint_tool_circle" => "Brush", "paint_tool_sphere" => "Ball", "paint_tool_height_range" => "Band", "paint_tool_fill" => "Fill", "paint_tool_gap_fill" => "Gaps",
        "layer_slider_up" => "One layer up (with Shift five)", "layer_slider_down" => "One layer down", "moves_slider_left" => "One move back (with Shift five)", "moves_slider_right" => "One move on", "moves_slider_start" => "To the first move of the layer", "moves_slider_end" => "To the last move of the layer",
        _ => {
            let Some(Does::Tool(t)) = does(key) else { return None };
            return crate::tools::TOOLS.iter().find(|x| x.0 == t).map(|x| x.1).or_else(|| crate::extra::head(t).map(|h| h.0)).map(|n| format!("Tool: {n}"));
        }
    }.into())
}
/// Is it there in the mode that is on, with this printer? Easy has no tools over the plate.
fn has(s: &State, d: Does) -> bool {
    use crate::{extra, state::Mode};
    let more = s.mode() != Mode::Easy;
    match d {
        Does::Tool("Color painting") => more && s.slots().len() > 1,
        Does::Tool(t) => more && (crate::tools::TOOLS.iter().any(|x| x.0 == t) || extra::tools().any(|x| x.0 == t && extra::level(s.mode()) >= extra::level(x.3))),
        Does::Brush(_) | Does::Moves(_) | Does::Search => more,
        _ => true,
    }
}

/// A shortcut that gets other keys: which, what was pressed, and what the engine says about it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edit {
    pub shortcut: i64,
    pub chord: String,
    pub label: String,
    pub status: String,
    pub error: bool,
    pub ok: bool,
}
/// Is it a sign, like "?" or "+"? Those come with Shift on some keyboards and without it on others.
pub fn is_sign(key: &str) -> bool {
    let mut c = key.chars();
    c.next().is_some_and(|x| x.is_ascii_graphic() && !x.is_ascii_alphanumeric()) && c.next().is_none()
}

/// The key as the engine writes it in its table: "77,2" is Ctrl+M (wxWidgets' numbers). `code`: the place of the key, for keyboards with other letters.
pub fn chord(key: &str, code: &str, ctrl: bool, alt: bool, shift: bool) -> Option<String> {
    let mut mods = i32::from(alt) + 2 * i32::from(ctrl) + 4 * i32::from(shift);
    let one = { let mut c = key.chars(); c.next().filter(|_| c.next().is_none()) };
    let place = |start: &str| code.strip_prefix(start).and_then(|t| t.chars().next());
    let n = match key {
        "Backspace" => 8, "Tab" => 9, "Enter" => 13, "Escape" => 27, " " => 32, "Delete" => 127, "End" => 312, "Home" => 313, "ArrowLeft" => 314, "ArrowUp" => 315, "ArrowRight" => 316, "ArrowDown" => 317, "Insert" => 322, "PageUp" => 366, "PageDown" => 367,
        _ => match one {
            Some(c) if c.is_ascii_alphabetic() => c.to_ascii_uppercase() as i32,
            // a keyboard with other letters: the place of the key counts
            Some(c) if c.is_alphabetic() => place("Key")? as i32,
            Some(_) if code.starts_with("Digit") => place("Digit")? as i32,
            Some(c) if c.is_ascii_digit() => c as i32,
            // a sign: the one that is typed, Shift is in it already
            Some(c) if c.is_ascii_graphic() => { mods &= !4; c as i32 }
            _ => return None,
        },
    };
    Some(format!("{n},{mods}"))
}
/// What the table says about a key.
#[derive(Debug, PartialEq)]
pub struct Found {
    pub key: String,
    /// taken with Shift (4) or Ctrl (2) on top: a larger or a finer step
    pub step: i64,
    /// a text field does something with this key itself
    pub text: bool,
}
pub fn find(table: &Value, contexts: &[&str], chord: &str) -> Option<Found> {
    contexts.iter().find_map(|c| { let m = &table[*c][chord]; Some(Found { key: m["key"].as_str()?.into(), step: m["step"].as_i64().unwrap_or(0), text: m["text"] == true }) })
}

/// The list of them: the engine's words, without what the page has not. `mac`: there Ctrl is the key with the clover leaf.
pub fn list(s: &State, pages: &Value, mac: bool) -> String {
    let mut o = String::from(r#"<div class="for shortcuts"><p class="q">Press the keys of a line to give it other ones. The browser keeps some for itself, such as Ctrl+N, Ctrl+T, Ctrl+W and Ctrl+Tab.</p>"#);
    let key = |k: &str| format!("<kbd>{}</kbd>", if mac && k == "Ctrl" { "\u{2318}".into() } else { esc(k) });
    let row = |o: &mut String, what: &str, keys: &[&str]| { let _ = write!(o, "<li><span>{}</span><span>{}</span></li>", esc(what), keys.iter().map(|k| key(k)).collect::<String>()); };
    let mut changed = false;
    for p in pages["pages"].as_array().into_iter().flatten() {
        let mut rows = String::new();
        for r in p["rows"].as_array().into_iter().flatten().filter(|r| r["key"].as_str().and_then(does).is_some_and(|d| has(s, d))) {
            let keys: Vec<&str> = r["keys"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let what = r["key"].as_str().and_then(words).unwrap_or_else(|| r["description"].as_str().unwrap_or("").to_string());
            let (n, own) = (r["shortcut"].as_i64().unwrap_or(-1), r["customized"] == true);
            changed |= own;
            if what.is_empty() || keys.is_empty() && !own { continue }
            let shown = if keys.is_empty() { "<i>none</i>".to_string() } else { keys.iter().map(|k| key(k)).collect() };
            let _ = write!(rows, r#"<li{}><span>{}</span><span><button class="its" id="key-{n}" data-do="keys:edit:{n}" aria-label="{}: {}. Give it other keys">{shown}</button>{}</span></li>"#, if own { r#" class="own-keys""# } else { "" }, esc(&what), esc(&what), if keys.is_empty() { "no keys".into() } else { esc(&keys.join(" ")) },
                if own { format!(r#"<button class="quiet square" id="key-{n}-back" data-do="keys:reset:{n}" aria-label="{}: the usual keys" title="The usual keys">{}</button>"#, esc(&what), crate::draw::icon("reset")) } else { String::new() });
            if let Some(e) = s.key_edit.as_ref().filter(|e| e.shortcut == n) {
                let _ = write!(rows, r#"<li class="press"><div><p role="status" aria-live="assertive"><b>{}</b></p><p class="{}">{}</p><p class="answers"><button id="key-take" data-do="keys:take"{}>Take it over</button><button id="key-none" data-do="keys:none">No keys</button><button id="key-cancel" data-do="keys:cancel">Cancel</button></p></div></li>"#,
                    if e.label.is_empty() { "Press the new keys now".into() } else { esc(&e.label) }, if e.error { "why" } else { "q" }, esc(&e.status).replace('\n', "<br>"), if e.ok { "" } else { " disabled" });
            }
        }
        if !rows.is_empty() { let _ = write!(o, "<h3>{}</h3><ul>{rows}</ul>", esc(match p["title"].as_str().unwrap_or("") { "Global" => "Everywhere", t => t })); }
    }
    let mut rows = String::new();
    for (what, keys) in [("Slice, and then save the print file", &["Ctrl", "Enter"][..]), ("Choose several parts", &["Ctrl", "press"]), ("The usual view", &["Home"]), ("Close a tool or a box", &["Esc"]), ("Turn the view, once Tab has reached the picture", &["Arrows"])] { row(&mut rows, what, keys); }
    if changed { rows += &format!("</ul>{}<ul>", crate::extra::button("keys-all", "keys:all", "All keys as usual", true)); }
    o + "<h3>Only in the page</h3><ul>" + &rows + "</ul></div>"
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, captured, learn, open, pressed};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{
        page::{act as press, call, dialog, doc, el, job, look, middle, refresh, remember, render, typing, window, with, with_note},
        state::{Dialog, Phase, Tab},
        words::{Notice, Tone},
    };
    use serde_json::json;
    use wasm_bindgen::JsCast;

    /// Asks the engine once for its table; keys of the person's own are put on first.
    pub async fn learn() -> Result<(), String> {
        let own = with(|a| a.s.choice.keys.clone());
        let t = if own.is_empty() { call("shortcuts.table", json!({})).await? } else { call("shortcuts.put", json!({"changed": own})).await? };
        with(|a| a.keys = t);
        Ok(())
    }
    pub fn open() {
        with(|a| a.s.key_edit = None);
        job("", async { let p = call("shortcuts.pages", json!({})).await?; with(|a| a.s.key_pages = p); dialog(Some(Dialog::Keys)); Ok(()) });
    }
    /// After a change: the table for the keys, the list, and what is kept for the next visit.
    async fn changed() -> Result<(), String> {
        let (t, own, p) = (call("shortcuts.table", json!({})).await?, call("shortcuts.changed", json!({})).await?, call("shortcuts.pages", json!({})).await?);
        with(|a| { a.keys = t; a.s.choice.keys = own.as_object().map(|o| o.clone().into_iter().collect()).unwrap_or_default(); a.s.key_pages = p; a.s.key_edit = None; });
        remember();
        dialog(Some(Dialog::Keys));
        Ok(())
    }
    fn give(shortcut: i64, chord: String) {
        // the engine asks when the keys belong to something else already
        job("", async move { call("shortcuts.apply", json!({"shortcut": shortcut, "chord": chord})).await?; changed().await });
    }
    /// The line that waits for keys is seen as a whole, also after the engine said something about them.
    fn in_sight() {
        if let Some(e) = doc().query_selector(".press").ok().flatten() { let o = web_sys::ScrollIntoViewOptions::new(); o.set_block(web_sys::ScrollLogicalPosition::Nearest); e.scroll_into_view_with_scroll_into_view_options(&o); }
    }
    pub fn act(rest: &str) {
        let (verb, rest) = rest.split_once(':').unwrap_or((rest, ""));
        let n: i64 = rest.parse().unwrap_or(-1);
        let now = with(|a| a.s.key_edit.clone());
        match (verb, now) {
            ("", _) => open(),
            ("edit", now) => {
                with(|a| a.s.key_edit = if now.is_some_and(|e| e.shortcut == n) { None } else { Some(Edit { shortcut: n, ..Edit::default() }) });
                render();
                in_sight();
                if with(|a| a.s.key_edit.is_some()) { wasm_bindgen_futures::spawn_local(async move { if let Ok(r) = call("shortcuts.capture_open", json!({"shortcut": n})).await { with(|a| if let Some(e) = &mut a.s.key_edit { if e.shortcut == n && e.chord.is_empty() { e.status = r["status"].as_str().unwrap_or("").into(); } }); render(); } }); }
            }
            ("take", Some(e)) if e.ok => give(e.shortcut, e.chord),
            ("none", Some(e)) => give(e.shortcut, String::new()),
            ("cancel", _) => { with(|a| a.s.key_edit = None); render() }
            ("reset", _) => job("", async move { call("shortcuts.reset", json!({"shortcut": n})).await?; changed().await }),
            ("all", _) => job("", async { call("shortcuts.put", json!({"changed": {}})).await?; changed().await }),
            _ => {}
        }
    }
    /// While new keys are waited for every key is for that: only Tab goes on, so that the buttons can be reached.
    pub fn captured(e: &web_sys::KeyboardEvent) -> bool {
        let Some(now) = with(|a| if a.s.dialog == Some(Dialog::Keys) { a.s.key_edit.clone() } else { None }) else { return false };
        let key = e.key();
        let (ctrl, plain) = (e.ctrl_key() || e.meta_key(), !(e.ctrl_key() || e.meta_key() || e.alt_key() || e.shift_key()));
        if key == "Tab" && !ctrl { return false }
        if key == "Escape" { with(|a| a.s.key_edit = None); render(); return true }
        // Enter and Space press the button that has the focus, unless they are what was meant: that is only the line itself
        if plain && (key == "Enter" || key == " ") {
            let on = doc().active_element().map(|x| x.id()).unwrap_or_default();
            if ["key-take", "key-none", "key-cancel"].contains(&on.as_str()) { return false }
            if key == "Enter" { if now.ok { give(now.shortcut, now.chord); } return true }
        }
        let Some((n, m)) = chord(&key, &e.code(), ctrl, e.alt_key(), e.shift_key()).and_then(|c| c.split_once(',').and_then(|(n, m)| Some((n.parse::<i64>().ok()?, m.parse::<i64>().ok()?)))) else { return true };
        wasm_bindgen_futures::spawn_local(async move {
            let Ok(r) = call("shortcuts.capture", json!({"shortcut": now.shortcut, "key": n, "mods": m, "char": is_sign(&key)})).await else { return };
            if r.is_null() { return }
            let t = |k: &str| r[k].as_str().unwrap_or("").to_string();
            with(|a| if let Some(e) = &mut a.s.key_edit { if e.shortcut == now.shortcut { (e.chord, e.label, e.status, e.error, e.ok) = (t("chord"), t("label"), t("status"), r["error"] == true, r["ok"] == true); } });
            render();
            in_sight();
        });
        true
    }
    fn order(what: &str) {
        press(what, "", &doc().document_element().unwrap());
    }
    fn any() -> bool {
        with(|a| (0..a.s.parts().len()).any(|i| a.s.chosen(i)))
    }
    /// Is this key one of them? Then it is done, or waits until what is being done now has ended.
    pub fn pressed(e: &web_sys::KeyboardEvent) -> bool {
        let (key, ctrl) = (e.key(), e.ctrl_key() || e.meta_key());
        let Some(chord) = chord(&key, &e.code(), ctrl, e.alt_key(), e.shift_key()) else { return false };
        let (tab, tool, free) = with(|a| (a.s.tab, a.s.tool.clone(), a.s.dialog.is_none() && a.s.phase == Phase::Ready && a.s.slicing.is_none()));
        if !free { return false }
        let prepare = tab == Tab::Prepare;
        let contexts: &[&str] = match tab { Tab::Preview => &["global", "preview"], Tab::Prepare if crate::tools::painting(&tool) => &["global", "painting", "plater"], Tab::Prepare | Tab::Design => &["global", "plater"], _ => return false };
        let found = with(|a| find(&a.keys, contexts, &chord));
        let on = doc().active_element();
        let (at, id) = on.as_ref().map_or(Default::default(), |x| (x.tag_name(), x.id()));
        // the picture was reached with Tab: who cannot use a mouse has no other way to turn it than these keys
        let looking = id == "view" && on.as_ref().is_some_and(|x| x.matches(":focus-visible").unwrap_or(false));
        let Some(f) = found else {
            if key != "Home" || !prepare || typing() || looking || ctrl || at == "INPUT" { return false }
            look(json!({"do": "view", "name": "iso"}));
            look(json!({"do": "zoom_to", "name": "plate"}));
            return true;
        };
        let Some(d) = does(&f.key).filter(|d| with(|a| has(&a.s, *d))) else { return false };
        // what has the focus may want this key itself: a text field, a list, a slider, a button
        if typing() && (f.text || !ctrl) { return false }
        let moving = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End", "PageUp", "PageDown"].contains(&key.as_str());
        let seen = on.as_ref().is_some_and(|x| x.matches(":focus-visible").unwrap_or(false));
        // a slider is moved by them however it was reached; a row of choices only when it was reached with Tab and not by a click
        let slider = on.as_ref().and_then(|x| x.dyn_ref::<web_sys::HtmlInputElement>()).is_some_and(|i| i.type_() == "range");
        if !ctrl && (at == "SELECT" || moving && (slider || seen && at == "INPUT") || looking && (moving || key == "+" || key == "-")) { return false }
        // a key that is held down: no more of them than can be done
        let held = e.repeat() && with(|a| a.s.busy.is_some());
        // the design tool has its own steps back and forth, by the same keys, and nothing else of these
        if tab == Tab::Design { return match d { Does::Act(w @ ("undo" | "redo")) => { order(w); true } _ => false } }
        match d {
            // text that is marked in the page is copied as text
            Does::Chosen("clipboard.copy") if window().get_selection().ok().flatten().is_some_and(|s| !s.is_collapsed()) => return false,
            Does::Act("save") if !with(|a| a.s.sliced()) => with_note(Notice::new(Tone::Info, "There is no print file yet", "Slice first: Ctrl and Enter, or the large button.", &[])),
            Does::Act("net:start") if !with(|a| a.s.sliced()) => with_note(Notice::new(Tone::Info, "There is nothing to print yet", "Slice first: Ctrl and Enter, or the large button.", &[])),
            Does::Act("save-project") if with(|a| a.s.parts().is_empty()) => with_note(Notice::new(Tone::Info, "The plate is empty", "There is nothing in this project to save.", &[])),
            Does::Act(what @ ("open" | "save" | "net:start" | "save-project")) => order(what),
            Does::Search => {
                if !prepare { return false }
                // the list of parts may be shown in place of the settings
                if el("search").is_none() { order("kind:all"); }
                let Some(x) = el("search") else { return false };
                let x: web_sys::HtmlInputElement = x.unchecked_into();
                let _ = x.focus();
                x.select();
            }
            Does::List => open(),
            Does::View("plate") => look(json!({"do": "zoom_to", "name": "plate"})),
            Does::View(v) => look(json!({"do": "view", "name": v})),
            Does::Zoom(k) => { let (x, y) = middle(); look(json!({"do": "zoom", "factor": k, "x": x, "y": y})); }
            Does::Layer(by) => {
                let to = with(|a| (!a.s.layer_heights().is_empty()).then(|| (a.s.layer() as i64 + by * if f.step != 0 { 5 } else { 1 }).clamp(0, a.s.layer_heights().len() as i64 - 1)));
                if let Some(to) = to { press("layer", &to.to_string(), &doc().document_element().unwrap()); }
            }
            Does::Moves(by) => {
                let Some((from, to, now, _)) = with(|a| crate::view::moves(&a.s)) else { return true };
                let v = match by { i64::MIN => from, i64::MAX => to, b => now + b * if f.step != 0 { 5 } else { 1 } };
                press("move", &v.clamp(from, to).to_string(), &doc().document_element().unwrap());
            }
            // the rest is about the parts on the plate
            _ if !prepare => return false,
            Does::Brush(b) if el(&format!("brush-{b}")).is_none() => return false,
            Does::Move(..) if !any() && with(|a| a.s.busy.is_none()) => return false,
            _ if held => {}
            // asked again when its turn comes: Ctrl+A and Ctrl+C may be pressed faster than the first of them is done
            d => job("", async move { on_the_plate(d, f.step).await }),
        }
        true
    }
    async fn on_the_plate(d: Does, step: i64) -> Result<(), String> {
        let some = any();
        match d {
            Does::Act("delete" | "copy") if !some => return Ok(()),
            Does::Act("empty-plate") => {
                if with(|a| a.s.parts().is_empty()) { return Ok(()) }
                call("objects.delete_all", json!({})).await?;
                crate::page::clear_plate();
                refresh().await?;
                // in a browser this key is known for something else, so it is said what happened
                with_note(Notice::new(Tone::Info, EMPTIED, "On all plates. Undo brings it back.", &[("undo", "Undo")]));
                return Ok(());
            }
            Does::Act(what) => { order(what); return Ok(()) }
            Does::Tool(t) => { order(&format!("tool:{t}")); return Ok(()) }
            Does::Brush(b) => { order(&format!("brush:{b}")); return Ok(()) }
            Does::Chosen("selection.all") => { call("selection.all", json!({})).await?; }
            Does::Chosen("all plates") => { call("selection.all", json!({"all_plates": true})).await?; }
            Does::Chosen("clipboard.paste") => { if call("clipboard.can_paste", json!({})).await? != true { return Ok(()) } call("clipboard.paste", json!({})).await?; }
            _ if !some => return Ok(()),
            Does::Chosen("one more") => { call("objects.instances", json!({"delta": 1})).await?; }
            Does::Chosen("one less") => { call("objects.instances", json!({"delta": -1})).await?; }
            Does::Chosen("printable") => {
                let l = with(|a| a.s.parts().iter().enumerate().filter(|(i, _)| a.s.chosen(*i)).map(|(i, p)| (i, p["printable"] != false)).collect::<Vec<_>>());
                let on = !l.iter().all(|x| x.1);
                for (i, _) in l { call("object.printable", json!({"obj": i, "printable": on})).await?; }
            }
            Does::Chosen(what) => { call(what, json!({})).await?; }
            Does::Move(x, y) => { call("selection.key_move", json!({"dir": [x, y], "slow": step & 4 != 0, "camera": step & 2 != 0})).await?; }
            Does::Turn(a) => { call("selection.key_rotate", json!({"angle": a.to_radians()})).await?; }
            _ => {}
        }
        if !matches!(d, Does::Chosen("selection.all" | "all plates" | "clipboard.copy")) { with(|a| a.files.clear()); }
        crate::page::retool_open().await?;
        refresh().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};
    use serde_json::json;

    #[test]
    fn keys_in_the_words_of_the_engine() {
        assert_eq!(chord("m", "KeyM", false, false, false).as_deref(), Some("77,0"));
        assert_eq!(chord("A", "KeyA", true, false, true).as_deref(), Some("65,6"));
        assert_eq!(chord("ArrowLeft", "ArrowLeft", false, false, true).as_deref(), Some("314,4"));
        // Shift is in the sign already; a keyboard with other letters; the row of digits on a French one
        assert_eq!(chord("?", "Slash", false, false, true).as_deref(), Some("63,0"));
        assert_eq!(chord("\u{44c}", "KeyM", false, false, false).as_deref(), Some("77,0"));
        assert_eq!(chord("&", "Digit1", true, false, false).as_deref(), Some("49,2"));
        assert_eq!(chord("Shift", "ShiftLeft", false, false, true), None);
        assert_eq!(chord("Dead", "Quote", false, false, false), None);
    }

    #[test]
    fn looked_up_and_listed() {
        let t = json!({"global": {"70,2": {"key": "search"}}, "plater": {"65,2": {"key": "select_all", "text": true}, "314,4": {"key": "move_selection_left", "step": 4}}});
        let f = |c: &[&str], k: &str| find(&t, c, k).map(|f| (f.key, f.step, f.text));
        assert_eq!(f(&["global", "plater"], "70,2"), Some(("search".into(), 0, false)));
        assert_eq!(f(&["global", "plater"], "314,4"), Some(("move_selection_left".into(), 4, false)));
        assert_eq!(f(&["global", "plater"], "65,2"), Some(("select_all".into(), 0, true)));
        assert_eq!(f(&["global", "preview"], "65,2"), None);
        assert_eq!((does("select_all"), does("go_to_device"), does("slice_plate")), (Some(Does::Chosen("selection.all")), None, None));
        let s = sample();
        let h = list(&s, &json!({"pages": [{"title": "Global", "rows": [{"key": "redo", "description": "Again <b>", "keys": ["Ctrl", "Z"]}, {"key": "tab_next", "description": "Next tab", "keys": ["Ctrl", "Tab"]}, {"description": "fixed", "keys": ["Esc"]}, {"key": "undo", "description": "unbound", "keys": []}]}, {"title": "Empty", "rows": []}]}), false);
        sound(&h);
        assert!(h.contains("Everywhere"));
        assert_eq!([words("gizmo_rotate"), words("undo"), words("gizmo_emboss"), words("import_model")], [Some("Tool: Turn".into()), None, Some("Tool: Text".into()), Some(String::new())]);
        assert!(h.contains("Again &lt;b&gt;") && h.contains("<kbd>Z</kbd>") && !h.contains("Next tab") && !h.contains("Empty") && !h.contains("unbound"));
    }
}
