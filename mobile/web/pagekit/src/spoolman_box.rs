//! "Spoolman": the person's own spools come from there, and what was used goes there. A page cannot reach a Spoolman itself (it lets no other
//! web address in, and a page of the internet may not talk to plain http), so it asks through the print station, or through a Klipper printer
//! that reports to it. What Spoolman's answers mean for the spools is in lookkit/src/spoolman.rs, how it is asked in the engine's
//! src/printers/src/spoolman.rs; here is what is shown, and the order: what it was told is first written down, then confirmed.
use crate::{
    draw::icon,
    network::{Link, Way},
    state::State,
    stock_box::{ask, button, list},
    words::escape as esc,
};
use serde_json::{Value, json};
use station::wire::{Printer, SpoolNumber, Trouble};
use std::fmt::Write;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// there is a Spoolman behind the open connection; `None`: not known, or not connected
    pub there: Option<bool>,
    pub busy: bool,
    pub trouble: Option<Trouble>,
    /// when its list was read last: "10:24"
    pub read: String,
}

/// the same words as in the app and in the wiki
const TELLS: &str = "What your prints take is told to Spoolman. A printer that reports to Spoolman by itself is left alone, so nothing counts twice. If Spoolman can't be reached, it is told later.";

/// The box "Spoolman".
pub fn dialog(s: &State) -> String {
    let (v, n) = (&s.shelves, &s.net);
    let mut o = String::from(r#"<div class="for">"#);
    if let Some(t) = &v.trouble { let _ = write!(o, r#"<div class="say bad" role="alert"><b>{}</b>{}</div>"#, esc(&t.text), if t.hint.is_empty() { String::new() } else { format!("<p>{}</p>", esc(&t.hint)) }); }
    let wait = |what: &str| format!(r#"<div role="status"><p>{what}</p><progress aria-label="{what}"></progress></div>"#);
    match (n.link, v.there) {
        (Link::Off, _) if n.known.is_none() => {
            o += "<p>Spoolman is a free program for the spools of all your programs and printers. If one runs in your network, your spools can come from there.</p>";
            o += r#"<p class="q">This page reaches it through a print station, or through a Klipper printer that reports to it already. Connect one of them first.</p>"#;
            o += r#"<button class="main" id="shelves-net" data-do="net:start">Connect</button>"#;
        }
        (Link::Off, _) => { let _ = write!(o, r#"<p>Your spools come through {}.</p><button class="main" id="shelves-open" data-do="shelves:open">Get my spools</button>"#, esc(n.known.as_deref().unwrap_or("the station"))); }
        (Link::Pairing | Link::Opening, _) | (Link::Open, None) => o += &wait("Connecting"),
        (Link::Open, Some(false)) if n.way == Way::Cable => o += r#"<p>On the USB cable the page can't reach a Spoolman.</p><p class="q">What your prints take stays in My spools. When you connect a print station later, it is told then.</p>"#,
        (Link::Open, Some(false)) if n.way == Way::Station => o += r#"<p>This station does not know where your Spoolman is.</p><p class="q">On the station, open My spools, then Spoolman in its menu, and type the address. For the station without a window: print-station spoolman ADDRESS</p>"#,
        (Link::Open, Some(false)) => o += r#"<p>This printer does not report to a Spoolman.</p><p class="q">Its Moonraker needs a section [spoolman] with the address of yours. Or connect a print station instead.</p>"#,
        (Link::Open, Some(true)) => {
            if v.busy { o += &wait("Reading your spools") }
            else { let _ = write!(o, r#"{}<button class="main" id="shelves-sync" data-do="shelves:sync">{}</button>"#, if v.read.is_empty() { String::new() } else { format!("<p>Last read at {}.</p>", esc(&v.read)) }, if v.read.is_empty() { "Get my spools" } else { "Read again" }); }
            let _ = write!(o, r#"<p class="q">{TELLS}</p>"#);
        }
    }
    o + &button("shelves-back", "stock:spools", "spool", "My spools") + "</div>"
}

/// The spool that hangs for the only filament of a print: its name, and its number in Spoolman. `None`: none hangs, or there are several filaments,
/// which Klipper counts on one spool all the same.
fn hangs(s: &State, model: &str, used: &[bool]) -> Option<(String, Option<i64>)> {
    let mut all = used.iter().enumerate().filter(|(_, u)| **u);
    let (Some((i, _)), None) = (all.next(), all.next()) else { return None };
    let r = ask(s, json!({"do": "slots", "printer": model, "filaments": [{"slot": i + 1}]}));
    list(&r["slots"]).iter().find(|x| x["spool"].is_string()).map(|x| (x["title"].as_str().unwrap_or("").to_string(), x["spoolman"].as_i64()))
}
/// For a printer that reports to Spoolman by itself: which spool it is told this print is from.
pub fn chosen(s: &State, p: &Printer, model: &str, used: &[bool]) -> Option<SpoolNumber> {
    p.reports?;
    hangs(s, model, used).map(|(_, number)| SpoolNumber { number })
}
/// The same in words, before the print starts: the printer would go on with the spool of the last one.
pub fn says(s: &State, p: &Printer, model: &str, used: &[bool]) -> String {
    let Some(now) = p.reports else { return String::new() };
    let t = match (hangs(s, model, used), now.number) {
        (Some((name, Some(n))), _) => format!("The printer reports this print to spool {n} of Spoolman: {}.", esc(&name)),
        (Some((name, None)), _) => format!("{} is not in Spoolman, so the printer reports nothing for this print.", esc(&name)),
        (None, None) => "The printer reports to no spool of Spoolman.".into(),
        (None, Some(n)) => format!("The printer reports this print to spool {n} of Spoolman, as it is set there."),
    };
    format!(r#"<p class="q reports">{} {t}</p>"#, icon("spool"))
}
/// Whose spools are in Spoolman.
pub fn any(s: &State) -> bool {
    !list(&ask(s, json!({"do": "spoolman_owed"}))["list"]).is_empty()
}
/// What the shelf says is owed, as the station wants it.
pub fn owed(s: &State) -> Vec<station::wire::Owed> {
    list(&ask(s, json!({"do": "spoolman_owed"}))["list"]).iter().filter_map(|x| serde_json::from_value(x.clone()).ok()).collect()
}
/// One word of Spoolman's becomes a question to the shelf.
pub fn word(w: &station::wire::Spools) -> Option<Value> {
    use station::wire::Spools::*;
    match w {
        Told { spool, grams } => Some(json!({"do": "spoolman_told", "spool": spool, "grams": grams})),
        Gone { spool, .. } => Some(json!({"do": "spoolman_gone", "spool": spool})),
        _ => None,
    }
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, closed, heard, opened, soon};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{
        page::{dialog as open_box, doors, net_open, render, sleep, window, with},
        state::Dialog,
        stock_box::{What, kept, newest},
    };
    use station::{spoolman::{self, Open, Say}, wire::Spools};
    use std::{cell::{Cell, RefCell}, collections::VecDeque};
    use wasm_bindgen_futures::spawn_local;

    /// changes that went out through a printer and of which it is not certain that they were written down here; through a station it keeps them
    const OPEN: &str = "oneslicer-web.spoolman";
    /// another window of the page is at it
    const LOCK: &str = "oneslicer-web.spoolman-busy";

    enum Do { Sync, Word(Spools) }
    thread_local! {
        static LINE: RefCell<VecDeque<Do>> = const { RefCell::new(VecDeque::new()) };
        static BUSY: Cell<bool> = const { Cell::new(false) };
        static LIST: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
        static FRESH: Cell<bool> = const { Cell::new(true) };
        static LATER: Cell<u32> = const { Cell::new(0) };
    }
    fn storage() -> Option<web_sys::Storage> { window().local_storage().ok().flatten() }

    /// One after the other: what was told has to be written down before anything else is asked.
    fn push(d: Do) {
        LINE.with_borrow_mut(|l| l.push_back(d));
        if BUSY.replace(true) { return }
        spawn_local(async { while let Some(d) = LINE.with_borrow_mut(VecDeque::pop_front) { match d { Do::Sync => sync().await, Do::Word(w) => take(w).await } } BUSY.set(false); });
    }

    /// The connection is open. `there`: a Spoolman is behind it. What is owed goes out at once; the list is read when spools are from there already.
    pub fn opened(there: bool) {
        FRESH.set(true);
        let go = with(|a| { let v = &mut a.s.shelves; (v.there, v.trouble) = (Some(there), None); v.busy = false; there && (matches!(a.s.dialog, Some(Dialog::Stock(What::Spoolman))) || any(&a.s)) });
        if go { push(Do::Sync) }
    }
    pub fn closed() { with(|a| { let v = &mut a.s.shelves; (v.there, v.busy) = (None, false); }); }
    pub fn heard(w: Spools) { push(Do::Word(w)) }
    /// Something was weighed, typed or printed: it goes there a moment later, all of it together.
    pub fn soon() {
        let turn = LATER.get().wrapping_add(1); LATER.set(turn);
        spawn_local(async move { sleep(3000).await; if LATER.get() == turn && with(|a| a.s.shelves.there == Some(true) && !a.s.shelves.busy && any(&a.s)) { push(Do::Sync) } });
    }

    fn end(t: Option<Trouble>) { with(|a| { let v = &mut a.s.shelves; v.busy = false; v.trouble = t; }); LIST.with_borrow_mut(Vec::clear); if let Some(s) = storage() { let _ = s.remove_item(LOCK); } render(); }
    async fn sync() {
        if with(|a| a.s.shelves.there != Some(true) || a.s.shelves.busy) { return }
        // another window of the page would tell the same once more
        let now = js_sys::Date::now(); let s = storage();
        if s.as_ref().and_then(|s| s.get_item(LOCK).ok().flatten()).and_then(|t| t.parse::<f64>().ok()).is_some_and(|t| (0.0..60_000.0).contains(&(now - t))) { return }
        if let Some(s) = &s { let _ = s.set_item(LOCK, &now.to_string()); }
        with(|a| { let v = &mut a.s.shelves; (v.busy, v.trouble) = (true, None); }); render();
        newest().await;
        let owed = with(|a| owed(&a.s));
        match doors() {
            // the rest comes as news
            (Some(st), _) => if let Err(t) = st.spools(owed, FRESH.replace(false)).await { end((t.kind != "busy").then_some(t)) },
            (_, Some(d)) => {
                let read = || storage()?.get_item(OPEN).ok()?.and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok()).map(|l| l.iter().filter_map(Open::read).collect::<Vec<_>>());
                let store = |l: &[Open]| storage().is_some_and(|s| if l.is_empty() { s.remove_item(OPEN) } else { s.set_item(OPEN, &Value::from(l.iter().map(Open::json).collect::<Vec<_>>()).to_string()) }.is_ok());
                let mut open = read().unwrap_or_default();
                let (said, r) = d.spools(owed, &mut open, store).await;
                for one in said {
                    let w = match one { Say::Told { spool, grams } => Spools::Told { spool, grams }, Say::Gone { spool, grams } => Spools::Gone { spool, grams }, Say::Refused { spool, words } => Spools::Refused { spool, trouble: Trouble::new("refused", "Spoolman did not take this.", words) } };
                    let told = if let Spools::Told { spool, grams } = &w { Some((spool.clone(), *grams)) } else { None };
                    take(w).await;
                    if let Some((spool, grams)) = told { spoolman::heard(&mut open, &spool, grams); store(&open); }
                }
                match r { Ok(round) => { LIST.replace(round.spools); take(Spools::Done { currency: round.currency }).await } Err(t) => end(Some(t)) }
            }
            _ => end(None),
        }
    }
    async fn take(w: Spools) {
        if let Some(q) = word(&w) { with(|a| ask(&a.s, q)); kept().await; }
        match w {
            Spools::Told { spool, grams } => if let (Some(st), _) = doors() { let _ = st.heard(&spool, grams).await; },
            Spools::Gone { .. } => {}
            Spools::Refused { trouble, .. } => { with(|a| a.s.shelves.trouble = Some(trouble)); render() }
            Spools::List(mut l) => LIST.with_borrow_mut(|a| a.append(&mut l)),
            Spools::Done { currency } => {
                let l = LIST.with_borrow_mut(std::mem::take);
                let r = with(|a| ask(&a.s, json!({"do": "spoolman", "spools": l, "their_currency": currency}))); kept().await;
                let d = js_sys::Date::new_0();
                let was = with(|a| { let v = &mut a.s.shelves; v.read = format!("{:02}:{:02}", d.get_hours(), d.get_minutes()); v.trouble.take() });
                end(r["error"].as_str().map(|e| Trouble::new("list", e, "")).or(was));
            }
            Spools::Trouble(t) => end(Some(t)),
        }
    }

    pub fn act(what: &str) {
        match what {
            "" => { with(|a| a.s.shelves.trouble = None); open_box(Some(Dialog::Stock(What::Spoolman))) }
            "open" => net_open(),
            "sync" => push(Do::Sync),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{stock_box::tests::at, view::tests::sound};

    #[test]
    fn what_the_box_says() {
        let mut s = at(1);
        let h = dialog(&s);
        sound(&h);
        assert!(h.contains("net:start") && h.contains("Klipper"), "{h}");
        s.net.known = Some("Work <shop>".into());
        let h = dialog(&s);
        sound(&h);
        assert!(h.contains("Work &lt;shop&gt;") && h.contains("shelves:open"));
        s.net.link = Link::Open;
        assert!(dialog(&s).contains("Connecting"));
        s.shelves.there = Some(false);
        assert!(dialog(&s).contains("This station does not know where your Spoolman is."));
        s.net.way = Way::Direct;
        assert!(dialog(&s).contains("This printer does not report to a Spoolman."));
        s.shelves.there = Some(true);
        assert!(dialog(&s).contains("Get my spools"));
        (s.shelves.read, s.shelves.trouble) = ("10:24".into(), Some(Trouble::new("refused", "Spoolman <did> not take this.", "no & no")));
        let h = dialog(&s);
        sound(&h);
        assert!(h.contains("Last read at 10:24.") && h.contains("Read again") && h.contains("&lt;did&gt;") && h.contains("no &amp; no"));
        s.shelves.busy = true;
        assert!(!dialog(&s).contains("shelves:sync"));
    }

    #[test]
    fn which_spool_the_printer_is_told() {
        let s = at(1);
        let mut p = Printer { reports: None, ..serde_json::from_value(json!({"id": "p", "name": "Voron", "family": "moonraker", "takes": "gcode", "online": true, "state": "idle"})).unwrap() };
        assert_eq!((says(&s, &p, "Voron", &[true]), chosen(&s, &p, "Voron", &[true])), (String::new(), None));
        p.reports = Some(SpoolNumber { number: Some(5) });
        assert!(says(&s, &p, "Voron", &[true]).contains("to spool 5 of Spoolman, as it is set there"));
        let spools = json!([{"id": 3, "registered": "2026-12-31T08:57:33Z", "remaining_weight": 700, "initial_weight": 1000, "used_weight": 300, "archived": false, "filament": {"name": "Galaxy <b>", "material": "PLA", "vendor": {"name": "Good"}}}]);
        ask(&s, json!({"do": "spoolman", "spools": spools, "their_currency": "EUR"}));
        let theirs = list(&ask(&s, json!({"do": "spools", "count": 9}))["rows"])[0]["id"].clone();
        ask(&s, json!({"do": "hang", "printer": "Voron", "slot": 1, "id": theirs}));
        let own = ask(&s, json!({"do": "add", "filament": {"brand": "Own", "type": "PETG"}}))["ids"][0].clone();
        ask(&s, json!({"do": "hang", "printer": "Voron", "slot": 2, "id": own}));
        let h = says(&s, &p, "Voron", &[true, false]);
        sound(&h);
        assert!(h.contains("to spool 3 of Spoolman: ") && h.contains("&lt;b&gt;"), "{h}");
        assert_eq!(chosen(&s, &p, "Voron", &[true, false]), Some(SpoolNumber { number: Some(3) }));
        // from a spool Spoolman does not know: nobody else's may pay for it
        assert!(says(&s, &p, "Voron", &[false, true]).contains("is not in Spoolman, so the printer reports nothing"));
        assert_eq!(chosen(&s, &p, "Voron", &[false, true]), Some(SpoolNumber { number: None }));
        // Klipper counts everything on one spool: it stays as it is
        assert_eq!(chosen(&s, &p, "Voron", &[true, true]), None);
    }

    #[test]
    fn what_is_owed_and_told() {
        let s = at(1);
        assert!(!any(&s) && owed(&s).is_empty());
        let spools = json!([{"id": 3, "remaining_weight": 700, "initial_weight": 1000, "used_weight": 300, "archived": false, "filament": {"name": "Galaxy", "material": "PLA"}}]);
        ask(&s, json!({"do": "spoolman", "spools": spools, "their_currency": "EUR"}));
        let id = list(&ask(&s, json!({"do": "spools", "count": 9}))["rows"])[0]["id"].as_str().unwrap().to_string();
        ask(&s, json!({"do": "set", "field": format!("{id}:left"), "text": "650"}));
        let o = owed(&s);
        assert_eq!((o.len(), o[0].spoolman, o[0].grams, o[0].set), (1, 3, 50.0, Some(true)));
        ask(&s, word(&station::wire::Spools::Told { spool: id.clone(), grams: 50.0 }).unwrap());
        assert!(!any(&s));
        // deleted there: from now on it is a spool like any other
        ask(&s, word(&station::wire::Spools::Gone { spool: id.clone(), grams: 0.0 }).unwrap());
        ask(&s, json!({"do": "set", "field": format!("{id}:left"), "text": "600"}));
        assert!(!any(&s));
    }
}
