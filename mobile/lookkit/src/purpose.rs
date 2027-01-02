//! "What is it for?": eight uses in plain words. Each chooses a strength, extras and a quality out of what `easy.rs` has, and says which filament
//! stands it and which does not.
//!
//! Nothing here is a promise, and no weight is named. What is said of a filament is from the guide of a maker or from a measurement, with its place
//! beside it ("source"; the wiki page "What is it for" names them too). Where nothing is known, nothing is said.
use serde_json::{Value, json};

#[derive(Debug)]
pub struct Purpose {
    pub id: &'static str,
    pub name: &'static str,
    pub line: &'static str,
    pub strength: &'static str,
    pub extras: &'static [&'static str],
    /// "fast": the thickest layers the printer has; "": the quality stays as it is
    pub quality: &'static str,
    /// one of the program's icons
    pub icon: &'static str,
}
const fn p(id: &'static str, name: &'static str, line: &'static str, strength: &'static str, extras: &'static [&'static str], quality: &'static str, icon: &'static str) -> Purpose { Purpose { id, name, line, strength, extras, quality, icon } }

pub const PURPOSES: [Purpose; 8] = [
    p("test", "Just a test", "To try a shape or a fit", "light", &[], "fast", "bolt"),
    p("decoration", "Decoration", "Looks count, no load", "light", &["smooth"], "", "star"),
    p("household", "Household", "Boxes, holders, everyday", "standard", &[], "", "box"),
    p("load", "Carries a load", "Hooks, shelves, brackets", "strong", &[], "", "hook"),
    p("outdoors", "Outdoors", "Sun, rain and frost", "strong", &[], "", "sun"),
    p("hot", "Gets hot", "In a car, near a lamp", "standard", &[], "", "thermo"),
    p("moves", "Moves", "Hinges, clips, gears", "strong", &["fit"], "", "refresh"),
    p("fits", "Has to fit", "Pegs, lids, spare parts", "standard", &["fit"], "", "hole"),
];
pub fn of(id: &str) -> Option<&'static Purpose> { PURPOSES.iter().find(|p| p.id == id) }

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stand { Poor, Fair, Good }

/// the kinds of filament that something is known of. "PLA-CF" goes soft where PLA does; PET is not PETG
pub fn family(kind: &str) -> Option<&'static str> {
    let kind = kind.trim().to_uppercase();
    let word = kind.split(['-', ' ', '+', '_']).next().unwrap_or("");
    match word {
        "PLA" => Some("PLA"),
        "PETG" | "PCTG" => Some("PETG"),
        "ABS" => Some("ABS"),
        "ASA" => Some("ASA"),
        "PC" => Some("PC"),
        "TPU" | "TPE" | "TPC" => Some("TPU"),
        w if w == "PAHT" || w.strip_prefix("PA").is_some_and(|n| n.is_empty() || n.bytes().all(|b| b.is_ascii_digit())) => Some("PA"),
        _ => None,
    }
}

/// (use, kinds, how it stands that, what is said)
const KNOWN: [(&str, &[&str], Stand, &str); 24] = [
    // source: help.prusa3d.com/article/pla_2062, "gets soft and deforms at temperatures over 60 °C", "not suitable for technical and outdoor use"
    ("outdoors", &["PLA"], Stand::Poor, "It goes soft from about 60 \u{b0}C and is not for outdoors."),
    // source: help.prusa3d.com/article/petg_2059, "most exterior use (with temperatures below 80 °C)"; Polymers 2021, doi 10.3390/polym13234132:
    // after 24 h of strong UV-B its tensile strength was 36 % lower
    ("outdoors", &["PETG"], Stand::Fair, "It stands the heat, but loses strength in the sun over time."),
    // source: help.prusa3d.com/article/abs_2058, "parts used outdoor turn yellowish and more brittle over time"
    ("outdoors", &["ABS"], Stand::Fair, "Sun turns it yellow and more brittle over time."),
    // source: help.prusa3d.com/article/asa_1809, "suitable for outdoor use, due to its high UV light and temperature resistance"
    ("outdoors", &["ASA"], Stand::Good, "It stands sun and heat."),
    ("hot", &["PLA"], Stand::Poor, "It goes soft from about 60 \u{b0}C."),
    ("hot", &["PETG"], Stand::Fair, "It stands up to about 80 \u{b0}C."),
    // source: the same guides, "Good high-temperature resistance", up to 93 °C, "great heat resistance" (polycarbonate-pc_165812)
    ("hot", &["ABS"], Stand::Good, "It stands more heat than PLA and PETG."),
    ("hot", &["ASA"], Stand::Good, "It stands up to about 93 \u{b0}C."),
    ("hot", &["PC"], Stand::Good, "It stands more heat than PLA and PETG."),
    // source: pla_2062, "Brittle and inflexible", "breaks along layers or into shards upon impact"
    ("load", &["PLA"], Stand::Fair, "It is stiff, but it breaks without warning."),
    // source: petg_2059, "Tough and durable"; abs_2058, "suitable for printing mechanically stressed parts"
    ("load", &["PETG"], Stand::Good, "It is tough and lasts."),
    ("load", &["ABS"], Stand::Good, "It is tough."),
    ("load", &["TPU"], Stand::Poor, "It bends under a load."),
    ("moves", &["PLA"], Stand::Fair, "It is brittle: thin clips and hinges break."),
    ("moves", &["PETG"], Stand::Good, "It is tough and lasts."),
    // source: polyamide-nylon_167188, "resistant to abrasion", little friction; flexible-materials_2057, "resistant to wear"
    ("moves", &["PA"], Stand::Good, "It wears little and slides well."),
    ("moves", &["TPU"], Stand::Good, "It bends and wears little."),
    // source: abs_2058, "shrink slightly after cooling down", "around 1-2%", "We recommend printing a testing object"
    ("fits", &["ABS"], Stand::Fair, "It shrinks by 1 to 2 % as it cools. Print a small test first."),
    ("fits", &["TPU"], Stand::Fair, "It gives way, so a tight fit is hard to tell before."),
    ("fits", &["PLA"], Stand::Good, "It warps little as it cools."),   // source: pla_2062, "Good detail and low warping"
    ("household", &["PLA"], Stand::Good, "Nothing for the dishwasher: it goes soft from about 60 \u{b0}C."),
    ("household", &["PETG", "ABS", "ASA"], Stand::Good, ""),
    ("decoration", &["PLA"], Stand::Good, ""),   // source: pla_2062, "nice, low-cost models"
    ("test", &["PLA"], Stand::Good, ""),
];
/// how this filament stands that use, and why; None: nothing is known
pub fn stands(purpose: &str, kind: &str) -> Option<(Stand, &'static str)> {
    let f = family(kind)?;
    KNOWN.iter().find(|k| k.0 == purpose && k.1.contains(&f)).map(|k| (k.2, k.3))
}
/// what to look for instead of a poor one
fn instead(purpose: &str) -> &'static str {
    match purpose { "outdoors" => "ASA stands sun and heat. PETG stands the heat, but loses strength in the sun over time.", "hot" => "PETG stands about 80 \u{b0}C, ASA and ABS more.", "load" => "PETG is tough and lasts.", _ => "" }
}
/// "a poor choice outdoors"
fn there(purpose: &str) -> &'static str {
    match purpose { "outdoors" => "outdoors", "hot" => "where it gets hot", "load" => "for a load", "moves" => "for what moves", "fits" => "where it has to fit", _ => "here" }
}

/// A loaded filament and its slot, from 1.
pub struct Loaded<'a> { pub slot: usize, pub kind: &'a str }
/// A spool somebody has but that does not hang: its id and number in "My spools".
pub struct Owned<'a> { pub id: &'a str, pub number: u64, pub kind: &'a str }
/// What is wrong with the filament for that use, and the best of what is there: first how it stands that, then what is loaded before what has to be hung
/// first. {"kind", "title", "text", "do": "filament:SLOT", "spool:ID" or "filament:0" (choose one), "better": its kind}. Nothing when it is good enough, or
/// nobody knows.
pub fn wrong(purpose: &str, part: &Loaded, loaded: &[Loaded], owned: &[Owned]) -> Option<Value> {
    let (stand, why) = stands(purpose, part.kind)?;
    if stand != Stand::Poor { return None }
    let here = loaded.iter().filter(|l| l.slot != part.slot).map(|l| (l.kind, true, format!("filament:{}", l.slot), format!("It is in slot {}.", l.slot)));
    let there_is = owned.iter().map(|o| (o.kind, false, format!("spool:{}", o.id), format!("You have it on spool {}.", o.number)));
    let best = here.chain(there_is).filter_map(|x| Some((stands(purpose, x.0)?, x))).filter(|(s, _)| s.0 > stand).rev_max();
    let (text, does, better) = match best {
        Some(((_, good), (kind, _, does, place))) => (format!("{why} {kind}: {} {place}", lower(good)), does, kind),
        None => (format!("{why} {}", instead(purpose)), "filament:0".to_string(), ""),
    };
    Some(json!({"kind": part.kind, "title": format!("{} is a poor choice {}", part.kind, there(purpose)), "text": text.trim(), "do": does, "better": better}))
}
/// "It stands" -> "it stands"
fn lower(t: &str) -> String { let mut t = t.to_string(); if let Some(c) = t.get(..1).map(str::to_lowercase) { t.replace_range(..1, &c); } t }

type Found<'a> = ((Stand, &'static str), (&'a str, bool, String, String));
trait Best<'a> { fn rev_max(self) -> Option<Found<'a>>; }
impl<'a, I: Iterator<Item = Found<'a>>> Best<'a> for I {
    /// the best, and of equals the first
    fn rev_max(self) -> Option<Found<'a>> { self.fold(None, |best: Option<Found>, x| match best { Some(b) if (b.0.0, b.1.1) >= (x.0.0, x.1.1) => Some(b), _ => Some(x) }) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::easy::{EXTRAS, STRENGTHS};

    #[test]
    fn every_use_chooses_what_there_is() {
        for p in &PURPOSES {
            assert!(STRENGTHS.iter().any(|s| s.0 == p.strength) && p.extras.iter().all(|e| EXTRAS.iter().any(|x| x.0 == *e)) && ["", "fast"].contains(&p.quality), "{p:?}");
            assert!(!p.id.contains('+') && !p.line.ends_with('.') && p.line.len() < 30);
        }
        for k in &KNOWN { assert!(of(k.0).is_some() && k.1.iter().all(|f| family(f) == Some(f)) && (k.3.is_empty() || k.3.ends_with('.')), "{k:?}"); }
    }
    #[test]
    fn nothing_is_said_of_what_nobody_knows() {
        for k in ["PET-CF", "PPA", "PVA", "HIPS", "", "Wood", "PAL"] { assert_eq!(family(k), None, "{k}"); }
        for (k, f) in [("PLA-CF", "PLA"), ("pla silk", "PLA"), ("PA6-CF", "PA"), ("PA12", "PA"), ("PAHT-CF", "PA"), ("PETG", "PETG"), ("PLA+", "PLA")] { assert_eq!(family(k), Some(f), "{k}"); }
        assert!(stands("outdoors", "PPS").is_none() && stands("outdoors", "PA").is_none() && stands("nonsense", "PLA").is_none());
    }
    #[test]
    fn a_poor_filament_and_a_better_one() {
        let l = [Loaded { slot: 1, kind: "PLA" }, Loaded { slot: 2, kind: "PETG" }, Loaded { slot: 3, kind: "ASA" }, Loaded { slot: 4, kind: "ASA" }];
        let w = wrong("outdoors", &l[0], &l, &[]).unwrap();
        assert_eq!((w["title"].as_str(), w["do"].as_str(), w["text"].as_str()), (Some("PLA is a poor choice outdoors"), Some("filament:3"), Some("It goes soft from about 60 \u{b0}C and is not for outdoors. ASA: it stands sun and heat. It is in slot 3.")));
        assert!(wrong("outdoors", &l[1], &l, &[]).is_none(), "PETG is no poor choice");
        let w = wrong("outdoors", &l[0], &l[..1], &[]).unwrap(); assert_eq!(w["do"], "filament:0"); assert!(w["text"].as_str().unwrap().contains("ASA stands sun and heat. PETG"));
        assert!(wrong("decoration", &l[0], &l, &[]).is_none() && wrong("hot", &Loaded { slot: 1, kind: "PPS" }, &l, &[]).is_none());
        // what somebody owns counts as well: the best first, and of equals the one that hangs already
        let o = [Owned { id: "a", number: 7, kind: "ASA" }, Owned { id: "p", number: 2, kind: "PETG" }, Owned { id: "q", number: 3, kind: "PLA" }];
        let w = wrong("outdoors", &l[0], &l[..2], &o).unwrap(); assert_eq!((w["do"].as_str(), w["better"].as_str()), (Some("spool:a"), Some("ASA"))); assert!(w["text"].as_str().unwrap().ends_with("ASA: it stands sun and heat. You have it on spool 7."));
        assert_eq!(wrong("outdoors", &l[0], &l, &o).unwrap()["do"], "filament:3"); assert_eq!(wrong("outdoors", &l[0], &l[..2], &o[1..]).unwrap()["do"], "filament:2");
        assert_eq!(wrong("outdoors", &l[0], &l[..1], &o[2..]).unwrap()["do"], "filament:0");
    }
}
