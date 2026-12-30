//! The parts on the pretend plate. Own drawings, made the way such parts are designed: outlines given thickness, bores,
//! counterbores, fillets and chamfers.
use super::math::*;
use std::f32::consts::{PI, TAU};

/// What a part is: a distance function around its own origin (middle of its footprint, on the plate), and its box.
pub struct Part {
    pub dist: fn(V) -> f32,
    pub lo: V,
    pub hi: V,
    /// how far a step may trust the distance (1 for exact ones)
    pub trust: f32,
    /// where supports stand: from, to, radius at both ends
    pub supports: &'static [(V, V, f32, f32)],
    /// the faces supports carry, as boxes (middle, half size)
    pub carried: &'static [(V, V)],
}

pub fn part(name: &str) -> Option<Part> {
    Some(match name {
        "bracket" => Part { dist: bracket, lo: v(-46., -29., 0.), hi: v(63., 29., 67.), trust: 0.78, supports: BRACKET_SUPPORTS, carried: BRACKET_CARRIED },
        "bracket-flat" => Part { dist: |p| bracket(v(p.x, -p.z + 29., p.y + 33.)), lo: v(-46., -34., 0.), hi: v(63., 34., 58.), trust: 0.78, supports: &[], carried: &[] },
        "impeller" => Part { dist: impeller, lo: v(-43., -43., 0.), hi: v(43., 43., 37.), trust: 0.85, supports: &[], carried: &[] },
        "clip" => Part { dist: clip, lo: v(-17., -8., 0.), hi: v(17., 14., 12.), trust: 0.95, supports: &[], carried: &[] },
        "spacer" => Part { dist: spacer, lo: v(-13., -13., 0.), hi: v(13., 13., 16.), trust: 0.95, supports: &[], carried: &[] },
        "plate" => Part { dist: plate, lo: v(-41., -26., 0.), hi: v(41., 26., 29.), trust: 0.95, supports: &[], carried: &[] },
        "plate-solid" => Part { dist: plate_solid, lo: v(-41., -26., 0.), hi: v(41., 26., 13.), trust: 0.95, supports: &[], carried: &[] },
        "housing" => Part { dist: housing, lo: v(-52., -37., 0.), hi: v(52., 37., 33.), trust: 0.9, supports: &[], carried: &[] },
        _ => return None,
    })
}

const BRACKET_CARRIED: &[(V, V)] = &[(v(43., 0., 45.7), v(16.5, 11.5, 0.3))];
const BRACKET_SUPPORTS: &[(V, V, f32, f32)] = &[
    (v(56., -7., 0.), v(54., -7., 22.), 3.4, 2.4),
    (v(54., -7., 22.), v(55., -8., 45.4), 2.4, 1.0),
    (v(54., -7., 24.), v(47., -9., 45.4), 1.8, 0.9),
    (v(54., -7., 26.), v(50., -2., 45.4), 1.7, 0.9),
    (v(56., 8., 0.), v(54., 7., 22.), 3.4, 2.4),
    (v(54., 7., 22.), v(55., 8., 45.4), 2.4, 1.0),
    (v(54., 7., 24.), v(47., 9., 45.4), 1.8, 0.9),
    (v(54., 7., 26.), v(50., 3., 45.4), 1.7, 0.9),
    (v(38., 0., 8.), v(38., 0., 26.), 3.0, 2.2),
    (v(38., 0., 26.), v(38., -8., 45.4), 2.0, 0.9),
    (v(38., 0., 26.), v(38., 8., 45.4), 2.0, 0.9),
    (v(38., 0., 28.), v(41., 0., 45.4), 1.8, 0.9),
    (v(38., 0., 28.), v(33., 0., 45.4), 1.8, 0.9),
];

/// a bearing block with an arm for a sensor: 90 x 56 mm foot, bore 26 mm, arm 46 mm above the plate
fn bracket(p: V) -> f32 {
    let V { x, y, z } = p;
    let foot = slab(rect(x, y, 45., 28., 8.), z - 4., 4., 0.8);
    // the web: straight flanks that touch the round bearing seat
    const SEAT: (f32, f32) = (0., 40.);
    let round = len2(x - SEAT.0, z - SEAT.1) - 22.;
    let flank = polygon(x, z, &[(-34., 4.), (34., 4.), (19.42, 50.34), (-19.42, 50.34)]);
    let web = slab(round.min(flank), y, 7., 0.6);
    let seat = slab(round, y, 16., 1.0);
    let mut d = fillet(foot, web, 4.);
    d = fillet(d, seat, 2.);
    // ribs, front and back
    for sx in [-1., 1.] {
        let r = slab(polygon(y.abs(), z, &[(6., 6.), (23., 6.), (6., 27.)]), x - sx * 22., 3., 0.5);
        d = fillet(d, r, 2.);
    }
    // the arm
    let arm = slab(rect(x - 34., y, 28., 14., 13.5), z - 49., 3., 0.6);
    d = fillet(d, arm, 2.);
    // the oil cup on top
    d = fillet(d, slab(len2(x, y) - 7., z - 61., 5., 0.6), 2.);
    // bore, bearing seat, oil hole, arm hole and slot
    let bore = len2(x - SEAT.0, z - SEAT.1);
    d = cut_chamfer(d, bore - 13., 0.8);
    d = cut(d, (bore - 17.5).max(y + 5.));
    d = cut(d, (len2(x, y) - 2.4).max(45. - z));
    d = cut_chamfer(d, len2(x - 50., y) - 4.2, 0.6);
    d = cut_chamfer(d, rect(x - 33., y, 7., 2.6, 2.6).max(40. - z), 0.4);
    // the foot's screw holes
    let hole = len2(x.abs() - 36., y.abs() - 19.);
    d = cut_chamfer(d, hole - 3.3, 0.4);
    cut(d, (hole - 6.).max(4. - z))
}

/// a compressor wheel, 84 mm across
fn impeller(p: V) -> f32 {
    let r = len2(p.x, p.y).max(1e-4);
    let z = p.z;
    // the hub: a curve from the rim up to the nose
    let k = (r / 42.).min(1.2);
    let hub_z = 3. + 31. * (1. - k).max(0.).powf(1.9);
    let slope = 31. * 1.9 * (1. - k).max(0.).powf(0.9) / 42.;
    let hub = ((z - hub_z) / (1. + slope * slope).sqrt()).max(-z).max(r - 42.);
    let nose = slab(r - 8., z - 18., 18., 1.);
    let mut d = fillet(hub, nose, 1.5);
    // blades: swept back at the rim, leaning forward at the inlet; every second one starts later
    let up = ((z - 3.) / 31.).clamp(0., 1.);
    let sweep = 0.95 * (r / 42.).powi(2) - 0.75 * up;
    let slope_r = 2. * 0.95 * r / (42. * 42.) * r;
    let slope_z = 0.75 / 31. * r;
    let along = (1. + slope_r * slope_r + slope_z * slope_z).sqrt();
    let turn = p.y.atan2(p.x) - sweep;
    let step = TAU / 14.;
    // the outer edge of the blades
    let tip = polygon(r, z, &[(6., 1.), (42., 1.), (42., 9.), (36., 13.), (29.5, 22.), (27., 34.), (6., 34.)]);
    // the blades on both sides of the point: they are not equally tall, so the nearer one is not always the next one
    let first = (turn / step).floor();
    for i in [first, first + 1.] {
        let off = turn - i * step;
        let short = (i as i32).rem_euclid(2) == 1;
        let blade = (off.abs() * r) / along - (0.55 + 0.45 * (1. - up));
        d = d.min(blade.max(tip).max(if short { z - 22. } else { z - 34. }));
    }
    cut_chamfer(d, r - 3., 0.5)
}

/// a clip for a 12 mm cable, printed lying on its side
fn clip(p: V) -> f32 {
    let (x, y) = (p.x, p.y - 4.);
    let ring = (len2(x, y) - 7.6).abs() - 1.5;
    let gap = polygon(x, y, &[(0., 0.), (-7., 12.), (7., 12.)]);
    let foot = rect(x, y + 10., 16., 1.8, 1.2);
    let mut o = fillet(cut(ring, gap), foot, 2.);
    for s in [-1., 1.] {
        let a = 0.53f32;
        o = o.min(len2(x - s * a.sin() * 7.6, y - a.cos() * 7.6) - 1.9);
    }
    slab(o, p.z - 6., 6., 0.4)
}

fn spacer(p: V) -> f32 {
    let r = len2(p.x, p.y);
    let six = (0..3).map(|i| { let a = i as f32 * PI / 3.; (p.x * a.cos() + p.y * a.sin()).abs() }).fold(0., f32::max) - 10.5;
    let d = slab(six, p.z - 4., 4., 0.8).min(slab(r - 8., p.z - 8., 8., 0.8));
    cut_chamfer(d, r - 4.2, 0.6)
}

/// what the Easy design screen builds: a plate, a round boss on it, a hole through both, four screw holes
fn plate(p: V) -> f32 {
    let boss = slab(len2(p.x - 14., p.y) - 15., p.z - 14., 14., 0.6);
    let d = plate_solid(p).min(boss);
    cut_chamfer(d, len2(p.x - 14., p.y) - 8., 0.6)
}

fn plate_solid(p: V) -> f32 {
    let d = slab(rect(p.x, p.y, 40., 25., 6.), p.z - 6., 6., 0.6);
    cut_chamfer(d, len2(p.x.abs() - 33., p.y.abs() - 18.) - 2.75, 0.4)
}

/// an electronics housing: thin walls, ribs, screw posts, cooling slots
fn housing(p: V) -> f32 {
    let V { x, y, z } = p;
    let o = rect(x, y, 50., 35., 7.);
    let mut d = slab(o, z - 16., 16., 0.8);
    d = cut(d, (o + 2.4).max(2.4 - z));
    // posts for the lid
    let post = len2(x.abs() - 42.5, y.abs() - 27.5);
    d = d.min(slab(post - 4.6, z - 14., 14., 0.));
    d = cut(d, (post - 1.6).max(10. - z));
    // stand-offs for the board
    let so = len2(x.abs() - 28., y.abs() - 18.);
    d = d.min(slab(so - 3.2, z - 4., 4., 0.));
    d = cut(d, (so - 1.2).max(2.4 - z));
    // cooling slots in the floor, plugs in the wall
    let k = (x / 7.).round().clamp(-2., 2.);
    d = cut(d, rect(x - k * 7., y, 1.5, 13., 1.5));
    d = cut(d, rect(x + 26., z - 16., 9., 5.5, 1.).max(-(y + 25.)).max(y + 25. - 50.).max(y));
    d = cut(d, rect(x - 18., z - 15., 6., 4., 1.).max(y));
    d
}
