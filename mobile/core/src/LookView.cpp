#include "LookView.hpp"
#include <atomic>
#include <cstring>
#include <map>
#include <set>
#include <mutex>
#include <boost/algorithm/string/predicate.hpp>

#include "Core.hpp"
#include "PartMeshes.hpp"
#include "Plater.hpp"
#include "Preview.hpp"
#include "Settings.hpp"
#include "Viewport.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/PresetBundle.hpp"
#include "toolpaths.h"

using namespace Slic3r;

namespace orca {

static std::mutex                       s_mutex;
static LookColors                       s_look;
static std::map<int, ColorRGBA>         s_paths;   // libvgcode's extrusion role -> color

LookColors look_colors()
{
    std::lock_guard<std::mutex> l(s_mutex);
    return s_look;
}

ColorRGBA look_material(const std::string &hex, const ColorRGBA &c)
{
    std::lock_guard<std::mutex> l(s_mutex);
    return s_look.on && boost::iequals(hex, "#26A69A") ? s_look.model : c;
}

std::map<int, ColorRGBA> look_paths()
{
    std::lock_guard<std::mutex> l(s_mutex);
    return s_look.on ? s_paths : std::map<int, ColorRGBA>();
}

// {"on": bool, "colors": {role: "#RRGGBB"}, "paths": {"<role number>": "#RRGGBB"}}
static json scene(const json &a)
{
    LookColors c;
    c.on = a.value("on", false);
    const json &j = a.contains("colors") ? a["colors"] : json::object();
    auto set = [&](const char *k, ColorRGBA &to) { if (j.contains(k)) decode_color(j[k].get<std::string>(), to); };
    set("ground", c.ground); c.sky = c.ground; set("sky", c.sky); set("plate", c.plate); set("grid", c.grid); set("grid_bold", c.grid_bold); set("rim", c.rim); set("select", c.select);
    set("blocked", c.blocked); set("axis_x", c.axis_x); set("axis_y", c.axis_y); set("axis_z", c.axis_z); set("model", c.model);
    std::map<int, ColorRGBA> paths;
    if (a.contains("paths"))
        for (auto &[k, v] : a["paths"].items()) { ColorRGBA x; if (decode_color(v.get<std::string>(), x)) paths[std::stoi(k)] = x; }
    {
        std::lock_guard<std::mutex> l(s_mutex);
        s_look = c;
        s_paths = std::move(paths);
    }
    ++Plater::get().revision;   // the models take their colors again
    Preview::get().recolor();
    Viewport::get().request_redraw();
    return nullptr;
}

// the preset's value of an option: the maker's preset a changed one is based on, else the chosen one as it is stored
static const DynamicPrintConfig &preset_config(PresetCollection &c)
{
    const Preset *parent = c.get_selected_preset_parent();
    return parent ? parent->config : c.get_selected_preset().config;
}

static json first(const DynamicPrintConfig &cfg, const std::string &key)
{
    const ConfigOption *o = cfg.option(key);
    if (!o) return nullptr;
    if (o->is_vector()) { auto v = static_cast<const ConfigOptionVectorBase *>(o)->vserialize(); return v.empty() ? json("") : json(v.front()); }
    return o->serialize();
}

// {"print": [keys], "filament": [keys], "project": [keys]} -> {key: {"v": now, "p": the preset's, "home": where}}
static json values(const json &a)
{
    PresetBundle &b = *Core::get().preset_bundle;
    json out = json::object();
    auto add = [&](const char *home, const DynamicPrintConfig &now, const DynamicPrintConfig &preset) {
        if (!a.contains(home)) return;
        // a material without a value of its own: what holds instead
        auto say = [&](const DynamicPrintConfig &c, const std::string &key) { json v = first(c, key); if (v == "nil") if (std::string i = value_instead(key); !i.empty()) v = i; return v; };
        for (auto &k : a[home]) { const std::string key = k; json v = say(now, key); if (!v.is_null()) out[key] = {{"v", v}, {"p", say(preset, key)}, {"home", home}}; }
        if (strcmp(home, "print") == 0)
            for (auto &k : a[home]) if (std::string own = own_values_of_materials(k); !own.empty()) out[k.get<std::string>()]["own"] = own;
    };
    out["#"] = {{"v", std::to_string(Core::settings_mark(Core::get().full_config()))}};
    add("print", b.prints.get_edited_preset().config, preset_config(b.prints));
    add("filament", b.filaments.get_edited_preset().config, preset_config(b.filaments));
    add("project", b.project_config, b.project_config);
    return out;
}

// what changed values were before: those of the saved preset, as text. keys: "wall_loops" or "nozzle_temperature#1"
static json before(const json &a)
{
    PresetBundle     &b    = *Core::get().preset_bundle;
    const std::string type = str_arg(a, "type");
    const DynamicPrintConfig &c = type == "print" ? preset_config(b.prints) : type == "filament" ? preset_config(b.filaments) : preset_config(b.printers);
    json out = json::object();
    for (const json &k : a.at("keys")) {
        const std::string key = k, name = key.substr(0, key.find('#'));
        const ConfigOption *o = c.option(name);
        if (!o) continue;
        if (o->is_scalar()) { out[key] = o->serialize(); continue; }
        const auto all = static_cast<const ConfigOptionVectorBase *>(o)->vserialize();
        const size_t i = key.size() > name.size() ? std::stoul(key.substr(name.size() + 1)) : 0;
        out[key] = i < all.size() ? all[i] : all.empty() ? std::string() : all.front();
    }
    return out;
}

// the print presets that fit the printer, with their layer height
static json print_presets(const json &)
{
    PresetBundle &b = *Core::get().preset_bundle;
    json list = json::array();
    for (const Preset &p : b.prints.get_presets()) {
        if (!p.is_visible || !p.is_compatible || p.is_default) continue;
        list.push_back({{"name", p.name}, {"label", p.label(false)}, {"layer", p.config.opt_float("layer_height")}, {"system", p.is_system}});
    }
    const auto *nd = b.printers.get_edited_preset().config.option<ConfigOptionFloats>("nozzle_diameter");
    return {{"presets", list}, {"selected", b.prints.get_selected_preset().name}, {"nozzle", nd && !nd->values.empty() ? nd->values[0] : 0.4}};
}

// before slicing: is it on the plate, does it stand, what hangs in the air. Numbers only, the words are the screen's.
std::vector<toolpaths_part> part_meshes(const ModelObject &mo, size_t instance)
{
    std::vector<toolpaths_part> parts;
    for (const ModelVolume *v : mo.volumes) {
        if (!v->is_model_part()) continue;
        const Transform3d t = mo.instances[instance]->get_matrix() * v->get_matrix();
        const indexed_triangle_set &its = v->mesh().its;
        static_assert(sizeof(Vec3f) == 12 && sizeof(Vec3i32) == 12);
        toolpaths_part part{its.vertices.empty() ? nullptr : its.vertices.front().data(), its.vertices.size(), its.indices.empty() ? nullptr : its.indices.front().data(), its.indices.size(), {}};
        for (int r = 0; r < 3; ++r) for (int c = 0; c < 4; ++c) part.matrix_3x4_rows[r * 4 + c] = t(r, c);
        parts.push_back(part);
    }
    return parts;
}
double support_angle() { const int a = Core::get().full_config().opt_int("support_threshold_angle"); return a > 0 ? a : 30; }

static json check(const json &a)
{
    Plater &p = Plater::get();
    Model &m = p.model();
    const int plate = a.value("plate", p.current_plate);
    if (plate < 0 || plate >= int(p.plates.size())) throw CommandError("no such plate");
    const double angle = support_angle();
    json list = json::array();
    for (auto &[o, i] : p.plates[plate].instances) {
        if (o >= int(m.objects.size()) || i >= int(m.objects[o]->instances.size())) continue;
        const ModelObject *mo = m.objects[o];
        toolpaths_stands s{};
        const auto parts = part_meshes(*mo, size_t(i));
        stands_add(&s, parts.data(), parts.size(), angle);
        const toolpaths_undersides under = undersides_of(parts.data(), parts.size(), angle);
        const BoundingBoxf3 bb = mo->instance_bounding_box(i);
        size_t open = 0;   // edges with a face on one side only: the model has holes
        for (const ModelVolume *v : mo->volumes) if (v->is_model_part()) open += v->mesh().stats().open_edges;
        json turn = json::array();   // how it is turned (and scaled) now, by rows
        const Matrix3d m3 = mo->instances[i]->get_matrix().linear();
        for (int r = 0; r < 3; ++r) for (int c = 0; c < 3; ++c) turn.push_back(m3(r, c));
        list.push_back({{"obj", o}, {"inst", i}, {"size", {bb.size().x(), bb.size().y(), bb.size().z()}}, {"open", open}, {"turn", turn}, {"name", mo->name}, {"foot", s.foot}, {"hangs", s.hangs}, {"from", s.from}, {"flat", under.flat}, {"plate_below", under.plate_below < 0 ? json(nullptr) : json(under.plate_below > 0)}, {"height", bb.max.z()}, {"outside", p.plates[plate].outside.count({o, i}) > 0}});
    }
    const BoundingBoxf bed = p.bed_box();
    const Vec3d        o   = p.plate_origin(plate);
    return {{"plate", plate}, {"parts", list}, {"height", p.printable_height()}, {"bed", {bed.min.x(), bed.min.y(), bed.max.x(), bed.max.y()}}, {"origin", {o.x(), o.y()}}};
}

// the parts in another order (ObjectList::order_objects); order: the old places, worked out by the caller
static json reorder(const json &a)
{
    Plater &p = Plater::get();
    Model  &m = p.model();
    const std::vector<size_t> order = a.at("order").get<std::vector<size_t>>();
    std::vector<ModelObject *> objects;
    std::set<size_t> seen(order.begin(), order.end());
    if (order.size() != m.objects.size() || seen.size() != order.size() || (!order.empty() && *seen.rbegin() >= order.size())) throw CommandError("The parts have changed meanwhile.");
    for (size_t i : order) objects.push_back(m.objects[i]);
    if (objects == m.objects) return p.state();
    p.take_snapshot("Object order changed");
    m.objects = std::move(objects);
    p.selection.clear();
    p.update_plates();
    p.changed();
    return p.state();
}

// The print doctor's (lookkit, doctor.rs) view of the settings: {"keys": {"print": [...], "filament": [...],
// "printer": [...]}, "filament": slot} -> the values and the temperature keys of the chosen plate
static json doctor_values(const json &a)
{
    PresetBundle &b = *Core::get().preset_bundle;
    json out = json::object();
    auto add = [&](const char *home, const DynamicPrintConfig &cfg) {
        for (auto &k : a.at("keys").value(home, json::array())) { json v = first(cfg, k.get<std::string>()); if (!v.is_null()) out[k.get<std::string>()] = v; }
    };
    add("print", b.prints.get_edited_preset().config);
    add("filament", b.filaments.get_edited_preset().config);
    add("printer", b.printers.get_edited_preset().config);
    const auto *bed = Core::get().full_config().option<ConfigOptionEnum<BedType>>("curr_bed_type");
    const BedType type = bed ? bed->value : btPEI;
    const std::string key = get_bed_temp_key(type), first_key = get_bed_temp_1st_layer_key(type);
    for (const std::string &k : {key, first_key}) { json v = first(b.filaments.get_edited_preset().config, k); if (!v.is_null()) out[k] = v; }
    return {{"values", out}, {"bed", key}, {"bed_first", first_key}, {"filament", b.filaments.get_edited_preset().name}};
}

static Commands reg({{"look.doctor", doctor_values}, {"look.reorder", reorder}, {"look.scene", scene}, {"look.values", values}, {"look.before", before}, {"look.presets", print_presets}, {"look.check", check}});

} // namespace orca
