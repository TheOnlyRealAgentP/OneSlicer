//! Two lists of spools and prints become one: a copy from before, another device, the page and the app that ran the print.
//!
//! **What wins:**
//! - The same print is known by its id or by its mark ([`Print::mark`]). How it went: what the person said stands above what the
//!   printer said, and that above "not said"; of two equals the one that has an end stands above "printing", else the later one.
//!   Notes of both are kept, parts that were given up on either side too.
//! - The same spool is known by its id or its number in Spoolman. Its description comes from the side that changed it last.
//! - **What is left on it is worked out again:** what a person said last (`Spool::set`), less all that the joined prints took
//!   since then. So a print that both sides wrote down takes its grams once, and prints of either side all count.
//! - `owed` (spools.rs) belongs to the device that has to report it: it never comes over from another one.
use crate::{prints::{History, Print, State, Used}, spools::{Spool, Stock}};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Joined { pub spools: usize, pub prints: usize, pub changed: usize }

/// what a person said last was on each spool, and when
fn said(s: &Stock, h: &History) -> HashMap<String, (i64, f64)> {
    let mut m: HashMap<String, (i64, f64)> = s.spools.iter().map(|x| (x.id.clone(), (x.set, x.left))).collect();
    for u in h.prints.iter().flat_map(|p| &p.used) { if let Some(e) = u.spool.as_ref().and_then(|i| m.get_mut(i)) && u.at > e.0 { e.1 += u.taken } } m
}

fn weight(p: &Print) -> (u8, bool) { (match p.said.as_str() { "person" => 2, "printer" => 1, _ => 0 }, matches!(p.state, State::Good | State::Failed | State::Stopped)) }

/// `a` is the one that is here: its id, its picture and its project stay.
fn one(a: &Print, b: &Print) -> Print {
    let theirs = weight(b) > weight(a) || weight(b) == weight(a) && b.changed > a.changed; let (w, l) = if theirs { (b, a) } else { (a, b) };
    let pick = |x: &String, y: &String| if x.is_empty() { y.clone() } else { x.clone() }; let mut p = a.clone();
    (p.state, p.said, p.reason, p.part) = (w.state, w.said.clone(), w.reason.clone(), w.part);
    p.note = if a.note.contains(&b.note) { a.note.clone() } else if b.note.contains(&a.note) { b.note.clone() } else { format!("{}; {}", a.note, b.note) };
    for s in &b.skipped { if !p.skipped.iter().any(|x| x.name == s.name) { p.skipped.push(s.clone()) } } p.parts = a.parts.max(b.parts);
    p.name = pick(&a.name, &b.name); p.project = pick(&a.project, &b.project); p.own_printer = pick(&a.own_printer, &b.own_printer); p.nozzle = pick(&a.nozzle, &b.nozzle); p.job = pick(&a.job, &b.job); p.how = pick(&a.how, &b.how);
    if p.cost.is_none() || p.cost_open && b.cost.is_some() && !b.cost_open { p.cost = b.cost; p.currency = b.currency.clone(); p.cost_open = b.cost_open } if p.spots.is_empty() { p.spots = b.spots.clone() } if p.time == 0.0 { p.time = b.time }
    let share = match p.state { State::Good => 1.0, State::Failed | State::Stopped => p.part.unwrap_or(0.5), _ => 0.0 };
    let slots: Vec<&Used> = a.used.iter().chain(b.used.iter().filter(|u| !a.used.iter().any(|x| x.slot == u.slot))).collect();
    p.used = slots.iter().map(|u| {
        let (x, y) = (w.used.iter().find(|x| x.slot == u.slot), l.used.iter().find(|x| x.slot == u.slot)); let mut n = (*u).clone();
        // which spool it was: who knows how it went knows that too, unless only the other one does
        let from = x.filter(|x| x.spool.is_some()).or(y.filter(|y| y.spool.is_some())); n.spool = from.and_then(|x| x.spool.clone());
        n.taken = match (from, x) { (None, _) => 0.0, (Some(f), Some(x)) if x.spool == f.spool && x.at > 0 => x.taken, _ => u.grams * share };
        // when it came off is settled at the end, by the clock of the side whose word about the spool counts
        n.at = if n.taken == 0.0 { 0 } else { w.changed.max(1) }; n
    }).collect();
    p.changed = a.changed.max(b.changed); p.tidy(); p
}

/// Joins `os` and `oh` into `s` and `h`. What came new, and how many of what was here are different now.
pub fn join(s: &mut Stock, h: &mut History, os: &Stock, oh: &History) -> Joined {
    let mut r = Joined::default(); let (mine, theirs) = (said(s, h), said(os, oh)); let was: HashMap<String, Spool> = s.spools.iter().map(|x| (x.id.clone(), x.clone())).collect();

    // ---- the spools, but for what is left
    for (id, at) in &os.deleted { let e = s.deleted.entry(id.clone()).or_insert(*at); *e = (*e).max(*at) }
    let mut place: HashMap<String, usize> = s.spools.iter().enumerate().map(|(i, x)| (x.id.clone(), i)).collect(); let server: HashMap<i64, usize> = s.spools.iter().enumerate().filter_map(|(i, x)| Some((x.spoolman?, i))).collect();
    let mut numbers: HashSet<u32> = s.spools.iter().map(|x| x.number).collect(); let mut here: HashMap<String, String> = HashMap::new();
    for o in &os.spools {
        match place.get(&o.id).or_else(|| server.get(&o.spoolman?).filter(|i| !crate::spoolman::other(&s.spools[**i].registered, &o.registered))) {
            Some(&i) => { let m = &mut s.spools[i]; here.insert(o.id.clone(), m.id.clone()); if o.changed > m.changed { *m = Spool { id: m.id.clone(), number: m.number, owed: m.owed, owed_set: m.owed_set, unsaid: m.unsaid && o.unsaid, left: m.left, set: m.set, spoolman: m.spoolman.or(o.spoolman), registered: if m.registered.is_empty() { o.registered.clone() } else { m.registered.clone() }, ..o.clone() } } }
            None => {
                if s.deleted.get(&o.id).is_some_and(|at| *at >= o.changed) || o.spoolman.is_some_and(|n| crate::spoolman::deleted(s, n, &o.registered)) { continue }
                // two devices gave the same number to different spools: the one that comes gets a new one
                let mut n = Spool { owed: 0.0, owed_set: false, ..o.clone() }; if n.number == 0 || !numbers.insert(n.number) { n.number = s.next.max(numbers.iter().max().unwrap_or(&0) + 1); numbers.insert(n.number); }
                s.next = s.next.max(n.number + 1); here.insert(n.id.clone(), n.id.clone()); place.insert(n.id.clone(), s.spools.len()); s.spools.push(n); r.spools += 1
            }
        }
    }
    let gone = &s.deleted; s.spools.retain(|x| gone.get(&x.id).is_none_or(|at| *at < x.changed));
    s.one_each();
    for (p, m) in &os.slots { for (slot, id) in m { if let Some(id) = here.get(id) && s.get(id).is_some() && s.place(id).is_none() && s.in_slot(p, *slot).is_none() { s.hang(p, *slot, Some(&id.clone())) } } }

    // ---- the prints
    for (id, at) in &oh.deleted { let e = h.deleted.entry(id.clone()).or_insert(*at); *e = (*e).max(*at) }
    let mut ids: HashMap<String, usize> = HashMap::new(); for (i, p) in h.prints.iter().enumerate() { ids.insert(p.id.clone(), i); if let Some(m) = p.mark() { ids.insert(m, i); } }
    let mut changed = 0; let mut came: HashMap<(String, u32), [i64; 2]> = h.prints.iter().flat_map(|p| p.used.iter().map(|u| ((p.id.clone(), u.slot), [u.at, 0]))).collect();
    let before: Vec<Print> = h.prints.clone();
    for o in &oh.prints {
        let mut o = o.clone(); for u in &mut o.used { if let Some(id) = u.spool.as_ref().and_then(|i| here.get(i)) { u.spool = Some(id.clone()) } } let mark = o.mark();
        match ids.get(&o.id).or_else(|| ids.get(mark.as_ref()?)) {
            Some(&i) => { let n = one(&h.prints[i], &o); for u in &o.used { came.entry((n.id.clone(), u.slot)).or_default()[1] = u.at } h.prints[i] = n }
            None => { if h.deleted.contains_key(&o.id) || mark.as_ref().is_some_and(|m| h.deleted.contains_key(m)) { continue } ids.insert(o.id.clone(), h.prints.len()); if let Some(m) = mark { ids.insert(m, h.prints.len()); } for u in &o.used { came.insert((o.id.clone(), u.slot), [0, u.at]); } o.picture = false; h.prints.push(o); r.prints += 1 }
        }
    }
    let gone = &h.deleted; h.prints.retain(|p| gone.get(&p.id).is_none_or(|at| *at < p.changed)); h.prints.sort_by_key(|p| p.at);
    for x in &oh.reminders { match h.reminders.iter_mut().find(|y| y.id == x.id) { Some(y) => if x.done > y.done { y.done = x.done }, None => h.reminders.push(x.clone()) } }
    for (k, v) in &oh.nozzles { let e = h.nozzles.entry(k.clone()).or_insert(*v); *e = (*e).max(*v) }

    // ---- what is left
    let back: HashMap<String, String> = here.iter().map(|(o, m)| (m.clone(), o.clone())).collect(); let mut base: HashMap<String, (usize, i64, f64)> = HashMap::new();
    for x in &s.spools { let e = match (mine.get(&x.id), back.get(&x.id).and_then(|i| theirs.get(i))) {
        // both know the same word of the person: the side with less has prints in it that were taken out of the list since
        (Some(a), Some(b)) if a.0 == b.0 => (2, a.0, a.1.min(b.1)), (Some(a), Some(b)) => if a.0 > b.0 { (0, a.0, a.1) } else { (1, b.0, b.1) }, (Some(a), None) => (0, a.0, a.1), (None, Some(b)) => (1, b.0, b.1), _ => continue }; base.insert(x.id.clone(), e); }
    // each take has the time that the side with the word has for it: only its own clock says what came after that word
    let mut taken: HashMap<String, f64> = HashMap::new();
    for p in &mut h.prints { for u in &mut p.used {
        let Some(id) = u.spool.as_ref().filter(|_| u.taken != 0.0) else { continue }; let Some(b) = base.get(id) else { continue }; let [a, o] = came.get(&(p.id.clone(), u.slot)).copied().unwrap_or_default();
        let at = match b.0 { 0 => if a > 0 { a } else { o }, 1 => if o > 0 { o } else { a }, _ => if a > 0 && o > 0 { a.min(o) } else { a.max(o) } }; if at > 0 { u.at = at } if u.at > b.1 { *taken.entry(id.clone()).or_default() += u.taken }
    } }
    for x in &mut s.spools {
        let Some(&(_, at, had)) = base.get(&x.id) else { continue }; let left = (had - taken.get(&x.id).copied().unwrap_or(0.0)).max(0.0);
        x.set = at; if (left - x.left).abs() > 1e-6 { x.left = left } if x.full < x.left { x.full = x.left }
        if was.get(&x.id).is_some_and(|w| w != x) { changed += 1 }
    }
    let old: HashMap<&str, &Print> = before.iter().map(|p| (p.id.as_str(), p)).collect(); changed += h.prints.iter().filter(|p| old.get(p.id.as_str()).is_some_and(|o| o != p)).count();
    r.changed = changed; r
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: i64 = 1_798_700_000;
    const JOB: &str = "0123456789abcdef0123456789abcdef";
    fn stock() -> (Stock, String) { let mut s = Stock::default(); let id = s.add(Spool { brand: "Inland".into(), kind: "PLA".into(), name: "PLA+".into(), color: "#000000".into(), full: 1000.0, left: 1000.0, ..Spool::default() }, 1, 10, 1)[0].clone(); (s, id) }
    fn print(name: &str, grams: f64, job: &str, spool: Option<&str>) -> Print { Print { name: name.into(), printer: "K1C".into(), job: job.into(), time: 60.0, used: vec![Used { slot: 1, grams, spool: spool.map(str::to_string), ..Used::default() }], ..Print::default() } }
    fn state(s: &mut Stock, h: &mut History, id: &str, st: State, by: &str, now: i64) { h.set_state(id, st, None, now, s); h.change(id, now, |p| p.said = by.into()); }
    fn left(s: &Stock, id: &str) -> f64 { s.get(id).unwrap().left }

    #[test]
    fn a_print_that_two_devices_wrote_down_takes_its_grams_once() {
        // the page and the station's app, both with the same spool, each with a list of its own
        let (mut a, spool) = stock(); let mut b = a.clone(); let (mut ha, mut hb) = (History::default(), History::default());
        let ia = ha.start(print("Benchy", 80.0, JOB, Some(&spool)), T * 1000, 1, &mut a); let ib = hb.start(print("Benchy", 80.0, JOB, Some(&spool)), T * 1000 + 3, 2, &mut b); assert_ne!(ia, ib);
        state(&mut a, &mut ha, &ia, State::Good, "printer", T * 1000 + 50); state(&mut b, &mut hb, &ib, State::Good, "printer", T * 1000 + 60); let only = hb.start(print("Hook", 30.0, "", Some(&spool)), T * 1000 + 70, 2, &mut b); state(&mut b, &mut hb, &only, State::Good, "person", T * 1000 + 80); assert_eq!((left(&a, &spool), left(&b, &spool)), (920.0, 890.0));
        let (was_b, was_hb) = (b.clone(), hb.clone()); assert_eq!(join(&mut a, &mut ha, &b, &hb), Joined { spools: 0, prints: 1, changed: 2 }); assert_eq!((left(&a, &spool), ha.prints.len()), (890.0, 2)); assert_eq!(ha.get(&ia).unwrap().used[0].taken, 80.0);
        // again, and the other way round: nothing happens twice
        let (was, was_h) = (a.clone(), ha.clone()); assert_eq!(join(&mut a, &mut ha, &was_b, &was_hb), Joined::default()); assert_eq!((&a, &ha), (&was, &was_h)); join(&mut b, &mut hb, &a, &ha); assert_eq!((left(&b, &spool), hb.prints.len()), (890.0, 2));
        // a mark that is not random belongs to one printer
        let mut hc = History::default(); hc.start(Print { printer: "A1".into(), ..print("x", 1.0, "7", None) }, T * 1000, 3, &mut b.clone()); hc.start(print("y", 1.0, "7", None), T * 1000 + 1, 3, &mut b.clone()); assert_eq!(hc.prints.len(), 2);
    }
    #[test]
    fn whose_word_counts() {
        // (mine: state, by, when), (theirs), what comes out and how much is left
        for (m, o, want, grams) in [
            ((State::Unknown, "", 1), (State::Good, "printer", 2), State::Good, 920.0), ((State::Good, "printer", 9), (State::Failed, "person", 2), State::Failed, 960.0), ((State::Failed, "person", 2), (State::Good, "printer", 9), State::Failed, 960.0),
            ((State::Good, "printer", 2), (State::Printing, "printer", 9), State::Good, 920.0), ((State::Good, "person", 2), (State::Failed, "person", 9), State::Failed, 960.0), ((State::Good, "person", 9), (State::Failed, "person", 2), State::Good, 920.0), ((State::Unknown, "", 1), (State::Unknown, "", 2), State::Unknown, 1000.0),
        ] {
            let (mut a, spool) = stock(); let mut b = a.clone(); let (mut ha, mut hb) = (History::default(), History::default()); let ia = ha.start(print("Benchy", 80.0, JOB, Some(&spool)), T * 1000, 1, &mut a); let ib = hb.start(print("Benchy", 80.0, JOB, Some(&spool)), T * 1000, 2, &mut b);
            state(&mut a, &mut ha, &ia, m.0, m.1, T * 1000 + m.2); state(&mut b, &mut hb, &ib, o.0, o.1, T * 1000 + o.2); join(&mut a, &mut ha, &b, &hb); assert_eq!((ha.get(&ia).unwrap().state, left(&a, &spool)), (want, grams), "{m:?} {o:?}");
        }
    }
    #[test]
    fn notes_parts_and_what_only_one_side_knows() {
        let (mut a, spool) = stock(); let mut b = a.clone(); let (mut ha, mut hb) = (History::default(), History::default()); let ia = ha.start(print("Benchy", 80.0, JOB, None), T * 1000, 1, &mut a); let ib = hb.start(Print { cost: Some(1.5), currency: "USD".into(), parts: 8, ..print("Benchy", 80.0, JOB, Some(&spool)) }, T * 1000, 2, &mut b);
        ha.change(&ia, 5, |p| { p.note = "left printer".into(); p.picture = true; p.project = "/home/me/benchy.3mf".into() }); hb.change(&ib, 6, |p| p.note = "warped a little".into()); hb.skip(&ib, &["Benchy (2)"], T, None, 7); state(&mut a, &mut ha, &ia, State::Good, "person", T * 1000 + 5);
        join(&mut a, &mut ha, &b, &hb); let p = ha.get(&ia).unwrap(); assert_eq!((p.note.as_str(), p.pieces(), p.cost, p.picture, p.project.as_str()), ("left printer; warped a little", Some((7, 8)), Some(1.5), true, "/home/me/benchy.3mf"));
        // only the other one knew the spool, only this one knew that it went well: the grams come off
        assert_eq!((p.used[0].spool.as_deref(), p.used[0].taken, left(&a, &spool)), (Some(spool.as_str()), 80.0, 920.0)); let was = ha.clone(); join(&mut a, &mut ha, &b, &hb); assert_eq!(ha, was);
    }
    #[test]
    fn a_weighed_spool_is_right_whatever_was_printed_before() {
        let (mut a, spool) = stock(); let mut ha = History::default(); let i = ha.start(print("one", 100.0, "", Some(&spool)), 20, 1, &mut a); state(&mut a, &mut ha, &i, State::Good, "person", 30); let (mut b, mut hb) = (a.clone(), ha.clone());
        // weighed on one device; printed on the other one before and after that
        a.change(&spool, 100, |s| s.left = 700.0); let i = hb.start(print("before", 50.0, "", Some(&spool)), 40, 2, &mut b); state(&mut b, &mut hb, &i, State::Good, "person", 50); let i = hb.start(print("after", 60.0, "", Some(&spool)), 110, 2, &mut b); state(&mut b, &mut hb, &i, State::Good, "person", 120); let i = ha.start(print("mine", 7.0, "", Some(&spool)), 130, 1, &mut a); state(&mut a, &mut ha, &i, State::Good, "person", 140);
        let (mut c, mut hc) = (b.clone(), hb.clone()); join(&mut b, &mut hb, &a, &ha); join(&mut a, &mut ha, &c, &hc); assert_eq!((left(&a, &spool), left(&b, &spool)), (633.0, 633.0)); join(&mut c, &mut hc, &b, &hb); assert_eq!(left(&c, &spool), 633.0);
        // a print that was taken out of the list keeps its grams off, and does not come back
        let id = ha.prints.iter().find(|p| p.name == "after").unwrap().id.clone(); ha.delete(&id, 200); join(&mut a, &mut ha, &b, &hb); assert_eq!((left(&a, &spool), ha.prints.len()), (633.0, 3)); join(&mut b, &mut hb, &a, &ha); assert_eq!((left(&b, &spool), hb.prints.len()), (633.0, 3));
        // a copy from before brings nothing back either
        let (mut old, _) = stock(); old.spools[0].id = spool.clone(); join(&mut a, &mut ha, &old, &History::default()); assert_eq!(left(&a, &spool), 633.0);
    }
    #[test]
    fn a_clock_that_goes_backwards_loses_no_gram() {
        const LATE: i64 = 4_000_000_000_000; const NOW: i64 = 1_798_700_000_000; let (mut a, spool) = stock(); let mut b = a.clone(); let (mut ha, mut hb) = (History::default(), History::default());
        // weighed while the clock stood in the year 2096; then it was set right, and more is printed, weighed, said
        a.change(&spool, LATE, |s| s.left = 700.0); let i = ha.start(print("after", 50.0, JOB, Some(&spool)), NOW, 1, &mut a); state(&mut a, &mut ha, &i, State::Good, "person", NOW + 5); assert_eq!(left(&a, &spool), 650.0); assert!(ha.get(&i).unwrap().used[0].at > a.get(&spool).unwrap().set);
        let i = hb.start(print("after", 50.0, JOB, Some(&spool)), NOW, 2, &mut b); state(&mut b, &mut hb, &i, State::Good, "printer", NOW + 6); join(&mut a, &mut ha, &b, &hb); assert_eq!((left(&a, &spool), ha.prints.len()), (650.0, 1)); let (was, was_h) = (a.clone(), ha.clone()); join(&mut a, &mut ha, &was, &was_h); assert_eq!(left(&a, &spool), 650.0);
        a.change(&spool, NOW + 20, |s| s.left = 300.0); let was = a.clone(); join(&mut b, &mut hb, &a, &ha); assert_eq!(left(&b, &spool), 300.0, "the later word counts, whatever the clock said"); assert_eq!(a, was);
        // deleted with the wrong clock: it stays away; ids are still different
        a.delete(&spool, NOW - 1000); join(&mut a, &mut ha, &was, &History::default()); assert!(a.get(&spool).is_none()); let mut ids: Vec<String> = (0..50).map(|i| ha.start(print("x", 1.0, "", None), NOW - i * 1000, 1, &mut a)).collect(); ids.sort(); ids.dedup(); assert_eq!(ids.len(), 50); ha.delete(&ids[0], 5); let h = ha.clone(); join(&mut a, &mut ha, &Stock::default(), &h); assert_eq!(ha.prints.len(), 50);
    }
    #[test]
    fn different_spools_and_the_same_number() {
        let (mut a, ia) = stock(); let mut b = a.clone(); let new = |s: &mut Stock, c: &str, now: i64, seed: u32| s.add(Spool { color: c.into(), full: 500.0, left: 500.0, ..Spool::default() }, 1, now, seed)[0].clone();
        let gone = new(&mut b, "#00FF00", 11, 2); a.spools.push(b.get(&gone).unwrap().clone()); a.next = 3; b.delete(&gone, 21); let white = new(&mut b, "#FFFFFF", 22, 2); b.hang("K1C", 1, Some(&white)); new(&mut a, "#FF0000", 23, 1); b.change(&ia, 24, |s| s.color_name = "Night".into());
        let (mut ha, hb) = (History::default(), History::default()); let r = join(&mut a, &mut ha, &b, &hb); assert_eq!((r.spools, r.changed), (1, 1)); assert!(a.get(&gone).is_none()); assert_eq!((a.spools.len(), a.get(&ia).unwrap().color_name.as_str(), a.in_slot("K1C", 1).unwrap().color.as_str()), (3, "Night", "#FFFFFF"));
        let mut n: Vec<u32> = a.spools.iter().map(|s| s.number).collect(); n.sort(); n.dedup(); assert_eq!(n.len(), 3, "labels are not given twice"); let was = a.clone(); assert_eq!(join(&mut a, &mut ha, &b, &hb), Joined::default()); assert_eq!(a, was);
    }
    #[test]
    fn a_spool_of_spoolman_is_one_on_every_device_and_debts_stay_where_they_are() {
        let (mut a, _) = stock(); let mut b = Stock::default(); let id = |s: &mut Stock, seed: u32| { let i = s.add(Spool { brand: "Polymaker".into(), full: 1000.0, left: 900.0, ..Spool::default() }, 1, 30, seed)[0].clone(); s.at(&i).unwrap().spoolman = Some(7); i }; let (ia, ib) = (id(&mut a, 1), id(&mut b, 9)); assert_ne!(ia, ib);
        let (mut ha, mut hb) = (History::default(), History::default()); let p = hb.start(print("x", 40.0, JOB, Some(&ib)), 40, 9, &mut b); state(&mut b, &mut hb, &p, State::Good, "printer", 50); assert_eq!(b.get(&ib).unwrap().owed, 40.0);
        assert_eq!(join(&mut a, &mut ha, &b, &hb).spools, 0); let s = a.get(&ia).unwrap(); assert_eq!((a.spools.len(), s.left, s.owed, ha.prints[0].used[0].spool.as_deref()), (2, 860.0, 0.0, Some(ia.as_str())));
        a.delete(&ia, 99); join(&mut a, &mut ha, &b, &hb); assert_eq!(a.spools.len(), 1, "deleted here: the other device does not bring it back"); let mut c = Stock::default(); join(&mut c, &mut History::default(), &b, &hb); assert_eq!((c.spools[0].left, c.spools[0].owed), (860.0, 0.0));
    }
    #[test]
    fn ten_thousand_prints_are_joined_quickly() {
        let (mut a, spool) = stock(); let mut h = History::default(); for i in 0..10_000i64 { let id = h.start(Print { at: T + i, ..print("x", 0.01, &format!("{i:032x}"), Some(&spool)) }, T * 1000 + i, 1, &mut a); if i % 7 == 0 { h.set_state(&id, State::Good, None, T * 1000 + i, &mut a); } }
        let mut b = h.clone(); for (i, p) in b.prints.iter_mut().enumerate() { p.id = format!("other{i}") } let t = std::time::Instant::now(); let r = join(&mut a.clone(), &mut h, &a, &b); println!("{:?}", t.elapsed()); assert_eq!((r.prints, h.prints.len()), (0, 10_000)); assert!(t.elapsed().as_millis() < 1500);
    }
}
