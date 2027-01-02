//! "My spools": the filament a person has at home. This is the data and everything that changes it; the app keeps it in a file
//! of its own (store.rs), the web page in its storage, and Spoolman (the printers part) reads and writes the same records.
//!
//! **What must stay true, also in later versions:**
//! - `version` is 1. New fields may be added without a new number: what a program does not know it keeps as it is (`more`).
//!   A higher number means that this program would do harm: it then shows the stock and changes nothing.
//! - A spool is known by its `id`, which never changes and is never given twice. `number` is the short one for the label.
//! - Weights are grams of filament without the spool. `left` is what counts; it is only taken off for a print that somebody or
//!   the printer said was printed (prints.rs), and can be given back.
//! - `set` is when `left` was said by a person (typed, weighed, a new spool). What was printed since then is in the prints, each
//!   with its time: so two devices can be joined and every gram comes off once (join.rs).
//! - A spool with a `spoolman` number belongs to a Spoolman server. **`left + owed` is what Spoolman has.** `owed` are the grams
//!   it was not told yet: taken by a print, given back, or the difference when somebody weighed the spool. It is always told as a
//!   difference, never as a new weight: then two devices that report at the same time do each other no harm (spoolman.rs).
//!   A spool without any weight there: grams that were printed are reported all the same, what is weighed here stays here.
//! - Days are texts, "2026-12-31". Money has its currency beside it and is never turned into another one.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};

pub const VERSION: u32 = 1;
/// running low, to begin with
pub const LOW: f64 = 150.0;

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Spool {
    pub id: String,
    /// for the label: 1, 2, 3 ...; given once, also when a spool is thrown away
    pub number: u32,
    pub brand: String,
    /// the material: "PLA", "PETG"
    pub kind: String,
    /// what the maker calls it, without the brand: "PLA+", "Basic"
    pub name: String,
    /// "#RRGGBB"
    pub color: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub color_name: String,
    /// the filament preset that belongs to it
    #[serde(skip_serializing_if = "String::is_empty")]
    pub preset: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub currency: String,
    /// filament on it when it was new, and now
    pub full: f64,
    pub left: f64,
    /// the spool alone, for weighing
    #[serde(skip_serializing_if = "Option::is_none")]
    pub empty: Option<f64>,
    /// the weight of the empty one is a usual weight, nobody put it on a scale: what is left is then said as "about"
    #[serde(skip_serializing_if = "is_false")]
    pub empty_usual: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub opened: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dried: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// used up or thrown away: kept for the prints that were made with it
    #[serde(skip_serializing_if = "is_false")]
    pub gone: bool,
    /// g/cm³ and mm, where they are known; Spoolman wants them
    #[serde(skip_serializing_if = "Option::is_none")]
    pub density: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diameter: Option<f64>,
    /// milliseconds since 1970: when `left` was said by a person the last time
    #[serde(skip_serializing_if = "zero")]
    pub set: i64,
    /// its number in Spoolman, when it comes from there; the grams Spoolman was not told yet; which values are Spoolman's
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spoolman: Option<i64>,
    /// When it was entered in Spoolman, as Spoolman writes it. The number of a deleted spool goes to the next new one there: only the two together
    /// tell which spool it is.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub registered: String,
    #[serde(skip_serializing_if = "nothing")]
    pub owed: f64,
    /// what is owed holds a person's word: it was weighed, or the rest was typed in, since Spoolman was told
    #[serde(skip_serializing_if = "is_false")]
    pub owed_set: bool,
    /// neither Spoolman nor a person has said how much is left
    #[serde(skip_serializing_if = "is_false")]
    pub unsaid: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub theirs: Vec<String>,
    /// the numbers of the tags on it (RFID, NFC), as `tag` writes them; a spool can carry two
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// milliseconds since 1970 of the last change by a person: the newer one wins when two stocks are joined. Taking filament
    /// off for a print is not one.
    pub changed: i64,
    /// what a later version wrote
    #[serde(flatten)]
    pub more: Map<String, Value>,
}
fn is_false(b: &bool) -> bool { !b }
fn zero(v: &i64) -> bool { *v == 0 }
fn nothing(v: &f64) -> bool { *v == 0.0 }

/// The file "spools.json".
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Stock {
    pub version: u32,
    pub spools: Vec<Spool>,
    /// Which spool hangs where: for each printer (its model) the filament slot, counted from 1, and the spool's id.
    pub slots: BTreeMap<String, BTreeMap<u32, String>>,
    /// ids of spools that were deleted: they must not come back when stocks are joined
    pub deleted: BTreeMap<String, i64>,
    /// fewer grams than this of one filament and color, all its spools together: running low
    pub low: f64,
    /// the same for one material ("TPU"), where the person wants another limit
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub lows: BTreeMap<String, f64>,
    /// the next label
    pub next: u32,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}
impl Default for Stock {
    fn default() -> Stock { Stock { version: VERSION, spools: Vec::new(), slots: BTreeMap::new(), deleted: BTreeMap::new(), low: LOW, lows: BTreeMap::new(), next: 1, more: Map::new() } }
}

/// Weights and prices as they can be: no "not a number", nothing below 0, nothing no scale shows.
pub fn sane(v: f64, most: f64) -> f64 { if v.is_finite() { v.clamp(0.0, most) } else { 0.0 } }
const HEAVY: f64 = 100_000.0;

impl Spool {
    /// What a file says is put right, never refused: a stock with one odd number is still a stock.
    pub fn tidy(&mut self) {
        self.full = sane(self.full, HEAVY); self.left = sane(self.left, HEAVY);
        if self.full < self.left { self.full = self.left } if !self.owed.is_finite() || self.spoolman.is_none() { self.owed = 0.0 } if self.owed.abs() < 0.005 { self.owed_set = false }
        self.empty = self.empty.filter(|v| v.is_finite() && (0.0..=HEAVY).contains(v)); self.price = self.price.filter(|v| v.is_finite() && (0.0..=1e8).contains(v));
        for t in [&mut self.brand, &mut self.kind, &mut self.name, &mut self.color_name, &mut self.preset, &mut self.note] { if t.chars().count() > 500 { *t = t.chars().take(500).collect() } if t.trim().len() != t.len() { *t = t.trim().to_string() } }
        if color(&self.color).is_none() { self.color = "#808080".into() } else { self.color = self.color.to_ascii_uppercase() }
        let mut tags: Vec<String> = self.tags.iter().filter_map(|t| tag(t)).collect(); tags.sort(); tags.dedup(); tags.truncate(TAGS); self.tags = tags;
        for d in [&mut self.opened, &mut self.dried] { if !d.is_empty() && !crate::days::is_day(d) { d.clear() } }
    }
    /// "Inland PLA+": the brand is not said twice
    pub fn title(&self) -> String {
        let name = if self.name.is_empty() { &self.kind } else { &self.name };
        let maker = self.brand.split_whitespace().next().unwrap_or("").to_lowercase();
        if self.brand.is_empty() { if name.is_empty() { "Filament".into() } else { name.clone() } } else if !maker.is_empty() && name.to_lowercase().contains(&maker) { name.clone() } else { format!("{} {name}", self.brand).trim().to_string() }
    }
    /// it is in Spoolman, and what is left of it too; without that, what is weighed or typed here stays here
    pub fn known_there(&self) -> bool { self.spoolman.is_some() && self.theirs.iter().any(|t| t == "left") }
    /// two spools of the same: one can take the place of the other
    pub fn same(&self, o: &Spool) -> bool { self.group() == o.group() }
    pub fn group(&self) -> (String, String, String, &str) { (self.brand.to_lowercase(), self.kind.to_lowercase(), self.name.to_lowercase(), &self.color) }
}

/// so many tags at most on one spool
pub const TAGS: usize = 8;
/// The number of a tag, 4 to 10 bytes in hex, however it was written: "04:a1:b2:c3" is "04A1B2C3".
pub fn tag(t: &str) -> Option<String> {
    let t: String = t.chars().filter(|c| !matches!(c, ':' | '-' | ' ')).collect::<String>().to_ascii_uppercase();
    ((8..=20).contains(&t.len()) && t.len() % 2 == 0 && t.bytes().all(|b| b.is_ascii_hexdigit())).then_some(t)
}

/// "#RRGGBB" as three numbers
pub fn color(t: &str) -> Option<[u8; 3]> {
    let h = t.strip_prefix('#').unwrap_or(t);
    if !(h.len() == 6 || h.len() == 8) || !h.bytes().all(|b| b.is_ascii_hexdigit()) { return None }
    Some([0, 2, 4].map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0)))
}

impl Stock {
    /// Out of a file. A stock of a later version is read as far as it goes.
    pub fn read(text: &str) -> Result<Stock, String> {
        let mut s: Stock = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        let mut seen = HashMap::new();
        s.spools.retain_mut(|x| { x.tidy(); !x.id.is_empty() && seen.insert(x.id.clone(), ()).is_none() });
        s.next = s.next.max(s.spools.iter().map(|x| x.number).max().unwrap_or(0).saturating_add(1)).max(1);
        s.low = sane(s.low, HEAVY); s.lows = std::mem::take(&mut s.lows).into_iter().map(|(k, v)| (k.to_uppercase(), sane(v, HEAVY))).collect();
        Ok(s)
    }
    pub fn write(&self) -> String { serde_json::to_string(self).unwrap_or_default() }
    /// made by a later version: look, but do not touch
    pub fn newer(&self) -> bool { self.version > VERSION }

    pub fn get(&self, id: &str) -> Option<&Spool> { self.spools.iter().find(|s| s.id == id) }
    pub fn at(&mut self, id: &str) -> Option<&mut Spool> { self.spools.iter_mut().find(|s| s.id == id) }

    /// Puts new ones in, each with an id and a number of its own; `now` in milliseconds, `seed` anything random of this device.
    pub fn add(&mut self, spool: Spool, count: usize, now: i64, seed: u32) -> Vec<String> {
        let mut ids = Vec::new();
        for _ in 0..count.clamp(1, 100) {
            let mut s = Spool { id: new_id(now, seed, self.next), number: self.next, changed: now, set: now, gone: false, spoolman: None, owed: 0.0, registered: String::new(), owed_set: false, unsaid: false, theirs: Vec::new(), ..spool.clone() };
            s.tidy();
            if s.full <= 0.0 { s.full = 1000.0; s.left = 1000.0 }
            self.next += 1; ids.push(s.id.clone()); self.spools.push(s);
        }
        ids
    }
    /// "Three more of these": new and closed, like the ones in the shop.
    pub fn copies(&mut self, id: &str, count: usize, now: i64, seed: u32) -> Vec<String> {
        let Some(s) = self.get(id) else { return Vec::new() };
        let new = Spool { left: s.full, opened: String::new(), dried: String::new(), note: String::new(), tags: Vec::new(), ..s.clone() };
        self.add(new, count, now, seed)
    }
    /// Changes one; false when it is not there.
    pub fn change(&mut self, id: &str, now: i64, f: impl FnOnce(&mut Spool)) -> bool {
        let Some(s) = self.at(id) else { return false };
        let (key, number, was) = (s.id.clone(), s.number, s.left);
        // a clock can go backwards (another zone, a flat battery): what comes later on this device is later
        let now = now.max(s.changed + 1).max(s.set + 1); f(s); s.tidy(); s.id = key; s.number = number; s.changed = now;
        if s.left != was { s.set = now; s.unsaid = false; if s.known_there() { s.owed += was - s.left; s.owed_set = s.owed.abs() >= 0.005 } } true
    }
    /// Takes grams off for a print, or gives them back (less than nothing). What is really taken: no spool has less than nothing.
    /// `owe`: Spoolman has to be told by us, nobody else does it.
    pub fn take(&mut self, id: &str, grams: f64, owe: bool) -> f64 {
        let Some(s) = self.at(id) else { return 0.0 };
        let was = s.left; s.left = sane(s.left - grams, s.full.max(s.left)); if owe && s.spoolman.is_some() { s.owed += was - s.left; if s.owed.abs() < 0.005 { s.owed_set = false } } was - s.left
    }
    /// Weighed with its spool; without the weight of the empty one it cannot be known.
    pub fn weigh(&mut self, id: &str, total: f64, now: i64) -> Result<f64, &'static str> {
        let empty = self.get(id).and_then(|s| s.empty).ok_or("How heavy is the empty spool? That is needed once.")?;
        if !(total >= empty) { return Err("That is less than the empty spool alone.") }
        self.change(id, now, |s| { s.left = total - empty; s.full = s.full.max(s.left) }); Ok(total - empty)
    }
    /// the moment of a change to this spool: never before the last word about what is left, also when the clock went backwards
    pub fn after(&self, id: &str, now: i64) -> i64 { self.get(id).map_or(now, |s| now.max(s.set + 1)) }
    /// what an empty spool of this maker weighed the last time
    pub fn empty_of(&self, brand: &str) -> Option<f64> { self.spools.iter().rev().filter(|s| !s.empty_usual && s.brand.eq_ignore_ascii_case(brand)).find_map(|s| s.empty) }
    /// below this a filament of this material runs low
    pub fn limit(&self, kind: &str) -> f64 { self.lows.get(&kind.to_uppercase()).copied().unwrap_or(self.low) }
    pub fn delete(&mut self, id: &str, now: i64) -> Option<Spool> {
        let i = self.spools.iter().position(|s| s.id == id)?;
        for p in self.slots.values_mut() { p.retain(|_, v| v != id) }
        let now = now.max(self.spools[i].changed); self.deleted.insert(id.into(), now); let s = self.spools.remove(i); if let Some(n) = s.spoolman { self.deleted.insert(format!("spoolman:{n}:{}", s.registered.get(..19).unwrap_or(&s.registered)), now); } Some(s)
    }

    // ---- slots

    /// Hangs a spool into a slot of a printer (nothing: takes it out). One spool hangs in one place only.
    pub fn hang(&mut self, printer: &str, slot: u32, id: Option<&str>) {
        if let Some(id) = id { for p in self.slots.values_mut() { p.retain(|_, v| v != id) } }
        let p = self.slots.entry(printer.into()).or_default();
        match id.filter(|i| self.spools.iter().any(|s| s.id == *i && !s.gone)) { Some(i) => { p.insert(slot, i.into()); } None => { p.remove(&slot); } }
        self.slots.retain(|_, p| !p.is_empty());
    }
    pub fn in_slot(&self, printer: &str, slot: u32) -> Option<&Spool> { self.get(self.slots.get(printer)?.get(&slot)?) }
    /// the spool with this tag on it
    pub fn tagged(&self, uid: &str) -> Option<&Spool> { self.spools.iter().find(|s| s.tags.iter().any(|t| t == uid)) }
    /// Takes a tag off the spool that has it; whose it was.
    pub fn untag(&mut self, uid: &str, now: i64) -> Option<String> {
        let mut was = None;
        for s in &mut self.spools { if s.tags.iter().any(|t| t == uid) { s.tags.retain(|t| t != uid); s.changed = now.max(s.changed + 1).max(s.set + 1); was = Some(s.id.clone()); } }
        was
    }
    /// a tag is on one spool: where two stocks say different things, the one that was changed later is right
    pub fn one_each(&mut self) {
        let mut best: HashMap<String, (i64, usize)> = HashMap::new();
        for (i, s) in self.spools.iter().enumerate() { for t in &s.tags { let e = best.entry(t.clone()).or_insert((s.changed, i)); if s.changed > e.0 { *e = (s.changed, i) } } }
        for (i, s) in self.spools.iter_mut().enumerate() { s.tags.retain(|t| best.get(t).is_none_or(|b| b.1 == i)) }
    }
    /// where it hangs
    pub fn place(&self, id: &str) -> Option<(&str, u32)> { self.slots.iter().find_map(|(p, m)| m.iter().find(|(_, v)| *v == id).map(|(k, _)| (p.as_str(), *k))) }

    /// All spools of one filament and color together, in grams.
    pub fn sums(&self) -> HashMap<(String, String, String, &str), f64> {
        let mut m = HashMap::new(); for s in self.spools.iter().filter(|s| !s.gone) { *m.entry(s.group()).or_insert(0.0) += s.left } m
    }
}

/// Short, in order of time, and not the same on two devices.
pub fn new_id(now: i64, seed: u32, n: u32) -> String {
    let mut v = (now.max(0) as u128) << 40 | ((seed ^ n.wrapping_mul(0x9E37_79B9)) as u128) << 8 | (n & 255) as u128; let mut t = Vec::new();
    while v > 0 { t.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(v % 36) as usize]); v /= 36 } t.reverse(); String::from_utf8(t).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn pla(color: &str, left: f64) -> Spool { Spool { brand: "Inland".into(), kind: "PLA".into(), name: "PLA+".into(), color: color.into(), full: 1000.0, left, ..Spool::default() } }

    #[test]
    fn what_is_written_is_read_again_also_by_other_versions() {
        let mut s = Stock::default(); let id = s.add(pla("#112233", 800.0), 1, 1000, 7)[0].clone(); s.add(pla("#ffffff", 1000.0), 3, 1001, 7); s.hang("Creality K1C", 2, Some(&id));
        assert_eq!(Stock::read(&s.write()).unwrap(), s);
        // a later version wrote more: it is kept
        let mut v: Value = serde_json::from_str(&s.write()).unwrap(); v["spools"][0]["lot"] = "A17".into(); v["shelves"] = 3.into();
        let r = Stock::read(&v.to_string()).unwrap(); let again: Value = serde_json::from_str(&r.write()).unwrap(); assert_eq!((again["spools"][0]["lot"].as_str(), again["shelves"].as_i64()), (Some("A17"), Some(3))); assert!(!r.newer());
        v["version"] = 2.into(); assert!(Stock::read(&v.to_string()).unwrap().newer());
        // the first version of the format, as it stands in files: it must be read for ever
        let old = r##"{"version":1,"spools":[{"id":"a1","number":4,"brand":"Bambu Lab","kind":"PLA","name":"Bambu PLA Basic","color":"#00ae42","price":19.99,"currency":"USD","full":1000,"left":250.5,"empty":250,"opened":"2026-12-01","changed":5}],"slots":{"Bambu Lab A1":{"1":"a1"}},"deleted":{},"low":200,"next":5}"##;
        let r = Stock::read(old).unwrap(); assert_eq!((r.spools[0].title(), r.spools[0].left, r.in_slot("Bambu Lab A1", 1).unwrap().number, r.next), ("Bambu PLA Basic".into(), 250.5, 4, 5));
        for bad in ["", "x", "[]", "{\"spools\":5}"] { assert!(Stock::read(bad).is_err(), "{bad}") } assert_eq!(Stock::read("{}").unwrap(), Stock::default());
    }
    #[test]
    fn odd_numbers_in_a_file_are_put_right() {
        let r = Stock::read(r##"{"spools":[{"id":"a","full":-5,"left":1e300,"color":"red","price":-1,"opened":"soon","brand":"  X "},{"id":"a","left":3},{"id":"","left":3}],"next":0,"low":-1}"##).unwrap();
        assert_eq!(r.spools.len(), 1); let s = &r.spools[0]; assert_eq!((s.left, s.full, s.color.as_str(), s.price, s.opened.as_str(), s.brand.as_str()), (HEAVY, HEAVY, "#808080", None, "", "X")); assert_eq!((r.next, r.low), (1, 0.0));
    }
    #[test]
    fn taking_and_giving_back() {
        let mut s = Stock::default(); let id = s.add(pla("#000000", 1000.0), 1, 1, 1)[0].clone();
        assert_eq!(s.take(&id, 212.0, true), 212.0); assert_eq!(s.get(&id).unwrap().left, 788.0); assert_eq!(s.take(&id, 900.0, true), 788.0); assert_eq!(s.get(&id).unwrap().left, 0.0); assert_eq!(s.take(&id, -788.0, true), -788.0); assert_eq!(s.take(&id, -212.0, true), -212.0); assert_eq!(s.get(&id).unwrap().left, 1000.0);
        assert_eq!(s.get(&id).unwrap().owed, 0.0, "nothing is owed for a spool of nobody else's"); assert_eq!(s.take("nobody", 5.0, true), 0.0); assert_eq!(s.take(&id, f64::NAN, true), 1000.0);
    }
    #[test]
    fn weighing_needs_the_empty_spool_once() {
        let mut s = Stock::default(); let id = s.add(pla("#000000", 1000.0), 1, 1, 1)[0].clone(); assert!(s.weigh(&id, 700.0, 2).is_err()); s.change(&id, 2, |x| x.empty = Some(230.0)); assert_eq!(s.weigh(&id, 700.0, 3), Ok(470.0)); assert_eq!(s.get(&id).unwrap().left, 470.0); assert!(s.weigh(&id, 100.0, 4).is_err()); assert_eq!(s.empty_of("inland"), Some(230.0));
    }
    #[test]
    fn a_spool_hangs_in_one_place() {
        let mut s = Stock::default(); let ids = s.add(pla("#000000", 1000.0), 2, 1, 1); s.hang("A", 1, Some(&ids[0])); s.hang("B", 3, Some(&ids[0])); assert_eq!((s.in_slot("A", 1), s.place(&ids[0])), (None, Some(("B", 3)))); s.hang("B", 3, Some(&ids[1])); assert_eq!(s.place(&ids[0]), None); s.delete(&ids[1], 9); assert_eq!(s.in_slot("B", 3), None); s.hang("B", 3, Some("nobody")); assert!(s.slots.is_empty());
    }
    #[test]
    fn ids_are_not_given_twice() { let mut s = Stock::default(); for k in 0..30 { s.add(pla("#000000", 1.0), 100, 1_798_700_000_000 + k / 10, 3); } let mut l: Vec<&str> = s.spools.iter().map(|x| x.id.as_str()).collect(); l.sort(); l.dedup(); assert_eq!(l.len(), 3000) }
}
