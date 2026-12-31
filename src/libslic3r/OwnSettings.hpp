#pragma once

// Settings that OrcaSlicer does not have. What they are called, what they mean and to which config they belong stands here and in
// OwnSettings.cpp, so that PrintConfig.hpp, PrintConfig.cpp and Preset.cpp need one line each for all of them.
// (Those of tall_slowdown, graded_infill, ironing_* and filament_print_* are still beside their neighbours in these files.)

#include <string>

namespace Slic3r {

class DynamicPrintConfig;

// What a part or a modifier asks for, against the kind of support its object has
enum class SupportKind {
    Object, Normal, Tree
};

// Is this one of our settings whose feature is off? Then it is left out of the print file, which stays as it is without us.
bool own_setting_unused(const DynamicPrintConfig &config, const std::string &key);

} // namespace Slic3r

// Preset.cpp: which settings a preset keeps
#define OWN_PRINT_OPTIONS \
    "support_thin_tips", "support_thin_tip_diameter", "support_thin_tip_length", "support_kind", \
    "overhang_arcs", "overhang_arc_speed", "overhang_arc_radius",
#define OWN_FILAMENT_OPTIONS \
    "overhang_fan_steps", "overhang_fan_speed_25", "overhang_fan_speed_50", "overhang_fan_speed_75", "overhang_fan_speed_100",

// PrintConfig.hpp: members of PrintObjectConfig, PrintRegionConfig and GCodeConfig
#define OWN_OBJECT_CONFIG \
    ((ConfigOptionBool,  support_thin_tips)) \
    ((ConfigOptionFloat, support_thin_tip_diameter)) \
    ((ConfigOptionFloat, support_thin_tip_length))
#define OWN_REGION_CONFIG \
    ((ConfigOptionEnum<SupportKind>, support_kind)) \
    ((ConfigOptionBool,  overhang_arcs)) \
    ((ConfigOptionFloat, overhang_arc_speed)) \
    ((ConfigOptionFloat, overhang_arc_radius))
#define OWN_GCODE_CONFIG \
    ((ConfigOptionBools, overhang_fan_steps)) \
    ((ConfigOptionInts,  overhang_fan_speed_25)) \
    ((ConfigOptionInts,  overhang_fan_speed_50)) \
    ((ConfigOptionInts,  overhang_fan_speed_75)) \
    ((ConfigOptionInts,  overhang_fan_speed_100))
