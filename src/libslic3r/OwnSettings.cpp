#include "OwnSettings.hpp"

#include "Config.hpp"
#include "PrintConfig.hpp"

#include <algorithm>
#include <boost/algorithm/string/predicate.hpp>
#include <string>
#include <tuple>

// Marks a string for the translation, which takes place where it is shown.
#define L(s) (s)

namespace Slic3r {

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

void PrintConfigDef::init_own_params()
{
    ConfigOptionDef *def;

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
    if (boost::starts_with(key, "support_thin_tip"))
        return ! config.opt_bool("support_thin_tips");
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

} // namespace Slic3r
