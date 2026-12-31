//! "Skip a part": the plate of the running print from above. The person taps what came loose, says yes, and the printer goes on with the rest.
//! The printer's own list is the only one that counts: what is tapped here is sent back with the printer's own name for it.
use crate::{draw::icon, network::Net, words::escape as esc};
use station::wire::{Part, PartsNow, Plate, Printer, Trouble};
use std::fmt::Write;

#[derive(Clone, Debug, Default)]
pub struct Skipping {
    /// the id of the printer
    pub printer: String,
    /// None until the printer has answered
    pub plate: Option<Plate>,
    /// what a printer that is reached directly said about its parts
    pub now: Option<PartsNow>,
    pub chosen: Vec<String>,
    /// "Skip these?" is asked
    pub sure: bool,
    pub busy: bool,
    pub said: String,
    pub trouble: Option<Trouble>,
}

pub const LAST: &str = "At least one part has to stay. To end the whole print, stop it.";

impl Skipping {
    fn state<'a>(&'a self, p: Option<&'a Printer>) -> Option<&'a PartsNow> {
        self.now.as_ref().or_else(|| p?.parts.as_ref())
    }
    fn out(&self, p: Option<&Printer>, id: &str) -> bool {
        self.state(p).is_some_and(|n| n.skipped.iter().any(|x| x == id))
    }
    fn parts(&self) -> &[Part] {
        self.plate.as_ref().map_or(&[], |p| &p.parts)
    }
    /// The parts that are chosen and not left out yet, and how many stay then.
    fn wish(&self, p: Option<&Printer>) -> (Vec<&Part>, usize) {
        let there: Vec<&Part> = self.parts().iter().filter(|x| !self.out(p, &x.id)).collect();
        let some: Vec<&Part> = there.iter().copied().filter(|x| self.chosen.contains(&x.id)).collect();
        let left = there.len() - some.len();
        (some, left)
    }
    /// A tap on a part: chosen, or no longer. The last one can't be chosen.
    pub fn tap(&mut self, i: usize, p: Option<&Printer>) {
        self.said.clear();
        let Some(id) = self.parts().get(i).map(|x| x.id.clone()).filter(|id| !self.busy && !self.out(p, id)) else { return };
        if let Some(at) = self.chosen.iter().position(|c| *c == id) { self.chosen.remove(at); }
        else if self.wish(p).1 < 2 { self.said = LAST.into(); }
        else { self.chosen.push(id); }
    }
    /// What is asked for, by the printer's names.
    pub fn ids(&self, p: Option<&Printer>) -> Vec<String> {
        self.wish(p).0.into_iter().map(|x| x.id.clone()).collect()
    }
}

/// What stands in the box "Print" while this is open.
pub fn shown(n: &Net) -> String {
    let (Some(s), p) = (&n.skip, n.chosen()) else { return String::new() };
    let close = |main: bool| format!(r#"<button class="{}" id="skip-close" data-do="skip:close">Close</button></div>"#, if main { "main" } else { "wide" });
    let mut o = String::from(r#"<div class="for skipping">"#);
    if p.is_none_or(|p| !p.online || p.is_free()) { return o + "<p>This print is over.</p>" + &close(true) }
    if let Some(t) = s.trouble.as_ref().or(s.plate.as_ref().and_then(|x| x.trouble.as_ref())) {
        let _ = write!(o, r#"<div class="say bad" role="alert"><b>{}</b><p>{}</p></div>"#, esc(&t.text), esc(&t.hint));
        if s.plate.as_ref().is_none_or(|x| x.trouble.is_some()) { return o + &close(true) }
    }
    let Some(plate) = &s.plate else { return o + r#"<p role="status">Asking the printer what is on the plate</p><progress aria-label="Asking the printer"></progress>"# + &close(false) };
    if plate.parts.len() < 2 { return o + "<p>There is only one part on the plate. To end the print, stop it.</p>" + &close(true) }
    let (some, left) = s.wish(p);
    if s.sure && !some.is_empty() {
        let names = if some.len() > 3 { format!("{} parts", some.len()) } else { some.iter().map(|x| esc(&x.name)).collect::<Vec<_>>().join(", ") };
        let _ = write!(o, r#"<p><b>Skip {names}?</b></p><p>{} This can't be undone in this print.</p><div class="two"><button class="main" id="skip-yes" data-do="skip:yes">Skip</button><button class="wide" id="skip-no" data-do="skip:no">Cancel</button></div></div>"#,
            if left == 1 { "The printer goes on with the one that is left.".into() } else { format!("The printer goes on with the other {left}.") });
        return o;
    }
    o += "<p>Tap what came loose or went wrong. The printer leaves it as it is and goes on with the rest.</p>";
    o += &picture(s, p, plate);
    // by name, too: for small parts, for those without an outline, and for screen readers
    let now = s.state(p).and_then(|n| n.now.as_deref());
    o += r#"<ul class="parts">"#;
    for (i, x) in plate.parts.iter().enumerate() {
        let gone = s.out(p, &x.id);
        let _ = write!(o, r#"<li><button id="skip-{i}" data-do="skip:pick:{i}" aria-pressed="{}"{}>{}{}</button></li>"#, s.chosen.contains(&x.id) && !gone, if gone || s.busy { " disabled" } else { "" }, esc(&x.name), if gone { ", skipped" } else if now == Some(&x.id) { ", being printed" } else { "" });
    }
    o += "</ul>";
    if !s.said.is_empty() { let _ = write!(o, r#"<p class="q" role="status">{}</p>"#, esc(&s.said)); }
    if s.busy { o += r#"<progress aria-label="Telling the printer"></progress>"#; }
    let _ = write!(o, r#"<button class="main" id="skip-ask" data-do="skip:ask"{}>{}</button>"#, if some.is_empty() || s.busy { " disabled" } else { "" }, if some.len() > 1 { format!("Skip {} parts", some.len()) } else { "Skip it".into() });
    o + &close(false)
}

/// The button beside "Pause" and "Stop".
pub fn button(p: &Printer) -> String {
    let can = |what: &str| p.can.iter().any(|c| c == what);
    let button = |name: &str| format!(r#"<button class="wide" id="skip-open" data-do="skip:open">{}<span>{name}</span></button>"#, icon("bed"));
    if can("skip") { button("Skip a part") }
        else if can("may_skip") { format!(r#"<p class="q">Whether a part can be skipped depends on the printer's firmware.</p>{}"#, button("Ask the printer")) }
        else { String::new() }
}

/// The plate from above. y goes up here and down in a picture, so it is turned over.
fn picture(s: &Skipping, p: Option<&Printer>, plate: &Plate) -> String {
    let Some([l, f, r, b]) = plate.area.filter(|a| a.iter().all(|v| v.is_finite()) && a[2] > a[0] && a[3] > a[1]) else { return String::new() };
    let now = s.state(p).and_then(|n| n.now.as_deref());
    let line = |x: &Part| x.outlines.iter().filter(|o| o.len() > 2).map(|o| o.iter().enumerate().map(|(i, [x, y])| format!("{}{:.1} {:.1}", if i == 0 { "M" } else { "L" }, x - l, b - y)).collect::<String>() + "Z").collect::<String>();
    let (mut reach, mut shapes) = (String::new(), String::new());
    for (i, x) in plate.parts.iter().enumerate() {
        let d = line(x);
        if d.is_empty() { continue }
        let gone = s.out(p, &x.id);
        let what = if gone { "out" } else if s.chosen.contains(&x.id) { "on" } else if now == Some(&x.id) { "now" } else { "" };
        let does = if gone { String::new() } else { format!(r#" data-do="skip:pick:{i}""#) };
        // a finger is wider than a small part, so a rim around each counts, too; it lies under the shapes
        let _ = write!(reach, r#"<path class="reach" d="{d}"{does}/>"#);
        let _ = write!(shapes, r#"<path class="part {what}" d="{d}"{does}/>"#);
    }
    format!(r#"<svg class="plate" viewBox="0 0 {:.1} {:.1}" aria-hidden="true" focusable="false">{reach}{shapes}</svg><p class="q front">Front of the plate</p>"#, r - l, b - f)
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, plate, word};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::page::{doors, render, with};
    use wasm_bindgen_futures::spawn_local;

    /// The answer to the question for the parts.
    pub fn plate(p: Plate) {
        with(|a| if let Some(s) = a.s.net.skip.as_mut().filter(|s| s.printer == p.printer) { if p.trouble.is_none() || s.plate.is_none() { s.plate = Some(p); } });
    }
    /// The printer's word to an order to skip.
    pub fn word(printer: &str, trouble: Option<Trouble>) {
        with(|a| if let Some(s) = a.s.net.skip.as_mut().filter(|s| s.printer == printer) {
            s.busy = false;
            if trouble.is_none() { s.chosen.clear(); s.said = "Skipped. The rest goes on.".into(); }
            s.trouble = trouble;
        });
        look();
    }

    fn look() {
        let Some(printer) = with(|a| a.s.net.skip.as_ref().map(|s| s.printer.clone())) else { return };
        spawn_local(async move {
            let failed = match doors() {
                (Some(s), _) => s.parts(&printer).await.err(),
                (_, Some(d)) => match d.parts().await {
                    Ok((p, now)) => { with(|a| if let Some(s) = &mut a.s.net.skip { s.plate = Some(Plate { printer: s.printer.clone(), ..p }); s.now = Some(now); }); None }
                    Err(t) => Some(t),
                },
                _ => return,
            };
            if let Some(t) = failed { with(|a| if let Some(s) = a.s.net.skip.as_mut().filter(|s| s.plate.is_none()) { s.trouble = Some(t); }); }
            render();
        });
    }

    pub fn act(what: &str) {
        let (verb, rest) = what.split_once(':').unwrap_or((what, ""));
        match verb {
            "open" => { with(|a| a.s.net.skip = a.s.net.chosen().map(|p| Skipping { printer: p.id.clone(), ..Skipping::default() })); look() }
            "close" => with(|a| a.s.net.skip = None),
            "pick" => with(|a| { let p = a.s.net.chosen().cloned(); if let Some(s) = &mut a.s.net.skip { s.tap(rest.parse().unwrap_or(usize::MAX), p.as_ref()); } }),
            "ask" | "no" => with(|a| if let Some(s) = &mut a.s.net.skip { s.sure = verb == "ask"; }),
            "yes" => {
                let Some((printer, ids)) = with(|a| { let p = a.s.net.chosen().cloned(); let s = a.s.net.skip.as_mut()?; (s.sure, s.busy, s.trouble) = (false, true, None); Some((s.printer.clone(), s.ids(p.as_ref()))) }) else { return };
                spawn_local(async move {
                    match doors() {
                        // what the printer says to it comes by itself
                        (Some(s), _) => if let Err(t) = s.skip(&printer, ids).await { word(&printer, Some(t)); },
                        (_, Some(d)) => { let r = d.skip(&ids).await; word(&printer, r.err()); }
                        _ => {}
                    }
                    render();
                });
            }
            _ => {}
        }
        render();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::sound;
    use serde_json::json;

    fn net(skipped: &[&str], now: Option<&str>) -> Net {
        let p: Printer = serde_json::from_value(json!({"id": "p1", "name": "Shed", "family": "creality", "takes": "gcode", "online": true, "state": "printing", "mine": true, "can": ["pause", "stop", "skip"],
            "job": {"name": "clips"}, "parts": {"count": 3, "skipped": skipped, "now": now}})).unwrap();
        let part = |id: &str, name: &str, x: f32| Part { id: id.into(), name: name.into(), outlines: vec![vec![[x, 40.], [x + 20., 40.], [x + 20., 60.], [x, 60.]]] };
        let plate = Plate { printer: "p1".into(), parts: vec![part("A", "Clip (1)", 40.), part("B", "Clip <2>", 140.), part("C", "Lid", 90.)], area: Some([0., 0., 200., 100.]), trouble: None };
        Net { printers: vec![p], printer: "p1".into(), skip: Some(Skipping { printer: "p1".into(), plate: Some(plate), ..Skipping::default() }), ..Net::default() }
    }

    #[test]
    fn a_printer_that_does_not_say_whether_it_can() {
        let mut n = net(&[], None);
        assert!(button(&n.printers[0]).contains("Skip a part"));
        n.printers[0].can = vec!["pause".into(), "may_skip".into()];
        let h = button(&n.printers[0]);
        sound(&h);
        assert!(h.contains("depends on the printer's firmware") && h.contains("Ask the printer") && !h.contains("Skip a part"));
        n.printers[0].can = vec!["pause".into()];
        assert_eq!(button(&n.printers[0]), "");
    }

    #[test]
    fn the_tapped_part_is_the_one_that_is_sent() {
        let mut n = net(&[], Some("C"));
        let h = shown(&n);
        sound(&h);
        assert!(h.contains(r#"id="skip-ask" data-do="skip:ask" disabled"#) && h.contains("Lid, being printed") && h.contains("Clip &lt;2&gt;"), "{h}");
        // the second part stands on the right, its front edge toward the lower edge of the picture
        assert!(h.contains(r#"<path class="part " d="M140.0 60.0L160.0 60.0L160.0 40.0L140.0 40.0Z" data-do="skip:pick:1"/>"#), "{h}");
        let p = n.chosen().cloned();
        n.skip.as_mut().unwrap().tap(1, p.as_ref());
        assert_eq!(n.skip.as_ref().unwrap().ids(p.as_ref()), ["B"]);
        n.skip.as_mut().unwrap().sure = true;
        let h = shown(&n);
        sound(&h);
        assert!(h.contains("Skip Clip &lt;2&gt;?") && h.contains("with the other 2") && h.contains("can't be undone"), "{h}");
        // tapped again: not chosen any more, so nothing is asked
        n.skip.as_mut().unwrap().tap(1, p.as_ref());
        assert!(!shown(&n).contains("can't be undone"));
    }

    #[test]
    fn the_last_one_stays() {
        let mut n = net(&["A"], None);
        let p = n.chosen().cloned();
        let s = n.skip.as_mut().unwrap();
        s.tap(0, p.as_ref());
        assert!(s.chosen.is_empty(), "it is out already");
        s.tap(1, p.as_ref());
        s.tap(2, p.as_ref());
        assert_eq!((s.ids(p.as_ref()), s.said.as_str()), (vec!["B".to_string()], LAST));
        s.sure = true;
        assert!(shown(&n).contains("the one that is left"));
        let n = net(&["A"], None);
        let h = shown(&n);
        assert!(h.contains("Clip (1), skipped") && h.contains(r#"<path class="part out""#) && !h.contains("skip:pick:0\"/>"), "{h}");
    }

    #[test]
    fn every_other_case_has_words() {
        let mut n = net(&[], None);
        n.skip.as_mut().unwrap().plate = None;
        assert!(shown(&n).contains("Asking the printer"));
        n.skip.as_mut().unwrap().plate = Some(Plate { trouble: Some(Trouble::new("not_found", "This print file does not name its parts.", "Switch on <it>")), ..Plate::default() });
        let h = shown(&n);
        sound(&h);
        assert!(h.contains("does not name its parts") && h.contains("&lt;it&gt;") && !h.contains("skip:ask"));
        n = net(&[], None);
        n.skip.as_mut().unwrap().plate.as_mut().unwrap().parts.truncate(1);
        assert!(shown(&n).contains("only one part"));
        // no outlines: the names are still there
        n = net(&[], None);
        n.skip.as_mut().unwrap().plate.as_mut().unwrap().parts.iter_mut().for_each(|p| p.outlines.clear());
        n.skip.as_mut().unwrap().plate.as_mut().unwrap().area = None;
        let h = shown(&n);
        assert!(!h.contains("<svg class=\"plate\"") && h.contains("skip:pick:2"));
        // refused: said, and the picture stays
        n = net(&[], None);
        n.skip.as_mut().unwrap().trouble = Some(Trouble::new("busy", "This part is being printed at this moment.", "Wait"));
        let h = shown(&n);
        assert!(h.contains("at this moment") && h.contains("skip:ask"));
        n.printers[0].state = "finished".into();
        assert!(shown(&n).contains("This print is over"));
        assert!(button(&n.printers[0]).contains("skip:open"));
        n.printers[0].can.clear();
        assert!(button(&n.printers[0]).is_empty());
    }
}
