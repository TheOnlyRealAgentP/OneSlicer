//! Proposes which slot each filament of a print should come from. A person sees and can change it before the start.

use crate::model::{Filament, Filled, Slot};

/// `PLA`, `pla+`, `Hyper PLA` and `Generic PLA` are the same sort; `PLA-CF` is another one.
fn sort(material: &str) -> String {
    let upper = material.to_uppercase();
    let word = upper.split_whitespace().last().unwrap_or_default();
    word.trim_end_matches('+').to_owned()
}

/// How different two colors look, 0 for the same. Weighted like the eye sees them.
fn distance(a: &str, b: &str) -> Option<i64> {
    let parts = |text: &str| {
        let number = i64::from_str_radix(text.strip_prefix('#')?.get(..6)?, 16).ok()?;
        Some((number >> 16, number >> 8 & 255, number & 255))
    };
    let ((r1, g1, b1), (r2, g2, b2)) = (parts(a)?, parts(b)?);
    let mean = (r1 + r2) / 2;
    let square = |x: i64| x * x;
    Some(((512 + mean) * square(r1 - r2) >> 8) + 4 * square(g1 - g2) + ((767 - mean) * square(b1 - b2) >> 8))
}

/// One slot id for each filament that is `used`. `None`: not used, or nothing fits.
///
/// Only filled slots with the same material count, the nearest color wins, and no slot is given out twice. The best pair
/// of all goes first, so that a poor match never takes the slot of a perfect one.
pub fn propose(filaments: &[(Filament, bool)], slots: &[Slot]) -> Vec<Option<String>> {
    let mut out = vec![None; filaments.len()];
    let used = filaments.iter().filter(|(_, used)| *used).count();
    let mut pairs = Vec::new();
    for (i, (filament, _)) in filaments.iter().enumerate().filter(|(_, (_, used))| *used) {
        for (j, slot) in slots.iter().enumerate() {
            // the spool holder can only feed a print with one filament
            let fits = slot.filled == Filled::Loaded && sort(&slot.material) == sort(&filament.material) && (!slot.external || used == 1);
            if fits {
                let color = slot.colors.first().and_then(|c| distance(c, &filament.color)).unwrap_or(i64::MAX / 2);
                pairs.push((color, slot.external, i, j));
            }
        }
    }
    pairs.sort();
    let mut taken = vec![false; slots.len()];
    for (_, _, i, j) in pairs {
        if out[i].is_none() && !taken[j] {
            taken[j] = true;
            out[i] = Some(slots[j].id.clone());
        }
    }
    out
}

/// A filament the slicer knows: its name and its material.
pub struct Known {
    pub name: String,
    pub material: String,
}

/// The one of `known` that is loaded in `slot`: the same name if there is one, then the plain one of the material, then
/// any of the material. `None` if nothing of this material is known.
pub fn preset<'a>(slot: &Slot, known: &'a [Known]) -> Option<&'a Known> {
    // "Hyper PLA @Creality K2 Plus" is "HYPER PLA"
    let plain = |name: &str| name.split('@').next().unwrap_or_default().trim().to_uppercase();
    let wanted = plain(&slot.name);
    let score = |k: &Known| {
        let name = plain(&k.name);
        if !wanted.is_empty() && name == wanted {
            3
        } else if !wanted.is_empty() && name.ends_with(&format!(" {wanted}")) {
            2
        } else {
            i32::from(name == format!("GENERIC {}", sort(&k.material)) || name.ends_with(&format!(" GENERIC {}", sort(&k.material))))
        }
    };
    let same = known.iter().filter(|k| !slot.material.is_empty() && sort(&k.material) == sort(&slot.material));
    // the first of the best
    same.fold(None, |best: Option<(i32, &Known)>, k| if best.is_none_or(|(s, _)| score(k) > s) { Some((score(k), k)) } else { best })
        .map(|(_, k)| k)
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
