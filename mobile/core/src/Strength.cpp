// The strengths and extras of Easy and Intermediate. What they are is lookkit/src/easy.rs; here is only what the engine has to do for them: say
// the values of the preset and the present ones, set several at once, and keep the choice with the project.
#include "Core.hpp"
#include "Plater.hpp"
#include "Settings.hpp"
#include "Strength.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/PresetBundle.hpp"
#include <set>

using namespace Slic3r;

namespace orca {

// "impact+water+quiet": the strength first
static std::string s_choice;
// Only the filament preset that is shown can carry changes. What the choice sets for the others that are loaded: preset -> key -> values. It is
// laid over the settings when a plate is sliced.
static std::map<std::string, std::map<std::string, std::string>> s_others;

static const char *TAG = "OneSlicerStrength", *TAG_OTHERS = "OneSlicerStrengthMaterials";

static json list(const ConfigOption *o)
{
    if (!o) return nullptr;
    if (!o->is_vector()) return o->serialize();
    json out = json::array();
    for (const std::string &t : static_cast<const ConfigOptionVectorBase *>(o)->vserialize()) out.push_back(t);
    return out;
}

// the preset without the changes of now; of one that came with a project the one it is made from
static const DynamicPrintConfig &saved(PresetCollection &c, const Preset &p)
{
    const Preset *parent = p.is_external || p.is_project_embedded ? c.get_preset_parent(p) : nullptr;
    return parent ? parent->config : p.config;
}
static const DynamicPrintConfig &saved(PresetCollection &c) { return saved(c, c.get_selected_preset()); }

// The filament that is shown now was another one before (a project was opened, another slot is looked at): what was kept for it goes into its preset,
// where it can be seen and changed.
static void settle()
{
    PresetCollection &f  = Core::get().preset_bundle->filaments;
    const auto        it = s_others.find(f.get_edited_preset().name);
    if (it == s_others.end()) return;
    const auto mine = std::move(it->second);
    s_others.erase(it);
    for (const auto &[key, text] : mine) {
        const ConfigOption *now = f.get_edited_preset().config.option(key), *was = f.get_selected_preset().config.option(key);
        if (now && was && *now == *was) Core::get().call("config.set", {{"type", "filament"}, {"key", key}, {"value", text}});
    }
}

static std::string text_of(const json &v)
{
    if (v.is_string()) return v.get<std::string>();
    std::string s;
    for (const json &e : v) s += (s.empty() ? "" : ",") + e.get<std::string>();
    return s;
}

// The parts of the plate that is shown, each with its own settings, and the settings of its pieces: fn(part, piece or -1, its settings).
template<class F> static void parts_here(F fn)
{
    Plater &p = Plater::get();
    if (p.current_plate < 0 || p.current_plate >= int(p.plates.size())) return;
    std::set<int> seen;
    for (const auto &[o, i] : p.plates[p.current_plate].instances) {
        if (o < 0 || o >= int(p.model().objects.size()) || !seen.insert(o).second) continue;
        ModelObject &mo = *p.model().objects[o];
        fn(mo, -1, mo.config);
        for (size_t v = 0; v < mo.volumes.size(); ++v) if (mo.volumes[v]->is_model_part()) fn(mo, int(v), mo.volumes[v]->config);
    }
}

// {"print": [keys], "filament": [keys]} -> {"print": {key: {"v", "p"}}, "filaments": [{"name", "shown", "type", "values": {key: {"v", "p"}}}], "own": how
// many parts have values of their own for these keys, "parts": those of this plate with them (own.rs), "on_plate", "choice", "part": the slot of their filament, "nozzle"}. A setting with a value for each nozzle is a list.
static json values(const json &a)
{
    settle();
    PresetBundle &b = *Core::get().preset_bundle;
    json print = json::object();
    std::set<std::string> keys;
    const DynamicPrintConfig &now = b.prints.get_edited_preset().config, &was = saved(b.prints);
    for (const std::string key : a.at("print"))
        if (const ConfigOption *o = now.option(key)) { print[key] = {{"v", list(o)}, {"p", list(was.option(key))}}; keys.insert(key); }
    json filaments = json::array();
    for (const std::string &name : b.filament_presets) {
        const bool    shown  = name == b.filaments.get_edited_preset().name;
        const Preset *preset = b.filaments.find_preset(name, false, true);
        if (!preset) continue;
        const DynamicPrintConfig &p = saved(b.filaments, shown ? b.filaments.get_selected_preset() : *preset), &v = shown ? b.filaments.get_edited_preset().config : preset->config;
        json values = json::object();
        for (const std::string key : a.at("filament")) {
            const ConfigOption *o = v.option(key);
            if (!o) continue;
            values[key] = {{"v", list(o)}, {"p", list(p.option(key))}};
            if (const auto it = s_others.find(name); !shown && it != s_others.end() && it->second.count(key)) {
                std::unique_ptr<ConfigOption> other(o->clone());
                other->deserialize(it->second.at(key));
                values[key]["v"] = list(other.get());
            }
        }
        const auto *type = p.option<ConfigOptionStrings>("filament_type");
        filaments.push_back({{"name", name}, {"shown", shown}, {"type", type && !type->values.empty() ? type->values.front() : std::string()}, {"values", values}});
    }
    int own = 0;
    for (const ModelObject *o : Plater::get().model().objects) {
        const auto has = [&](const ModelConfig &c) { const auto l = c.keys(); return std::any_of(l.begin(), l.end(), [&](const std::string &k) { return keys.count(k) > 0; }); };
        own += has(o->config) || std::any_of(o->volumes.begin(), o->volumes.end(), [&](const ModelVolume *v) { return v->is_model_part() && has(v->config); });
    }
    json parts = json::array();
    int  on_plate = 0;
    parts_here([&](ModelObject &o, int vol, const ModelConfigObject &c) {
        on_plate += vol < 0;
        json mine = json::object();
        for (const std::string &k : c.keys()) if (keys.count(k)) mine[k] = list(c.option(k));
        if (!mine.empty()) parts.push_back({{"id", o.id().id}, {"vol", vol}, {"name", o.name}, {"values", mine}});
    });
    // the filament of the parts (that of the first one) and the nozzle: how supports come off depends on both
    int part = 1;
    for (const ModelObject *o : Plater::get().model().objects) { if (o->config.has("extruder")) part = std::max(1, o->config.extruder()); break; }
    const auto *nozzle = b.printers.get_edited_preset().config.option<ConfigOptionFloats>("nozzle_diameter");
    return {{"print", print}, {"filaments", filaments}, {"own", own}, {"parts", parts}, {"on_plate", on_plate}, {"choice", s_choice}, {"part", part}, {"nozzle", nozzle && !nozzle->values.empty() ? nozzle->values.front() : 0.4}};
}

// What the parts of this plate have for themselves: "parts_drop": [keys] goes away, "parts" (as `values` told them) is there again. One step back for all
// of it, and nothing at all when it is so already.
static void of_parts(const json &a)
{
    Plater    &p    = Plater::get();
    bool       done = false;
    const auto step = [&] { if (!done) p.take_snapshot("Strength of the parts"); done = true; };
    if (a.contains("parts_drop"))
        parts_here([&](ModelObject &, int, ModelConfigObject &c) {
            for (const std::string k : a["parts_drop"]) if (c.has(k)) { step(); c.erase(k); }
        });
    if (a.contains("parts"))
        for (const json &part : a["parts"])
            for (ModelObject *o : p.model().objects) {
                if (o->id().id != part.at("id").get<size_t>()) continue;
                const int vol = part.value("vol", -1);
                if (vol >= int(o->volumes.size())) continue;
                ModelConfigObject &c = vol < 0 ? o->config : o->volumes[vol]->config;
                for (const auto &[key, value] : part.at("values").items()) {
                    const ConfigOption *known = Core::get().preset_bundle->prints.default_preset().config.option(key);
                    if (!known) continue;
                    std::unique_ptr<ConfigOption> to(known->clone());
                    if (!to->deserialize(text_of(value)) || (c.has(key) && *c.option(key) == *to)) continue;
                    step();
                    c.set_key_value(key, to.release());
                }
            }
    if (done) p.changed();
}

// {"print": {key: [values]}, "filaments": {preset: {key: [values]}}, "choice": text, "parts_drop", "parts"}
static json set(const json &a)
{
    settle();
    Core         &core = Core::get();
    PresetBundle &b    = *core.preset_bundle;
    const auto put = [&](const char *type, const json &values) {
        for (const auto &[key, value] : values.items()) core.call("config.set", {{"type", type}, {"key", key}, {"value", text_of(value)}});
    };
    if (a.contains("print")) put("print", a["print"]);
    bool others = false;
    if (a.contains("filaments"))
        for (const auto &[name, values] : a["filaments"].items()) {
            if (name == b.filaments.get_edited_preset().name) { put("filament", values); continue; }
            const Preset *preset = b.filaments.find_preset(name, false, true);
            if (!preset) continue;
            auto &mine = s_others[name];
            for (const auto &[key, value] : values.items()) {
                const ConfigOption *o = preset->config.option(key);
                if (!o) continue;
                std::unique_ptr<ConfigOption> other(o->clone());
                if (!other->deserialize(text_of(value))) throw CommandError("bad value of " + key);
                if (*other == *o) mine.erase(key); else mine[key] = text_of(value);
            }
            if (mine.empty()) s_others.erase(name);
            others = true;
        }
    of_parts(a);
    if (a.contains("choice")) s_choice = a["choice"].get<std::string>();
    if (others) Plater::get().changed();   // the present slice does not fit any more; the presets themselves know nothing of it
    return presets_state();
}

void strength_of_others(DynamicPrintConfig &full)
{
    PresetBundle &b = *Core::get().preset_bundle;
    // which filament an element stands for, where one can have several (a nozzle for each kind of flow)
    const auto *self = full.option<ConfigOptionInts>("filament_self_index");
    for (size_t slot = 0; slot < b.filament_presets.size(); ++slot) {
        const auto it = s_others.find(b.filament_presets[slot]);
        if (it == s_others.end()) continue;
        for (const auto &[key, text] : it->second) {
            auto *all = dynamic_cast<ConfigOptionVectorBase *>(full.option(key));
            if (!all) continue;
            std::unique_ptr<ConfigOption> mine(static_cast<ConfigOption *>(all)->clone());
            mine->deserialize(text);
            const size_t n = static_cast<ConfigOptionVectorBase *>(mine.get())->size();
            size_t nth = 0;
            for (size_t i = 0; i < all->size() && n > 0; ++i)
                if (self && self->values.size() == all->size() ? size_t(self->values[i]) == slot + 1 : i == slot) all->set_at(mine.get(), i, std::min(nth++, n - 1));
        }
    }
}

void strength_saved_as_preset() { s_choice.clear(); }

void strength_to_project(Model &model)
{
    if (s_choice.empty() || s_choice == "standard") {
        if (model.model_info) { model.model_info->metadata_items.erase(TAG); model.model_info->metadata_items.erase(TAG_OTHERS); }
        return;
    }
    if (!model.model_info) model.model_info = std::make_shared<ModelInfo>();
    model.model_info->metadata_items[TAG] = s_choice;
    if (s_others.empty()) model.model_info->metadata_items.erase(TAG_OTHERS);
    else model.model_info->metadata_items[TAG_OTHERS] = json(s_others).dump();
}

void strength_from_project(const Model &model)
{
    s_choice.clear();
    s_others.clear();
    if (!model.model_info) return;
    const auto &items = model.model_info->metadata_items;
    // words, numbers and pluses, nothing else: it is written into files again
    if (const auto it = items.find(TAG); it != items.end() && it->second.size() < 200 && it->second.find_first_not_of("abcdefghijklmnopqrstuvwxyz0123456789+") == std::string::npos) s_choice = it->second;
    // a file can say anything: only settings of a filament, and values they can have
    const auto it = items.find(TAG_OTHERS);
    const json others = it == items.end() ? json() : json::parse(it->second, nullptr, false);
    if (!others.is_object()) return;
    const DynamicPrintConfig &known = Core::get().preset_bundle->filaments.default_preset().config;
    for (const auto &[name, values] : others.items()) {
        if (!values.is_object()) continue;
        for (const auto &[key, value] : values.items()) {
            const ConfigOption *o = known.option(key);
            if (!o || !o->is_vector() || !value.is_string()) continue;
            try {
                std::unique_ptr<ConfigOption> test(o->clone());
                if (test->deserialize(value.get<std::string>())) s_others[name][key] = value;
            } catch (const std::exception &) {}
        }
    }
}

static Commands reg({{"strength.values", values}, {"strength.set", set}});

} // namespace orca
