//! Drying filament in the unit it hangs in. One heater warms all spools of a unit, so the most sensitive one decides how warm it gets.
//!
//! The values are those of OrcaSlicer's filament profiles (`filament_dev_ams_drying_temperature` and `_time`, while nothing is printed;
//! `filament_dev_drying_softening_temperature`), read on 2027-01-01.

/// What a unit does to dry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub degrees: u16,
    pub hours: u8,
    /// So warm the spools may still be when it is done: above this the filament is soft.
    pub soft: u16,
    /// The material that decides; empty: one that nobody knows here, which is dried as gently as possible.
    pub for_the: String,
}

/// Material; degrees and hours in an AMS 2 Pro; the same in an AMS HT; where it gets soft.
const TABLE: &[(&str, (u16, u8), (u16, u8), u16)] = &[
    ("ABS", (65, 12), (80, 8), 80),
    ("ABS-GF", (65, 12), (80, 8), 80),
    ("ASA", (65, 12), (80, 8), 85),
    ("ASA-AERO", (65, 12), (80, 8), 85),
    ("ASA-CF", (65, 12), (80, 8), 85),
    ("BVOH", (60, 12), (60, 12), 50),
    ("EVA", (45, 12), (45, 12), 50),
    ("HIPS", (65, 12), (80, 12), 80),
    ("PA", (65, 12), (80, 12), 85),
    ("PA-CF", (65, 12), (85, 12), 150),
    ("PA-GF", (65, 12), (85, 12), 150),
    ("PA6-CF", (65, 12), (85, 12), 150),
    ("PC", (65, 12), (80, 8), 90),
    ("PCTG", (65, 12), (65, 12), 60),
    ("PE", (45, 12), (45, 12), 50),
    ("PE-CF", (45, 12), (45, 12), 50),
    ("PET-CF", (65, 12), (80, 12), 150),
    ("PETG", (65, 12), (65, 12), 60),
    ("PETG-CF", (65, 12), (65, 12), 60),
    ("PHA", (45, 12), (45, 12), 50),
    ("PLA", (45, 12), (45, 12), 50),
    ("PLA-AERO", (45, 12), (45, 12), 50),
    ("PLA-CF", (45, 12), (45, 12), 50),
    ("PP", (60, 12), (60, 12), 55),
    ("PP-CF", (60, 12), (60, 12), 55),
    ("PP-GF", (60, 12), (60, 12), 55),
    ("PPA-CF", (65, 12), (85, 12), 150),
    ("PPA-GF", (65, 12), (85, 12), 150),
    ("PPS", (65, 12), (80, 12), 85),
    ("PPS-CF", (65, 12), (85, 12), 150),
    ("PVA", (65, 12), (85, 18), 75),
    ("TPU", (65, 12), (75, 18), 50),
    ("TPU-AMS", (65, 12), (75, 18), 50),
];

/// How a unit of this `kind` dries what hangs in it. `None`: it can't dry, or nobody knows how.
pub fn plan<'a>(kind: &str, materials: impl Iterator<Item = &'a str>) -> Option<Plan> {
    let small = match kind {
        "ams_2_pro" => false,
        "ams_ht" => true,
        _ => return None,
    };
    let of = |material: &str| {
        let name = material.trim().to_uppercase();
        let row = TABLE.iter().find(|row| row.0 == name);
        let ((degrees, hours), soft) = row.map_or(((45, 12), 50), |row| (if small { row.2 } else { row.1 }, row.3));
        Plan { degrees, hours, soft, for_the: row.map(|row| row.0.to_owned()).unwrap_or_default() }
    };
    let all: Vec<Plan> = materials.map(of).collect();
    let gentle = all.iter().min_by_key(|p| (p.degrees, p.soft))?;
    Some(Plan { hours: all.iter().map(|p| p.hours).max()?, soft: all.iter().map(|p| p.soft).min()?, ..gentle.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_most_sensitive_one_decides() {
        let of = |kind: &str, all: &[&str]| plan(kind, all.iter().copied()).map(|p| (p.degrees, p.hours, p.soft, p.for_the));
        assert_eq!(of("ams_ht", &["PA-CF"]), Some((85, 12, 150, "PA-CF".into())));
        assert_eq!(of("ams_2_pro", &["PETG", "pla ", "ABS"]), Some((45, 12, 50, "PLA".into())));
        // TPU takes 65 degrees and is soft at 50: both are kept
        assert_eq!(of("ams_2_pro", &["TPU", "ABS"]).unwrap().2, 50);
        assert_eq!(of("ams_2_pro", &["ABS", "PLA Unobtainium"]), Some((45, 12, 50, String::new())));
        assert_eq!((of("ams_2_pro", &[]), of("ams", &["PLA"]), of("cfs", &["PLA"])), (None, None, None));
    }

    #[test]
    fn nothing_odd_in_the_table() {
        for (name, pro, ht, soft) in TABLE {
            assert!((40..=65).contains(&pro.0) && (40..=85).contains(&ht.0) && pro.0 <= ht.0 && (40..=150).contains(soft), "{name}");
            assert!((4..=24).contains(&pro.1) && (4..=24).contains(&ht.1));
        }
        assert!(TABLE.windows(2).all(|two| two[0].0 < two[1].0));
    }
}
