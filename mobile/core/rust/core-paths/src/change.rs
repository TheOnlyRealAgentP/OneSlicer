//! The change of filament that stands in the print file step by step (Creality K2 Plus, `M8200`): is it whole, does it stay where Creality's own
//! files go, is nothing pushed before the filament is in, and is it as much as it should be.
use crate::Faults;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// what 1 mm of filament holds
const AREA: f64 = std::f64::consts::PI * 1.75 * 1.75 / 4.;

#[derive(Default)]
pub struct Change {
    pub line: usize,
    /// the number the file calls the new filament by, and the one before; 255: the first one
    pub from: u32,
    pub to: u32,
    /// from `M8200 P` to `M8200 O`, without comments
    pub lines: Vec<String>,
    /// mm pushed in each step between FLUSH_START and FLUSH_END
    pub steps: Vec<f64>,
}
impl Change {
    pub fn mm3(&self) -> f64 { self.steps.iter().sum::<f64>() * AREA }
}

fn words(l: &str) -> HashMap<char, f64> { l.split_whitespace().skip(1).filter_map(|w| Some((w.chars().next()?, w.get(1..)?.parse().ok()?))).collect() }
fn numbers(config: &HashMap<String, String>, key: &str) -> Vec<f64> { config.get(key).map(|t| t.split(',').filter_map(|v| v.trim().parse().ok()).collect()).unwrap_or_default() }

/// Reads the changes and notes what is wrong with them. `bed`: width and depth of the plate.
pub fn read(text: &str, config: &HashMap<String, String>, bad: &mut Faults) -> Vec<Change> {
    let (hot, cold, flow) = (numbers(config, "nozzle_temperature_range_high"), numbers(config, "nozzle_temperature_range_low"), numbers(config, "filament_max_volumetric_speed"));
    let (most, least) = (hot.iter().copied().fold(0., f64::max), cold.iter().copied().fold(f64::MAX, f64::min));
    let plate: Vec<[f64; 2]> = config.get("printable_area").map(|t| t.split(',').filter_map(|p| { let (x, y) = p.split_once('x')?; Some([x.trim().parse().ok()?, y.trim().parse().ok()?]) }).collect()).unwrap_or_default();
    let most_xy = plate.iter().fold([0f64; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
    let mut out: Vec<Change> = vec![];
    let mut now: Option<Change> = None;
    let (mut at, mut speed, mut loaded) = ([0f64; 3], 0f64, 255u32);
    // after a change until the first line is printed: the way back
    let (mut back, mut layer, mut relative, mut pulled, mut set_acc) = (false, 0f64, false, 0f64, true);
    let (mut cut, mut pushing, mut tower) = (false, false, false);
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        if raw.starts_with("; CONFIG_BLOCK_START") || raw.starts_with("; EXECUTABLE_BLOCK_END") { break }
        if let Some(z) = raw.strip_prefix(";Z:").or_else(|| raw.strip_prefix("; Z_HEIGHT: ")) { layer = z.trim().parse().unwrap_or(layer) }
        if let Some(t) = raw.strip_prefix(";TYPE:").or_else(|| raw.strip_prefix("; FEATURE: ")) { tower = t.contains("tower") }
        if let Some(c) = &mut now {
            if raw.starts_with("; FLUSH_START") { c.steps.push(0.); pushing = true }
            if raw.starts_with("; FLUSH_END") { pushing = false }
        }
        let l = raw.split(';').next().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
        if l.is_empty() { continue }
        let w = words(&l);
        let cmd = l.split(' ').next().unwrap_or("");
        let place = || format!("line {n}: {l}");
        if l.starts_with("M8200 P") {
            if now.is_some() { bad.add("a change begins inside another", place) }
            now = Some(Change { line: n, from: loaded, to: w.get(&'S').map_or(254, |v| *v as u32), ..Default::default() });
            cut = false;
            // (the first filament comes before anything is printed, and a line beside the part follows)
            if loaded != 255 && at[2] < layer + 0.3 { bad.add("not lifted before the change", place) }
        }
        match cmd {
            "G90" => relative = false, "G91" => relative = true,
            "M104" | "M109" => if let Some(s) = w.get(&'S').filter(|s| **s > 0.) { if *s > most || *s < least { bad.add("temperature outside of what the filaments stand", place) } },
            "SET_VELOCITY_LIMIT" | "M204" => set_acc = true,
            "G0" | "G1" | "G2" | "G3" => {
                if let Some(f) = w.get(&'F') { speed = f / 60. }
                let to: Vec<f64> = ['X', 'Y', 'Z'].iter().enumerate().map(|(k, c)| w.get(c).map_or(at[k], |v| if relative { at[k] + v } else { *v })).collect();
                let (flat, e) = ((to[0] - at[0]).hypot(to[1] - at[1]), w.get(&'E').copied().unwrap_or(0.));
                if let Some(c) = &mut now {
                    if e > 0. {
                        if cut { bad.add("pushed before the new filament is in", place) }
                        if flat > 0. { bad.add("moves while it purges", place) }
                        let max = [c.from, c.to].iter().filter_map(|f| flow.get(*f as usize)).copied().fold(0., f64::max);
                        if speed * AREA > max * 1.01 { bad.add("pushed faster than the filament melts", place) }
                        if let Some(s) = c.steps.last_mut().filter(|_| pushing) { *s += e - pulled }
                        pulled = 0.;
                    } else if e < 0. { pulled = -e }
                } else if back {
                    if flat > 0. && e <= 0. && at[2].min(to[2]) < layer - 1e-6 { bad.add("comes back below the layer", place) }
                    if flat > 0. && e > 0. {
                        if !set_acc && !tower { bad.add("prints with the acceleration of the change", place) }
                        if pulled.abs() > 0.01 && out.len() > 1 { bad.add("prints without the filament pushed back first", || format!("line {n}: {pulled} mm missing")) }
                        back = false;
                    }
                    pulled -= e;
                }
                if now.is_none() && !plate.is_empty() && flat > 0. && (to[0] < -0.001 || to[1] < -0.001 || to[0] > most_xy[0] + 0.001 || to[1] > most_xy[1] + 0.001) { bad.add("goes outside of the plate", place) }
                at = [to[0], to[1], to[2]];
            }
            _ => {}
        }
        if let Some(c) = &mut now {
            c.lines.push(l.clone());
            if l.starts_with("M8200 C") { cut = true; if (at[0], at[1]) != (10., 200.) { bad.add("cuts somewhere else", || format!("line {n} at {} {}", at[0], at[1])) } }
            if l.starts_with("M8200 L") { cut = false; if w.get(&'I').copied() != Some(f64::from(c.to)) { bad.add("loads another filament", place) } }
            if let Some(t) = l.strip_prefix('T').and_then(|t| t.parse::<u32>().ok()) { if t != c.to { bad.add("another T than it loaded", place) } loaded = t }
            if l.starts_with("M8200 O") {
                for (w, name) in [("M8200 C", "never cuts"), ("M8200 L", "never loads"), ("T", "no T command")] { if !c.lines.iter().any(|l| l.starts_with(w)) { bad.add(name, || format!("line {n}")) } }
                out.extend(now.take());
                (back, set_acc) = (true, false);
            }
        } else if cmd.len() > 1 && cmd.starts_with('T') && cmd[1..].parse::<u32>().is_ok() { bad.add("a T command outside of a change", place) }
    }
    if now.is_some() { bad.add("a change does not end", || "at the end of the file".into()) }
    out
}

/// The same line with what may differ taken out: which filament, and how much is pushed
fn plain(l: &str) -> String {
    l.split(' ').map(|w| if w.starts_with('E') && w[1..].parse::<f64>().is_ok_and(|v| v > 0.) { "E#".into() } else if l.starts_with('T') { "T#".into() } else if (l.starts_with("M8200 P") || l.starts_with("M8200 L")) && w.starts_with(['S', 'I']) { format!("{}#", &w[..1]) } else { w.to_string() }).collect::<Vec<_>>().join(" ")
}

/// A place the head goes to, or a command and its words, that no change of the other file has
pub fn strange(l: &[Change], other: &[Change]) -> BTreeMap<String, usize> {
    let parts = |c: &Change| -> Vec<String> { c.lines.iter().flat_map(|l| { let cmd = l.split(' ').next().unwrap_or("").to_string(); let mut v: Vec<String> = l.split(' ').skip(1).filter(|w| w.starts_with(['X', 'Y', 'I', 'J'])).map(|w| if l.starts_with('G') { w.to_string() } else { cmd.clone() }).collect(); v.push(if cmd.starts_with('T') { "T".into() } else { cmd }); v }).collect() };
    let known: BTreeSet<String> = other.iter().flat_map(parts).collect();
    let mut out = BTreeMap::new();
    for c in l { for p in parts(c) { if !known.contains(&p) { out.entry(p).or_insert(c.line); } } }
    out
}

/// Line by line: what only the one or the other has (longest common run of lines)
pub fn compare(a: &Change, b: &Change) -> Vec<String> {
    let (a, b): (Vec<String>, Vec<String>) = (a.lines.iter().map(|l| plain(l)).collect(), b.lines.iter().map(|l| plain(l)).collect());
    let mut t = vec![vec![0u32; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() { for j in (0..b.len()).rev() { t[i][j] = if a[i] == b[j] { t[i + 1][j + 1] + 1 } else { t[i + 1][j].max(t[i][j + 1]) } } }
    let (mut i, mut j, mut out) = (0, 0, vec![]);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] { i += 1; j += 1 }
        else if j == b.len() || i < a.len() && t[i + 1][j] >= t[i][j + 1] { out.push(format!("only ours   {:>3}: {}", i + 1, a[i])); i += 1 }
        else { out.push(format!("only theirs {:>3}: {}", j + 1, b[j])); j += 1 }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn config() -> HashMap<String, String> { [("nozzle_temperature_range_high", "240,240"), ("nozzle_temperature_range_low", "190,190"), ("filament_max_volumetric_speed", "18,18"), ("printable_area", "0x0,350x0,350x350,0x350")].map(|(k, v)| (k.to_string(), v.to_string())).into() }
    const GOOD: &str = ";Z:0.2\nG1 Z0.2\nG2 Z0.6 I1 J1\nM8200 P S1\nG0 X10 Y200 F12000\nM8200 C S0\nG0 X133 Y378\nM104 S240\nM8200 L I1\nG1 E40 F449\nT1\n; FLUSH_START\nG1 E36 F449\nG1 E-2 F1800\n; FLUSH_END\n; FLUSH_START\nG1 E12 F449\nG1 E-2 F1800\n; FLUSH_END\nG0 Y345\nM8200 O\nG1 X5 Y5\nG1 Z0.2\nG1 E2\nSET_VELOCITY_LIMIT ACCEL=5000\nG1 X9 E.1\n";
    const FIRST: &str = "M8200 P S0\nG0 X10 Y200 F12000\nM8200 C S0\nM8200 L I0\nT0\nM8200 O\n";
    fn faults(t: &str) -> (Vec<Change>, Vec<String>) { let mut b = Faults::default(); let mut l = read(&format!("{FIRST}{t}"), &config(), &mut b); l.remove(0); (l, b.0.into_keys().collect()) }

    #[test]
    fn a_good_one_and_what_can_be_wrong() {
        let (l, bad) = faults(GOOD);
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!((l.len(), l[0].to, l[0].steps.clone()), (1, 1, vec![36., 10.]));
        for (a, b, what) in [("M8200 L I1\n", "", "never loads"), ("M8200 L I1", "M8200 L I2", "loads another filament"), ("S240", "S300", "temperature outside of what the filaments stand"), ("G1 E40 F449", "G1 E40 F900", "pushed faster than the filament melts"),
            ("G0 X10 Y200", "G0 X20 Y200", "cuts somewhere else"), ("M8200 C S0\n", "M8200 C S0\nG1 E5 F100\n", "pushed before the new filament is in"), ("SET_VELOCITY_LIMIT ACCEL=5000\n", "", "prints with the acceleration of the change"), ("G1 E2\n", "", "prints without the filament pushed back first"),
            ("G2 Z0.6 I1 J1\n", "", "not lifted before the change"), ("T1", "T0", "another T than it loaded"), ("M8200 O\n", "", "a change does not end"), ("G1 X9 E.1", "G1 X351 E.1", "goes outside of the plate")] {
            assert!(faults(&GOOD.replacen(a, b, 1)).1.iter().any(|k| k == what), "{what}");
        }
    }

    #[test]
    fn beside_another() {
        let (a, b) = (faults(GOOD).0, faults(&GOOD.replace("E36", "E50").replace("M8200 C S0\n", "M400\nM8200 C S0\n").replace("X133", "X130")).0);
        assert_eq!(compare(&a[0], &b[0]), ["only theirs   3: M400", "only ours     4: G0 X133 Y378", "only theirs   5: G0 X130 Y378"]);
        assert_eq!(strange(&a, &b).into_keys().collect::<Vec<_>>(), ["X133"]);
    }
}
