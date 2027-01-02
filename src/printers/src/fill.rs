//! "Put into slot": tells the printer which of the person's spools hangs in one of its slots, so that printer and program speak
//! of the same filament.
//!
//! A printer with a list of its own only takes what is on it, by a number. [`closest`] finds the entry for a spool, and says
//! what is different. What was told is kept ([`Filled`]): with it the program goes on using the person's own preset when the
//! printer only knows "Generic PLA", can put back what was there before, and notices when the printer has forgotten it.

use crate::error::{Error, Kind, Result};
use crate::json::{self, Look};
use crate::model::{Slot, State, Status};
use crate::pick::sort;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// A filament as the printer knows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    /// In the list of the printer; empty for printers without one.
    pub number: String,
    pub brand: String,
    pub name: String,
    pub material: String,
    pub temps: (u16, u16),
    pub pressure: f64,
}

/// What a person has at home.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spool {
    /// In "My spools"; may be empty.
    pub id: String,
    pub brand: String,
    pub name: String,
    pub material: String,
    /// `#RRGGBB`
    pub color: String,
    /// The filament preset this program slices it with.
    pub preset: String,
}

/// The place in the list, and whether it is the same filament.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub at: usize,
    pub exact: bool,
}

/// Words that say what a filament is, whatever their order: `PLA-Silk` and `Silk PLA` are the same.
fn words(text: &str) -> BTreeSet<String> {
    let plain = text.split(" @").next().unwrap_or_default().to_uppercase().replace('+', " PLUS ");
    plain
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && *w != "FILAMENT")
        .map(|w| if w == "MATT" { "MATTE" } else { w }.to_owned())
        .collect()
}

/// The entry for `spool`: the same filament; or the likeliest of its brand; or the plain one of its material.
pub fn closest(known: &[Entry], spool: &Spool) -> Option<Found> {
    let (brand, material) = (words(&spool.brand), words(&spool.material));
    let all: BTreeSet<String> = words(&spool.name).into_iter().chain(brand.clone()).chain(material.clone()).collect();
    let mut best: Option<((u8, usize, usize), usize)> = None;
    for (at, entry) in known.iter().enumerate() {
        let own = words(&entry.brand);
        // not every name has the material in it: "CR-Silk"
        let (product, sort_of) = (words(&entry.name), words(&entry.material));
        let named: BTreeSet<String> = product.iter().chain(&own).cloned().collect();
        if named == all || named.union(&sort_of).cloned().collect::<BTreeSet<_>>() == all {
            return Some(Found { at, exact: true });
        }
        // `PA6-CF` is a name for some printers and a material for others
        let bare: BTreeSet<String> = product.iter().filter(|w| !own.contains(*w)).cloned().collect();
        let generic = own.contains("GENERIC");
        if spool.material.is_empty() || sort(&entry.material) != sort(&spool.material) && !(generic && bare == material) {
            continue;
        }
        // what sets this one apart from the others of its material
        let special: BTreeSet<&String> = bare.iter().filter(|w| !material.contains(*w) && !sort_of.contains(*w)).collect();
        let shared = special.iter().filter(|w| all.contains(**w)).count();
        // "Panchroma" is a line of Polymaker, and some people take it for the brand
        let line = !brand.is_empty() && brand.iter().all(|w| special.contains(w));
        let rank = if generic {
            // the plain one, or one with a word more that this spool has too, such as "Silk"
            (shared == special.len()).then_some((1, shared, 0))
        } else {
            ((!brand.is_empty() && own == brand || line) && shared * 2 > special.len()).then(|| (2, shared, special.len() - shared))
        };
        let Some((group, shared, extra)) = rank else { continue };
        let rank = (group, shared, usize::MAX - extra);
        if best.is_none_or(|(b, _)| rank > b) {
            best = Some((rank, at));
        }
    }
    best.map(|(_, at)| Found { at, exact: false })
}

/// Which of the program's own settings belongs to a spool: `{spool: {brand, name, material}, presets: [{name, material, brand}], hidden}` becomes
/// `{preset, fresh, exact}`. `fresh`: it is one of `hidden`, those that are not switched on; `exact`: nobody has to be asked.
pub fn setting(args: &Value) -> Result<Value> {
    let text = |value: &Value, key: &str| value.text(key).unwrap_or_default();
    let ask = args.at("spool");
    let spool = Spool { brand: text(ask, "brand"), name: text(ask, "name"), material: text(ask, "material"), ..Spool::default() };
    let list = |key: &str| -> Vec<Entry> {
        let one = |p: &Value| Entry {
            number: text(p, "name"),
            brand: text(p, "brand"),
            name: text(p, "name"),
            material: text(p, "material"),
            ..Entry::default()
        };
        args.list(key).iter().map(one).collect()
    };
    let (on, off) = (list("presets"), list("hidden"));
    let (here, there) = (closest(&on, &spool), closest(&off, &spool));
    let found = match (here, there) {
        (Some(f), _) if f.exact => Some((&on[f.at], false, true)),
        (_, Some(f)) if f.exact => Some((&off[f.at], true, true)),
        (Some(f), _) => Some((&on[f.at], false, false)),
        (None, Some(f)) => Some((&off[f.at], true, false)),
        (None, None) => None,
    };
    Ok(found.map_or(Value::Null, |(entry, fresh, exact)| json!({"preset": entry.number, "fresh": fresh, "exact": exact})))
}

/// What has to be asked before the slot is written: nothing if the printer knows this filament and nobody else has said what hangs there.
pub fn question(slot: &Slot, spool: &Spool, entry: &Entry, exact: bool) -> Vec<String> {
    let mut out = Vec::new();
    if slot.tag {
        out.push(format!(
            "The printer has read a tag in slot {}: {}. Creality's own program does not change such a slot, so the printer may refuse.",
            slot.label,
            title(&slot.brand, &slot.name, &slot.material)
        ));
    }
    if !exact {
        out.push(format!(
            "The printer does not have \"{}\" in its list. The closest there is \"{}\", {} to {} °C.",
            title(&spool.brand, &spool.name, &spool.material),
            title(&entry.brand, &entry.name, &entry.material),
            entry.temps.0,
            entry.temps.1
        ));
        out.push("Your color is kept. OneSlicer goes on slicing with your own filament settings.".into());
    }
    out
}

/// `Polymaker Panchroma PLA Matte`, with no word twice.
pub fn title(brand: &str, name: &str, material: &str) -> String {
    let name = if name.is_empty() { material } else { name };
    if brand.is_empty() || words(brand).is_subset(&words(name)) { name.to_owned() } else { format!("{brand} {name}") }
}

/// Why this slot cannot be written now.
pub fn ready<'a>(status: &'a Status, slot: &str) -> Result<&'a Slot> {
    let there = status.slots.iter().find(|s| s.id == slot);
    let there =
        there.ok_or_else(|| Error::new(Kind::NotFound).say("This slot is not there any more.").hint("").detail(json::clean(slot)))?;
    if status.state.has_job() || matches!(status.state, State::Busy | State::Unknown | State::Offline) {
        return Err(Error::new(Kind::Busy)
            .say("While the printer works its slots stay as they are.")
            .hint("Try again when the print is done."));
    }
    if there.filled == crate::model::Filled::Empty {
        return Err(Error::new(Kind::Refused)
            .say(format!("The printer sees no filament in slot {}.", there.label))
            .hint("Put the spool in first, then try again."));
    }
    Ok(there)
}

impl Entry {
    /// What the printer says of a slot now.
    pub fn of(slot: &Slot) -> Self {
        Self {
            number: slot.number.clone(),
            brand: slot.brand.clone(),
            name: slot.name.clone(),
            material: slot.material.clone(),
            temps: slot.temps.unwrap_or_default(),
            pressure: slot.pressure.unwrap_or(0.0),
        }
    }

    /// Does the printer show this, in this color?
    pub fn shown(&self, color: &str, slot: &Slot) -> bool {
        slot.number == self.number
            && slot.brand == self.brand
            && slot.name == self.name
            && slot.material == self.material
            && slot.colors.first().map_or("", String::as_str) == color
    }

    fn json(&self) -> Value {
        json!({"number": self.number, "brand": self.brand, "name": self.name, "material": self.material, "temps": [self.temps.0, self.temps.1], "pressure": self.pressure})
    }

    fn read(value: &Value) -> Self {
        let text = |key: &str| value.raw(key).unwrap_or_default().to_owned();
        let degrees = |key: &str| value.int(key).and_then(|t| u16::try_from(t).ok()).unwrap_or(0);
        Self {
            number: text("number"),
            brand: text("brand"),
            name: text("name"),
            material: text("material"),
            temps: (degrees("temps.0"), degrees("temps.1")),
            pressure: value.num("pressure").unwrap_or(0.0),
        }
    }
}

impl Spool {
    pub fn read(value: &Value) -> Result<Self> {
        // it may come from another device and goes to a printer
        let text = |key: &str| value.raw(key).map(|t| json::clean_to(t, 80)).unwrap_or_default();
        let out = Self {
            id: text("id"),
            brand: text("brand"),
            name: text("name"),
            material: text("material"),
            color: value.raw("color").and_then(json::color).unwrap_or_default(),
            preset: text("preset"),
        };
        if out.color.is_empty() {
            return Err(Error::new(Kind::Argument).say("This spool has no color.").hint("Give it one in \"My spools\"."));
        }
        if out.material.is_empty() {
            return Err(Error::new(Kind::Argument).say("This spool has no material.").hint("Give it one in \"My spools\", such as PLA."));
        }
        Ok(out)
    }

    fn json(&self) -> Value {
        json!({"id": self.id, "brand": self.brand, "name": self.name, "material": self.material, "color": self.color, "preset": self.preset})
    }
}

/// What was told to one slot.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub spool: Spool,
    pub entry: Entry,
    /// The color the printer showed afterwards: most take any, but that is theirs to say.
    pub color: String,
    /// What the printer said of the slot before, and its color.
    pub before: (Entry, String),
}

/// What was told to the slots of all printers, in a small file.
#[derive(Debug, Default)]
pub struct Filled {
    path: Option<PathBuf>,
    told: BTreeMap<String, BTreeMap<String, Told>>,
}

/// More slots than anybody has; the file may come from somewhere else.
const MOST: usize = 200;

impl Filled {
    pub fn load(path: Option<PathBuf>) -> Self {
        let value = path.as_ref().and_then(|p| std::fs::read(p).ok()).and_then(|t| serde_json::from_slice::<Value>(&t).ok());
        let mut told: BTreeMap<String, BTreeMap<String, Told>> = BTreeMap::new();
        for one in value.unwrap_or_default().list("slots").iter().take(MOST) {
            let (Some(printer), Some(slot), Ok(spool)) = (one.raw("printer"), one.raw("slot"), Spool::read(one.at("spool"))) else {
                continue;
            };
            let before = (Entry::read(one.at("before")), one.raw("before.color").unwrap_or_default().to_owned());
            let entry = Entry::read(one.at("entry"));
            let color = one.raw("entry.color").unwrap_or(&spool.color).to_owned();
            told.entry(printer.to_owned()).or_default().insert(slot.to_owned(), Told { spool, entry, color, before });
        }
        Self { path, told }
    }

    fn save(&self) {
        let Some(path) = &self.path else { return };
        let one = |printer: &String, slot: &String, t: &Told| {
            let mut before = t.before.0.json();
            before["color"] = json!(t.before.1);
            let mut entry = t.entry.json();
            entry["color"] = json!(t.color);
            json!({"printer": printer, "slot": slot, "spool": t.spool.json(), "entry": entry, "before": before})
        };
        let all: Vec<Value> = self.told.iter().flat_map(|(p, slots)| slots.iter().map(move |(s, t)| one(p, s, t))).collect();
        // without the file only the memory of it is lost
        drop(crate::journal::write(path, &json!({"version": 1, "slots": all}).to_string()));
    }

    pub fn get(&self, printer: &str, slot: &str) -> Option<&Told> {
        self.told.get(printer)?.get(slot)
    }

    pub fn put(&mut self, printer: &str, slot: &str, mut told: Told) {
        // one spool hangs in one place
        if !told.spool.id.is_empty() {
            for (p, slots) in &mut self.told {
                slots.retain(|s, t| t.spool.id != told.spool.id || p == printer && s == slot);
            }
        }
        // written twice: what was there before the first time is what can be put back
        if let Some(old) = self.get(printer, slot).filter(|old| old.entry == told.before.0 && old.color == told.before.1) {
            told.before = old.before.clone();
        }
        self.told.entry(printer.to_owned()).or_default().insert(slot.to_owned(), told);
        self.save();
    }

    pub fn forget(&mut self, printer: &str, slot: &str) -> bool {
        let gone = self.told.get_mut(printer).and_then(|slots| slots.remove(slot)).is_some();
        if gone {
            self.save();
        }
        gone
    }

    pub fn forget_printer(&mut self, printer: &str) {
        if self.told.remove(printer).is_some() {
            self.save();
        }
    }

    /// The spool that hangs in `slot`, as long as the printer still says what it was told.
    pub fn spool(&self, printer: &str, slot: &Slot) -> Option<&Spool> {
        self.get(printer, &slot.id).filter(|t| t.entry.shown(&t.color, slot)).map(|t| &t.spool)
    }

    /// Adds to the slots in `status` which spool hangs there (`mine`), or that the printer says something else by now (`lost`).
    pub fn mark(&self, printer: &str, status: &Status, out: &mut Value) {
        let Some(told) = self.told.get(printer) else { return };
        for (slot, out) in status.slots.iter().zip(out["slots"].as_array_mut().into_iter().flatten()) {
            let Some(t) = told.get(&slot.id).filter(|_| slot.filled == crate::model::Filled::Loaded) else { continue };
            let s = &t.spool;
            let spool = json!({"spool": s.id, "title": title(&s.brand, &s.name, &s.material), "brand": s.brand, "name": s.name, "material": s.material, "color": s.color, "preset": s.preset});
            out[if t.entry.shown(&t.color, slot) { "mine" } else { "lost" }] = spool;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Filled as Full;
    use proptest::prelude::*;

    fn entry(number: &str, brand: &str, name: &str, material: &str) -> Entry {
        Entry {
            number: number.into(),
            brand: brand.into(),
            name: name.into(),
            material: material.into(),
            temps: (190, 230),
            pressure: 0.04,
        }
    }

    /// Lines out of the list of a real K2 Plus (1.1.8.2).
    fn list() -> Vec<Entry> {
        [
            ("01001", "Creality", "Hyper PLA", "PLA"),
            ("02001", "Creality", "Hyper PLA-CF", "PLA-CF"),
            ("04001", "Creality", "CR-PLA", "PLA"),
            ("05001", "Creality", "CR-Silk", "PLA"),
            ("14001", "Creality", "CR-PLA Matte", "PLA"),
            ("00001", "Generic", "Generic PLA", "PLA"),
            ("00002", "Generic", "Generic PLA-Silk", "PLA"),
            ("00003", "Generic", "Generic PETG", "PETG"),
            ("00005", "Generic", "Generic TPU", "TPU"),
            ("00006", "Generic", "Generic PLA-CF", "PLA-CF"),
            ("00009", "Generic", "Generic PA-CF", "PA-CF"),
            ("00015", "Generic", "Generic PA6-CF", "PA-CF"),
            ("00024", "Generic", "Generic Support for PLA", "PLA"),
            ("00026", "Generic", "Generic TPU 64D", "TPU"),
            ("E1001", "eSUN", "eSUN PLA+", "PLA"),
            ("E1002", "eSUN", "eSUN PLA-Silk", "PLA"),
            ("E1003", "eSUN", "eSUN PLA-Matte", "PLA"),
            ("E2004", "eSUN", "eSUN PETG-CF", "PETG"),
            ("P1001", "Polymaker", "Panchroma PLA Satin", "PLA"),
            ("P1002", "Polymaker", "PolySonic PLA Pro", "PLA"),
            ("P1003", "Polymaker", "Panchroma PLA Matte", "PLA"),
            ("P7001", "Polymaker", "Fiberon PA6-GF25", "PA"),
        ]
        .map(|(number, brand, name, material)| entry(number, brand, name, material))
        .into()
    }

    fn spool(brand: &str, name: &str, material: &str) -> Spool {
        Spool {
            id: "s1".into(),
            brand: brand.into(),
            name: name.into(),
            material: material.into(),
            color: "#3DDF57".into(),
            preset: format!("{name} @K2 Plus-all"),
        }
    }

    #[test]
    fn the_entry_for_a_spool() {
        let list = list();
        let find = |brand: &str, name: &str, material: &str| {
            closest(&list, &spool(brand, name, material))
                .map_or("-".to_owned(), |f| format!("{}{}", list[f.at].number, if f.exact { "" } else { "?" }))
        };
        // the same, however it is written
        for (brand, name, material, want) in [
            ("Polymaker", "Panchroma PLA Matte", "PLA", "P1003"),
            ("polymaker", "Panchroma Matte", "PLA", "P1003"),
            ("Polymaker", "Panchroma PLA Matt", "PLA", "P1003"),
            ("Polymaker", "Polymaker Panchroma PLA Matte @K2 Plus-all", "PLA", "P1003"),
            ("Polymaker", "Panchroma PLA Satin", "PLA", "P1001"),
            ("eSUN", "PLA+", "PLA", "E1001"),
            ("eSUN", "PLA+", "PLA+", "E1001"),
            ("eSUN", "Silk PLA", "PLA", "E1002"),
            ("eSUN", "PETG-CF", "PETG-CF", "E2004"),
            ("Creality", "Hyper PLA", "PLA", "01001"),
            ("Creality", "CR-Silk", "PLA", "05001"),
            ("Generic", "PLA", "PLA", "00001"),
            ("Generic", "Generic PA6-CF", "PA6-CF", "00015"),
        ] {
            assert_eq!(find(brand, name, material), want, "{brand} {name} {material}");
        }
        // something like it, and that is asked
        for (brand, name, material, want) in [
            ("Panchroma", "Matte", "PLA", "P1003?"),
            ("Polymaker", "PolyTerra PLA", "PLA", "00001?"),
            ("Polymaker", "PolyTerra Matte", "PLA", "00001?"),
            ("Polymaker", "PolyLite PLA Pro", "PLA", "00001?"),
            ("eSUN", "PLA-Silk Magic", "PLA", "E1002?"),
            ("Inland", "PLA+", "PLA", "00001?"),
            ("Inland", "Silk", "PLA", "00002?"),
            ("Inland", "Hyper PLA", "PLA", "00001?"),
            ("", "", "PLA", "00001?"),
            ("", "", "PLA+", "00001?"),
            ("SUNLU", "PETG", "PETG", "00003?"),
            ("SUNLU", "TPU 64D", "TPU", "00026?"),
            ("SUNLU", "TPU 95A", "TPU", "00005?"),
            ("Bambu Lab", "PA6-CF", "PA6-CF", "00015?"),
            ("Bambu Lab", "PLA-CF", "PLA-CF", "00006?"),
            ("Somebody", "PEEK", "PEEK", "-"),
            ("Somebody", "ABS", "ABS", "-"),
            ("", "", "", "-"),
        ] {
            assert_eq!(find(brand, name, material), want, "{brand} {name} {material}");
        }
        assert_eq!(closest(&[], &spool("Polymaker", "Panchroma PLA Matte", "PLA")), None);
    }

    #[test]
    fn the_setting_for_a_spool() {
        let list = |l: &[(&str, &str)]| -> Value {
            l.iter().map(|(name, brand)| json!({"name": name, "brand": brand, "material": "PLA"})).collect()
        };
        let on = list(&[("Generic PLA @K2 Plus-all", "Generic"), ("Hyper PLA @K2 Plus-all", "Creality")]);
        let off = list(&[("Panchroma PLA Satin @K2 Plus-all", "Polymaker"), ("Panchroma PLA Matte @K2 Plus-all", "Polymaker")]);
        let ask = |brand: &str, name: &str| {
            setting(&json!({"spool": {"brand": brand, "name": name, "material": "PLA"}, "presets": on, "hidden": off})).unwrap()
        };
        assert_eq!(
            ask("Polymaker", "Panchroma PLA Matte"),
            json!({"preset": "Panchroma PLA Matte @K2 Plus-all", "fresh": true, "exact": true})
        );
        assert_eq!(ask("Creality", "Hyper PLA"), json!({"preset": "Hyper PLA @K2 Plus-all", "fresh": false, "exact": true}));
        assert_eq!(ask("Inland", "PLA Basic"), json!({"preset": "Generic PLA @K2 Plus-all", "fresh": false, "exact": false}));
        assert_eq!(setting(&json!({})).unwrap(), Value::Null);
    }

    fn slot() -> Slot {
        Slot {
            id: "1-3".into(),
            label: "1D".into(),
            filled: Full::Loaded,
            material: "PLA".into(),
            name: "Generic PLA".into(),
            brand: "Generic".into(),
            colors: vec!["#FFFFFF".into()],
            temps: Some((190, 240)),
            number: "00001".into(),
            pressure: Some(0.04),
            ..Slot::default()
        }
    }

    #[test]
    fn what_is_asked() {
        let (matte, plain) = (entry("P1003", "Polymaker", "Panchroma PLA Matte", "PLA"), entry("00001", "Generic", "Generic PLA", "PLA"));
        assert!(question(&slot(), &spool("Polymaker", "Panchroma PLA Matte", "PLA"), &matte, true).is_empty());
        let asked = question(&slot(), &spool("Polymaker", "PolyTerra PLA", "PLA"), &plain, false);
        assert_eq!(
            asked[0],
            "The printer does not have \"Polymaker PolyTerra PLA\" in its list. The closest there is \"Generic PLA\", 190 to 230 °C."
        );
        let read = Slot { tag: true, name: "Hyper PLA".into(), brand: "Creality".into(), ..slot() };
        let asked = question(&read, &spool("Polymaker", "Panchroma PLA Matte", "PLA"), &matte, true);
        assert!(asked.len() == 1 && asked[0].starts_with("The printer has read a tag in slot 1D: Creality Hyper PLA."), "{asked:?}");
        assert_eq!(title("eSUN", "eSUN PLA+", "PLA"), "eSUN PLA+");
        assert_eq!(title("", "", "PLA"), "PLA");
    }

    #[test]
    fn when_a_slot_can_be_written() {
        let status = |state: State, slot: Slot| Status { state, slots: vec![slot], ..Status::default() };
        for (state, fine) in [
            (State::Idle, true),
            (State::Finished, true),
            (State::Stopped, true),
            (State::Failed, true),
            (State::Printing, false),
            (State::Paused, false),
            (State::Preparing, false),
            (State::Stopping, false),
            (State::Busy, false),
            (State::Unknown, false),
            (State::Offline, false),
        ] {
            let status = status(state, slot());
            let out = ready(&status, "1-3");
            assert_eq!(out.is_ok(), fine, "{state:?}");
            if let Err(e) = out {
                assert_eq!(e.kind, Kind::Busy);
            }
        }
        assert_eq!(ready(&status(State::Idle, slot()), "1-2").unwrap_err().kind, Kind::NotFound);
        let empty = Slot { filled: Full::Empty, ..slot() };
        assert!(ready(&status(State::Idle, empty), "1-3").unwrap_err().text.contains("no filament in slot 1D"));
    }

    fn told(id: &str) -> Told {
        Told {
            spool: Spool { id: id.into(), ..spool("Polymaker", "PolyTerra PLA", "PLA") },
            entry: entry("00001", "Generic", "Generic PLA", "PLA"),
            color: "#3DDF57".into(),
            before: (entry("01001", "Creality", "Hyper PLA", "PLA"), "#FFFFFF".into()),
        }
    }

    #[test]
    fn what_was_told_is_kept_and_compared() {
        let folder = std::env::temp_dir().join(format!("filled-{}", crate::net::hex_id::<8>()));
        let path = folder.join("slots.json");
        let mut filled = Filled::load(Some(path.clone()));
        filled.put("k2", "1-3", told("s1"));
        filled.put("other", "1-0", told("s2"));
        let filled = Filled::load(Some(path.clone()));
        assert_eq!(filled.get("k2", "1-3"), Some(&told("s1")));

        let shows = |color: &str, number: &str| Slot { colors: vec![color.into()], number: number.into(), ..slot() };
        assert_eq!(filled.spool("k2", &shows("#3DDF57", "00001")).map(|s| s.id.as_str()), Some("s1"));
        // the printer was restarted and forgot it, or somebody has put in another spool
        assert!(filled.spool("k2", &shows("#FFFFFF", "00001")).is_none() && filled.spool("k2", &shows("#3DDF57", "01001")).is_none());
        let mark = |slot: Slot| {
            let status = Status { slots: vec![slot], ..Status::default() };
            let mut out = status.json();
            filled.mark("k2", &status, &mut out);
            out["slots"][0].clone()
        };
        let good = mark(shows("#3DDF57", "00001"));
        assert_eq!((&good["mine"]["spool"], &good["mine"]["title"]), (&json!("s1"), &json!("Polymaker PolyTerra PLA")));
        assert_eq!(good["mine"]["preset"], "PolyTerra PLA @K2 Plus-all");
        assert!(good["lost"].is_null());
        let lost = mark(shows("#FFFFFF", "00001"));
        assert!(lost["mine"].is_null() && lost["lost"]["spool"] == "s1");
        // an empty slot says nothing: the spool may be in the dryer
        let out = mark(Slot { filled: Full::Empty, ..slot() });
        assert!(out["mine"].is_null() && out["lost"].is_null());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn one_spool_hangs_in_one_place_and_the_first_state_comes_back() {
        let mut filled = Filled::default();
        filled.put("k2", "1-3", told("s1"));
        let other = Told { before: (Entry::default(), String::new()), ..told("s1") };
        filled.put("k2", "1-0", other);
        assert!(filled.get("k2", "1-3").is_none() && filled.get("k2", "1-0").is_some());
        // a second spool over the first: back goes to what the printer said at first
        filled.put("k2", "1-3", told("s3"));
        let again = Told {
            spool: Spool { color: "#111111".into(), ..told("s4").spool },
            color: "#111111".into(),
            before: (told("s3").entry, told("s3").spool.color),
            ..told("s4")
        };
        filled.put("k2", "1-3", again);
        assert_eq!(filled.get("k2", "1-3").unwrap().before, told("s3").before);
        assert!(filled.forget("k2", "1-3") && !filled.forget("k2", "1-3"));
        filled.forget_printer("k2");
        assert!(filled.get("k2", "1-0").is_none());
    }

    #[test]
    fn a_damaged_file_is_no_reason_to_stop() {
        let path = std::env::temp_dir().join(format!("filled-{}.json", crate::net::hex_id::<8>()));
        for text in ["", "{", "[]", r#"{"slots": 5}"#, r#"{"slots": [1, {}, {"printer": "a", "slot": "b", "spool": {"color": "x"}}]}"#] {
            std::fs::write(&path, text).unwrap();
            assert!(Filled::load(Some(path.clone())).told.is_empty(), "{text}");
        }
        std::fs::remove_file(path).unwrap();
    }

    proptest! {
        #[test]
        fn any_spool_finds_something_of_its_material_or_nothing(brand in "[a-zA-Z +@-]{0,12}", name in "\\PC{0,20}", material in "(PLA|PETG|TPU|PA-CF|PLA-CF|X)") {
            let list = list();
            if let Some(found) = closest(&list, &spool(&brand, &name, &material)) {
                prop_assert!(found.exact || sort(&list[found.at].material) == sort(&material));
            }
        }
    }
}
