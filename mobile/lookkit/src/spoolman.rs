//! Spools that belong to a Spoolman server. The printers part fetches and sends; here is what it means for the stock.
//!
//! **One rule: `left + owed` is what Spoolman has.** `owed` are grams that Spoolman was not told yet, more or less than nothing:
//! taken by a print of ours, given back when it is said that it failed, or the difference when somebody weighed the spool or typed
//! what is left. It is always reported as a difference (their "use" with a weight), never as a new remaining weight.
//! - A list from Spoolman ([`sync`]) counts at once, less what is owed: `left = remaining_weight - owed`. Ask for the list after
//!   reporting, not before: a list from before a report would be wrong until the next one.
//! - **One device reports each print: the one that runs it.** Everybody else who writes the print down gives it `reported_by`
//!   (prints.rs): "moonraker" when the printer reports by itself, "station" on the page when the station's app does.
//! - `owed_set` says that a person's word is in it (weighed, or typed in). Grams that a failed print gives back may never have been there, a
//!   scale is right in any case: only the second may make a spool heavier than Spoolman ever knew it.
//! - A spool that was deleted there ([`gone`]) stays here as an ordinary one of the person. Spoolman gives its number to the next new spool: the
//!   same number with another `registered` is therefore another spool ([`other`]). Without a date on one side the number decides.
//! - What Spoolman says about a spool (`Spool::theirs`) is changed there, not here. What it leaves out can be filled in here.
use crate::{days, spools::{self, Spool, Stock, new_id}};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Synced { pub new: usize, pub changed: usize, /** of spools that stay what they were: how many grams more (or less) there are */ pub grams: Vec<(String, f64)>, /** something else than grams is different */ pub other: bool }

fn number(v: &Value) -> Option<f64> { v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).filter(|x| x.is_finite() && *x >= 0.0) }
fn first(a: &Value, b: &Value) -> Option<f64> { number(a).or_else(|| number(b)) }
fn text(v: &Value) -> Option<String> { v.as_str().map(str::trim).filter(|t| !t.is_empty()).map(|t| t.chars().take(500).collect()) }
/// "2026-12-04T10:00:00Z" as the day of the place where we are
fn day(v: &Value, tz: i32) -> Option<String> {
    let t = v.as_str()?; let d = days::read(t.get(..10)?)?; let hm = |r: std::ops::Range<usize>| t.get(r).and_then(|x| x.parse::<i64>().ok());
    let s = match (hm(11..13), hm(14..16)) { (Some(h), Some(m)) if h < 24 && m < 60 => h * 3600 + m * 60, _ => return Some(days::text(d)) }; Some(days::text(days::day_of(d * 86_400 + s, tz)))
}

/// Two dates of Spoolman (to the second) that say that it is not the same spool.
pub fn other(a: &str, b: &str) -> bool { let s = |t: &str| t.trim().chars().take(19).collect::<String>(); let (a, b) = (s(a), s(b)); !a.is_empty() && !b.is_empty() && a != b }

/// The person deleted this one here: it must not come back by itself.
pub fn deleted(stock: &Stock, number: i64, born: &str) -> bool { stock.deleted.keys().filter_map(|k| k.strip_prefix("spoolman:")?.split_once(':')).any(|(m, d)| m.parse() == Ok(number) && !other(d, born)) }

/// Their list (GET /api/v1/spool, archived ones with it when they are to be put away here). `all`: also those that were deleted here.
pub fn sync(stock: &mut Stock, list: &[Value], currency: &str, tz: i32, all: bool, now: i64, seed: u32) -> Synced {
    let mut r = Synced::default(); if all { stock.deleted.retain(|k, _| !k.starts_with("spoolman:")) }
    let mut at: std::collections::HashMap<i64, usize> = stock.spools.iter().enumerate().filter_map(|(i, s)| Some((s.spoolman?, i))).collect();
    for v in list {
        let Some(n) = v["id"].as_i64() else { continue }; let born = text(&v["registered"]).unwrap_or_default();
        // deleted here, and not another one with the same number since
        if deleted(stock, n, &born) { continue } let f = &v["filament"]; let gone = v["archived"] == true;
        let old = at.get(&n).copied(); let old = if let Some(i) = old && other(&stock.spools[i].registered, &born) { let id = stock.spools[i].id.clone(); self::gone(stock, &id); at.remove(&n); r.changed += 1; r.other = true; None } else { old }; if old.is_none() && gone { continue }
        let mut s = old.map_or_else(|| Spool { spoolman: Some(n), color: "#808080".into(), changed: now, ..Spool::default() }, |i| stock.spools[i].clone()); let mut theirs: Vec<String> = Vec::new(); let mut say = |w: &str| theirs.push(w.into());
        for (w, to, t) in [("brand", &mut s.brand, text(&f["vendor"]["name"])), ("kind", &mut s.kind, text(&f["material"])), ("name", &mut s.name, text(&f["name"])), ("note", &mut s.note, text(&v["comment"])), ("opened", &mut s.opened, day(&v["first_used"], tz))] { if let Some(t) = t { *to = t; say(w) } }
        if let Some(c) = text(&f["color_hex"]).or_else(|| Some(text(&f["multi_color_hexes"])?.split(',').next()?.trim().to_string())).filter(|c| spools::color(c).is_some()) { s.color = format!("#{}", &c.trim_start_matches('#')[..6]).to_uppercase(); say("color") }
        if let Some(p) = first(&v["price"], &f["price"]) { s.price = Some(p); s.currency = currency.into(); say("price") }
        if let Some(e) = first(&v["spool_weight"], &f["spool_weight"]) { s.empty = Some(e); s.empty_usual = false; say("empty") }
        let rest = number(&v["remaining_weight"]); let full = first(&v["initial_weight"], &f["weight"]).filter(|w| *w > 0.0); if let Some(w) = full { s.full = w; say("full") }
        for (to, x) in [(&mut s.density, number(&f["density"])), (&mut s.diameter, number(&f["diameter"]))] { if x.is_some() { *to = x } }
        for (k, x) in [("location", &v["location"]), ("lot", &v["lot_nr"])] { match text(x) { Some(t) => { s.more.insert(k.into(), t.into()); } None => { s.more.remove(k); } } }
        // it is put away there, or taken out again; what was used up only here stays so
        if gone { s.gone = true; say("gone") } else if s.theirs.iter().any(|t| t == "gone") { s.gone = false }
        let was = s.left;
        if let Some(x) = rest.or_else(|| Some((full? - number(&v["used_weight"]).unwrap_or(0.0)).max(0.0))) { theirs.push("left".into()); s.unsaid = false; let left = (x - s.owed).max(0.0); if (left - s.left).abs() > 0.005 { s.left = left; s.set = now } } else if old.is_none() { s.unsaid = true; if s.full <= 0.0 { s.full = 1000.0 } s.left = s.full }
        if !born.is_empty() { s.registered = born } s.theirs = theirs; if s.full <= 0.0 { s.full = s.left.max(1000.0) } s.tidy();
        match old {
            None => { s.id = new_id(now, seed, stock.next); s.number = stock.next; if s.known_there() { s.set = now } stock.next += 1; at.insert(n, stock.spools.len()); stock.spools.push(s); r.new += 1; r.other = true }
            Some(i) => {
                let o = &stock.spools[i]; if *o == s { continue } r.changed += 1; if s.left != was { r.grams.push((s.id.clone(), s.left - was)) }
                if (Spool { left: o.left, set: o.set, full: o.full, ..s.clone() }) != *o || s.full != o.full && s.left == was { r.other = true; s.changed = now }
                if s.gone && !o.gone { let id = s.id.clone(); for p in stock.slots.values_mut() { p.retain(|_, v| *v != id) } stock.slots.retain(|_, p| !p.is_empty()) } stock.spools[i] = s
            }
        }
    }
    r
}

/// What has to be reported: the spool, its number there, and the grams it was used (less than nothing: given back).
/// Whether a person's word is in it is `owed_set`.
pub fn owed(stock: &Stock) -> Vec<(&Spool, i64, f64)> { stock.spools.iter().filter_map(|s| Some((s, s.spoolman?, (s.owed * 100.0).round() / 100.0))).filter(|x| x.2 != 0.0).collect() }
/// It arrived. What was taken meanwhile is still owed. False: no such spool.
pub fn told(stock: &mut Stock, id: &str, grams: f64) -> bool { let Some(s) = stock.at(id) else { return false }; if grams.is_finite() { s.owed -= grams; if s.owed.abs() < 0.005 { s.owed = 0.0; s.owed_set = false } } true }
/// It was deleted in Spoolman: no number there, nothing owed, its values can be changed here again. Everything else stays. False: no such spool.
pub fn gone(stock: &mut Stock, id: &str) -> bool { let Some(s) = stock.at(id) else { return false }; s.spoolman = None; s.registered.clear(); s.owed = 0.0; s.owed_set = false; s.theirs.clear(); true }
