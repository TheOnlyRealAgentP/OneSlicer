//! A picture in colored layers: printed flat, darker places stay low and lighter ones rise through more colors, and the filament is changed at set
//! heights. How a thin layer of one color looks over another differs from filament to filament, so there is a test strip to print first.
use crate::{Ask, Made, Part, Result, Say, form::{Field as Choose, Kind}, go_on, litho::places, mesh::Mesh, press::missing, sheet::{Pose, Sheet, sheet}, tone::{BRIGHT, CONTRAST, INVERT, Tone}};
use solidkit::{make::{Detail, Extrude, Path2, Region, extrude}, vec2};

/// The layer height it is printed with, and the height of what lies under the first change.
const LAYER: f64 = 0.12;
const BASE: f64 = 0.2 + 5.0 * LAYER;
/// A step of the test strip: how wide, and how deep.
const STEP: (f64, f64) = (6.0, 20.0);
const WHAT: Kind = Kind::Choice(&[("picture", "The picture"), ("strip", "A test strip first")]);
const THREE: &[&str] = &["3", "4", "5"];
pub static LAYERS: [Choose; 12] = [
    BRIGHT, CONTRAST, INVERT,
    Choose::new("What", "what", "Make", WHAT, "picture").note("Colors need a test print: filaments differ"),
    Choose::new("Size", "width", "Width", Kind::Size(40.0, 250.0), "120").note("The height follows").when(&[("what", &["picture"])]),
    Choose::new("Colors", "colors", "Filaments", Kind::Count(2, 5), "4"),
    Choose::new("Colors", "first", "First color (darkest)", Kind::Color, "#1B2A4A"),
    Choose::new("Colors", "second", "Second color", Kind::Color, "#2D6FB4"),
    Choose::new("Colors", "third", "Third color", Kind::Color, "#F09A37").when(&[("colors", THREE)]),
    Choose::new("Colors", "fourth", "Fourth color", Kind::Color, "#FFF1C9").when(&[("colors", &["4", "5"])]),
    Choose::new("Colors", "fifth", "Fifth color", Kind::Color, "#FFFFFF").when(&[("colors", &["5"])]),
    Choose::new("Colors", "each", "Layers of each color", Kind::Count(1, 10), "4").note("Set it from the test strip"),
];

/// The heights at which the color changes, and to which.
fn changes(a: &Ask) -> Vec<(f64, [u8; 3])> {
    let (colors, each) = (a.values.number("colors") as usize, a.values.number("each"));
    ["second", "third", "fourth", "fifth"].iter().take(colors - 1).enumerate().map(|(k, key)| (BASE + k as f64 * each * LAYER, a.values.color(key))).collect()
}

/// Steps of one layer more each, from the height of the first change on.
fn strip(a: &Ask, steps: usize) -> Result<Mesh> {
    let mut p = vec![vec2(0.0, 0.0), vec2((steps + 1) as f64 * STEP.0, 0.0)];
    for i in (0..=steps).rev() {
        let h = BASE + i as f64 * LAYER;
        p.push(vec2((i + 1) as f64 * STEP.0, h));
        p.push(vec2(i as f64 * STEP.0, h));
    }
    let path = Path2::polygon(&p);
    let solid = extrude(&Region::new(vec![path]), &Extrude::straight(STEP.1), Detail::NORMAL, 1, a.job)?;
    // what was drawn upright is the side of it: laid on its back, turned about x
    let mut m = Mesh::of(&solid);
    let (half, deep) = ((steps + 1) as f32 * STEP.0 as f32 / 2.0, STEP.1 as f32 / 2.0);
    for q in &mut m.pos { *q = [q[0] - half, deep - q[2], q[1]] }
    Ok(m)
}

pub fn layers(a: &Ask) -> Result<Made> {
    let v = a.values;
    let steps = (v.number("colors") as usize - 1) * v.number("each") as usize;
    let mut made = Made { solid: true, changes: changes(a), settings: vec![("layer_height", format!("{LAYER}")), ("sparse_infill_density", "100%".into())], ..Default::default() };
    if v.text("what") == "strip" {
        made.parts.push(Part { name: "Test strip".into(), mesh: strip(a, steps)?, ..Default::default() });
        made.notes.push(Say::new("Each step is one layer higher. Where a color first looks right, count its steps and set that as the layers of each color."));
        return Ok(made);
    }
    let p = a.picture.ok_or_else(missing)?;
    let tone = Tone::of(a);
    let wide = v.number("width");
    let high = wide / tone.shape(p);
    if !(3.0..=600.0).contains(&high) { return Err(Say::new("The part of the picture is too narrow for this width.")) }
    let (nx, ny) = places(wide, high, a.printer.nozzle);
    let mut g = tone.light(p, nx, ny);
    go_on(a.job)?;
    // a whole number of layers in every place
    for t in &mut g.v { *t = (BASE + (f64::from(*t).clamp(0.0, 1.0) * steps as f64).round() * LAYER) as f32 }
    let mesh = sheet(&Sheet { thick: &g, size: (wide, high), rim: None, hang: None, pose: Pose::Lying }, a.job)?;
    made.parts.push(Part { name: "Picture".into(), mesh, ..Default::default() });
    made.notes.push(Say::new("Colors need a test print: make the test strip first with the same filaments."));
    Ok(made)
}
