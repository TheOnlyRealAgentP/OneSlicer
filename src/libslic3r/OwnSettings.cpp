#include "OwnSettings.hpp"

#include "Config.hpp"
#include "GCode/FilamentOverrides.hpp"
#include "PrintConfig.hpp"
#include "../toolpaths/include/toolpaths.h"

#include <algorithm>
#include <boost/algorithm/string/predicate.hpp>
#include <boost/regex.hpp>
#include <string>
#include <tuple>

// Marks a string for the translation, which takes place where it is shown.
#define L(s) (s)

namespace Slic3r {

template<> const t_config_enum_values& ConfigOptionEnum<TallSlowdownMode>::get_enum_values()
{
    static const t_config_enum_values values { { "off", int(TallSlowdownMode::Off) }, { "height", int(TallSlowdownMode::Height) }, { "thin", int(TallSlowdownMode::Thin) } };
    return values;
}
template<> const t_config_enum_names& ConfigOptionEnum<TallSlowdownMode>::get_enum_names()
{
    static const t_config_enum_names names { "off", "height", "thin" };
    return names;
}

template<> const t_config_enum_values& ConfigOptionEnum<GradedInfillMode>::get_enum_values()
{
    static const t_config_enum_values values { { "off", int(GradedInfillMode::Off) }, { "walls_and_top", int(GradedInfillMode::WallsAndTop) }, { "top", int(GradedInfillMode::Top) } };
    return values;
}
template<> const t_config_enum_names& ConfigOptionEnum<GradedInfillMode>::get_enum_names()
{
    static const t_config_enum_names names { "off", "walls_and_top", "top" };
    return names;
}

template<> const t_config_enum_values& ConfigOptionEnum<SupportKind>::get_enum_values()
{
    static const t_config_enum_values values { { "object", int(SupportKind::Object) }, { "normal", int(SupportKind::Normal) }, { "tree", int(SupportKind::Tree) } };
    return values;
}
template<> const t_config_enum_names& ConfigOptionEnum<SupportKind>::get_enum_names()
{
    static const t_config_enum_names names { "object", "normal", "tree" };
    return names;
}

bool is_graded_infill_pattern(InfillPattern pattern)
{
    return pattern == ipGrid || pattern == ipTriangles || pattern == ipCubic || pattern == ipRectilinear || pattern == ipAlignedRectilinear;
}

void PrintConfigDef::init_own_params()
{
    ConfigOptionDef *def;

    // Straight patterns that are lighter further inside.  The defaults are ours: 8 mm is a bit more than the distance of the
    // lines of a grid with 15 %, so that each wall has at least one of them beside it; 5 % is what Adaptive density has.
    def             = this->add("graded_infill", coEnum);
    def->label      = L("Lighter inside");
    def->category   = L("Strength");
    def->tooltip    = L("Infill is needed most near the walls, which carry the load, and under the top, which rests on it. Further inside, "
                        "every second line ends, and further in again every second of the rest: each step halves the density. "
                        "A line only ends at one that goes on.\n"
                        "Near the walls and top: the sparse infill density is used near both, less further inside.\n"
                        "Only under the top: the infill is light everywhere else.\n"
                        "Works with Rectilinear, Aligned Rectilinear, Grid, Triangles and Cubic. Gyroid and TPMS have Adaptive density for "
                        "this, and Adaptive Cubic is a pattern of its own.");
    def->enum_keys_map = &ConfigOptionEnum<GradedInfillMode>::get_enum_values();
    def->enum_values   = { "off", "walls_and_top", "top" };
    def->enum_labels   = { L("Off"), L("Near the walls and top"), L("Only under the top") };
    def->mode          = comSimple;
    def->set_default_value(new ConfigOptionEnum<GradedInfillMode>(GradedInfillMode::Off));

    def             = this->add("graded_infill_depth", coFloat);
    def->label      = L("Lightest from");
    def->category   = L("Strength");
    def->tooltip    = L("How far from the inside of the walls, and below the closed layers on top, the lightest infill begins. The steps lie "
                        "evenly before that.");
    def->sidetext   = L("mm");
    def->min        = 0.5;
    def->max        = 200;
    def->mode       = comAdvanced;
    def->set_default_value(new ConfigOptionFloat(8));

    def             = this->add("graded_infill_inside", coPercent);
    def->label      = L("Lightest density");
    def->category   = L("Strength");
    // xgettext:no-c-format, no-boost-format
    def->tooltip    = L("The density inside is halved as often as it stays at or above this: 40 % with 5 % here goes over 20 % and 10 % to 5 %, "
                        "15 % only to 7.5 %.");
    def->sidetext   = "%";
    def->min        = 1;
    def->max        = 100;
    def->mode       = comAdvanced;
    def->set_default_value(new ConfigOptionPercent(5));

    def           = this->add("ironing_min_area", coFloat);
    def->label    = L("Smallest area");
    def->category = L("Quality");
    def->tooltip  = L("Surfaces smaller than this are not ironed: on small ones the nozzle stays too long in one place and leaves marks. "
                      "10 mm × 10 mm are 100 mm². What is painted for ironing is always ironed. 0 irons everything.");
    def->sidetext = L(u8"mm²");
    def->min      = 0;
    def->max      = 1000000;
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionFloat(0));

    def           = this->add("ironing_every_layers", coInt);
    def->label    = L("Only every ... layers");
    def->category = L("Quality");
    def->tooltip  = L("For All solid layers: irons only every so many layers. In between, only real top surfaces are ironed. 1 irons each layer.");
    def->sidetext = L("layers");
    def->min      = 1;
    def->max      = 1000;
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionInt(1));

    // Tall prints slower toward the top.  Where the values come from: Bambu Lab's own presets for its large printer with a
    // moving bed ("0.20mm Standard @BBL A2L" and others, enable_height_slowdown) let the acceleration fall from its normal
    // 6000 mm/s2 at 64 mm to 1000 at 225 mm, 17 %, and leave the speeds as they are.  The two heights and what is left of the
    // acceleration are taken from there.  Speed to 70 % and thinness from 5 to 12 are our own estimates: no source, no test
    // print yet.
    def           = this->add("tall_slowdown", coEnum);
    def->label    = L("Slow down tall prints");
    def->category = L("Speed");
    def->tooltip  = L("Tall, thin parts swing while they are printed, and the walls near the top get uneven. This lowers speed "
                      "and acceleration toward the top.\n"
                      "From a height: between two heights that you set.\n"
                      "Thin parts: where the part is tall for how thick it is. A pencil gets slower early, a wide box never does.\n"
                      "On printers whose bed moves back and forth, the part that needs it most slows down everything on that layer. "
                      "Never faster than without it, and never below the filament's lowest speed.");
    def->enum_keys_map = &ConfigOptionEnum<TallSlowdownMode>::get_enum_values();
    def->enum_values   = { "off", "height", "thin" };
    def->enum_labels   = { L("Off"), L("From a height"), L("Thin parts") };
    def->mode          = comSimple;
    def->set_default_value(new ConfigOptionEnum<TallSlowdownMode>(TallSlowdownMode::Off));

    def           = this->add("tall_slowdown_start_height", coFloat);
    def->label    = L("Slower from");
    def->category = L("Speed");
    def->tooltip  = L("Height above the plate from which the print gets slower.");
    def->sidetext = L("mm");
    def->min      = 0;
    def->max      = 5000;
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionFloat(65));

    def           = this->add("tall_slowdown_end_height", coFloat);
    def->label    = L("Slowest at");
    def->category = L("Speed");
    def->tooltip  = L("Height above the plate from which speed and acceleration stay at their lowest. In between they fall evenly.");
    def->sidetext = L("mm");
    def->min      = 0;
    def->max      = 5000;
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionFloat(225));

    def           = this->add("tall_slowdown_start_ratio", coFloat);
    def->label    = L("Slower from thinness");
    def->category = L("Speed");
    def->tooltip  = L("Height divided by thickness from which the print gets slower: 5 is a column 10 mm thick at a height of 50 mm. "
                      "For parts that are not equally thick everywhere, each place counts by how much it bends. A thin neck near "
                      "the plate counts most.");
    def->min      = 0;
    def->max      = 1000;
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionFloat(5));

    def           = this->add("tall_slowdown_end_ratio", coFloat);
    def->label    = L("Slowest at thinness");
    def->category = L("Speed");
    def->tooltip  = L("Height divided by thickness from which speed and acceleration stay at their lowest: 12 is a column 10 mm "
                      "thick at a height of 120 mm. In between they fall evenly.");
    def->min      = 0;
    def->max      = 1000;
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionFloat(12));

    def           = this->add("tall_slowdown_speed", coPercent);
    def->label    = L("Speed left");
    def->category = L("Speed");
    def->tooltip  = L("How much of each speed is left at the slowest. Bridges and ironing keep their speed: they are slow already.");
    def->sidetext = "%";
    def->min      = 10;
    def->max      = 100;
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionPercent(70));

    def           = this->add("tall_slowdown_acceleration", coPercent);
    def->label    = L("Acceleration left");
    def->category = L("Speed");
    def->tooltip  = L("How much of each acceleration is left at the slowest. This does more against swinging than the speed. It has no "
                      "effect where the normal acceleration is 0, because then the printer decides.");
    def->sidetext = "%";
    def->min      = 5;
    def->max      = 100;
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionPercent(20));

    // Speeds and accelerations of the print settings that a filament may set itself (GCode/FilamentOverrides).
    for (const std::string &key : FilamentOverrides::keys()) {
        const ConfigOptionDef &print = options.at(key);
        def = this->add_nullable(FilamentOverrides::prefix + key, print.type);
        def->label      = print.label;
        def->full_label = print.full_label;
        def->category   = L("Speed");
        def->tooltip    = L("A value of this material's own. While it is off, the print settings decide. "
                            "A value that was set for a single object or part counts more than this one.");
        def->sidetext   = print.sidetext;
        def->ratio_over = print.ratio_over;
        def->min        = print.type == coFloats && boost::ends_with(key, "_speed") ? 1 : 0;
        def->max        = print.max;
        def->mode       = comAdvanced;
        if (print.type == coFloats)
            def->set_default_value(new ConfigOptionFloatsNullable{ ConfigOptionFloatsNullable::nil_value() });
        else
            def->set_default_value(new ConfigOptionFloatsOrPercentsNullable{ ConfigOptionFloatsOrPercentsNullable::nil_value() });
    }

    def = this->add_nullable("filament_print_wall_loops", coInts);
    def->label    = L("Wall loops");
    def->category = L("Strength");
    def->tooltip  = L("The number of walls of everything whose outer wall is printed with this material. While it is off, the print settings decide. "
                      "A number that was set for a single object or part counts more than this one. Areas painted with another color keep the number of the part they are on.");
    def->min      = 0;
    def->max      = 1000;
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionIntsNullable{ ConfigOptionIntsNullable::nil_value() });

    def = this->add("support_thin_tips", coBool);
    def->label    = L("Thin tips");
    def->category = L("Support");
    def->tooltip  = L("Tree supports end in a thin cone where they touch the part, as the supports of resin printers do, instead of a wide top with a solid layer. "
                      "They come off easily and leave only dots, but the underside of the part gets less even. The tips never reach into the part.");
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionBool(false));

    def = this->add("support_thin_tip_diameter", coFloat);
    def->label    = L("Tip diameter");
    def->category = L("Support");
    def->tooltip  = L("How thick the cone is where it touches the part. Less than the line width of the supports cannot be printed, so that is the least.");
    def->sidetext = L("mm");
    def->min      = 0.4;
    def->max      = 3;
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionFloat(0.8));

    def = this->add("support_thin_tip_length", coFloat);
    def->label    = L("Tip length");
    def->category = L("Support");
    def->tooltip  = L("Over this height the cone grows to the diameter of the branch. Longer tips are easier to break off, but bend more while they are printed.");
    def->sidetext = L("mm");
    def->min      = 0.5;
    def->max      = 20;
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionFloat(3));

    def = this->add("support_kind", coEnum);
    def->label    = L("Kind of support here");
    def->category = L("Support");
    def->tooltip  = L("Which kind of support holds this part or the area of this modifier, for example normal supports under a flat area and trees everywhere else. "
                      "Supports have to be on for the object. An object with both kinds gets hybrid trees, also where it had organic, slim or strong ones.");
    def->enum_keys_map = &ConfigOptionEnum<SupportKind>::get_enum_values();
    def->enum_values   = { "object", "normal", "tree" };
    def->enum_labels   = { L("As the whole object"), L("Normal"), L("Tree") };
    def->mode          = comAdvanced;
    def->set_default_value(new ConfigOptionEnum<SupportKind>(SupportKind::Object));

    def = this->add("overhang_arcs", coBool);
    def->label    = L("Arc overhangs (trial)");
    def->category = L("Quality");
    def->tooltip  = L("A trial, not yet tried on a real printer. Flat undersides that hang in the air at one side are printed without supports: in arcs that grow out of the edge, "
                      "each one lying against the one before. The walls of such a layer are printed after the arcs. It takes long, needs strong cooling and leaves a rough underside; "
                      "large ones curl up. Bridges with two ends stay as they are. Has no effect while supports are on.");
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionBool(false));

    def = this->add("overhang_arc_speed", coFloat);
    def->label    = L("Arc speed");
    def->category = L("Speed");
    def->tooltip  = L("Speed of the arcs. Each one has to be firm before the next one lies against it, so slow is right here.");
    def->sidetext = L("mm/s");
    def->min      = 1;
    def->max      = 100;
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionFloat(5));

    def = this->add("overhang_arc_radius", coFloat);
    def->label    = L("Largest arc");
    def->category = L("Quality");
    def->tooltip  = L("The largest radius of an arc. Beyond it, new arcs start at the rim of what is printed. Long arcs sag more, short ones leave more seams.");
    def->sidetext = L("mm");
    def->min      = 2;
    def->max      = 200;
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionFloat(25));

    def = this->add("purge_inside", coBool);
    def->label    = L("No tower: old color goes inside");
    def->category = L("Multimaterial");
    def->tooltip  = L("After a change of filament the old color is still in the nozzle. Instead of a prime tower it goes into infill and supports, where nobody sees it, before a visible line begins. "
                      "Infill is printed before the walls then. What finds no room goes to the printer's own purge, and you are told how much and where. "
                      "Has no effect with a prime tower, and on printers that decide by themselves how much they purge.");
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionBool(false));

    def = this->add("purge_inside_density", coPercent);
    def->label    = L("Densest infill for it");
    def->category = L("Multimaterial");
    def->tooltip  = L("On layers where the old color does not fit into the infill, more lines are printed across it: as many as it takes, and no denser than this. "
                      "Set it to 0% to keep the infill as it is. Printers that purge as much as they are told throw the rest away instead.");
    def->sidetext = "%";
    def->min      = 0;
    def->max      = 95;
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionPercent(60));

    def = this->add("purge_by_file", coBool);
    def->label    = L("The print file decides how much is purged");
    def->category = L("Multimaterial");
    def->tooltip  = L("Needs firmware 1.1.4.8 or later. The whole change of filament is written into the print file: cutting, pulling out, loading and purging, as Creality Print does it. "
                      "The printer then throws away what the table of the color changes says, or only the rest when the old color goes inside. "
                      "Nobody has tried this on a printer with our files yet: stay beside it for the first print.");
    def->mode     = comAdvanced;
    def->set_default_value(new ConfigOptionBool(false));

    def = this->add("overhang_fan_steps", coBools);
    def->label   = L("Fan by steepness of the overhang");
    def->tooltip = L("The steeper a wall overhangs, the more the fan blows, in four steps. Bridges and walls in the air get the fan speed for overhangs and bridges, "
                     "and the steps are only used while that is faster than the fan of the layer. The threshold for overhang cooling is not used then.");
    def->mode    = comAdvanced;
    def->set_default_value(new ConfigOptionBools { false });

    for (const auto &[key, label, tooltip, speed] : {
            std::tuple("overhang_fan_speed_25",  L("10 to 25%"), L("Fan speed while 10 to 25% of the line has nothing below it. The fan never gets slower than it is for the layer."), 40),
            std::tuple("overhang_fan_speed_50",  L("25 to 50%"), L("Fan speed while 25 to 50% of the line has nothing below it. The fan never gets slower than it is for the layer."), 60),
            std::tuple("overhang_fan_speed_75",  L("50 to 75%"), L("Fan speed while 50 to 75% of the line has nothing below it. The fan never gets slower than it is for the layer."), 80),
            std::tuple("overhang_fan_speed_100", L("75 to 95%"), L("Fan speed while 75 to 95% of the line has nothing below it. The fan never gets slower than it is for the layer."), 100) }) {
        def = this->add(key, coInts);
        def->label    = label;
        def->tooltip  = tooltip;
        def->sidetext = "%";
        def->min      = 0;
        def->max      = 100;
        def->mode     = comAdvanced;
        def->set_default_value(new ConfigOptionInts { speed });
    }
}

bool own_setting_unused(const DynamicPrintConfig &config, const std::string &key)
{
    for (const char *feature : { "tall_slowdown", "graded_infill" })
        if (boost::starts_with(key, feature))
            return config.option(feature) == nullptr || config.opt_serialize(feature) == "off";
    if (key == "ironing_min_area" || key == "ironing_every_layers")
        return *config.option(key) == *print_config_def.get(key)->default_value;
    if (boost::starts_with(key, "support_thin_tip"))
        return ! config.opt_bool("support_thin_tips");
    if (boost::starts_with(key, "purge_inside"))
        return ! config.opt_bool("purge_inside");
    if (key == "purge_by_file")
        return ! config.opt_bool(key);
    if (boost::starts_with(key, "overhang_arc"))
        return ! config.opt_bool("overhang_arcs");
    if (key == "support_kind")
        return config.opt_enum<SupportKind>(key) == SupportKind::Object;
    if (key == "overhang_fan_steps" || boost::starts_with(key, "overhang_fan_speed_")) {
        const auto *steps = config.option<ConfigOptionBools>("overhang_fan_steps");
        return steps == nullptr || std::none_of(steps->values.begin(), steps->values.end(), [](unsigned char on) { return on != 0; });
    }
    return false;
}

// the line of the start G-code that loads the first filament: T[initial_extruder], T[initial_no_support_extruder], ...
static size_t first_change(const std::string &start)
{
    const size_t at = start.find("\nT[initial");
    return at == std::string::npos ? at : at + 1;
}

bool purge_by_file_known(const DynamicPrintConfig &config)
{
    return config.has("printer_model") && change_by_file(config.opt_string("printer_model").c_str(), false) != nullptr &&
           config.has("machine_start_gcode") && first_change(config.opt_string("machine_start_gcode")) != std::string::npos;
}

// Some printers' presets contradict themselves, so that nothing at all can be sliced with them: the filament is counted anew in each move, and the
// counter is never set back (Anycubic Kobra Max, Kobra Plus and Vyper, Raise3D Pro3 Plus, Wanhao D12-300), or the other way round (Dremel 3D40,
// 3D45). Print::validate refuses both. What is missing is added, what must not be there is left out; all other presets stay as they are.
static void set_back_the_filament(DynamicPrintConfig &config)
{
    for (const char *key : { "use_relative_e_distances", "gcode_flavor", "before_layer_change_gcode", "layer_change_gcode", "printer_model" })
        if (! config.has(key))
            return;
    const GCodeFlavor flavor = config.opt_enum<GCodeFlavor>("gcode_flavor");
    if ((flavor != gcfMarlinLegacy && flavor != gcfMarlinFirmware) || boost::starts_with(config.opt_string("printer_model"), "Bambu Lab"))
        return;
    std::string *texts[] = { &config.option<ConfigOptionString>("before_layer_change_gcode")->value, &config.option<ConfigOptionString>("layer_change_gcode")->value };
    static const boost::regex reset("^[ \\t]*[gG]92[ \\t]*[eE](0(\\.0*)?|\\.0+)[ \\t]*(;.*)?$"); // as Print::validate looks for it
    const bool there = boost::regex_search(*texts[0], reset) || boost::regex_search(*texts[1], reset);
    if (config.opt_bool("use_relative_e_distances")) {
        if (! there)
            *texts[0] += (texts[0]->empty() || texts[0]->back() == '\n') ? "G92 E0\n" : "\nG92 E0\n";
    } else if (there)
        for (std::string *text : texts)
            *text = boost::regex_replace(*text, reset, "");
}

void own_settings_resolve(DynamicPrintConfig &config)
{
    set_back_the_filament(config);
    if (! config.has("purge_by_file") || ! config.opt_bool("purge_by_file") || ! purge_by_file_known(config))
        return;
    const char  *printer = config.opt_string("printer_model").c_str();
    std::string &start   = config.option<ConfigOptionString>("machine_start_gcode")->value;
    if (start.find("M8200 P") != std::string::npos) // done before, or the person wrote it
        return;
    const size_t at      = first_change(start);
    start.replace(at, std::min(start.find('\n', at), start.size() - 1) + 1 - at, change_by_file(printer, true));
    config.option<ConfigOptionString>("change_filament_gcode")->value = change_by_file(printer, false);
}

} // namespace Slic3r
