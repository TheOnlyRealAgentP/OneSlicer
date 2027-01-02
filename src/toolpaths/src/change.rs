//! The change of filament of the Creality K2 Plus, step by step, so that the print file decides how much is purged. Without it the printer does
//! all of that by itself at every `T` command, and as much as it likes.
//!
//! The steps, their order, the places and the `M8200` commands are those of Creality Print 8.0 (resources/profiles/Creality/machine/Creality K2
//! Plus 0.4 nozzle.json, "multicolor_method"), by Creality and the authors of OrcaSlicer, AGPL-3.0: https://github.com/CrealityOfficial/CrealityPrint
//! They need firmware 1.1.4.8 or later (https://wiki.creality.com/en/software/6-0/t-command). Here the purge is cut into equal steps of at most
//! 90 mm, and there may be none of it.
//!
//! What stands in braces and brackets is filled in by the engine for every change (PlaceholderParser).

use std::fmt::Write;

/// The printer these places belong to (printer_model)
pub const PRINTER: &str = "Creality K2 Plus";
/// More than this in one go, and the blob does not fall off. mm of filament
const STEP: f64 = 90.;
const STEPS: usize = 8;
/// The filament is pulled back so far before it is cut: that much less has to be thrown away
const PULL: f64 = 30.;

const CUTTER: &str = "G0 X10 Y200 F12000\nSET_VELOCITY_LIMIT ACCEL=5000 ACCEL_TO_DECEL=25000\nG0 F30000\nM8200 C S0\nSET_VELOCITY_LIMIT ACCEL=5000 ACCEL_TO_DECEL=5000\n";
const TO_CHUTE: &str = "G0 Y345 F18000\nG0 X139\nG0 Y378\nG0 X133\n";
const FROM_CHUTE: &str = "G0 X160 F12000\nG0 Y345\nM8200 O\n";
/// over the brush and the rubber behind the plate
const WIPE: &str = "SET_VELOCITY_LIMIT ACCEL=5000 ACCEL_TO_DECEL=5000\nG0 X160 F12000\nG0 X135\nG0 X160 Y374 F12000\nG2 I4 J0 P1 F10000\nG0 X170 Y374 F12000\nG3 I-4 J0 P1 F10000\n\
    G0 X160 Y378 F12000\nG0 X133 Y378 F12000\nG0 X160 Y378 F12000\nG0 X133 Y378 F12000\nG0 X160 Y378 F12000\nG0 X133 Y378 F12000\n";

/// The blob gets hard, and the filament is pulled back so that nothing runs out on the way.
fn done(back: &str, fan: u8) -> String { format!("M400\nM106 S255\nG4 P5000\nM106 S{fan}\nG1 E-{back} F1800\n; FLUSH_END\n{WIPE}") }

/// `amount` mm in five pushes, a slow moment after each. `first`: what the last step pulled back.
fn pushes(amount: &str, first: &str, speed: &str) -> String {
    let mut o = String::from("G1 F60\nM400\n");
    for i in 0..5 { let _ = write!(o, "G1 E{{{amount} * 0.18{}}} F{speed}\nG1 E{{{amount} * 0.02}} F60\n", if i == 0 { first } else { "" }); }
    o
}

/// Instead of the change of filament that the printer's preset has. Nothing for the first one, which the start has loaded.
pub fn change() -> String {
    let steps = format!("min({STEPS}, int(flush_length / {STEP:.0} + 0.999))");
    let amount = format!("flush_length / {steps}");
    let new = "{new_filament_e_feedrate}";
    let mut o = format!("{{if previous_extruder != next_extruder}}\nG2 Z{{z_after_toolchange + 0.4}} I0.86 J0.86 P1 F10000\n{{if print_sequence == \"by object\"}}\nG0 Z{{max_layer_z + 0.8}} F900\n{{endif}}\nG1 X0 Y245 F30000\n\
        M106 S255\nM8200 P S[next_extruder]\nM220 S100\nM8200 R E-{PULL:.0}\nM400\n{CUTTER}{TO_CHUTE}M8200 R\nM104 S[nozzle_temperature_range_high[previous_extruder]]\nM8200 L I[next_extruder]\nM400\n\
        G1 E{:.0} F{{old_filament_e_feedrate}}\nT[next_extruder]\n", PULL + 10.);
    // the first step: what is left of the old filament comes at its own speed
    let _ = write!(o, "{{if flush_length > 1}}\n; FLUSH_START\nM106 S30\n{{if {steps} > 1}}\nM104 S[nozzle_temperature_range_high[next_extruder]]\n{{else}}\nM104 S[new_filament_temp]\n{{endif}}\n\
        {{if {amount} > 36}}\nG1 F60\nM400\nG1 E36 F{{old_filament_e_feedrate}}\n");
    for i in 0..4 { let _ = write!(o, "G1 E{{({amount} - 36) * 0.02}} F60\nG1 E{{({amount} - 36) * 0.23}} F{}\n", if i == 3 { new } else { "{old_filament_e_feedrate}" }); }
    let _ = write!(o, "{{else}}\nG1 E{{{amount}}} F{{old_filament_e_feedrate}}\n{{endif}}\n{{else}}\nM104 S[new_filament_temp]\n{{endif}}\n{}", done("[new_retract_length_toolchange]", 30));
    for i in 2..=STEPS {
        let _ = write!(o, "{{if flush_length > 1 and {steps} > {}}}\n; FLUSH_START\n{{if {steps} == {i}}}\nM104 S[new_filament_temp]\n{{endif}}\n{}{}{{endif}}\n", i - 1,
            pushes(&amount, " + new_retract_length_toolchange", new), done("[new_retract_length_toolchange]", 30));
    }
    o + FROM_CHUTE + "{endif}\n"
}

/// Instead of `T[initial...]` in the start: the first filament comes the same way.
pub fn first() -> String {
    let speed = "{filament_max_volumetric_speed[initial_no_support_extruder] / 2.4053 * 60}";
    let mut o = format!("; multicolor_method = 1\nM83\nM8200 P S[initial_no_support_extruder]\nM220 S100\nG0 Y200 F12000\n{CUTTER}{TO_CHUTE}M8200 R\nM104 S[nozzle_temperature_range_high[initial_no_support_extruder]]\n\
        M8200 L I[initial_no_support_extruder]\nM106 S0\nM106 P2 S0\nT[initial_no_support_extruder]\n");
    for i in 0..3 {
        let _ = write!(o, "; FLUSH_START\n{}{}{}", ["M106 S30\n", "", "M104 S[nozzle_temperature_initial_layer]\n"][i], pushes(&format!("{STEP:.0}"), "", speed), done("[retract_length_toolchange[initial_no_support_extruder]]", [30, 30, 0][i]));
    }
    o + FROM_CHUTE
}

#[cfg(test)]
mod tests {
    use super::*;

    /// every X and Y that stands in the text
    fn places(text: &str) -> Vec<(char, i32)> {
        let mut l: Vec<(char, i32)> = text.lines().filter(|l| l.starts_with("G0 ") || l.starts_with("G1 ")).flat_map(|l| l.split(' ').skip(1)).filter_map(|w| Some((w.chars().next().filter(|c| "XY".contains(*c))?, w[1..].parse().ok()?))).collect();
        l.sort_unstable(); l.dedup(); l
    }

    #[test]
    fn only_the_places_of_creality() {
        let all = [('X', 0), ('X', 10), ('X', 133), ('X', 135), ('X', 139), ('X', 160), ('X', 170), ('Y', 200), ('Y', 245), ('Y', 345), ('Y', 374), ('Y', 378)];
        assert_eq!(places(&change()), all);
        assert!(places(&first()).iter().all(|p| all.contains(p)));
    }

    #[test]
    fn the_order_of_the_steps() {
        for text in [change(), first()] {
            let at = |w: &str| text.find(w).unwrap_or_else(|| panic!("{w}"));
            // ready, cut, pulled out, the new one in, known by its number, then pushed through, then done
            let l = [at("M8200 P"), at("M8200 C"), at("G0 Y378"), at("M8200 R\n"), at("M8200 L"), at("\nT["), at("FLUSH_START"), at("M8200 O")];
            assert!(l.is_sorted(), "{l:?}");
            assert_eq!(text.matches("M8200 C").count(), 1);
            assert!(text.trim_end_matches("{endif}\n").ends_with("M8200 O\n") && text.lines().all(|l| l.len() < 200));
        }
        assert_eq!(change().matches("FLUSH_START").count(), STEPS);
        for (open, close) in [("{if ", "{endif}"), ("{", "}"), ("[", "]")] { assert_eq!(change().matches(open).count(), change().matches(close).count()); }
    }
}
