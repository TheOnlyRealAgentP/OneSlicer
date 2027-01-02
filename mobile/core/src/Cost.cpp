// What a print needs, for the page "What it costs" (lookkit/src/cost.rs works out the money): grams of every filament by what
// they are for, time, temperatures and the weight of each object. All of it as it was when the plate was sliced.
#include "Cost.hpp"

#include <boost/algorithm/string/trim.hpp>

#include "Core.hpp"
#include "Plater.hpp"
#include "Slicer.hpp"
#include "libslic3r/PrintConfig.hpp"

using namespace Slic3r;

namespace orca {

template<class T, class V> static V nth(const DynamicPrintConfig &c, const char *key, size_t i, V otherwise)
{
    const auto *o = c.option<T>(key);
    return o && !o->values.empty() ? V(i < o->values.size() ? o->values[i] : o->values.front()) : otherwise;
}

json cost_facts(const PlateSlice &ps, int plate, const DynamicPrintConfig *file)
{
    const GCodeProcessorResult &r = ps.result;
    const auto                 &st = r.print_statistics;
    const DynamicPrintConfig     none;
    const DynamicPrintConfig    &c = file ? *file : ps.print ? ps.print->full_print_config() : none;
    const auto &mode = st.modes[0];
    json out = {{"plate", plate}, {"time", mode.time}, {"layers", ps.layers}};

    // plate size: the box around the printable area
    if (const auto *area = c.option<ConfigOptionPoints>("printable_area"); area && !area->values.empty()) {
        const BoundingBoxf box(area->values);
        out["plate_size"] = {box.size().x(), box.size().y()};
    }
    const auto word = [&c](const char *key) { const auto *o = c.option<ConfigOptionString>(key); return o ? o->value : std::string(); };
    out["printer"] = {{"name", word("printer_settings_id")}, {"model", word("printer_model")},
                      {"time_cost", c.option<ConfigOptionFloat>("time_cost") ? c.opt_float("time_cost") : 0.}};
    const auto *bed = c.option<ConfigOptionEnum<BedType>>("curr_bed_type");
    const std::string bed_key = get_bed_temp_key(bed && bed->value != btCount ? bed->value : btPEI);

    json   filaments = json::array();
    double bed_temp = 0, chamber = 0;
    for (const auto &[i, volume] : st.total_volumes_per_extruder) {
        const double density = i < r.filament_densities.size() && r.filament_densities[i] > 0.f ? r.filament_densities[i] : 1.24;
        auto grams = [&, i = i](const std::map<size_t, double> &m) { const auto it = m.find(i); return it == m.end() ? 0. : it->second * density * 0.001; };
        const double all = volume * density * 0.001;
        if (!(all > 0.)) continue;
        // presets are known by their names; a print file from elsewhere may not have them
        json f = {{"slot", i + 1}, {"preset", nth<ConfigOptionStrings>(c, "filament_settings_id", i, std::string())},
                  {"brand", nth<ConfigOptionStrings>(c, "filament_vendor", i, std::string())}, {"type", nth<ConfigOptionStrings>(c, "filament_type", i, std::string())},
                  {"color", nth<ConfigOptionStrings>(c, "filament_colour", i, std::string())},
                  {"price", i < r.filament_costs.size() ? double(r.filament_costs[i]) : 0.},
                  {"grams", all}, {"supports", grams(st.support_volumes_per_extruder)}, {"purge", grams(st.flush_per_filament)}, {"tower", grams(st.wipe_tower_volumes_per_extruder)},
                  {"nozzle", nth<ConfigOptionInts>(c, "nozzle_temperature", i, 0)}};
        filaments.push_back(f);
        bed_temp = std::max(bed_temp, double(nth<ConfigOptionInts>(c, bed_key.c_str(), i, 0)));
        if (nth<ConfigOptionBools>(c, "activate_chamber_temp_control", i, false)) chamber = std::max(chamber, double(nth<ConfigOptionInts>(c, "chamber_temperature", i, 0)));
    }
    out["filaments"] = filaments;
    out["bed"] = bed_temp;
    out["chamber"] = chamber;
    auto role = [&](ExtrusionRole k) { const auto it = st.used_filaments_per_role.find(k); return it == st.used_filaments_per_role.end() ? 0. : it->second.second; };
    out["brim"] = role(erBrim);
    out["skirt"] = role(erSkirt);

    // every copy on the plate with its own weight and that of its supports, weighed by the engine while it wrote the file
    json objects = json::array();
    for (size_t i = 0; i < r.object_masses.size(); ++i) {
        const double part = r.object_masses[i].total().mass * 0.001, support = i < r.support_masses.size() ? r.support_masses[i].total().mass * 0.001 : 0.;
        if (part + support > 0.) objects.push_back({{"name", r.object_masses[i].name}, {"grams", part}, {"supports", support}});
    }
    out["objects"] = objects;
    return out;
}

static json facts(const json &a)
{
    const int   plate = a.value("plate", Plater::get().current_plate);
    const auto *file  = Plater::get().opened_file();   // before the lock, which it may want itself
    PlateSlice *ps    = Slicer::get().slice(plate);
    if (!ps || !ps->valid) return {{"plate", plate}, {"filaments", json::array()}};
    std::lock_guard<std::mutex> l(Slicer::get().result_mutex);
    return cost_facts(*ps, plate, file ? &file->config : nullptr);
}

static Commands reg({{"cost.facts", facts}});

} // namespace orca
