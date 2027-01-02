//! What is said about the filaments of a plate and the slots they were joined with, before anything is printed. One rule
//! for the app, the print station and the web page, like `pick.rs`; nothing here needs anything but that file.

use crate::pick::{distance, sort};

/// A filament the plate wants.
#[derive(Clone, Debug, Default)]
pub struct Want {
    /// empty: a print file from elsewhere that does not say it
    pub material: String,
    pub color: String,
    /// 0: not known
    pub grams: f64,
    pub used: bool,
}

/// A slot and what is in it.
#[derive(Clone, Debug, Default)]
pub struct Place {
    pub id: String,
    /// as the printer calls it: `A1`, `1B`, `Spool holder`
    pub label: String,
    pub material: String,
    pub color: Option<String>,
    /// how much is left, as far as anybody knows
    pub grams: Option<f64>,
    /// `None`: the printer does not say
    pub filled: Option<bool>,
    /// the spool holder
    pub outside: bool,
    /// it can take part in a print together with the slots of the boxes
    pub beside: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    /// good to know
    Note,
    /// may go wrong during the print
    Care,
    /// only after a yes of the person
    Ask,
    /// cannot be printed like this
    Stop,
}

impl Weight {
    pub fn name(self) -> &'static str {
        match self {
            Weight::Note => "note",
            Weight::Care => "care",
            Weight::Ask => "ask",
            Weight::Stop => "stop",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub weight: Weight,
    pub text: String,
}

/// What a printer does by itself when a spool runs out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refill {
    /// it goes on with another spool of the same material and color
    On,
    /// it could, but it is switched off
    Off,
    /// nobody knows, or it cannot
    Unknown,
}

/// `A1` is "slot A1" in a sentence, the spool holder and a tool keep their own name. `outside`: it is the spool holder, also
/// without a label.
pub fn called(label: &str, outside: bool) -> String {
    let lower = label.to_lowercase();
    if lower.is_empty() && outside {
        "the spool holder".into()
    } else if lower.starts_with("spool holder") {
        format!("the {}", lower.replace(", ", " on the "))
    } else if lower.starts_with("tool ") || lower.starts_with("gate ") || lower.starts_with("slot ") {
        lower
    } else {
        format!("slot {label}")
    }
}

fn at_first(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// Like the eye: the same color on two spools is never quite the same number.
fn alike(a: &str, b: &str) -> bool {
    distance(a, b).is_none_or(|d| d < 9_000)
}

fn grams(g: f64) -> String {
    format!("{} g", if g >= 10.0 { g.ceil() } else { (g * 10.0).ceil() / 10.0 })
}

const SILENT: &str = "The print file doesn't say which filament it was made for.";

/// For each filament what there is to say, the most important first. `chosen`: the number of its slot in `places`.
pub fn check(wants: &[Want], places: &[Place], chosen: &[Option<usize>], refill: Refill) -> Vec<Vec<Word>> {
    let at = |i: usize| chosen.get(i).copied().flatten().filter(|j| *j < places.len());
    let used = |i: usize| wants[i].used;
    let mut out = Vec::with_capacity(wants.len());
    for (i, want) in wants.iter().enumerate() {
        let mut say = Vec::new();
        let mut word = |weight, text: String| say.push(Word { weight, text });
        if !want.used {
            out.push(say);
            continue;
        }
        let same = |p: &Place| p.filled != Some(false) && !p.material.is_empty() && sort(&p.material) == sort(&want.material);
        let Some(j) = at(i) else {
            let any = places.iter().any(same);
            word(
                Weight::Stop,
                if want.material.is_empty() {
                    format!("{SILENT} Choose its slot.")
                } else if any {
                    "Choose a slot.".into()
                } else {
                    format!("No slot has {}. Put some in, or choose another slot.", want.material)
                },
            );
            out.push(say);
            continue;
        };
        let place = &places[j];
        let name = called(&place.label, place.outside);
        if place.filled == Some(false) {
            word(Weight::Stop, format!("{} is empty.", at_first(&name)));
        } else if want.material.is_empty() {
            // no slot is suggested then, so a person has chosen this one
            let has = if place.material.is_empty() { "an unknown filament" } else { &place.material };
            word(Weight::Care, format!("{SILENT} {} has {has}.", at_first(&name)));
        } else if place.material.is_empty() {
            word(Weight::Ask, format!("The printer does not know what is in {name}. The plate wants {}.", want.material));
        } else if sort(&place.material) != sort(&want.material) {
            word(Weight::Ask, format!("{} has {}, the plate wants {}.", at_first(&name), place.material, want.material));
        }
        // the holder alone, or the boxes alone: some printers cannot change between them
        if place.outside && !place.beside && (0..wants.len()).any(|k| used(k) && at(k).is_some_and(|o| !places[o].outside)) {
            word(Weight::Stop, format!("{} cannot be used together with the other slots in one print.", at_first(&name)));
        }
        // several filaments may come from one slot, and all of them use it up
        let sharing: Vec<usize> = (0..wants.len()).filter(|k| used(*k) && at(*k) == Some(j)).collect();
        let need: f64 = sharing.iter().map(|k| wants[*k].grams.max(0.0)).sum();
        let first = sharing.first() == Some(&i);
        if let Some(left) = place.grams.filter(|left| need > 0.0 && *left < need && first) {
            let others: Vec<String> = places
                .iter()
                .enumerate()
                .filter(|(k, p)| *k != j && !p.outside && same(p) && p.filled != Some(false))
                .filter(|(_, p)| p.color.as_deref().zip(place.color.as_deref()).is_some_and(|(a, b)| alike(a, b)))
                .map(|(_, p)| called(&p.label, p.outside))
                .collect();
            let more = match (others.first(), refill) {
                (Some(o), Refill::On) => format!(" The printer then goes on with {o}, which has the same."),
                (Some(o), Refill::Off) => format!(" {} has the same: switch on refilling, and the printer goes on with it.", at_first(o)),
                (Some(o), Refill::Unknown) => format!(" {} has the same.", at_first(o)),
                (None, _) => String::new(),
            };
            word(Weight::Care, format!("{} may run out: {} needed, about {} left.{more}", at_first(&name), grams(need), grams(left)));
        }
        if sharing.len() > 1 && first {
            let numbers: Vec<_> = sharing.iter().map(|k| (k + 1).to_string()).collect();
            let (last, before) = numbers.split_last().expect("more than one");
            word(
                Weight::Note,
                format!("Filaments {} and {last} both come from {name}.", before.join(", "))
                    .replace("both", if sharing.len() > 2 { "all" } else { "both" }),
            );
        }
        if place.filled != Some(false) && place.color.as_deref().is_some_and(|c| !alike(c, &want.color)) {
            word(Weight::Note, format!("{} has another color than the plate.", at_first(&name)));
        }
        say.sort_by_key(|w| std::cmp::Reverse(w.weight));
        out.push(say);
    }
    out
}

/// What keeps the print from starting: `Stop` for good, `Ask` until the person has said yes.
pub fn heaviest(words: &[Vec<Word>]) -> Option<Weight> {
    words.iter().flatten().map(|w| w.weight).max()
}

/// What was taken over from the printer once is only a snapshot. Says what hangs there now instead, slot by slot.
pub fn changed(before: &[Place], now: &[Place]) -> Vec<String> {
    let mut out = Vec::new();
    for old in before {
        let name = at_first(&called(&old.label, old.outside));
        let Some(new) = now.iter().find(|p| p.id == old.id) else {
            out.push(format!("{name} is not there any more."));
            continue;
        };
        if new.filled == Some(false) {
            if old.filled != Some(false) {
                out.push(format!("{name} is empty now."));
            }
        } else if new.material.is_empty() {
            // the printer says nothing about it, so nothing is claimed
        } else if old.filled == Some(false) || old.material.is_empty() {
            out.push(format!("{name} has {} now.", new.material));
        } else if sort(&old.material) != sort(&new.material) {
            out.push(format!("{name} had {}, now it has {}.", old.material, new.material));
        } else if old.color.as_deref().zip(new.color.as_deref()).is_some_and(|(a, b)| distance(a, b).is_some_and(|d| d > 0)) {
            out.push(format!("{name} has another color now."));
        }
    }
    for new in now.iter().filter(|p| p.filled == Some(true) && !before.iter().any(|o| o.id == p.id)) {
        out.push(format!(
            "{} is new, with {}.",
            at_first(&called(&new.label, new.outside)),
            if new.material.is_empty() { "an unknown filament" } else { &new.material }
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn want(material: &str, color: &str, grams: f64) -> Want {
        Want { material: material.into(), color: color.into(), grams, used: true }
    }

    fn place(label: &str, material: &str, color: &str, grams: Option<f64>) -> Place {
        Place {
            id: label.into(),
            label: label.into(),
            material: material.into(),
            color: (!color.is_empty()).then(|| color.into()),
            grams,
            filled: Some(!material.is_empty()),
            outside: label.starts_with("Spool"),
            beside: false,
        }
    }

    fn one(want: Want, places: &[Place], j: Option<usize>, refill: Refill) -> String {
        let words = check(&[want], places, &[j], refill);
        words[0].iter().map(|w| format!("{}: {}", w.weight.name(), w.text)).collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn what_is_wrong_in_words() {
        let places = [
            place("1A", "PLA", "#FF0000", Some(500.0)),
            place("1B", "PETG", "#FF0000", None),
            place("1C", "Hyper PLA", "#112233", Some(25.0)),
            place("1D", "PLA+", "#122333", None),
            place("2A", "", "", None),
            Place { filled: None, ..place("2B", "", "", None) },
        ];
        let red = || want("PLA", "#FA0505", 40.0);
        let blue = || want("PLA", "#112233", 40.0);
        assert_eq!(one(red(), &places, Some(0), Refill::On), "", "all is well, nothing is said");
        assert_eq!(one(red(), &places, Some(1), Refill::On), "ask: Slot 1B has PETG, the plate wants PLA.");
        assert_eq!(one(red(), &places, Some(4), Refill::On), "stop: Slot 2A is empty.");
        assert_eq!(one(red(), &places, Some(5), Refill::On), "ask: The printer does not know what is in slot 2B. The plate wants PLA.");
        assert_eq!(one(red(), &places, None, Refill::On), "stop: Choose a slot.");
        assert_eq!(
            one(want("ABS", "#FF0000", 1.0), &places, None, Refill::On),
            "stop: No slot has ABS. Put some in, or choose another slot."
        );
        assert_eq!(one(red(), &places, Some(99), Refill::On), "stop: Choose a slot.", "a slot that is gone");
        let run_out = "care: Slot 1C may run out: 40 g needed, about 25 g left.";
        assert_eq!(
            one(blue(), &places, Some(2), Refill::On),
            format!("{run_out} The printer then goes on with slot 1D, which has the same.")
        );
        assert_eq!(
            one(blue(), &places, Some(2), Refill::Off),
            format!("{run_out} Slot 1D has the same: switch on refilling, and the printer goes on with it.")
        );
        assert_eq!(one(blue(), &places, Some(2), Refill::Unknown), format!("{run_out} Slot 1D has the same."));
        assert_eq!(one(blue(), &places[..3], Some(2), Refill::On), run_out);
        assert_eq!(one(want("PLA", "#112233", 0.0), &places, Some(2), Refill::On), "", "a weight nobody knows is no reason to warn");
        assert_eq!(
            one(red(), &places, Some(2), Refill::Unknown),
            format!("{run_out} Slot 1D has the same. | note: Slot 1C has another color than the plate.")
        );
        // a print file from elsewhere: whoever has chosen the slot knows it
        let silent = "The print file doesn't say which filament it was made for.";
        assert_eq!(one(want("", "", 1.0), &places, None, Refill::On), format!("stop: {silent} Choose its slot."));
        assert_eq!(one(want("", "", 1.0), &places, Some(1), Refill::On), format!("care: {silent} Slot 1B has PETG."));
        assert_eq!(one(want("", "", 1.0), &places, Some(5), Refill::On), format!("care: {silent} Slot 2B has an unknown filament."));
        assert_eq!(one(want("", "", 1.0), &places, Some(4), Refill::On), "stop: Slot 2A is empty.");
        let outside = [place("Spool holder", "PETG", "", None)];
        assert_eq!(one(red(), &outside, Some(0), Refill::On), "ask: The spool holder has PETG, the plate wants PLA.");
    }

    #[test]
    fn several_from_one_slot() {
        let places = [place("A1", "PLA", "#FF0000", Some(50.0)), place("A2", "PLA", "#00FF00", None)];
        let wants = [want("PLA", "#FF0000", 30.0), want("PLA", "#FF0000", 30.0), Want::default(), want("PLA", "#00FF00", 5.0)];
        let words = check(&wants, &places, &[Some(0), Some(0), None, Some(1)], Refill::Off);
        let texts: Vec<Vec<_>> = words.iter().map(|w| w.iter().map(|w| w.text.as_str()).collect()).collect();
        assert_eq!(texts[0], ["Slot A1 may run out: 60 g needed, about 50 g left.", "Filaments 1 and 2 both come from slot A1."]);
        assert!(texts[1].is_empty() && texts[2].is_empty() && texts[3].is_empty(), "said once: {texts:?}");
        assert_eq!(heaviest(&words), Some(Weight::Care));
        let words = check(&wants, &places, &[Some(0), Some(0), None, Some(0)], Refill::Off);
        assert!(words[0].iter().any(|w| w.text == "Filaments 1, 2 and 4 all come from slot A1."), "{words:?}");
        // fewer choices than filaments: the rest has none
        assert_eq!(heaviest(&check(&wants, &places, &[], Refill::On)), Some(Weight::Stop));
        assert_eq!(heaviest(&check(&[], &places, &[], Refill::On)), None);
    }

    #[test]
    fn the_spool_holder_beside_the_boxes() {
        let mut places = [place("A1", "PLA", "#FF0000", None), place("Spool holder", "PLA", "#00FF00", None)];
        let wants = [want("PLA", "#FF0000", 0.0), want("PLA", "#00FF00", 0.0)];
        let say = |places: &[Place], chosen: [usize; 2]| {
            check(&wants, places, &chosen.map(Some), Refill::Unknown)
                .into_iter()
                .flatten()
                .filter(|w| w.weight == Weight::Stop)
                .map(|w| w.text)
                .collect::<Vec<_>>()
        };
        assert_eq!(say(&places, [0, 1]), ["The spool holder cannot be used together with the other slots in one print."]);
        assert!(say(&places, [1, 1]).is_empty() && say(&places, [0, 0]).is_empty());
        places[1].beside = true;
        assert!(say(&places, [0, 1]).is_empty());
    }

    #[test]
    fn a_snapshot_gets_old() {
        let before = [
            place("1A", "PLA", "#FF0000", None),
            place("1B", "PETG", "#00FF00", None),
            place("1C", "", "", None),
            place("1D", "PLA", "#FFFFFF", None),
        ];
        assert!(changed(&before, &before).is_empty());
        let now = [
            place("1A", "Hyper PLA", "#FF0001", None),
            place("1B", "ABS", "#00FF00", None),
            place("1C", "TPU", "#000000", None),
            place("2A", "PLA", "#000000", None),
        ];
        assert_eq!(
            changed(&before, &now),
            [
                "Slot 1A has another color now.",
                "Slot 1B had PETG, now it has ABS.",
                "Slot 1C has TPU now.",
                "Slot 1D is not there any more.",
                "Slot 2A is new, with PLA."
            ]
        );
        let empty = [place("1A", "", "", None), Place { filled: None, ..place("1B", "", "", None) }];
        assert_eq!(changed(&before[..2], &empty), ["Slot 1A is empty now."], "nothing is claimed about a slot that says nothing");
    }

    #[test]
    fn names_of_slots() {
        for (label, name) in [
            ("A1", "slot A1"),
            ("Spool holder", "the spool holder"),
            ("Spool holder, left", "the spool holder on the left"),
            ("Tool 3", "tool 3"),
            ("Gate 0", "gate 0"),
            ("5", "slot 5"),
        ] {
            assert_eq!(called(label, false), name);
        }
        assert_eq!(called("", true), "the spool holder");
        assert_eq!((grams(39.2), grams(3.21), grams(0.0)), ("40 g".into(), "3.3 g".into(), "0 g".into()));
    }
}
