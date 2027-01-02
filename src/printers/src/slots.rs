//! Proposes which slot each filament of a print should come from. A person sees and can change it before the start.

use crate::model::{Filament, Filled, Slot};
use crate::pick::{Offer, Wanted, pick};

/// One slot id for each filament that is `used`, see [`pick`].
pub fn propose(filaments: &[(Filament, bool)], slots: &[Slot]) -> Vec<Option<String>> {
    let wanted: Vec<_> = filaments.iter().map(|(f, used)| Wanted { material: &f.material, color: &f.color, used: *used }).collect();
    fn offer(s: &Slot) -> Offer<'_> {
        Offer {
            material: &s.material,
            color: s.colors.first().map(String::as_str),
            loaded: s.filled == Filled::Loaded,
            external: s.external && !s.beside,
        }
    }
    let offers: Vec<_> = slots.iter().map(offer).collect();
    pick(&wanted, &offers).into_iter().map(|place| place.map(|j| slots[j].id.clone())).collect()
}

/// A filament the slicer knows: its name and its material.
pub struct Known {
    pub name: String,
    pub material: String,
}

/// The one of `known` that is loaded in `slot`: the same name if there is one, then the plain one of the material, then
/// any of the material. `None` if nothing of this material is known.
pub fn preset<'a>(slot: &Slot, known: &'a [Known]) -> Option<&'a Known> {
    of_all(slot, known, &[]).map(|(k, _)| k)
}

/// The same with settings that are not switched on; true if it is one of those. See [`crate::pick::preset_of_all`].
pub fn of_all<'a>(slot: &Slot, on: &'a [Known], off: &'a [Known]) -> Option<(&'a Known, bool)> {
    fn list(known: &[Known]) -> Vec<(&str, &str)> {
        known.iter().map(|k| (k.name.as_str(), k.material.as_str())).collect()
    }
    crate::pick::preset_of_all(&slot.material, &slot.name, &list(on), &list(off)).map(|i| match i {
        Ok(i) => (&on[i], false),
        Err(i) => (&off[i], true),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_for_what_is_loaded() {
        let known: Vec<_> = [
            ("CR-PLA @K2 Plus-all", "PLA"),
            ("Generic PLA @K2 Plus-all", "PLA"),
            ("Hyper PLA @K2 Plus-all", "PLA"),
            ("Hyper PLA-CF @K2 Plus-all", "PLA-CF"),
            ("CR-PETG @K2 Plus-all", "PETG"),
        ]
        .map(|(name, material)| Known { name: name.into(), material: material.into() })
        .into();
        let find = |material: &str, name: &str| {
            preset(&Slot { material: material.into(), name: name.into(), ..Slot::default() }, &known)
                .map(|k| k.name.split(" @").next().unwrap())
        };
        assert_eq!(find("PLA", "Hyper PLA"), Some("Hyper PLA"));
        assert_eq!(find("PLA", "Some other PLA"), Some("Generic PLA"));
        assert_eq!(find("PLA", ""), Some("Generic PLA"));
        assert_eq!(find("PLA-CF", ""), Some("Hyper PLA-CF"));
        assert_eq!(find("PETG", "Hyper PETG"), Some("CR-PETG"));
        assert_eq!(find("ABS", "Hyper ABS"), None);
        assert_eq!(find("", ""), None);
        // settings that are not switched on: by their name, or when there is nothing else of the material
        let off: Vec<_> =
            [("Panchroma PLA Matte @K2 Plus-all", "PLA"), ("Generic ABS @K2 Plus-all", "ABS"), ("HP-ABS @K2 Plus-all", "ABS")]
                .map(|(name, material)| Known { name: name.into(), material: material.into() })
                .into();
        let all = |material: &str, name: &str| {
            of_all(&Slot { material: material.into(), name: name.into(), ..Slot::default() }, &known, &off)
                .map(|(k, off)| (k.name.split(" @").next().unwrap(), off))
        };
        assert_eq!(all("PLA", "Panchroma PLA Matte"), Some(("Panchroma PLA Matte", true)));
        assert_eq!(all("PLA", "Hyper PLA"), Some(("Hyper PLA", false)));
        assert_eq!(all("PLA", "Some other PLA"), Some(("Generic PLA", false)));
        assert_eq!(all("ABS", ""), Some(("Generic ABS", true)));
        assert_eq!(all("PA", ""), None);
    }

    fn slot(id: &str, material: &str, color: &str) -> Slot {
        let filled = if material.is_empty() { Filled::Empty } else { Filled::Loaded };
        Slot { id: id.into(), material: material.into(), colors: vec![color.into()], filled, external: id == "ext", ..Slot::default() }
    }

    fn want(material: &str, color: &str) -> (Filament, bool) {
        (Filament { material: material.into(), color: color.into(), slot: None }, true)
    }

    fn ids(filaments: &[(Filament, bool)], slots: &[Slot]) -> Vec<String> {
        propose(filaments, slots).into_iter().map(|s| s.unwrap_or("-".into())).collect()
    }

    #[test]
    fn nearest_color_of_the_same_material() {
        let slots = [
            slot("ext", "PLA", "#FF0000"),
            slot("1A", "Hyper PLA", "#0000FF"),
            slot("1B", "PLA", "#EE1010"),
            slot("1C", "", "#000000"),
            slot("1D", "PETG", "#FF0000"),
        ];
        assert_eq!(ids(&[want("PLA", "#FF0000"), want("PLA", "#0000F0")], &slots), ["1B", "1A"]);
        // the perfect match keeps its slot although it comes second
        assert_eq!(ids(&[want("PLA", "#C01010"), want("pla+", "#EE1010")], &slots), ["1A", "1B"]);
        assert_eq!(ids(&[want("ABS", "#FF0000"), want("PLA-CF", "#FF0000")], &slots), ["-", "-"]);
        assert_eq!(ids(&[want("PLA", "#FF0000")], &slots), ["ext"]);
        let (filament, _) = want("PLA", "#FF0000");
        assert_eq!(ids(&[(filament, false), want("PETG", "")], &slots), ["-", "1D"]);
        assert_eq!(ids(&[want("PLA", "x"), want("PLA", "#0"), want("PLA", "")], &slots), ["1A", "1B", "-"]);
        assert!(propose(&[], &slots).is_empty());
    }
}
