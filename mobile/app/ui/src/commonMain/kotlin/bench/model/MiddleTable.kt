// Made by lookkit (cargo run --bin tokens -- middle FILE). Do not change by hand: change lookkit/src/middle.rs, which the web page reads too.
package bench.model

import bench.icons.Icons
import bench.parts.Draw

val MIDDLE: List<DefGroup> by lazy(LazyThreadSafetyMode.NONE) {
    listOf(
        DefGroup("layers", "Layers", Icons.Layers, listOf(
            num("layer_height", "Layer height", "Thin layers leave smaller steps and take longer. A 0.4 mm nozzle prints 0.08 to 0.32 mm.", Draw.Layer, "mm", 0.08, 0.32, 0.04, 2, 2, "print"),
            num("initial_layer_print_height", "First layer height", "A thicker first layer makes up for a plate that is not quite level.", Draw.FirstLayer, "mm", 0.1, 0.4, 0.05, 2, 2, "print"),
        )),
        DefGroup("walls", "Walls", Icons.Wall, listOf(
            num("wall_loops", "Number of walls", "Walls carry most of the load. One more wall helps more than more infill.", Draw.Walls, "", 1, 8, 1, 1, 0, "print"),
            choice("wall_generator", "Thin places", "Lines of one width leave gaps where they do not fit. Lines that change their width fill them.", Draw.WallKind, "One width" to "classic", "Width that fits" to "arachne", home = "print"),
            choice("seam_position", "Seam", "Each layer starts and ends somewhere and leaves a small mark. This says where.", Draw.Seam, "Nearest point" to "nearest", "In one line" to "aligned", "At the back" to "back", "Spread out" to "random", "At the back, in line" to "aligned_back", home = "print"),
            num("xy_hole_compensation", "Size of holes", "Makes round holes wider or tighter when a screw or a pin does not fit.", Draw.HoleSize, "mm", -0.3, 0.3, 0.05, 3, 2, "print"),
            num("elefant_foot_compensation", "Edge of the first layer", "The first layer is pressed wide. Its edge is drawn in by this much.", Draw.Foot, "mm", 0, 0.4, 0.05, 2, 2, "print"),
        )),
        DefGroup("surface", "Surfaces", Icons.Surface, listOf(
            num("top_shell_layers", "Layers on top", "Closed layers over the infill. Too few let the infill show through.", Draw.TopLayers, "", 1, 10, 1, 1, 0, "print"),
            num("bottom_shell_layers", "Layers at the bottom", "Closed layers under the infill.", Draw.BottomLayers, "", 1, 10, 1, 1, 0, "print"),
            choice("top_surface_pattern", "Lines on top", "The way the lines of the upper surface run.", Draw.TopPattern, "Straight" to "monotonicline", "Rings" to "concentric", "Spiral" to "archimedeanchords", home = "print"),
            choice("ironing_type", "Ironing", "The hot nozzle goes over the upper surface once more and smooths it. It takes longer.", Draw.Ironing, "Off" to "no ironing", "All upper surfaces" to "top", "Only the highest" to "topmost", home = "print"),
        )),
        DefGroup("infill", "Infill", Icons.Infill, listOf(
            num("sparse_infill_density", "Amount of infill", "How much of the inside is filled. 15 % is enough for most parts, 40 % for loaded ones.", Draw.InfillAmount, "%", 0, 100, 5, 4, 0, "print"),
            choice("sparse_infill_pattern", "Pattern of the infill", "Gyroid is equally strong in all directions. Lightning only holds up the top and saves material.", Draw.InfillPattern, "Grid" to "grid", "Gyroid" to "gyroid", "Lines" to "line", "Tri-hexagon" to "tri-hexagon", "Honeycomb" to "honeycomb", "Cubic" to "cubic", "Lightning" to "lightning", home = "print"),
            choice("graded_infill", "Lighter inside", "Infill is needed near the walls and under the top. Further inside less will do. For Grid and Cubic.", Draw.Lighter, "Same everywhere" to "off", "Dense near walls and top" to "walls_and_top", "Dense only under the top" to "top", home = "print"),
        )),
        DefGroup("supports", "Supports", Icons.Supports, listOf(
            switch("enable_support", "Supports", "Holds up what would start in the air. Broken off after the print.", Draw.Supports),
            choice("support_type", "Kind of supports", "Straight ones carry wide, flat undersides. Trees touch the part less and use less material.", Draw.SupportKind, "Straight" to "normal(auto)", "Tree" to "tree(auto)", home = "print"),
            switch("support_thin_tips", "Thin tips", "Trees touch the part with small points instead of a flat top. They break off easily; the underside gets less even.", Draw.Tips),
            num("support_threshold_angle", "From which angle", "Surfaces flatter than this get supports. Most printers manage 45° without.", Draw.SupportAngle, "°", 0, 80, 5, 4, 0, "print"),
            switch("support_on_build_plate_only", "Only from the plate", "No supports that stand on the part itself.", Draw.SupportPlace),
            num("support_top_z_distance", "Gap to the part", "A larger gap comes off more easily, a smaller one leaves a cleaner underside.", Draw.SupportGap, "mm", 0, 0.4, 0.05, 2, 2, "print"),
            num("support_interface_top_layers", "Dense layers under the part", "Closed layers between support and part. They make the underside smoother.", Draw.SupportFace, "", 0, 5, 1, 1, 0, "print"),
        )),
        DefGroup("plate", "Plate", Icons.Bed, listOf(
            choice("curr_bed_type", "Surface of the plate", "Each surface needs its own temperature.", Draw.Plate, "Textured" to "Textured PEI Plate", "Smooth" to "High Temp Plate", "Cool" to "Cool Plate", home = "project"),
            choice("brim_type", "Brim", "A thin edge around the first layer. It holds small and tall parts on the plate.", Draw.Brim, "Off" to "no_brim", "Where needed" to "auto_brim", "Around the outside" to "outer_only", "Outside and inside" to "outer_and_inner", home = "print"),
            num("brim_width", "Width of the brim", "Wider holds better and takes longer to trim.", Draw.Brim, "mm", 0, 15, 1, 5, 0, "print"),
            num("skirt_loops", "Skirt", "Lines around the parts before the print starts. They get the nozzle flowing.", Draw.Skirt, "", 0, 5, 1, 1, 0, "print"),
            num("raft_layers", "Raft", "A base of several layers under the part, for plates that hold badly.", Draw.Raft, "", 0, 5, 1, 1, 0, "print"),
        )),
        DefGroup("speed", "Speed", Icons.Gauge, listOf(
            num("outer_wall_speed", "Outer wall", "The wall one sees. Slower makes it smoother.", Draw.SpeedOuter, "mm/s", 0, 500, 20, 5, 0, "print"),
            num("inner_wall_speed", "Inner walls", "Not seen, so they may be faster.", Draw.SpeedInner, "mm/s", 0, 500, 20, 5, 0, "print"),
            num("sparse_infill_speed", "Infill", "Usually the fastest part of the print.", Draw.SpeedInfill, "mm/s", 0, 500, 20, 5, 0, "print"),
            num("initial_layer_speed", "First layer", "Slow, so that it sticks.", Draw.SpeedFirst, "mm/s", 0, 200, 10, 5, 0, "print", "initial_layer_infill_speed"),
            num("travel_speed", "Moves without printing", "From one place to the next.", Draw.SpeedTravel, "mm/s", 0, 1000, 50, 5, 0, "print"),
            choice("tall_slowdown", "Tall prints", "Tall, thin parts swing near the top, and the walls get uneven. Slower up there helps.", Draw.Tall, "Same speed" to "off", "Slower from a height" to "height", "Slower where thin" to "thin", home = "print"),
        )),
        DefGroup("heat", "Material", Icons.Thermo, listOf(
            num("nozzle_temperature", "Nozzle temperature", "Too cold: layers come apart. Too hot: strings and drops.", Draw.HeatNozzle, "°C", 180, 300, 5, 6, 0, "filament", "nozzle_temperature_initial_layer"),
            num("hot_plate_temp", "Plate temperature", "Warm enough to hold the first layer, cool enough to let go at the end.", Draw.HeatBed, "°C", 0, 120, 5, 6, 0, "filament", "hot_plate_temp_initial_layer"),
            num("fan_max_speed", "Cooling fan", "Air on the fresh line. PLA likes much of it, ABS hardly any.", Draw.Fan, "%", 0, 100, 5, 5, 0, "filament"),
            num("filament_flow_ratio", "Amount of material", "Less when surfaces swell, more when there are gaps between lines.", Draw.Flow, "", 0.85, 1.15, 0.01, 5, 2, "filament"),
            num("filament_max_volumetric_speed", "Most the nozzle melts", "Limits every speed. More than the nozzle can melt leaves gaps.", Draw.MaxFlow, "mm³/s", 2, 32, 1, 5, 0, "filament"),
            num("filament_print_wall_loops", "Walls of this material", "A number of its own, for example more walls for a soft material. Without one, the number under Walls holds.", Draw.Walls, "", 1, 8, 1, 1, 0, "filament"),
            num("filament_print_outer_wall_speed", "Outer wall of this material", "Slows one material down and leaves the others alone. Without a value of its own, the one under Speed holds.", Draw.SpeedOuter, "mm/s", 0, 500, 20, 5, 0, "filament"),
            num("filament_retraction_length", "Pull back before a move", "Pulls the material back a little, so that no strings form.", Draw.Pullback, "mm", 0, 2, 0.1, 5, 1, "filament"),
        )),
        DefGroup("special", "Special", Icons.Star, listOf(
            choice("fuzzy_skin", "Rough skin", "The outer wall trembles on purpose and hides layer lines.", Draw.Fuzzy, "Off" to "none", "Outside" to "external", "With holes" to "all", home = "print"),
            switch("spiral_mode", "Vase", "One wall in one long spiral, no seam. For open, thin shapes.", Draw.Vase),
            choice("print_sequence", "Order of the parts", "All parts together, or one after the other when there is room for the head.", Draw.Order, "Layer by layer" to "by layer", "Part by part" to "by object", home = "print"),
            switch("enable_prime_tower", "Purge tower", "Cleans the nozzle after each change of color, beside the part.", Draw.Tower),
        )),
    )
}

val ALSO: Map<String, Also> by lazy(LazyThreadSafetyMode.NONE) {
    buildMap {
        for (k in "line_width initial_layer_line_width outer_wall_line_width inner_wall_line_width top_surface_line_width sparse_infill_line_width internal_solid_infill_line_width support_line_width bridge_line_width skin_infill_line_width skeleton_infill_line_width".split(' ')) put(k, Also(Draw.LineWidth))
        for (k in "bottom_surface_pattern internal_solid_infill_pattern ironing_pattern support_interface_pattern".split(' ')) put(k, Also(Draw.TopPattern, words = listOf("monotonicline", "concentric", "archimedeanchords")))
        for (k in "bridge_speed bridge_flow bridge_density bridge_acceleration bridge_angle bridge_no_support max_bridge_length thick_bridges".split(' ')) put(k, Also(Draw.Bridge, 0f, choice = 0))
        for (k in "internal_bridge_speed internal_bridge_flow internal_bridge_density internal_bridge_angle thick_internal_bridges enable_extra_bridge_layer dont_filter_internal_bridges".split(' ')) put(k, Also(Draw.Bridge, 0f, choice = 1))
        for (k in "overhang_1_4_speed".split(' ')) put(k, Also(Draw.Overhang, 0f, choice = 0))
        for (k in "overhang_2_4_speed".split(' ')) put(k, Also(Draw.Overhang, 0f, choice = 1))
        for (k in "overhang_3_4_speed".split(' ')) put(k, Also(Draw.Overhang, 0f, choice = 2))
        for (k in "overhang_4_4_speed".split(' ')) put(k, Also(Draw.Overhang, 0f, choice = 3))
        for (k in "detect_overhang_wall enable_overhang_speed make_overhang_printable extra_perimeters_on_overhangs overhang_reverse slowdown_for_curled_perimeters overhang_flow_ratio".split(' ')) put(k, Also(Draw.Overhang, 0f, choice = 2))
        for (k in "wall_sequence".split(' ')) put(k, Also(Draw.WallOrder, words = listOf("inner wall/outer wall", "outer wall/inner wall", "inner-outer-inner wall")))
        for (k in "enable_arc_fitting".split(' ')) put(k, Also(Draw.Arcs))
        for (k in "reduce_crossing_wall".split(' ')) put(k, Also(Draw.Detour))
        for (k in "max_travel_detour_distance".split(' ')) put(k, Also(Draw.Detour, 0f, choice = 1))
        for (k in "only_one_wall_top only_one_wall_first_layer".split(' ')) put(k, Also(Draw.OneWallTop))
        for (k in "detect_thin_wall".split(' ')) put(k, Also(Draw.ThinWall))
        for (k in "alternate_extra_wall".split(' ')) put(k, Also(Draw.ExtraWall))
        for (k in "infill_anchor infill_anchor_max".split(' ')) put(k, Also(Draw.Anchor))
        for (k in "top_shell_thickness".split(' ')) put(k, Also(Draw.TopLayers, 4f))
        for (k in "bottom_shell_thickness".split(' ')) put(k, Also(Draw.BottomLayers, 3f))
        for (k in "xy_contour_compensation".split(' ')) put(k, Also(Draw.HoleSize))
        for (k in "elefant_foot_compensation_layers".split(' ')) put(k, Also(Draw.Foot, 0.15f))
        for (k in "outer_wall_acceleration outer_wall_jerk outer_wall_flow_ratio".split(' ')) put(k, Also(Draw.SpeedOuter, 100f))
        for (k in "inner_wall_acceleration inner_wall_jerk inner_wall_flow_ratio".split(' ')) put(k, Also(Draw.SpeedInner, 100f))
        for (k in "internal_solid_infill_speed gap_infill_speed sparse_infill_acceleration internal_solid_infill_acceleration infill_jerk sparse_infill_flow_ratio internal_solid_infill_flow_ratio".split(' ')) put(k, Also(Draw.SpeedInfill, 100f))
        for (k in "initial_layer_infill_speed initial_layer_travel_speed initial_layer_acceleration initial_layer_travel_acceleration initial_layer_jerk slow_down_layers first_layer_flow_ratio".split(' ')) put(k, Also(Draw.SpeedFirst, 100f))
        for (k in "travel_acceleration travel_jerk".split(' ')) put(k, Also(Draw.SpeedTravel, 100f))
        for (k in "ironing_flow ironing_spacing ironing_inset ironing_angle ironing_speed ironing_min_area ironing_every_layers".split(' ')) put(k, Also(Draw.Ironing, 0f, choice = 1))
        for (k in "support_thin_tip_diameter support_thin_tip_length".split(' ')) put(k, Also(Draw.Tips, 0f, choice = 1))
        for (k in "overhang_arcs overhang_arc_speed overhang_arc_radius".split(' ')) put(k, Also(Draw.Overhang, 0f, choice = 0))
        for (k in "support_kind".split(' ')) put(k, Also(Draw.SupportKind, words = listOf("normal", "tree")))
        for (k in "overhang_fan_steps overhang_fan_speed_25 overhang_fan_speed_50 overhang_fan_speed_75 overhang_fan_speed_100".split(' ')) put(k, Also(Draw.Overhang, 0f, choice = 0))
        for (k in "support_bottom_z_distance raft_contact_distance".split(' ')) put(k, Also(Draw.SupportGap))
        for (k in "support_interface_bottom_layers".split(' ')) put(k, Also(Draw.SupportFace))
        for (k in "support_speed support_base_pattern support_base_pattern_spacing support_object_xy_distance support_expansion support_flow_ratio".split(' ')) put(k, Also(Draw.Supports, 1f, choice = 1))
        for (k in "support_critical_regions_only".split(' ')) put(k, Also(Draw.SupportPlace))
        for (k in "raft_expansion".split(' ')) put(k, Also(Draw.Raft, 2f))
        for (k in "raft_first_layer_density".split(' ')) put(k, Also(Draw.Raft, 1f))
        for (k in "skirt_distance skirt_height skirt_speed skirt_type".split(' ')) put(k, Also(Draw.Skirt, 2f))
        for (k in "brim_object_gap brim_flow_ratio extra_brim_width".split(' ')) put(k, Also(Draw.Brim, 5f, choice = 2))
        for (k in "fuzzy_skin_thickness fuzzy_skin_point_distance fuzzy_skin_mode fuzzy_skin_noise_type".split(' ')) put(k, Also(Draw.Fuzzy, 0f, choice = 1))
        for (k in "nozzle_temperature_initial_layer nozzle_temperature_range_low nozzle_temperature_range_high idle_temperature".split(' ')) put(k, Also(Draw.HeatNozzle))
        for (k in "cool_plate_temp textured_cool_plate_temp eng_plate_temp textured_plate_temp supertack_plate_temp epoxy_resin_plate_temp epoxy_resin_plate_temp_initial_layer cool_plate_temp_initial_layer textured_cool_plate_temp_initial_layer eng_plate_temp_initial_layer hot_plate_temp_initial_layer textured_plate_temp_initial_layer supertack_plate_temp_initial_layer".split(' ')) put(k, Also(Draw.HeatBed))
        for (k in "fan_min_speed overhang_fan_speed internal_bridge_fan_speed support_material_interface_fan_speed ironing_fan_speed additional_cooling_fan_speed".split(' ')) put(k, Also(Draw.Fan))
        for (k in "filament_retraction_minimum_travel filament_retraction_speed filament_deretraction_speed filament_z_hop filament_z_hop_types filament_wipe filament_wipe_distance filament_retract_before_wipe".split(' ')) put(k, Also(Draw.Pullback, 0.8f))
        for (k in "pressure_advance enable_pressure_advance".split(' ')) put(k, Also(Draw.Flow, 1f))
        for (k in "spiral_mode_smooth".split(' ')) put(k, Also(Draw.Vase, 0f, choice = 1))
        for (k in "prime_tower_width prime_tower_brim_width prime_volume wipe_tower_wall_type".split(' ')) put(k, Also(Draw.Tower, 0f, choice = 1))
        for (k in "graded_infill_depth graded_infill_inside".split(' ')) put(k, Also(Draw.Lighter, 0f, choice = 1))
        for (k in "tall_slowdown_start_height tall_slowdown_end_height".split(' ')) put(k, Also(Draw.Tall, 0f, choice = 1))
        for (k in "tall_slowdown_start_ratio tall_slowdown_end_ratio tall_slowdown_speed tall_slowdown_acceleration".split(' ')) put(k, Also(Draw.Tall, 0f, choice = 2))
        for (k in "seam_gap staggered_inner_seams seam_slope_type wipe_on_loops".split(' ')) put(k, Also(Draw.Seam, 0f, choice = 0))
    }
}

/** Set together with the first one, and put back with it: see HOLDS in middle.rs. */
val HOLDS: Map<String, Pair<String, String>> = mapOf("top_shell_layers" to ("top_shell_thickness" to "0"), "bottom_shell_layers" to ("bottom_shell_thickness" to "0"))

/** The temperature of the plate that is on the printer: the engine's word for the plate, its setting. */
val PLATE_HEAT: Map<String, String> = mapOf("High Temp Plate" to "hot_plate_temp", "Textured PEI Plate" to "textured_plate_temp", "Cool Plate" to "cool_plate_temp", "Textured Cool Plate" to "textured_cool_plate_temp", "Engineering Plate" to "eng_plate_temp", "Supertack Plate" to "supertack_plate_temp", "Epoxy Resin Plate" to "epoxy_resin_plate_temp")
