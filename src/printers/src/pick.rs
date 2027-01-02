//! Which slot suits which filament. One rule for the app, the print station and the web page: the crate `station` takes in
//! this very file, because a page cannot take in all of this crate. So nothing here needs anything else of it.

/// `PLA`, `pla+`, `Hyper PLA` and `Generic PLA` are the same sort; `PLA-CF` is another one.
pub fn sort(material: &str) -> String {
    let upper = material.to_uppercase();
    let word = upper.split_whitespace().last().unwrap_or_default();
    word.trim_end_matches('+').to_owned()
}

/// How different two colors look, 0 for the same. Weighted like the eye sees them.
pub fn distance(a: &str, b: &str) -> Option<i64> {
    let parts = |text: &str| {
        let number = i64::from_str_radix(text.strip_prefix('#')?.get(..6)?, 16).ok()?;
        Some((number >> 16, number >> 8 & 255, number & 255))
    };
    let ((r1, g1, b1), (r2, g2, b2)) = (parts(a)?, parts(b)?);
    let mean = (r1 + r2) / 2;
    let square = |x: i64| x * x;
    Some(((512 + mean) * square(r1 - r2) >> 8) + 4 * square(g1 - g2) + ((767 - mean) * square(b1 - b2) >> 8))
}

pub struct Wanted<'a> {
    pub material: &'a str,
    pub color: &'a str,
    pub used: bool,
}

pub struct Offer<'a> {
    pub material: &'a str,
    pub color: Option<&'a str>,
    pub loaded: bool,
    /// the spool holder of a printer that cannot use it together with its boxes
    pub external: bool,
}

/// The place of one offer for each filament that is `used`. `None`: not used, or nothing fits.
///
/// Only filled slots with the same material count, the nearest color wins, and no slot is given out twice. The best pair
/// of all goes first, so that a poor match never takes the slot of a perfect one.
pub fn pick(wanted: &[Wanted], offers: &[Offer]) -> Vec<Option<usize>> {
    let mut out = vec![None; wanted.len()];
    let used = wanted.iter().filter(|w| w.used).count();
    let mut pairs = Vec::new();
    for (i, w) in wanted.iter().enumerate().filter(|(_, w)| w.used) {
        for (j, o) in offers.iter().enumerate() {
            // such a spool holder can only feed a print with one filament
            if o.loaded && sort(o.material) == sort(w.material) && (!o.external || used == 1) {
                pairs.push((o.color.and_then(|c| distance(c, w.color)).unwrap_or(i64::MAX / 2), o.external, i, j));
            }
        }
    }
    pairs.sort();
    let mut taken = vec![false; offers.len()];
    for (_, _, i, j) in pairs {
        if out[i].is_none() && !taken[j] {
            taken[j] = true;
            out[i] = Some(j);
        }
    }
    out
}

/// How well a setting fits the name of what is in a slot: 3 the same name, 2 with the brand before it, 1 the plain one of the material,
/// 0 only the material. `None`: another material.
fn fits(material: &str, name: &str, setting: &(&str, &str)) -> Option<i32> {
    if material.is_empty() || sort(setting.1) != sort(material) {
        return None;
    }
    // "Hyper PLA @Creality K2 Plus" is "HYPER PLA"
    let plain = |name: &str| name.split('@').next().unwrap_or_default().trim().to_uppercase();
    let (wanted, own) = (plain(name), plain(setting.0));
    Some(if !wanted.is_empty() && own == wanted {
        3
    } else if !wanted.is_empty() && own.ends_with(&format!(" {wanted}")) {
        2
    } else {
        let sort = sort(setting.1);
        i32::from(own == format!("GENERIC {sort}") || own.ends_with(&format!(" GENERIC {sort}")))
    })
}

/// The first of the best, and how well it fits.
fn best(material: &str, name: &str, known: &[(&str, &str)]) -> Option<(i32, usize)> {
    let mut best: Option<(i32, usize)> = None;
    for (i, k) in known.iter().enumerate() {
        if let Some(score) = fits(material, name, k).filter(|score| best.is_none_or(|(s, _)| *score > s)) {
            best = Some((score, i));
        }
    }
    best
}

/// The filament setting for what is in a slot: the same name if there is one, then the plain one of the material, then any
/// of the material. `known`: name and material of each setting. `None` if nothing of this material is known.
pub fn preset(material: &str, name: &str, known: &[(&str, &str)]) -> Option<usize> {
    best(material, name, known).map(|(_, i)| i)
}

/// The same when there are more settings that the person has not switched on (`off`). One of those is taken if it is called like
/// what is in the slot and none of `on` is, or if there is nothing else of this material. `Err`: the place in `off`.
pub fn preset_of_all(material: &str, name: &str, on: &[(&str, &str)], off: &[(&str, &str)]) -> Option<Result<usize, usize>> {
    match (best(material, name, on), best(material, name, off)) {
        (Some((score, i)), _) if score >= 2 => Some(Ok(i)),
        (_, Some((score, i))) if score >= 2 => Some(Err(i)),
        (Some((_, i)), _) => Some(Ok(i)),
        (None, other) => other.map(|(_, i)| Err(i)),
    }
}
