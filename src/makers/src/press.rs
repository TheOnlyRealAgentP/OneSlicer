//! Stamps and cookie cutters: what is dark in a picture (or what is light) becomes a shape with clean edges.
use crate::{Ask, Made, Part, Result, Say, field::{Field, Rings, block, disk, mirrored, turned_over}, form::{Field as Choose, Kind, plain}, go_on, mesh::Mesh, picture::Picture, stack::{Piece, stack}, tone::{Grid, INVERT, Tone}};
use solidkit::{Solid, Vec2, combine, make::{Detail, Path2, Region, cuboid, revolve}, vec2, vec3};

/// No net has more places than this.
const MOST_PLACES: f64 = 420_000.0;
/// Outlines keep to where they were within this many millimeters.
pub(crate) const CLOSE: f64 = 0.02;

pub const LEVEL: Choose = Choose::new("Picture", "level", "Dark from", Kind::Slider(10.0, 90.0, "%"), "50").note("Everything darker than this becomes part of the shape");
pub const SOFT: Choose = Choose::new("Picture", "soft", "Smooth edges", Kind::Size(0.0, 5.0), "0.4").note("0: as they are in the picture").more();
const PLATES: Kind = Kind::Choice(&[("block", "Rectangle"), ("round", "Round"), ("around", "Around the picture")]);
const GRIPS: Kind = Kind::Choice(&[("piece", "In one piece"), ("knob", "Knob to push in"), ("none", "None")]);
pub static STAMP: [Choose; 11] = [
    LEVEL, INVERT, SOFT,
    Choose::new("Size", "width", "Width", Kind::Size(8.0, 200.0), "40").note("The height follows from the picture"),
    Choose::new("Size", "up", "Depth of the picture", Kind::Size(0.4, 6.0), "2"),
    Choose::new("Size", "plate", "Plate", PLATES, "block"),
    Choose::new("Size", "edge", "Border around the picture", Kind::Size(0.5, 20.0), "2").more(),
    Choose::new("Handle", "grip", "Handle", GRIPS, "piece"),
    Choose::new("Handle", "tall", "Height to hold", Kind::Size(5.0, 60.0), "20").when(&[("grip", &["piece"])]),
    Choose::new("Handle", "thick", "Thickness of the plate", Kind::Size(1.2, 15.0), "4").when(&[("grip", &["knob", "none"])]),
    Choose::new("Printing", "fine", "Layer height set with it", Kind::Switch, "on").note("Thin layers, for this object only"),
];
pub static CUTTER: [Choose; 11] = [
    LEVEL, INVERT, SOFT,
    Choose::new("Size", "width", "Width of the cookie", Kind::Size(15.0, 250.0), "70").note("The height follows"),
    Choose::new("Size", "high", "Height of the cutter", Kind::Size(8.0, 40.0), "15"),
    Choose::new("Edge", "blade", "Cutting edge", Kind::Size(0.4, 2.0), "0.6").note("One or two lines of the nozzle"),
    Choose::new("Edge", "wall", "Wall", Kind::Size(0.8, 4.0), "1.6"),
    Choose::new("Edge", "blade_high", "Height of the cutting edge", Kind::Size(1.0, 20.0), "4").more(),
    Choose::new("Edge", "grip", "Rim to press on", Kind::Size(0.0, 15.0), "5").note("0: none"),
    Choose::new("Edge", "grip_high", "Height of the rim", Kind::Size(1.0, 10.0), "3").more(),
    Choose::new("Inside", "stamp", "A stamp that fits inside", Kind::Switch, "off").note("Presses the lines of the picture into the dough"),
];

pub(crate) fn missing() -> Say {
    Say::new("Choose a picture first.")
}
pub(crate) fn no_way() -> Say {
    Say::new("This can't be made with these sizes.")
}
/// Shapes that get in each other's way for once are tried again with all their points.
pub(crate) fn body(floor: f64, pieces: impl Fn(f64) -> Vec<Piece>) -> Result<Mesh> {
    [CLOSE, CLOSE / 4.0, 0.0].into_iter().find_map(|by| stack(floor, &pieces(by))).ok_or_else(no_way)
}

/// How large the picture is in mm, and the net below it with room for so much around it.
pub(crate) fn net(tone: &Tone, p: &Picture, wide: f64, room: f64, nozzle: f64) -> Result<(Field, Vec2)> {
    let high = wide / tone.shape(p);
    if !(2.0..=600.0).contains(&high) { return Err(Say::new("The part of the picture is too narrow for this width.")) }
    let step = (nozzle / 2.5).min(wide.min(high) / 40.0).max(((wide + 2.0 * room) * (high + 2.0 * room) / MOST_PLACES).sqrt());
    let around = (room / step).ceil() as usize + 2;
    let (w, h) = ((wide / step).round() as usize + 1 + 2 * around, (high / step).round() as usize + 1 + 2 * around);
    let at = vec2(-((w - 1) as f64) * step / 2.0, -((h - 1) as f64) * step / 2.0);
    Ok((Field { w, h, step, at, v: vec![-1.0; w * h] }, vec2(wide, high)))
}
/// The part of the picture in which there is something, so that the width that was asked for is that of the thing. `is`: above a half where it is, in so
/// many places across and down.
pub(crate) fn trimmed(tone: &Tone, p: &Picture, is: impl Fn(&Tone, usize, usize) -> Grid) -> Tone {
    let long = 480.0;
    let ratio = tone.shape(p);
    let (w, h) = if ratio > 1.0 { (long, (long / ratio).max(8.0)) } else { ((long * ratio).max(8.0), long) };
    let (w, h) = (w as usize, h as usize);
    let g = is(tone, w, h);
    let f = Field { w, h, step: 1.0, at: vec2(0.0, 0.0), v: g.v.iter().map(|v| v - 0.5).collect() }.without_specks(4.0);
    let Some((l, r)) = f.around() else { return *tone };
    let mut t = *tone;
    let [x0, y0, x1, y1] = tone.crop;
    // (half a place more, for the middle of a place was looked at)
    let (fx, fy) = (|i: f64| x0 + (x1 - x0) * (i / (w - 1) as f64).clamp(0.0, 1.0), |j: f64| y0 + (y1 - y0) * (j / (h - 1) as f64).clamp(0.0, 1.0));
    t.cut([fx(l.x - 0.5), fy(l.y - 0.5), fx(r.x + 0.5), fy(r.y + 0.5)]);
    t
}
/// Rows of the picture, from its top, brought onto the net.
pub(crate) fn laid(net: &Field, w: usize, h: usize, outside: f32, row: impl Fn(usize, usize) -> f32) -> Field {
    let (a, b) = ((net.w - w) / 2, (net.h - h) / 2);
    let mut v = vec![outside; net.w * net.h];
    for j in 0..h { for i in 0..w { v[(b + h - 1 - j) * net.w + a + i] = row(i, j) } }
    net.with(v)
}
/// So many places of the net lie on the picture.
pub(crate) fn places(net: &Field, size: Vec2) -> (usize, usize) {
    let n = |s: f64, all: usize| { let n = (s / net.step).round() as usize + 1; n + (all - n) % 2 };
    (n(size.x, net.w), n(size.y, net.h))
}

/// What is dark, with clean edges; how deep each place lies in it.
fn dark(a: &Ask, room: f64) -> Result<(Field, Vec2)> {
    let v = a.values;
    let p = a.picture.ok_or_else(missing)?;
    let level = (v.number("level") / 100.0) as f32;
    let tone = trimmed(&Tone::of(a), p, |t, w, h| { let mut g = t.light(p, w, h); for x in &mut g.v { *x = if *x < level { 1.0 } else { 0.0 } } g });
    let (net, size) = net(&tone, p, v.number("width"), room, a.printer.nozzle)?;
    let (w, h) = places(&net, size);
    let light = tone.light(p, w, h);
    go_on(a.job)?;
    let f = laid(&net, w, h, -0.5, |i, j| (level - light.at(i, j)).clamp(-0.5, 0.5)).softened(v.number("soft"));
    // smaller than the nozzle can print
    let f = f.without_specks((2.0 * a.printer.nozzle).powi(2));
    go_on(a.job)?;
    if f.shapes() == 0 { return Err(Say::new("Nothing in the picture is dark enough. Move the slider, or swap light and dark.")) }
    let d = f.depth();
    go_on(a.job)?;
    Ok((d, size))
}

pub fn stamp(a: &Ask) -> Result<Made> {
    let v = a.values;
    let edge = v.number("edge");
    let (d, size) = dark(a, edge * 2.0 + 1.0)?;
    let up = v.number("up");
    let knob = v.text("grip") == "knob";
    let base = if v.text("grip") == "piece" { v.number("tall") } else if knob { v.number("thick").max(3.0) } else { v.number("thick") };
    // the picture may reach its own border, and there it has to stay on the plate
    let half = vec2(size.x / 2.0 + edge, size.y / 2.0 + edge);
    let plate = match v.text("plate") {
        "around" => d.clone().filled().depth().grown(edge.max(1.0)).filled(),
        "round" => { let r = (size.x * size.x + size.y * size.y).sqrt() / 2.0 * 0.92 + edge; Field::new(d.at, d.step, d.w, d.h, |_| -1.0).or_shape(disk(vec2(0.0, 0.0), r)) }
        _ => Field::new(d.at, d.step, d.w, d.h, block(vec2(0.0, 0.0), half, edge.min(4.0))),
    };
    let round = v.text("plate") == "round";
    // a circle needs more room than the net has
    let (plate, d) = if round { wider(plate, &d, size, edge) } else { (plate, d) };
    let face = d.and(&plate.depth().grown(-0.4));
    if face.shapes() == 0 { return Err(no_way()) }
    let mut made = Made::default();
    let peg = 8.0f64;
    let hole = 1.0;
    let mut socket = Rings::new();
    if knob {
        let p = plate.depth();
        let (k, deep) = p.v.iter().enumerate().fold((0, f32::MIN), |b, (k, v)| if *v > b.1 { (k, *v) } else { b });
        if f64::from(deep) < peg * 0.72 + 1.5 { return Err(Say::new("The plate is too narrow for a knob. Make it in one piece, or larger.")) }
        // (seen in the mirror like everything else)
        let c = if v.text("plate") == "around" { p.place(k % p.w, k / p.w) } else { vec2(0.0, 0.0) };
        let q = peg / 2.0;
        socket.push([vec2(-q, -q), vec2(q, -q), vec2(q, q), vec2(-q, q)].map(|o| { let r = c + o; vec2(f64::from(r.x as f32), f64::from(r.y as f32)) }).to_vec());
    }
    let mesh = body(0.0, |by| {
        let whole = mirrored(&plate.rings(by));
        let mut out = Vec::new();
        if knob { out.push(Piece { rings: [whole.clone(), turned_over(&mirrored(&socket))].concat(), top: base - hole, ..Default::default() }) }
        out.push(Piece { rings: whole, top: base, ..Default::default() });
        out.push(Piece { rings: mirrored(&face.rings(by)), top: base + up, ..Default::default() });
        out
    })?;
    let beside = mesh.bounds().map_or(0.0, |b| b.1[0]);
    made.parts.push(Part { name: "Stamp".into(), mesh, ..Default::default() });
    if knob { made.parts.push(Part { name: "Knob".into(), mesh: Mesh::of(&handle(peg - 0.25, base - hole - 0.3, a)?).moved([beside + 20.0, 0.0, 0.0]), ..Default::default() }) }
    if v.on("fine") { made.settings.push(("layer_height", plain(a.printer.nozzle * 0.3, 2))) }
    made.notes.push(Say::new("The picture is mirrored, so that its print is the right way round."));
    made.notes.push(Say::new("For ink take a soft material such as TPU. For clay, wax or dough any will do."));
    Ok(made)
}
/// The same shapes on a net with room for a circle around the picture.
fn wider(plate: Field, d: &Field, size: Vec2, edge: f64) -> (Field, Field) {
    let r = (size.x * size.x + size.y * size.y).sqrt() / 2.0 * 0.92 + edge;
    let more = |have: usize| { let need = (2.0 * (r / d.step).ceil()) as usize + 5; need.max(have).div_ceil(2) - have.div_ceil(2) };
    let (a, b) = (more(d.w), more(d.h));
    let (w, h) = (d.w + 2 * a, d.h + 2 * b);
    let at = vec2(d.at.x - a as f64 * d.step, d.at.y - b as f64 * d.step);
    let far = -f64::from(plate.w as f32) * d.step;
    let mut v = vec![far as f32; w * h];
    for j in 0..d.h { for i in 0..d.w { v[(j + b) * w + i + a] = d.v[j * d.w + i] } }
    (Field::new(at, d.step, w, h, disk(vec2(0.0, 0.0), r)), Field { w, h, step: d.step, at, v })
}
/// A knob that prints standing on its head, with a square peg on top.
fn handle(peg: f64, long: f64, a: &Ask) -> Result<Solid> {
    let p = Path2::polygon(&[(0.0, 0.0), (12.0, 0.0), (13.5, 1.5), (13.5, 6.0), (7.5, 15.0), (7.0, 20.0), (9.0, 26.0), (9.0, 28.0), (0.0, 28.0)].map(|(x, y)| vec2(x, y)));
    let body = revolve(&Region::new(vec![p]), 360.0, Detail::NORMAL, 1, a.job)?;
    let peg = cuboid(vec3(peg, peg, long + 1.0), 2)?.moved(vec3(-peg / 2.0, -peg / 2.0, 27.0))?;
    Ok(combine::join(&body, &peg, a.job)?.solid)
}

pub fn cutter(a: &Ask) -> Result<Made> {
    let v = a.values;
    let (grip, wall) = (v.number("grip"), v.number("wall"));
    let blade = v.number("blade").min(wall);
    let (d, _) = dark(a, wall.max(grip) + 2.0)?;
    // a line that runs out of the picture is no cut into the cookie: a wall goes in there and back again
    let whole = d.bridged(wall.max(1.2)).filled().depth();
    let n = whole.shapes();
    let high = v.number("high");
    let (grip_high, blade_high) = (v.number("grip_high").min(high * 0.6), v.number("blade_high").min(high * 0.7));
    go_on(a.job)?;
    let mesh = body(0.0, |by| {
        let inner = turned_over(&whole.rings(by));
        let ring = |wide: f64| mirrored(&[inner.clone(), whole.grown(wide).rings(by)].concat());
        let mut out = Vec::new();
        if grip > wall { out.push(Piece { rings: ring(grip), top: grip_high, ..Default::default() }) }
        out.push(Piece { rings: ring(wall), top: high - blade_high, ..Default::default() });
        out.push(Piece { rings: ring(blade), top: high, ..Default::default() });
        out
    })?;
    let mut made = Made { settings: vec![("wall_generator", "arachne".into())], ..Default::default() };
    let beside = mesh.bounds().map_or(0.0, |b| b.1[0]);
    made.parts.push(Part { name: "Cutter".into(), mesh, ..Default::default() });
    if v.on("stamp") {
        // it slides in with a little play, and its lines stay clear of the edge
        let plate = whole.grown(-0.6);
        let lines = d.and(&whole.grown(-1.6));
        if plate.shapes() == 0 || lines.shapes() == 0 { return Err(no_way()) }
        let m = body(0.0, |by| vec![Piece { rings: mirrored(&plate.rings(by)), top: 3.0, ..Default::default() }, Piece { rings: mirrored(&lines.rings(by)), top: 5.5, ..Default::default() }])?;
        let left = m.bounds().map_or(0.0, |b| b.0[0]);
        made.parts.push(Part { name: "Stamp".into(), mesh: m.moved([beside - left + 6.0, 0.0, 0.0]), ..Default::default() });
    }
    if n > 1 { made.notes.push(Say::new("There are %1% separate shapes in the picture, so it becomes %1% cutters.").with(n)) }
    made.notes.push(Say::new("Dough stays in the fine grooves of a print. Use it for a day of baking, not for years."));
    Ok(made)
}
