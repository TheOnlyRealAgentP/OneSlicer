// "Compare" (lookkit/src/compare.rs): what the person changed on the print preset, and taking one of the tries. The slicing itself is
// Slicer::compare: it touches nothing of this.
#include "Core.hpp"
#include "libslic3r/PresetBundle.hpp"

using namespace Slic3r;

namespace orca {

// {"preset": its name, "changed": {key: text}}
static json changed(const json &)
{
    PresetCollection         &prints = Core::get().preset_bundle->prints;
    const DynamicPrintConfig &now    = prints.get_edited_preset().config;
    json                      out    = json::object();
    for (const std::string &key : prints.current_dirty_options())
        if (const ConfigOption *o = now.option(key)) out[key] = o->type() == coString ? static_cast<const ConfigOptionString *>(o)->value : o->serialize();
    return {{"preset", prints.get_selected_preset().name}, {"changed", out}};
}

// {preset (none: the one that is set stays, with its changes), values {key: text}}: exactly what was compared
static json use(const json &a)
{
    Core             &core   = Core::get();
    const std::string preset = a.value("preset", std::string());
    if (!preset.empty()) {
        core.call("presets.discard", {{"type", "print"}});
        core.call("presets.select", {{"type", "print"}, {"name", preset}, {"force", true}});
    }
    const json values = a.value("values", json::object());
    for (const auto &[key, value] : values.items()) core.call("config.set", {{"type", "print"}, {"key", key}, {"value", value}});
    return core.call("presets.state", json::object());
}

static Commands reg({{"compare.changed", changed}, {"compare.use", use}});

} // namespace orca
