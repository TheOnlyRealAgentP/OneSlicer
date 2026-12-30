//! The print doctor: "What went wrong?". For each fault of a print the likely causes in order, and for each the setting
//! changes it stands for, from the value now to a new one. The rules are the table below; the advice is our own, from
//! what is generally known about FFF printing and from what OrcaSlicer says about its settings.
//!
//! A new value never leaves what the filament and the printer allow (`bounds`). A cause whose setting is at its limit, or
//! that the printer does not have, is still named, without a change. Nothing is changed here: the screens do it on a tap.
use serde_json::{Map, Value, json};

/// Where a setting lives.
#[derive(Clone, Copy, PartialEq)]
enum Home {
    Print,
    Filament,
    Printer,
}

impl Home {
    fn name(self) -> &'static str {
        match self {
            Home::Print => "print",
            Home::Filament => "filament",
            Home::Printer => "printer",
        }
    }
}

#[derive(Clone, Copy)]
enum Op {
    /// by this much, up or down
    Add(f64),
    /// times this
    Times(f64),
    /// raised to at least this
    AtLeast(f64),
    /// switched on or set to this choice
    Set(&'static str),
}

struct Change {
    home: Home,
    /// the engine's key; `@bed` and `@bed_first` are the temperatures of the plate that is chosen
    key: &'static str,
    name: &'static str,
    unit: &'static str,
    op: Op,
}

struct Cause {
    title: &'static str,
    why: &'static str,
    changes: &'static [Change],
}

struct Fault {
    id: &'static str,
    name: &'static str,
    looks: &'static str,
    causes: &'static [Cause],
}

const fn print(key: &'static str, name: &'static str, unit: &'static str, op: Op) -> Change {
    Change { home: Home::Print, key, name, unit, op }
}
const fn filament(key: &'static str, name: &'static str, unit: &'static str, op: Op) -> Change {
    Change { home: Home::Filament, key, name, unit, op }
}

const WET: Cause = Cause { title: "The filament is damp", why: "Damp filament steams in the nozzle: threads, pops and a rough surface. Dry the spool, then try again.", changes: &[] };

const FAULTS: &[Fault] = &[
    Fault {
        id: "strings",
        name: "Strings",
        looks: "Fine threads between parts",
        causes: &[
            Cause { title: "The nozzle is too hot", why: "Hot plastic runs out while the head travels.", changes: &[filament("nozzle_temperature", "Nozzle temperature", "°C", Op::Add(-5.0))] },
            WET,
            Cause { title: "Too little is pulled back", why: "A longer pull-back (retraction) takes the pressure off before the head travels.", changes: &[filament("filament_retraction_length", "Retraction length", "mm", Op::Add(0.2))] },
            Cause { title: "The head travels across open space", why: "Routes that stay inside the part leave their threads where nobody sees them.", changes: &[print("reduce_crossing_wall", "Avoid crossing walls", "", Op::Set("1"))] },
        ],
    },
    Fault {
        id: "first_layer",
        name: "Loose first layer",
        looks: "Lines do not stick, the part comes off",
        causes: &[
            Cause { title: "The plate is not clean", why: "Grease from fingers is enough. Wash the plate with warm water and dish soap and do not touch the print area.", changes: &[] },
            Cause { title: "The nozzle is too far from the plate", why: "Level the bed again or lower the nozzle a little (Z offset) on the printer.", changes: &[] },
            Cause { title: "The first layer is printed too fast", why: "Slow lines have time to take hold.", changes: &[print("initial_layer_speed", "First layer speed", "mm/s", Op::Times(0.6)), print("initial_layer_infill_speed", "First layer infill speed", "mm/s", Op::Times(0.6))] },
            Cause { title: "The plate is too cold", why: "A warmer plate keeps the plastic soft enough to stick.", changes: &[filament("@bed_first", "Plate temperature, first layer", "°C", Op::Add(5.0))] },
            Cause { title: "The first layer is too cold", why: "Hotter plastic presses better into the surface.", changes: &[filament("nozzle_temperature_initial_layer", "Nozzle temperature, first layer", "°C", Op::Add(5.0))] },
            Cause { title: "The fan cools the first layers", why: "Air on the first layers pulls them off the plate.", changes: &[filament("close_fan_the_first_x_layers", "Layers without fan", "", Op::AtLeast(3.0))] },
        ],
    },
    Fault {
        id: "warping",
        name: "Warped corners",
        looks: "Corners lift off the plate",
        causes: &[
            Cause { title: "The corners have too little to hold on", why: "A brim is a flat rim around the part that holds the corners down.", changes: &[print("brim_type", "Brim", "", Op::Set("outer_only")), print("brim_width", "Brim width", "mm", Op::AtLeast(5.0))] },
            Cause { title: "The plate is too cold", why: "A warm plate lets the lower layers shrink less.", changes: &[filament("@bed", "Plate temperature", "°C", Op::Add(5.0)), filament("@bed_first", "Plate temperature, first layer", "°C", Op::Add(5.0))] },
            Cause { title: "The part cools too fast", why: "Each cold layer shrinks and pulls on the ones below.", changes: &[filament("fan_max_speed", "Fan, highest", "%", Op::Add(-20.0)), filament("fan_min_speed", "Fan, lowest", "%", Op::Add(-20.0))] },
            Cause { title: "Cold air reaches the printer", why: "Close doors and windows, or put a cover over an open printer (not for PLA, which likes air).", changes: &[] },
        ],
    },
    Fault {
        id: "weak",
        name: "Weak layers",
        looks: "The part breaks between layers",
        causes: &[
            Cause { title: "The nozzle is too cold", why: "Layers weld together only while the plastic is hot enough.", changes: &[filament("nozzle_temperature", "Nozzle temperature", "°C", Op::Add(5.0))] },
            Cause { title: "Too much cooling", why: "The fan freezes a layer before the next one can melt into it.", changes: &[filament("fan_max_speed", "Fan, highest", "%", Op::Add(-20.0)), filament("fan_min_speed", "Fan, lowest", "%", Op::Add(-20.0))] },
            Cause { title: "The layers are too thick", why: "Lower layers are pressed more firmly onto each other.", changes: &[print("layer_height", "Layer height", "mm", Op::Add(-0.04))] },
            Cause { title: "The walls are too thin for the load", why: "One more wall adds more strength than more infill.", changes: &[print("wall_loops", "Walls", "", Op::Add(1.0))] },
            WET,
        ],
    },
    Fault {
        id: "blobs",
        name: "Blobs and pimples",
        looks: "Bumps on the walls",
        causes: &[
            Cause { title: "The seam shows as a row of bumps", why: "Each layer starts and ends somewhere. At the back it is out of sight.", changes: &[print("seam_position", "Seam position", "", Op::Set("back"))] },
            Cause { title: "The nozzle is too hot", why: "Hot plastic oozes where the head stops.", changes: &[filament("nozzle_temperature", "Nozzle temperature", "°C", Op::Add(-5.0))] },
            Cause { title: "A little too much plastic comes out", why: "Extra plastic has to go somewhere.", changes: &[filament("filament_flow_ratio", "Flow ratio", "", Op::Add(-0.02))] },
            Cause { title: "The nozzle leaves a drop behind", why: "A short wipe at the end of each wall takes it along.", changes: &[print("wipe_on_loops", "Wipe at the end of walls", "", Op::Set("1"))] },
            WET,
        ],
    },
    Fault {
        id: "gaps",
        name: "Gaps on top",
        looks: "Holes or a rough top surface",
        causes: &[
            Cause { title: "Too few top layers", why: "The first layers over the infill sag. More layers close them.", changes: &[print("top_shell_layers", "Top layers", "", Op::Add(2.0))] },
            Cause { title: "The infill is too open to carry the top", why: "The top needs something to rest on.", changes: &[print("sparse_infill_density", "Infill density", "%", Op::AtLeast(15.0))] },
            Cause { title: "A little too little plastic comes out", why: "Lines that do not touch leave gaps.", changes: &[filament("filament_flow_ratio", "Flow ratio", "", Op::Add(0.02))] },
            Cause { title: "The nozzle cannot melt fast enough", why: "Asked for more plastic than it can melt, it leaves lines thin.", changes: &[filament("filament_max_volumetric_speed", "Highest flow", "mm³/s", Op::Times(0.8))] },
            Cause { title: "The top surface is printed too fast", why: "Slower lines settle flat.", changes: &[print("top_surface_speed", "Top surface speed", "mm/s", Op::Times(0.7))] },
        ],
    },
    Fault {
        id: "overhangs",
        name: "Rough overhangs",
        looks: "Drooping undersides",
        causes: &[
            Cause { title: "Overhangs are printed at full speed", why: "Slower lines over air get time to set.", changes: &[print("enable_overhang_speed", "Slow down for overhangs", "", Op::Set("1"))] },
            Cause { title: "Too little air on the overhangs", why: "Plastic over air must set at once.", changes: &[filament("overhang_fan_speed", "Fan for overhangs", "%", Op::AtLeast(100.0))] },
            Cause { title: "The layers are too thick", why: "Thinner layers reach less far over the one below.", changes: &[print("layer_height", "Layer height", "mm", Op::Add(-0.04))] },
            Cause { title: "The nozzle is too hot", why: "Cooler plastic sags less.", changes: &[filament("nozzle_temperature", "Nozzle temperature", "°C", Op::Add(-5.0))] },
            Cause { title: "Nothing holds what hangs in the air", why: "Very flat overhangs need supports.", changes: &[print("enable_support", "Supports", "", Op::Set("1"))] },
        ],
    },
    Fault {
        id: "shifted",
        name: "Shifted layers",
        looks: "The upper part is moved sideways",
        causes: &[
            Cause { title: "A belt or pulley is loose", why: "Push the head and the bed by hand with the power off: the belts should be tight and nothing should wobble.", changes: &[] },
            Cause { title: "The printer moves too sharply", why: "When the motors cannot follow, they skip steps.", changes: &[print("default_acceleration", "Acceleration", "mm/s²", Op::Times(0.6)), print("outer_wall_acceleration", "Outer wall acceleration", "mm/s²", Op::Times(0.6)), print("travel_acceleration", "Travel acceleration", "mm/s²", Op::Times(0.6))] },
            Cause { title: "Travel moves are too fast", why: "The fastest moves are the ones without printing.", changes: &[print("travel_speed", "Travel speed", "mm/s", Op::Times(0.7))] },
            Cause { title: "The head hits the part", why: "A curled edge can catch the nozzle. Lifting the head on travel moves passes over it.", changes: &[filament("filament_z_hop", "Lift on travel", "mm", Op::AtLeast(0.4))] },
        ],
    },
];

/// What a filament override takes from the printer when it is not set ("nil").
fn inherited(key: &str) -> Option<&'static str> {
    match key {
        "filament_retraction_length" => Some("retraction_length"),
        "filament_z_hop" => Some("z_hop"),
        _ => None,
    }
}

/// The values the screens have to read, by home.
fn keys() -> Value {
    let mut by: [Vec<&str>; 3] = Default::default();
    for change in FAULTS.iter().flat_map(|f| f.causes).flat_map(|c| c.changes) {
        let list = &mut by[change.home as usize];
        if !change.key.starts_with('@') && !list.contains(&change.key) {
            list.push(change.key);
        }
    }
    by[Home::Filament as usize].extend(["nozzle_temperature_range_low", "nozzle_temperature_range_high"]);
    by[Home::Printer as usize].extend(["retraction_length", "z_hop", "nozzle_diameter", "min_layer_height", "max_layer_height", "extruder_type"]);
    json!({"print": by[0], "filament": by[1], "printer": by[2]})
}

/// A number of the engine: "215", "50%", "0.98".
fn number(v: &Value) -> Option<f64> {
    v.as_str()?.trim().trim_end_matches('%').parse::<f64>().ok().filter(|n| n.is_finite())
}

/// The lowest and highest value a setting may get, or nothing when that cannot be known (then it is not changed).
fn bounds(key: &str, values: &Map<String, Value>) -> Option<(f64, f64)> {
    let of = |k: &str| values.get(k).and_then(number).filter(|n| *n > 0.0);
    let nozzle = of("nozzle_diameter").unwrap_or(0.4);
    Some(match key {
        // only within what the filament's maker says
        "nozzle_temperature" | "nozzle_temperature_initial_layer" => (of("nozzle_temperature_range_low")?, of("nozzle_temperature_range_high")?),
        "@bed" | "@bed_first" => (20.0, 110.0),
        "filament_retraction_length" => (0.0, if values.get("extruder_type").and_then(Value::as_str) == Some("Bowden") { 7.0 } else { 1.8 }),
        "filament_z_hop" => (0.0, 1.0),
        "initial_layer_speed" | "initial_layer_infill_speed" => (10.0, 300.0),
        "top_surface_speed" => (20.0, 1000.0),
        "travel_speed" => (80.0, 1000.0),
        "default_acceleration" | "outer_wall_acceleration" | "travel_acceleration" => (500.0, 100_000.0),
        "close_fan_the_first_x_layers" => (0.0, 10.0),
        "brim_width" => (0.0, 20.0),
        "fan_max_speed" | "fan_min_speed" | "overhang_fan_speed" => (0.0, 100.0),
        "layer_height" => {
            // the printer's limits; where it gives none, a fifth to four fifths of the nozzle
            let low = of("min_layer_height").unwrap_or(nozzle * 0.2);
            (low, of("max_layer_height").unwrap_or(nozzle * 0.8).max(low))
        }
        "wall_loops" => (1.0, 6.0),
        "top_shell_layers" => (0.0, 10.0),
        "sparse_infill_density" => (0.0, 100.0),
        "filament_flow_ratio" => (0.9, 1.1),
        "filament_max_volumetric_speed" => (2.0, 100.0),
        _ => return None,
    })
}

fn text(n: f64) -> String {
    let s = format!("{n:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The new value of one change, or nothing: the setting is not there, or it cannot go further in this direction.
fn apply(change: &Change, key: &str, values: &Map<String, Value>) -> Option<(String, String)> {
    let now = values.get(key)?.as_str()?;
    if let Op::Set(to) = change.op {
        return (now != to).then(|| (now.to_string(), to.to_string()));
    }
    // an override that is not set stands for the printer's value
    let shown = if now == "nil" { values.get(inherited(change.key)?)?.as_str()? } else { now };
    let value = number(&Value::from(shown))?;
    // a first layer speed or an acceleration given in percent of another one is left alone
    if shown.ends_with('%') && change.unit != "%" {
        return None;
    }
    // zero is "as usual" or "no limit" for speeds, accelerations and the highest flow, not a number to scale
    if matches!(change.op, Op::Times(_)) && value <= 0.0 {
        return None;
    }
    let (low, high) = bounds(change.key, values)?;
    let (wanted, up) = match change.op {
        Op::Add(d) => (value + d, d > 0.0),
        Op::Times(f) => (value * f, f > 1.0),
        Op::AtLeast(n) => (value.max(n), true),
        Op::Set(_) => return None,
    };
    let whole = !matches!(change.unit, "mm" | "" | "mm³/s") || matches!(change.key, "wall_loops" | "top_shell_layers" | "close_fan_the_first_x_layers");
    let mut to = wanted.clamp(low, high);
    if whole {
        to = if up { to.floor() } else { to.ceil() };
    }
    to = (to * 100.0).round() / 100.0;
    // never the wrong way: a value the user set beyond the limit stays
    let moved = if up { to > value + 1e-9 } else { to < value - 1e-9 };
    let mut new = text(to);
    if shown.ends_with('%') {
        new.push('%');
    }
    moved.then(|| (shown.to_string(), new))
}

/// `{}`: the faults and the keys to read. `{"fault": id, "values": {key: text}, "bed": key, "bed_first": key}`: its causes.
pub fn ask(q: &Value) -> Value {
    let Some(id) = q["fault"].as_str() else {
        return json!({"faults": FAULTS.iter().map(|f| json!({"id": f.id, "name": f.name, "looks": f.looks})).collect::<Vec<_>>(), "keys": keys()});
    };
    let Some(fault) = FAULTS.iter().find(|f| f.id == id) else { return json!({"error": "no such fault"}) };
    let empty = Map::new();
    let values = q["values"].as_object().unwrap_or(&empty);
    let causes: Vec<Value> = fault
        .causes
        .iter()
        .map(|c| {
            let changes: Vec<Value> = c
                .changes
                .iter()
                .filter_map(|ch| {
                    let key = match ch.key {
                        "@bed" => q["bed"].as_str()?,
                        "@bed_first" => q["bed_first"].as_str()?,
                        k => k,
                    };
                    // a plate temperature of 0 says that the filament is not for this plate
                    if ch.key.starts_with('@') && values.get(key).and_then(number).is_none_or(|n| n <= 0.0) {
                        return None;
                    }
                    let (from, to) = apply(ch, key, values)?;
                    let was = values.get(key)?.as_str()?;
                    Some(json!({"home": ch.home.name(), "key": key, "name": ch.name, "unit": ch.unit, "from": from, "to": to, "was": was}))
                })
                .collect();
            json!({"title": c.title, "why": c.why, "changes": changes, "advice": c.changes.is_empty()})
        })
        .collect();
    json!({"id": fault.id, "name": fault.name, "causes": causes})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(entries: &[(&str, &str)]) -> Value {
        Value::Object(entries.iter().map(|(k, v)| (k.to_string(), json!(v))).collect())
    }

    /// Every setting a rule may change, at a given place.
    fn sample(n: &str) -> Value {
        let mut m = Map::new();
        for f in FAULTS {
            for ch in f.causes.iter().flat_map(|c| c.changes) {
                let key = match ch.key {
                    "@bed" => "hot_plate_temp",
                    "@bed_first" => "hot_plate_temp_initial_layer",
                    k => k,
                };
                let v = match ch.op {
                    Op::Set(_) => "0".to_string(),
                    _ => n.to_string(),
                };
                m.insert(key.into(), json!(v));
            }
        }
        for (k, v) in [("nozzle_temperature_range_low", "190"), ("nozzle_temperature_range_high", "230"), ("nozzle_diameter", "0.4"), ("min_layer_height", "0.08"), ("max_layer_height", "0.28"), ("extruder_type", "Direct Drive")] {
            m.insert(k.into(), json!(v));
        }
        Value::Object(m)
    }

    fn causes(fault: &str, values: Value) -> Vec<Value> {
        ask(&json!({"fault": fault, "values": values, "bed": "hot_plate_temp", "bed_first": "hot_plate_temp_initial_layer"}))["causes"].as_array().unwrap().clone()
    }

    #[test]
    fn eight_faults_with_causes() {
        let r = ask(&json!({}));
        assert_eq!(r["faults"].as_array().unwrap().len(), 8);
        assert!(r["keys"]["filament"].as_array().unwrap().contains(&json!("nozzle_temperature_range_high")));
        assert!(!r["keys"].to_string().contains('@'));
        for f in FAULTS {
            assert!(f.causes.len() >= 3, "{}", f.id);
        }
    }

    /// Whatever the values are, a new one is inside its bounds, differs, and goes the way the rule says.
    #[test]
    fn never_out_of_bounds_or_the_wrong_way() {
        let mut changes = 0;
        for start in ["-5", "0", "0.001", "0.1", "0.2", "1", "3", "20", "60", "100", "190", "230", "231", "500", "1000000", "nil", "x", "50%", ""] {
            let values = sample(start);
            let map = values.as_object().unwrap();
            for fault in FAULTS {
                for (cause, got) in fault.causes.iter().zip(causes(fault.id, values.clone())) {
                    for g in got["changes"].as_array().unwrap() {
                        let rule = cause.changes.iter().find(|c| c.name == g["name"].as_str().unwrap()).unwrap();
                        changes += 1;
                        assert_ne!(g["from"], g["to"]);
                        if matches!(rule.op, Op::Set(_)) {
                            continue;
                        }
                        let (from, to) = (number(&g["from"]).unwrap(), number(&g["to"]).unwrap());
                        let (low, high) = bounds(rule.key, map).unwrap();
                        assert!(to >= low - 0.005 && to <= high + 0.005, "{} {start}: {g}", fault.id);
                        match rule.op {
                            Op::Add(d) => assert!((to - from) * d > 0.0, "{g}"),
                            Op::Times(f) => assert!((to - from) * (f - 1.0) > 0.0, "{g}"),
                            _ => assert!(to > from, "{g}"),
                        }
                    }
                }
            }
        }
        assert!(changes > 200, "{changes}");
    }

    #[test]
    fn at_the_filament_s_limit_the_cause_stays_without_a_change() {
        let values = all(&[("nozzle_temperature", "190"), ("nozzle_temperature_range_low", "190"), ("nozzle_temperature_range_high", "230"), ("retraction_length", "0.8"), ("filament_retraction_length", "nil")]);
        let c = causes("strings", values);
        assert_eq!(c[0]["changes"], json!([]));
        assert_eq!(c[0]["advice"], false);
        // the override that is not set starts from the printer's value
        assert_eq!(c[2]["changes"][0]["from"], "0.8");
        assert_eq!(c[2]["changes"][0]["to"], "1");
        assert_eq!(c[2]["changes"][0]["was"], "nil");
    }

    #[test]
    fn without_a_temperature_range_the_nozzle_is_left_alone() {
        assert_eq!(causes("strings", all(&[("nozzle_temperature", "210")]))[0]["changes"], json!([]));
    }

    #[test]
    fn a_plate_the_filament_is_not_for_stays_off() {
        assert_eq!(causes("warping", all(&[("hot_plate_temp", "0"), ("hot_plate_temp_initial_layer", "0")]))[1]["changes"], json!([]));
    }

    #[test]
    fn unknown_faults_and_empty_questions_do_not_panic() {
        assert!(ask(&json!({"fault": "nothing"}))["error"].is_string());
        for f in FAULTS {
            for c in causes(f.id, json!(null)) {
                assert_eq!(c["changes"], json!([]));
            }
        }
    }
}
