//! The page "Device" for a printer behind a print station: move it, heat it, turn its fans, tune the running print. Which groups there are and what each
//! of them says comes from the printers' library (`desk.rs`), the rules about what may happen from there, too (`hands.rs`): this draws and asks.
use crate::{draw::{icon, picture}, drawings::{Draw, Shown}, extra::slider, network::{Way, called}, state::{Mode, State}, words::escape as esc};
use serde_json::{Value, json};
use station::{desk, wire::{Printer, Trouble}};
use std::{collections::BTreeMap, fmt::Write};

#[derive(Clone, Debug, PartialEq)]
pub struct Desk {
    pub printer: String,
    /// millimeters of one touch
    pub step: f64,
    /// what the person has opened or closed; the rest is open when it fits the moment
    pub folds: BTreeMap<String, bool>,
    /// the order the printer has not answered yet, and whether that takes longer than usual
    pub waits: Option<(String, bool)>,
    pub trouble: Option<Trouble>,
    /// The plate is empty, somebody has said; good for a while after the last move from here, by the page's two clocks. And heating without a print is fine.
    pub clear: bool,
    pub moved: [f64; 2],
    pub warm: bool,
    /// the order that waits for one of these two words
    pub ask: Option<Value>,
    /// "Emergency stop" was touched once, and when: a touch that follows at once is a double tap, and nobody has read anything yet
    pub sure: bool,
    pub first: f64,
    /// The part the last order came from: what is said about it stands there.
    pub place: String,
    /// What lies on the printer, while that is looked at: null until it has answered. And which of the lists.
    pub lists: Option<Value>,
    pub list: String,
    /// The order that went out last, and the printer's question about it: is nothing printed there?
    pub last: Value,
    pub doubt: String,
    /// What became of an emergency stop; stays until somebody has read it.
    pub halt: Option<Halt>,
    /// The station knows how late it is here, and the way to it was short.
    pub synced: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Halt { Sent, Stopped, Silent }
/// The words for it, the same as in the app.
pub fn halted(h: Halt) -> (&'static str, &'static str) {
    match h {
        Halt::Sent => ("The emergency stop is sent.", "Waiting for the printer's answer. If it goes on, switch it off at the printer."),
        Halt::Stopped => ("The printer has stopped.", "It has to be restarted before you go on."),
        Halt::Silent => ("No answer.", "Switch it off at the printer."),
    }
}
impl Default for Desk {
    fn default() -> Self { Desk { printer: String::new(), step: 10., folds: BTreeMap::new(), waits: None, trouble: None, clear: false, moved: [0.; 2], warm: false, ask: None, sure: false, first: 0., place: String::new(), lists: None, list: String::new(), last: Value::Null, doubt: String::new(), halt: None, synced: false } }
}

/// So long "the plate is empty" holds after the last move from here, in milliseconds.
const CLEAR: f64 = 5. * 60_000.;

impl Desk {
    /// What is printed stays on the plate: "it is empty" has to be said again.
    pub fn follow(&mut self, printers: &[Printer]) {
        if printers.iter().any(|p| p.id == self.printer && p.hands.as_ref().is_some_and(desk::in_use)) { self.clear = false }
    }
    /// A print of somebody else may have come and gone without a word, while this page was asleep. One of the clocks stands still then, the other can be set.
    pub fn age(&mut self, now: [f64; 2]) {
        let gone = [now[0] - self.moved[0], now[1] - self.moved[1]];
        if gone.iter().any(|g| !(0. ..CLEAR).contains(g)) { self.clear = false }
    }
}

fn mode(s: &State) -> desk::Mode { match s.mode() { Mode::Easy => desk::Mode::Easy, Mode::Middle => desk::Mode::Intermediate, Mode::Pro => desk::Mode::Pro } }
fn can(h: &Value, what: &str) -> bool { h["can"].as_array().is_some_and(|l| l.iter().any(|c| c == what)) }
fn prints(h: &Value) -> bool { matches!(h["state"].as_str(), Some("preparing" | "printing" | "pausing" | "paused" | "resuming" | "stopping")) }

/// Below the chosen printer: nothing for a station that does not allow it, and a word about one that does not know this yet.
pub fn button(s: &State, p: &Printer) -> String {
    let old = s.net.way == Way::Station && s.net.version.is_empty() && p.hands.is_none();
    if old && p.online && s.mode() != Mode::Easy && matches!(p.family.as_str(), "bambu" | "creality" | "moonraker") {
        return r#"<p class="q" id="net-old">The print station is older than this page. Update OneSlicer on that device to move the printer from here.</p>"#.into();
    }
    let Some(h) = p.hands.as_ref().filter(|_| p.online) else { return String::new() };
    let page = desk::page(h, mode(s), &p.family);
    // in Easy there is nothing in it but "everything off"
    if page["groups"].as_array().is_none_or(Vec::is_empty) && page["cool"] != true { return String::new() }
    r#"<button class="wide" id="net-desk" data-do="desk:open">Control the printer</button>"#.into()
}

/// What has to be agreed to before this order goes out, if anything.
pub fn question(d: &Desk, h: &Value, order: &Value) -> Option<(String, &'static str)> {
    match order["action"].as_str() {
        _ if order["nothing_prints"] == true => Some((d.doubt.clone(), "Nothing prints")),
        Some("move" | "home") if !d.clear => Some(("Is the plate empty and nothing in the way?".into(), "Yes, move it")),
        // the time runs at the station, so this page may be closed or asleep
        Some("nozzle" | "bed" | "chamber") if !d.warm && !prints(h) && order["degrees"].as_f64().is_some_and(|t| t > 0.) => {
            let watched = if h["heat_off"].as_f64().is_none_or(|m| m > 0.) { " The print station watches the time, also when this page is closed." } else { "" };
            Some((format!("{}{watched}", desk::page(h, desk::Mode::Easy, "")["ask_heat"].as_str().unwrap_or_default()), "Yes, heat"))
        }
        Some("dry") if order["on"] == true => {
            let page = desk::page(h, desk::Mode::Easy, "");
            let ask = page["dry"].as_array()?.iter().find(|d| d["unit"] == order["unit"])?["ask"].as_str()?.to_owned();
            Some((ask, "Yes, dry it"))
        }
        // these three every time: filament comes out of a hot nozzle
        Some(what @ ("load" | "unload" | "reread")) => {
            let slot = h["slots"].as_array().into_iter().flatten().find(|s| s["id"] == order["slot"]).filter(|_| what != "unload");
            let name = slot.map(|s| [&s["label"], if s["name"].as_str().is_some_and(|n| !n.is_empty()) { &s["name"] } else { &s["material"] }].into_iter().filter_map(Value::as_str).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", "));
            let ask = desk::page(h, desk::Mode::Easy, "")["ask_feed"][what].as_str().unwrap_or_default().to_string();
            let ask = name.map_or(ask.clone(), |n| ask.replace("this filament", &n).replace("this spool", &n));
            Some((ask, match what { "load" => "Yes, load it", "unload" => "Yes, unload it", _ => "Yes, read it" }))
        }
        _ => None,
    }
}

fn small(does: &str, name: &str, says: &str, off: bool) -> String {
    format!(r#"<button id="desk-{}" data-do="desk:{does}" aria-label="{}"{}>{name}</button>"#, does.replace([':', '.', ' '], "-"), esc(says), if off { " disabled" } else { "" })
}
fn mm(v: f64) -> String { if v < 1. { format!("{v:.1}") } else { format!("{v:.0}") } }

fn moving(d: &Desk, h: &Value, off: bool) -> String {
    let st = mm(d.step);
    let mut o = String::from(r#"<div class="seg" role="radiogroup" aria-label="One touch moves">"#);
    for v in [0.1, 1., 10.] { let _ = write!(o, r#"<label><input type="radio" name="desk-step" id="desk-step-{0}" data-do="desk:step:{v}"{1}><span>{2} mm</span></label>"#, mm(v).replace('.', "-"), if v == d.step { " checked" } else { "" }, mm(v)); }
    // where it is as a share of the plate; what nobody knows is not drawn
    let share = |i: usize| { let (low, high) = (h["axes"]["range"][i][0].as_f64()?, h["axes"]["range"][i][1].as_f64()?); (high > low).then_some((h["axes"]["at"][i].as_f64()? - low) / (high - low)) };
    let found = i64::from(h["axes"]["homed"][0] == true) + 2 * i64::from(h["axes"]["homed"][1] == true);
    o += r#"</div><div class="pad">"#;
    o += &picture(Draw::Head, Shown { value: share(0).unwrap_or(f64::NAN), second: share(1).unwrap_or(f64::NAN), choice: found, ..Default::default() }, 128., 80., false, "pic");
    for (does, name, where_) in [("move:Y:1", "Back", "to the back"), ("move:X:-1", "Left", "to the left"), ("move:X:1", "Right", "to the right"), ("move:Y:-1", "Front", "to the front"), ("move:Z:1", "Apart", "further apart, nozzle and plate"), ("move:Z:-1", "Closer", "closer together, nozzle and plate")] {
        o += &small(does, name, &format!("{st} mm {where_}"), off);
    }
    o += r#"</div><div class="two">"#;
    o += &small("home:XY", "Home X and Y", "Home X and Y", off);
    o += &small("home:Z", "Home Z", "Home Z", off);
    o += "</div>";
    if h["axes"]["home_heats"] == true { o += r#"<p class="q">Home Z may heat the nozzle.</p>"#; }
    o
}

fn heating(h: &Value, off: bool) -> String {
    let mut o = String::new();
    let nozzles = h["nozzles"].as_array().map_or(&[][..], Vec::as_slice);
    let mut all: Vec<(String, String, &Value)> = nozzles.iter().enumerate().map(|(i, n)| (format!("nozzle:{i}"), if nozzles.len() > 1 { format!("Nozzle {}", i + 1) } else { "Nozzle".into() }, n)).collect();
    for (key, name) in [("bed", "Bed"), ("chamber", "Chamber")] { all.push((key.into(), name.into(), &h[key])); }
    for (key, name, heat) in all {
        if heat.is_null() || !can(h, key.split(':').next().unwrap_or("")) { continue }
        let (now, target) = (heat["now"].as_f64(), heat["target"].as_f64().unwrap_or(0.));
        let id = key.replace(':', "-");
        let _ = write!(o, r#"<div class="line-num"><label for="desk-{id}">{name}<small>{}</small></label><span class="num"><input id="desk-{id}" data-do="desk:heat:{key}" inputmode="numeric" value="{}" autocomplete="off"{}><i>°C</i></span></div>"#,
            now.map_or("not known".into(), |t| format!("{t:.0} °C now")), if target > 0. { format!("{target:.0}") } else { String::new() }, if off { " disabled" } else { "" });
    }
    if off { o } else { o + r#"<p class="q">Empty or 0 is off.</p>"# }
}

/// The slots, each with what can be done with it.
fn feeding(h: &Value, page: &Value, off: bool) -> String {
    let slots = || h["slots"].as_array().into_iter().flatten().filter(|s| s["external"] != true && s["filled"] != false);
    let one_is_in = h["slots"].as_array().into_iter().flatten().any(|s| s["active"] == true);
    let mut o = String::new();
    for s in slots() {
        let text = |k: &str| s[k].as_str().unwrap_or("");
        let (id, label, active) = (text("id"), text("label"), s["active"] == true);
        let what = [text("name"), text("material")].into_iter().find(|w| !w.is_empty()).unwrap_or("not known");
        let _ = write!(o, r#"<div class="line-num"><span>{}<small>{}{}</small></span><p class="answers">"#, esc(label), esc(what), if active { ", loaded" } else { "" });
        if active { o += &small("unload", "Unload", &format!("Unload {label}"), off); }
        else {
            if can(h, "reread") && !one_is_in { o += &small(&format!("reread:{}", esc(id)), "Read the tag", &format!("Read the tag of {label} again"), off); }
            o += &small(&format!("load:{}", esc(id)), "Load", &format!("Load {label}"), off);
        }
        o += "</p></div>";
    }
    for d in page["dry"].as_array().into_iter().flatten() {
        let (unit, on) = (d["unit"].as_str().unwrap_or(""), d["on"] == true);
        let _ = write!(o, r#"<div class="line-num"><span>{}<small>{}</small></span><p class="answers">{}</p></div>"#, esc(unit), esc(d["line"].as_str().unwrap_or("")),
            if on { small(&format!("dry:off:{}", esc(unit)), "Stop drying", &format!("Stop drying in {unit}"), false) } else { small(&format!("dry:on:{}", esc(unit)), "Dry", &format!("Dry in {unit}"), d["off"].is_string()) });
    }
    o
}

fn fans(h: &Value) -> String {
    h["fans"].as_array().into_iter().flatten().map(|f| {
        let (id, name) = (f["id"].as_str().unwrap_or(""), f["name"].as_str().unwrap_or(""));
        let p = f["percent"].as_f64();
        let mut all = name.chars();
        let name: String = all.next().map(|c| c.to_uppercase().chain(all).collect()).unwrap_or_default();
        // the three that most printers have are drawn: at the nozzle, at the side, out of the housing
        let pic = ["Part", "Side", "Case"].iter().position(|n| *n == name).map(|i| picture(Draw::Fans, Shown { value: p.unwrap_or(0.), choice: i as i64, ..Default::default() }, 110., 68., false, "pic")).unwrap_or_default();
        format!(r#"<div class="fan">{pic}"#) + &slider(&format!("desk-fan-{}", esc(id)), &format!("desk:fan:{}", esc(id)), &name, &p.map_or("not known".into(), |p| if p > 0. { format!("{p:.0} %") } else { "off".into() }), (0., 100., 10.), p.unwrap_or(0.), true) + "</div>"
    }).collect()
}

fn tuning(h: &Value, off: bool) -> String {
    let (speed, flow) = (h["speed"].as_f64().unwrap_or(100.), h["tune"]["flow"].as_f64().unwrap_or(100.));
    let mut o = String::new();
    if can(h, "speed") { o += &slider("desk-speed", "desk:speed", "Speed", &format!("{speed:.0} %"), (50., 150., 5.), speed, !off); }
    if can(h, "flow") { o += &slider("desk-flow", "desk:flow", "Flow", &format!("{flow:.0} %"), (80., 120., 1.), flow, !off); }
    if can(h, "offset") {
        let now = h["tune"]["offset"].as_f64().unwrap_or(0.);
        let _ = write!(o, r#"<div class="line-num"><span>Height of the nozzle<small>{} mm</small></span><p class="answers">{}{}</p></div>"#, format!("{now:.2}").replace('-', "\u{2212}"),
            small("offset:-1", "Closer", "0.02 mm closer to the plate", off), small("offset:1", "Further", "0.02 mm further from the plate", off));
    }
    if (speed - 100.).abs() > 0.5 || (flow - 100.).abs() > 0.5 { o += &small("as-sliced", "Speed and flow as sliced", "Speed and flow as sliced", off); }
    o
}

/// Instead of the printers, while it is open.
pub fn shown(s: &State, d: &Desk) -> (&'static str, String) {
    let close = r#"<button class="wide" id="desk-close" data-do="desk:close">Back</button></div>"#;
    let Some((p, h)) = s.net.printers.iter().find(|p| p.id == d.printer).and_then(|p| Some((p, p.hands.as_ref()?))) else {
        return ("Control", format!(r#"<div class="for"><p>The station does not let web pages control this printer any more.</p>{close}"#));
    };
    let page = desk::page(h, mode(s), &p.family);
    // In an emergency nobody scrolls: this line stays in sight. The second touch is where the first one was: the button keeps its right edge and its
    // height, and everything that is said comes below it
    let mut o = format!(r#"<div class="for desk"><div class="stop"><p><b>{}</b>{}</p>"#, if d.sure && can(h, "emergency") { String::new() } else { called(p) }, if can(h, "emergency") {
        if d.sure { r#"<button id="desk-stop-no" data-do="desk:stop-no">No</button><button class="danger" id="desk-stop-now" data-do="desk:stop-now">Stop everything now</button>"# } else { r#"<button class="danger" id="desk-stop" data-do="desk:stop">Emergency stop</button>"# }.to_string()
    } else { page["no_stop"].as_str().map_or(String::new(), |why| format!(r#"<small id="desk-no-stop">{}</small>"#, esc(why.split_once(". ").map_or(why, |w| w.1)))) });
    if d.sure && can(h, "emergency") { o += "<p>This stops everything at once. The printer has to be restarted afterwards.</p>"; }
    if let Some(h) = d.halt {
        let (what, then) = halted(h);
        let _ = write!(o, r#"<div class="say {}" role="alert"><b>{what}</b><p>{then}</p></div>"#, if h == Halt::Stopped { "warn" } else { "bad" });
        // the button for it may be gone with the printer
        if h != Halt::Sent { o += r#"<p class="answers">"#; if h == Halt::Silent { o += r#"<button class="danger" id="desk-stop-again" data-do="desk:stop-now">Send it again</button>"#; } o += r#"<button id="desk-halt-ok" data-do="desk:halt-ok">OK</button></p>"#; }
    }
    o += "</div>";
    if let Some((question, yes)) = d.ask.as_ref().and_then(|order| question(d, h, order)) {
        let _ = write!(o, r#"{}<p class="answers"><button class="main" id="desk-yes" data-do="desk:yes">{yes}</button><button id="desk-no" data-do="desk:no">Not yet</button></p></div>"#, match question.split_once("? ") { Some((ask, more)) => format!("<p><b>{}?</b></p><p>{}</p>", esc(ask), esc(more)), None => format!("<p><b>{}</b></p>", esc(&question)) });
        return ("Control", o);
    }
    // below the buttons one is using: on a phone the top is far away
    let said = || {
        let mut o = String::new();
        if let Some(t) = &d.trouble { let _ = write!(o, r#"<div class="say {}" role="alert"><b>{}</b><p>{}</p></div>"#, if t.kind == "later" { "warn" } else { "bad" }, esc(&t.text), esc(&t.hint)); }
        // always in its place, so that nothing jumps when an order goes out
        let _ = write!(o, r#"<p class="q" role="status">{}</p>"#, match &d.waits { Some((_, true)) => "The printer has not confirmed this yet.", Some(_) => "Waiting for the printer", None => "\u{a0}" });
        o
    };
    if let Some(all) = &d.lists { return ("On the printer", o + &lists(all, &d.list) + r#"<button class="wide" id="desk-close" data-do="desk:lists-close">Back</button></div>"#) }
    let is_open = |g: &Value| d.folds.get(g["id"].as_str().unwrap_or("")).copied().unwrap_or(g["open"] == true);
    if !page["groups"].as_array().into_iter().flatten().any(|g| g["id"] == d.place && is_open(g)) { o += &said(); }
    if page["cool"] == true { o += r#"<button class="wide" id="desk-cool" data-do="desk:cool">Everything off</button>"#; }
    for g in page["groups"].as_array().into_iter().flatten() {
        let id = g["id"].as_str().unwrap_or("");
        // typed lines stay at the station: a web page is too far away for that
        if id == "line" { continue }
        let (open, off) = (d.folds.get(id).copied().unwrap_or(g["open"] == true), g["off"].as_str());
        let _ = write!(o, r#"<section><button class="row" id="desk-{id}-fold" data-do="desk:fold:{id}" aria-expanded="{open}"><span><b>{}</b><small>{}</small></span>{}</button>"#, esc(g["title"].as_str().unwrap_or("")), esc(g["line"].as_str().unwrap_or("")), icon(if open { "down" } else { "right" }));
        if open {
            if let Some(why) = off { let _ = write!(o, r#"<p class="q">{}</p>"#, esc(why)); }
            if let Some(note) = g["note"].as_str() { let _ = write!(o, r#"<p class="q">{}</p>"#, esc(note)); }
            o += &match id { "move" => moving(d, h, off.is_some()), "heat" => heating(h, off.is_some()), "feed" => feeding(h, &page, off.is_some()), "fans" => fans(h), "tune" => tuning(h, off.is_some()), _ => String::new() };
            if id == d.place { o += &said(); }
        }
        o += "</section>";
    }
    if can(h, "records") { o += r#"<button class="wide" id="desk-lists" data-do="desk:lists">Files and prints</button>"#; }
    if let Some(m) = page["missing"].as_str() { let _ = write!(o, r#"<p class="q">{}</p>"#, esc(m)); }
    ("Control", o + close)
}

/// Day and time in words, where this page is: `west` minutes behind the world's clock.
#[cfg(any(target_arch = "wasm32", test))]
fn moment(when: i64, west: i64) -> String {
    let here = when - west * 60;
    format!("{} {:02}:{:02}", crate::days::text(here.div_euclid(86_400)), here.rem_euclid(86_400) / 3600, here.rem_euclid(3600) / 60)
}

/// The files on a printer, the prints it remembers and their films. Only for looking at.
fn lists(all: &Value, chosen: &str) -> String {
    if all.is_null() { return r#"<div role="status"><p>The printer looks it up.</p><progress aria-label="The printer looks it up"></progress></div>"#.into() }
    // a list the printer does not keep is not offered, an empty one is
    let there: Vec<_> = [("prints", "Prints"), ("files", "Files"), ("films", "Films")].into_iter().filter(|(k, _)| all[*k].is_array()).collect();
    let Some(key) = there.iter().map(|(k, _)| *k).find(|k| *k == chosen).or(there.first().map(|(k, _)| *k)) else { return String::new() };
    let mut o = String::from(r#"<div class="chips" role="group" aria-label="What to see">"#);
    for (k, name) in &there { let _ = write!(o, r#"<button id="desk-list-{k}" data-do="desk:list:{k}" aria-pressed="{}">{name}</button>"#, *k == key); }
    o += "</div>";
    let list = all[key].as_array().map_or(&[][..], Vec::as_slice);
    if list.is_empty() { return o + "<p>Nothing is here.</p>" }
    o += r#"<ul class="lies">"#;
    for r in list {
        let when = r["day"].as_str().map(str::to_owned);
        let long = r["seconds"].as_u64().map(|s| if s < 60 { format!("{s} s") } else if s < 3600 { format!("{} min", s / 60) } else { format!("{} h {} min", s / 3600, s / 60 % 60) });
        let much = r["grams"].as_f64().map(|g| format!("{g:.0} g")).or(r["millimeters"].as_f64().map(|m| format!("{:.1} m", m / 1000.)));
        let size = r["bytes"].as_f64().map(|b| format!("{:.1} MB", b / 1e6));
        let about: Vec<String> = [when, (r["finished"] == false).then(|| "not finished".into()), long, much, size].into_iter().flatten().collect();
        let _ = write!(o, "<li><b>{}</b><small>{}</small></li>", esc(r["name"].as_str().unwrap_or("")), esc(&about.join(", ")));
    }
    o + "</ul>"
}

/// The part of the page an order comes from.
pub fn place(action: &str) -> &'static str {
    match action {
        "move" | "home" => "move",
        "nozzle" | "bed" | "chamber" => "heat",
        "fan" => "fans",
        "speed" | "flow" | "offset" => "tune",
        "load" | "unload" | "reread" | "dry" => "feed",
        _ => "",
    }
}

/// What may have been on its way for too long is left out by the station, so it has to know how late it is here. Stopping and cooling never wait for that.
pub fn needs_clock(action: &str) -> bool { !matches!(action, "emergency" | "cool" | "touch" | "light" | "fan") }

/// The order behind a control; `None`: it is no order.
pub fn order(d: &Desk, what: &str, value: &str) -> Option<Value> {
    let mut w = what.split(':');
    let number = || value.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite());
    Some(match (w.next()?, w.next(), w.next()) {
        ("move", Some(axis @ ("X" | "Y" | "Z")), Some(way)) => json!({"action": "move", "axis": axis, "mm": d.step * way.parse::<f64>().ok()?}),
        ("home", Some(axes), _) => json!({"action": "home", "axes": axes}),
        ("heat", Some(what @ ("nozzle" | "bed" | "chamber")), index) => {
            let degrees = if value.trim().is_empty() { 0. } else { number()? };
            let mut o = json!({"action": what, "degrees": degrees.clamp(0., 500.)});
            if let Some(i) = index.and_then(|i| i.parse::<u64>().ok()) { o["index"] = json!(i); }
            o
        }
        ("fan", Some(id), _) => json!({"action": "fan", "fan": id, "percent": number()?.clamp(0., 100.) as u64}),
        ("speed", ..) => json!({"action": "speed", "percent": number()? as u64}),
        ("flow", ..) => json!({"action": "flow", "percent": number()? as u64}),
        ("offset", Some(way), _) => json!({"action": "offset", "mm": 0.02 * way.parse::<f64>().ok()?}),
        ("cool", ..) => json!({"action": "cool"}),
        ("unload", ..) => json!({"action": "unload"}),
        ("dry", Some(on), Some(unit)) => json!({"action": "dry", "unit": unit, "on": on == "on"}),
        (what @ ("load" | "reread"), Some(slot), _) => json!({"action": what, "slot": slot}),
        ("stop-now", ..) => json!({"action": "emergency"}),
        _ => return None,
    })
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, heard, lies};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::page::{doors, render, sleep, with};
    use wasm_bindgen_futures::spawn_local;

    fn edit(f: impl FnOnce(&mut Desk)) { with(|a| if let Some(d) = &mut a.s.net.desk { f(d) }); }
    fn send(order: Value) {
        let Some(printer) = with(|a| a.s.net.desk.as_ref().map(|d| d.printer.clone())) else { return };
        let action = order["action"].as_str().unwrap_or("").to_string();
        let halts = action == "emergency";
        edit(|d| { d.place = place(&action).into(); d.waits = Some((action.clone(), false)).filter(|_| !halts); d.trouble = None; d.ask = None; d.sure = false; d.last = order.clone(); if matches!(action.as_str(), "move" | "home") { d.moved = clocks() } if halts { d.halt = Some(Halt::Sent) } });
        render();
        spawn_local(async move {
            let short = !needs_clock(&action) || with(|a| a.s.net.desk.as_ref().is_some_and(|d| d.synced)) || sync(&printer).await;
            let sent = match doors() {
                _ if !short => Err(Trouble::new("slow", "The connection to the station is slow right now, so nothing was sent.", "Touch it again in a moment.")),
                (Some(s), _) => s.hand(&printer, order, clocks()).await,
                _ => Err(Trouble::new("gone", "The connection to the station has ended.", "")),
            };
            if let Err(t) = sent {
                // after a new connection the station has to learn the time again
                edit(|d| { d.waits = None; if halts { d.halt = Some(Halt::Silent) } if t.kind == "late" { d.synced = false } d.trouble = Some(t) });
                return render()
            }
            if halts { return }
            sleep(8000).await;
            if with(|a| a.s.net.desk.as_ref().is_some_and(|d| d.waits.as_ref().is_some_and(|w| w.0 == action && !w.1))) { edit(|d| d.waits = Some((action, true))); render() }
        });
    }
    /// How late it is here: since the page was opened, and by the day.
    fn clocks() -> [f64; 2] { [crate::page::window().performance().map_or(f64::NAN, |p| p.now()), js_sys::Date::now()] }
    /// Tells it to the station. Only worth something when that did not take long itself.
    async fn sync(printer: &str) -> bool {
        let begun = clocks();
        let told = match doors() { (Some(s), _) => s.hand(printer, json!({"action": "clock"}), begun).await.is_ok(), _ => false };
        let now = clocks();
        let good = told && (now[0] - begun[0]).max(now[1] - begun[1]) < 2_000.;
        edit(|d| d.synced = good);
        good
    }
    /// The printer's word.
    pub fn heard(printer: &str, action: &str, trouble: Option<Trouble>) {
        if with(|a| a.s.net.desk.as_ref().is_none_or(|d| d.printer != printer)) { return }
        edit(|d| {
            if d.waits.as_ref().is_some_and(|w| w.0 == action) { d.waits = None }
            if action == "emergency" { d.halt = Some(if trouble.is_some() { Halt::Silent } else { Halt::Stopped }); return }
            match trouble {
                // it can't tell by itself whether something prints there: the person looks, and then the same goes out again
                Some(t) if t.kind == "nothing_prints" && d.last["action"] == action => { d.doubt = t.text; let mut o = d.last.clone(); o["nothing_prints"] = json!(true); d.ask = Some(o) }
                Some(t) => d.trouble = Some(t),
                None => {}
            }
        });
        render();
    }
    /// Somebody is there: at the station the time until the heat goes off begins again. Nothing waits for an answer to this.
    fn touch() {
        let warm = with(|a| a.s.net.desk.as_ref().and_then(|d| a.s.net.printers.iter().find(|p| p.id == d.printer).filter(|p| p.hands.as_ref().is_some_and(|h| h["warm"].is_u64())).map(|p| p.id.clone())));
        if let Some(printer) = warm { spawn_local(async move { if let (Some(s), _) = doors() { let _ = s.hand(&printer, json!({"action": "touch"}), clocks()).await; } }); }
    }
    /// The three lists; who has gone back meanwhile does not want them any more.
    pub fn lies(printer: &str, mut records: Value, trouble: Option<Trouble>) {
        for r in ["files", "prints", "films"].iter().flat_map(|k| records[*k].as_array().cloned().unwrap_or_default().into_iter().enumerate().map(move |(i, r)| (*k, i, r))).collect::<Vec<_>>() {
            let Some(when) = r.2["when"].as_i64() else { continue };
            // summer and winter differ, so it is asked for that day
            let west = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(when as f64 * 1000.)).get_timezone_offset() as i64;
            records[r.0][r.1]["day"] = json!(moment(when, west));
        }
        edit(|d| if d.printer == printer && d.lists.is_some() { if trouble.is_some() { d.lists = None; d.trouble = trouble } else { d.lists = Some(records) } });
        render();
    }
    fn wish(order: Value) {
        edit(|d| d.age(clocks()));
        let asked = with(|a| a.s.net.desk.as_ref().is_some_and(|d| a.s.net.printers.iter().find(|p| p.id == d.printer).and_then(|p| p.hands.as_ref()).is_some_and(|h| question(d, h, &order).is_some())));
        if asked { edit(|d| d.ask = Some(order)); render() } else { send(order) }
    }
    pub fn act(what: &str, value: &str) {
        let (verb, rest) = what.split_once(':').unwrap_or((what, ""));
        if matches!(verb, "step" | "fold" | "no" | "stop" | "stop-no") { touch() }
        match verb {
            "open" => { with(|a| a.s.net.desk = a.s.net.chosen().map(|p| Desk { printer: p.id.clone(), ..Desk::default() })); render() }
            "close" => { with(|a| a.s.net.desk = None); render() }
            "step" => { edit(|d| d.step = rest.parse().unwrap_or(1.)); render() }
            "fold" => {
                let now = with(|a| a.s.net.desk.as_ref().and_then(|d| { let p = a.s.net.printers.iter().find(|p| p.id == d.printer)?; let g = desk::groups(p.hands.as_ref()?, mode(&a.s)); Some(d.folds.get(rest).copied().unwrap_or_else(|| g.iter().any(|g| g.id == rest && g.open))) })).unwrap_or(false);
                edit(|d| { d.folds.insert(rest.into(), !now); });
                render()
            }
            "yes" => { let order = with(|a| a.s.net.desk.as_mut().and_then(|d| { let o = d.ask.take()?; match o["action"].as_str() { Some("move" | "home") => d.clear = true, Some("nozzle" | "bed" | "chamber") => d.warm = true, _ => {} } Some(o) })); if let Some(o) = order { send(o) } }
            "lists" => {
                let Some(printer) = with(|a| a.s.net.desk.as_ref().map(|d| d.printer.clone())) else { return };
                edit(|d| { d.lists = Some(Value::Null); d.trouble = None });
                render();
                spawn_local(async move {
                    let asked = match doors() { (Some(s), _) => s.records(&printer).await, _ => Err(Trouble::new("gone", "The connection to the station has ended.", "")) };
                    if let Err(t) = asked { edit(|d| { d.lists = None; d.trouble = Some(t) }); render() }
                });
            }
            "list" => { edit(|d| d.list = rest.into()); render() }
            "lists-close" => { edit(|d| d.lists = None); render() }
            "no" => { edit(|d| d.ask = None); render() }
            "stop-now" if with(|a| a.s.net.desk.as_ref().is_some_and(|d| d.sure && clocks()[0] - d.first < 400.)) => {}
            "stop" => { edit(|d| { d.sure = true; d.first = clocks()[0] }); render(); spawn_local(async { sleep(6000).await; if with(|a| a.s.net.desk.as_ref().is_some_and(|d| d.sure)) { edit(|d| d.sure = false); render() } }) }
            "stop-no" => { edit(|d| d.sure = false); render() }
            "halt-ok" => { edit(|d| d.halt = None); render() }
            "as-sliced" => { send(json!({"action": "speed", "percent": 100})); if with(|a| a.s.net.desk.as_ref().is_some_and(|d| a.s.net.printers.iter().any(|p| p.id == d.printer && p.hands.as_ref().is_some_and(|h| can(h, "flow"))))) { send(json!({"action": "flow", "percent": 100})) } }
            _ => if let Some(o) = with(|a| a.s.net.desk.as_ref().and_then(|d| order(d, what, value))) { wish(o) } else { render() },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::sound;

    fn hands(more: Value) -> Value {
        let mut h = json!({"state": "idle", "stage": "", "nozzles": [{"now": 24.0, "target": 0.0}], "bed": {"now": 24.0, "target": 0.0}, "chamber": null, "speed": 100, "warm": null, "light": false,
            "axes": {"at": [1.0, 2.0, 3.0], "homed": [true, true, true], "home_heats": true}, "fans": [{"id": "P0", "name": "part", "percent": 40}, {"id": "P1", "name": "case", "percent": null}],
            "tune": {"flow": 100, "offset": -0.04}, "can": ["nozzle", "bed", "speed", "move", "fans", "flow", "offset", "emergency", "line"]});
        for (k, v) in more.as_object().unwrap() { h[k] = v.clone(); }
        h
    }
    fn at(mode: Mode, h: Option<Value>) -> State {
        let mut s = crate::state::tests::sample();
        s.choice.mode = match mode { Mode::Easy => "easy", Mode::Middle => "middle", Mode::Pro => "pro" }.into();
        let mut p: Printer = serde_json::from_value(json!({"id": "a", "name": "K2", "family": "moonraker", "takes": "gcode", "online": true, "state": "idle"})).unwrap();
        p.hands = h;
        s.net.printers = vec![p];
        s
    }
    fn open(s: &State, d: &Desk) -> String { let h = shown(s, &Desk { printer: "a".into(), ..d.clone() }).1; sound(&h); h }
    fn all_open() -> Desk { Desk { folds: ["move", "heat", "fans", "tune"].map(|g| (g.to_string(), true)).into(), ..Desk::default() } }

    #[test]
    fn only_when_the_station_allows_it() {
        let mut s = at(Mode::Pro, None);
        s.net.version = "0.17.0".into();
        assert_eq!(button(&s, &s.net.printers[0]), "");
        assert!(open(&s, &Desk::default()).contains("does not let web pages"));
        let s = at(Mode::Middle, Some(hands(json!({}))));
        assert!(button(&s, &s.net.printers[0]).contains("desk:open"));
        // Easy has nothing in it but the way to switch heat off
        let s = at(Mode::Easy, Some(hands(json!({}))));
        assert_eq!(button(&s, &s.net.printers[0]), "");
        let s = at(Mode::Easy, Some(hands(json!({"bed": {"now": 60.0, "target": 60.0}}))));
        assert!(button(&s, &s.net.printers[0]).contains("desk:open") && open(&s, &Desk::default()).contains("Everything off"));
    }

    /// It does not know orders by hand, and nobody would guess why there is no button.
    #[test]
    fn a_station_of_before_says_so() {
        let word = |mode, change: fn(&mut State)| { let mut s = at(mode, None); change(&mut s); let h = button(&s, &s.net.printers[0]); sound(&h); assert!(!h.contains("desk:open")); h.contains("The print station is older than this page.") };
        assert!(word(Mode::Middle, |_| ()) && word(Mode::Pro, |_| ()));
        assert!(!word(Mode::Easy, |_| ()), "nothing is moved there");
        assert!(!word(Mode::Pro, |s| s.net.version = "0.17.0".into()), "it knows them, and does not allow them");
        assert!(!word(Mode::Pro, |s| s.net.way = Way::Direct), "there is no station");
        assert!(!word(Mode::Pro, |s| s.net.printers[0].online = false) && !word(Mode::Pro, |s| s.net.printers[0].family = "prusalink".into()), "an update would not help");
    }

    #[test]
    fn every_control_has_its_order() {
        let s = at(Mode::Pro, Some(hands(json!({"state": "printing"}))));
        let h = open(&s, &all_open());
        assert!(!h.contains("Console") && h.contains("The plate") == false);
        assert!(h.contains("While the printer works nothing is moved by hand.") && h.contains(r#"data-do="desk:move:X:1" aria-label="10 mm to the right" disabled"#));
        assert!(h.contains("Home Z may heat the nozzle.") && h.contains("\u{2212}0.04 mm") && h.contains("desk:fan:P0") && h.contains("not known"));
        // the heat belongs to the print
        assert!(h.contains("the heat stays as it was sliced") && h.contains(r#"autocomplete="off" disabled>"#) && !h.contains("Empty or 0 is off"));
        let calm = open(&at(Mode::Pro, Some(hands(json!({"own_off": 0})))), &all_open());
        assert!(calm.contains("Empty or 0 is off") && calm.contains("does not switch its heat off by itself") && !calm.contains(r#"autocomplete="off" disabled>"#));
        let d = Desk { step: 0.1, ..Desk::default() };
        for (what, value, want) in [
            ("move:Z:-1", "", json!({"action": "move", "axis": "Z", "mm": -0.1})),
            ("home:XY", "", json!({"action": "home", "axes": "XY"})),
            ("heat:nozzle:0", "210", json!({"action": "nozzle", "degrees": 210.0, "index": 0})),
            ("heat:bed", "", json!({"action": "bed", "degrees": 0.0})),
            ("fan:P0", "50", json!({"action": "fan", "fan": "P0", "percent": 50})),
            ("speed", "90", json!({"action": "speed", "percent": 90})),
            ("offset:-1", "", json!({"action": "offset", "mm": -0.02})),
            ("stop-now", "", json!({"action": "emergency"})),
        ] { assert_eq!(order(&d, what, value), Some(want), "{what}"); }
        for (what, value) in [("heat:nozzle:0", "hot"), ("move:E:1", ""), ("fan:P0", ""), ("line", "G28"), ("", "")] { assert_eq!(order(&d, what, value), None, "{what}"); }
    }

    #[test]
    fn two_questions_once_each() {
        let calm = hands(json!({}));
        let d = Desk::default();
        let asks = |d: &Desk, h: &Value, o: Value| question(d, h, &o).is_some();
        assert!(asks(&d, &calm, json!({"action": "move"})) && !asks(&Desk { clear: true, ..d.clone() }, &calm, json!({"action": "home"})));
        assert!(asks(&d, &calm, json!({"action": "bed", "degrees": 60.0})) && !asks(&d, &calm, json!({"action": "bed", "degrees": 0.0})));
        assert!(!asks(&d, &hands(json!({"state": "printing"})), json!({"action": "nozzle", "degrees": 220.0})) && !asks(&d, &calm, json!({"action": "fan"})));
        // after a print the plate is not empty any more
        let mut said = Desk { printer: "a".into(), clear: true, warm: true, ..d.clone() };
        said.follow(&at(Mode::Pro, Some(calm.clone())).net.printers);
        assert!(said.clear);
        said.follow(&at(Mode::Pro, Some(hands(json!({"state": "printing"})))).net.printers);
        assert!(!said.clear && said.warm);
        // a print from the card at a cable, or one of another program; but not the way home
        for (stage, holds) in [("Printing from its card", false), ("", false), ("Homing", true)] {
            let mut said = Desk { printer: "a".into(), clear: true, ..d.clone() };
            said.follow(&at(Mode::Pro, Some(hands(json!({"state": "busy", "stage": stage})))).net.printers);
            assert_eq!(said.clear, holds, "{stage}");
        }
        // five minutes after the last move, also when one of the clocks stood still or was set (kernel)
        for (now, holds) in [([299e3, 299e3], true), ([301e3, 301e3], false), ([10e3, 301e3], false), ([301e3, 10e3], false), ([10e3, -5e3], false)] {
            let mut said = Desk { clear: true, moved: [1e6, 1e12], ..d.clone() };
            said.age([1e6 + now[0], 1e12 + now[1]]);
            assert_eq!(said.clear, holds, "{now:?}");
        }
        // what is asked says who watches the time, and what the printer does by itself
        let ask = |more: Value| question(&d, &hands(more), &json!({"action": "bed", "degrees": 60.0})).unwrap().0;
        let usual = ask(json!({"heat_off": 30.0, "own_off": 600}));
        assert!(usual.contains("for 30 min") && usual.contains("also when this page is closed") && usual.contains("switches its heat off after 10 min"), "{usual}");
        let never = ask(json!({"heat_off": 0.0, "own_off": 0}));
        assert!(!never.contains("when this page is closed") && never.contains("does not switch it off again") && never.contains("Switch it off before you leave"), "{never}");
        let s = at(Mode::Pro, Some(calm));
        let h = open(&s, &Desk { ask: Some(json!({"action": "move"})), ..d });
        assert!(h.contains("Is the plate empty") && h.contains("desk:yes") && !h.contains("desk:move"));
    }

    #[test]
    fn slots_go_in_and_out() {
        let slots = |active: usize| json!((0..4).map(|i| json!({"id": format!("1-{i}"), "label": format!("1{}", ['A', 'B', 'C', 'D'][i]), "name": if i == 1 { "<b>" } else { "" }, "material": "PLA", "filled": i != 3, "active": i == active, "external": false})).collect::<Vec<_>>());
        let can = json!(["load", "reread", "slots", "nozzle", "bed"]);
        let at = |h: Value| { let s = at(Mode::Middle, Some(h)); open(&s, &Desk { folds: [("feed".to_string(), true)].into(), ..Desk::default() }) };
        let cold = at(hands(json!({"slots": slots(9), "can": can})));
        assert!(cold.contains(r#"data-do="desk:load:1-0""#) && cold.contains(r#"data-do="desk:reread:1-1""#) && !cold.contains("desk:unload") && !cold.contains("1-3") && cold.contains("&lt;b&gt;"), "{cold}");
        let loaded = at(hands(json!({"slots": slots(0), "can": can})));
        assert!(loaded.contains(r#"data-do="desk:unload""#) && !loaded.contains("desk:load:1-0") && loaded.contains("desk:load:1-1") && !loaded.contains("desk:reread") && loaded.contains("PLA, loaded"));
        let prints = at(hands(json!({"slots": slots(0), "can": can, "state": "paused"})));
        assert!(prints.contains("no filament is moved") && prints.contains(r#"data-do="desk:unload" aria-label="Unload 1A" disabled"#));
        // a unit that dries
        let unit = |on: bool| hands(json!({"slots": [{"id": "0", "label": "A1", "unit": "AMS 2 Pro", "material": "PETG", "filled": true}], "units": [{"kind": "ams_2_pro", "label": "AMS 2 Pro", "drying": on, "dry_left": if on { json!(90) } else { Value::Null }}], "can": ["load", "dry"]}));
        let (rests, dries) = (at(unit(false)), at(unit(true)));
        assert!(rests.contains(r#"id="desk-dry-on-AMS-2-Pro" data-do="desk:dry:on:AMS 2 Pro""#) && rests.contains("65 °C for 12 h") && dries.contains("Dries, 1 h 30 min left") && dries.contains("desk:dry:off:AMS 2 Pro"));
        let (begin, end) = (order(&Desk::default(), "dry:on:AMS 2 Pro", "").unwrap(), order(&Desk::default(), "dry:off:AMS 2 Pro", "").unwrap());
        assert_eq!(begin, json!({"action": "dry", "unit": "AMS 2 Pro", "on": true}));
        assert!(question(&Desk::default(), &unit(false), &begin).unwrap().0.contains("own power supply") && question(&Desk::default(), &unit(true), &end).is_none());
        // asked every time, whatever was agreed to before
        let d = Desk { clear: true, warm: true, ..Desk::default() };
        let named = question(&d, &hands(json!({"slots": slots(9), "can": can})), &order(&d, "load:1-1", "").unwrap()).unwrap().0;
        assert!(named.starts_with("Load 1B, <b>?"), "{named}");
        for (what, says) in [("load:1-0", "Load this filament?"), ("unload", "Unload the filament?"), ("reread:1-0", "Read the tag")] {
            let order = order(&d, what, "").unwrap();
            assert!(question(&d, &hands(json!({"own_off": 0})), &order).unwrap().0.starts_with(says), "{order}");
        }
    }

    #[test]
    fn what_lies_on_the_printer() {
        let s = at(Mode::Middle, Some(hands(json!({"can": ["records", "move"]}))));
        assert!(open(&s, &Desk::default()).contains(r#"data-do="desk:lists""#));
        let seen = |all: Value, list: &str| open(&s, &Desk { lists: Some(all), list: list.into(), ..Desk::default() });
        assert!(seen(Value::Null, "").contains("looks it up"));
        let all = json!({"files": [{"name": "a <b>.gcode", "bytes": 2_500_000, "day": moment(1_798_759_800, 420)}], "prints": [{"name": "c.gcode", "finished": false, "seconds": 5771, "millimeters": 9429.5}], "films": null});
        let prints = seen(all.clone(), "");
        assert!(prints.contains("not finished, 1 h 36 min, 9.4 m") && prints.contains("desk:list:files") && !prints.contains("desk:list:films") && !prints.contains("desk:move"), "{prints}");
        let files = seen(all, "files");
        assert!(files.contains("a &lt;b&gt;.gcode") && files.contains("2026-12-31 16:30, 2.5 MB") && !files.contains("c.gcode"));
        assert!(seen(json!({"files": [], "prints": null, "films": null}), "films").contains("Nothing is here."));
    }

    #[test]
    fn what_became_of_the_emergency_stop() {
        // the printer is gone with it: its button, too, but not the word about it
        let s = at(Mode::Middle, Some(hands(json!({"state": "offline", "can": []}))));
        let told = |h: Halt| open(&s, &Desk { halt: Some(h), ..Desk::default() });
        assert!(told(Halt::Sent).contains("The emergency stop is sent.") && told(Halt::Stopped).contains("The printer has stopped.") && !told(Halt::Stopped).contains("desk:stop-now"));
        assert!(told(Halt::Silent).contains("Switch it off at the printer.") && told(Halt::Silent).contains("desk:stop-now"));
        // one that can't be stopped from here says so before anybody needs it
        let s = at(Mode::Middle, Some(hands(json!({"can": ["move", "nozzle"]}))));
        assert!(open(&s, &Desk::default()).contains("In an emergency switch it off at the printer.") && !open(&s, &Desk::default()).contains("desk:stop"));
        assert!(!needs_clock("emergency") && !needs_clock("cool") && needs_clock("move") && needs_clock("nozzle") && needs_clock("load"));
    }

    #[test]
    fn a_printer_that_cannot_tell_asks() {
        let s = at(Mode::Middle, Some(hands(json!({}))));
        let d = Desk { clear: true, doubt: "Is nothing printing right now? A heater is on.".into(), ask: Some(json!({"action": "home", "nothing_prints": true})), ..Desk::default() };
        let h = open(&s, &d);
        assert!(h.contains("<b>Is nothing printing right now?</b>") && h.contains(">Nothing prints</button>") && !h.contains("desk:move"), "{h}");
        let later = open(&s, &Desk { trouble: Some(Trouble::new("later", "The printer is working right now.", "")), ..Desk::default() });
        assert!(later.contains(r#"class="say warn" role="alert"><b>The printer is working"#));
    }

    #[test]
    fn two_touches_for_the_emergency_stop() {
        let s = at(Mode::Middle, Some(hands(json!({}))));
        let (one, two) = (open(&s, &Desk::default()), open(&s, &Desk { sure: true, ..Desk::default() }));
        assert!(one.contains("desk:stop\"") && !one.contains("has to be restarted") && one.find("desk:stop") < one.find("desk:fold:move") && !one.contains("desk:stop-now") && two.contains("desk:stop-now") && two.contains("has to be restarted") && two.find("desk:stop-now") < two.find("has to be restarted"), "the second touch stays in its place");
        let without = at(Mode::Pro, Some(hands(json!({"can": ["move"]}))));
        assert!(!open(&without, &Desk::default()).contains("Emergency"));
        // what is said about a step stands below the steps, not at the top
        let near = open(&s, &Desk { place: place("move").into(), trouble: Some(Trouble::new("x", "No room.", "")), ..all_open() });
        assert!(near.find("desk-home-Z") < near.find("No room.") && near.matches("No room.").count() == 1 && near.matches(r#"role="status""#).count() == 1);
        let waits = |slow: bool| open(&s, &Desk { waits: Some(("move".into(), slow)), trouble: Some(Trouble::new("x", "No <way>.", "")), ..Desk::default() });
        assert!(waits(false).contains("Waiting for the printer") && waits(true).contains("has not confirmed") && waits(true).contains("&lt;way&gt;"));
    }
}
