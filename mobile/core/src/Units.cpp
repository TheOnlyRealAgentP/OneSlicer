// The filament unit of the printer: AMS, CFS, MMU3 and the others (src/printers/src/units.rs has the table and the rules).
// Chosen once for each printer, and what belongs to it is set here: the presets, the number of filaments, the tower.
#include "Core.hpp"
#include "Host.hpp"

#include <algorithm>
#include <cmath>

#include "libslic3r/AppConfig.hpp"
#include "libslic3r/PresetBundle.hpp"
#include "slic3r/GUI/I18N.hpp"

using namespace Slic3r;

namespace orca {

static const char *SECTION = "filament_units";   // printer model -> "cfs*1"

static std::string model_now() { return Core::get().preset_bundle->printers.get_edited_preset().config.opt_string("printer_model"); }

// The choice that was made for this printer. What the preset itself says ("Prusa MK4S MMU3") counts more, unless the choice has the same preset.
static json chosen(const json &units, const std::string &model)
{
    Core &core = Core::get();
    const std::string kept = core.app_config->get(SECTION, model);
    const json has = units.value("has", json());
    if (!kept.empty()) {
        try {
            const std::string its = core.call("printers.unit_plan", {{"model", model}, {"with", kept}}).value("model", std::string());
            if (its.empty() || its == model) return kept;
        } catch (const std::exception &) {}   // written by a newer version
    }
    return has;
}

// What this printer can have, what it has, and what the connected printer of these presets has told. "current": the one that is chosen
static json state(const json &a)
{
    const std::string model = model_now();
    json args = {{"model", model}};
    if (a.contains("current")) args["current"] = a["current"];
    json out = Core::get().call("printers.units", args);
    if (!out.is_object() || out.contains("failed")) return out;
    out["model"]  = model;
    out["chosen"] = chosen(out, model);
    out["plan"]   = out["chosen"].is_string() ? Core::get().call("printers.unit_plan", {{"model", model}, {"with", out["chosen"]}}) : json();
    return out;
}

// The nozzle of the presets with the unit: the same, else the usual one
static std::pair<std::string, std::string> maker_and_nozzle(const std::string &model, const std::string &nozzle)
{
    for (const json &m : Core::get().call("printer.models", json::object()))
        if (m.at(1) == model) {
            const auto sizes = m.at(2).get<std::vector<std::string>>();
            for (const std::string &wanted : {nozzle, std::string("0.4")})
                if (std::find(sizes.begin(), sizes.end(), wanted) != sizes.end()) return {m.at(0), wanted};
            if (!sizes.empty()) return {m.at(0), sizes.front()};
        }
    throw CommandError(_u8L("The printer profiles could not be loaded."));
}

// {"with": "cfs*1"} ("none": nothing), "fill": as many filaments as slots
static json choose(const json &a)
{
    Core &core = Core::get();
    PresetBundle &b = *core.preset_bundle;
    const std::string with = a.at("with"), before = model_now();
    const json plan = core.call("printers.unit_plan", {{"model", before}, {"with", with}});
    if (plan.contains("failed")) return plan;
    if (plan["trouble"].is_string()) throw CommandError(plan["trouble"].get<std::string>());
    json out = {{"plan", plan}};
    const std::string model = plan.value("model", std::string());
    if (!model.empty() && model != before) {
        const std::string nozzle = b.printers.get_edited_preset().config.opt_string("printer_variant");
        const auto [maker, size] = maker_and_nozzle(model, nozzle);
        const json taken = core.call("printer.take", {{"maker", maker}, {"model", model}, {"nozzle", size}});
        if (taken.value("canceled", false)) return {{"canceled", true}};
        if (size != nozzle) out["nozzle"] = size;
    }
    core.app_config->set(SECTION, model_now(), with);
    core.app_config->save();
    for (const json &s : plan.value("settings", json::array())) {
        PresetCollection &presets = s["type"] == "printer" ? static_cast<PresetCollection &>(b.printers) : b.prints;
        const ConfigOption *now = presets.get_edited_preset().config.option(s["key"].get<std::string>());
        if (now && now->serialize() != s["value"].get<std::string>()) core.call("config.set", s);
    }
    // with a pause at every change nobody would be glad about a unit
    std::string change = b.printers.get_edited_preset().config.opt_string("change_filament_gcode");
    std::transform(change.begin(), change.end(), change.begin(), [](unsigned char l) { return char(std::toupper(l)); });
    out["pauses"] = plan.value("slots", 0) > 0 && change.find("T[") == std::string::npos && change.find("T{") == std::string::npos &&
                    (change.find("M600") != std::string::npos || change.find("PAUSE") != std::string::npos);
    const size_t slots = std::min<size_t>(plan.value("slots", 0), 16);
    if (a.value("fill", false))
        while (b.filament_presets.size() < slots) {
            const size_t had = b.filament_presets.size();
            core.call("filaments.add", json::object());
            if (b.filament_presets.size() == had) break;
        }
    out["presets"] = core.call("presets.state", json::object());
    return out;
}

static Commands reg({
    {"units.state", state},
    {"units.choose", choose},
});

} // namespace orca
