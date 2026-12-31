//! usage: core_paths limits FILE           flow and speed of every line against what printer and filament allow
//!        core_paths infill EVERY FILE...   how dense the infill is at which distance from the walls, loose ends, lines outside
//!        core_paths tight EVERY FILE...    the same, and a loose end is a fault
//!        core_paths where ROLE FILE...    on which layers and objects lines of this kind are, how long they are, and from where to where
//!        core_paths time FILE [Z...]    how long the moves take, worked out from the file alone, next to what the file says
//!        core_paths slower OLD NEW [Z...]  NEW draws exactly what OLD draws, and at each height nothing is faster; prints both speeds
mod file;
mod infill;
mod supports;
mod time;
use file::{File, Move, read};
use std::collections::BTreeMap;

fn open(path: &str) -> File {
    read(&std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}")))
}

/// Things that are wrong, by kind: how often, and the first place.
#[derive(Default)]
struct Faults(BTreeMap<String, (usize, String)>);
impl Faults {
    fn add(&mut self, kind: impl Into<String>, place: impl FnOnce() -> String) {
        let x = self.0.entry(kind.into()).or_insert_with(|| (0, place()));
        x.0 += 1;
    }
    fn end(self) -> ! {
        for (k, (n, p)) in &self.0 { println!("WRONG {k}: {n} times, first {p}") }
        println!("{}", if self.0.is_empty() { "all right" } else { "not right" });
        std::process::exit(i32::from(!self.0.is_empty()))
    }
}

fn place(f: &File, m: &Move) -> String {
    format!("line {} z {:.2} {} {:.1} mm", m.line, m.to[2], f.role(m), m.length)
}

fn limits(f: &File, bad: &mut Faults) {
    let filament = |k: &str| f.config.get(k).map(|v| v.split([',', ';']).map(|x| x.trim().parse::<f64>().unwrap_or(0.)).collect::<Vec<_>>()).unwrap_or_default();
    let (most, wide) = (filament("filament_max_volumetric_speed"), filament("filament_diameter"));
    let at = |l: &[f64], i: u16, d: f64| l.get(i as usize).or(l.first()).copied().unwrap_or(d);
    let fastest = [f.number("machine_max_speed_x"), f.number("machine_max_speed_y")].into_iter().flatten().fold(f64::INFINITY, f64::min);
    let hardest = f.number("machine_max_acceleration_extruding").unwrap_or(f64::INFINITY);
    let (mut flow, mut speed) = (0f64, 0f64);
    for m in f.moves.iter().filter(|m| m.role > 0 && m.length > 0. && f.role(m) != "Custom") {
        if m.e > 0. && m.speed > fastest * 1.001 { bad.add("faster than the printer", || format!("{} at {:.0} mm/s", place(f, m), m.speed)) }
        if m.e > 0. {
            let d = at(&wide, m.tool, 1.75);
            let q = m.e * std::f64::consts::PI * d * d / 4. / m.length * m.speed;
            // very short pieces have too few digits to tell
            if m.length > 1. { flow = flow.max(q); speed = speed.max(m.speed) }
            let limit = at(&most, m.tool, 0.);
            if limit > 0. && q > limit * 1.03 && m.length > 1. && !f.role(m).contains("ower") { bad.add("more than the filament melts", || format!("{} {q:.1} mm3/s of {limit}", place(f, m))) }
            if m.acceleration > hardest * 1.001 { bad.add("accelerates more than the printer", || format!("{} {}", place(f, m), m.acceleration)) }
            if !(m.speed > 0.) { bad.add("no speed", || place(f, m)) }
        }
    }
    println!("{} moves, {} layers, most flow {flow:.1} mm3/s, fastest line {speed:.0} mm/s, time {:.0} s", f.moves.len(), f.layers, f.time.unwrap_or(0.));
}

fn slower(old: &File, new: &File, at: &[f64], bad: &mut Faults) {
    // time marks and the fan may differ, as they follow the speeds
    let words = |l: &File| l.words.iter().filter(|s| !["M73", "M106", "M107"].iter().any(|w| s.starts_with(w))).cloned().collect::<Vec<_>>();
    let (a, b) = (words(old), words(new));
    if a != b {
        let i = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
        bad.add("says something else", || format!("entry {i} of {} and {}: {:?} and {:?}", a.len(), b.len(), a.get(i), b.get(i)));
    }
    if old.moves.len() != new.moves.len() { bad.add("another number of moves", || format!("{} and {}", old.moves.len(), new.moves.len())) }
    for (x, y) in old.moves.iter().zip(&new.moves) {
        // how much is pulled back before and how much during a wipe depends on the speed of the wipe
        let e = if x.e < 0. { 0.5 } else { 1e-9 };
        if x.to != y.to || x.center != y.center || (x.e - y.e).abs() > e { bad.add("draws something else", || format!("{} and line {}", place(old, x), y.line)); break }
    }
    // height -> role -> (fastest before, after, acceleration before, after)
    let mut table: BTreeMap<i64, BTreeMap<String, [f64; 4]>> = BTreeMap::new();
    for (x, y) in old.moves.iter().zip(&new.moves).filter(|(x, _)| x.role > 0) {
        if x.length <= 0. { continue }
        let role = if x.e > 0. { old.role(x).to_string() } else { "Travel".into() };
        if y.acceleration > x.acceleration + 0.5 { bad.add("more acceleration", || format!("{} {} instead of {}", place(new, y), y.acceleration, x.acceleration)) }
        // cooling stretches short layers to a time; then a line may gain a little when the moves between the lines take longer
        if y.speed > x.speed * 1.25 + 0.5 { bad.add("faster", || format!("{} {:.1} instead of {:.1}", place(new, y), y.speed, x.speed)) }
        let z = at.iter().copied().find(|z| (z - y.layer).abs() < 0.11).map(|z| (z * 1000.) as i64);
        if let Some(z) = z {
            let t = table.entry(z).or_default().entry(role).or_default();
            for (k, v) in [x.speed, y.speed, x.acceleration, y.acceleration].into_iter().enumerate() { t[k] = t[k].max(v) }
        }
    }
    for (z, roles) in table {
        let t: Vec<String> = roles.iter().map(|(r, v)| format!("{r} {:.0}->{:.0} mm/s {:.0}->{:.0}", v[0], v[1], v[2], v[3])).collect();
        println!("z {:>6.2}: {}", z as f64 / 1000., t.join(" | "));
    }
    let motion = |f: &File| time::by_layer(f).iter().map(|l| l.1).sum::<f64>();
    let (t, s) = ((old.time.unwrap_or(0.), new.time.unwrap_or(0.)), (motion(old), motion(new)));
    println!("time in the file {:.0} -> {:.0} s: {:+.0} s; moves alone, worked out here {:.0} -> {:.0} s: {:+.0} s", t.0, t.1, t.1 - t.0, s.0, s.1, s.1 - s.0);
    if (t.1 - t.0 - (s.1 - s.0)).abs() > 0.02 * s.1 { bad.add("the time in the file does not follow", || format!("{:+.0} s instead of {:+.0} s", t.1 - t.0, s.1 - s.0)) }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut bad = Faults::default();
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["limits", ref files @ ..] if !files.is_empty() => for f in files { print!("{}: ", f.rsplit('/').next().unwrap_or(f)); limits(&open(f), &mut bad) },
        ["infill" | "tight", every, ref files @ ..] if !files.is_empty() => for path in files {
            let f = open(path);
            let r = infill::look(&f, every.parse().unwrap_or(1));
            let bands: Vec<String> = r.by_distance.iter().filter(|(_, v)| v.1 > 0.).map(|(d, v)| format!("{:.0}: {:.0}", (*d as f64 + 0.5) * infill::BAND, 100. * v.0 / v.1)).collect();
            println!("{}: {} layers, {} lines, {:.1} m, {} of {} ends loose; % by mm from the walls: {}", path.rsplit('/').next().unwrap_or(path), r.layers, r.lines, r.length / 1000., r.loose.len(), r.ends, bands.join(" "));
            for line in &r.outside { bad.add("infill outside of the part", || format!("line {line}")) }
            if let Some((line, gap, p)) = r.loose.iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
                println!("  loosest end: line {line}, {gap:.2} mm from anything, at {:.2} {:.2} {:.2}", p[0], p[1], p[2]);
                if a[0] == "tight" { bad.add("loose ends of infill", || format!("{} of {}, line {line}, {gap:.2} mm", r.loose.len(), r.ends)) }
            }
        },
        ["where", role, ref files @ ..] if !files.is_empty() => for path in files {
            let f = open(path);
            let mut at: BTreeMap<(i64, u16), (f64, [f64; 4])> = BTreeMap::new();
            for m in f.moves.iter().filter(|m| m.e > 0. && m.length > 0. && f.role(m) == role) {
                let x = at.entry(((m.layer * 1000.).round() as i64, m.object)).or_insert((0., [f64::MAX, f64::MAX, f64::MIN, f64::MIN]));
                x.0 += m.length;
                for p in [m.from, m.to] { x.1 = [x.1[0].min(p[0]), x.1[1].min(p[1]), x.1[2].max(p[0]), x.1[3].max(p[1])] }
            }
            println!("{}: {role} on {} layers, {:.1} m", path.rsplit('/').next().unwrap_or(path), at.keys().map(|k| k.0).collect::<std::collections::BTreeSet<_>>().len(), at.values().map(|v| v.0).sum::<f64>() / 1000.);
            for ((z, o), (l, b)) in at.iter().take(12) { println!("  z {:.2} {}: {l:.0} mm, {:.1} x {:.1} at {:.1} {:.1}", *z as f64 / 1000., f.objects[*o as usize], b[2] - b[0], b[3] - b[1], b[0], b[1]) }
        },
        ["supports", ref files @ ..] if !files.is_empty() => for path in files {
            let r = supports::look(&open(path));
            let at = |k: f64| r.ends.get(((r.ends.len() as f64 - 1.) * k) as usize).copied().unwrap_or(0.);
            println!("{}: supports on {} layers, {:.1} m ({})", path.rsplit('/').next().unwrap_or(path), r.layers, r.meters, r.kinds.iter().map(|(k, v)| format!("{k} {v:.1}")).collect::<Vec<_>>().join(", "));
            println!("  {} ends below the part, {:.1} mm wide at the least, {:.1} in the middle, {:.1} at the most", r.ends.len(), at(0.), at(0.5), at(1.));
            if let Some((line, d)) = r.closest { println!("  closest to a line of the part: {d:.2} mm, line {line}"); if d < 0.25 { bad.add("supports in the part", || format!("line {line}: {d:.2} mm from a line of the part")) } }
            if let Some((line, d)) = r.hangs { println!("  farthest from everything below: {d:.2} mm, line {line}"); if d > 2. { bad.add("supports in the air", || format!("line {line}: {d:.2} mm beside everything below")) } }
        },
        // nothing of this kind may be printed in the air: air Bridge FILE...
        ["air", role, ref files @ ..] if !files.is_empty() => for path in files {
            println!("{}: farthest from everything printed before", path.rsplit('/').next().unwrap_or(path));
            for (kind, (line, d, m)) in supports::air(&open(path)) {
                println!("  {kind}: {d:.2} mm, line {line}; {m:.2} m farther than 0.6 mm");
                if kind == role && d > 0.6 { bad.add("printed in the air", || format!("{kind}, line {line}: {d:.2} mm")) }
            }
        },
        // what every filament prints how fast, over all layers but the first
        ["speeds", ref files @ ..] if !files.is_empty() => for path in files {
            let f = open(path);
            let first = f.moves.iter().filter(|m| m.e > 0. && m.length > 0.).map(|m| m.layer).fold(f64::MAX, f64::min);
            let mut at: BTreeMap<(u16, &str, u16), (f64, [f64; 4])> = BTreeMap::new();
            for m in f.moves.iter().filter(|m| m.e > 0. && m.length > 0. && m.layer > first + 0.001) {
                let x = at.entry((m.object, f.role(m), m.tool)).or_insert((0., [f64::MAX, 0., f64::MAX, 0.]));
                x.0 += m.length;
                x.1 = [x.1[0].min(m.speed), x.1[1].max(m.speed), x.1[2].min(m.acceleration), x.1[3].max(m.acceleration)];
            }
            println!("{}", path.rsplit('/').next().unwrap_or(path));
            for ((o, role, tool), (l, v)) in at { println!("  filament {} {} {role}: {:.2} m, {:.0} to {:.0} mm/s, {:.0} to {:.0} mm/s²", tool + 1, f.objects[o as usize], l / 1000., v[0], v[1], v[2], v[3]) }
        },
        ["time", path, ref z @ ..] => {
            let f = open(path);
            let l = time::by_layer(&f);
            println!("moves {:.0} s, waits written down {:.0} s, the file says {:.0} s", l.iter().map(|l| l.1).sum::<f64>(), f.waits, f.time.unwrap_or(0.));
            for z in z.iter().filter_map(|x| x.parse::<f64>().ok()) { println!("z {z}: {:.2} s", l.iter().filter(|l| (l.0 - z).abs() < 0.001).map(|l| l.1).sum::<f64>()) }
        }
        ["slower", old, new, ref z @ ..] => { let new = open(new); limits(&new, &mut bad); slower(&open(old), &new, &z.iter().filter_map(|x| x.parse().ok()).collect::<Vec<_>>(), &mut bad) }
        _ => { eprintln!("core_paths limits FILE... | infill EVERY FILE... | time FILE [Z...] | where ROLE FILE... | speeds FILE... | air ROLE FILE... | supports FILE... | slower OLD NEW [HEIGHT...]"); std::process::exit(2) }
    }
    bad.end()
}
