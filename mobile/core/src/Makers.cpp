// What a maker made (src/makers through cadkit) goes onto the plate: one object with a part for each color, its own settings, and a pause where the color
// changes. What it is made of and how is decided in Rust.
#include <algorithm>
#include <cmath>
#include <memory>
#include <set>
#include <string>
#include <vector>

#include "cadkit.h"
#include "CadView.hpp"
#include "Core.hpp"
#include "Edit.hpp"
#include "Place.hpp"
#include "Plater.hpp"
#include "libslic3r/CustomGCode.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/PresetBundle.hpp"
#include "libslic3r/TriangleMesh.hpp"

using namespace Slic3r;

namespace orca {
namespace {

struct Rgb { int r{0}, g{0}, b{0}; };
Rgb rgb_of(const std::string &hex)
{
    const unsigned long v = hex.size() >= 7 ? std::strtoul(hex.substr(1, 6).c_str(), nullptr, 16) : 0x808080;
    return {int(v >> 16 & 255), int(v >> 8 & 255), int(v & 255)};
}
double apart(const Rgb &a, const Rgb &b) { return std::sqrt(double((a.r - b.r) * (a.r - b.r) + (a.g - b.g) * (a.g - b.g) + (a.b - b.b) * (a.b - b.b))); }

// The filament for each of these colors: one that is there and looks alike, each for one color only, else a new one.
std::vector<int> filaments_for(const std::vector<std::string> &wanted)
{
    Core &core = Core::get();
    auto  now  = [&] { const auto *c = core.full_config().option<ConfigOptionStrings>("filament_colour"); return c ? c->values : std::vector<std::string>(); };
    std::vector<int>         out;
    std::set<size_t>         taken;
    std::vector<std::string> have = now();
    for (const std::string &w : wanted) {
        size_t best = have.size();
        double far  = 90;
        for (size_t i = 0; i < have.size(); ++i)
            if (const double d = apart(rgb_of(w), rgb_of(have[i])); !taken.count(i) && d < far) { far = d; best = i; }
        if (best == have.size()) {
            core.call("filaments.add", json::object());
            have = now();
            if (have.size() <= best) { best = 0; }   // no room for another one: then it is printed with the first
            else core.call("presets.filament_color", {{"slot", best}, {"color", w}});
            have = now();
        }
        taken.insert(best);
        out.push_back(int(best) + 1);
    }
    return out;
}

// Where the layer ends that is the first one above `z`: a layer shows what is in the middle of it.
double layer_above(double z, double first, double each)
{
    double top = first, low = 0;
    while (each > 0.001 && (low + top) / 2 <= z + 1e-6) { low = top; top += each; }
    return top;
}

json put(const json &)
{
    const json done  = cad_view::ask({{"do", "make_done"}});
    char      *error = nullptr;
    CadPlate  *plate = cad_made(&error);
    if (!plate) {
        cad_text_free(error);
        throw CommandError("It is not finished yet.");
    }
    std::unique_ptr<CadPlate, void (*)(CadPlate *)> guard(plate, cad_plate_free);
    Core       &core    = Core::get();
    Plater     &p       = Plater::get();
    Model      &model   = p.model();
    const json &changes = done["changes"];
    // a change of color is for everything on the plate: it gets one of its own
    if (!changes.empty() && !p.plates[p.current_plate].instances.empty()) core.call("plate.add", json::object());

    struct Piece { std::string name, color; TriangleMesh mesh; };
    std::vector<Piece>       pieces;
    std::vector<std::string> colors;
    for (uint32_t i = 0; i < cad_plate_parts(plate); ++i) {
        uint32_t body = 0, key = 0; int32_t same = 0; const char *name = ""; const float *c = nullptr; const uint32_t *t = nullptr; uint64_t cn = 0, tn = 0;
        cad_plate_part(plate, i, &body, &name, &c, &cn, &t, &tn, &key, &same);
        indexed_triangle_set its;
        its.vertices.reserve(cn);
        for (uint64_t k = 0; k < cn; ++k) its.vertices.emplace_back(c[3 * k], c[3 * k + 1], c[3 * k + 2]);
        its.indices.reserve(tn);
        for (uint64_t k = 0; k < tn; ++k) its.indices.emplace_back(int(t[3 * k]), int(t[3 * k + 1]), int(t[3 * k + 2]));
        char hex[8] = "";
        if (key >> 24) std::snprintf(hex, sizeof hex, "#%06X", key & 0xffffff);
        pieces.push_back({name, hex, TriangleMesh(std::move(its))});
        if (*hex && !std::count(colors.begin(), colors.end(), hex)) colors.push_back(hex);
    }
    p.take_snapshot("Maker");
    // several materials, one for each color
    std::vector<int> slots;
    if (changes.empty() && colors.size() > 1) slots = filaments_for(colors);

    Model        fresh;
    ModelObject *o = fresh.add_object();
    o->name        = done.value("name", "Part");
    for (Piece &x : pieces) {
        ModelVolume *v = o->add_volume(std::move(x.mesh));
        v->name        = x.name;
        const auto at  = std::find(colors.begin(), colors.end(), x.color);
        if (!slots.empty() && at != colors.end()) v->config.set_key_value("extruder", new ConfigOptionInt(slots[at - colors.begin()]));
    }
    o->center_around_origin();
    o->add_instance();
    const int at = int(load_model_objects({o}, false, true).front());
    place_added({{{at, 0}}});
    for (const auto &[key, value] : done["settings"].items()) core.call("objconfig.set", {{"obj", at}, {"key", key}, {"value", value}});

    json said = json::array();
    if (!changes.empty()) {
        const DynamicPrintConfig &config = core.full_config();
        const double first = config.opt_float("initial_layer_print_height");
        const double each  = done["settings"].contains("layer_height") ? std::stod(done["settings"]["layer_height"].get<std::string>()) : config.opt_float("layer_height");
        CustomGCode::Info &info = model.plates_custom_gcodes[p.current_plate];
        info.mode = CustomGCode::SingleExtruder;
        for (const json &c : changes)
            info.gcodes.push_back({layer_above(c.at(0), first, each), CustomGCode::PausePrint, 1, c.at(1), "Change the filament"});
        std::sort(info.gcodes.begin(), info.gcodes.end());
        // without a command for a pause the print would go on in one color
        if (config.opt_string("machine_pause_gcode").empty()) said.push_back("no_pause");
    }
    p.update_plates();
    p.changed();
    json r = core.call("selection.set", {{"items", json::array({{{"obj", at}, {"inst", -1}, {"vol", -1}}})}, {"add", false}});
    r["made"] = {{"obj", at}, {"plate", p.current_plate}, {"said", said}, {"pauses", changes.size()}};
    return r;
}

Commands reg({{"make.put", put}});

} // namespace
} // namespace orca
