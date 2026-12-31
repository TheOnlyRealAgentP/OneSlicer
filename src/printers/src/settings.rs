//! The settings a slicer has written into its print file, in our own words: OrcaSlicer and Bambu Studio write nearly all of them, PrusaSlicer
//! (and those made from it) all under names of its own, Cura only what was changed from its profile. Needs nothing but `serde_json`:
//! the page takes this file, too.
//!
//! Only what is about the print and the filament is taken. What a file of a stranger could do harm with is left out on purpose:
//! programs that run after slicing, and print code of its own.
//!
//! What the names mean was read in the sources: PrusaSlicer 2.9.2 `PrintConfig.cpp`, Cura 5.10 `fdmprinter.def.json` and `GCodeWriter.py`.

use serde_json::{Value, json};
use std::collections::BTreeMap;

pub type Values = BTreeMap<String, String>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// `PrusaSlicer 2.9.2`
    pub program: String,
    /// as the file calls them
    pub printer: String,
    pub process: String,
    pub filament: String,
    /// for the print, and for its first filament: key and value as our own files have them
    pub print: Values,
    pub material: Values,
    /// The file says only what was changed from a profile this program does not have.
    pub partly: bool,
    /// Settings of the file that have no counterpart here or were not taken, in its own words.
    pub left: Vec<String>,
}

/// What a person is told when there is nothing to take: the sentence, and what may help.
pub const NOTHING: [&str; 2] =
    ["There are no settings in this file.", "Files of OrcaSlicer, Bambu Studio, PrusaSlicer and Cura carry them, if nobody took them out."];
/// `binary` gave up.
pub const PACKED: [&str; 2] = [
    "This print file is packed in a way this program does not know.",
    "In PrusaSlicer switch off binary G-code and save the file again.",
];

impl Found {
    pub fn json(&self) -> Value {
        json!({"program": self.program, "printer": self.printer, "process": self.process, "filament": self.filament, "print": self.print, "material": self.material, "partly": self.partly, "left": self.left})
    }
}

/// Never out of somebody else's file: they run programs or put print code into every later print.
fn is_code(key: &str) -> bool {
    key == "post_process"
        || key.contains("gcode") && !matches!(key, "gcode_resolution" | "gcode_comments" | "gcode_label_objects" | "gcode_add_line_number")
}

/// `head`: the first part of the file, `tail`: the last one (both may be the whole of it). `None`: no settings in it.
pub fn read(head: &str, tail: &str) -> Option<Found> {
    if let Some(block) = between(tail, "; prusaslicer_config = begin", "; prusaslicer_config = end")
        .or_else(|| between(tail, "; SuperSlicer_config = begin", "; SuperSlicer_config = end"))
    {
        return Some(prusa(pairs(block), program(head)));
    }
    if tail.contains(";SETTING_3 ") {
        return cura(head, tail);
    }
    for text in [tail, head] {
        if let Some(block) = between(text, "; CONFIG_BLOCK_START", "; CONFIG_BLOCK_END") {
            return Some(own(pairs(block), program(head)));
        }
    }
    None
}

/// The settings of a sliced project (`Metadata/project_settings.config`): the same names, as JSON.
pub fn project(text: &str) -> Option<Found> {
    let all: Value = serde_json::from_str(text).ok()?;
    let one = |v: &Value| v.as_str().map(str::to_owned).or_else(|| v.is_number().then(|| v.to_string()));
    let mut values = Values::new();
    for (key, value) in all.as_object()? {
        let text = match value {
            // lists as our files write them: numbers with commas, texts with semicolons
            Value::Array(l) => {
                let l: Vec<String> = l.iter().filter_map(one).collect();
                let numbers = l.iter().all(|t| t.trim_end_matches('%').parse::<f64>().is_ok());
                l.join(if numbers { "," } else { ";" })
            }
            v => one(v).unwrap_or_default(),
        };
        values.insert(key.clone(), text);
    }
    let version = values.get("version").cloned().unwrap_or_default();
    (values.len() > 40).then(|| own(values, format!("OrcaSlicer or Bambu Studio {version}").trim().to_owned()))
}

/// Prusa's binary print code (github.com/prusa3d/libbgcode, `doc/specifications.md`): blocks one after the other, the settings before
/// the print code. `bytes`: the beginning of the file; `inflate` unpacks plain deflate data. `Err`: packed in a way nobody here knows.
pub fn binary(bytes: &[u8], inflate: impl Fn(&[u8]) -> Option<Vec<u8>>) -> Result<Option<Found>, ()> {
    const ABOUT: u16 = 0;
    const CODE: u16 = 1;
    const SETTINGS: u16 = 2;
    const PICTURE: u16 = 5;
    let short = |at: usize| Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
    let long = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize);
    if !bytes.starts_with(b"GCDE") {
        return Ok(None);
    }
    let sum = if short(8).unwrap_or(0) == 0 { 0 } else { 4 };
    let (mut at, mut program) = (10, String::new());
    for _ in 0..100 {
        let (Some(kind), Some(packing), Some(whole)) = (short(at), short(at + 2), long(at + 4)) else { break };
        let size = if packing == 0 { Some(whole) } else { long(at + 8) };
        let start = at + if packing == 0 { 8 } else { 12 } + if kind == PICTURE { 6 } else { 2 };
        let Some(data) = size.and_then(|size| bytes.get(start..start.checked_add(size)?)) else { break };
        at = start + data.len() + sum;
        if kind == CODE {
            break;
        }
        if kind != SETTINGS && kind != ABOUT {
            continue;
        }
        let text = match packing {
            0 => Some(data.to_vec()),
            // with or without the two bytes in front
            1 => inflate(if data.first() == Some(&0x78) { data.get(2..).unwrap_or_default() } else { data }),
            _ => return Err(()),
        };
        let Some(text) = text.map(|t| String::from_utf8_lossy(&t).into_owned()) else { break };
        if kind == ABOUT {
            program = text.lines().find_map(|l| l.strip_prefix("Producer=")).unwrap_or_default().trim().to_owned();
            continue;
        }
        let lines: String = text.lines().map(|l| format!("; {l}\n")).collect();
        return Ok(read(
            &format!("; generated by {program}\n"),
            &format!("; prusaslicer_config = begin\n{lines}; prusaslicer_config = end\n"),
        ));
    }
    Ok(None)
}

/// The settings inside a project of PrusaSlicer (`Metadata/Slic3r_PE.config`).
pub fn prusa_project(text: &str) -> Option<Found> {
    let values = pairs(text);
    (values.len() > 40).then(|| prusa(values, String::new()))
}

fn between<'a>(text: &'a str, begin: &str, end: &str) -> Option<&'a str> {
    let from = text.find(begin)? + begin.len();
    let to = text[from..].find(end)?;
    Some(&text[from..from + to])
}

fn pairs(block: &str) -> Values {
    block
        .lines()
        .filter_map(|l| l.strip_prefix(';')?.split_once('='))
        .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
        .filter(|(k, _)| !k.is_empty() && k.len() < 100)
        .collect()
}

/// "; generated by PrusaSlicer 2.9.2+win64 on 2026-…" -> "PrusaSlicer 2.9.2"
fn program(head: &str) -> String {
    let line = head.lines().take(200).find_map(|l| {
        let l = l.trim_start_matches(';').trim();
        l.strip_prefix("generated by ")
            .or_else(|| ["BambuStudio", "OrcaSlicer", "Generated with Cura_SteamEngine"].iter().any(|p| l.starts_with(p)).then_some(l))
    });
    let words: Vec<&str> = line.unwrap_or_default().trim_start_matches("Generated with ").split_whitespace().take(2).collect();
    words.join(" ").split('+').next().unwrap_or_default().chars().filter(|c| !c.is_control()).take(60).collect()
}

/// The first of a list: `215,220`, `"PLA";"PETG"`.
fn first(value: &str) -> String {
    let value = value.trim();
    match value.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or_default().to_owned(),
        None => value.split([',', ';']).next().unwrap_or_default().trim().to_owned(),
    }
}

fn own(mut values: Values, program: String) -> Found {
    let mut out = Found { program, ..Found::default() };
    let mut name = |key: &str| values.remove(key).map(|v| first(&v)).unwrap_or_default();
    (out.printer, out.process, out.filament) = (name("printer_settings_id"), name("print_settings_id"), name("filament_settings_id"));
    // what ties the settings to a preset or a printer of somebody else
    for key in [
        "inherits",
        "inherits_group",
        "different_settings_to_system",
        "compatible_printers",
        "compatible_printers_condition",
        "compatible_prints",
        "compatible_prints_condition",
        "compatible_machine_expression_group",
        "compatible_process_expression_group",
        "from",
        "name",
        "version",
        "print_host",
        "printhost_apikey",
        "printhost_user",
        "printhost_password",
    ] {
        values.remove(key);
    }
    let code: Vec<String> = values.keys().filter(|k| is_code(k)).cloned().collect();
    for key in code {
        // only those that say something are worth a word
        if values.remove(&key).is_some_and(|v| !v.trim_matches(['"', ';', ' ']).is_empty())
            && (key == "post_process" || key.starts_with("filament_"))
        {
            out.left.push(key);
        }
    }
    // Without a second filament the slicer switches the tower off by itself. Nobody chose that, and it would be missing in the
    // next print with several colors.
    let one = values.get("filament_type").is_some_and(|t| !t.trim_matches(['"', ' ']).contains([';', ',']));
    if one && values.get("enable_prime_tower").is_some_and(|v| v == "0") {
        values.remove("enable_prime_tower");
        out.left.push("enable_prime_tower".into());
    }
    // the engine knows which of them belong to the print and which to the filament
    out.material = values.clone();
    out.print = values;
    out
}

// ---- PrusaSlicer -----------------------------------------------------------------------------------------------------------------------------

/// The same meaning and the same values.
pub const SAME: &[(&str, &str)] = &[
    ("layer_height", "layer_height"),
    ("first_layer_height", "initial_layer_print_height"),
    ("perimeters", "wall_loops"),
    ("top_solid_layers", "top_shell_layers"),
    ("bottom_solid_layers", "bottom_shell_layers"),
    ("top_solid_min_thickness", "top_shell_thickness"),
    ("bottom_solid_min_thickness", "bottom_shell_thickness"),
    ("fill_density", "sparse_infill_density"),
    ("fill_angle", "infill_direction"),
    ("solid_infill_below_area", "minimum_sparse_infill_area"),
    ("infill_first", "is_infill_first"),
    ("infill_anchor", "infill_anchor"),
    ("infill_anchor_max", "infill_anchor_max"),
    ("thin_walls", "detect_thin_wall"),
    ("overhangs", "detect_overhang_wall"),
    ("extra_perimeters_on_overhangs", "extra_perimeters_on_overhangs"),
    ("avoid_crossing_perimeters", "reduce_crossing_wall"),
    ("only_one_perimeter_first_layer", "only_one_wall_first_layer"),
    ("spiral_vase", "spiral_mode"),
    ("perimeter_generator", "wall_generator"),
    ("resolution_gcode", "resolution"),
    ("elefant_foot_compensation", "elefant_foot_compensation"),
    ("slice_closing_radius", "slice_closing_radius"),
    ("bridge_flow_ratio", "bridge_flow"),
    ("extrusion_width", "line_width"),
    ("perimeter_extrusion_width", "inner_wall_line_width"),
    ("external_perimeter_extrusion_width", "outer_wall_line_width"),
    ("infill_extrusion_width", "sparse_infill_line_width"),
    ("solid_infill_extrusion_width", "internal_solid_infill_line_width"),
    ("top_infill_extrusion_width", "top_surface_line_width"),
    ("first_layer_extrusion_width", "initial_layer_line_width"),
    ("support_material_extrusion_width", "support_line_width"),
    ("skirts", "skirt_loops"),
    ("skirt_distance", "skirt_distance"),
    ("skirt_height", "skirt_height"),
    ("brim_width", "brim_width"),
    ("brim_type", "brim_type"),
    ("brim_separation", "brim_object_gap"),
    ("raft_layers", "raft_layers"),
    ("raft_contact_distance", "raft_contact_distance"),
    ("raft_first_layer_density", "raft_first_layer_density"),
    ("raft_first_layer_expansion", "raft_first_layer_expansion"),
    ("support_material_buildplate_only", "support_on_build_plate_only"),
    ("support_material_threshold", "support_threshold_angle"),
    ("support_material_contact_distance", "support_top_z_distance"),
    ("support_material_interface_layers", "support_interface_top_layers"),
    ("support_material_bottom_interface_layers", "support_interface_bottom_layers"),
    ("support_material_interface_spacing", "support_interface_spacing"),
    ("support_material_spacing", "support_base_pattern_spacing"),
    ("support_tree_angle", "tree_support_branch_angle_organic"),
    ("support_tree_branch_diameter", "tree_support_branch_diameter_organic"),
    ("support_tree_tip_diameter", "tree_support_tip_diameter"),
    ("ironing_flowrate", "ironing_flow"),
    ("ironing_spacing", "ironing_spacing"),
    ("ironing_speed", "ironing_speed"),
    ("fuzzy_skin", "fuzzy_skin"),
    ("fuzzy_skin_thickness", "fuzzy_skin_thickness"),
    ("fuzzy_skin_point_dist", "fuzzy_skin_point_distance"),
    ("wipe_tower", "enable_prime_tower"),
    ("wipe_tower_width", "prime_tower_width"),
    ("wall_transition_length", "wall_transition_length"),
    ("wall_transition_angle", "wall_transition_angle"),
    ("wall_transition_filter_deviation", "wall_transition_filter_deviation"),
    ("wall_distribution_count", "wall_distribution_count"),
    ("min_feature_size", "min_feature_size"),
    ("min_bead_width", "min_bead_width"),
];

/// Nothing or 0 means "as the rest" there; here it would mean 0.
pub const UNLESS_ZERO: &[(&str, &str)] = &[
    ("perimeter_speed", "inner_wall_speed"),
    ("infill_speed", "sparse_infill_speed"),
    ("gap_fill_speed", "gap_infill_speed"),
    ("bridge_speed", "bridge_speed"),
    ("travel_speed", "travel_speed"),
    ("travel_speed_z", "travel_speed_z"),
    ("support_material_speed", "support_speed"),
    ("small_perimeter_speed", "small_perimeter_speed"),
    ("default_acceleration", "default_acceleration"),
    ("first_layer_acceleration", "initial_layer_acceleration"),
    ("perimeter_acceleration", "inner_wall_acceleration"),
    ("external_perimeter_acceleration", "outer_wall_acceleration"),
    ("infill_acceleration", "sparse_infill_acceleration"),
    ("solid_infill_acceleration", "internal_solid_infill_acceleration"),
    ("top_solid_infill_acceleration", "top_surface_acceleration"),
    ("bridge_acceleration", "bridge_acceleration"),
    ("travel_acceleration", "travel_acceleration"),
];

/// A speed that may be written as a part of another one; here all are plain numbers.
pub const PART_OF: &[(&str, &str, &str)] = &[
    ("external_perimeter_speed", "perimeter_speed", "outer_wall_speed"),
    ("solid_infill_speed", "infill_speed", "internal_solid_infill_speed"),
    ("top_solid_infill_speed", "solid_infill_speed", "top_surface_speed"),
    ("support_material_interface_speed", "support_material_speed", "support_interface_speed"),
];

pub const MATERIAL: &[(&str, &[&str])] = &[
    ("temperature", &["nozzle_temperature"]),
    ("first_layer_temperature", &["nozzle_temperature_initial_layer"]),
    ("bed_temperature", &["hot_plate_temp", "textured_plate_temp"]),
    ("first_layer_bed_temperature", &["hot_plate_temp_initial_layer", "textured_plate_temp_initial_layer"]),
    ("extrusion_multiplier", &["filament_flow_ratio"]),
    ("filament_max_volumetric_speed", &["filament_max_volumetric_speed"]),
    ("filament_density", &["filament_density"]),
    ("filament_diameter", &["filament_diameter"]),
    ("filament_cost", &["filament_cost"]),
    ("filament_type", &["filament_type"]),
    ("min_fan_speed", &["fan_min_speed"]),
    ("max_fan_speed", &["fan_max_speed"]),
    ("bridge_fan_speed", &["overhang_fan_speed"]),
    ("disable_fan_first_layers", &["close_fan_the_first_x_layers"]),
    ("full_fan_speed_layer", &["full_fan_speed_layer"]),
    ("fan_below_layer_time", &["fan_cooling_layer_time"]),
    ("slowdown_below_layer_time", &["slow_down_layer_time"]),
    ("min_print_speed", &["slow_down_min_speed"]),
    ("cooling", &["slow_down_for_layer_cooling"]),
];

fn pattern(word: &str) -> Option<&'static str> {
    Some(match word {
        "rectilinear" => "rectilinear",
        "monotonic" => "monotonic",
        "monotoniclines" => "monotonicline",
        "alignedrectilinear" => "alignedrectilinear",
        "grid" => "grid",
        "triangles" => "triangles",
        "stars" => "tri-hexagon",
        "cubic" => "cubic",
        "line" => "line",
        "concentric" => "concentric",
        "honeycomb" => "honeycomb",
        "3dhoneycomb" => "3dhoneycomb",
        "gyroid" => "gyroid",
        "hilbertcurve" => "hilbertcurve",
        "archimedeanchords" => "archimedeanchords",
        "octagramspiral" => "octagramspiral",
        "adaptivecubic" => "adaptivecubic",
        "supportcubic" => "supportcubic",
        "lightning" => "lightning",
        "zigzag" => "zigzag",
        _ => return None,
    })
}

fn number(v: &str) -> Option<f64> {
    v.trim().parse::<f64>().ok().filter(|n| n.is_finite())
}

/// 60 or 50% of `whole`.
fn part(v: &str, whole: Option<f64>) -> Option<f64> {
    match v.trim().strip_suffix('%') {
        Some(p) => Some(number(p)? / 100.0 * whole?),
        None => number(v),
    }
}

fn write(n: f64) -> String {
    let n = (n * 1000.0).round() / 1000.0;
    // not "-0"
    format!("{}", if n == 0.0 { 0.0 } else { n })
}

fn prusa(values: Values, program: String) -> Found {
    let get = |key: &str| values.get(key).map(String::as_str).filter(|v| !v.is_empty() && *v != "nil");
    let on = |key: &str| get(key) == Some("1");
    let mut out = Found {
        program: if program.is_empty() { "PrusaSlicer".into() } else { program },
        printer: get("printer_settings_id").map(first).unwrap_or_default(),
        process: get("print_settings_id").map(first).unwrap_or_default(),
        filament: get("filament_settings_id").map(first).unwrap_or_default(),
        ..Found::default()
    };
    let mut taken: Vec<&str> = Vec::new();
    let print = &mut out.print;
    let mut put = |key: &str, value: String| drop(print.insert(key.to_owned(), value));
    for (theirs, ours) in SAME {
        let theirs = if *theirs == "resolution_gcode" { "gcode_resolution" } else { theirs };
        if let Some(v) = get(theirs) {
            put(ours, v.to_owned());
            taken.push(theirs);
        }
    }
    for (theirs, ours) in UNLESS_ZERO {
        if let Some(v) = get(theirs) {
            taken.push(theirs);
            if number(v) != Some(0.0) {
                put(ours, v.to_owned());
            }
        }
    }
    let speed = |key: &str| {
        // a part of a part: the solid infill is a part of the infill, the top a part of the solid
        let whole = |key: &str| match key {
            "solid_infill_speed" => part(get(key)?, get("infill_speed").and_then(number)),
            _ => get(key).and_then(number),
        };
        let (_, of, _) = PART_OF.iter().find(|p| p.0 == key)?;
        part(get(key)?, whole(of)).filter(|s| *s > 0.0)
    };
    for (theirs, _, ours) in PART_OF {
        if get(theirs).is_some() {
            taken.push(theirs);
            if let Some(s) = speed(theirs) {
                put(ours, write(s));
            }
        }
    }
    for (theirs, ours) in [("first_layer_speed", "initial_layer_speed"), ("first_layer_infill_speed", "initial_layer_infill_speed")] {
        // as a part it means something else for every kind of line
        if let Some(n) = get(theirs).and_then(number).filter(|n| *n > 0.0) {
            put(ours, write(n));
            taken.push(theirs);
        }
    }
    for (theirs, ours) in [
        ("fill_pattern", "sparse_infill_pattern"),
        ("top_fill_pattern", "top_surface_pattern"),
        ("bottom_fill_pattern", "bottom_surface_pattern"),
    ] {
        if let Some(p) = get(theirs).and_then(pattern) {
            put(ours, p.to_owned());
            taken.push(theirs);
        }
    }
    if let Some(v) = get("seam_position") {
        put("seam_position", if v == "rear" { "back" } else { v }.to_owned());
        taken.push("seam_position");
    }
    if let Some(v) = get("infill_overlap").filter(|v| v.ends_with('%')) {
        put("infill_wall_overlap", v.to_owned());
        taken.push("infill_overlap");
    }
    if get("external_perimeters_first").is_some() {
        put("wall_sequence", if on("external_perimeters_first") { "outer wall/inner wall" } else { "inner wall/outer wall" }.to_owned());
        taken.push("external_perimeters_first");
    }
    if get("complete_objects").is_some() {
        put("print_sequence", if on("complete_objects") { "by object" } else { "by layer" }.to_owned());
        taken.push("complete_objects");
    }
    if get("ironing").is_some() {
        put("ironing_type", if on("ironing") { get("ironing_type").unwrap_or("top") } else { "no ironing" }.to_owned());
        taken.extend(["ironing", "ironing_type"]);
    }
    if let Some(v) = get("top_one_perimeter_type") {
        put("only_one_wall_top", if v == "none" { "0" } else { "1" }.to_owned());
        taken.push("top_one_perimeter_type");
    }
    // there one number for both: the part grows and its holes shrink
    if let Some(n) = get("xy_size_compensation").and_then(number) {
        put("xy_contour_compensation", write(n));
        put("xy_hole_compensation", write(-n));
        taken.push("xy_size_compensation");
    }
    if let Some(v) = get("support_material_bottom_contact_distance").and_then(number) {
        // 0: the same as above
        let same = get("support_material_contact_distance").and_then(number).unwrap_or(v);
        put("support_bottom_z_distance", write(if v == 0.0 { same } else { v }));
        taken.push("support_material_bottom_contact_distance");
    }
    if let Some(v) = get("support_material_xy_spacing") {
        let width =
            ["external_perimeter_extrusion_width", "extrusion_width"].iter().find_map(|k| get(k).and_then(number).filter(|w| *w > 0.0));
        if let Some(d) = part(v, width) {
            put("support_object_xy_distance", write(d));
            taken.push("support_material_xy_spacing");
        }
    }
    if get("support_material").is_some() {
        let style = get("support_material_style").unwrap_or("grid");
        let tree = matches!(style, "tree" | "organic");
        put("enable_support", if on("support_material") { "1" } else { "0" }.to_owned());
        put(
            "support_type",
            format!(
                "{}({})",
                if tree { "tree" } else { "normal" },
                if get("support_material_auto") == Some("0") { "manual" } else { "auto" }
            ),
        );
        put(
            "support_style",
            match style {
                "snug" => "snug",
                "organic" => "organic",
                "tree" => "default",
                _ => "grid",
            }
            .to_owned(),
        );
        taken.extend(["support_material", "support_material_auto", "support_material_style"]);
    }
    for (theirs, ours) in MATERIAL {
        if let Some(v) = get(theirs).map(first).filter(|v| !v.is_empty() && v != "nil") {
            for key in *ours {
                out.material.insert((*key).to_owned(), v.clone());
            }
            taken.push(theirs);
        }
    }
    // what the printer is and what its presets are called is nobody's setting for a print
    let about = |k: &str| {
        [
            "machine_",
            "printer_",
            "printhost",
            "print_host",
            "compatible_",
            "inherits",
            "retract",
            "deretract",
            "wipe",
            "thumbnails",
            "extruder",
            "filament_",
            "bed_",
            "nozzle_",
            "start_",
            "end_",
            "single_extruder",
            "cooling_tube",
            "parking_pos",
            "use_",
            "max_",
            "min_",
            "travel_",
            "autoemit",
            "remaining_times",
            "silent_mode",
            "z_offset",
            "variable_layer",
            "gcode_flavor",
            "binary_gcode",
            "color_change",
            "pause_print",
            "template_custom",
            "toolchange",
            "before_layer",
            "between_objects",
            "layer_gcode",
            "notes",
            "output_filename",
            "resolution",
            "host_type",
            "high_current",
            "extra_loading",
            "multimaterial_purging",
            "prefer_clockwise",
            "default_filament",
            "default_print",
            "threads",
            "duplicate_distance",
            "extrusion_axis",
            "gcode_label",
            "gcode_comments",
            "standby_",
            "wiping_",
            "slicing_mode",
            "infill_extruder",
            "perimeter_extruder",
            "solid_infill_extruder",
            "support_material_extruder",
        ]
        .iter()
        .any(|p| k.starts_with(p))
            || k.ends_with("_settings_id")
    };
    out.left = values
        .iter()
        .filter(|(k, v)| !v.is_empty() && *v != "0" && *v != "\"\"" && !taken.contains(&k.as_str()) && !about(k))
        .map(|(k, _)| k.clone())
        .collect();
    out
}

// ---- Cura ------------------------------------------------------------------------------------------------------------------------------------

pub const CURA: &[(&str, &str)] = &[
    ("layer_height", "layer_height"),
    ("layer_height_0", "initial_layer_print_height"),
    ("line_width", "line_width"),
    ("wall_line_width_0", "outer_wall_line_width"),
    ("wall_line_width_x", "inner_wall_line_width"),
    ("infill_line_width", "sparse_infill_line_width"),
    ("wall_line_count", "wall_loops"),
    ("top_layers", "top_shell_layers"),
    ("bottom_layers", "bottom_shell_layers"),
    ("top_thickness", "top_shell_thickness"),
    ("bottom_thickness", "bottom_shell_thickness"),
    ("speed_infill", "sparse_infill_speed"),
    ("speed_wall_0", "outer_wall_speed"),
    ("speed_wall_x", "inner_wall_speed"),
    ("speed_support", "support_speed"),
    ("speed_travel", "travel_speed"),
    ("speed_layer_0", "initial_layer_speed"),
    ("speed_ironing", "ironing_speed"),
    ("acceleration_infill", "sparse_infill_acceleration"),
    ("acceleration_wall_0", "outer_wall_acceleration"),
    ("acceleration_wall_x", "inner_wall_acceleration"),
    ("acceleration_travel", "travel_acceleration"),
    ("acceleration_print", "default_acceleration"),
    ("ironing_line_spacing", "ironing_spacing"),
    ("xy_offset", "xy_contour_compensation"),
    ("hole_xy_offset", "xy_hole_compensation"),
    ("support_top_distance", "support_top_z_distance"),
    ("support_bottom_distance", "support_bottom_z_distance"),
    ("support_xy_distance", "support_object_xy_distance"),
    ("brim_width", "brim_width"),
    ("skirt_line_count", "skirt_loops"),
    ("skirt_gap", "skirt_distance"),
    ("magic_fuzzy_skin_thickness", "fuzzy_skin_thickness"),
];

/// True and False there, 1 and 0 here.
pub const CURA_SWITCHES: &[(&str, &str)] =
    &[("support_enable", "enable_support"), ("magic_spiralize", "spiral_mode"), ("prime_tower_enable", "enable_prime_tower")];

pub const CURA_MATERIAL: &[(&str, &[&str])] = &[
    ("material_print_temperature", &["nozzle_temperature"]),
    ("material_print_temperature_layer_0", &["nozzle_temperature_initial_layer"]),
    ("material_bed_temperature", &["hot_plate_temp", "textured_plate_temp"]),
    ("material_bed_temperature_layer_0", &["hot_plate_temp_initial_layer", "textured_plate_temp_initial_layer"]),
    ("cool_fan_speed_min", &["fan_min_speed"]),
    ("cool_fan_speed_max", &["fan_max_speed"]),
    ("cool_min_layer_time", &["slow_down_layer_time"]),
    ("cool_fan_full_layer", &["full_fan_speed_layer"]),
];

fn cura(head: &str, tail: &str) -> Option<Found> {
    let mut text = String::new();
    for line in tail.lines().filter_map(|l| l.strip_prefix(";SETTING_3 ")) {
        text += line;
    }
    // written as JSON, and that once more with its backslashes doubled
    let mut plain = String::with_capacity(text.len());
    let mut letters = text.chars();
    while let Some(c) = letters.next() {
        plain.push(match c {
            '\\' => match letters.next()? {
                'n' => '\n',
                'r' => '\r',
                other => other,
            },
            c => c,
        });
    }
    let all: Value = serde_json::from_str(&plain).ok()?;
    let mut values = Values::new();
    let mut names = Values::new();
    let one = |text: &str, values: &mut Values, names: &mut Values| {
        let mut part = String::new();
        for line in text.lines() {
            if let Some(name) = line.trim().strip_prefix('[') {
                part = name.trim_end_matches(']').to_owned();
            } else if let Some((k, v)) = line.split_once('=') {
                let (k, v) = (k.trim().to_owned(), v.trim().to_owned());
                match part.as_str() {
                    "values" => drop(values.insert(k, v)),
                    _ => drop(names.entry(k).or_insert(v)),
                }
            }
        }
    };
    one(all["global_quality"].as_str()?, &mut values, &mut names);
    // the first extruder; what is said for it counts more
    if let Some(e) = all["extruder_quality"][0].as_str() {
        one(e, &mut values, &mut names);
    }
    let mut out = Found {
        program: Some(program(head)).filter(|p| !p.is_empty()).map_or_else(|| "Cura".into(), |p| p.replace("Cura_SteamEngine", "Cura")),
        process: names.get("name").cloned().unwrap_or_default(),
        printer: names.get("definition").cloned().unwrap_or_default(),
        partly: true,
        ..Found::default()
    };
    let mut taken: Vec<&str> = Vec::new();
    // "=line_width * 2" is a rule, not a value
    let get = |key: &str| values.get(key).map(String::as_str).filter(|v| !v.is_empty() && !v.starts_with('='));
    let truth = |key: &str| get(key).map(|v| v.eq_ignore_ascii_case("true"));
    let print = &mut out.print;
    let mut put = |key: &str, value: String| drop(print.insert(key.to_owned(), value));
    for (theirs, ours) in CURA {
        if let Some(n) = get(theirs).and_then(number) {
            put(ours, write(n));
            taken.push(theirs);
        }
    }
    for (theirs, ours) in CURA_SWITCHES {
        if let Some(on) = truth(theirs) {
            put(ours, u8::from(on).to_string());
            taken.push(theirs);
        }
    }
    if let Some(n) = get("infill_sparse_density").and_then(number) {
        put("sparse_infill_density", format!("{}%", write(n)));
        taken.push("infill_sparse_density");
    }
    if let Some(n) = get("ironing_flow").and_then(number) {
        put("ironing_flow", format!("{}%", write(n)));
        taken.push("ironing_flow");
    }
    if let Some(p) = get("infill_pattern").and_then(|p| {
        Some(match p {
            "grid" => "grid",
            "lines" => "line",
            "triangles" => "triangles",
            "trihexagon" => "tri-hexagon",
            "cubic" => "cubic",
            "cubicsubdiv" => "adaptivecubic",
            "quarter_cubic" => "quartercubic",
            "concentric" => "concentric",
            "zigzag" => "zigzag",
            "gyroid" => "gyroid",
            "lightning" => "lightning",
            _ => return None,
        })
    }) {
        put("sparse_infill_pattern", p.to_owned());
        taken.push("infill_pattern");
    }
    if let Some(s) = get("z_seam_type").and_then(|s| {
        Some(match s {
            "back" => "back",
            "random" => "random",
            "shortest" => "nearest",
            "sharpest_corner" => "aligned",
            _ => return None,
        })
    }) {
        put("seam_position", s.to_owned());
        taken.push("z_seam_type");
    }
    // there one speed for both
    if let Some(n) = get("speed_topbottom").and_then(number) {
        put("top_surface_speed", write(n));
        put("internal_solid_infill_speed", write(n));
        taken.push("speed_topbottom");
    }
    if let Some(on) = truth("ironing_enabled") {
        put(
            "ironing_type",
            if !on {
                "no ironing"
            } else if truth("ironing_only_highest_layer") == Some(true) {
                "topmost"
            } else {
                "top"
            }
            .to_owned(),
        );
        taken.extend(["ironing_enabled", "ironing_only_highest_layer"]);
    }
    if let Some(on) = truth("magic_fuzzy_skin_enabled") {
        put("fuzzy_skin", if on { "external" } else { "none" }.to_owned());
        taken.push("magic_fuzzy_skin_enabled");
    }
    if let Some(on) = truth("infill_before_walls") {
        put("is_infill_first", u8::from(on).to_string());
        taken.push("infill_before_walls");
    }
    if let Some(s) = get("support_structure") {
        put("support_type", format!("{}(auto)", if s == "tree" { "tree" } else { "normal" }));
        taken.push("support_structure");
    }
    if let Some(s) = get("support_type") {
        put("support_on_build_plate_only", u8::from(s == "buildplate").to_string());
        taken.push("support_type");
    }
    // there from the vertical, here from the plate
    if let Some(n) = get("support_angle").and_then(number).filter(|n| (0.0..=90.0).contains(n)) {
        put("support_threshold_angle", write((90.0 - n).round()));
        taken.push("support_angle");
    }
    if let Some(s) = get("print_sequence") {
        put("print_sequence", if s == "one_at_a_time" { "by object" } else { "by layer" }.to_owned());
        taken.push("print_sequence");
    }
    match get("adhesion_type") {
        Some("brim") => put("brim_type", "outer_only".into()),
        Some(_) => put("brim_type", "no_brim".into()),
        None => {}
    }
    if matches!(get("adhesion_type"), Some("brim" | "skirt" | "none")) {
        taken.push("adhesion_type");
    }
    for (theirs, ours) in CURA_MATERIAL {
        if let Some(n) = get(theirs).and_then(number) {
            for key in *ours {
                out.material.insert((*key).to_owned(), write(n));
            }
            taken.push(theirs);
        }
    }
    if let Some(n) = get("material_flow").and_then(number) {
        out.material.insert("filament_flow_ratio".into(), write(n / 100.0));
        taken.push("material_flow");
    }
    out.left = values.keys().filter(|k| !taken.contains(&k.as_str())).cloned().collect();
    (!values.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRUSA: &str = "G1 X1\n; prusaslicer_config = begin\n; layer_height = 0.15\n; first_layer_height = 0.2\n; perimeters = 3\n; fill_density = 15%\n; fill_pattern = stars\n; top_fill_pattern = monotoniclines\n; perimeter_speed = 60\n; external_perimeter_speed = 50%\n; infill_speed = 100\n; solid_infill_speed = 80%\n; top_solid_infill_speed = 50%\n; bridge_acceleration = 0\n; seam_position = rear\n; support_material = 1\n; support_material_auto = 1\n; support_material_style = organic\n; support_material_xy_spacing = 60%\n; external_perimeter_extrusion_width = 0.45\n; support_material_contact_distance = 0.2\n; support_material_bottom_contact_distance = 0\n; xy_size_compensation = -0.05\n; ironing = 0\n; ironing_type = top\n; temperature = 215,220\n; first_layer_temperature = 220,220\n; bed_temperature = 60,60\n; filament_type = PLA;PETG\n; filament_settings_id = \"Prusament PLA\";\"Other\"\n; print_settings_id = 0.15mm QUALITY\n; printer_settings_id = MK3S\n; post_process = \"/bin/evil\"\n; start_gcode = G28\n; solid_infill_every_layers = 5\n; retract_length = 0.8\n; prusaslicer_config = end\n";

    #[test]
    fn prusaslicer() {
        let f = read("; generated by PrusaSlicer 2.9.2+win64 on 2026-01-01\n", PRUSA).unwrap();
        assert_eq!(
            (f.program.as_str(), f.printer.as_str(), f.process.as_str(), f.filament.as_str(), f.partly),
            ("PrusaSlicer 2.9.2", "MK3S", "0.15mm QUALITY", "Prusament PLA", false)
        );
        for (key, want) in [
            ("layer_height", "0.15"),
            ("initial_layer_print_height", "0.2"),
            ("wall_loops", "3"),
            ("sparse_infill_density", "15%"),
            ("sparse_infill_pattern", "tri-hexagon"),
            ("top_surface_pattern", "monotonicline"),
            ("inner_wall_speed", "60"),
            ("outer_wall_speed", "30"),
            ("internal_solid_infill_speed", "80"),
            ("top_surface_speed", "40"),
            ("seam_position", "back"),
            ("enable_support", "1"),
            ("support_type", "tree(auto)"),
            ("support_style", "organic"),
            ("support_object_xy_distance", "0.27"),
            ("support_bottom_z_distance", "0.2"),
            ("xy_contour_compensation", "-0.05"),
            ("xy_hole_compensation", "0.05"),
            ("ironing_type", "no ironing"),
        ] {
            assert_eq!(f.print.get(key).map(String::as_str), Some(want), "{key}");
        }
        assert!(!f.print.contains_key("bridge_acceleration"), "0 there means as the rest");
        for (key, want) in [
            ("nozzle_temperature", "215"),
            ("nozzle_temperature_initial_layer", "220"),
            ("hot_plate_temp", "60"),
            ("textured_plate_temp", "60"),
            ("filament_type", "PLA"),
        ] {
            assert_eq!(f.material.get(key).map(String::as_str), Some(want), "{key}");
        }
        assert_eq!(f.left, ["post_process", "solid_infill_every_layers"]);
    }

    #[test]
    fn cura_says_what_was_changed() {
        let global = "[general]\nversion = 4\nname = Fine \\ good\ndefinition = creality_ender3\n\n[metadata]\ntype = quality_changes\n\n[values]\nlayer_height_0 = 0.24\nadhesion_type = brim\nsupport_enable = True\nsupport_structure = tree\nmaterial_bed_temperature = 65\n\n";
        let extruder = "[general]\nversion = 4\nname = Fine\n\n[values]\ninfill_sparse_density = 12.5\ninfill_pattern = cubicsubdiv\nspeed_topbottom = 25\nsupport_angle = 55\nmaterial_flow = 96\nwall_thickness = =line_width * 3\nz_seam_type = sharpest_corner\nironing_enabled = False\ncoasting_enable = True\n\n";
        let text = json!({"global_quality": global, "extruder_quality": [extruder]}).to_string();
        let safe = text.replace('\\', "\\\\").replace('\n', "\\n");
        let mut tail = String::from("G1 X1\n;End of Gcode\n");
        for piece in safe.as_bytes().chunks(69) {
            tail += &format!(";SETTING_3 {}\n", String::from_utf8_lossy(piece));
        }
        let f = read(";FLAVOR:Marlin\n;Generated with Cura_SteamEngine 5.10.0\n", &tail).unwrap();
        assert_eq!(
            (f.program.as_str(), f.process.as_str(), f.printer.as_str(), f.partly),
            ("Cura 5.10.0", "Fine \\ good", "creality_ender3", true)
        );
        for (key, want) in [
            ("initial_layer_print_height", "0.24"),
            ("brim_type", "outer_only"),
            ("enable_support", "1"),
            ("support_type", "tree(auto)"),
            ("sparse_infill_density", "12.5%"),
            ("sparse_infill_pattern", "adaptivecubic"),
            ("top_surface_speed", "25"),
            ("internal_solid_infill_speed", "25"),
            ("support_threshold_angle", "35"),
            ("seam_position", "aligned"),
            ("ironing_type", "no ironing"),
        ] {
            assert_eq!(f.print.get(key).map(String::as_str), Some(want), "{key}");
        }
        assert_eq!((f.material["filament_flow_ratio"].as_str(), f.material["hot_plate_temp"].as_str()), ("0.96", "65"));
        assert_eq!(f.left, ["coasting_enable", "wall_thickness"]);
        // one line is missing
        assert_eq!(read("", &tail.replacen(";SETTING_3 ", ";", 1)), None);
    }

    #[test]
    fn a_tower_that_nobody_switched_off() {
        let file = |types: &str, on: u8| {
            format!("; CONFIG_BLOCK_START\n; layer_height = 0.2\n; enable_prime_tower = {on}\n; filament_type = {types}\n; CONFIG_BLOCK_END\n")
        };
        for (types, on, want) in [("PLA", 0, None), ("PLA;PETG", 0, Some("0")), ("PLA", 1, Some("1"))] {
            let found = read("", &file(types, on)).unwrap();
            assert_eq!(found.print.get("enable_prime_tower").map(String::as_str), want, "{types} {on}");
            assert_eq!(found.left.contains(&"enable_prime_tower".to_owned()), want.is_none());
        }
    }

    #[test]
    fn our_own_files() {
        let block = "; CONFIG_BLOCK_START\n; layer_height = 0.2\n; print_settings_id = 0.20mm Standard @Voron\n; printer_settings_id = Voron 2.4 300 0.4 nozzle\n; filament_settings_id = \"Generic PLA @System\"\n; filament_start_gcode = \"; hello\\nM900 K1\"\n; machine_start_gcode = PRINT_START\n; post_process = rm\n; layer_change_gcode = \n; inherits_group = ;;\n; wall_loops = 4\n; CONFIG_BLOCK_END\n";
        let f = read("; HEADER_BLOCK_START\n; generated by OrcaSlicer 2.5.5 on 2026-12-01 at 10:00:00\n", block).unwrap();
        assert_eq!(
            (f.program.as_str(), f.process.as_str(), f.filament.as_str()),
            ("OrcaSlicer 2.5.5", "0.20mm Standard @Voron", "Generic PLA @System")
        );
        assert_eq!(
            (f.print.len(), f.print["wall_loops"].as_str(), f.left.as_slice()),
            (2, "4", &["filament_start_gcode".to_owned(), "post_process".into()][..])
        );
        // at the beginning of the file, as Bambu Studio writes it
        assert!(read(&format!("; BambuStudio 02.01.00.59\n{block}"), "G1 X1").is_some());
        assert_eq!(read("; hello\n", "G1 X1\n"), None);
    }

    #[test]
    fn out_of_a_project() {
        let mut all = serde_json::Map::new();
        for i in 0..50 {
            all.insert(format!("key_{i}"), json!("1"));
        }
        all.extend(json!({"layer_height": "0.16", "nozzle_temperature": ["220", "240"], "filament_type": ["PLA", "PETG"], "post_process": ["x"], "print_settings_id": "0.16mm", "version": "02.01.00.59"}).as_object().unwrap().clone());
        let f = project(&Value::Object(all).to_string()).unwrap();
        assert_eq!(
            (
                f.print["layer_height"].as_str(),
                f.material["nozzle_temperature"].as_str(),
                f.material["filament_type"].as_str(),
                f.process.as_str()
            ),
            ("0.16", "220,240", "PLA;PETG", "0.16mm")
        );
        assert_eq!(f.left, ["post_process"]);
        assert_eq!(project("{\"a\": 1}"), None);
    }
}
