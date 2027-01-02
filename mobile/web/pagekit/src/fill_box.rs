//! "Put into slot": a spool of "My spools" is told to a printer behind a print station. Begins at a slot, and the spool is chosen, or at a spool, and the
//! slot is chosen. What fits, every question and every answer come from the printers' library at the station; nothing is sent before the person has
//! chosen both.
use crate::{draw::icon, feeding::{disc, place}, network::{can, called}, stock_box::{ask, list}, words::escape as esc, state::State};
use serde_json::{Value, json};
use station::wire::{Filled, Printer, Slot, Trouble};
use std::fmt::Write;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filling {
    pub printer: String,
    /// the id of the slot
    pub slot: Option<String>,
    /// a row of "My spools"
    pub spool: Option<Value>,
    pub busy: bool,
    /// longer than printers usually take
    pub slow: bool,
    pub told: Option<Filled>,
}

/// The printers that can be told what hangs in their slots: as they are now, or as they were when somebody looked last.
fn able(s: &State) -> impl Iterator<Item = &Printer> {
    let n = &s.net;
    if n.printers.is_empty() { &n.last } else { &n.printers }.iter().filter(|p| p.online && can(p, "fill"))
}
fn slots(p: &Printer) -> impl Iterator<Item = &Slot> { p.slots.iter().filter(|s| !s.external) }
fn raw(v: &Value) -> String { v.as_str().unwrap_or("").to_string() }
/// What the printer itself calls the filament in a slot.
fn own(s: &Slot) -> &str { [s.name.as_str(), s.material.as_str()].into_iter().find(|t| !t.is_empty()).unwrap_or("unknown") }

/// What the printer itself says of a slot with a spool of the person's, where that is something else.
fn at_printer(s: &Slot) -> Option<String> {
    let m = s.mine.as_ref()?;
    let other = own(s) != m.title && !m.title.ends_with(&format!(" {}", own(s)));
    let color = !s.color.is_empty() && !m.color.is_empty() && !s.color.eq_ignore_ascii_case(&m.color);
    let said: Vec<&str> = [other.then(|| own(s)), color.then_some("another color")].into_iter().flatten().collect();
    (!said.is_empty()).then(|| format!("At the printer: {}", said.join(", ")))
}

/// Below the chosen printer. Nothing when it cannot be told, or when the station does not know this yet: an older one would hang up.
pub fn button(p: &Printer) -> String {
    if !p.online || !can(p, "fill") { return String::new() }
    let mut o = String::new();
    for s in slots(p) {
        let Some(was) = &s.lost else { continue };
        let _ = write!(o, r#"<div class="say warn" role="status"><p>You put {} into slot {}. The printer says {} now.</p><p class="answers"><button id="fill-again-{id}" data-do="fill:again:{id}">Put it in again</button><button id="fill-leave-{id}" data-do="fill:leave:{id}">It is another spool</button></p></div>"#, esc(&was.title), esc(&s.label), esc(own(s)), id = esc(&s.id));
    }
    o + r#"<button class="wide" id="net-fill" data-do="fill:open">What hangs in the slots</button>"#
}

/// On the page of a spool: where it hangs, and the way into a slot. Nothing without such a printer.
pub fn row(s: &State, spool: &str) -> String {
    if able(s).next().is_none() { return String::new() }
    let at = able(s).find_map(|p| slots(p).find(|x| x.mine.as_ref().is_some_and(|m| m.spool == spool && !spool.is_empty())).map(|x| format!("Slot {}, {}", esc(&x.label), called(p))));
    format!(r#"<div class="line-num"><span>In the printer<small>{}</small></span><p class="answers"><button id="spool-fill" data-do="fill:from:{}">{}</button></p></div>"#, at.as_deref().unwrap_or("It then shows the same filament and color"), esc(spool), if at.is_some() { "Another slot" } else { "Put into a slot" })
}

fn line(does: &str, id: &str, picture: String, name: &str, note: &str, off: bool) -> String {
    format!(r#"<button class="row" id="fill-{does}-{0}" data-do="fill:{does}:{0}"{1}>{picture}<span><b>{2}</b><small>{3}</small></span>{4}</button>"#, esc(id), if off { " disabled" } else { "" }, esc(name), esc(note), icon("right"))
}

/// Instead of the printers, while it is open.
pub fn shown(s: &State, f: &Filling) -> (&'static str, String) {
    let n = &s.net;
    let close = r#"<button class="wide" id="fill-close" data-do="fill:close">Back</button>"#;
    let Some(p) = n.printers.iter().find(|p| p.id == f.printer) else { return ("Slots", format!(r#"<div class="for"><p>The station has no printer that can be told.</p>{close}</div>"#)) };
    let slot = f.slot.as_ref().and_then(|id| p.slots.iter().find(|x| x.id == *id));
    let mut o = String::from(r#"<div class="for fill">"#);
    if let Some(x) = slot { let _ = write!(o, r#"<p><b>Slot {}</b> <small>{}</small></p>"#, esc(&x.label), called(p)); } else { let _ = write!(o, r#"<p><b>{}</b></p>"#, called(p)); }
    if f.busy { let _ = write!(o, r#"<p role="status">{}</p><progress aria-label="Waiting"></progress>{close}</div>"#, if f.slow { "The printer has not confirmed this yet." } else { "Waiting for the printer" }); return ("Slot", o) }
    if let Some(t) = &f.told {
        match t.state.as_str() {
            "ask" => {
                for l in &t.lines { let _ = write!(o, "<p>{}</p>", esc(l)); }
                let _ = write!(o, r#"<p class="answers"><button class="main" id="fill-yes" data-do="fill:yes">Put in as {}</button><button id="fill-no" data-do="fill:close">Cancel</button></p></div>"#, esc(&t.name));
            }
            "done" => {
                let _ = write!(o, r#"<div class="say good" role="status"><p>{}</p></div><p class="answers"><button class="main" id="fill-done" data-do="fill:close">Done</button>{}</p></div>"#, esc(&t.text), if t.back { r#"<button id="fill-back" data-do="fill:back">Put back what was there</button>"# } else { "" });
            }
            _ => {
                let t = t.trouble.clone().unwrap_or_else(|| Trouble::new("internal", "That did not work.", ""));
                let _ = write!(o, r#"<div class="say bad" role="alert"><b>{}</b><p>{}</p></div><p class="answers">{}<button id="fill-no" data-do="fill:close">Back</button></p></div>"#, esc(&t.text), esc(&t.hint), if f.spool.is_some() { r#"<button class="main" id="fill-retry" data-do="fill:retry">Try again</button>"# } else { "" });
            }
        }
        return ("Slot", o)
    }
    // the printer began to print, or went away
    if !can(p, "fill") { let _ = write!(o, r#"<p>While the printer works its slots stay as they are.</p>{close}</div>"#); return ("Slots", o) }
    match slot {
        None => {
            o += match &f.spool { Some(x) => format!(r#"<p class="q">Where does spool {} hang: {}?</p>"#, x["number"], esc(&raw(&x["title"]))), None => r#"<p class="q">Choose a slot, then the spool that hangs there. The printer shows the same filament and color afterwards.</p>"#.into() }.as_str();
            for x in slots(p) { let (v, empty) = (place(x), x.filled == Some(false)); o += &line("slot", &x.id, disc(&v.colors, v.share, v.hang), &format!("{}  {}", v.label, v.title), &if empty { "Put the spool in first".into() } else if x.mine.is_some() { at_printer(x).unwrap_or("From \"My spools\"".into()) } else { v.note.clone() }, empty); }
        }
        Some(x) => {
            let now = x.mine.as_ref();
            let like = json!({"type": x.material, "preset": now.map_or("", |m| m.preset.as_str()), "color": x.color});
            let all = ask(s, json!({"do": "choices", "filament": like}));
            o += r#"<p class="q">Which spool of "My spools" hangs there?</p>"#;
            if list(&all["list"]).is_empty() { o += r#"<p>There is no spool in "My spools" yet. Add what you have at home there.</p><button class="wide" id="fill-stock" data-do="stock:spools">My spools</button>"#; }
            for r in list(&all["list"]) {
                let d = disc(&[raw(&r["color"])], r["share"].as_f64().unwrap_or(100.) / 100., crate::feeding::Hang::Loaded);
                o += &line("spool", &raw(&r["id"]), d, &format!("{}  {}", r["number"], raw(&r["title"])), &format!("{}, {}", raw(&r["about"]), raw(&r["left"])), false);
            }
        }
    }
    o += r#"<p class="q">New: OneSlicer has only tried this with simulated printers. Look at the printer's screen afterwards.</p>"#;
    ("Slots", o + close + "</div>")
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, heard};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::page::{doors, net_start, render, sleep, with};
    use station::wire::{Fill, Spool};
    use wasm_bindgen_futures::spawn_local;

    fn edit(f: impl FnOnce(&mut Filling)) { with(|a| if let Some(x) = &mut a.s.net.fill { f(x) }); }
    fn open(slot: Option<String>, spool: Option<Value>) {
        with(|a| {
            // the chosen one, or the one that can
            let id = a.s.net.chosen().filter(|p| can(p, "fill")).or_else(|| able(&a.s).next()).map(|p| p.id.clone());
            a.s.net.fill = id.map(|printer| Filling { printer, slot, spool, ..Filling::default() });
        });
    }
    fn send(what: Fill) {
        let Some((printer, slot)) = with(|a| a.s.net.fill.as_ref().and_then(|f| Some((f.printer.clone(), f.slot.clone()?)))) else { return };
        let answers = what != Fill::Leave;
        edit(|f| { f.busy = answers; f.slow = false; f.told = None; });
        render();
        spawn_local(async move {
            let (Some(s), _) = doors() else { return failed(Trouble::new("gone", "The connection to the station has ended.", "")) };
            if let Err(t) = s.fill(&printer, &slot, what).await { return failed(t) }
            if !answers { with(|a| a.s.net.fill = None); return render() }
            sleep(8000).await;
            if with(|a| a.s.net.fill.as_ref().is_some_and(|f| f.busy && f.slot.as_ref() == Some(&slot))) { edit(|f| f.slow = true); render() }
        });
    }
    fn failed(t: Trouble) { edit(|f| { f.busy = false; f.told = Some(Filled { state: "error".into(), trouble: Some(t), ..Filled::default() }) }); render() }
    fn put(yes: Option<String>) {
        let Some(r) = with(|a| a.s.net.fill.as_ref().and_then(|f| f.spool.clone())) else { return render() };
        if with(|a| a.s.net.fill.as_ref().is_none_or(|f| f.slot.is_none())) { return render() }
        let t = |k: &str| raw(&r[k]);
        send(Fill::Put { spool: Spool { id: t("id"), brand: t("brand"), name: t("name"), material: t("kind"), color: t("color"), preset: t("preset") }, yes });
    }
    /// The answer of the printer.
    pub fn heard(printer: &str, slot: &str, is: Filled) {
        if with(|a| a.s.net.fill.as_ref().is_none_or(|f| f.printer != printer || f.slot.as_deref() != Some(slot))) { return }
        edit(|f| { f.busy = false; f.told = Some(is) });
        render();
    }
    fn spool(id: &str) -> Option<Value> { Some(with(|a| ask(&a.s, json!({"do": "spool", "id": id})))["row"].clone()).filter(Value::is_object) }
    pub fn act(what: &str) {
        let (verb, rest) = what.split_once(':').unwrap_or((what, ""));
        match verb {
            "open" => { open(None, None); render() }
            "from" => { let Some(r) = spool(rest) else { return }; open(None, Some(r)); net_start() }
            "slot" => { edit(|f| f.slot = Some(rest.into())); put(None) }
            "spool" => { let r = spool(rest); edit(|f| f.spool = r); put(None) }
            "yes" => put(with(|a| a.s.net.fill.as_ref().and_then(|f| f.told.as_ref().map(|t| t.number.clone())))),
            "retry" => put(None),
            "back" => send(Fill::Back),
            "again" => { open(Some(rest.into()), None); send(Fill::Again) }
            "leave" => { open(Some(rest.into()), None); send(Fill::Leave) }
            _ => { with(|a| a.s.net.fill = None); render() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::sound;

    fn printer(can: bool, slot: Value) -> Printer {
        let mut one = json!({"id": "1-3", "label": "1D", "unit": "CFS", "material": "PLA", "name": "Generic PLA", "color": "#3DDF57", "filled": true});
        for (k, v) in slot.as_object().unwrap() { one[k] = v.clone(); }
        serde_json::from_value(json!({"id": "a", "name": "K2", "model": "K2 Plus", "family": "creality", "takes": "gcode", "online": true, "state": "idle", "can": if can { vec!["fill"] } else { vec![] },
            "slots": [{"id": "0-0", "label": "Spool holder", "external": true}, {"id": "1-0", "label": "1A", "unit": "CFS", "filled": false}, one]})).unwrap()
    }
    /// One spool at home, and this printer behind the station.
    fn at(p: Printer) -> (State, String) {
        let mut s = crate::stock_box::tests::at(1);
        let id = ask(&s, json!({"do": "add", "filament": s.presets["filaments"][0], "count": 1}))["ids"][0].as_str().unwrap().to_string();
        s.net.printers = vec![p];
        (s, id)
    }
    fn filling() -> Filling { Filling { printer: "a".into(), ..Filling::default() } }

    /// An older station does not know this and would hang up.
    #[test]
    fn who_can_be_told() {
        assert_eq!(button(&printer(false, json!({}))), "");
        assert!(button(&printer(true, json!({}))).contains("fill:open"));
        let (s, id) = at(printer(false, json!({})));
        assert_eq!(row(&s, &id), "");
        let (s, id) = at(printer(true, json!({})));
        let h = row(&s, &id); sound(&h);
        assert!(h.contains(&format!("fill:from:{id}")) && h.contains("Put into a slot"));
        let (s, id) = at(printer(true, json!({"mine": {"spool": id, "title": "x"}})));
        assert!(row(&s, &id).contains("Slot 1D, ") && row(&s, &id).contains("Another slot") && !row(&s, "other").contains("Slot 1D"));
    }

    #[test]
    fn a_printer_that_forgot() {
        let h = button(&printer(true, json!({"lost": {"title": "Polymaker <b>"}}))); sound(&h);
        assert!(h.contains("You put Polymaker &lt;b&gt; into slot 1D. The printer says Generic PLA now.") && h.contains("fill:again:1-3") && h.contains("fill:leave:1-3"));
    }

    #[test]
    fn slots_then_spools() {
        let (s, id) = at(printer(true, json!({"mine": {"spool": "x", "title": "Polymaker PolyTerra PLA"}})));
        let h = shown(&s, &filling()).1; sound(&h);
        assert!(h.contains("fill:slot:1-3") && h.contains("PolyTerra PLA") && !h.contains("Spool holder"), "{h}");
        assert!(h.contains("At the printer: Generic PLA<") && !h.contains("another color"), "{h}");
        let (two, _) = at(printer(true, json!({"mine": {"spool": "x", "title": "Generic PLA", "color": "#3DDF50"}})));
        assert!(shown(&two, &filling()).1.contains("At the printer: another color"));
        assert!(h.contains(r#"data-do="fill:slot:1-0" disabled"#) && h.contains("Put the spool in first"));
        let h = shown(&s, &Filling { slot: Some("1-3".into()), ..filling() }).1; sound(&h);
        assert!(h.contains(&format!("fill:spool:{id}")), "{h}");
        let r = ask(&s, json!({"do": "spool", "id": id}))["row"].clone();
        assert!(shown(&s, &Filling { spool: Some(r), ..filling() }).1.contains("Where does spool 1 hang"));
        let (s, _) = at(printer(false, json!({})));
        assert!(shown(&s, &filling()).1.contains("While the printer works"));
        assert!(shown(&s, &Filling { printer: "gone".into(), ..filling() }).1.contains("no printer"));
    }

    #[test]
    fn what_came_of_it() {
        let (s, _) = at(printer(true, json!({})));
        let with = |f: Filling| { let h = shown(&s, &Filling { slot: Some("1-3".into()), printer: "a".into(), ..f }).1; sound(&h); h };
        assert!(with(Filling { busy: true, ..Filling::default() }).contains("Waiting for the printer"));
        assert!(with(Filling { busy: true, slow: true, ..Filling::default() }).contains("has not confirmed"));
        let told = |t: Filled| with(Filling { told: Some(t), spool: Some(json!({"id": "x"})), ..Filling::default() });
        let h = told(Filled { state: "ask".into(), lines: vec!["Not in its <list>.".into()], name: "Generic PLA".into(), number: "00001".into(), ..Filled::default() });
        assert!(h.contains("&lt;list&gt;") && h.contains("Put in as Generic PLA") && h.contains("fill:yes"));
        let h = told(Filled { state: "done".into(), text: "Slot 1D is now x.".into(), back: true, ..Filled::default() });
        assert!(h.contains("fill:back") && !told(Filled { state: "done".into(), ..Filled::default() }).contains("fill:back"));
        assert!(told(Filled { state: "error".into(), trouble: Some(Trouble::new("busy", "No.", "Later.")), ..Filled::default() }).contains("fill:retry"));
    }
}
