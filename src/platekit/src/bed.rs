//! What is printed on the build plate: Bambu's labels for each kind of plate, and the pictures' colors on a light plate.

/// A picture from `resources/images` and where it lies on the plate, in millimeters from the plate's corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub file: String,
    /// left, front, width, depth
    pub place: [f32; 4],
}

/// The kinds of plates, numbered as OrcaSlicer's `BedType`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Cool = 1,
    Engineering,
    SmoothPei,
    TexturedPei,
    TexturedCool,
    SuperTack,
}

impl Kind {
    pub fn from_number(n: i32) -> Option<Self> {
        use Kind::*;
        [Cool, Engineering, SmoothPei, TexturedPei, TexturedCool, SuperTack].into_iter().find(|k| *k as i32 == n)
    }
}

/// What a printer model says about its labels (`machine/*.json`), and the size of its plate.
#[derive(Clone, Debug, Default)]
pub struct Plate {
    pub width: f32,
    pub depth: f32,
    /// two nozzles, or a model that takes the labels of those
    pub wide: bool,
    pub end_name: String,
    pub bottom: String,
    pub bottom_longer: String,
    pub middle: String,
}

/// "45, -14.5, 240, 8": left, front, width, depth. Without a width it is no place.
fn place(text: &str) -> Option<[f32; 4]> {
    let mut numbers = text.split(',').map(|n| n.trim().parse::<f32>().ok().filter(|v| v.is_finite()));
    let place = [numbers.next()??, numbers.next()??, numbers.next()??, numbers.next()??];
    (numbers.next().is_none() && place[2] > 0.0 && place[3] > 0.0).then_some(place)
}

/// The labels of a Bambu plate, as `PartPlateList::init_bed_type_info` places them.
pub fn labels(plate: &Plate, kind: Kind) -> Vec<Label> {
    if !(plate.width > 0.0 && plate.depth > 0.0 && plate.width.is_finite() && plate.depth.is_finite()) {
        return Vec::new();
    }
    let short = match kind {
        Kind::Cool | Kind::TexturedCool => "pc",
        Kind::Engineering => "ep",
        Kind::SmoothPei => "pei",
        Kind::TexturedPei => "pte",
        Kind::SuperTack => "st",
    };
    // there is no such picture for the cool plates: they have the plain one
    let end = if short == "pc" { "" } else { plate.end_name.as_str() };
    let named = |part: &str| format!("bbl_bed_{short}_{part}.svg");
    let front = || if end.is_empty() { named("bottom") } else { named(&format!("bottom_{end}")) };
    // the textured cool plate has a name of its own at the side, with every layout
    let own_side = (kind == Kind::TexturedCool).then(|| ("orca_bed_pct_left.svg".to_owned(), [10.0, 130.0, 10.0, 110.0]));
    let (side, front) = if plate.wide {
        let side = (named("middle"), place(&plate.middle).unwrap_or([57.0, 300.0, 236.12, 10.0]));
        let front = match (place(&plate.bottom), place(&plate.bottom_longer)) {
            (Some(at), _) if !plate.end_name.is_empty() => (front(), at),
            (_, longer) if matches!(kind, Kind::SuperTack | Kind::Engineering) => {
                (named("left_bottom"), longer.unwrap_or([45.0, -14.5, 260.0, 8.0]))
            }
            _ => (named("left_bottom"), [45.0, -14.5, 70.0, 8.0]),
        };
        (side, front)
    } else {
        let at = match kind {
            Kind::SuperTack => [9.0, 70.0, 12.5, 170.0],
            Kind::Engineering => [7.5, 90.0, 12.5, 150.0],
            Kind::SmoothPei => [7.5, 50.0, 12.5, 190.0],
            Kind::TexturedPei => [10.0, 80.0, 10.0, 160.0],
            Kind::Cool | Kind::TexturedCool => [10.0, 130.0, 10.0, 110.0],
        };
        ((named("left"), at), (front(), [74.0, -10.0, 148.0, 12.0]))
    };
    // the places are those of a plate of 256 mm; with two nozzles they are meant for the plate itself
    let (x, y) = if plate.wide { (1.0, 1.0) } else { (plate.width / 256.0, plate.depth / 256.0) };
    [own_side.unwrap_or(side), front].into_iter().map(|(file, p)| Label { file, place: [p[0] * x, p[1] * y, p[2] * x, p[3] * y] }).collect()
}

/// The strips only one of two nozzles reaches, with their names. Areas: left, front, right, back of the plate and of what each nozzle reaches.
pub fn nozzle_labels(plate: [f32; 4], left: [f32; 4], right: [f32; 4], chinese: bool) -> Vec<Label> {
    let size = |a: [f32; 4]| (a[2] - a[0], a[3] - a[1]);
    let (all, l, r) = (size(plate), size(left), size(right));
    // left, front, width, depth of each strip
    let strips = [[left[0], left[1], all.0 - r.0, l.1], [left[2], right[1], all.0 - l.0, r.1]];
    if strips.iter().flatten().any(|v| !v.is_finite()) || strips.iter().any(|s| s[2] < 0.0) {
        return Vec::new();
    }
    let end = if chinese { "_ch" } else { "" };
    let mut out = Vec::new();
    for (name, s) in ["left", "right"].into_iter().zip(strips) {
        let (x, y) = (s[2] / 25.0, s[3] / 320.0);
        let width = 12.0 * x;
        // a name narrower than that cannot be read
        if width > 5.0 {
            out.push(Label {
                file: format!("{name}_extruder_only_area{end}.svg"),
                place: [s[0] + (s[2] - width) / 2.0, s[1] + (s[3] - 150.0 * y) / 2.0, width, 150.0 * y],
            });
        }
    }
    out
}

/// The makers draw for a dark plate, mostly in white. On a light one every color gets the opposite lightness and keeps its hue,
/// so white lines become dark ones and a red logo stays red.
pub fn for_light_plate(rgba: &mut [u8]) {
    for p in rgba.chunks_exact_mut(4) {
        if p[3] == 0 {
            continue;
        }
        let (low, high) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
        // the lightness is (low + high) / 2; moving all three by the same amount turns it around
        let shift = 255 - i16::from(low) - i16::from(high);
        for c in &mut p[..3] {
            *c = (i16::from(*c) + shift).clamp(0, 255) as u8;
        }
    }
}
