//! A vase, pot or pen holder from a curve drawn with a finger: the curve is its outline seen from the side, turned around the middle.
use crate::{Ask, Made, Part, Result, Say, form::{Field as Choose, Kind, plain}, go_on, mesh::{Mesh, Weld}};
use std::f64::consts::{PI, TAU};

/// Places on the curve, from the bottom to the top.
pub const POINTS: usize = 7;
/// Curves to start with: how wide at each place, as a share of the widest.
const CURVES: &[(&str, &str)] = &[
    ("Straight", "0.75,0.75,0.75,0.75,0.75,0.75,0.75"),
    ("Belly", "0.55,0.85,1,0.9,0.65,0.5,0.6"),
    ("Bottle", "0.9,1,0.95,0.7,0.35,0.3,0.35"),
    ("Bowl", "0.45,0.7,0.82,0.9,0.95,0.98,1"),
    ("Tulip", "0.6,0.75,0.68,0.55,0.62,0.8,1"),
    ("Hourglass", "1,0.8,0.62,0.55,0.62,0.8,1"),
];
const AROUND: Kind = Kind::Choice(&[("round", "Round"), ("flat", "Flat sides"), ("ribs", "Ribs")]);
const WALLS: Kind = Kind::Choice(&[("thick", "Thick wall"), ("one", "One line")]);
pub static VASE: [Choose; 11] = [
    Choose::new("Shape", "curve", "Draw its outline", Kind::Curve(CURVES), "0.55,0.85,1,0.9,0.65,0.5,0.6").note("Drag a finger along the side"),
    Choose::new("Shape", "height", "Height", Kind::Size(30.0, 300.0), "150"),
    Choose::new("Shape", "width", "Widest", Kind::Size(30.0, 250.0), "90"),
    Choose::new("Surface", "around", "Around", AROUND, "round"),
    Choose::new("Surface", "sides", "Sides", Kind::Count(3, 12), "6").when(&[("around", &["flat"])]),
    Choose::new("Surface", "ribs", "Ribs", Kind::Count(6, 48), "18").when(&[("around", &["ribs"])]),
    Choose::new("Surface", "deep", "Depth of the ribs", Kind::Size(0.4, 8.0), "2").when(&[("around", &["ribs"])]),
    Choose::new("Surface", "twist", "Twist", Kind::Slider(-360.0, 360.0, "°"), "0"),
    Choose::new("Walls", "walls", "Wall", WALLS, "thick").note("One line prints fast and lets light through"),
    Choose::new("Walls", "wall", "Thickness", Kind::Size(0.8, 5.0), "1.6").when(&[("walls", &["thick"])]),
    Choose::new("Walls", "floor", "Floor", Kind::Size(0.8, 10.0), "2").when(&[("walls", &["thick"])]).more(),
];

/// The smooth line through the places (Catmull-Rom), at a share `t` of the height.
fn along(p: &[f64], t: f64) -> f64 {
    let n = p.len() - 1;
    let x = (t.clamp(0.0, 1.0) * n as f64).min(n as f64 - 1e-9);
    let (i, f) = (x as usize, x - x.floor());
    let at = |k: isize| p[k.clamp(0, n as isize) as usize];
    let (a, b, c, d) = (at(i as isize - 1), at(i as isize), at(i as isize + 1), at(i as isize + 2));
    0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * b - a - 3.0 * c + d) * f * f * f)
}

pub fn vase(ask: &Ask) -> Result<Made> {
    let v = ask.values;
    let curve: Vec<f64> = v.text("curve").split(',').filter_map(|x| x.parse().ok()).collect();
    if curve.len() != POINTS { return Err(Say::new("This can't be chosen.")) }
    let (high, wide) = (v.number("height"), v.number("width"));
    let thick = v.text("walls") == "thick";
    let (wall, floor) = (if thick { v.number("wall") } else { 0.0 }, v.number("floor"));
    let (around, sides, ribs) = (v.text("around"), v.number("sides"), v.number("ribs"));
    let deep = if around == "ribs" { v.number("deep") } else { 0.0 };
    let flat = if around == "flat" { (PI / sides).cos() } else { 1.0 };
    let twist = v.number("twist").to_radians();
    // narrow enough places are kept open: room for the wall, the ribs and a finger's width
    let least = (wall + deep + 4.0) / flat;
    if least > wide / 2.0 { return Err(Say::new("This is too narrow for its wall and ribs.")) }
    let radius = |z: f64| (along(&curve, z / high) * wide / 2.0).clamp(least, wide / 2.0);
    // corners of flat sides stay sharp: a whole number of steps on each side
    let turns = match around { "flat" => sides as usize * 32, "ribs" => (ribs as usize * 10).max(160), _ => 160 };
    let levels = ((high / 0.8).ceil() as usize).clamp(40, 300);
    let shape = |a: f64| -> (f64, f64) {
        match around {
            "flat" => (flat / (a.rem_euclid(TAU / sides) - PI / sides).cos(), 0.0),
            "ribs" => (1.0, deep * 0.5 * ((ribs * a).cos() - 1.0)),
            _ => (1.0, 0.0),
        }
    };
    let mut w = Weld::with_room(2 * turns * levels);
    let ring = |w: &mut Weld, z: f64, less: f64| -> Vec<u32> {
        let (r, turned) = (radius(z), twist * z / high);
        (0..turns).map(|i| {
            let a = TAU * i as f64 / turns as f64;
            let (times, plus) = shape(a);
            let far = r * times + plus - less;
            let b = a + turned;
            w.corner([far * b.cos(), far * b.sin(), z])
        }).collect()
    };
    let band = |w: &mut Weld, low: &[u32], up: &[u32], out: bool| for i in 0..turns {
        let k = (i + 1) % turns;
        w.quad(if out { [low[i], low[k], up[k], up[i]] } else { [low[i], up[i], up[k], low[k]] });
    };
    // from the bottom up: outside, then (with a wall) inside
    let mut outer = ring(&mut w, 0.0, 0.0);
    let middle = w.corner([0.0, 0.0, 0.0]);
    for i in 0..turns { w.tri(middle, outer[(i + 1) % turns], outer[i]) }
    for k in 1..=levels {
        go_on(ask.job)?;
        let next = ring(&mut w, high * k as f64 / levels as f64, 0.0);
        band(&mut w, &outer, &next, true);
        outer = next;
    }
    let mut holds = 0.0;
    if thick {
        let mut inner = ring(&mut w, floor, wall);
        let middle = w.corner([0.0, 0.0, floor]);
        for i in 0..turns { w.tri(middle, inner[i], inner[(i + 1) % turns]) }
        for k in 1..=levels {
            go_on(ask.job)?;
            let z = floor + (high - floor) * k as f64 / levels as f64;
            let next = ring(&mut w, z, wall);
            band(&mut w, &inner, &next, false);
            inner = next;
            // the area inside: round it, then as flat sides and ribs take from it
            let r = radius(z) - wall - deep / 2.0;
            let shape = if around == "flat" { sides * (PI / sides).tan() * flat * flat } else { PI };
            holds += shape * r * r * (high - floor) / levels as f64;
        }
        for i in 0..turns { let k = (i + 1) % turns; w.quad([outer[i], outer[k], inner[k], inner[i]]) }
    } else {
        let middle = w.corner([0.0, 0.0, high]);
        for i in 0..turns { w.tri(middle, outer[i], outer[(i + 1) % turns]) }
    }
    let mesh: Mesh = w.mesh;
    let mut made = Made { parts: vec![Part { name: "Vase".into(), mesh, ..Part::default() }], ..Made::default() };
    if thick {
        made.notes.push(Say::new("Holds about %1% ml.").with(plain((holds / 1000.0 / 10.0).round() * 10.0, 0)));
    } else {
        // the slicer prints one line round and round, with a floor below
        made.settings = vec![("wall_loops", "1".into()), ("top_shell_layers", "0".into()), ("sparse_infill_density", "0%".into())];
        made.notes.push(Say::new("For a wall without a seam, switch on Spiral vase in the print settings."));
    }
    // how far it leans out, against the plumb line
    let lean = (0..levels).map(|k| { let z = high * k as f64 / levels as f64; (radius(z + high / levels as f64) - radius(z)) / (high / levels as f64) }).fold(0.0, f64::max);
    if lean > 1.2 { made.notes.push(Say::new("It leans out a lot in places: print it slowly, with good cooling.")) }
    Ok(made)
}
