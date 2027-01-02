//! Prints that wait on the station: what this browser has put there can be started, moved, taken away, or get a time of its own. Nothing starts
//! without the question whether the plate is empty; at a set time only if the owner of the station has allowed it there.
use crate::{
    draw::icon,
    network::{Net, called, can},
    words::{clock, escape as esc, number},
};
use station::wire::{Printer, Trouble, Waiting, propose};
use std::fmt::Write;

/// One of them is about to start.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Starting {
    pub id: String,
    pub printer: String,
    pub slots: Vec<Option<String>>,
    /// "Is the plate empty?" is asked
    pub asking: bool,
    /// the yes is on its way: a second tap is not a second order
    pub sent: bool,
    /// a time is being chosen: what stands in the field, and what that is in seconds since 1970
    pub timing: bool,
    pub typed: String,
    pub at: Option<i64>,
    pub trouble: Option<Trouble>,
}

/// The time here: seconds since 1970, and the minutes to add for this place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Here {
    pub now: i64,
    pub zone: i64,
}

/// "today, 22:30", "tomorrow, 06:00", "in 3 days, 06:00"
pub fn moment(at: i64, here: Here) -> String {
    let day = |t: i64| (t + here.zone * 60).div_euclid(86_400);
    let of_day = (at + here.zone * 60).rem_euclid(86_400);
    let word = match day(at) - day(here.now) { 0 => "today".into(), 1 => "tomorrow".into(), n => format!("in {n} days") };
    format!("{word}, {:02}:{:02}", of_day / 3600, of_day % 3600 / 60)
}

fn one(n: &Net) -> Option<(&Starting, &Waiting)> {
    let s = n.starting.as_ref()?;
    Some((s, n.queue.as_ref()?.waiting.iter().find(|w| w.id == s.id)?))
}
fn printer<'a>(n: &'a Net, id: &str) -> Option<&'a Printer> {
    n.printers.iter().find(|p| p.id == id)
}

impl Net {
    /// Opens the start of one that waits: for its own printer, else for the chosen one, else for the first that takes such a file.
    pub fn begin(&mut self, id: &str) {
        let Some(w) = self.queue.as_ref().and_then(|q| q.waiting.iter().find(|w| w.id == id && w.mine && !w.going)).cloned() else { return };
        let fits = |p: &&Printer| p.takes == w.takes;
        let own = w.printer.as_deref().and_then(|p| printer(self, p)).or_else(|| self.chosen().filter(fits)).or_else(|| self.printers.iter().find(fits));
        let Some(p) = own.map(|p| p.id.clone()) else { return };
        self.starting = Some(Starting { id: w.id, printer: p, ..Starting::default() });
        self.touch = Default::default();
        self.feed();
    }
    /// Slots for it, again when the printer tells of other ones; what was chosen and is still there stays.
    pub fn feed(&mut self) {
        let Some((s, w)) = one(self) else { return self.starting = None };
        let Some(p) = printer(self, &s.printer) else { return };
        if !can(p, "slots") { if let Some(s) = &mut self.starting { s.slots.clear(); } return }
        let there = |id: &Option<String>| id.as_ref().is_some_and(|id| p.slots.iter().any(|x| x.id == *id && x.filled != Some(false)));
        let new = propose(&w.filaments, &w.used, &p.slots);
        let slots = if s.slots.len() == new.len() { s.slots.iter().zip(new).map(|(o, n)| if there(o) { o.clone() } else { n }).collect() } else { new };
        if let Some(s) = &mut self.starting { s.slots = slots; }
    }
    /// It can start now: the printer is free, and every filament has its slot.
    pub fn startable(&self) -> bool {
        let Some((s, w)) = one(self) else { return false };
        printer(self, &s.printer).is_some_and(|p| p.is_free() && can(p, "start") && (!can(p, "slots") || crate::feeding::complete(p, &w.filaments, &w.used, &s.slots, &self.touch)))
    }
}

/// Filament `i` of the picture comes from place `j`.
pub fn join(n: &mut Net, i: usize, j: usize) {
    let Some((s, w)) = one(n) else { return };
    let k = (0..w.filaments.len()).filter(|k| w.used.get(*k) == Some(&true)).nth(i);
    let id = printer(n, &s.printer).and_then(|p| crate::feeding::drawn(p, &w.used, &s.slots, &n.touch).get(j).map(|x| x.id.clone()));
    if let (Some(k), Some(id), Some(s)) = (k, id, &mut n.starting) && let Some(x) = s.slots.get_mut(k) { *x = Some(id); }
}
/// The `k`th line about filament `i`, to be said yes to.
pub fn words(n: &Net, i: usize, k: usize) -> Option<String> {
    let (s, w) = one(n)?;
    crate::feeding::words_of(printer(n, &s.printer)?, &w.filaments, &w.used, &[], &s.slots, i, k)
}

/// The list under the printers.
pub fn shown(n: &Net) -> String {
    let Some(q) = n.queue.as_ref().filter(|q| !q.waiting.is_empty()) else { return String::new() };
    let mut o = String::from(r#"<h3>Queue on the station</h3><ul class="queue">"#);
    let last = q.waiting.len() - 1;
    for (i, w) in q.waiting.iter().enumerate() {
        let mut about = Vec::new();
        if let Some(s) = w.seconds { about.push(clock(s as f64)); }
        if w.grams > 0. { about.push(format!("{} g", number(w.grams, 0))); }
        about.push(w.printer.as_deref().and_then(|p| printer(n, p)).map_or("for any printer".into(), |p| format!("for {}", called(p))));
        if !w.mine { about.push("not from this browser".into()); }
        let _ = write!(o, "<li><b>{}</b><small>{}</small>", esc(&w.name), about.join(", "));
        if w.going { o += r#"<small role="status">On its way to the printer</small>"#; }
        if let Some(at) = w.at { let _ = write!(o, "<small><b>Starts by itself: {}</b></small>", moment(at, n.here)); }
        if let Some(t) = &w.trouble { let _ = write!(o, r#"<div class="say warn"><b>{}</b><p>{}</p></div>"#, esc(&t.text), esc(&t.hint)); }
        // every button carries the mark of its print and not its place: the list may have changed since it was drawn
        let b = |id: &str, does: &str, name: &str, off: bool| format!(r#"<button class="quiet" id="queue-{id}-{i}" data-do="queue:{does}:{}" aria-label="{name}: {}"{}>"#, esc(&w.id), esc(&w.name), if off { " disabled" } else { "" });
        if w.mine && !w.going && n.removing.as_deref() == Some(&w.id) {
            // what is harmless stands where "Remove" was, so a double tap takes nothing away
            o += &(r#"<p>Remove it from the queue? Your project is not changed.</p><div class="acts">"#.to_string() + &b("remove-yes", "remove-yes", "Yes, remove", false) + "Yes, remove</button>" + &b("remove", "keep", "Keep it", false) + "Keep it</button></div>");
        } else if w.mine && !w.going {
            o += r#"<div class="acts">"#;
            o += &if w.at.is_some() { b("untime", "untime", "Don't start by itself", false) + "Don't start by itself</button>" } else { b("start", "start", "Start", false) + "Start…</button>" };
            if last > 0 { o += &(b("up", "up", "Earlier", i == 0) + "↑</button>" + &b("down", "down", "Later", i == last) + "↓</button>"); }
            o += &(b("remove", "remove", "Remove", false) + "Remove</button></div>");
        }
        o += "</li>";
    }
    o + "</ul>"
}

/// One of them, before it starts: the printer, the slots, then the question.
pub fn start(n: &Net) -> String {
    let back = |name: &str| format!(r#"<button class="wide" id="queue-leave" data-do="queue:leave">{name}</button></div>"#);
    let Some((s, w)) = one(n) else { return format!(r#"<div class="for"><p>This print is no longer in the queue.</p>{}"#, back("Back")) };
    let mut o = format!(r#"<div class="for"><p><b>{}</b><br><small>{}{} g</small></p>"#, esc(&w.name), w.seconds.map_or(String::new(), |s| clock(s as f64) + ", "), number(w.grams, 0));
    if let Some(t) = &s.trouble { let _ = write!(o, r#"<div class="say bad" role="alert"><b>{}</b><p>{}</p></div>"#, esc(&t.text), esc(&t.hint)); }
    let Some(p) = printer(n, &s.printer) else { return o + "<p>Its printer is not set up on the station any more.</p>" + &back("Back") };
    if s.asking {
        let _ = write!(o, r#"<p><b>Is the plate empty?</b></p><p>Look at {}: the last print has to be off the plate, and the plate has to be in its place.</p><button class="main" id="queue-yes" data-do="queue:yes"{}>Yes, print</button>"#, called(p), if s.sent { " disabled" } else { "" });
        return o + &back("Not yet");
    }
    let off = if n.startable() { "" } else { " disabled" };
    if s.timing {
        let _ = write!(o, r#"<p>A printer that runs alone can fail, and in rare cases burn. Only do this if somebody is in the house, a smoke alarm is near, and you know this print. It only starts if the printer is just as you left it: nothing printed since, the same filament, and still connected. The station has to stay on.</p><label class="line">Start at<input type="datetime-local" id="queue-at" data-do="queue-at" value="{}" step="60"></label>"#, esc(&s.typed));
        if let Some(at) = s.at { let _ = write!(o, r#"<p role="status">{}</p>"#, moment(at, n.here)); }
        let _ = write!(o, r#"<p><b>Is the plate of {} empty, and will it stay empty until then?</b> You might not be there when it starts.</p><button class="main" id="queue-time" data-do="queue:time"{}>It is empty, start it then</button>"#, called(p), if s.at.is_some_and(|at| at > n.here.now) { off } else { " disabled" });
        return o + &back("Back");
    }
    let others: Vec<&Printer> = n.printers.iter().filter(|p| p.takes == w.takes).collect();
    if w.printer.is_none() && others.len() > 1 {
        o += r#"<label class="line">Printer<select id="queue-printer" data-do="queue-printer">"#;
        for x in others { let _ = write!(o, r#"<option value="{}"{}>{}</option>"#, esc(&x.id), if x.id == p.id { " selected" } else { "" }, called(x)); }
        o += "</select></label>";
    } else { let _ = write!(o, "<p>{} <b>{}</b></p>", icon("printer"), called(p)); }
    if can(p, "slots") { o += &crate::feeding::feeds(p, &w.filaments, &w.used, &[], &s.slots, &n.touch, "queue-slot", None); }
    if !p.is_free() { o += r#"<p class="q">The printer is not free right now.</p>"#; }
    let _ = write!(o, r#"<button class="main" id="queue-print" data-do="queue:ask"{off}>Print</button>"#);
    if n.queue.as_ref().is_some_and(|q| q.times) { let _ = write!(o, r#"<button class="wide" id="queue-later" data-do="queue:later"{off}>At a set time…</button>"#); }
    o + &back("Leave it in the queue")
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, choose, look};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::page::{doors, render, with};
    use station::wire::{Filament, Queue, Start};
    use wasm_bindgen_futures::spawn_local;

    thread_local! { static MOVED: std::cell::Cell<f64> = const { std::cell::Cell::new(0.) }; }
    fn here() -> Here {
        let d = js_sys::Date::new_0();
        Here { now: (d.get_time() / 1000.) as i64, zone: -(d.get_timezone_offset() as i64) }
    }
    /// What waits, when it has changed or the connection is new.
    pub fn look(q: Option<Queue>) {
        if let Some(q) = q { return with(|a| { a.s.net.here = here(); a.s.net.queue = Some(q); a.s.net.feed(); }) }
        spawn_local(async move { if let (Some(s), _) = doors() { if let Ok(q) = s.queue().await { look(Some(q)); render(); } } });
    }
    fn failed(t: Trouble) {
        with(|a| match &mut a.s.net.starting { Some(s) => { s.trouble = Some(t); (s.asking, s.sent) = (false, false); } None => a.s.net.trouble = Some(t) });
        render();
    }
    /// An order whose answer is only heard when it did not work; what changed comes by itself.
    fn order<F: Future<Output = Result<(), Trouble>> + 'static>(f: impl FnOnce(station::web::Station) -> F + 'static) {
        spawn_local(async move { if let (Some(s), _) = doors() { if let Err(t) = f(s).await { failed(t); } } });
    }

    /// The printer and the slots as they are chosen now; none while it can't start.
    fn wish(all: &crate::state::State) -> Option<Start> {
        let n = &all.net;
        let (s, w) = one(n)?;
        let filaments = w.filaments.iter().enumerate().map(|(i, f)| Filament { slot: s.slots.get(i).cloned().flatten(), ..f.clone() }).collect();
        n.startable().then(|| Start { id: s.id.clone(), printer: s.printer.clone(), level_bed: None, timelapse: None, filaments, spool: n.printers.iter().find(|p| p.id == s.printer).and_then(|p| crate::spoolman_box::chosen(all, p, &w.model, &w.used)) })
    }

    /// The fields of the dialog.
    pub fn choose(what: &str, value: &str) {
        with(|a| {
            a.s.net.here = here();
            if let Some(s) = &mut a.s.net.starting {
                match what {
                    "queue-at" => { s.typed = value.into(); let t = js_sys::Date::parse(value); s.at = t.is_finite().then_some((t / 1000.) as i64); }
                    "queue-printer" => { s.printer = value.into(); s.slots.clear(); }
                    _ => {}
                }
            }
            a.s.net.feed();
        });
        render();
    }

    pub fn act(what: &str) {
        let (verb, rest) = what.split_once(':').unwrap_or((what, ""));
        let (id, place) = with(|a| a.s.net.queue.as_ref().and_then(|q| q.waiting.iter().position(|w| w.id == rest))).map_or((None, 0), |i| (Some(rest.to_string()), i));
        // the second tap of two quick ones would take the print that has just come to this place back again
        if matches!(verb, "up" | "down") { let now = js_sys::Date::now(); if now - MOVED.replace(now) < 400. { return } }
        match (verb, id) {
            ("start", Some(id)) => with(|a| { a.s.net.trouble = None; a.s.net.begin(&id); }),
            ("up", Some(id)) => order(move |s| async move { s.move_to(&id, place.saturating_sub(1)).await }),
            ("down", Some(id)) => order(move |s| async move { s.move_to(&id, place + 1).await }),
            ("remove", Some(id)) => with(|a| a.s.net.removing = Some(id)),
            ("keep", _) => with(|a| a.s.net.removing = None),
            ("remove-yes", Some(id)) => { with(|a| a.s.net.removing = None); order(move |s| async move { s.remove(&id).await }) }
            ("untime", Some(id)) => order(move |s| async move { s.set_time(&id, None, None).await }),
            ("leave", _) => with(|a| match &mut a.s.net.starting { Some(s) if s.asking || s.timing => (s.asking, s.timing) = (false, false), s => *s = None }),
            ("ask", _) => with(|a| if let Some(s) = &mut a.s.net.starting { (s.asking, s.trouble) = (true, None); }),
            ("later", _) => with(|a| { a.s.net.here = here(); if let Some(s) = &mut a.s.net.starting { (s.timing, s.trouble) = (true, None); } }),
            ("yes", _) => {
                if with(|a| a.s.net.starting.as_ref().is_none_or(|s| s.sent || !s.asking)) { return }
                let start = with(|a| wish(&a.s));
                with(|a| if let Some(s) = &mut a.s.net.starting { s.sent = start.is_some(); });
                let Some(start) = start else { return with(|a| if let Some(s) = &mut a.s.net.starting { s.asking = false; }) };
                spawn_local(async move {
                    let (Some(s), _) = doors() else { return };
                    match s.start(start).await {
                        // from here on it is told like any other print
                        Ok(job) => { with(|a| { a.s.net.starting = None; if a.s.net.job.as_ref().is_none_or(|j| j.job != job.job) { a.s.net.job = Some(job); } }); render(); }
                        Err(t) => failed(t),
                    }
                });
            }
            ("time", _) => {
                let Some((id, at, start)) = with(|a| Some((a.s.net.starting.as_ref()?.id.clone(), a.s.net.starting.as_ref()?.at?, wish(&a.s)?))) else { return };
                spawn_local(async move {
                    let (Some(s), _) = doors() else { return };
                    match s.set_time(&id, Some(at), Some(start)).await { Ok(()) => { with(|a| a.s.net.starting = None); render(); } Err(t) => failed(t) }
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
    use station::wire::Queue;

    fn net(times: bool) -> Net {
        let printer = |id: &str, state: &str, takes: &str| -> Printer {
            serde_json::from_value(json!({"id": id, "name": format!("Shed {id}"), "family": "creality", "takes": takes, "online": true, "state": state, "can": ["start", "slots"],
                "slots": [{"id": "a", "label": "1A", "material": "PLA", "color": "#FF0000", "filled": true}, {"id": "b", "label": "1B", "material": "PETG", "color": "#00FF00", "filled": true}]})).unwrap()
        };
        let one = |id: &str, printer: Option<&str>, mine: bool| -> Waiting {
            serde_json::from_value(json!({"id": id, "name": format!("{id} <b>.gcode"), "printer": printer, "takes": "gcode", "seconds": 960, "grams": 6.4, "mine": mine,
                "filaments": [{"material": "PLA", "color": "#FF0000"}, {"material": "PETG", "color": "#00FF00"}], "used": [false, true]})).unwrap()
        };
        let waiting = vec![one("w1", Some("p1"), true), one("w2", None, true), one("w3", Some("p1"), false)];
        Net { printers: vec![printer("p0", "idle", "gcode.3mf"), printer("p1", "idle", "gcode"), printer("p2", "printing", "gcode")], printer: "p0".into(), queue: Some(Queue { waiting, times }), here: Here { now: 1_798_700_000, zone: 60 }, ..Net::default() }
    }

    #[test]
    fn only_its_own_can_be_changed() {
        let mut n = net(false);
        n.queue.as_mut().unwrap().waiting[1].at = Some(1_798_700_000 + 3600);
        n.queue.as_mut().unwrap().waiting[0].trouble = Some(Trouble::new("busy", "The printer <is> not free.", "Wait"));
        let h = shown(&n);
        sound(&h);
        assert!(h.contains("queue:start:w1") && h.contains("queue:untime:w2") && !h.contains("queue:start:w2") && !h.contains(":w3\"") && h.contains("not from this browser"), "{h}");
        assert!(h.contains("for Shed p1") && h.contains("for any printer") && h.contains("The printer &lt;is&gt; not free.") && h.contains("16 min, 6 g"), "{h}");
        // removing is asked first, and only for that one
        n.removing = Some("w1".into());
        let h = shown(&n);
        sound(&h);
        assert!(h.contains("queue:remove-yes:w1") && h.contains(r#"id="queue-remove-0" data-do="queue:keep:w1""#) && !h.contains("queue:start:w1") && h.contains("queue:remove:w2"), "{h}");
        n.begin("w3");
        assert!(n.starting.is_none(), "somebody else's");
        n.queue = None;
        assert!(shown(&n).is_empty());
    }

    #[test]
    fn the_right_printer_and_slots() {
        let mut n = net(true);
        n.begin("w2");
        let s = n.starting.clone().unwrap();
        assert_eq!((s.printer.as_str(), s.slots.as_slice()), ("p1", &[None, Some("b".to_string())][..]), "the first that takes such a file");
        assert!(n.startable());
        let h = start(&n);
        sound(&h);
        assert!(h.contains("queue-printer") && !h.contains("Shed p0") && h.contains("queue:later") && h.contains("feed:touch:queue-slot:0"), "{h}");
        // what was chosen stays when the printer tells again; a slot that is empty now does not
        n.starting.as_mut().unwrap().slots[1] = Some("a".into());
        n.feed();
        assert_eq!(n.starting.as_ref().unwrap().slots[1].as_deref(), Some("a"));
        n.printers[1].slots[0].filled = Some(false);
        n.feed();
        assert_eq!(n.starting.as_ref().unwrap().slots[1].as_deref(), Some("b"));
        n.starting.as_mut().unwrap().asking = true;
        let h = start(&n);
        sound(&h);
        assert!(h.contains("Is the plate empty?") && h.contains("queue:yes"));
        n.printers[1].state = "printing".into();
        n.starting.as_mut().unwrap().asking = false;
        assert!(!n.startable() && start(&n).contains(r#"data-do="queue:ask" disabled"#));
        // it was started or removed elsewhere
        n.queue.as_mut().unwrap().waiting.clear();
        assert!(start(&n).contains("no longer in the queue"));
        n.feed();
        assert!(n.starting.is_none());
    }

    #[test]
    fn times() {
        let mut n = net(false);
        n.begin("w1");
        assert!(!start(&n).contains("queue:later"), "the station does not allow it");
        n = net(true);
        n.begin("w1");
        n.starting.as_mut().unwrap().timing = true;
        let h = start(&n);
        sound(&h);
        assert!(h.contains("smoke alarm") && h.contains(r#"data-do="queue:time" disabled"#));
        n.starting.as_mut().unwrap().at = Some(n.here.now - 5);
        assert!(start(&n).contains(r#"data-do="queue:time" disabled"#), "gone by");
        n.starting.as_mut().unwrap().at = Some(n.here.now + 9000);
        assert!(!start(&n).contains("disabled"));
        let here = Here { now: 1_798_700_000, zone: 60 };   // 31 December 2026, 07:53 there
        assert_eq!([0, 3600 * 17, 3600 * 24, 3600 * 72].map(|s| moment(here.now + s, here)), ["today, 07:53", "tomorrow, 00:53", "tomorrow, 07:53", "in 3 days, 07:53"]);
    }
}
