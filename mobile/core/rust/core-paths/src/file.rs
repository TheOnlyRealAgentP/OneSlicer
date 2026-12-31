//! A print file as moves: what the printer does, whatever way the file says it (absolute or relative, arcs, the words of the firmware).
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Move {
    /// the line in the file, from 1
    pub line: usize,
    pub from: [f64; 3],
    pub to: [f64; 3],
    /// length in the plane, along the arc if it is one
    pub length: f64,
    /// filament in mm; negative: pulled back
    pub e: f64,
    /// mm/s and mm/s², 0: never set
    pub speed: f64,
    pub acceleration: f64,
    pub role: u16,
    pub object: u16,
    pub tool: u16,
    pub width: f64,
    pub height: f64,
    /// the Z the layer says it has
    pub layer: f64,
    /// middle of an arc
    pub center: Option<[f64; 2]>,
    pub clockwise: bool,
    /// the printer stood still before it: a wait, a change of filament
    pub after_stop: bool,
}

#[derive(Default)]
pub struct File {
    pub moves: Vec<Move>,
    pub roles: Vec<String>,
    pub objects: Vec<String>,
    pub config: HashMap<String, String>,
    /// all other lines
    pub words: Vec<String>,
    /// seconds, as the file itself says
    pub time: Option<f64>,
    pub layers: usize,
    /// seconds of waiting that are written down
    pub waits: f64,
}

impl File {
    pub fn number(&self, key: &str) -> Option<f64> {
        self.config.get(key)?.split([',', 'x']).next()?.trim().trim_end_matches('%').parse().ok()
    }
    pub fn role(&self, m: &Move) -> &str {
        &self.roles[m.role as usize]
    }
}

fn named(list: &mut Vec<String>, name: &str) -> u16 {
    list.iter().position(|x| x == name).unwrap_or_else(|| {
        list.push(name.into());
        list.len() - 1
    }) as u16
}

/// "1d 2h 3m 4s"
fn seconds(t: &str) -> Option<f64> {
    let mut s = 0.;
    for w in t.split_whitespace() {
        let (n, u) = w.split_at(w.len() - 1);
        s += n.parse::<f64>().ok()? * match u { "d" => 86400., "h" => 3600., "m" => 60., "s" => 1., _ => return None };
    }
    Some(s)
}

pub fn read(text: &str) -> File {
    let mut f = File::default();
    f.roles.push("Start".into());
    f.objects.push(String::new());
    let (mut at, mut e_at) = ([0f64; 3], 0f64);
    let (mut relative, mut e_relative) = (false, false);
    let (mut speed, mut acc, mut travel_acc) = (0., 0., 0.);
    let (mut role, mut object, mut tool) = (0u16, 0u16, 0u16);
    let (mut width, mut height, mut layer) = (0., 0., 0.);
    let (mut in_config, mut stopped) = (false, true);
    for (i, raw) in text.lines().enumerate() {
        let (code, comment) = raw.split_once(';').map_or((raw, None), |(a, b)| (a, Some(b.trim())));
        if let (Some(c), true) = (comment, code.trim().is_empty()) {
            if c.starts_with("CONFIG_BLOCK_START") { in_config = true }
            if c.starts_with("CONFIG_BLOCK_END") { in_config = false }
            if let Some((k, v)) = c.split_once(" = ").or_else(|| c.split_once(": ")) {
                if in_config || !f.config.contains_key(k.trim()) { f.config.insert(k.trim().into(), v.trim().into()); }
                if k.starts_with("estimated printing time (normal mode)") { f.time = seconds(v) }
                if let Some((_, t)) = c.split_once("total estimated time: ") { f.time = seconds(t) }
            }
            if let Some(t) = c.strip_prefix("TYPE:").or_else(|| c.strip_prefix("FEATURE: ")) { role = named(&mut f.roles, t) }
            else if let Some(t) = c.strip_prefix("WIDTH:").or_else(|| c.strip_prefix("LINE_WIDTH: ")) { width = t.parse().unwrap_or(width) }
            else if let Some(t) = c.strip_prefix("HEIGHT:").or_else(|| c.strip_prefix("LAYER_HEIGHT: ")) { height = t.parse().unwrap_or(height) }
            else if let Some(t) = c.strip_prefix("Z:").or_else(|| c.strip_prefix("Z_HEIGHT: ")) { layer = t.parse().unwrap_or(layer); f.layers += 1 }
            else if let Some(t) = c.strip_prefix("printing object ") { object = named(&mut f.objects, t) }
            else if c.starts_with("stop printing object") { object = 0 }
            else if let Some(t) = c.strip_prefix("start printing object, unique label id: ") { object = named(&mut f.objects, t) }
            continue;
        }
        let code = code.trim();
        if code.is_empty() { continue }
        let mut words = code.split_whitespace();
        let cmd = words.next().unwrap_or("");
        let args: Vec<&str> = words.collect();
        let arg = |c: char| args.iter().find(|a| a.starts_with(c)).and_then(|a| a[1..].parse::<f64>().ok());
        match cmd {
            "G90" => relative = false,
            "G91" => relative = true,
            "M82" => e_relative = false,
            "M83" => e_relative = true,
            "G92" => {
                for (k, c) in ['X', 'Y', 'Z'].iter().enumerate() { if let Some(v) = arg(*c) { at[k] = v } }
                if let Some(v) = arg('E') { e_at = v }
            }
            "M204" => {
                if let Some(v) = arg('S') { acc = v; travel_acc = v }
                if let Some(v) = arg('P') { acc = v }
                if let Some(v) = arg('T') { travel_acc = v }
                continue;
            }
            "SET_VELOCITY_LIMIT" => {
                if let Some(v) = args.iter().find_map(|a| a.strip_prefix("ACCEL=")).and_then(|v| v.parse().ok()) { acc = v; travel_acc = v }
                continue;
            }
            "G0" | "G1" | "G2" | "G3" => {
                if let Some(v) = arg('F') { speed = v / 60. }
                let from = at;
                let mut to = at;
                for (k, c) in ['X', 'Y', 'Z'].iter().enumerate() { if let Some(v) = arg(*c) { to[k] = if relative { at[k] + v } else { v } } }
                let e = arg('E').map_or(0., |v| if e_relative { v } else { v - e_at });
                if !e_relative { if let Some(v) = arg('E') { e_at = v } }
                let mut length = (to[0] - from[0]).hypot(to[1] - from[1]);
                let mut center = None;
                if cmd == "G2" || cmd == "G3" {
                    let c = [from[0] + arg('I').unwrap_or(0.), from[1] + arg('J').unwrap_or(0.)];
                    let r = (from[0] - c[0]).hypot(from[1] - c[1]);
                    let a = |p: [f64; 3]| (p[1] - c[1]).atan2(p[0] - c[0]);
                    let mut turn = if cmd == "G3" { a(to) - a(from) } else { a(from) - a(to) };
                    if turn <= 1e-9 { turn += std::f64::consts::TAU }
                    length = r * turn;
                    center = Some(c);
                }
                at = to;
                if length > 0. || e != 0. || to[2] != from[2] {
                    let print = e > 0. && length > 0.;
                    f.moves.push(Move { line: i + 1, from, to, length, e, speed, acceleration: if print { acc } else { travel_acc }, role, object, tool, width, height, layer, center, clockwise: cmd == "G2", after_stop: std::mem::take(&mut stopped) });
                }
                continue;
            }
            "G4" | "M400" | "G28" | "G29" | "M109" | "M190" | "M620" | "M621" => {
                stopped = true;
                // what the file itself says it waits
                f.waits += arg('S').unwrap_or(0.).max(0.) * f64::from(cmd == "G4" || cmd == "M400") + arg('P').unwrap_or(0.) / 1000. * f64::from(cmd == "G4" || cmd == "M400");
            }
            t if t.len() > 1 && t.starts_with('T') && t[1..].parse::<u16>().is_ok_and(|n| n < 100) => tool = t[1..].parse().unwrap_or(0),
            _ => {}
        }
        f.words.push(code.into());
    }
    f
}
