//! Lithophanes: a picture that appears when light shines through it, because dark places are thicker. And reliefs: the same net, but bright places are
//! higher and nothing has to shine through.
use crate::{Ask, Made, Part, Result, Say, form::{Field, Kind, plain}, sheet::{Loop, Pose, Rim, Sheet, lit, sheet}, tone::{BRIGHT, CONTRAST, INVERT, Tone}};

/// No sheet has more places than this: twice as many triangles, which a phone can still slice.
pub const MOST_PLACES: f64 = 160_000.0;

const SHAPES: Kind = Kind::Choice(&[("flat", "Flat"), ("bent", "Curved"), ("round", "Lamp shade")]);
pub static LITHO: [Field; 16] = [
    BRIGHT, CONTRAST, INVERT,
    Field::new("Shape", "shape", "Shape", SHAPES, "flat"),
    Field::new("Shape", "width", "Width", Kind::Size(20.0, 400.0), "100").note("The height follows from the picture").when(&[("shape", &["flat", "bent"])]),
    Field::new("Shape", "across", "Diameter", Kind::Size(30.0, 300.0), "80").note("The height follows from the picture").when(&[("shape", &["round"])]),
    Field::new("Shape", "angle", "Bent by", Kind::Slider(20.0, 180.0, "°"), "90").when(&[("shape", &["bent"])]),
    Field::new("Shape", "pose", "Printed", Kind::Choice(&[("standing", "Standing"), ("lying", "Lying")]), "standing").note("Standing shows more detail, lying is quicker").when(&[("shape", &["flat"])]),
    Field::new("Thickness", "thin", "Bright places", Kind::Size(0.4, 3.0), "0.8"),
    Field::new("Thickness", "thick", "Dark places", Kind::Size(1.0, 8.0), "3"),
    Field::new("Frame", "rim", "Frame", Kind::Size(0.0, 20.0), "3").note("0: none"),
    Field::new("Frame", "rim_thick", "Thickness of the frame", Kind::Size(1.0, 20.0), "4").more(),
    Field::new("Frame", "hang", "Loop to hang it up", Kind::Switch, "off").when(&[("shape", &["flat"])]),
    Field::new("Frame", "hole", "Hole of the loop", Kind::Size(2.0, 12.0), "4").when(&[("shape", &["flat"]), ("hang", &["on"])]).more(),
    Field::new("Printing", "fine", "Layer height set with it", Kind::Switch, "on").note("Thin layers and solid all through, for this object only"),
    Field::new("Printing", "brim", "Brim", Kind::Switch, "on").note("Holds it on the plate while it is tall and thin").more(),
];
pub static RELIEF: [Field; 9] = [
    BRIGHT, CONTRAST, INVERT,
    Field::new("Size", "width", "Width", Kind::Size(10.0, 400.0), "80").note("The height follows from the picture"),
    Field::new("Size", "base", "Base", Kind::Size(0.4, 20.0), "1.6"),
    Field::new("Size", "high", "Relief", Kind::Size(0.2, 30.0), "3").note("How far the brightest place stands out"),
    Field::new("Frame", "rim", "Frame", Kind::Size(0.0, 20.0), "0").note("0: none"),
    Field::new("Frame", "rim_thick", "Height of the frame", Kind::Size(1.0, 50.0), "5").more(),
    Field::new("Printing", "fine", "Layer height set with it", Kind::Switch, "on").note("Thin layers, for this object only"),
];

/// Two points of the picture for each line the nozzle draws, as long as there are not too many of them.
pub(crate) fn places(wide: f64, high: f64, nozzle: f64) -> (usize, usize) {
    let step = (nozzle / 2.0).max((wide * high / MOST_PLACES).sqrt());
    (((wide / step).round() as usize + 1).clamp(3, 4000), ((high / step).round() as usize + 1).clamp(3, 4000))
}

/// The layer height a picture is printed with.
pub(crate) fn layer(nozzle: f64) -> String {
    plain(nozzle * 0.3, 2)
}

fn missing() -> Say {
    Say::new("Choose a picture first.")
}

pub fn lithophane(a: &Ask) -> Result<Made> {
    let (v, printer, tone) = (a.values, a.printer, Tone::of(a));
    let p = a.picture.ok_or_else(missing)?;
    let shape = v.text("shape");
    let round = shape == "round";
    let (thin, rim) = (v.number("thin"), v.number("rim"));
    let thick = v.number("thick").max(thin + 0.2);
    let hang = shape == "flat" && v.on("hang");
    // a loop needs something to hang on
    let rim = if hang { rim.max(2.0) } else { rim };
    let wide = if round { v.number("across") * std::f64::consts::PI } else { (v.number("width") - 2.0 * rim).max(5.0) };
    let ratio = tone.shape(p);
    let high = wide / ratio;
    if !(3.0..=600.0).contains(&high) { return Err(Say::new("The part of the picture is too narrow for this width.")) }
    let (nx, ny) = places(wide, high, printer.nozzle);
    let mut g = tone.light(p, nx, ny);
    for t in &mut g.v { *t = (thick - (thick - thin) * f64::from(*t)) as f32 }
    // around a lamp both ends are the same place
    if round { for y in 0..ny { let m = (g.v[y * nx] + g.v[y * nx + nx - 1]) / 2.0; g.v[y * nx] = m; g.v[y * nx + nx - 1] = m } }
    let pose = match shape { "bent" => Pose::Bent(v.number("angle")), "round" => Pose::Bent(360.0), _ if v.text("pose") == "lying" => Pose::Lying, _ => Pose::Standing };
    let (mesh, behind) = lit(&Sheet {
        thick: &g,
        size: (wide, high),
        // a frame lower than the picture beside it would only collect dirt
        rim: (rim > 0.0).then(|| Rim { wide: rim, thick: v.number("rim_thick").max(thick) }),
        hang: hang.then(|| Loop { wide: v.number("hole") + 8.0, hole: v.number("hole") }),
        pose,
    }, a.job)?;
    // white plastic lets about a third of the light through each millimeter; to the eye that is half as steep
    let glow = behind.iter().map(|t| (-0.5 * (f64::from(*t) - thin).max(0.0)).exp() as f32).collect();
    let mut made = Made { parts: vec![Part { name: "Lithophane".into(), mesh, color: None, glow: Some(glow), drawn: None }], ..Default::default() };
    made.solid = v.on("fine");
    if made.solid {
        made.settings = vec![("layer_height", layer(printer.nozzle)), ("sparse_infill_density", "100%".into())];
        if pose != Pose::Lying && v.on("brim") { made.settings.push(("brim_type", "outer_only".into())); made.settings.push(("brim_width", "5".into())) }
    }
    made.notes.push(Say::new("Print it in white or another light color that light goes through."));
    if pose == Pose::Lying { made.notes.push(Say::new("Lying down it has only as many shades as it has layers: %1%.").with(((thick - thin) / (printer.nozzle * 0.3)).round())) }
    Ok(made)
}

pub fn relief(a: &Ask) -> Result<Made> {
    let (v, printer, tone) = (a.values, a.printer, Tone::of(a));
    let p = a.picture.ok_or_else(missing)?;
    let (base, up, rim) = (v.number("base"), v.number("high"), v.number("rim"));
    let wide = (v.number("width") - 2.0 * rim).max(5.0);
    let high = wide / tone.shape(p);
    if !(3.0..=600.0).contains(&high) { return Err(Say::new("The part of the picture is too narrow for this width.")) }
    let (nx, ny) = places(wide, high, printer.nozzle);
    let mut g = tone.light(p, nx, ny);
    for t in &mut g.v { *t = (base + up * f64::from(*t)) as f32 }
    let mesh = sheet(&Sheet { thick: &g, size: (wide, high), rim: (rim > 0.0).then(|| Rim { wide: rim, thick: v.number("rim_thick").max(base) }), hang: None, pose: Pose::Lying }, a.job)?;
    let settings = if v.on("fine") { vec![("layer_height", layer(printer.nozzle))] } else { vec![] };
    Ok(Made { parts: vec![Part { name: "Relief".into(), mesh, ..Default::default() }], settings, ..Default::default() })
}
