#pragma once

// Settings that OrcaSlicer does not have. What they are called, what they mean and to which config they belong stands here and in
// OwnSettings.cpp, so that PrintConfig.hpp, PrintConfig.cpp and Preset.cpp need one line each for all of them.

#include <string>

namespace Slic3r {

class DynamicPrintConfig;
enum InfillPattern : int;

// Infill of straight lines, dense only near the walls and under the top.
enum class GradedInfillMode {
    Off,
    WallsAndTop,
    Top,
};
bool is_graded_infill_pattern(InfillPattern pattern);

// Tall prints get slower toward the top: from a height on, or where the object is thin for its height.
enum class TallSlowdownMode {
    Off,
    Height,
    Thin,
};

// What a part or a modifier asks for, against the kind of support its object has
enum class SupportKind {
    Object, Normal, Tree
};

// Is this one of our settings whose feature is off? Then it is left out of the print file, which stays as it is without us.
bool own_setting_unused(const DynamicPrintConfig &config, const std::string &key);

// Print::apply: what our settings change in others before they are used. purge_by_file: the printer's own change of filament is written out.
void own_settings_resolve(DynamicPrintConfig &config);
// Is there such a change for the printer of this config?
bool purge_by_file_known(const DynamicPrintConfig &config);

} // namespace Slic3r

// PrintConfig.hpp: the lists of words of our choices
#define OWN_ENUMS(DECLARE) \
    DECLARE(TallSlowdownMode) \
    DECLARE(GradedInfillMode) \
    DECLARE(SupportKind)

// Preset.cpp: which settings a preset keeps
#define OWN_PRINT_OPTIONS \
    "graded_infill", "graded_infill_depth", "graded_infill_inside", "ironing_min_area", "ironing_every_layers", \
    "tall_slowdown", "tall_slowdown_start_height", "tall_slowdown_end_height", "tall_slowdown_start_ratio", "tall_slowdown_end_ratio", \
    "tall_slowdown_speed", "tall_slowdown_acceleration", \
    "support_thin_tips", "support_thin_tip_diameter", "support_thin_tip_length", "support_kind", \
    "overhang_arcs", "overhang_arc_speed", "overhang_arc_radius", \
    "purge_inside", "purge_inside_density",
#define OWN_PRINTER_OPTIONS \
    "purge_by_file",
// what a filament sets instead of the print settings (GCode/FilamentOverrides); PrintConfig.cpp: these have a value for each kind of nozzle
#define OWN_FILAMENT_VARIANT_OPTIONS \
    "filament_print_outer_wall_speed", "filament_print_inner_wall_speed", "filament_print_sparse_infill_speed", \
    "filament_print_internal_solid_infill_speed", "filament_print_top_surface_speed", "filament_print_gap_infill_speed", \
    "filament_print_bridge_speed", "filament_print_overhang_1_4_speed", "filament_print_overhang_2_4_speed", \
    "filament_print_overhang_3_4_speed", "filament_print_overhang_4_4_speed", "filament_print_support_speed", \
    "filament_print_support_interface_speed", "filament_print_initial_layer_speed", "filament_print_initial_layer_infill_speed", \
    "filament_print_default_acceleration", "filament_print_outer_wall_acceleration", "filament_print_inner_wall_acceleration", \
    "filament_print_top_surface_acceleration", "filament_print_initial_layer_acceleration",
#define OWN_FILAMENT_OPTIONS \
    OWN_FILAMENT_VARIANT_OPTIONS "filament_print_wall_loops", \
    "overhang_fan_steps", "overhang_fan_speed_25", "overhang_fan_speed_50", "overhang_fan_speed_75", "overhang_fan_speed_100",

// PrintConfig.hpp: members of PrintObjectConfig, PrintRegionConfig and GCodeConfig
#define OWN_OBJECT_CONFIG \
    ((ConfigOptionEnum<TallSlowdownMode>, tall_slowdown)) \
    ((ConfigOptionFloat,               tall_slowdown_start_height)) \
    ((ConfigOptionFloat,               tall_slowdown_end_height)) \
    ((ConfigOptionFloat,               tall_slowdown_start_ratio)) \
    ((ConfigOptionFloat,               tall_slowdown_end_ratio)) \
    ((ConfigOptionPercent,             tall_slowdown_speed)) \
    ((ConfigOptionPercent,             tall_slowdown_acceleration)) \
    ((ConfigOptionBool,  support_thin_tips)) \
    ((ConfigOptionFloat, support_thin_tip_diameter)) \
    ((ConfigOptionFloat, support_thin_tip_length))
#define OWN_REGION_CONFIG \
    ((ConfigOptionFloat,                ironing_min_area)) \
    ((ConfigOptionInt,                  ironing_every_layers)) \
    ((ConfigOptionEnum<GradedInfillMode>, graded_infill)) \
    ((ConfigOptionFloat,                graded_infill_depth)) \
    ((ConfigOptionPercent,              graded_infill_inside)) \
    ((ConfigOptionIntsNullable, filament_print_wall_loops)) \
    ((ConfigOptionEnum<SupportKind>, support_kind)) \
    ((ConfigOptionBool,  overhang_arcs)) \
    ((ConfigOptionFloat, overhang_arc_speed)) \
    ((ConfigOptionFloat, overhang_arc_radius))
#define OWN_GCODE_CONFIG \
    ((ConfigOptionFloatsNullable, filament_print_outer_wall_speed)) \
    ((ConfigOptionFloatsNullable, filament_print_inner_wall_speed)) \
    ((ConfigOptionFloatsNullable, filament_print_sparse_infill_speed)) \
    ((ConfigOptionFloatsNullable, filament_print_internal_solid_infill_speed)) \
    ((ConfigOptionFloatsNullable, filament_print_top_surface_speed)) \
    ((ConfigOptionFloatsNullable, filament_print_gap_infill_speed)) \
    ((ConfigOptionFloatsNullable, filament_print_bridge_speed)) \
    ((ConfigOptionFloatsOrPercentsNullable, filament_print_overhang_1_4_speed)) \
    ((ConfigOptionFloatsOrPercentsNullable, filament_print_overhang_2_4_speed)) \
    ((ConfigOptionFloatsOrPercentsNullable, filament_print_overhang_3_4_speed)) \
    ((ConfigOptionFloatsOrPercentsNullable, filament_print_overhang_4_4_speed)) \
    ((ConfigOptionFloatsNullable, filament_print_support_speed)) \
    ((ConfigOptionFloatsNullable, filament_print_support_interface_speed)) \
    ((ConfigOptionFloatsNullable, filament_print_initial_layer_speed)) \
    ((ConfigOptionFloatsNullable, filament_print_initial_layer_infill_speed)) \
    ((ConfigOptionFloatsNullable, filament_print_default_acceleration)) \
    ((ConfigOptionFloatsNullable, filament_print_outer_wall_acceleration)) \
    ((ConfigOptionFloatsNullable, filament_print_inner_wall_acceleration)) \
    ((ConfigOptionFloatsNullable, filament_print_top_surface_acceleration)) \
    ((ConfigOptionFloatsNullable, filament_print_initial_layer_acceleration)) \
    ((ConfigOptionBool,  purge_inside)) \
    ((ConfigOptionPercent, purge_inside_density)) \
    ((ConfigOptionBool,  purge_by_file)) \
    ((ConfigOptionBools, overhang_fan_steps)) \
    ((ConfigOptionInts,  overhang_fan_speed_25)) \
    ((ConfigOptionInts,  overhang_fan_speed_50)) \
    ((ConfigOptionInts,  overhang_fan_speed_75)) \
    ((ConfigOptionInts,  overhang_fan_speed_100))
