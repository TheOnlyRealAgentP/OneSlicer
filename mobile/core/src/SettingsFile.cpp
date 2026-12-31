// The settings of a print file as presets of one's own. The file was read in Rust (src/printers/src/settings.rs, in our words); here is what that
// would change in the presets that are set, and taking it over. Nothing of the file runs: programs and print code were left out there.
#include "Core.hpp"
#include "Settings.hpp"

#include "I18n.hpp"
#include "libslic3r/PresetBundle.hpp"
#include "libslic3r/PrintConfig.hpp"

using namespace Slic3r;

namespace orca {

// Sets what belongs to this sort of preset. "changes": [{key, label, now, new}], in the order of their names; "refused": values that mean nothing here
static json put_in(DynamicPrintConfig &config, const json &values, json &refused)
{
    json out = json::array();
    ConfigSubstitutionContext context(ForwardCompatibilitySubstitutionRule::Enable); // "Enable" also notes them
    for (const auto &[key, value] : values.items()) {
        const ConfigOption *now = value.is_string() ? config.option(key) : nullptr;
        if (now == nullptr) continue;
        const std::unique_ptr<ConfigOption> before(now->clone());
        const size_t known = context.substitutions.size();
        bool fine = true;
        try {
            config.set_deserialize(key, value.get<std::string>(), context);
        } catch (const std::exception &) { fine = false; }
        // a word this version does not know was replaced by a default: then rather as it was
        if (!fine || context.substitutions.size() > known) {
            config.set_key_value(key, before->clone());
            refused.push_back(key);
            continue;
        }
        ConfigOption *next = config.option(key);
        if (next->is_vector()) {
            // one column for each tool of the printer here, whatever the other one had
            auto *list = static_cast<ConfigOptionVectorBase *>(next);
            const size_t columns = static_cast<const ConfigOptionVectorBase *>(before.get())->size();
            if (list->size() == 0 || columns == 0) { config.set_key_value(key, before->clone()); continue; }
            if (list->size() != columns) list->resize(columns);
        }
        if (*next == *before) continue;
        const ConfigOptionDef *def = print_config_def.get(key);
        out.push_back({{"key", key}, {"label", def == nullptr ? key : translate(def->full_label.empty() ? def->label : def->full_label)}, {"now", before->serialize()}, {"new", next->serialize()}});
    }
    return out;
}

// {print, material: {key: text}, name, take: ["print", "filament"]}; without "take" only what would change
static json from_file(const json &a)
{
    Core &core = Core::get();
    json  out, refused = json::array();
    const json take = a.value("take", json::array());
    for (const auto &[sort, values] : {std::pair{"print", "print"}, std::pair{"filament", "material"}}) {
        PresetCollection  &presets = collection(preset_type(sort));
        DynamicPrintConfig config  = presets.get_edited_preset().config;
        json changes = put_in(config, a.value(values, json::object()), refused);
        out[sort] = {{"base", presets.get_selected_preset().label(false)}, {"changes", changes}};
        if (std::find(take.begin(), take.end(), sort) == take.end() || changes.empty()) continue;
        // a name nobody has yet
        const std::string wish = str_arg(a, "name");
        std::string       name = wish;
        for (int i = 2; presets.find_preset(name, false) != nullptr; ++i) name = wish + " (" + std::to_string(i) + ")";
        presets.get_edited_preset().config = config;
        presets.update_dirty();
        core.invalidate_full_config();
        core.call("presets.save", {{"type", sort}, {"name", name}});
        out[sort]["name"] = name;
    }
    out["refused"] = refused;
    if (!take.empty()) out["presets"] = presets_state();
    return out;
}

static Commands reg({{"settings.from_file", from_file}});

} // namespace orca
