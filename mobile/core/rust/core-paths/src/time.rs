//! How long a file takes, worked out from the file alone: every move with its own acceleration, corners taken as fast as the jerk limits
//! allow (as Marlin does it), and speeds planned backward and forward so that each corner can be reached. Written without looking at the
//! engine's own calculation, to check it.
use crate::file::{File, Move};

struct Block {
    length: f64,
    cruise: f64,
    acceleration: f64,
    /// speeds of the axes when cruising: X, Y, Z, E
    axes: [f64; 4],
    /// for an arc: directions where it begins and where it ends
    ends: Option<[[f64; 2]; 2]>,
    entry: f64,
    layer: f64,
}

/// Seconds of motion for each layer (by its Z), with nothing for waiting and for changing filament.
pub fn by_layer(f: &File) -> Vec<(f64, f64)> {
    let of = |k: &str, d: f64| f.number(k).filter(|v| *v > 0.).unwrap_or(d);
    let jerk = ["x", "y", "z", "e"].map(|a| of(&format!("machine_max_jerk_{a}"), 10.));
    let fastest = ["x", "y", "z", "e"].map(|a| of(&format!("machine_max_speed_{a}"), 1e6));
    let hardest = ["x", "y", "z", "e"].map(|a| of(&format!("machine_max_acceleration_{a}"), 1e6));
    let (extruding, travel, back) = (of("machine_max_acceleration_extruding", 1e6), of("machine_max_acceleration_travel", 1e6), of("machine_max_acceleration_retracting", 1e6));
    let mut blocks: Vec<Block> = Vec::with_capacity(f.moves.len());
    let mut out: Vec<(f64, f64)> = vec![];
    let unit = |x: f64, y: f64| { let l = x.hypot(y); if l > 0. { [x / l, y / l] } else { [0., 0.] } };
    for m in &f.moves {
        // the printer has come to rest for some other reason
        if m.after_stop { settle(&mut blocks, &mut out) }
        let Some(b) = block(m, &fastest, &hardest, extruding, travel, back, unit) else { continue };
        let mut b = b;
        b.entry = corner(blocks.last(), &b, &jerk);
        blocks.push(b);
    }
    settle(&mut blocks, &mut out);
    out
}

#[allow(clippy::too_many_arguments)]
fn block(m: &Move, fastest: &[f64; 4], hardest: &[f64; 4], extruding: f64, travel: f64, back: f64, unit: impl Fn(f64, f64) -> [f64; 2]) -> Option<Block> {
    let dz = m.to[2] - m.from[2];
    let length = if m.length > 0. || dz != 0. { m.length.hypot(dz) } else { m.e.abs() };
    if !(length > 0.) || !(m.speed > 0.) { return None }
    let only_e = m.length == 0. && dz == 0.;
    // an arc goes in every direction; its ends say how it meets the others
    let ends = m.center.map(|c| {
        let at = |p: [f64; 3]| { let t = unit(p[0] - c[0], p[1] - c[1]); if m.clockwise { [t[1], -t[0]] } else { [-t[1], t[0]] } };
        [at(m.from), at(m.to)]
    });
    let flat = if ends.is_some() { [m.length, m.length] } else { [(m.to[0] - m.from[0]).abs(), (m.to[1] - m.from[1]).abs()] };
    let share = [flat[0] / length, flat[1] / length, dz.abs() / length, m.e.abs() / length];
    let cruise = (0..4).fold(m.speed, |v, a| if share[a] > 0. { v.min(fastest[a] / share[a]) } else { v });
    let set = if m.acceleration > 0. { m.acceleration } else { 1e6 };
    let limit = if only_e { back } else if m.e > 0. { set.min(extruding) } else if m.length > 0. && m.e == 0. { set.min(travel) } else { set.min(extruding) };
    let acceleration = (0..4).fold(limit, |v, a| if share[a] > 0. { v.min(hardest[a] / share[a]) } else { v });
    let way = |d: f64| d / length * cruise;
    Some(Block { length, cruise, acceleration, axes: [way(m.to[0] - m.from[0]), way(m.to[1] - m.from[1]), way(dz), way(m.e)], ends, entry: 0., layer: m.layer })
}

/// As fast as this corner can be taken: no axis changes its speed at once by more than its jerk.
fn corner(before: Option<&Block>, b: &Block, jerk: &[f64; 4]) -> f64 {
    let start = |x: &Block, k: usize| { let mut a = x.axes; if let Some(e) = x.ends { let v = x.cruise * if x.length > 0. { 1. } else { 0. }; a[0] = e[k][0] * v; a[1] = e[k][1] * v } a };
    let into = start(b, 0);
    // from rest
    let rest = (0..4).fold(b.cruise, |v, a| if into[a].abs() > jerk[a] { v.min(b.cruise * jerk[a] / into[a].abs()) } else { v });
    let Some(p) = before else { return rest };
    let v = p.cruise.min(b.cruise);
    let (x, y) = (start(p, 1).map(|s| s * v / p.cruise), into.map(|s| s * v / b.cruise));
    let share = (0..4).fold(1f64, |f, a| { let d = (x[a] - y[a]).abs(); if d > jerk[a] { f.min(jerk[a] / d) } else { f } });
    (v * share).max(rest.min(v))
}

/// Plans what is waiting, ends at rest, and adds the times to their layers.
fn settle(blocks: &mut Vec<Block>, out: &mut Vec<(f64, f64)>) {
    let mut next = 0f64;
    for b in blocks.iter_mut().rev() {
        b.entry = b.entry.min((next * next + 2. * b.acceleration * b.length).sqrt());
        next = b.entry;
    }
    if let Some(b) = blocks.first_mut() { b.entry = 0. }
    for i in 0..blocks.len() {
        let (v0, a, l, v) = { let b = &blocks[i]; (b.entry, b.acceleration, b.length, b.cruise) };
        let most = (v0 * v0 + 2. * a * l).sqrt();
        let v1 = if i + 1 < blocks.len() { let e = &mut blocks[i + 1].entry; *e = e.min(most); *e } else { 0. };
        let top = v.min(((2. * a * l + v0 * v0 + v1 * v1) / 2.).sqrt()).max(v0).max(v1);
        let (up, down) = ((top * top - v0 * v0) / (2. * a), (top * top - v1 * v1) / (2. * a));
        let t = (top - v0) / a + (top - v1) / a + (l - up - down).max(0.) / top;
        let z = blocks[i].layer;
        match out.last_mut() { Some(o) if o.0 == z => o.1 += t, _ => out.push((z, t)) }
    }
    blocks.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::read;
    const HEAD: &str = "; CONFIG_BLOCK_START\n; machine_max_jerk_x = 10\n; machine_max_jerk_y = 10\n; machine_max_jerk_z = 1\n; machine_max_jerk_e = 100\n; CONFIG_BLOCK_END\nG90\nM83\nM204 S1000\n;Z:0.2\n";
    fn time(g: &str) -> f64 { by_layer(&read(&format!("{HEAD}{g}"))).iter().map(|l| l.1).sum() }
    fn near(a: f64, b: f64) { assert!((a - b).abs() < 1e-6, "{a} instead of {b}") }

    #[test]
    fn worked_out_by_hand() {
        // from rest to 100 mm/s: 0.1 s and 5 mm, the same at the end, 90 mm at full speed
        near(time("G1 X100 F6000"), 1.1);
        // too short to get there: sqrt(1000 * 2) mm/s in the middle
        near(time("G1 X2 F6000"), 2. * (2000f64).sqrt() / 1000.);
        // straight on: the seam costs nothing
        near(time("G1 X40 F6000\nG1 X100"), 1.1);
        // a right angle: no axis may jump by more than 10 mm/s
        near(time("G1 X100 F6000\nG1 Y100"), 2. * (0.1 + 0.09 + (100. - 5. - (10000. - 100.) / 2000.) / 100.));
        // back: each side may stop and start at 10 mm/s, as the firmware has it
        near(time("G1 X100 F6000\nG1 X0"), 2. * (0.1 + 0.09 + (100. - 5. - (10000. - 100.) / 2000.) / 100.));
        // less acceleration, longer
        near(time("M204 S500\nG1 X100 F6000"), 1.2);
        // a wait in between is a stop
        near(time("G1 X40 F6000\nG4 P100\nG1 X100"), 0.2 + 0.3 + 0.2 + 0.5);
        // half a circle of radius 50
        near(time("G1 F6000\nG2 X100 Y0 I50 J0"), 0.2 + (50. * std::f64::consts::PI - 10.) / 100.);
    }
}
