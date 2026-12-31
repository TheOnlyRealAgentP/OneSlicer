//! Bins and base plates that work with Gridfinity, the open storage system by Zack Freedman (2022): boxes on a grid of 42 mm that stand in a plate and on
//! each other.
//! Everything here is made anew from the published measures (gridfinity.xyz/specification and the "Gridfinity Design Reference" by willtree8), so that
//! bins and plates from elsewhere fit:
//!
//! - a bin is 0.5 mm smaller than its places, its corners have a radius of 3.75 mm, and one unit of height is 7 mm
//! - its foot goes in below: 2.15 mm at 45 degrees, 1.8 mm straight, 0.8 mm at 45 degrees, 4.75 mm in all
//! - the edge to stack on is the same the other way round: 0.7 mm, 1.8 mm, 1.9 mm, 4.4 mm in all
//! - the plate has 0.7 mm, 1.8 mm, 2.15 mm
//! - magnets of 6 x 2 mm lie in holes of 6.5 mm, 8 mm from the sides of the bin, with a hole for an M3 screw behind them
use crate::{Ask, Made, Part, Result, Say, field::Rings, form::{Field, Kind}, go_on, press::no_way, stack::{Piece, stack}};
use solidkit::{Vec2, vec2};
use std::f64::consts::PI;

pub const PLACE: f64 = 42.0;
pub const UNIT: f64 = 7.0;
/// Outlines that end at the same place at the same height keep so far apart: nobody sees it, and it is clear which one is outside.
const CLEAR: f64 = 0.01;
/// the gap on each side of a bin
const GAP: f64 = 0.25;
/// height and how far it lies inside of the bin's side
const FOOT: [(f64, f64); 4] = [(0.0, 2.95), (0.8, 2.15), (2.6, 2.15), (4.75, CLEAR)];
/// the same for the edge on top, from the height of the bin upwards
const LIP: [(f64, f64); 4] = [(0.0, 2.6), (0.7, 1.9), (2.5, 1.9), (4.4, 0.0)];
const PLATE: [(f64, f64); 4] = [(0.0, 2.85), (0.7, 2.15), (2.5, 2.15), (4.65, 0.0)];
/// Sharp edges become so wide, for a nozzle can't draw less.
const EDGE: f64 = 0.2;
const MAGNET: (f64, f64) = (6.5, 2.4);
const SCREW: f64 = 3.0;
/// from the middle of a place to the middle of a magnet
const TO_MAGNET: f64 = 13.0;

const BIN: &[(&str, &[&str])] = &[("what", &["bin"])];
const BASE: &[(&str, &[&str])] = &[("what", &["plate"])];
const PLACES: &[(&str, &[&str])] = &[("what", &["plate"]), ("by", &["places"])];
pub static FIELDS: [Field; 18] = [
    Field::new("What", "what", "What", Kind::Choice(&[("bin", "Bin"), ("plate", "Base plate")]), "bin"),
    Field::new("Size", "by", "Size", Kind::Choice(&[("places", "By units"), ("drawer", "For a drawer")]), "places").note("One unit is 42 mm").when(BASE),
    Field::new("Size", "x", "Units wide", Kind::Count(1, 10), "2").note("One unit is 42 mm").when(BIN),
    Field::new("Size", "y", "Units deep", Kind::Count(1, 10), "1").when(BIN),
    Field::new("Size", "columns", "Units wide", Kind::Count(1, 10), "4").when(PLACES),
    Field::new("Size", "rows", "Units deep", Kind::Count(1, 10), "3").when(PLACES),
    Field::new("Size", "wide", "Width of the drawer", Kind::Size(42.0, 450.0), "200").when(&[("what", &["plate"]), ("by", &["drawer"])]),
    Field::new("Size", "deep", "Depth of the drawer", Kind::Size(42.0, 450.0), "200").when(&[("what", &["plate"]), ("by", &["drawer"])]),
    Field::new("Size", "z", "Height", Kind::Count(2, 20), "6").note("In units of 7 mm").when(BIN),
    Field::new("Inside", "across", "Compartments across", Kind::Count(1, 12), "1").when(BIN),
    Field::new("Inside", "back", "Compartments deep", Kind::Count(1, 12), "1").when(BIN),
    Field::new("Inside", "label", "Ledge for a label", Kind::Switch, "off").note("At the back of each compartment").when(BIN),
    Field::new("Inside", "wall", "Walls", Kind::Size(0.8, 2.4), "1.2").when(BIN).more(),
    Field::new("Inside", "thin", "Walls between the compartments", Kind::Size(0.8, 4.0), "1.2").when(BIN).more(),
    Field::new("Inside", "soft", "Round at the floor", Kind::Switch, "on").note("Small things come out easier").when(BIN).more(),
    Field::new("Edges", "lip", "Stackable", Kind::Switch, "on").note("An edge on top that holds the next bin").when(BIN),
    Field::new("Edges", "magnets", "Holes for magnets", Kind::Switch, "off").note("6 × 2 mm, four for each unit"),
    Field::new("Edges", "screws", "Holes for M3 screws", Kind::Switch, "off").when(&[("magnets", &["on"])]).more(),
];

/// Left, right, front, back.
type Sides = [f64; 4];
/// Points of a quarter of a circle; every rectangle has as many, so that they can be joined.
const ROUND: usize = 6;
fn rectangle(s: Sides, r: f64) -> Vec<Vec2> {
    let [l, rt, f, b] = s;
    let r = r.min((rt - l) / 2.0 - 0.01).min((b - f) / 2.0 - 0.01).max(0.05);
    let mut out = Vec::with_capacity(4 * (ROUND + 1));
    for (n, c) in [vec2(rt - r, b - r), vec2(l + r, b - r), vec2(l + r, f + r), vec2(rt - r, f + r)].into_iter().enumerate() {
        for i in 0..=ROUND { let (s, k) = turn(n * ROUND + i, 4 * ROUND); out.push(at(c + vec2(k, s) * r)) }
    }
    out
}
/// A hole: its straight sides touch the circle from outside, so that what goes in fits.
fn circle(c: Vec2, r: f64) -> Vec<Vec2> {
    let r = r / (PI / 32.0).cos();
    (0..32).map(|i| { let (s, k) = turn(i, 32); at(c + vec2(k, s) * r) }).collect()
}
fn turn(i: usize, n: usize) -> (f64, f64) {
    (2.0 * PI * i as f64 / n as f64).sin_cos()
}
/// (as the finished body will have it)
fn at(p: Vec2) -> Vec2 {
    vec2(f64::from(p.x as f32), f64::from(p.y as f32))
}

/// Something that goes from one height to another and has a ring at each height between: a foot, a room, a hole. Between two of its heights the ring
/// changes evenly.
struct Shape<'a> {
    heights: Vec<f64>,
    ring: Box<dyn Fn(f64) -> Vec<Vec2> + 'a>,
    hole: bool,
}
/// What is between two values of a list of (height, value).
fn between(l: &[(f64, f64)], z: f64) -> f64 {
    let Some(i) = l.iter().position(|p| p.0 >= z) else { return l.last().map_or(0.0, |p| p.1) };
    if i == 0 { return l[0].1 }
    let (a, b) = (l[i - 1], l[i]);
    if b.0 - a.0 < 1e-9 { b.1 } else { a.1 + (b.1 - a.1) * (z - a.0) / (b.0 - a.0) }
}
fn built(shapes: &[Shape]) -> Option<crate::mesh::Mesh> {
    let mut all: Vec<f64> = shapes.iter().flat_map(|s| s.heights.iter().copied()).collect();
    all.sort_by(f64::total_cmp);
    all.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let pieces: Vec<Piece> = all.windows(2).map(|w| {
        let (mut low, mut high) = (Rings::new(), Rings::new());
        for s in shapes {
            let (from, to) = (s.heights[0], s.heights[s.heights.len() - 1]);
            if w[0] < from - 1e-6 || w[1] > to + 1e-6 { continue }
            for (z, out) in [(w[0], &mut low), (w[1], &mut high)] { let mut r = (s.ring)(z); if s.hole { r.reverse() } out.push(r) }
        }
        Piece { rings: low, to: Some(high), top: w[1] }
    }).collect();
    stack(all[0], &pieces)
}

fn holes<'a>(nx: usize, ny: usize, corner: Vec2, z: f64, up: f64, screws: bool) -> Vec<Shape<'a>> {
    let mut out = Vec::new();
    for i in 0..nx { for j in 0..ny { for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let c = corner + vec2((i as f64 + 0.5) * PLACE + a * TO_MAGNET, (j as f64 + 0.5) * PLACE + b * TO_MAGNET);
        out.push(Shape { heights: vec![z, z + MAGNET.1], ring: Box::new(move |_| circle(c, MAGNET.0 / 2.0)), hole: true });
        if screws { out.push(Shape { heights: vec![z + MAGNET.1, z + up], ring: Box::new(move |_| circle(c, SCREW / 2.0)), hole: true }) }
    } } }
    out
}

pub fn grid(a: &Ask) -> Result<Made> {
    if a.values.text("what") == "plate" { plate(a) } else { bin(a) }
}

fn bin(a: &Ask) -> Result<Made> {
    let v = a.values;
    let n = |k: &str| v.number(k).max(1.0) as usize;
    let (nx, ny, rx, ry) = (n("x"), n("y"), n("across"), n("back"));
    let high = v.number("z") * UNIT;
    let (wall, thin) = (v.number("wall"), v.number("thin"));
    let (w, d) = (nx as f64 * PLACE - 2.0 * GAP, ny as f64 * PLACE - 2.0 * GAP);
    let all = [-w / 2.0, w / 2.0, -d / 2.0, d / 2.0];
    let corner = vec2(-w / 2.0 - GAP, -d / 2.0 - GAP);
    let lip = v.on("lip");
    let r = 3.75;
    let mut shapes = Vec::new();
    for i in 0..nx { for j in 0..ny {
        let (x, y) = (corner.x + i as f64 * PLACE + GAP, corner.y + j as f64 * PLACE + GAP);
        shapes.push(Shape { heights: FOOT.iter().map(|f| f.0).collect(), ring: Box::new(move |z| { let o = between(&FOOT, z); rectangle([x + o, x + PLACE - 2.0 * GAP - o, y + o, y + PLACE - 2.0 * GAP - o], r - o) }), hole: false });
    } }
    if v.on("magnets") { shapes.extend(holes(nx, ny, corner, 0.0, 6.0, v.on("screws"))) }
    // from the feet up to where the edge begins; the edge ends a little below its sharp point
    let sharp = LIP[3].0 - EDGE;
    let top = if lip { high + sharp } else { high };
    shapes.push(Shape { heights: vec![FOOT[3].0, UNIT, high, top], ring: Box::new(move |_| rectangle(all, r)), hole: false });
    // the wall comes in at 45 degrees below the edge, so that nothing hangs over
    let most = LIP[0].1.max(wall);
    let side: Vec<(f64, f64)> = if lip && most > wall { vec![(UNIT, wall), (high - 1.2 - (most - wall), wall), (high - 1.2, most), (high, most)] } else { vec![(UNIT, wall), (high, wall)] };
    let (inx, iny) = ((w - 2.0 * wall - (rx - 1) as f64 * thin) / rx as f64, (d - 2.0 * wall - (ry - 1) as f64 * thin) / ry as f64);
    if inx < 6.0 || iny < 6.0 { return Err(Say::new("These are too many compartments for this size.")) }
    // the ledge for a label: 12 mm deep, less in a small room, on a slope that prints without support
    let tab = if v.on("label") { (iny - 10.0).min(12.0) } else { 0.0 };
    if v.on("label") && (tab < 5.0 || high - UNIT < tab + 6.0) { return Err(Say::new("There is no room for a label. Make it higher or deeper, or leave the label out.")) }
    let shelf = [(UNIT, 0.0), (high - 1.0 - tab, 0.0), (high - 1.0, tab), (high, tab)];
    // a quarter of a circle where the walls meet the floor
    let soft = if v.on("soft") { 2.8f64.min((high - UNIT) / 3.0).min(inx.min(iny) / 4.0) } else { 0.0 };
    let bowl: Vec<(f64, f64)> = if soft > 0.0 { (0..=6).map(|i| { let (s, c) = turn(i, 24); (UNIT + soft * (1.0 - c), soft * (1.0 - s)) }).collect() } else { vec![(UNIT, 0.0)] };
    let mut heights: Vec<f64> = side.iter().map(|p| p.0).chain(bowl.iter().map(|p| p.0)).collect();
    if tab > 0.0 { heights.extend(shelf.iter().map(|p| p.0)) }
    heights.sort_by(f64::total_cmp);
    if heights.iter().any(|z| *z < UNIT - 1e-9) { return Err(no_way()) }
    for i in 0..rx { for j in 0..ry {
        go_on(a.job)?;
        let (x, y) = (all[0] + wall + i as f64 * (inx + thin), all[2] + wall + j as f64 * (iny + thin));
        let (side, bowl, first, last) = (side.clone(), bowl.clone(), (i == 0, j == 0), (i + 1 == rx, j + 1 == ry));
        shapes.push(Shape { heights: heights.clone(), hole: true, ring: Box::new(move |z| {
            let (more, b) = (between(&side, z) - wall, between(&bowl, z));
            let come = |at_wall: bool| b + if at_wall { more } else { 0.0 };
            let tab = if tab > 0.0 { between(&shelf, z) } else { 0.0 };
            rectangle([x + come(first.0), x + inx - come(last.0), y + come(first.1), y + iny - come(last.1).max(b + tab)], (r - wall).max(1.0) - more.min(1.6))
        }) });
    } }
    if lip {
        let l: Vec<(f64, f64)> = LIP.iter().map(|p| (high + p.0.min(sharp), if p.0 > sharp { EDGE } else { p.1 })).map(|p| if p.0 == high { (p.0, most - CLEAR) } else { p }).collect();
        shapes.push(Shape { heights: l.iter().map(|p| p.0).collect(), hole: true, ring: Box::new(move |z| { let o = between(&l, z); rectangle([all[0] + o, all[1] - o, all[2] + o, all[3] - o], r - o) }) });
    }
    let mesh = built(&shapes).ok_or_else(no_way)?;
    let mut made = Made { parts: vec![Part { name: "Bin".into(), mesh, ..Default::default() }], ..Default::default() };
    made.notes.push(credit());
    if v.on("magnets") { made.notes.push(Say::new("Glue the magnets in, all with the same side up.")) }
    Ok(made)
}

fn plate(a: &Ask) -> Result<Made> {
    let v = a.values;
    let drawer = v.text("by") == "drawer";
    let (wide, deep) = if drawer { (v.number("wide") - 0.5, v.number("deep") - 0.5) } else { (v.number("columns") * PLACE, v.number("rows") * PLACE) };
    let (nx, ny) = (((wide + 0.5) / PLACE + 1e-6).floor().max(1.0) as usize, ((deep + 0.5) / PLACE + 1e-6).floor().max(1.0) as usize);
    let (wide, deep) = (wide.max(nx as f64 * PLACE), deep.max(ny as f64 * PLACE));
    let floor = if v.on("magnets") { 3.4 } else { 0.0 };
    let top = floor + PLATE[3].0 - EDGE;
    let all = [-wide / 2.0, wide / 2.0, -deep / 2.0, deep / 2.0];
    let corner = vec2(-(nx as f64) * PLACE / 2.0, -(ny as f64) * PLACE / 2.0);
    let mut shapes = vec![Shape { heights: vec![0.0, top], ring: Box::new(move |_| rectangle(all, 4.0)), hole: false }];
    for i in 0..nx { for j in 0..ny {
        go_on(a.job)?;
        let (x, y) = (corner.x + i as f64 * PLACE, corner.y + j as f64 * PLACE);
        shapes.push(Shape { heights: PLATE[..3].iter().map(|p| floor + p.0).chain([top]).collect(), hole: true, ring: Box::new(move |z| { let o = between(&PLATE, z - floor); rectangle([x + o, x + PLACE - o, y + o, y + PLACE - o], 4.0 - o) }) });
    } }
    if floor > 0.0 {
        // open towards the bin, with a millimeter below
        for h in holes(nx, ny, corner, floor - MAGNET.1, 0.0, false) { shapes.push(h) }
        if v.on("screws") { for h in holes(nx, ny, corner, 0.0, 0.0, false) { let ring = h.ring; shapes.push(Shape { heights: vec![0.0, floor - MAGNET.1], hole: true, ring: Box::new(move |z| { let r = ring(z); let c = r.iter().fold(vec2(0.0, 0.0), |a, b| a + *b) * (1.0 / r.len() as f64); circle(c, SCREW / 2.0) }) }) } }
    }
    let mesh = built(&shapes).ok_or_else(no_way)?;
    let mut made = Made { parts: vec![Part { name: "Base plate".into(), mesh, ..Default::default() }], ..Default::default() };
    if drawer { made.notes.push(Say::new("%1% by %2% units fit, and the rest is border on all sides.").with(nx).with(ny)) }
    made.notes.push(credit());
    Ok(made)
}
fn credit() -> Say {
    Say::new("Works with Gridfinity by Zack Freedman. The measures are those of gridfinity.xyz.")
}
