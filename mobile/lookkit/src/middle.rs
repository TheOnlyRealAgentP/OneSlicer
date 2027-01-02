//! Intermediate: the settings people really change, in plain words, and which drawing belongs to which setting. One list for every screen: the
//! page reads it here, the app from `model/MiddleTable.kt`, which `cargo run --bin tokens -- middle FILE` writes.
use crate::drawings::Draw;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Number,
    Switch,
    Choice,
}

/// Each stands for one setting of the engine: its key comes first, more keys follow it to the same value. The values come from the engine.
#[derive(Clone, Copy, Debug)]
pub struct Def {
    pub keys: &'static [&'static str],
    pub name: &'static str,
    pub note: &'static str,
    pub draw: Draw,
    pub kind: Kind,
    pub unit: &'static str,
    pub decimals: usize,
    pub from: f64,
    pub to: f64,
    pub step: f64,
    /// every how many steps the scale carries a number
    pub label: usize,
    /// what the person reads, and the engine's word for it
    pub options: &'static [(&'static str, &'static str)],
    /// print, filament or project: where the engine keeps it
    pub home: &'static str,
}

pub struct Group {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub defs: &'static [Def],
}

type Words = &'static str;
#[allow(clippy::too_many_arguments)]
const fn num(keys: &'static [Words], name: Words, note: Words, draw: Draw, unit: Words, (from, to, step): (f64, f64, f64), label: usize, decimals: usize, home: Words) -> Def {
    Def { keys, name, note, draw, kind: Kind::Number, unit, decimals, from, to, step, label, options: &[], home }
}
const fn switch(keys: &'static [Words], name: Words, note: Words, draw: Draw) -> Def {
    Def { keys, name, note, draw, kind: Kind::Switch, unit: "", decimals: 0, from: 0., to: 1., step: 1., label: 1, options: &[], home: "print" }
}
const fn choice(keys: &'static [Words], name: Words, note: Words, draw: Draw, options: &'static [(Words, Words)], home: Words) -> Def {
    Def { keys, name, note, draw, kind: Kind::Choice, unit: "", decimals: 0, from: 0., to: 1., step: 1., label: 1, options, home }
}

pub const GROUPS: &[Group] = &[
    Group { id: "layers", name: "Layers", icon: "layers", defs: &[
        num(&["layer_height"], "Layer height", "Thin layers leave smaller steps and take longer. A 0.4 mm nozzle prints 0.08 to 0.32 mm.", Draw::Layer, "mm", (0.08, 0.32, 0.04), 2, 2, "print"),
        num(&["initial_layer_print_height"], "First layer height", "A thicker first layer makes up for a plate that is not quite level.", Draw::FirstLayer, "mm", (0.10, 0.40, 0.05), 2, 2, "print"),
    ] },
    Group { id: "walls", name: "Walls", icon: "wall", defs: &[
        num(&["wall_loops"], "Number of walls", "Walls carry most of the load. One more wall helps more than more infill.", Draw::Walls, "", (1., 8., 1.), 1, 0, "print"),
        choice(&["wall_generator"], "Thin places", "Lines of one width leave gaps where they do not fit. Lines that change their width fill them.", Draw::WallKind, &[("One width", "classic"), ("Width that fits", "arachne")], "print"),
        choice(&["seam_position"], "Seam", "Each layer starts and ends somewhere and leaves a small mark. This says where.", Draw::Seam, &[("Nearest point", "nearest"), ("In one line", "aligned"), ("At the back", "back"), ("Spread out", "random"), ("At the back, in line", "aligned_back")], "print"),
        num(&["xy_hole_compensation"], "Size of holes", "Makes round holes wider or tighter when a screw or a pin does not fit.", Draw::HoleSize, "mm", (-0.30, 0.30, 0.05), 3, 2, "print"),
        num(&["elefant_foot_compensation"], "Edge of the first layer", "The first layer is pressed wide. Its edge is drawn in by this much.", Draw::Foot, "mm", (0., 0.40, 0.05), 2, 2, "print"),
    ] },
    Group { id: "surface", name: "Surfaces", icon: "surface", defs: &[
        num(&["top_shell_layers"], "Layers on top", "Closed layers over the infill. Too few let the infill show through.", Draw::TopLayers, "", (1., 10., 1.), 1, 0, "print"),
        num(&["bottom_shell_layers"], "Layers at the bottom", "Closed layers under the infill.", Draw::BottomLayers, "", (1., 10., 1.), 1, 0, "print"),
        choice(&["top_surface_pattern"], "Lines on top", "The way the lines of the upper surface run.", Draw::TopPattern, &[("Straight", "monotonicline"), ("Rings", "concentric"), ("Spiral", "archimedeanchords")], "print"),
        choice(&["ironing_type"], "Ironing", "The hot nozzle goes over the upper surface once more and smooths it. It takes longer.", Draw::Ironing, &[("Off", "no ironing"), ("All upper surfaces", "top"), ("Only the highest", "topmost")], "print"),
    ] },
    Group { id: "infill", name: "Infill", icon: "infill", defs: &[
        num(&["sparse_infill_density"], "Amount of infill", "How much of the inside is filled. 15 % is enough for most parts, 40 % for loaded ones.", Draw::InfillAmount, "%", (0., 100., 5.), 4, 0, "print"),
        choice(&["sparse_infill_pattern"], "Pattern of the infill", "Gyroid is equally strong in all directions. Lightning only holds up the top and saves material.", Draw::InfillPattern, &[("Grid", "grid"), ("Gyroid", "gyroid"), ("Lines", "line"), ("Tri-hexagon", "tri-hexagon"), ("Honeycomb", "honeycomb"), ("Cubic", "cubic"), ("Lightning", "lightning")], "print"),
        choice(&["graded_infill"], "Lighter inside", "Infill is needed near the walls and under the top. Further inside less will do. For Grid and Cubic.", Draw::Lighter, &[("Same everywhere", "off"), ("Dense near walls and top", "walls_and_top"), ("Dense only under the top", "top")], "print"),
    ] },
    Group { id: "supports", name: "Supports", icon: "supports", defs: &[
        switch(&["enable_support"], "Supports", "Holds up what would start in the air. Broken off after the print.", Draw::Supports),
        choice(&["support_type"], "Kind of supports", "Straight ones carry wide, flat undersides. Trees touch the part less and use less material.", Draw::SupportKind, &[("Straight", "normal(auto)"), ("Tree", "tree(auto)")], "print"),
        switch(&["support_thin_tips"], "Thin tips", "Trees touch the part with small points instead of a flat top. They break off easily; the underside gets less even.", Draw::Tips),
        num(&["support_threshold_angle"], "From which angle", "Surfaces flatter than this get supports. Most printers manage 45° without.", Draw::SupportAngle, "°", (0., 80., 5.), 4, 0, "print"),
        switch(&["support_on_build_plate_only"], "Only from the plate", "No supports that stand on the part itself.", Draw::SupportPlace),
        num(&["support_top_z_distance"], "Gap to the part", "A larger gap comes off more easily, a smaller one leaves a cleaner underside.", Draw::SupportGap, "mm", (0., 0.40, 0.05), 2, 2, "print"),
        num(&["support_interface_top_layers"], "Dense layers under the part", "Closed layers between support and part. They make the underside smoother.", Draw::SupportFace, "", (0., 5., 1.), 1, 0, "print"),
    ] },
    Group { id: "plate", name: "Plate", icon: "bed", defs: &[
        choice(&["curr_bed_type"], "Surface of the plate", "Each surface needs its own temperature.", Draw::Plate, &[("Textured", "Textured PEI Plate"), ("Smooth", "High Temp Plate"), ("Cool", "Cool Plate")], "project"),
        choice(&["brim_type"], "Brim", "A thin edge around the first layer. It holds small and tall parts on the plate.", Draw::Brim, &[("Off", "no_brim"), ("Where needed", "auto_brim"), ("Around the outside", "outer_only"), ("Outside and inside", "outer_and_inner")], "print"),
        num(&["brim_width"], "Width of the brim", "Wider holds better and takes longer to trim.", Draw::Brim, "mm", (0., 15., 1.), 5, 0, "print"),
        num(&["skirt_loops"], "Skirt", "Lines around the parts before the print starts. They get the nozzle flowing.", Draw::Skirt, "", (0., 5., 1.), 1, 0, "print"),
        num(&["raft_layers"], "Raft", "A base of several layers under the part, for plates that hold badly.", Draw::Raft, "", (0., 5., 1.), 1, 0, "print"),
    ] },
    Group { id: "speed", name: "Speed", icon: "gauge", defs: &[
        num(&["outer_wall_speed"], "Outer wall", "The wall one sees. Slower makes it smoother.", Draw::SpeedOuter, "mm/s", (0., 500., 20.), 5, 0, "print"),
        num(&["inner_wall_speed"], "Inner walls", "Not seen, so they may be faster.", Draw::SpeedInner, "mm/s", (0., 500., 20.), 5, 0, "print"),
        num(&["sparse_infill_speed"], "Infill", "Usually the fastest part of the print.", Draw::SpeedInfill, "mm/s", (0., 500., 20.), 5, 0, "print"),
        num(&["initial_layer_speed", "initial_layer_infill_speed"], "First layer", "Slow, so that it sticks.", Draw::SpeedFirst, "mm/s", (0., 200., 10.), 5, 0, "print"),
        num(&["travel_speed"], "Moves without printing", "From one place to the next.", Draw::SpeedTravel, "mm/s", (0., 1000., 50.), 5, 0, "print"),
        choice(&["tall_slowdown"], "Tall prints", "Tall, thin parts swing near the top, and the walls get uneven. Slower up there helps.", Draw::Tall, &[("Same speed", "off"), ("Slower from a height", "height"), ("Slower where thin", "thin")], "print"),
    ] },
    Group { id: "heat", name: "Material", icon: "thermo", defs: &[
        num(&["nozzle_temperature", "nozzle_temperature_initial_layer"], "Nozzle temperature", "Too cold: layers come apart. Too hot: strings and drops.", Draw::HeatNozzle, "°C", (180., 300., 5.), 6, 0, "filament"),
        num(&["hot_plate_temp", "hot_plate_temp_initial_layer"], "Plate temperature", "Warm enough to hold the first layer, cool enough to let go at the end.", Draw::HeatBed, "°C", (0., 120., 5.), 6, 0, "filament"),
        num(&["fan_max_speed"], "Cooling fan", "Air on the fresh line. PLA likes much of it, ABS hardly any.", Draw::Fan, "%", (0., 100., 5.), 5, 0, "filament"),
        num(&["filament_flow_ratio"], "Amount of material", "Less when surfaces swell, more when there are gaps between lines.", Draw::Flow, "", (0.85, 1.15, 0.01), 5, 2, "filament"),
        num(&["filament_max_volumetric_speed"], "Most the nozzle melts", "Limits every speed. More than the nozzle can melt leaves gaps.", Draw::MaxFlow, "mm³/s", (2., 32., 1.), 5, 0, "filament"),
        num(&["filament_print_wall_loops"], "Walls of this material", "A number of its own, for example more walls for a soft material. Without one, the number under Walls holds.", Draw::Walls, "", (1., 8., 1.), 1, 0, "filament"),
        num(&["filament_print_outer_wall_speed"], "Outer wall of this material", "Slows one material down and leaves the others alone. Without a value of its own, the one under Speed holds.", Draw::SpeedOuter, "mm/s", (0., 500., 20.), 5, 0, "filament"),
        num(&["filament_retraction_length"], "Pull back before a move", "Pulls the material back a little, so that no strings form.", Draw::Pullback, "mm", (0., 2., 0.1), 5, 1, "filament"),
    ] },
    Group { id: "special", name: "Special", icon: "star", defs: &[
        choice(&["fuzzy_skin"], "Rough skin", "The outer wall trembles on purpose and hides layer lines.", Draw::Fuzzy, &[("Off", "none"), ("Outside", "external"), ("With holes", "all")], "print"),
        switch(&["spiral_mode"], "Vase", "One wall in one long spiral, no seam. For open, thin shapes.", Draw::Vase),
        choice(&["print_sequence"], "Order of the parts", "All parts together, or one after the other when there is room for the head.", Draw::Order, &[("Layer by layer", "by layer"), ("Part by part", "by object")], "print"),
        switch(&["enable_prime_tower"], "Purge tower", "Cleans the nozzle after each change of color, beside the part.", Draw::Tower),
    ] },
];

/// The plate has a temperature for every kind of surface; the one that counts is that of the plate which is chosen: (the engine's word for the
/// plate, the temperature of the layers, that of the first layer). A plate that is not here has the first one's.
pub const PLATES: &[(&str, [&str; 2])] = &[
    ("High Temp Plate", ["hot_plate_temp", "hot_plate_temp_initial_layer"]),
    ("Textured PEI Plate", ["textured_plate_temp", "textured_plate_temp_initial_layer"]),
    ("Cool Plate", ["cool_plate_temp", "cool_plate_temp_initial_layer"]),
    ("Textured Cool Plate", ["textured_cool_plate_temp", "textured_cool_plate_temp_initial_layer"]),
    ("Engineering Plate", ["eng_plate_temp", "eng_plate_temp_initial_layer"]),
    ("Supertack Plate", ["supertack_plate_temp", "supertack_plate_temp_initial_layer"]),
    ("Epoxy Resin Plate", ["epoxy_resin_plate_temp", "epoxy_resin_plate_temp_initial_layer"]),
];
pub fn plate_keys(bed: &str) -> [&'static str; 2] {
    PLATES.iter().find(|p| p.0 == bed).unwrap_or(&PLATES[0]).1
}

/// The engine prints more layers than the number says until another setting's thickness is reached. Whoever sets the number means it, so
/// that other setting is switched off with it, and goes back with it: (key, the other key, its value).
pub const HOLDS: &[(&str, &str, &str)] = &[("top_shell_layers", "top_shell_thickness", "0"), ("bottom_shell_layers", "bottom_shell_thickness", "0")];
pub fn holds(key: &str) -> Option<(&'static str, &'static str)> {
    HOLDS.iter().find(|h| h.0 == key).map(|h| (h.1, h.2))
}

impl Def {
    pub fn key(&self) -> &'static str {
        self.keys[0]
    }
    /// the engine's keys behind it, on this kind of plate
    pub fn keys_on(&self, bed: &str) -> Vec<&'static str> {
        if self.key() == "hot_plate_temp" { plate_keys(bed).to_vec() } else { self.keys.to_vec() }
    }
    /// The engine's text as a number: the place of a choice, 0 or 1 of a switch. Nothing for a choice that has no words of ours.
    pub fn read(&self, t: &str) -> Option<f64> {
        match self.kind {
            Kind::Choice => self.options.iter().position(|o| o.1.eq_ignore_ascii_case(t) || o.0.eq_ignore_ascii_case(t)).map(|i| i as f64),
            Kind::Switch => Some(if t == "1" || t == "true" { 1. } else { 0. }),
            Kind::Number => t.trim_end_matches('%').parse().ok(),
        }
    }
    /// and back to the engine's text
    pub fn write(&self, v: f64) -> String {
        match self.kind {
            Kind::Choice => self.options.get(v as usize).map_or(String::new(), |o| o.1.into()),
            Kind::Switch => if v > 0. { "1".into() } else { "0".into() },
            Kind::Number => format!("{:.*}{}", self.decimals, v, if self.unit == "%" && self.key() == "sparse_infill_density" { "%" } else { "" }),
        }
    }
    /// what the person reads, without the unit
    pub fn say(&self, t: &str) -> String {
        match (self.kind, self.read(t)) {
            (Kind::Choice, Some(i)) => self.options[i as usize].0.into(),
            (Kind::Switch, _) => if t == "1" || t == "true" { "On".into() } else { "Off".into() },
            (Kind::Number, Some(v)) => fixed(v, self.decimals),
            _ => t.into(),
        }
    }
}

/// always with its decimals, and a real minus sign
pub fn fixed(v: f64, decimals: usize) -> String {
    let t = format!("{:.*}", decimals, v.abs());
    if v < 0. && t.bytes().any(|b| (b'1'..=b'9').contains(&b)) { format!("\u{2212}{t}") } else { t }
}

pub fn def(key: &str) -> Option<&'static Def> {
    GROUPS.iter().flat_map(|g| g.defs).find(|d| d.keys[0] == key)
}

/// A drawing for a setting that only Pro shows. `value`: what is drawn when the number itself says nothing in a picture (an acceleration, a
/// percentage); `words`: the engine's words in the order of the drawing's choices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Also {
    pub draw: Draw,
    pub value: Option<f64>,
    pub words: &'static [&'static str],
    pub choice: Option<i64>,
}
const fn also_(draw: Draw, value: Option<f64>, words: &'static [&'static str], choice: Option<i64>) -> Also {
    Also { draw, value, words, choice }
}
const TOP: &[&str] = &["monotonicline", "concentric", "archimedeanchords"];

/// (settings, their drawing)
pub const ALSO: &[(&str, Also)] = &[
    ("line_width initial_layer_line_width outer_wall_line_width inner_wall_line_width top_surface_line_width sparse_infill_line_width internal_solid_infill_line_width support_line_width bridge_line_width skin_infill_line_width skeleton_infill_line_width", also_(Draw::LineWidth, None, &[], None)),
    ("bottom_surface_pattern internal_solid_infill_pattern ironing_pattern support_interface_pattern", also_(Draw::TopPattern, None, TOP, None)),
    ("bridge_speed bridge_flow bridge_density bridge_acceleration bridge_angle bridge_no_support max_bridge_length thick_bridges", also_(Draw::Bridge, Some(0.), &[], Some(0))),
    ("internal_bridge_speed internal_bridge_flow internal_bridge_density internal_bridge_angle thick_internal_bridges enable_extra_bridge_layer dont_filter_internal_bridges", also_(Draw::Bridge, Some(0.), &[], Some(1))),
    ("overhang_1_4_speed", also_(Draw::Overhang, Some(0.), &[], Some(0))),
    ("overhang_2_4_speed", also_(Draw::Overhang, Some(0.), &[], Some(1))),
    ("overhang_3_4_speed", also_(Draw::Overhang, Some(0.), &[], Some(2))),
    ("overhang_4_4_speed", also_(Draw::Overhang, Some(0.), &[], Some(3))),
    ("detect_overhang_wall enable_overhang_speed make_overhang_printable extra_perimeters_on_overhangs overhang_reverse slowdown_for_curled_perimeters overhang_flow_ratio", also_(Draw::Overhang, Some(0.), &[], Some(2))),
    ("wall_sequence", also_(Draw::WallOrder, None, &["inner wall/outer wall", "outer wall/inner wall", "inner-outer-inner wall"], None)),
    ("enable_arc_fitting", also_(Draw::Arcs, None, &[], None)),
    ("reduce_crossing_wall", also_(Draw::Detour, None, &[], None)),
    ("max_travel_detour_distance", also_(Draw::Detour, Some(0.), &[], Some(1))),
    ("only_one_wall_top only_one_wall_first_layer", also_(Draw::OneWallTop, None, &[], None)),
    ("detect_thin_wall", also_(Draw::ThinWall, None, &[], None)),
    ("alternate_extra_wall", also_(Draw::ExtraWall, None, &[], None)),
    ("infill_anchor infill_anchor_max", also_(Draw::Anchor, None, &[], None)),
    ("top_shell_thickness", also_(Draw::TopLayers, Some(4.), &[], None)),
    ("bottom_shell_thickness", also_(Draw::BottomLayers, Some(3.), &[], None)),
    ("xy_contour_compensation", also_(Draw::HoleSize, None, &[], None)),
    ("elefant_foot_compensation_layers", also_(Draw::Foot, Some(0.15), &[], None)),
    ("outer_wall_acceleration outer_wall_jerk outer_wall_flow_ratio", also_(Draw::SpeedOuter, Some(100.), &[], None)),
    ("inner_wall_acceleration inner_wall_jerk inner_wall_flow_ratio", also_(Draw::SpeedInner, Some(100.), &[], None)),
    ("internal_solid_infill_speed gap_infill_speed sparse_infill_acceleration internal_solid_infill_acceleration infill_jerk sparse_infill_flow_ratio internal_solid_infill_flow_ratio", also_(Draw::SpeedInfill, Some(100.), &[], None)),
    ("initial_layer_infill_speed initial_layer_travel_speed initial_layer_acceleration initial_layer_travel_acceleration initial_layer_jerk slow_down_layers first_layer_flow_ratio", also_(Draw::SpeedFirst, Some(100.), &[], None)),
    ("travel_acceleration travel_jerk", also_(Draw::SpeedTravel, Some(100.), &[], None)),
    ("ironing_flow ironing_spacing ironing_inset ironing_angle ironing_speed ironing_min_area ironing_every_layers", also_(Draw::Ironing, Some(0.), &[], Some(1))),
    ("support_thin_tip_diameter support_thin_tip_length", also_(Draw::Tips, Some(0.), &[], Some(1))),
    ("overhang_arcs overhang_arc_speed overhang_arc_radius", also_(Draw::Overhang, Some(0.), &[], Some(0))),
    ("support_kind", also_(Draw::SupportKind, None, &["normal", "tree"], None)),
    ("overhang_fan_steps overhang_fan_speed_25 overhang_fan_speed_50 overhang_fan_speed_75 overhang_fan_speed_100", also_(Draw::Overhang, Some(0.), &[], Some(0))),
    ("support_bottom_z_distance raft_contact_distance", also_(Draw::SupportGap, None, &[], None)),
    ("support_interface_bottom_layers", also_(Draw::SupportFace, None, &[], None)),
    ("support_speed support_base_pattern support_base_pattern_spacing support_object_xy_distance support_expansion support_flow_ratio", also_(Draw::Supports, Some(1.), &[], Some(1))),
    ("support_critical_regions_only", also_(Draw::SupportPlace, None, &[], None)),
    ("raft_expansion", also_(Draw::Raft, Some(2.), &[], None)),
    ("raft_first_layer_density", also_(Draw::Raft, Some(1.), &[], None)),
    ("skirt_distance skirt_height skirt_speed skirt_type", also_(Draw::Skirt, Some(2.), &[], None)),
    ("brim_object_gap brim_flow_ratio extra_brim_width", also_(Draw::Brim, Some(5.), &[], Some(2))),
    ("fuzzy_skin_thickness fuzzy_skin_point_distance fuzzy_skin_mode fuzzy_skin_noise_type", also_(Draw::Fuzzy, Some(0.), &[], Some(1))),
    ("nozzle_temperature_initial_layer nozzle_temperature_range_low nozzle_temperature_range_high idle_temperature", also_(Draw::HeatNozzle, None, &[], None)),
    ("cool_plate_temp textured_cool_plate_temp eng_plate_temp textured_plate_temp supertack_plate_temp epoxy_resin_plate_temp epoxy_resin_plate_temp_initial_layer cool_plate_temp_initial_layer textured_cool_plate_temp_initial_layer eng_plate_temp_initial_layer hot_plate_temp_initial_layer textured_plate_temp_initial_layer supertack_plate_temp_initial_layer", also_(Draw::HeatBed, None, &[], None)),
    ("fan_min_speed overhang_fan_speed internal_bridge_fan_speed support_material_interface_fan_speed ironing_fan_speed additional_cooling_fan_speed", also_(Draw::Fan, None, &[], None)),
    ("filament_retraction_minimum_travel filament_retraction_speed filament_deretraction_speed filament_z_hop filament_z_hop_types filament_wipe filament_wipe_distance filament_retract_before_wipe", also_(Draw::Pullback, Some(0.8), &[], None)),
    ("pressure_advance enable_pressure_advance", also_(Draw::Flow, Some(1.), &[], None)),
    ("spiral_mode_smooth", also_(Draw::Vase, Some(0.), &[], Some(1))),
    ("prime_tower_width prime_tower_brim_width prime_volume wipe_tower_wall_type", also_(Draw::Tower, Some(0.), &[], Some(1))),
    ("graded_infill_depth graded_infill_inside", also_(Draw::Lighter, Some(0.), &[], Some(1))),
    ("tall_slowdown_start_height tall_slowdown_end_height", also_(Draw::Tall, Some(0.), &[], Some(1))),
    ("tall_slowdown_start_ratio tall_slowdown_end_ratio tall_slowdown_speed tall_slowdown_acceleration", also_(Draw::Tall, Some(0.), &[], Some(2))),
    ("seam_gap staggered_inner_seams seam_slope_type wipe_on_loops", also_(Draw::Seam, Some(0.), &[], Some(0))),
];

/// The drawing of any of the engine's settings at a value in the engine's words: (which, value, choice, second value).
pub fn drawing(key: &str, value: &str) -> Option<(Draw, f64, i64, f64)> {
    // a print setting that a material sets itself has the drawing of that setting
    let key = key.strip_prefix("filament_print_").unwrap_or(key);
    let n = value.trim_end_matches('%').parse::<f64>().unwrap_or(0.);
    if let Some((_, a)) = ALSO.iter().find(|(keys, _)| keys.split(' ').any(|k| k == key)) {
        // a width in percent is one of the nozzle's
        let mut v = a.value.unwrap_or(if value.ends_with('%') { n / 100. * 0.4 } else if value == "true" { 1. } else { n });
        if a.draw == Draw::LineWidth && v == 0. { v = 0.42 }
        let c = a.choice.unwrap_or(if a.words.is_empty() { v as i64 } else { a.words.iter().position(|w| *w == value).unwrap_or(0) as i64 });
        return Some((a.draw, v, c, 15.));
    }
    let d = def(key)?;
    // the engine has more patterns than Intermediate offers
    if d.draw == Draw::InfillPattern { return Some((d.draw, 0., crate::infill::index(value) as i64, 15.)) }
    let v = d.read(value).unwrap_or(0.);
    Some((d.draw, if d.kind == Kind::Number { v.clamp(d.from, d.to) } else { v }, if d.kind == Kind::Number { i64::from(d.draw == Draw::Brim) } else { v as i64 }, if d.kind == Kind::Choice { 15. } else { 0. }))
}

/// `model/MiddleTable.kt` of the app
pub fn kotlin() -> String {
    use std::fmt::Write;
    let f = |v: f64| if v.fract() == 0. { format!("{v:.0}") } else { v.to_string() };
    let mut s = String::from("// Made by lookkit (cargo run --bin tokens -- middle FILE). Do not change by hand: change lookkit/src/middle.rs, which the web page reads too.\npackage bench.model\n\nimport bench.icons.Icons\nimport bench.parts.Draw\n\nval MIDDLE: List<DefGroup> by lazy(LazyThreadSafetyMode.NONE) {\n    listOf(\n");
    for g in GROUPS {
        let icon = g.icon[..1].to_uppercase() + &g.icon[1..];
        let _ = writeln!(s, "        DefGroup(\"{}\", \"{}\", Icons.{icon}, listOf(", g.id, g.name);
        for d in g.defs {
            let start = format!("\"{}\", \"{}\", \"{}\", Draw.{:?}", d.keys[0], d.name, d.note, d.draw);
            let _ = match d.kind {
                Kind::Number => writeln!(s, "            num({start}, \"{}\", {}, {}, {}, {}, {}, \"{}\"{}),", d.unit, f(d.from), f(d.to), f(d.step), d.label, d.decimals, d.home, d.keys[1..].iter().map(|k| format!(", \"{k}\"")).collect::<String>()),
                Kind::Switch => writeln!(s, "            switch({start}),"),
                Kind::Choice => writeln!(s, "            choice({start}, {}, home = \"{}\"),", d.options.iter().map(|(a, b)| format!("\"{a}\" to \"{b}\"")).collect::<Vec<_>>().join(", "), d.home),
            };
        }
        s += "        )),\n";
    }
    s += "    )\n}\n\nval ALSO: Map<String, Also> by lazy(LazyThreadSafetyMode.NONE) {\n    buildMap {\n";
    for (keys, a) in ALSO {
        let mut x = format!("Also(Draw.{:?}", a.draw);
        if let Some(v) = a.value { let _ = write!(x, ", {}f", f(v)); }
        if !a.words.is_empty() { let _ = write!(x, ", words = listOf({})", a.words.iter().map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(", ")); }
        if let Some(c) = a.choice { let _ = write!(x, ", choice = {c}"); }
        let _ = writeln!(s, "        for (k in \"{keys}\".split(' ')) put(k, {x}))");
    }
    s += "    }\n}\n\n/** Set together with the first one, and put back with it: see HOLDS in middle.rs. */\nval HOLDS: Map<String, Pair<String, String>> = mapOf(";
    s += &HOLDS.iter().map(|(k, o, v)| format!("\"{k}\" to (\"{o}\" to \"{v}\")")).collect::<Vec<_>>().join(", ");
    s += ")\n\n/** The temperature of the plate that is on the printer: the engine's word for the plate, its setting. */\nval PLATE_HEAT: Map<String, String> = mapOf(";
    s += &PLATES.iter().map(|(p, k)| format!("\"{p}\" to \"{}\"", k[0])).collect::<Vec<_>>().join(", ");
    s + ")\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_sound() {
        let mut seen = std::collections::HashSet::new();
        for d in GROUPS.iter().flat_map(|g| g.defs) {
            assert!(seen.insert(d.key()), "{} twice", d.key());
            assert!(!d.name.is_empty() && d.note.ends_with('.'), "{}", d.key());
            match d.kind {
                Kind::Number => { assert!(d.from < d.to && d.step > 0. && d.label > 0, "{}", d.key()); let n = (d.to - d.from) / d.step; assert!((n - n.round()).abs() < 1e-6 && n <= 40., "{}: {n} steps", d.key()); }
                Kind::Choice => assert!(d.options.len() > 1 && d.options.iter().all(|o| d.read(o.1).is_some_and(|i| d.write(i) == o.1)), "{}", d.key()),
                Kind::Switch => assert_eq!((d.write(1.), d.write(0.)), ("1".into(), "0".into())),
            }
        }
        assert_eq!(seen.len(), 44);
        assert!(HOLDS.iter().all(|h| def(h.0).is_some() && def(h.1).is_none()));
    }

    #[test]
    fn values_there_and_back() {
        let d = def("sparse_infill_density").unwrap();
        assert_eq!((d.read("15%"), d.write(40.), d.say("15%")), (Some(15.), "40%".into(), "15".into()));
        let d = def("xy_hole_compensation").unwrap();
        assert_eq!((d.write(-0.05), d.say("-0.05"), d.say("0")), ("-0.05".into(), "\u{2212}0.05".into(), "0.00".into()));
        let d = def("sparse_infill_pattern").unwrap();
        assert_eq!((d.read("gyroid"), d.read("adaptivecubic"), d.say("adaptivecubic").as_str()), (Some(1.), None, "adaptivecubic"));
        // the drawing of an option is the one with its number
        for (i, o) in d.options.iter().enumerate() { assert_eq!((o.1, crate::infill::index(o.1)), (crate::infill::PATTERNS[i].0, i)); }
        assert_eq!(def("hot_plate_temp").unwrap().keys_on("Textured PEI Plate"), ["textured_plate_temp", "textured_plate_temp_initial_layer"]);
        assert_eq!(def("wall_loops").unwrap().keys_on("Textured PEI Plate"), ["wall_loops"]);
    }

    #[test]
    fn drawings_of_settings_only_pro_shows() {
        assert_eq!(drawing("outer_wall_line_width", "0.42"), Some((Draw::LineWidth, 0.42, 0, 15.)));
        assert_eq!(drawing("line_width", "105%").map(|d| (d.1 * 100.).round()), Some(42.));
        assert_eq!(drawing("wall_sequence", "outer wall/inner wall").map(|d| d.2), Some(1));
        assert_eq!(drawing("wall_loops", "3"), Some((Draw::Walls, 3., 0, 0.)));
        assert_eq!(drawing("filament_print_wall_loops", "3"), drawing("wall_loops", "3"));
        assert_eq!(drawing("filament_print_outer_wall_acceleration", "5"), drawing("outer_wall_acceleration", "5"));
        assert_eq!(drawing("print_flow_ratio", "1"), None);
        let mut seen = std::collections::HashSet::new();
        for k in ALSO.iter().flat_map(|a| a.0.split(' ')) { assert!(seen.insert(k) && def(k).is_none(), "{k} twice"); }
    }

    /// the app's copy is what this makes
    #[test]
    fn the_apps_table_is_up_to_date() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../app/ui/src/commonMain/kotlin/bench/model/MiddleTable.kt");
        if let Ok(t) = std::fs::read_to_string(file) { assert!(t == kotlin(), "run: cargo run --bin tokens -- middle {file}"); }
    }
}
