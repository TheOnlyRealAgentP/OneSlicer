//! Looks through a finished print file before a printer gets it, and tells what would go wrong: a line beside the plate, a nozzle that is too cold,
//! more than the filament melts, a file that was cut off. It reads only the file, so it also finds what the slicing itself did wrong, and it
//! works for files of other programs as far as they say what the printer can do (the settings at their end or beginning).
//!
//! It shall never cry wolf: what the printer's own start, end and change G-code do is theirs, also beside the plate. Places that stand there are
//! known. "stop" is only what can hurt the printer: beyond its travel, into the plate, plastic pushed through a cold nozzle, far too hot, a file
//! that ends while the nozzle is hot. All else is "look". The plate and the travel are two things, and no profile says how far the travel goes:
//! it is taken as the plate, the places the printer's own G-code goes to, and a bit more.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};

/// so much of the beginning and the end is searched for the settings
const ENDS: u64 = 2 << 20;
/// no plastic for printers flows below this, °C
const COLD: f64 = 150.;
/// the place of a line may be off by rounding, mm
const NEAR: f64 = 0.05;
/// so far beyond every place that is known the head can surely not go, mm
const TRAVEL: f64 = 15.;
/// A skirt or a brim so little beside the plate is still on the glass, and nobody misses it: the printable area is a bit smaller than that. mm
const RIM: f64 = 3.;
/// so much above what the filament stands it burns and clogs, °C
const BURNS: f64 = 30.;
/// lines shorter than this have too few digits to work out the flow
const LONG: f64 = 1.;

/// One kind of trouble: how often, and the worst one
#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    /// "outside", "away", "above", "below", "cold", "hot", "flow", "empty", "cut_off"
    pub kind: &'static str,
    /// it can hurt the printer; otherwise it is worth a look
    pub stop: bool,
    pub count: usize,
    /// where the worst one is: the line in the file and the layer, both from 1 (layer 0: before the first), and the place
    pub line: usize,
    pub layer: usize,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub value: f64,
    pub limit: f64,
    /// what the line draws, in the words of the file: Skirt, Outer wall
    pub role: String,
}

#[derive(Default, Debug)]
pub struct Report {
    pub troubles: Vec<Trouble>,
    pub lines: usize,
    /// what is printed: smallest and largest X, Y and Z, without the printer's own lines
    pub low: [f64; 3],
    pub high: [f64; 3],
    pub printed: usize,
    pub printer: String,
    /// did the file say what the printer can do?
    pub known: bool,
    /// What could not be checked, because the file says nothing about it: "plate", "height", "heat", "flow". Never to be taken for "all right"
    pub unchecked: Vec<&'static str>,
}

/// What the file says about its printer and filaments
#[derive(Default, Debug)]
struct Settings {
    plate: Vec<[f64; 2]>,
    height: f64,
    low: Vec<f64>,
    high: Vec<f64>,
    flow: Vec<f64>,
    diameter: Vec<f64>,
    /// X and Y that stand in the printer's own G-code, in 1/1000 mm
    places: [HashSet<i64>; 2],
    printer: String,
    /// the nozzle is not where the file says: the place on the plate is that and this
    offset: Vec<[f64; 2]>,
    /// the plate runs: its places are none of a plate
    belt: bool,
}

fn numbers(t: &str) -> Vec<f64> { t.split([',', ';']).map(|v| v.trim().parse().unwrap_or(0.)).collect() }
fn of(l: &[f64], tool: usize) -> Option<f64> { l.get(tool).or(l.first()).copied().filter(|v| *v > 0.) }

impl Settings {
    fn take(&mut self, key: &str, value: &str) {
        match key {
            // "0x0,350x0,...", and a list of these for several nozzles
            "printable_area" | "bed_shape" => self.plate = value.split(',').filter_map(|p| { let (x, y) = p.trim().split_once('x')?; Some([x.parse().ok()?, y.parse().ok()?]) }).collect(),
            "printable_height" | "max_print_height" => self.height = value.trim().parse().unwrap_or(0.),
            "nozzle_temperature_range_low" => self.low = numbers(value),
            "nozzle_temperature_range_high" => self.high = numbers(value),
            "filament_max_volumetric_speed" => self.flow = numbers(value),
            "filament_diameter" => self.diameter = numbers(value),
            "printer_model" => self.printer = value.trim().into(),
            "extruder_offset" => self.offset = value.split(',').filter_map(|p| { let (x, y) = p.trim().split_once('x')?; Some([x.parse().ok()?, y.parse().ok()?]) }).collect(),
            "belt_printer" => self.belt = value.trim() == "1",
            k if k.ends_with("gcode") => {
                for l in value.split("\\n") {
                    let l = l.split(';').next().unwrap_or("").trim();
                    for w in l.split_whitespace() {
                        let (axis, n) = match w.as_bytes().first() { Some(b'X') => (0, &w[1..]), Some(b'Y') => (1, &w[1..]), _ => continue };
                        if let Ok(v) = n.parse::<f64>() { self.places[axis].insert((v * 1000.).round() as i64); }
                    }
                }
            }
            _ => {}
        }
    }

    /// Is this place on the plate? For a round one by its real outline.
    fn on_plate(&self, x: f64, y: f64) -> bool {
        let p = &self.plate;
        if p.len() < 3 || self.belt { return true }
        let (mut inside, mut close) = (false, f64::MAX);
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] { inside = !inside }
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let t = (((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0., 1.);
            close = close.min((x - a[0] - t * dx).hypot(y - a[1] - t * dy));
        }
        inside || close <= NEAR
    }
    fn beside(&self, x: f64, y: f64) -> f64 {
        let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in &self.plate { for k in 0..2 { low[k] = low[k].min(p[k]); high[k] = high[k].max(p[k]) } }
        (low[0] - x).max(x - high[0]).max(low[1] - y).max(y - high[1]).max(NEAR)
    }
    /// Farther than the plate and all places of the printer's own G-code, as the file counts them, and a bit more? `d`: the nozzle's offset.
    fn beyond_travel(&self, x: f64, y: f64, d: [f64; 2]) -> bool {
        [x, y].iter().enumerate().any(|(k, v)| {
            let plate = || self.plate.iter().map(|p| p[k] - d[k]);
            let (low, high) = (plate().fold(f64::MAX, f64::min), plate().fold(f64::MIN, f64::max));
            // (a number far away is a way, or for a printer with another origin)
            let own = || self.places[k].iter().map(|p| *p as f64 / 1000.).filter(|p| *p > low - 100. && *p < high + 100.);
            *v < own().fold(low, f64::min) - TRAVEL || *v > own().fold(high, f64::max) + TRAVEL
        })
    }
    fn own_place(&self, x: f64, y: f64) -> bool { self.places[0].contains(&((x * 1000.).round() as i64)) || self.places[1].contains(&((y * 1000.).round() as i64)) }
}

/// The settings stand at the end, or at the beginning as in files for Bambu Lab.
fn settings<R: Read + Seek>(r: &mut R) -> std::io::Result<Settings> {
    let size = r.seek(SeekFrom::End(0))?;
    let mut s = Settings::default();
    for from in if size > ENDS { vec![0, size - ENDS] } else { vec![0] } {
        r.seek(SeekFrom::Start(from))?;
        let mut t = vec![];
        r.by_ref().take(ENDS).read_to_end(&mut t)?;
        for l in t.split(|b| *b == b'\n') {
            if !l.starts_with(b"; ") { continue }
            let Ok(l) = std::str::from_utf8(&l[2..]) else { continue };
            if let Some((k, v)) = l.split_once(" = ") { s.take(k.trim(), v) }
        }
    }
    r.seek(SeekFrom::Start(0))?;
    Ok(s)
}

/// The numbers of a line of G-code: X 12.3 -> 'X', 12.3
fn words(l: &[u8]) -> impl Iterator<Item = (u8, f64)> + '_ {
    l.split(|b| b.is_ascii_whitespace()).skip(1).filter_map(|w| { let (c, n) = w.split_first()?; Some((c.to_ascii_uppercase(), std::str::from_utf8(n).ok()?.parse().ok().filter(|v: &f64| v.is_finite())?)) })
}

struct Look { role: String, s: Settings, out: BTreeMap<&'static str, Trouble>, line: usize, layer: usize, at: [f64; 3] }
impl Look {
    fn add(&mut self, kind: &'static str, stop: bool, value: f64, limit: f64) {
        let [x, y, z] = self.at;
        let now = Trouble { kind, stop, count: 1, line: self.line, layer: self.layer, x, y, z, value, limit, role: String::new() };
        let Some(t) = self.out.get_mut(kind) else { self.out.insert(kind, Trouble { role: self.role.clone(), ..now }); return };
        let count = t.count + 1;
        // the worst one: what stops, then what is farthest from the limit
        if (stop, (value - limit).abs()) > (t.stop, (t.value - t.limit).abs()) { *t = Trouble { role: self.role.clone(), ..now } }
        t.count = count;
    }
}

/// `go_on`: asked now and then; false: somebody pressed Cancel, and there is no answer.
pub fn check<R: Read + Seek>(mut file: R, mut go_on: impl FnMut() -> bool) -> std::io::Result<Option<Report>> {
    let s = settings(&mut file)?;
    let mut report = Report { low: [f64::MAX; 3], high: [f64::MIN; 3], printer: s.printer.clone(), known: s.plate.len() > 2, ..Default::default() };
    for (what, missing) in [("plate", s.plate.len() < 3), ("height", s.height <= 0.), ("heat", s.high.is_empty()), ("flow", s.flow.iter().all(|v| *v <= 0.))] { if missing { report.unchecked.push(what) } }
    let mut look = Look { role: String::new(), s, out: BTreeMap::new(), line: 0, layer: 0, at: [0.; 3] };
    let mut r = BufReader::with_capacity(1 << 18, file);
    let mut l: Vec<u8> = vec![];
    let (mut at, mut e_at, mut speed) = ([f64::NAN; 3], 0f64, 0f64);
    let (mut relative, mut e_relative) = (false, false);
    // whose line is it: the printer's own G-code stands before the first role and under "Custom"; while it purges, it stands still
    let (mut own, mut flushing, mut tower) = (true, false, false);
    let (mut tool, mut heat) = (0usize, HashMap::<usize, f64>::new());
    let (mut block, mut ended, mut whole) = (false, false, true);
    loop {
        l.clear();
        if r.read_until(b'\n', &mut l)? == 0 { break }
        look.line += 1;
        whole = l.last() == Some(&b'\n');
        if look.line % 65536 == 0 && !go_on() { return Ok(None) }
        let t = l.trim_ascii();
        if let Some(c) = t.strip_prefix(b";") {
            let c = c.trim_ascii_start();
            if let Some(role) = c.strip_prefix(b"TYPE:").or_else(|| c.strip_prefix(b"FEATURE: ")) { own = role == b"Custom"; tower = role.ends_with(b"tower"); look.role = String::from_utf8_lossy(role).into_owned() }
            else if c.starts_with(b"FLUSH_START") { flushing = true } else if c.starts_with(b"FLUSH_END") { flushing = false }
            else if c.starts_with(b"CONFIG_BLOCK_START") { block = true } else if c.starts_with(b"CONFIG_BLOCK_END") { ended = true }
            else if c.starts_with(b"EXECUTABLE_BLOCK_END") { own = true } else if c == b"LAYER_CHANGE" || c == b"CHANGE_LAYER" || c.starts_with(b"LAYER:") { look.layer += 1 }
            continue;
        }
        let code = t.split(|b| *b == b';').next().unwrap_or(t).trim_ascii_end();
        let cmd = code.split(|b| b.is_ascii_whitespace()).next().unwrap_or(b"");
        match cmd {
            b"G0" | b"G1" | b"G2" | b"G3" => {
                let (mut to, mut e, mut center, mut flat) = (at, 0., [0f64; 2], false);
                for (c, v) in words(code) {
                    match c {
                        b'X' | b'Y' | b'Z' => { let k = (c - b'X') as usize; to[k] = if relative { at[k] + v } else { v }; flat |= k < 2 }
                        b'E' => { e = if e_relative { v } else { v - e_at }; if !e_relative { e_at = v } }
                        b'F' => speed = v / 60.,
                        b'I' => center[0] = v, b'J' => center[1] = v,
                        _ => {}
                    }
                }
                let from = at;
                at = to;
                look.at = at.map(|v| if v.is_finite() { v } else { 0. });
                if !flat || own || flushing || !(from[0].is_finite() && from[1].is_finite()) { continue }
                let arc = cmd[1] > b'1';
                // an arc by points along it
                let mut way = vec![[to[0], to[1]]];
                let mut length = (to[0] - from[0]).hypot(to[1] - from[1]);
                if arc {
                    let c = [from[0] + center[0], from[1] + center[1]];
                    let (r, a) = ((from[0] - c[0]).hypot(from[1] - c[1]), (from[1] - c[1]).atan2(from[0] - c[0]));
                    let mut turn = (to[1] - c[1]).atan2(to[0] - c[0]) - a;
                    if cmd[1] == b'3' { if turn <= 1e-9 { turn += std::f64::consts::TAU } } else if turn >= -1e-9 { turn -= std::f64::consts::TAU }
                    length = r * turn.abs();
                    way.extend((1..16).map(|i| { let b = a + turn * f64::from(i) / 16.; [c[0] + r * b.cos(), c[1] + r * b.sin()] }));
                }
                let d = look.s.offset.get(tool).or(look.s.offset.first()).copied().unwrap_or_default();
                for p in &way {
                    let (x, y) = (p[0] + d[0], p[1] + d[1]);
                    if look.s.on_plate(x, y) || look.s.own_place(p[0], p[1]) { continue }
                    let (far, stop) = (look.s.beside(x, y), look.s.beyond_travel(p[0], p[1], d));
                    (look.at[0], look.at[1]) = (p[0], p[1]);
                    // on its way the head may have to go around, printing is another matter
                    if e > 0. { if stop || far > RIM || !matches!(look.role.as_str(), "Skirt" | "Brim" | "Skirt/Brim" | "SKIRT") { look.add("outside", stop, far, 0.) } }
                    // (at a tower the printer's own change of filament goes where it has to)
                    else if !tower && (stop || far > RIM) { look.add("away", stop, far, 0.) }
                    break;
                }
                if !(e > 0.) || length < 1e-6 { continue }
                report.printed += 1;
                for p in way.iter().chain([&[from[0], from[1]]]) { for k in 0..2 { report.low[k] = report.low[k].min(p[k]); report.high[k] = report.high[k].max(p[k]) } }
                report.low[2] = report.low[2].min(to[2]); report.high[2] = report.high[2].max(to[2]);
                if look.s.height > 0. && !look.s.belt && to[2] > look.s.height + NEAR { let h = look.s.height; look.add("above", true, to[2], h) }
                if to[2] < -0.001 && !look.s.belt { look.add("below", true, to[2], 0.) }
                if let Some(h) = heat.get(&tool).copied() {
                    if h < COLD { look.add("cold", true, h, of(&look.s.low, tool).unwrap_or(COLD)) }
                    else if let Some(most) = of(&look.s.high, tool) { if h > most + 0.5 { look.add("hot", h > most + BURNS, h, most) } }
                }
                if let (Some(most), false) = (of(&look.s.flow, tool), tower) {
                    let d = of(&look.s.diameter, tool).unwrap_or(1.75);
                    let flow = e * std::f64::consts::PI * d * d / 4. / length * speed;
                    if length >= LONG && flow > most * 1.05 { look.add("flow", false, flow, most) }
                }
            }
            b"G90" => relative = false, b"G91" => relative = true,
            b"M82" => e_relative = false, b"M83" => e_relative = true,
            b"G92" => for (c, v) in words(code) { match c { b'X' | b'Y' | b'Z' => at[(c - b'X') as usize] = v, b'E' => e_at = v, _ => {} } },
            b"G28" => at = [f64::NAN; 3],
            b"M104" | b"M109" => {
                let (mut s, mut t) = (None, tool);
                for (c, v) in words(code) { match c { b'S' | b'R' => s = Some(v), b'T' => t = v as usize, _ => {} } }
                if let Some(s) = s { heat.insert(t, s); }
            }
            [b'T', n @ ..] if !n.is_empty() => if let Some(n) = std::str::from_utf8(n).ok().and_then(|n| n.parse::<usize>().ok()).filter(|n| *n < 64) {
                // one nozzle for several filaments: it is as hot as before
                if let Some(h) = heat.get(&tool).copied() { heat.entry(n).or_insert(h); }
                tool = n;
            },
            // words of the printer's own may heat the nozzle: START_PRINT EXTRUDER_TEMP=220, M98 P"start.g", M568 S220
            b"M98" | b"M568" | b"G10" => heat.clear(),
            [a, b, ..] if own && a.is_ascii_alphabetic() && !b.is_ascii_digit() && !code.starts_with(b"SET_") && !code.starts_with(b"EXCLUDE_") => heat.clear(),
            _ => {}
        }
    }
    report.lines = look.line;
    if report.printed == 0 { look.at = [0.; 3]; look.add("empty", false, 0., 1.); report.low = [0.; 3]; report.high = [0.; 3] }
    if !whole || block && !ended { look.add("cut_off", true, look.line as f64, 0.) }
    // whatever is printed beside the plate is also reached and left there
    if look.out.contains_key("outside") { look.out.remove("away"); }
    // cut off before the first line, but the nozzle is hot already; otherwise it is no print file at all
    if report.printed == 0 { look.out.remove(if heat.values().any(|h| *h >= COLD) && look.out.contains_key("cut_off") { "empty" } else { "cut_off" }); }
    report.troubles = look.out.into_values().collect();
    report.troubles.sort_by_key(|t| (!t.stop, t.line));
    Ok(Some(report))
}

fn short(v: f64) -> String { let t = format!("{v:.1}"); t.trim_end_matches(".0").to_string() }

impl Trouble {
    /// In words, lengths in mm (the programs turn them into inches where that is wanted), and the setting that helps: its name, its value, its button
    pub fn says(&self) -> (String, Option<(&'static str, &'static str, &'static str)>) {
        let (v, limit, z) = (short(self.value), short(self.limit), short(self.z));
        let text = match (self.kind, self.role.as_str()) {
            ("outside", "Skirt/Brim" | "SKIRT") => format!("The skirt or the brim lies up to {v} mm beside the plate."),
            ("outside", "Skirt") => return (format!("The skirt lies up to {v} mm beside the plate. Turn it off, or leave more room at the edge."), Some(("skirt_loops", "0", "No skirt"))),
            ("outside", "Brim") => format!("The brim lies up to {v} mm beside the plate. Leave more room at the edge, or make it narrower."),
            ("outside", r) if r.ends_with("tower") => format!("The prime tower lies up to {v} mm beside the plate. Move it, or arrange the plate again."),
            ("outside", _) => format!("Lines lie up to {v} mm beside the plate, {z} mm above it. Move the parts toward the middle."),
            ("above", _) => format!("The print gets {v} mm tall, and this printer reaches only {limit} mm."),
            ("below", _) => format!("Lines lie {} mm below the plate. The nozzle would scratch it.", short(-self.value)),
            ("cold", _) if self.value < 1. => format!("The nozzle is off while it prints, {z} mm above the plate. No plastic comes out there."),
            ("cold", _) => format!("The nozzle has only {:.0} °C while it prints, {z} mm above the plate. Nothing melts there.", self.value),
            ("empty", _) => "Nothing is printed in this file.".into(),
            ("cut_off", _) => "The file ends in the middle. It was not saved completely.".into(),
            ("hot", _) => format!("The nozzle gets {:.0} °C. This material stands up to {:.0} °C.", self.value, self.limit),
            ("flow", _) => format!("Some lines need {v} mm³ of plastic each second, and this material melts {limit}. They may come out thin."),
            ("away", _) => format!("The head moves up to {v} mm beside the plate. Some printers stop there."),
            _ => String::new(),
        };
        (text, None)
    }
}

impl Report {
    /// Empty when everything could be looked at.
    pub fn not_checked(&self) -> String {
        let l: Vec<&str> = self.unchecked.iter().map(|u| match *u { "plate" => "whether it fits on the plate", "height" => "whether it is too tall", "heat" => "whether it gets too hot", _ => "whether the material melts fast enough" }).collect();
        match l.split_last() { None => String::new(), Some((a, [])) => format!("Not checked: {a}. The file doesn't tell."), Some((a, more)) => format!("Not checked: {} and {a}. The file doesn't tell.", more.join(", ")) }
    }
    /// {"stop", "troubles": [{"kind", "level": "stop" or "look", "stop", "count", "line", "layer", "x", "y", "z", "value", "limit", "role", "text", "set": {key: value} or null, "do": what its button is called}], "known", "unchecked": ["plate", ..], "not_checked": that in words, "printer", "lines", "printed", "low", "high"}
    pub fn json(&self) -> String {
        let text = |t: &str| t.chars().filter(|c| !c.is_control()).map(|c| match c { '"' | '\\' => format!("\\{c}"), c => c.to_string() }).collect::<String>();
        let n = |v: f64| if v.is_finite() { format!("{:.3}", v) } else { "0".into() };
        let l: Vec<String> = self.troubles.iter().map(|t| format!(r#"{{"kind":"{}","level":"{}","stop":{},"count":{},"line":{},"layer":{},"x":{},"y":{},"z":{},"value":{},"limit":{},"role":"{}","text":"{}",{}}}"#, t.kind, if t.stop { "stop" } else { "look" }, t.stop, t.count, t.line, t.layer, n(t.x), n(t.y), n(t.z), n(t.value), n(t.limit), text(&t.role), text(&t.says().0),
            t.says().1.map_or(r#""set":null,"do":"""#.to_string(), |(k, v, b)| format!(r#""set":{{"{k}":"{v}"}},"do":"{b}""#)))).collect();
        let p = |v: [f64; 3]| v.map(n).join(",");
        format!(r#"{{"stop":{},"troubles":[{}],"known":{},"unchecked":[{}],"not_checked":"{}","printer":"{}","lines":{},"printed":{},"low":[{}],"high":[{}]}}"#, self.troubles.iter().any(|t| t.stop), l.join(","), self.known, self.unchecked.iter().map(|u| format!("\"{u}\"")).collect::<Vec<_>>().join(","), self.not_checked(), text(&self.printer), self.lines, self.printed, p(self.low), p(self.high))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const SETTINGS: &str = "; CONFIG_BLOCK_START\n; printer_model = Test\n; printable_area = 0x0,200x0,200x200,0x200\n; printable_height = 180\n; nozzle_temperature_range_low = 190,220\n; nozzle_temperature_range_high = 230,260\n\
        ; filament_max_volumetric_speed = 12,8\n; filament_diameter = 1.75,1.75\n; machine_start_gcode = G28\\nG1 X-12 Y210.5 F3000 ; the brush\\nG1 E20\n; machine_end_gcode = M104 S0\n; CONFIG_BLOCK_END\n";
    fn run(t: &str) -> Report { check(Cursor::new(t.as_bytes()), || true).unwrap().unwrap() }
    /// a good file, and `more` printed in it
    fn file(more: &str) -> String { format!("M104 S210\nG28\nG90\nM83\nG1 X-12 Y210.5 F3000\nG1 E20 F300\n;TYPE:Outer wall\nG1 X10 Y10 Z0.2 F6000\nG1 X50 Y10 E1.3\nG3 X60 Y20 I0 J10 E.5\n{more}\n;TYPE:Custom\nG1 X-12 Y210.5 F3000\nM104 S0\n{SETTINGS}") }
    fn kinds(t: &str) -> Vec<(&'static str, bool)> { run(t).troubles.iter().map(|t| (t.kind, t.stop)).collect() }

    #[test]
    fn a_good_file() {
        let r = run(&file(""));
        assert!(r.troubles.is_empty(), "{:?}", r.troubles);
        assert_eq!((r.printed, r.known, r.printer.as_str(), r.high[2]), (2, true, "Test", 0.2));
        assert!((r.low[0] - 10.).abs() < 1e-9 && (r.high[0] - 60.).abs() < 0.2 && (r.high[1] - 20.).abs() < 1e-9);
        // the settings at the beginning, as for Bambu Lab
        assert!(run(&format!("{SETTINGS}{}", file("").replace(SETTINGS, ""))).troubles.is_empty());
    }

    #[test]
    fn what_is_wrong() {
        for (more, kind, stop) in [
            ("G1 X201 Y10 E3", "outside", false), ("G1 X-0.2 Y10 E3", "outside", false), ("G1 X100 Y-4 F6000", "away", false), ("G1 X100 Y-16 F6000", "away", true), ("G1 X100 Y198 E2\nG2 X110 Y198 I5 J0 E.5", "outside", false),
            // the brush stands at X-12: the head gets there, and 15 mm more are not believed
            ("G1 X-26 Y10 E3", "outside", false), ("G1 X-28 Y10 E3", "outside", true), ("G1 X216 Y10 E3", "outside", true), ("G1 Y-4 F6000\nG1 X100 Y-16 F6000", "away", true),
            ("G1 Z180.3\nG1 X20 E.5", "above", true), ("G1 Z-0.1\nG1 X20 E.5", "below", true), ("M104 S0\nG1 X20 E.5", "cold", true), ("M104 S240\nG1 X20 E.5", "hot", false), ("M104 S265\nG1 X20 E.5", "hot", true),
            ("G1 X20 E5 F9000", "flow", false), (";TYPE:Skirt\nG1 X211 Y10 E3", "outside", false), ("T1\nM104 S210\nG1 X20 Y100 E3.1 F9000", "flow", false)] {
            assert_eq!(kinds(&file(more)), [(kind, stop)], "{more}");
        }
    }

    #[test]
    fn what_is_right() {
        for more in ["G1 X200 Y200 E9", "G1 X200.04 Y10 E3", "G1 X-12 Y10 F6000", "G1 X100 Y-3 F6000", "G1 Z180\nG1 X20 E.5", "T1\nM104 S250\nG1 X20 E.5", "; FLUSH_START\nG1 E80 F500\nG1 X300 Y9\n; FLUSH_END\nG1 X20 Y10",
            "G91\nG1 X5 E.2\nG1 X5 E.2\nG90", "M82\nG92 E0\nG1 X20 E1\nG1 X30 E1.3\nM83", "M104 S0 T1\nG1 X20 E.5", "T1000\nG1 X20 E.5", "EXCLUDE_OBJECT_START NAME=x\nG1 X20 E.5", ";TYPE:Prime tower\nG1 X-25 Y10 F6000", ";TYPE:Skirt\nG1 X202.9 Y10 E3", ";TYPE:Prime tower\nG1 X150 E9 F9000\n;TYPE:Outer wall"] {
            assert_eq!(kinds(&file(more)), [], "{more}");
        }
    }

    #[test]
    fn files_that_are_broken_or_from_elsewhere() {
        assert_eq!(kinds(""), [("empty", false)]);
        assert_eq!(kinds("M104 S0\nG28\n"), [("empty", false)]);
        // cut off in the middle of a line, and within the settings
        let t = file(""); assert_eq!(kinds(&t[..t.len() - 1]), [("cut_off", true)]); let i = t.find("; filament_diameter").unwrap(); assert!(kinds(&t[..i]).contains(&("cut_off", true)));
        assert_eq!(kinds("M104 S210\nG28\nG1 X1"), [("cut_off", true)]); assert_eq!(kinds("M104 S210\nG28\n"), [("empty", false)]); assert_eq!(kinds("solid x"), [("empty", false)]);
        // without settings nothing is known about the plate, but plastic that is cold stays cold
        let bare = "M104 S0\nM83\nG1 X10 Y10 Z.2 F3000\n;TYPE:WALL-OUTER\nG1 X999 Y10 E9\n"; let r = run(bare); assert!(!r.known); assert_eq!(r.troubles.iter().map(|t| t.kind).collect::<Vec<_>>(), ["cold"]);
        assert_eq!(r.unchecked, ["plate", "height", "heat", "flow"]); assert_eq!(r.not_checked(), "Not checked: whether it fits on the plate, whether it is too tall, whether it gets too hot and whether the material melts fast enough. The file doesn't tell.");
        assert!(run(&file("")).unchecked.is_empty() && run(&file("")).not_checked().is_empty());
        let t = run(&file("").replace("; filament_max_volumetric_speed = 12,8\n", "")); assert_eq!(t.not_checked(), "Not checked: whether the material melts fast enough. The file doesn't tell.");
        // numbers and letters without sense do not stop it
        assert_eq!(kinds(&file("G1 Xabc E\nG1 X\nG1 X1e400 Y10\nG1 X20 Y10\n\u{fffd}\u{0}\nT99999999999999999999\nM104\nM104 S\nG2 X20 Y10 I0 J0 E.1")).iter().filter(|k| k.1).count(), 0);
    }

    #[test]
    fn cancel_and_printers_of_another_kind() {
        // the nozzle is 8 mm beside the place in the file
        let t = file("G1 X207 Y10 E3"); assert_eq!(kinds(&t), [("outside", false)]); assert!(kinds(&t.replace("; printable_height", "; extruder_offset = -8x0\n; printable_height")).is_empty());
        // a belt goes on without end, and its first lines lie below it
        let t = file("G1 Z-1.8\nG1 X20 E.5\nG1 Z462\nG1 X30 E.5"); assert_eq!(kinds(&t).len(), 2); assert!(kinds(&t.replace("; printable_height", "; belt_printer = 1\n; printable_height")).is_empty());
        // START_PRINT heats the nozzle, although the line before switched it off
        let t = file(""); let start = t.replacen("M104 S210\n", "M104 S0\nSTART_PRINT EXTRUDER_TEMP=210\n", 1); assert!(kinds(&start).is_empty()); assert_eq!(kinds(&start.replace("START_PRINT EXTRUDER_TEMP=210\n", "SET_VELOCITY_LIMIT ACCEL=1\n")), [("cold", true)]);
        assert!(check(Cursor::new("G1 X1 Y1\n".repeat(70000).as_bytes()), || false).unwrap().is_none());
    }

    #[test]
    fn as_json() {
        let j = run(&file("G1 X201 Y10 E3").replace("= Test", "= A \"b\\ c")).json();
        assert!(j.starts_with(r#"{"stop":false,"troubles":[{"kind":"outside","level":"look","stop":false,"count":1,"line":11,"layer":0,"x":201.000,"y":10.000,"z":0.200,"value":1.000,"limit":0.000,"role":"Outer wall","text":"Lines lie up to 1 mm beside the plate, 0.2 mm above it. Move the parts toward the middle.","set":null,"do":""}"#), "{j}");
        assert!(run(&file(";TYPE:Skirt\nG1 X211.09 Y10 E3")).json().contains(r#""text":"The skirt lies up to 11.1 mm beside the plate. Turn it off, or leave more room at the edge.","set":{"skirt_loops":"0"},"do":"No skirt"}"#));
        let says = |kind: &'static str, value: f64, limit: f64| Trouble { kind, stop: true, count: 1, line: 1, layer: 1, x: 0., y: 0., z: 2., value, limit, role: String::new() }.says().0;
        assert!(says("cold", 0., 190.).contains("is off while it prints, 2 mm above") && says("cold", 90., 190.).contains("only 90 °C") && says("above", 182.34, 180.).contains("182.3 mm tall, and this printer reaches only 180 mm") && says("below", -0.3, 0.).contains("0.3 mm below"));
        assert!(says("flow", 25.44, 12.).contains("25.4 mm³") && says("hot", 250., 230.).contains("up to 230 °C"));
        assert!(j.contains(r#""printer":"A \"b\\ c""#) && j.ends_with("}"), "{j}");
    }

    #[test]
    fn a_round_plate() {
        let round: String = (0..72).map(|i| { let a = f64::from(i) * std::f64::consts::TAU / 72.; format!("{:.3}x{:.3}", 100. * a.cos(), 100. * a.sin()) }).collect::<Vec<_>>().join(",");
        let t = |x: f64| file(&format!("G1 X{x} Y{x} E.5")).replace("0x0,200x0,200x200,0x200", &round);
        assert_eq!(kinds(&t(70.)), []); assert_eq!(kinds(&t(75.)), [("outside", false)]);
    }
}
