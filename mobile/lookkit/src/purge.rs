//! "Clean or Thrifty": one factor for all flushing volumes, and what each choice throws away. Where the print file counts
//! the purged volume of each filament, that is taken and grows and shrinks with the factor. Printers that purge in the
//! prime tower are summed from the color changes and the table of flushing volumes (within 2 % of a real slice). The
//! first kind has fixed amounts in the printer's own color change, so only the choice sliced with is exact there.
use serde_json::{Value, json};

pub const CLEAN: f64 = 1.0;
/// The engine's own starting value of `flush_multiplier`, so a new project is "Thrifty" and nothing changes by itself.
pub const THRIFTY: f64 = 0.3;

/// Purging is slower than a filament's highest flow says: the pulses, the wipes and the tower's own speed. Measured with
/// this engine on two colors: 7.9 mm³/s with a Bambu A1's color change, 6.5 mm³/s in the prime tower of a K2 Plus.
const PURGE_FLOW: f64 = 7.0;

/// Which of the two a factor is, "own" for one set by hand.
pub fn name(multiplier: f64) -> &'static str {
    if (multiplier - CLEAN).abs() < 0.005 {
        "clean"
    } else if (multiplier - THRIFTY).abs() < 0.005 {
        "thrifty"
    } else {
        "own"
    }
}

/// Grams and minutes of purging with the factor `to`, from what was purged with the factor `from`. Purged plastic leaves
/// the nozzle no faster than `PURGE_FLOW`; for a filament without a highest flow no time is counted.
fn cost(flush: &[f64], density: &[f64], speed: &[f64], from: f64, to: f64) -> (f64, f64) {
    let scale = if from > 0.0 { to / from } else { 0.0 };
    let mut grams = 0.0;
    let mut seconds = 0.0;
    for (i, mm3) in flush.iter().enumerate() {
        let mm3 = mm3.max(0.0) * scale;
        grams += mm3 * density.get(i).copied().unwrap_or(0.0).max(0.0) / 1000.0;
        if let Some(v) = speed.get(i).filter(|v| **v > 0.0) {
            seconds += mm3 / v.min(PURGE_FLOW);
        }
    }
    (grams, seconds / 60.0)
}

/// What each filament purges in the prime tower with the factor `to`: for every change from one to another, the table's
/// volume times the factor, at least what the filament always purges there. `pairs` are [from, to, how often]; the table
/// has one row for each filament it comes from.
fn tower(q: &Value, filaments: usize, to: f64) -> Vec<f64> {
    let mut flush = vec![0.0; filaments];
    for pair in q["pairs"].as_array().into_iter().flatten() {
        let at = |i: usize| pair[i].as_u64().unwrap_or(u64::MAX) as usize;
        let (from, into) = (at(0), at(1));
        if from < filaments && into < filaments {
            let table = q["table"][from * filaments + into].as_f64().unwrap_or(0.0);
            let least = q["least"][into].as_f64().unwrap_or(0.0);
            flush[into] += (table * to).max(least) * pair[2].as_f64().unwrap_or(0.0);
        }
    }
    flush
}

pub fn ask(q: &Value) -> Value {
    let list = |k: &str| q[k].as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect::<Vec<_>>()).unwrap_or_default();
    let multiplier = q["multiplier"].as_f64().unwrap_or(CLEAN);
    let mut r = json!({"now": name(multiplier), "multiplier": multiplier, "clean_multiplier": CLEAN, "thrifty_multiplier": THRIFTY});
    let (flush, made_with) = (list("flush"), q["made_with"].as_f64().unwrap_or(CLEAN));
    let changes = q["changes"].as_u64().unwrap_or(0);
    if !q["sliced"].as_bool().unwrap_or(false) {
        return r;
    }
    let in_tower = q["pairs"].as_array().is_some_and(|p| !p.is_empty());
    // nothing to count with a factor of 0; colors change and nothing is purged by the print file: the printer decides
    if made_with <= 0.0 || (!in_tower && flush.iter().all(|v| *v <= 0.0)) {
        r["not_set_here"] = json!(changes > 0 && made_with > 0.0);
        return r;
    }
    let (density, speed) = (list("density"), list("speed"));
    for (key, to) in [("clean", CLEAN), ("thrifty", THRIFTY)] {
        let (grams, minutes) = if in_tower { cost(&tower(q, flush.len(), to), &density, &speed, 1.0, 1.0) } else { cost(&flush, &density, &speed, made_with, to) };
        r[key] = json!({"grams": grams, "minutes": minutes, "estimate": !in_tower && (to - made_with).abs() >= 0.005});
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(made_with: f64) -> Value {
        json!({"sliced": true, "made_with": made_with, "multiplier": made_with, "flush": [1000.0, 500.0], "density": [1.24, 1.0], "speed": [10.0, 5.0]})
    }

    #[test]
    fn thrifty_throws_less_away_whichever_was_sliced() {
        for made_with in [CLEAN, THRIFTY, 2.0] {
            let r = ask(&q(made_with));
            let clean = 1.74 / made_with;
            assert!((r["clean"]["grams"].as_f64().unwrap() - clean).abs() < 1e-9);
            assert!((r["thrifty"]["grams"].as_f64().unwrap() - clean * THRIFTY).abs() < 1e-9);
            assert!((r["clean"]["minutes"].as_f64().unwrap() - (1000.0 / 7.0 + 500.0 / 5.0) / 60.0 / made_with).abs() < 1e-9);
        }
    }

    #[test]
    fn nothing_to_count() {
        for bad in [json!({}), json!({"sliced": false, "flush": [1.0]}), q(0.0), json!({"sliced": true, "flush": [0.0, 0.0]})] {
            assert!(ask(&bad).get("clean").is_none(), "{bad}");
        }
        assert_eq!(ask(&json!({"multiplier": 0.8}))["now"], "own");
        assert_eq!(ask(&json!({"multiplier": 0.3}))["now"], "thrifty");
        assert_eq!(ask(&q(CLEAN))["clean"]["estimate"], false);
        assert_eq!(ask(&q(CLEAN))["thrifty"]["estimate"], true);
    }

    #[test]
    fn the_tower_is_summed_from_the_changes() {
        // two filaments, 10 changes each way; black to white takes 500, white to black 50 but at least 80
        let q = json!({"sliced": true, "made_with": 1.0, "changes": 20, "flush": [0, 0], "density": [1.0, 1.0], "speed": [10.0, 10.0],
            "pairs": [[0, 1, 10], [1, 0, 10], [7, 0, 3]], "table": [0, 500, 50, 0], "least": [80, 0]});
        let r = ask(&q);
        assert!((r["clean"]["grams"].as_f64().unwrap() - 5.8).abs() < 1e-9);
        assert!((r["thrifty"]["grams"].as_f64().unwrap() - 2.3).abs() < 1e-9);
    }

    #[test]
    fn a_printer_that_decides_itself_is_said() {
        let r = ask(&json!({"sliced": true, "made_with": 1.0, "changes": 125, "flush": [0, 0]}));
        assert_eq!(r["not_set_here"], true);
        assert!(r.get("clean").is_none());
    }

    #[test]
    fn short_lists_do_not_panic() {
        let r = ask(&json!({"sliced": true, "flush": [100.0, 100.0, 100.0], "density": [1.0], "speed": [0.0]}));
        assert!((r["clean"]["grams"].as_f64().unwrap() - 0.1).abs() < 1e-9);
        assert_eq!(r["clean"]["minutes"], 0.0);
    }
}
