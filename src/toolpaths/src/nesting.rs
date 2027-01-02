//! How deeply the expressions of a G-code template are nested ("{if layer_z > (2 * (3))}"), or those of a condition ("compatible printers"). The
//! engine's reader (PlaceholderParser) calls itself for every level, so a project or a preset with a hundred thousand brackets in one of them ends the
//! whole program. Nobody writes more than a handful.

/// More levels than this are not read.
pub const MOST: usize = 100;

/// The deepest place of the text: brackets that are open, signs in a row ("---1", "!!x", "not not x"), and conditions within each other.
/// `whole`: all of it is an expression; otherwise only what stands in braces or square brackets.
pub fn deepest(text: &str, whole: bool) -> usize {
    let b = text.as_bytes();
    let (mut most, mut open, mut signs, mut ifs) = (0usize, 0usize, 0usize, 0usize);
    let mut i = 0;
    let least = usize::from(whole);
    let mut braces = least;
    while i < b.len() {
        let c = b[i];
        match c {
            b'{' | b'[' => {
                braces += 1; signs = 0;
                let word: String = text[i + 1..].trim_start().chars().take(6).collect();
                if word.starts_with("if") && !word[2..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') { ifs += 1 }
                if word.starts_with("endif") { ifs = ifs.saturating_sub(1) }
            }
            b'}' | b']' => { braces = braces.saturating_sub(1).max(least); signs = 0; if braces == 0 { open = 0 } }
            _ if braces == 0 => {}
            b'(' => { open += 1 + signs; signs = 0 }
            b')' => { open = open.saturating_sub(1); signs = 0 }
            b'-' | b'!' | b'+' => signs += 1,
            b' ' | b'\t' | b'\r' | b'\n' => {}
            b'n' if text[i..].starts_with("not") && !text[i + 3..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') && (i == 0 || !b[i - 1].is_ascii_alphanumeric() && b[i - 1] != b'_') => { signs += 1; i += 2 }
            _ => signs = 0,
        }
        most = most.max(braces + open + signs + ifs);
        i += 1;
    }
    most
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_people_write() {
        assert_eq!(deepest("", false), 0);
        assert_eq!(deepest("G1 X10 Y(comment) ((((\nM104 S200", false), 0);
        assert!(deepest("M104 S{nozzle_temperature[initial_extruder]}", false) <= 2);
        let t = "{if layer_z > 0.3 and (filament_type[0] == \"PLA\" or not (x - -1 > 2))}\n{if a}G4{elsif b}G5{else}G6{endif}\n{endif}\n".repeat(200);
        assert!(deepest(&t, false) < 8, "{}", deepest(&t, false));
        // names that only begin like the words
        assert!(deepest(&"{iffy}{notes}{note - 1}{endiff}".repeat(500), false) < 4);
    }

    #[test]
    fn what_ends_programs() {
        let n = 100_000;
        for t in [format!("{{{}1{}}}", "(".repeat(n), ")".repeat(n)), format!("{{{}1}}", "-".repeat(n)), format!("{{{}1}}", "- ".repeat(n)), format!("{{{}true}}", "!".repeat(n)), format!("{{{}true}}", "not ".repeat(n)),
            format!("{{{}true}}", "!(-(".repeat(n)), "{if 1}".repeat(n), "{ if 1 } x ".repeat(n), "{".repeat(n), "[".repeat(n)] {
            assert!(deepest(&t, false) >= n, "{}", &t[..20]);
        }
        // a condition has no braces around it
        for t in [format!("{}1==1{}", "(".repeat(n), ")".repeat(n)), format!("{}true", "not ".repeat(n)), format!("x[{}1", "-".repeat(n))] { assert!(deepest(&t, true) >= n && deepest(&t, false) < n + 3); }
        assert!(deepest("printer_notes=~/.*PRINTER_VENDOR_(X).*/ and nozzle_diameter[0]==0.4 and (a or (b))]]", true) < 7);
        // letters of more than one byte, and brackets that don't fit together
        assert!(deepest("{\u{e4}\u{1f600}(}))){endif}{endif}", false) < 5);
    }
}
