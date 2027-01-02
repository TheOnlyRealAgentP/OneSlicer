//! Every color of the screens and of the 3D view, by what it is for. A scheme is made from very little: the tint of its
//! grays and its main color. Lightness is then set by rule, so that a scheme cannot come out unreadable, not even one a
//! person makes from any color they like. `pairs()` is the rule book, the tests hold every scheme to it.

use crate::color::{Lch, Rgb, contrast, lch, readable, worst_contrast};
use serde::Serialize;

macro_rules! roles {
    ($( $(#[doc = $doc:literal])* $name:ident ),* $(,)?) => {
        /// The colors by role.
        #[derive(Clone, Debug, PartialEq)]
        #[allow(non_snake_case)]
        pub struct Roles { $( $(#[doc = $doc])* pub $name: Rgb ),* }
        impl Roles {
            pub const NAMES: &'static [&'static str] = &[$( stringify!($name) ),*];
            pub const NOTES: &'static [&'static str] = &[$( concat!($( $doc ),*) ),*];
            pub fn values(&self) -> Vec<Rgb> { vec![$( self.$name ),*] }
            pub fn get(&self, name: &str) -> Option<Rgb> {
                match name { $( stringify!($name) => Some(self.$name), )* _ => None }
            }
        }
    };
}

roles! {
    /// behind everything, and around the plate
    ground,
    /// the strip at the top and the path at the bottom
    frame,
    /// panels, sheets and the tool column
    panel,
    /// what stands out of a panel: a card, an open menu
    raised,
    /// a surface under the pointer
    hover,
    /// a surface being pressed
    press,
    /// a well a value sits in: number fields, scales, code
    field,
    /// hairlines between areas
    line,
    /// the outline of a control
    edge,
    /// main text
    ink,
    /// text that explains
    ink2,
    /// quiet text: units, notes
    ink3,
    /// text of what cannot be used now
    inkOff,
    /// the fill of the one main action
    main,
    /// main action under the pointer
    mainHover,
    /// main action being pressed
    mainPress,
    /// text and marks on the main color
    onMain,
    /// thin marks of the main color: the selection, the needle, an active outline
    signal,
    /// text in the main color
    signalInk,
    /// the ground of what is selected
    mainSoft,
    /// all is well: text and icon
    good,
    /// ground of a good notice
    goodSoft,
    /// look at this: text and icon
    warn,
    /// ground of a warning
    warnSoft,
    /// this stops the print: text and icon
    bad,
    /// ground of an error
    badSoft,
    /// busy or good to know: text and icon
    info,
    /// ground of an information
    infoSoft,
    /// the fill of a button that destroys something
    badFill,
    /// text on it
    onBad,
    /// tooltips, turned around against the rest
    tip,
    /// text in tooltips
    onTip,

    /// 3D view: the space around the plate
    sceneGround,
    /// 3D view: what that turns into toward the top; the same where the background is plain
    sceneSky,
    /// 3D view: the plate
    scenePlate,
    /// 3D view: grid lines, every 10 mm
    sceneGrid,
    /// 3D view: grid lines, every 50 mm
    sceneGridBold,
    /// 3D view: the border of the plate
    sceneRim,
    /// 3D view: the millimeters along the edges
    sceneNumber,
    /// 3D view: a model that has no material color of its own
    sceneModel,
    /// 3D view: the line around the selected model
    sceneSelect,
    /// 3D view: where nothing may be printed, and what sticks out of the printer
    sceneBlocked,
    /// 3D view: size lines and guides
    sceneSize,
    /// 3D view: handles to pull
    sceneHandle,
    /// 3D view: the X axis
    axisX,
    /// 3D view: the Y axis
    axisY,
    /// 3D view: the Z axis
    axisZ,
    /// 3D view: a part that only changes settings
    sceneModifier,
    /// 3D view: a part that takes material away
    sceneNegative,
    /// 3D view: places painted or marked for supports
    sceneSupportMark,
    /// 3D view: the cut face of a section
    sceneCut,

    /// preview: outer wall
    pathOuter,
    /// preview: inner walls
    pathInner,
    /// preview: gap fill
    pathGap,
    /// preview: solid layers inside
    pathSolid,
    /// preview: top and bottom surface
    pathTop,
    /// preview: ironing
    pathIroning,
    /// preview: infill
    pathInfill,
    /// preview: bridges
    pathBridge,
    /// preview: overhanging walls
    pathOverhang,
    /// preview: supports
    pathSupport,
    /// preview: the layers between support and model
    pathSupportFace,
    /// preview: brim, skirt and raft
    pathBrim,
    /// preview: purge tower
    pathTower,
    /// preview: moves without printing
    pathTravel,
    /// preview: seams
    pathSeam,

    /// scale of values (speed, height, heat), low end
    ramp0,
    ramp1,
    ramp2,
    ramp3,
    ramp4,
    /// scale of values, high end
    ramp5,
}

/// What a scheme is made from.
#[derive(Clone, Copy, Debug)]
pub struct Seed {
    pub id: &'static str,
    pub name: &'static str,
    pub note: &'static str,
    /// hue of the grays, and how much of it in the dark and in the light version
    pub gray: (f64, f64, f64),
    /// the main color in the dark version
    pub dark: Lch,
    /// the main color in the light version
    pub light: Lch,
    /// 7:1 for text and 4.5:1 for controls instead of 4.5:1 and 3:1
    pub strong: bool,
}

pub const SEEDS: &[Seed] = &[
    Seed { id: "graphite", name: "Graphite", note: "Signal yellow on graphite", gray: (255., 0.0055, 0.0035), dark: lch(0.885, 0.181, 95.), light: lch(0.885, 0.181, 95.), strong: false },
    Seed { id: "blueprint", name: "Blueprint", note: "Drawing-office blue", gray: (256., 0.030, 0.012), dark: lch(0.775, 0.120, 240.), light: lch(0.505, 0.150, 252.), strong: false },
    Seed { id: "forest", name: "Forest", note: "Moss and bark", gray: (140., 0.013, 0.008), dark: lch(0.830, 0.150, 124.), light: lch(0.475, 0.105, 132.), strong: false },
    Seed { id: "ember", name: "Ember", note: "Glowing red", gray: (30., 0.010, 0.006), dark: lch(0.625, 0.215, 15.), light: lch(0.520, 0.195, 20.), strong: false },
    Seed { id: "violet", name: "Violet", note: "Ultraviolet light", gray: (295., 0.017, 0.009), dark: lch(0.770, 0.125, 300.), light: lch(0.500, 0.190, 295.), strong: false },
    Seed { id: "contrast", name: "High contrast", note: "Black, white, no half-tones", gray: (0., 0., 0.), dark: lch(0.905, 0.187, 100.), light: lch(0., 0., 0.), strong: true },
];

/// A seed from one color, for "My color", and from two for "Match my device" (the system's accent and its gray).
pub fn seed_from(main: Rgb, gray: Option<Rgb>, strong: bool) -> Seed {
    let m = main.lch();
    let g = gray.map(Rgb::lch);
    // a gray main color stays gray; the hue of a color without chroma means nothing
    let h = if m.c < 0.02 { 255. } else { m.h };
    let c = m.c.min(0.20);
    let (gh, gc) = match g {
        Some(g) if g.c >= 0.004 => (g.h, g.c.min(0.03)),
        _ => (h, (c * 0.07).min(0.012)),
    };
    let dark = lch(m.l.clamp(0.70, 0.90), c, h);
    // light colors (yellow, lime) keep dark text on them in the light version too, all others get white text
    let light = if m.l >= 0.80 { lch(m.l.min(0.90), c, h) } else { lch(m.l.clamp(0.42, 0.54), c, h) };
    Seed { id: "own", name: "My color", note: "Made from a color you pick", gray: (gh, gc, gc * 0.6), dark, light, strong }
}

/// Sets of colors for the lines of the preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Lines {
    #[default]
    Standard,
    /// stay apart for eyes that see no red, no green or no blue
    Safe,
    Vivid,
    Soft,
}

/// What a look (theme.rs) changes beside hue and main color. The default changes nothing.
#[derive(Clone, Copy, Debug)]
pub struct Tune {
    /// -1 real black, or a toned down light; 1 lifted, or white
    pub level: f64,
    /// -1 soft, 1 strong
    pub contrast: f64,
    /// marks what is chosen, where that is not the main color
    pub second: Option<Lch>,
    /// how far the grid stands out from the plate
    pub grid: f64,
    pub sky: Option<Lch>,
    pub part: Option<Lch>,
    pub lines: Lines,
}
impl Default for Tune {
    fn default() -> Self { Tune { level: 0., contrast: 0., second: None, grid: 1., sky: None, part: None, lines: Lines::Standard } }
}

/// The surfaces text and controls can stand on.
fn surfaces(r: &Roles) -> [Rgb; 7] {
    [r.ground, r.frame, r.panel, r.raised, r.hover, r.press, r.field]
}

pub fn build(seed: &Seed, dark: bool) -> Roles { tuned(seed, dark, &Tune::default()) }

pub fn tuned(seed: &Seed, dark: bool, tune: &Tune) -> Roles {
    let (gh, gd, gl) = seed.gray;
    let gray = |l: f64, more: f64| lch(l, if dark { gd } else { gl } * more, gh);
    let g = |l: f64| gray(l, 1.).rgb();
    let strong = seed.strong;
    let (text, control) = if strong { (7.05, 4.55) } else { (4.55, 3.05) };

    // steps of gray, far enough apart to be told from each other
    // from real black to lifted, and in the light from toned down to white; a strong look sets them further apart
    let usual = if dark { [0.222, 0.190, 0.258, 0.306, 0.326, 0.352, 0.196, 0.372] } else { [0.905, 0.958, 0.978, 1.0, 0.945, 0.918, 1.0, 0.868] };
    let far = match (dark, tune.level < 0.) {
        (true, true) => [0., 0., 0.165, 0.228, 0.252, 0.282, 0.105, 0.330],
        (true, false) => [0.335, 0.300, 0.375, 0.425, 0.445, 0.470, 0.285, 0.500],
        (false, true) => [0.830, 0.888, 0.915, 0.950, 0.880, 0.852, 0.958, 0.785],
        (false, false) => [0.945, 0.980, 0.992, 1.0, 0.962, 0.938, 1.0, 0.895],
    };
    let step = |i: usize| { let l = usual[i] + (far[i] - usual[i]) * tune.level.abs().min(1.); let p = usual[2] + (far[2] - usual[2]) * tune.level.abs().min(1.); (p + (l - p) * (1. + 0.4 * tune.contrast)).clamp(0., 1.) };
    let [ground, frame, panel, raised, hover, press, field, line] = match (dark, strong) {
        (true, true) => [0., 0., 0., 0.17, 0.24, 0.29, 0., 0.62].map(g),
        (false, true) => [1., 1., 1., 1., 0.94, 0.90, 1., 0.45].map(g),
        _ => [0, 1, 2, 3, 4, 5, 6, 7].map(|i| g(step(i))),
    };
    let on = [ground, frame, panel, raised, hover, press, field];
    let ink = if strong { if dark { Rgb(255, 255, 255) } else { Rgb(0, 0, 0) } } else {
        let more = tune.contrast * if tune.contrast < 0. { 0.055 } else { 0.03 };
        readable(gray(if dark { (0.965 + more).min(1.) } else { 0.205 - more * 1.6 }, 1.), &on, 7., dark)
    };
    let ink2 = readable(gray(if dark { 0.815 } else { 0.40 }, 1.6), &on, if strong { 9. } else { 5.6 + tune.contrast }, dark);
    let ink3 = readable(gray(if dark { 0.70 } else { 0.50 }, 1.8), &on, text, dark);
    let ink_off = g(if dark { if strong { 0.66 } else { 0.52 } } else if strong { 0.52 } else { 0.66 });
    let edge = readable(gray(if strong { if dark { 0.86 } else { 0.30 } } else if dark { 0.56 } else { 0.62 }, 1.6), &on, control, dark);

    // the main action
    let m = if dark { seed.dark } else { seed.light };
    let black = gray(0.17, 2.).rgb();
    let white = Rgb(255, 255, 255);
    let mut main = m;
    let mut on_main;
    loop {
        // the better of the two, and enough of it: a main color in the middle moves until its text can be read
        let c = main.rgb();
        on_main = if contrast(black, c) >= contrast(white, c) { black } else { white };
        if contrast(on_main, c) >= text + 0.6 {
            break;
        }
        main.l += if on_main == black { 0.006 } else { -0.006 };
    }
    let shift = |d: f64| main.with_l((main.l + d).clamp(0., 1.));
    // under the pointer a little toward the text's opposite, pressed the other way, always readable
    let away = if on_main == black { 1. } else { -1. };
    let main_hover = if main.l > 0.93 || main.l < 0.02 { shift(-away * 0.05) } else { shift(away * 0.035) }.rgb();
    let main_press = {
        let mut d = 0.05;
        loop {
            let c = shift(-away * d).rgb();
            if contrast(on_main, c) >= text || d <= 0. { break c }
            d -= 0.005;
        }
    };
    let main = main.rgb();
    let main_soft = {
        let main = tune.second.map_or(main, |s| Lch { c: s.c.min(0.26), ..s }.rgb());
        let mut s = if strong { 0.22 } else if dark { 0.095 } else { 0.17 };
        // its own text has to stay readable on it
        loop {
            let c = panel.mix(main, s);
            if contrast(ink2, c) >= text && contrast(ink, c) >= 7. || s < 0.02 { break c }
            s -= 0.01;
        }
    };
    let on_soft: Vec<Rgb> = on.iter().copied().chain([main_soft]).collect();
    // what marks the chosen thing: the main color, or a second one
    let m2 = tune.second.map_or(m, |s| Lch { c: s.c.min(0.26), ..s });
    let signal = readable(m2, &on_soft, control, dark);
    let signal_ink = readable(m2, &on_soft, text, dark);

    // states: hue says it, but an icon and words always say it too
    let state = |h: f64, c: f64| {
        let (hue, mut much) = (lch(if dark { 0.72 } else { 0.70 }, c, h).rgb(), if dark { 0.17 } else { 0.18 });
        // text has to stay readable on it
        while much > 0.03 && contrast(ink2, panel.mix(hue, much)) < text.min(4.55) { much -= 0.01; }
        let soft = panel.mix(hue, much);
        let on: Vec<Rgb> = on.iter().copied().chain([soft]).collect();
        (readable(lch(if dark { 0.70 } else { 0.54 }, c, h), &on, text, dark), soft)
    };
    let (good, good_soft) = state(155., 0.15);
    let (warn, warn_soft) = state(58., 0.16);
    let (bad, bad_soft) = state(if (m.h - 22.).abs() < 25. && m.c > 0.1 { 8. } else { 22. }, 0.19);
    let (info, info_soft) = state(248., 0.13);
    let bad_fill = readable(lch(0.56, 0.21, 25.), &[white], text, false);

    // the 3D view
    let scene_ground = ground;
    let plate = |l: f64| if tune.level == 0. && tune.contrast == 0. { l } else { ground.lch().l + (l - if dark { 0.222 } else { 0.905 }) * if tune.level < 0. && dark { 1. - 1.6 * tune.level } else { 1. } };
    let scene_plate = if strong { if dark { g(0.13) } else { g(0.965) } } else if dark { g(plate(0.262)) } else { g(plate(0.952)) };
    // the sky keeps its hue and comes near enough to the ground that everything drawn over it can be seen
    let scene_sky = tune.sky.map_or(scene_ground, |s| { let l = scene_ground.lch().l; Lch { l: if dark { s.l.clamp(l, (l + 0.16).max(0.34)) } else { s.l.clamp(l - 0.03, 0.98) }, c: s.c.min(if dark { 0.13 } else { 0.06 }), h: s.h }.rgb() });
    let on_scene = if scene_sky == scene_ground { vec![scene_ground, scene_plate] } else { vec![scene_ground, scene_plate, scene_sky] };
    let axis = |h: f64, c: f64| readable(lch(if dark { 0.60 } else { 0.58 }, c, h), &on_scene, control, dark);
    let scene_select = readable(m2, &on_scene, control.max(3.4), dark);

    // preview: a neutral skin, and one hue for each family of lines inside it. The hues hold their distance for color blind eyes
    // (checked in the tests); yellow stays out, it means "selected"
    let p = |l: f64, c: f64, h: f64| if strong { lch(if dark { l + 0.06 } else { l - 0.06 }, c, h).rgb() } else { lch(l, c, h).rgb() };
    let d = dark;
    // the lines by their set: louder, quieter, or the ones for color blind eyes
    let path = |l: f64, c: f64, h: f64, safe: (f64, f64, f64)| match tune.lines {
        Lines::Standard => p(l, c, h),
        Lines::Safe => lch(safe.0, safe.1, safe.2).rgb(),
        Lines::Vivid => p(l, if c < 0.03 { c } else { (c * 1.35).min(0.24) }, h),
        Lines::Soft => p(if d { l + (0.80 - l) * 0.35 } else { l + (0.62 - l) * 0.25 }, c * 0.62, h),
    };
    let grid = |l: f64, rest: f64| g(if tune.grid == 1. && tune.level == 0. && tune.contrast == 0. { l } else { (scene_plate.lch().l + (l - rest) * tune.grid * if dark && tune.level < 0. { 1. - 0.9 * tune.level } else { 1. }).clamp(0., 1.) });
    let part = tune.part.map_or(g(if d { 0.80 } else { 0.70 }), |c| Lch { l: if d { c.l.clamp(0.62, 0.93) } else { c.l.clamp(0.52, 0.84) }, c: c.c.min(0.12), h: c.h }.rgb());
    Roles {
        ground, frame, panel, raised, hover, press, field, line, edge, ink, ink2, ink3, inkOff: ink_off,
        main, mainHover: main_hover, mainPress: main_press, onMain: on_main, signal, signalInk: signal_ink, mainSoft: main_soft,
        good, goodSoft: good_soft, warn, warnSoft: warn_soft, bad, badSoft: bad_soft, info, infoSoft: info_soft,
        badFill: bad_fill, onBad: white,
        tip: g(if dark { 0.93 } else { 0.25 }), onTip: g(if dark { 0.20 } else { 0.98 }),

        sceneGround: scene_ground, sceneSky: scene_sky, scenePlate: scene_plate,
        sceneGrid: if strong { g(if d { 0.36 } else { 0.78 }) } else { grid(if d { 0.318 } else { 0.895 }, if d { 0.262 } else { 0.952 }) },
        sceneGridBold: if strong { g(if d { 0.55 } else { 0.60 }) } else { grid(if d { 0.392 } else { 0.815 }, if d { 0.262 } else { 0.952 }) },
        sceneRim: readable(gray(if d { 0.56 } else { 0.62 }, 1.4), &on_scene, control, d),
        sceneNumber: readable(gray(if d { 0.70 } else { 0.50 }, 1.6), &on_scene, text, d),
        sceneModel: part,
        sceneSelect: scene_select,
        sceneBlocked: readable(lch(if d { 0.62 } else { 0.58 }, 0.19, 22.), &on_scene, control, d),
        sceneSize: ink2,
        sceneHandle: ink,
        axisX: axis(24., 0.13), axisY: axis(145., 0.11), axisZ: axis(250., 0.12),
        sceneModifier: p(if d { 0.70 } else { 0.58 }, 0.12, 250.),
        sceneNegative: p(if d { 0.52 } else { 0.62 }, 0.01, gh),
        sceneSupportMark: p(if d { 0.66 } else { 0.55 }, 0.16, 300.),
        sceneCut: p(if d { 0.62 } else { 0.62 }, 0.13, 45.),

        pathOuter: path(if d { 0.80 } else { 0.60 }, 0.012, 250., if d { (0.95, 0.012, 310.) } else { (0.436, 0.012, 218.) }),
        pathInner: path(if d { 0.57 } else { 0.46 }, 0.135, 252., if d { (0.625, 0.2, 274.) } else { (0.283, 0.169, 283.) }),
        pathGap: path(if d { 0.72 } else { 0.62 }, 0.085, 246., if d { (0.74, 0.1, 262.) } else { (0.42, 0.13, 275.) }),
        pathSolid: path(if d { 0.645 } else { 0.565 }, 0.140, 50., if d { (0.635, 0.169, 47.) } else { (0.653, 0.2, 40.) }),
        pathTop: path(if d { 0.75 } else { 0.67 }, 0.120, 58., if d { (0.72, 0.14, 58.) } else { (0.74, 0.15, 58.) }),
        pathIroning: path(if d { 0.85 } else { 0.76 }, 0.075, 66., if d { (0.84, 0.08, 70.) } else { (0.82, 0.09, 75.) }),
        pathInfill: path(if d { 0.75 } else { 0.630 }, 0.120, 160., if d { (0.821, 0.2, 142.) } else { (0.636, 0.098, 187.) }),
        pathBridge: path(if d { 0.58 } else { 0.465 }, 0.175, 353., if d { (0.723, 0.061, 330.) } else { (0.28, 0.106, 29.) }),
        pathOverhang: path(if d { 0.62 } else { 0.52 }, 0.195, 20., if d { (0.56, 0.19, 22.) } else { (0.45, 0.17, 24.) }),
        pathSupport: path(if d { 0.755 } else { 0.62 }, 0.140, 296., if d { (0.549, 0.088, 325.) } else { (0.589, 0.2, 303.) }),
        pathSupportFace: path(if d { 0.86 } else { 0.73 }, 0.080, 300., if d { (0.66, 0.09, 320.) } else { (0.72, 0.12, 305.) }),
        pathBrim: path(if d { 0.58 } else { 0.56 }, 0.035, 80., if d { (0.58, 0.035, 80.) } else { (0.56, 0.035, 80.) }),
        pathTower: path(if d { 0.50 } else { 0.68 }, 0.020, 290., if d { (0.5, 0.02, 290.) } else { (0.68, 0.02, 290.) }),
        pathTravel: path(if d { 0.56 } else { 0.58 }, 0.060, 220., if d { (0.56, 0.06, 220.) } else { (0.58, 0.06, 220.) }),
        pathSeam: ink,

        ramp0: lch(if d { 0.38 } else { 0.34 }, 0.15, 270.).rgb(),
        ramp1: lch(if d { 0.47 } else { 0.42 }, 0.19, 300.).rgb(),
        ramp2: lch(if d { 0.57 } else { 0.51 }, 0.20, 345.).rgb(),
        ramp3: lch(if d { 0.67 } else { 0.60 }, 0.18, 25.).rgb(),
        ramp4: lch(if d { 0.78 } else { 0.70 }, 0.16, 60.).rgb(),
        ramp5: lch(if d { 0.91 } else { 0.82 }, 0.16, 100.).rgb(),
    }
}

/// One rule: this role is seen on these roles and needs this much contrast.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Pair {
    pub what: &'static str,
    pub on: &'static [&'static str],
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Kind {
    /// 4.5:1, in high contrast 7:1
    Text,
    /// 3:1, in high contrast 4.5:1
    Control,
}

const SCENE: &[&str] = &["sceneGround", "scenePlate", "sceneSky"];
const EVERY: &[&str] = &["ground", "frame", "panel", "raised", "hover", "press", "field"];
const SOFT: &[&str] = &["mainSoft", "goodSoft", "warnSoft", "badSoft", "infoSoft"];

pub const PAIRS: &[Pair] = &[
    Pair { what: "ink", on: EVERY, kind: Kind::Text },
    Pair { what: "ink", on: SOFT, kind: Kind::Text },
    Pair { what: "ink2", on: EVERY, kind: Kind::Text },
    Pair { what: "ink2", on: SOFT, kind: Kind::Text },
    Pair { what: "ink3", on: EVERY, kind: Kind::Text },
    Pair { what: "signalInk", on: EVERY, kind: Kind::Text },
    Pair { what: "signalInk", on: &["mainSoft"], kind: Kind::Text },
    Pair { what: "good", on: EVERY, kind: Kind::Text },
    Pair { what: "good", on: &["goodSoft"], kind: Kind::Text },
    Pair { what: "warn", on: EVERY, kind: Kind::Text },
    Pair { what: "warn", on: &["warnSoft"], kind: Kind::Text },
    Pair { what: "bad", on: EVERY, kind: Kind::Text },
    Pair { what: "bad", on: &["badSoft"], kind: Kind::Text },
    Pair { what: "info", on: EVERY, kind: Kind::Text },
    Pair { what: "info", on: &["infoSoft"], kind: Kind::Text },
    Pair { what: "onMain", on: &["main", "mainHover", "mainPress"], kind: Kind::Text },
    Pair { what: "onBad", on: &["badFill"], kind: Kind::Text },
    Pair { what: "onTip", on: &["tip"], kind: Kind::Text },
    Pair { what: "edge", on: EVERY, kind: Kind::Control },
    Pair { what: "signal", on: EVERY, kind: Kind::Control },
    Pair { what: "signal", on: &["mainSoft"], kind: Kind::Control },
    Pair { what: "sceneNumber", on: SCENE, kind: Kind::Text },
    Pair { what: "sceneRim", on: SCENE, kind: Kind::Control },
    Pair { what: "sceneSelect", on: SCENE, kind: Kind::Control },
    Pair { what: "sceneSize", on: SCENE, kind: Kind::Control },
    Pair { what: "sceneHandle", on: SCENE, kind: Kind::Control },
    Pair { what: "sceneBlocked", on: SCENE, kind: Kind::Control },
    Pair { what: "axisX", on: SCENE, kind: Kind::Control },
    Pair { what: "axisY", on: SCENE, kind: Kind::Control },
    Pair { what: "axisZ", on: SCENE, kind: Kind::Control },
];

/// Every broken rule of a scheme, in words. Empty: the scheme can be read.
pub fn problems(r: &Roles, strong: bool) -> Vec<String> {
    let mut out = vec![];
    for p in PAIRS {
        let want: f64 = match (p.kind, strong) {
            (Kind::Text, false) => 4.5,
            (Kind::Text, true) => 7.0,
            (Kind::Control, false) => 3.0,
            (Kind::Control, true) => 4.5,
        };
        // the soft grounds of states are tints: in high contrast their own words may stay at the normal ratio
        let want = if strong && p.on.iter().any(|o| o.ends_with("Soft")) { want.min(4.5) } else { want };
        for o in p.on {
            let (a, b) = (r.get(p.what).expect(p.what), r.get(o).expect(o));
            let c = contrast(a, b);
            if c < want {
                out.push(format!("{} {} on {} {}: {:.2} of {}", p.what, a.hex(), o, b.hex(), c, want));
            }
        }
    }
    out
}

pub fn worst(r: &Roles) -> f64 {
    worst_contrast(r.ink3, &surfaces(r))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scheme_can_be_read() {
        for s in SEEDS {
            for dark in [true, false] {
                let p = problems(&build(s, dark), s.strong);
                assert!(p.is_empty(), "{} {}:\n{}", s.name, if dark { "dark" } else { "light" }, p.join("\n"));
            }
        }
    }

    /// "My color" and "Match my device": any color, any gray of the system
    #[test]
    fn any_color_a_person_picks_can_be_read() {
        let mut n = 0;
        let steps = [0u8, 26, 51, 77, 102, 128, 153, 179, 204, 230, 255];
        let grays = [None, Some(Rgb(0x77, 0x77, 0x77)), Some(Rgb(0x80, 0x74, 0x76)), Some(Rgb(0x6c, 0x7a, 0x89))];
        for r in steps {
            for g in steps {
                for b in steps {
                    for (gray, strong) in [(grays[(n / 7) % 4], false), (None, true)] {
                        let s = seed_from(Rgb(r, g, b), gray, strong);
                        for dark in [true, false] {
                            let p = problems(&build(&s, dark), strong);
                            assert!(p.is_empty(), "from {} (dark {dark}, strong {strong}):\n{}", Rgb(r, g, b).hex(), p.join("\n"));
                            n += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(n, 11 * 11 * 11 * 4);
    }

    /// surfaces that touch have to be told apart without a line between them
    #[test]
    fn the_grays_are_separate_steps() {
        for s in SEEDS.iter().filter(|s| !s.strong) {
            for dark in [true, false] {
                let r = build(s, dark);
                for (a, b, name) in [(r.frame, r.ground, "frame/ground"), (r.ground, r.panel, "ground/panel"), (r.panel, r.raised, "panel/raised"), (r.raised, r.press, "raised/press")] {
                    let d = (a.lch().l - b.lch().l).abs();
                    assert!(d >= 0.018, "{} dark {dark} {name}: {d:.3}", s.name);
                }
            }
        }
    }

    /// how two colors differ, as a distance in OKLab times 100
    fn apart(a: Rgb, b: Rgb) -> f64 {
        let v = |x: Lch| (x.l, x.c * x.h.to_radians().cos(), x.c * x.h.to_radians().sin());
        let ((l, p, q), (m, r, s)) = (v(a.lch()), v(b.lch()));
        ((l - m).powi(2) + (p - r).powi(2) + (q - s).powi(2)).sqrt() * 100.
    }

    /// the preview's lines for people who see little red or little green (Machado, Oliveira and Fernandes 2009, full strength)
    #[test]
    fn line_colors_stay_apart_for_color_blind_eyes() {
        let red = [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]];
        let green = [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]];
        let see = |c: Rgb, m: [[f64; 3]; 3]| {
            let l = c.linear();
            let f = |r: [f64; 3]| crate::color::to_srgb((r[0] * l[0] + r[1] * l[1] + r[2] * l[2]).clamp(0., 1.));
            Rgb(f(m[0]), f(m[1]), f(m[2]))
        };
        for s in SEEDS.iter().filter(|s| !s.strong) {
            for dark in [true, false] {
                let r = build(s, dark);
                // in the order in which they lie next to each other in a print and in the time bar
                let c = [r.pathOuter, r.pathInner, r.pathSolid, r.pathInfill, r.pathBridge, r.pathSupport];
                for w in c.windows(2) {
                    let blind = apart(see(w[0], red), see(w[1], red)).min(apart(see(w[0], green), see(w[1], green)));
                    assert!(blind >= 8., "{} dark {dark}: {} and {} are only {blind:.1} apart", s.name, w[0].hex(), w[1].hex());
                    assert!(apart(w[0], w[1]) >= 15., "{} dark {dark}: {} and {}", s.name, w[0].hex(), w[1].hex());
                }
                for x in c {
                    assert!(contrast(x, r.panel) >= 3., "{} dark {dark}: {} on the panel: {:.2}", s.name, x.hex(), contrast(x, r.panel));
                }
                // the scale of values gets lighter with every step, so it also works without any color
                for w in [r.ramp0, r.ramp1, r.ramp2, r.ramp3, r.ramp4, r.ramp5].windows(2) {
                    assert!(w[1].lch().l - w[0].lch().l > 0.06);
                }
            }
        }
    }

    #[test]
    fn schemes_do_not_look_like_the_other_slicers() {
        // OrcaSlicer's teal, Bambu's green, Prusa's orange, Creality's blue, Cura's blue
        for (who, hex) in [("Orca", "#009688"), ("Bambu", "#00AE42"), ("Prusa", "#FA6831"), ("Creality", "#1E5BFF"), ("Cura", "#0F4AFF")] {
            let o = Rgb::parse(hex).unwrap().lch();
            for s in SEEDS {
                for dark in [true, false] {
                    let m = build(s, dark).main.lch();
                    let d = apart(m.rgb(), o.rgb());
                    assert!(d > 10., "{} (dark {dark}) is {d:.1} from {who}", s.name);
                }
            }
        }
    }
}
