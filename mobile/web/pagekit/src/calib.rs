//! Test prints that find one value each. The engine makes them (`calib.dialog`, `calib.update`, `calib.run`: the program's own tests); here they
//! get their place on the Models page, plain words, and a card that says what to look for. The settings a test brings with it are not the person's:
//! what was set before is kept and comes back when the test is done, also when the page was closed in between.
use crate::{
    draw::icon,
    state::{Choice, State},
    words::escape as esc,
};
use serde_json::{Map, Value, json};
use std::fmt::Write;

/// (the engine's name, ours, what it finds, where the value belongs, what to look for, icon), in the order in which they build on one another.
const TESTS: [(&str, &str, &str, &str, &str, &str); 9] = [
    ("temp", "Temperature", "A tower printed at another temperature on each floor.", "Material, nozzle temperature", "Take the floor with clean overhangs and layers that hold firmly together. The number beside it is the temperature.", "thermo"),
    ("max_flowrate", "Highest flow", "How much plastic the nozzle melts in a second before lines get thin.", "Material, highest volumetric speed", "Look for the height at which the wall gets dull, thin or full of holes. Stay a little below the flow it had there.", "drop"),
    ("pa", "Pressure advance", "Sharp corners and even lines when the head slows down and speeds up.", "Material, pressure advance", "Look for the place where the corners are sharp and the line is equally wide everywhere.", "gauge"),
    ("flowrate", "Flow ratio", "Closed surfaces: no gaps between lines, no ridges.", "Material, flow ratio", "Feel the tops with a finger. Take the smoothest one. In one go: old flow ratio plus its number. With the first and second pass: old flow ratio × (100 + number) ÷ 100.", "surface"),
    ("retraction", "Retraction", "How far the material is pulled back so that no threads hang between two parts.", "Printer, nozzle, retraction length", "Look for the lowest height without threads between the towers.", "undo"),
    ("cornering", "Cornering", "How fast the head may take a corner before it swings.", "Print, speed, jerk or junction deviation", "Look for the height from which on ripples stand behind the corners. Stay below that.", "square"),
    ("is_freq", "Input shaping, frequency", "Ripples behind sharp edges: the frequency at which the printer swings.", "The printer's own firmware", "Look for the height with the fewest ripples, for each side by itself.", "steps"),
    ("is_damp", "Input shaping, damping", "The same with the frequency found before: how fast the swing dies down.", "The printer's own firmware", "Look for the height with the fewest ripples.", "level"),
    ("vfa", "Fine upright lines", "A tower printed faster from floor to floor. It shows the speeds at which the motors leave marks.", "Print, speed of the outer wall", "Look for the floors with a smooth, even shine. Print outer walls at one of these speeds.", "ruler"),
];

/// What the page knows about them.
#[derive(Clone, Debug, Default)]
pub struct Calib {
    pub open: bool,
    /// the form of the test that is being set up, as the engine describes it, and what is filled in
    pub form: Value,
    pub values: Map<String, Value>,
    pub enabled: Map<String, Value>,
    /// the test that is on the plate, and what the person had set before it
    pub test: String,
    pub before: Option<Box<Choice>>,
}

fn test(kind: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str)> {
    TESTS.iter().find(|t| t.0 == kind)
}
pub fn title(kind: &str) -> String {
    test(kind).map_or(String::new(), |t| t.1.to_string())
}

/// Why the two tests of input shaping make no sense for this printer.
fn no_shaping(s: &State) -> Option<&'static str> {
    let v = &s.conf["printer"]["values"]["gcode_flavor"];
    if v.as_str().or(v[0].as_str()) != Some("marlin") { return None }
    Some(if s.bambu() { "Bambu Lab printers measure this themselves (vibration compensation in their own calibration)." } else { "This printer is set to a firmware without input shaping (Marlin before 2.1.2)." })
}

/// Below the fold on the Models page.
pub fn list(s: &State) -> String {
    let mut o = format!(r#"<div id="calib"><p class="q">Each test prints a small part that shows one value, for {} with {}. Go from top to bottom: each builds on the one before.</p><ol class="tests">"#, esc(&s.choice.model), esc(s.slots().first().and_then(|f| f["type"].as_str()).unwrap_or("this material")));
    let never = no_shaping(s);
    for (id, name, finds, lands, _, ic) in TESTS {
        if let Some(why) = never.filter(|_| id.starts_with("is_")) { let _ = write!(o, r#"<li><button id="calib-{id}" disabled>{}<span><b>{name}</b><small>{why}</small></span></button></li>"#, icon(ic)); continue }
        let _ = write!(o, r#"<li><button id="calib-{id}" data-do="calib:open:{id}">{}<span><b>{name}</b><small>{finds}</small><small class="q">{lands}</small></span>{}</button></li>"#, icon(ic), icon("right"));
    }
    o + "</ol></div>"
}

/// Our words for a field of the engine, its unit, and for its choices.
fn field_words(kind: &str, key: &str, theirs: &str) -> (String, &'static str) {
    let (name, unit) = match (kind, key) {
        ("temp", "start") => ("Hottest", ""), ("temp", "end") => ("Coolest", ""),
        ("pa", "accels") => ("Accelerations, with commas between them", "mm/s\u{b2}"), ("pa", "speeds") => ("Speeds, with commas between them", "mm/s"),
        ("is_freq", "damp") => ("Damping", ""), ("is_damp", "damp_start") => ("Damping from", ""), ("is_damp", "damp_end") => ("Damping up to", ""),
        (_, "x_start") => ("X from", ""), (_, "x_end") => ("X up to", ""), (_, "y_start") => ("Y from", ""), (_, "y_end") => ("Y up to", ""), ("is_damp", "x") => ("X", ""), ("is_damp", "y") => ("Y", ""),
        (_, "start") => ("From", ""), (_, "end") => ("Up to", ""), (_, "step") => ("In steps of", ""),
        (_, "filament_type") => ("Material", ""), (_, "extruder_type") => ("Extruder", ""), (_, "method") => ("What is printed", ""), (_, "print_numbers") => ("Print the numbers beside it", ""),
        (_, "resize") => ("Fit the part to the nozzle", ""), (_, "auto_adjust") => ("Not faster than the material can flow", ""), (_, "model") => ("Part", ""),
        ("flowrate", "type") => ("How", ""), (_, "type") => ("Kind of input shaping", ""), (_, "pattern") => ("Lines on top", ""),
        _ => return (theirs.trim().trim_end_matches(':').trim().to_string(), ""),
    };
    (name.into(), unit)
}
fn choice_words(theirs: &str) -> &str {
    match theirs {
        "DDE" => "Direct drive", "Bowden" => "Bowden tube", "PA Tower" => "Tower", "PA Line" => "Lines", "PA Pattern" => "Pattern", "Ringing Tower" => "Ringing tower", "Fast Tower" => "Fast tower", "SCV-V2" => "Corners",
        "Pass 1 (Coarse)" => "First pass, coarse", "Pass 2 (Fine)" => "Second pass, fine", "YOLO (Recommended)" => "In one go", "YOLO (Perfectionist)" => "In one go, finer steps", "Archimedean Chords" => "Spiral", "Monotonic" => "Straight",
        t => t,
    }
}

/// The box in which a test is set up.
pub fn dialog(s: &State) -> (String, String) {
    let f = &s.calib.form;
    let kind = f["kind"].as_str().unwrap_or("");
    let Some((_, name, finds, ..)) = test(kind) else { return ("Test print".into(), String::new()) };
    let mut o = format!(r#"<div class="for calib"><p>{finds} {}</p>"#, f["wiki"].as_str().map_or(String::new(), |w| crate::wiki::link(w, "How to read it")));
    for x in f["fields"].as_array().into_iter().flatten() {
        let key = x["key"].as_str().unwrap_or("");
        let (label, unit) = field_words(kind, key, x["label"].as_str().unwrap_or(""));
        let (label, v) = (esc(&label), s.calib.values.get(key).unwrap_or(&x["value"]));
        let off = if s.calib.enabled.get(key) == Some(&json!(false)) { " disabled" } else { "" };
        match x["kind"].as_str() {
            Some("radio") => {
                let _ = write!(o, r#"<label class="line">{label}<select id="calib-{key}" data-do="calib:pick:{key}"{off}>"#);
                for (i, t) in x["options"].as_array().into_iter().flatten().enumerate() { let _ = write!(o, r#"<option value="{i}"{}>{}</option>"#, if v.as_u64() == Some(i as u64) { " selected" } else { "" }, esc(choice_words(t.as_str().unwrap_or("")))); }
                o += "</select></label>";
            }
            Some("text") => {
                if !off.is_empty() { continue }
                let unit = if unit.is_empty() { x["unit"].as_str().unwrap_or("").replace('\u{2103}', "\u{b0}C") } else { unit.into() };
                let many = ["accels", "speeds"].contains(&key);
                let _ = write!(o, r#"<label class="line-num"><span>{label}</span><span class="num"><input id="calib-{key}" data-do="calib:type:{key}" inputmode="{}" value="{}" autocomplete="off"><small>{}</small></span></label>"#, if many { "text" } else { "decimal" }, esc(v.as_str().unwrap_or("")), esc(&unit));
            }
            Some("check") if !off.is_empty() => {}
            Some("check") => { let _ = write!(o, r#"<label class="check"><span>{label}</span><input type="checkbox" id="calib-{key}" data-do="calib:tick:{key}"{}{off}></label>"#, if v == true { " checked" } else { "" }); }
            _ => { let _ = write!(o, r#"<p class="q">{}</p>"#, esc(x["label"].as_str().unwrap_or("")).replace('\n', "<br>")); }
        }
    }
    let full = !s.parts().is_empty();
    if full { o += r#"<p class="q">The test takes the place of everything that is open now. Save your project first if you still need it.</p>"#; }
    let _ = write!(o, r#"<button class="main" id="calib-go" data-do="calib:go">{}<span>{}</span></button>"#, icon("onplate"), if full { "Empty the plate and put the test on it" } else { "Put the test on the plate" });
    if full { let _ = write!(o, r#"<button class="wide" id="calib-save" data-do="save-project">{}<span>Save the project (3MF)</span></button>"#, icon("folder")); }
    (name.to_string(), o + "</div>")
}

/// While a test is on the plate: what to do with it, and the way back.
pub fn card(s: &State) -> String {
    let Some((_, name, _, lands, look, _)) = test(&s.calib.test) else { return String::new() };
    if s.calib.before.is_none() { return String::new() }
    format!(r#"<p class="at"><b>Test print</b><small>{name}</small></p><div class="said"><h2>{}</h2><p>{look} The value belongs to: {lands}.</p></div><div class="acts"><button class="wide" id="calib-back" data-do="calib:back">Done, back to my settings</button><button class="quiet" id="calib-keep" data-do="calib:keep">Keep the test's settings</button></div>"#, if s.sliced() { "Print it, then look at it" } else { "Slice it and print it" })
}

/// The search of the settings leads here too.
pub fn found(s: &State) -> String {
    let q = s.search.trim().to_lowercase();
    if q.len() < 3 || !["calibration", "calibrate", "temperature tower", "test print", "flow ratio", "pressure advance", "retraction", "input shaping", "volumetric speed", "vfa"].iter().any(|w| w.starts_with(&q)) { return String::new() }
    format!(r#"<div class="line">Test prints for this<button class="wide" id="calib-show" data-do="calib:show">{}<span>Calibration prints</span></button></div>"#, icon("gauge"))
}

/// The engine's number for the material that is in the first slot.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn material(s: &State) -> u64 {
    match s.slots().first().and_then(|f| f["type"].as_str()).unwrap_or("") {
        t if t.starts_with("PLA") => 0, "ABS" | "ASA" => 1, t if t.starts_with("PETG") => 2, "PCTG" => 3, t if t.starts_with("TPU") => 4, "PA-CF" => 5, "PET-CF" => 6, _ => 7,
    }
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::act;
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{
        page::{adopt, call, clear_plate, dialog, el, job, look, need, remember, render, restore, show_tab, with},
        state::{Dialog, Tab},
    };

    /// Some choices change other fields: the engine says which.
    async fn update() -> Result<(), String> {
        let (kind, values) = with(|a| (a.s.calib.form["kind"].clone(), a.s.calib.values.clone()));
        if kind != "pa" && kind != "temp" { return Ok(()) }
        let r = call("calib.update", json!({"kind": kind, "values": values})).await?;
        with(|a| {
            if let Some(v) = r["values"].as_object() { a.s.calib.values = v.clone(); }
            if let Some(v) = r["enabled"].as_object() { a.s.calib.enabled = v.clone(); }
        });
        Ok(())
    }
    pub fn act(what: &str, value: &str) {
        let (verb, rest) = what.split_once(':').unwrap_or((what, ""));
        let rest = rest.to_string();
        match verb {
            "fold" => { with(|a| a.s.calib.open = !a.s.calib.open); render() }
            "show" => { with(|a| a.s.calib.open = true); show_tab(Tab::Models); if let Some(e) = el("calib") { e.scroll_into_view(); } }
            "open" => job("", async move {
                let form = call("calib.dialog", json!({"kind": rest})).await?;
                with(|a| {
                    let mut v: Map<String, Value> = form["fields"].as_array().into_iter().flatten().filter_map(|f| Some((f["key"].as_str()?.to_string(), f["value"].clone()))).collect();
                    if rest == "temp" { v.insert("filament_type".into(), json!(material(&a.s))); }
                    a.s.calib.form = form;
                    a.s.calib.values = v;
                    a.s.calib.enabled.clear();
                });
                update().await?;
                dialog(Some(Dialog::Calib));
                Ok(())
            }),
            "pick" => { with(|a| a.s.calib.values.insert(rest, json!(value.parse::<u64>().unwrap_or(0)))); job("", update()) }
            "tick" => { with(|a| a.s.calib.values.insert(rest, json!(value == "true"))); render() }
            "type" => { with(|a| a.s.calib.values.insert(rest, json!(value.trim().replace(',', if ["accels", "speeds"].contains(&rest_of(what)) { "," } else { "." })))); }
            "go" => job("Making the test", async {
                need("calib").await.map_err(|_| "The parts of the tests could not be fetched. Is there a network?".to_string())?;
                let (kind, values) = with(|a| (a.s.calib.form["kind"].as_str().unwrap_or("").to_string(), a.s.calib.values.clone()));
                // what is set now is kept, unless it comes from another test
                with(|a| if a.s.calib.before.is_none() { a.s.calib.before = Some(Box::new(a.s.choice.clone())); });
                call("project.new", json!({"skip_confirm": true})).await?;
                clear_plate();
                let r = call("calib.run", json!({"kind": kind, "values": values})).await;
                let made = r.as_ref().is_ok_and(|r| r["closed"] == true);
                if !made {
                    // the values make no test: the engine has said why, and the person's settings are as they were
                    let _ = back(false).await;
                    r?;
                    return Ok(())
                }
                with(|a| a.s.calib.test = kind);
                dialog(None);
                adopt().await?;
                show_tab(Tab::Prepare);
                look(json!({"do": "zoom_to", "name": "all", "room": 0.75}));
                Ok(())
            }),
            "back" => job("Putting your settings back", back(true)),
            "keep" => { with(|a| { a.s.calib.before = None; a.s.calib.test.clear(); }); remember(); render() }
            _ => {}
        }
    }
    fn rest_of(what: &str) -> &str {
        what.split_once(':').map_or("", |x| x.1)
    }
    /// The test goes, and everything is set as it was before it.
    async fn back(empty: bool) -> Result<(), String> {
        let before = with(|a| { a.s.calib.test.clear(); a.s.calib.before.take() });
        if empty { call("project.new", json!({"skip_confirm": true})).await?; clear_plate(); }
        match before { Some(c) => restore(*c).await, None => Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};

    #[test]
    fn every_test_has_its_words() {
        let mut s = sample();
        let h = list(&s);
        sound(&h);
        assert_eq!(h.matches("data-do=\"calib:open:").count(), 9);
        s.conf["printer"] = json!({"values": {"gcode_flavor": ["marlin"]}});
        assert!(list(&s).matches("data-do=\"calib:open:").count() == 7 && list(&s).contains("vibration compensation"));
        s.conf["printer"] = json!({"values": {"gcode_flavor": ["klipper"]}});
        for t in TESTS {
            assert!(!crate::draw::icon(t.5).ends_with("focusable=\"false\"></svg>"), "no icon {}", t.5);
            s.calib.form = json!({"kind": t.0, "fields": [{"kind": "text", "key": "start", "label": "Start: ", "value": "1", "unit": "\u{2103}"}, {"kind": "radio", "key": "model", "label": "x", "options": ["Ringing Tower", "<b>"], "value": 1}, {"kind": "check", "key": "resize", "label": "x", "value": true}, {"kind": "note", "label": "a\nb"}]});
            let (title, h) = dialog(&s);
            sound(&h);
            assert!(title == t.1 && h.contains("\u{b0}C") && h.contains("Ringing tower") && h.contains("&lt;b&gt;") && h.contains("a<br>b") && h.contains("checked"), "{h}");
        }
        assert!(dialog(&s).1.contains("Empty the plate"));
        // a field that a choice switches off is not shown
        s.calib.enabled.insert("start".into(), json!(false));
        assert!(!dialog(&s).1.contains("calib-start"));
    }

    #[test]
    fn the_card_stays_until_it_is_done() {
        let mut s = sample();
        assert_eq!(card(&s), "");
        s.calib.test = "temp".into();
        s.calib.before = Some(Box::default());
        sound(&card(&s));
        assert!(card(&s).contains("calib:back") && card(&s).contains("nozzle temperature"));
        s.search = "calib".into();
        sound(&found(&s));
        assert!(found(&s).contains("calib:show"));
        s.search = "infill".into();
        assert_eq!(found(&s), "");
    }

    #[test]
    fn what_was_set_before_is_kept() {
        let then = Choice { model: "A1".into(), quality: "fine".into(), mode: "easy".into(), ..Default::default() };
        let now = Choice { model: "A1".into(), quality: "own".into(), mode: "pro".into(), shade: "dark".into(), learned: vec!["vase".into()], ..Default::default() };
        let c = now.with_settings_of(&then);
        assert_eq!((c.quality.as_str(), c.mode.as_str(), c.shade.as_str(), c.learned.len()), ("fine", "pro", "dark", 1));
    }

    #[test]
    fn the_material_is_filled_in() {
        let mut s = sample();
        for (t, i) in [("PLA", 0), ("PLA-CF", 0), ("ASA", 1), ("PETG", 2), ("TPU", 4), ("PC", 7)] { s.presets["filaments"] = json!([{"type": t}]); assert_eq!(material(&s), i, "{t}"); }
    }
}
