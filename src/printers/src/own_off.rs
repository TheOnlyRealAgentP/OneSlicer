//! Does a printer switch its heat off by itself when nobody uses it, and after how long? That is the real safety: it holds when the phone sleeps and
//! when the network is gone. `Some(0)`: it does not. `None`: it does not say.
//!
//! Klipper has `[idle_timeout]`: ten minutes unless its owner or the maker has changed that, and a piece of G-code of which nobody knows that it
//! switches anything off. Read in `klippy/extras/idle_timeout.py`. Creality's own settings for K1, K2 and Hi have 99999999 seconds there
//! (github.com/CrealityOfficial, `printer.cfg`), and so had a real K2 Plus.

use crate::json::Look;
use serde_json::Value;

/// Longer than a day is as good as never.
const MOST: f64 = 24.0 * 3600.0;

/// Seconds, as a printer tells them.
pub fn limit(seconds: f64) -> Option<u64> {
    (seconds.is_finite() && seconds >= 0.0).then_some(if seconds > MOST { 0 } else { seconds.ceil() as u64 })
}

/// `now`: the limit that counts at the moment, which only newer versions tell. `settings`: `configfile.settings.idle_timeout`.
pub fn klipper(now: Option<f64>, settings: &Value) -> Option<u64> {
    let seconds = now.or_else(|| settings.num("timeout"))?;
    match cools(settings.raw("gcode")?) {
        Some(true) => limit(seconds),
        Some(false) => Some(0),
        None => None,
    }
}

/// Does this G-code switch off every heater? `None`: there are words in it that nobody knows here.
fn cools(gcode: &str) -> Option<bool> {
    const HARMLESS: [&str; 16] = [
        "M84", "M18", "M107", "M106", "M117", "M118", "G90", "G91", "G92", "M400", "RESPOND", "SET_LED", "SET_PIN", "SET_FAN_SPEED", "BED_MESH_CLEAR",
        "SET_STEPPER_ENABLE",
    ];
    let (mut nozzle, mut bed, mut odd) = (false, false, false);
    for line in gcode.lines() {
        let line = line.split(';').next().unwrap_or_default().trim().to_uppercase();
        let Some(word) = line.split_ascii_whitespace().next().filter(|w| !w.starts_with("{%") && !w.starts_with("{#") && !w.starts_with('#')) else {
            continue;
        };
        let off = || line.split_ascii_whitespace().skip(1).find_map(|w| w.strip_prefix('S')).is_none_or(|s| s.parse::<f64>() == Ok(0.0));
        match word {
            "TURN_OFF_HEATERS" => (nozzle, bed) = (true, true),
            "M104" if off() => nozzle = true,
            "M140" if off() => bed = true,
            _ => odd |= !HARMLESS.contains(&word),
        }
    }
    if nozzle && bed { Some(true) } else if odd { None } else { Some(false) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// What a real K2 Plus and a Klipper without a setting of its own have there.
    const USUAL: &str = "\n{% if 'heaters' in printer %}\n   TURN_OFF_HEATERS\n{% endif %}\nM84\n";

    #[test]
    fn klipper_says_it() {
        let of = |now: Option<f64>, timeout: f64, gcode: &str| klipper(now, &json!({"timeout": timeout, "gcode": gcode}));
        assert_eq!(of(None, 600.0, USUAL), Some(600));
        assert_eq!(of(None, 99_999_999.0, USUAL), Some(0), "a K2 Plus: never");
        // somebody has changed it since it started
        assert_eq!(of(Some(1800.0), 600.0, USUAL), Some(1800));
        assert_eq!(of(None, 600.0, "M84"), Some(0), "only the motors");
        assert_eq!(of(None, 600.0, "M104 S0\nM140 S0 ; the plate\nM84"), Some(600));
        assert_eq!(of(None, 600.0, "M104 S0\nM84"), Some(0), "the plate stays hot");
        assert_eq!(of(None, 600.0, "M104 S150\nM140 S0"), None);
        assert_eq!(of(None, 600.0, "_MY_END"), None);
        assert_eq!(of(None, 600.0, "TURN_OFF_HEATERS\n_MY_LIGHT"), Some(600));
        assert_eq!((klipper(Some(600.0), &Value::Null), klipper(None, &json!({"gcode": USUAL}))), (None, None));
        assert_eq!((limit(f64::NAN), limit(-1.0), limit(0.4)), (None, None, Some(1)));
    }
}
