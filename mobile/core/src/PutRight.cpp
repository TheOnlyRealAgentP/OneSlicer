// What Easy does to put a part right (lookkit/src/ready.rs says what is wrong and which button does it): on which sides it can lie, lay it down with all its
// copies, and cut one that is too tall in two halves with pins. Each is one step for Undo.
#include "Core.hpp"
#include "Gizmos.hpp"
#include "PartMeshes.hpp"
#include "Plater.hpp"
#include "Settings.hpp"
#include "libslic3r/ClipperUtils.hpp"
#include "libslic3r/LayOnFace.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/PresetBundle.hpp"
#include "libslic3r/TriangleMeshSlicer.hpp"
#include <array>
#include <set>
#include <toolpaths.h>

using namespace Slic3r;

namespace orca {

static ModelObject &object(const json &a)
{
    Model    &m = Plater::get().model();
    const int o = a.at("obj");
    if (o < 0 || o >= int(m.objects.size()) || m.objects[o]->instances.empty()) throw CommandError("There is no such part.");
    return *m.objects[o];
}

// {"objs": [numbers]} -> {"parts": [{"obj", "ways": [{"to": [x, y, z], "foot", "hangs", "height", "wide": [x, y]}]}]}: `to` is where that side looks to now
static json ways(const json &a)
{
    json list = json::array();
    for (const int o : a.at("objs")) {
        const ModelObject &mo = object({{"obj", o}});
        const auto parts = part_meshes(mo, 0);
        std::array<toolpaths_way, 10> out;
        const size_t n = ways_to_lie(parts.data(), parts.size(), support_angle(), out.data(), out.size());
        json l = json::array();
        for (size_t i = 0; i < n; ++i) l.push_back({{"to", {out[i].to[0], out[i].to[1], out[i].to[2]}}, {"foot", out[i].foot}, {"hangs", out[i].hangs}, {"height", out[i].height}, {"wide", {out[i].wide[0], out[i].wide[1]}}});
        list.push_back({{"obj", o}, {"ways", l}});
    }
    return {{"parts", list}};
}

// {"obj", "to": [x, y, z]}: this side goes onto the plate, and all copies turn with it
static json lay(const json &a)
{
    ModelObject &mo = object(a);
    const Vec3d  to(a.at("to")[0], a.at("to")[1], a.at("to")[2]);
    if (!to.allFinite() || to.norm() < 1e-6) throw CommandError("There is no such side.");
    Plater &p = Plater::get();
    p.take_snapshot("Lay it down");
    // the side as the part itself has it, so that a copy that is turned around lies on the same one
    const Matrix3d first = mo.instances.front()->get_matrix().linear();
    const Vec3d    own   = first.transpose() * to.normalized();   // a normal goes back with the transposed matrix
    for (size_t i = 0; i < mo.instances.size(); ++i) lay_on_face(mo, i, own.normalized());
    mo.invalidate_bounding_box();
    p.changed();
    return p.state();
}

// {"obj", "percent"}: smaller or larger as a whole, standing on the plate
static json scale(const json &a)
{
    ModelObject &mo = object(a);
    const double share = a.at("percent").get<double>() / 100.;
    if (!(share > 0.001 && share < 1000.)) throw CommandError("It cannot be made that large or small.");
    Plater &p = Plater::get();
    p.take_snapshot("Scale Object");
    for (size_t i = 0; i < mo.instances.size(); ++i) {
        ModelInstance &mi = *mo.instances[i];
        mi.set_transformation(Geometry::Transformation(mi.get_transformation().get_offset_matrix() * Geometry::scale_transform(share) * mi.get_transformation().get_matrix_no_offset()));
        mo.invalidate_bounding_box();
        mo.translate_instance(i, -mo.instance_bounding_box(i).min.z() * Vec3d::UnitZ());
    }
    mo.invalidate_bounding_box();
    p.changed();
    return p.state();
}

// {"plate", "slot"}: every part on the plate is printed with this filament (from 1)
static json filament(const json &a)
{
    Plater   &p = Plater::get();
    Model    &m = p.model();
    const int slot = a.at("slot"), plate = a.value("plate", p.current_plate);
    if (slot < 1 || slot > int(Core::get().preset_bundle->filament_presets.size())) throw CommandError("There is no such filament.");
    if (plate < 0 || plate >= int(p.plates.size())) throw CommandError("no such plate");
    p.take_snapshot("Change Filament");
    std::set<int> objs;
    for (const auto &[o, i] : p.plates[plate].instances) if (o < int(m.objects.size())) objs.insert(o);
    for (const int o : objs) m.objects[o]->config.set("extruder", slot);
    p.changed();
    return p.state();
}

// the outlines of the part at a height, in mm beside the place of its first copy
static ExPolygons section(const ModelObject &mo, double z)
{
    const Transform3d t = Geometry::translation_transform(Vec3d(-mo.instances.front()->get_offset().x(), -mo.instances.front()->get_offset().y(), 0.)) * mo.instances.front()->get_matrix();
    ExPolygons all;
    for (const ModelVolume *v : mo.volumes) {
        if (!v->is_model_part()) continue;
        MeshSlicingParams params;
        params.trafo = t * v->get_matrix();
        append(all, union_ex(slice_mesh(v->mesh().its, float(z), params)));
    }
    return union_ex(all);
}
static std::vector<Vec2d> pins(const ExPolygons &cut, double room)
{
    std::vector<double>   points;
    std::vector<uint32_t> loops;
    for (const ExPolygon &e : cut) for (const Polygon &g : to_polygons(e)) {
        loops.push_back(uint32_t(g.size()));
        for (const Point &q : g.points) { points.push_back(unscale_(q.x())); points.push_back(unscale_(q.y())); }
    }
    double out[4];
    const size_t n = loops.empty() ? 0 : cut_pins(points.data(), loops.data(), loops.size(), room, out);
    std::vector<Vec2d> l;
    for (size_t i = 0; i < n; ++i) l.emplace_back(out[i * 2], out[i * 2 + 1]);
    return l;
}

// A pin is this thick and reaches so far into the other half; its hole is a little wider, so that it goes in by hand.
static constexpr double PIN = 6., PIN_SMALL = 4., DEEP = 6., GAP = 0.15, WALL = 2.;

// {"obj"}: two halves one beside the other, each on a flat side, with pins on the lower one where there is room -> the project, "pins": how many
static json halve(const json &a)
{
    ModelObject &mo = object(a);
    Core        &core = Core::get();
    Plater      &p = Plater::get();
    const BoundingBoxf3 bb = mo.instance_bounding_box(0);
    const double high = bb.size().z(), max = p.printable_height();
    if (max > 1. && high > 2. * max) throw CommandError("Two halves would be too tall as well.");
    // in the middle, or a little above or below it where there is more room for pins
    const double least = max > 1. ? std::max(high - max, high * 0.35) : high * 0.35, most = high - least;
    double at = high / 2., pin = 0.;
    std::vector<Vec2d> places;
    for (const double size : {PIN, PIN_SMALL}) {
        for (const double share : {0.5, 0.45, 0.55, 0.4, 0.6, 0.35, 0.65}) {
            const double z = high * share;
            if (z < least - 1e-6 || z > most + 1e-6) continue;
            auto l = pins(section(mo, bb.min.z() + z), size / 2. + WALL);
            if (l.size() > places.size()) { places = std::move(l); at = z; pin = size; }
        }
        if (!places.empty()) break;
    }
    const size_t then = p.taken();
    p.take_snapshot("Cut in two");
    while (mo.instances.size() > 1) mo.delete_last_instance();   // the halves of one; copies are made of them afterwards
    const int o = a.at("obj");
    p.selection = {{o, 0, -1}};
    core.call("gizmo.set", {{"name", "Cut"}});
    core.call("gizmo.cut_set", {{"reset", true}});
    core.call("gizmo.cut_set", {{"z", bb.min.z() + at}});
    const Gizmos::CutPlane plane = Gizmos::get().cut_plane();
    if (!plane.valid || plane.obj != o) { p.take_back(then); core.call("gizmo.set", {{"name", ""}}); throw CommandError("It could not be cut."); }
    for (const Vec2d &q : places)
        mo.cut_connectors.emplace_back(Vec3d(q.x(), q.y(), bb.min.z() + at - mo.instances.front()->get_offset().z()), plane.rotation, float(pin / 2.), float(DEEP), float(GAP), float(GAP * 2.), 0.f,
                                       CutConnectorAttributes(CutConnectorType::Plug, CutConnectorStyle::Frustum, CutConnectorShape::Circle));
    json state;
    try {
        state = core.call("gizmo.cut_perform", {{"place_upper", true}});
        state = core.call("arrange", {{"plate", p.current_plate}});
    } catch (...) {
        p.take_back(then);
        core.call("gizmo.set", {{"name", ""}});
        throw;
    }
    p.one_step(then);
    state["pins"] = places.size();
    return state;
}

static Commands reg({{"look.ways", ways}, {"look.lay", lay}, {"look.halve", halve}, {"look.scale", scale}, {"look.filament", filament}});

} // namespace orca
