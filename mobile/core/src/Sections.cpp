// Colors: a part is cut into its sections (toolpaths, sections.rs), one of them lights up under the finger, and whole sections take a filament. Beside it
// the estimate of what the changes cost before anything is sliced (toolpaths, changes.rs). The words are lookkit/src/colors.rs.
#include "Core.hpp"
#include "Host.hpp"
#include "Painter.hpp"
#include "TextGizmo.hpp"
#include "PartMeshes.hpp"
#include "Plater.hpp"
#include "Settings.hpp"
#include "Viewport.hpp"
#include "libslic3r/AABBTreeIndirect.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/GCode/InsidePurge.hpp"
#include "libslic3r/OwnSettings.hpp"
#include "libslic3r/PresetBundle.hpp"
#include <toolpaths.h>
#include <atomic>
#include <set>
#include <thread>

using namespace Slic3r;

namespace orca {

namespace {
struct Free { void operator()(toolpaths_sections *s) const { sections_free(s); } void operator()(toolpaths_ground *g) const { sections_ground_free(g); } };
// the part as it lies there: what does not change with the angle
struct Ground
{
    std::vector<Painter::Piece>             pieces;
    std::vector<size_t>                     starts;    // where the triangles of each piece begin in `of`
    size_t                                  triangles{0};
    std::once_flag                          made;
    std::unique_ptr<toolpaths_ground, Free> g;
    std::vector<AABBTreeIndirect::Tree3f>   trees;     // of each piece, to find what is under the finger: a scan has a million triangles
    bool is(const std::vector<Painter::Piece> &o) const
    {
        if (o.size() != pieces.size()) return false;
        for (size_t i = 0; i < o.size(); ++i) if (o[i].mesh != pieces[i].mesh || !o[i].matrix.isApprox(pieces[i].matrix)) return false;
        return true;
    }
};
// one cut: of which part, at which angle, and what came out
struct Cut
{
    int                                       obj;
    double                                    angle;
    std::shared_ptr<Ground>                   ground;
    std::atomic<bool>                         stop{false};
    std::unique_ptr<toolpaths_sections, Free> s;
    const uint32_t                           *of{nullptr};
    const toolpaths_section                  *list{nullptr};
    size_t                                    triangles{0}, count{0};
};
// where the finger was last: the section there stays lit while the angle is moved
struct Here { int piece{-1}, facet{-1}, slot{1}; };
std::mutex              s_mutex;
std::shared_ptr<Cut>    s_cut, s_next;   // the one that is shown; the one that is being made
std::shared_ptr<Ground> s_ground;
Here                    s_here;
constexpr size_t        SHOWN = 300;     // more than anybody reads
}

static json now(const json &);
static void light(const Cut &c, const std::vector<uint32_t> &which, int slot);
static std::shared_ptr<Cut> cut() { std::lock_guard<std::mutex> l(s_mutex); return s_cut; }

// for each section the filament that all of it has, from 1; 0: none of its own; -1: several
static std::vector<int> painted(const Cut &c)
{
    std::vector<int> out(c.count, -2);
    const auto states = Painter::get().states();
    for (size_t p = 0; p < c.ground->pieces.size() && p < states.size(); ++p)
        for (size_t i = 0; i < states[p].size() && c.ground->starts[p] + i < c.triangles; ++i) {
            int &o = out[c.of[c.ground->starts[p] + i]];
            o = o == -2 ? states[p][i] : o == states[p][i] ? o : -1;
        }
    for (int &o : out) if (o == -2) o = 0;
    return out;
}

// letters that were laid into the part: a text that only gives its place a filament
static bool lettered(const ModelVolume &v) { return v.is_modifier() && v.is_text() && v.config.has("extruder") && v.config.opt_int("extruder") > 0; }

// the largest ones, and `also`: the one that somebody is at, however small it is
static json told(const Cut &c, int also = -1)
{
    json list = json::array();
    const std::vector<int> has = painted(c);
    const auto one = [&](size_t i) {
        const toolpaths_section &s = c.list[i];
        list.push_back({{"n", i}, {"area", s.area}, {"size", {s.high[0] - s.low[0], s.high[1] - s.low[1], s.high[2] - s.low[2]}}, {"low", s.low[2]}, {"high", s.high[2]}, {"kind", s.kind}, {"value", s.value},
                        {"reach", {s.reach[0], s.reach[1], s.reach[2]}}, {"way", {s.way[0], s.way[1], s.way[2]}}, {"slot", has[i]}, {"alike", sections_like(c.s.get(), i, 0, nullptr, 0)}, {"level", sections_like(c.s.get(), i, 1, nullptr, 0)}});
    };
    for (size_t i = 0; i < std::min(c.count, SHOWN); ++i) one(i);
    if (also >= int(SHOWN) && size_t(also) < c.count) one(size_t(also));
    // what belongs to the one that somebody is at: all letters of a sign, with how far they stand out of their ground, or a hole with its floor
    if (also >= 0 && size_t(also) < c.count) {
        json &mine = list[std::min(size_t(also), list.size() - 1)];
        for (const auto &[what, name] : std::initializer_list<std::pair<uint32_t, const char *>>{{2, "letters"}, {3, "hole"}}) {
            std::vector<uint32_t> l(sections_like(c.s.get(), size_t(also), what, nullptr, 0));
            if (l.size() < 2) continue;
            sections_like(c.s.get(), size_t(also), what, l.data(), l.size());
            size_t tops = 0;
            for (const uint32_t i : l) tops += c.list[i].kind == 0 && c.list[i].way[2] > 0.9998;
            mine[name] = {{"count", l.size()}, {"tops", tops}};
        }
    }
    size_t      words = 0;
    const auto &all   = Plater::get().model().objects;
    if (c.obj < int(all.size())) for (const ModelVolume *v : all[c.obj]->volumes) words += lettered(*v);
    return {{"obj", c.obj}, {"angle", c.angle}, {"count", c.count}, {"list", list}, {"words", words}};
}

// {"obj", "angle"}: cuts the part beside everything else; the event "sections" comes when it is done. A new one stops the one before.
static json sections(const json &a)
{
    Plater   &p = Plater::get();
    const int o = a.at("obj");
    if (o < 0 || o >= int(p.model().objects.size())) throw CommandError("There is no such part.");
    if (Painter::get().kind() != "mmu" || Painter::get().object() != o) {
        p.selection = {{o, 0, -1}};
        Core::get().call("gizmo.set", {{"name", "Color painting"}});
    }
    Painter::get().set({{"tool", "sections"}});
    Painter::get().colors_changed();
    auto c    = std::make_shared<Cut>();
    c->obj    = o;
    c->angle  = std::clamp(a.value("angle", 30.), 1., 90.);
    auto pieces = Painter::get().pieces();
    {
        std::lock_guard<std::mutex> l(s_mutex);
        if (s_next) s_next->stop = true;
        if (!s_ground || !s_ground->is(pieces)) {
            s_ground = std::make_shared<Ground>();
            s_here   = {};
            for (const auto &piece : pieces) { s_ground->starts.push_back(s_ground->triangles); s_ground->triangles += piece.mesh->its.indices.size(); }
            s_ground->pieces = std::move(pieces);
        }
        c->ground    = s_ground;
        c->triangles = s_ground->triangles;
        s_next       = c;
    }
    const auto work = [c] {
        Ground &ground = *c->ground;
        // once, whoever comes first; it is not stopped, because the next angle needs it too
        std::call_once(ground.made, [&ground] {
            std::vector<toolpaths_part> parts;
            for (const auto &piece : ground.pieces) {
                const indexed_triangle_set &its = piece.mesh->its;
                toolpaths_part part{its.vertices.empty() ? nullptr : its.vertices.front().data(), its.vertices.size(), its.indices.empty() ? nullptr : its.indices.front().data(), its.indices.size(), {}};
                for (int r = 0; r < 3; ++r) for (int k = 0; k < 4; ++k) part.matrix_3x4_rows[r * 4 + k] = piece.matrix(r, k);
                parts.push_back(part);
            }
            ground.g.reset(sections_ground(parts.data(), parts.size(), nullptr));
            for (const auto &piece : ground.pieces) ground.trees.push_back(AABBTreeIndirect::build_aabb_tree_over_indexed_triangle_set(piece.mesh->its.vertices, piece.mesh->its.indices));
        });
        if (!ground.g || c->stop) return;
        // a crumb: what nobody can hit with a finger
        c->s.reset(sections_cut(ground.g.get(), c->angle, 1., reinterpret_cast<const uint8_t *>(&c->stop)));
        if (!c->s) return;
        sections_view(c->s.get(), &c->of, &c->triangles, &c->list, &c->count);
        Here here;
        {
            std::lock_guard<std::mutex> l(s_mutex);
            if (s_next != c) return;
            s_next.reset();
            s_cut = c;
            here  = s_here;
        }
        const int n = here.piece < 0 ? -1 : int(c->of[ground.starts[here.piece] + size_t(here.facet)]);
        json      t = told(*c, n);
        if (n >= 0) { light(*c, {uint32_t(n)}, here.slot); t["here"] = n; }
        Host::event("sections", t);
    };
#ifdef __EMSCRIPTEN__
    work();   // the page's engine is beside the page as a whole already
#else
    std::thread(work).detach();
#endif
    return {{"triangles", c->triangles}};
}

static void light(const Cut &c, const std::vector<uint32_t> &which, int slot)
{
    std::vector<char> on(c.count, 0);
    for (uint32_t i : which) if (i < c.count) on[i] = 1;
    std::vector<std::vector<int>> facets(c.ground->pieces.size());
    for (size_t p = 0; p < c.ground->pieces.size(); ++p)
        for (size_t i = 0; i < c.ground->pieces[p].mesh->its.indices.size(); ++i) if (on[c.of[c.ground->starts[p] + i]]) facets[p].push_back(int(i));
    Painter::get().light(facets, slot);
}

// the nearest triangle under this place of the view, and how high above the plate it is there
static bool under(const Cut &c, double px, double py, int &piece, int &facet, double &z)
{
    Vec3d o, d, cut_n;
    Viewport::get().camera().ray(px, py, o, d);
    double cut_d, best = 1e30;
    // a part that is looked into: what is cut away is not touched, and only the painter knows it
    if (Viewport::get().clipping_plane(cut_n, cut_d)) { z = 0.; return Painter::get().hit(Viewport::get().camera(), px, py, piece, facet) && piece < int(c.ground->pieces.size()); }
    piece = -1;
    for (size_t i = 0; i < c.ground->pieces.size() && i < c.ground->trees.size(); ++i) {
        const Painter::Piece &p   = c.ground->pieces[i];
        const Transform3d     inv = p.matrix.inverse();
        const Vec3d           lo = inv * o, ld = inv.linear() * d;
        igl::Hit<float>       hit;
        if (!AABBTreeIndirect::intersect_ray_first_hit(p.mesh->its.vertices, p.mesh->its.indices, c.ground->trees[i], lo, ld, hit)) continue;
        const Vec3d  at  = p.matrix * Vec3d(lo + double(hit.t) * ld);
        const double far = (at - o).norm();
        if (far < best) { best = far; piece = int(i); facet = hit.id; z = at.z(); }
    }
    return piece >= 0;
}

// {"x", "y", "slot", "light": true}: the section at this place of the view lights up in the color it would get; "z": how high it is there. null: nothing is
// there. Any thread.
static json at(const json &a)
{
    const auto c = cut();
    if (!c) return nullptr;
    int    piece = -1, facet = -1;
    double z = 0.;
    const bool lights = a.value("light", true);
    if (!under(*c, a.at("x"), a.at("y"), piece, facet, z)) { if (lights) Painter::get().light({}, 0); return nullptr; }
    const uint32_t n = c->of[c->ground->starts[piece] + size_t(facet)];
    if (lights) {
        { std::lock_guard<std::mutex> l(s_mutex); s_here = {piece, facet, a.value("slot", 1)}; }
        light(*c, {n}, a.value("slot", 1));
    }
    return {{"n", n}, {"area", c->list[n].area}, {"z", z}};
}

// {"from", "slot"}: how the part would look with this filament from a height up, while the height is still chosen; without "from": as it is
static json show(const json &a)
{
    Painter::get().show_height(a.value("from", -1.), a.value("slot", 1));
    return nullptr;
}

// {"sections": [numbers], "slot"}: these light up, as the list has them chosen
static json lit(const json &a)
{
    if (const auto c = cut()) light(*c, a.at("sections").get<std::vector<uint32_t>>(), a.value("slot", 1));
    return nullptr;
}

// {"n", "what": "alike" | "level" | "letters" | "hole"} -> the numbers of the others; with letters and hole the section itself is among them
static json like(const json &a)
{
    const auto c = cut();
    if (!c) return json::array();
    const size_t n = a.at("n"); const std::string of = a.value("what", "alike"); const uint32_t what = of == "level" ? 1 : of == "letters" ? 2 : of == "hole" ? 3 : 0;
    std::vector<uint32_t> l(sections_like(c->s.get(), n, what, nullptr, 0));
    sections_like(c->s.get(), n, what, l.data(), l.size());
    return l;
}

// {"sections": [numbers], "slot", "up": only what of them looks up}: they take this filament (from 1; 0: their paint is taken off). One step.
static json take(const json &a)
{
    const auto c = cut();
    if (!c) throw CommandError("The part is not cut into sections yet.");
    std::vector<char> on(c->count, 0);
    const auto which = a.at("sections").get<std::vector<uint32_t>>();
    for (const uint32_t i : which) if (i < c->count) on[i] = 1;
    // only what looks up: a filament changes in the few closed layers under it, and not all the way down its sides
    std::vector<uint8_t> up;
    if (a.value("up", false)) { up.assign(c->triangles, 0); sections_up(c->ground->g.get(), 45., up.data(), up.size()); }
    std::vector<std::vector<int>> facets(c->ground->pieces.size());
    for (size_t p = 0; p < c->ground->pieces.size(); ++p)
        for (size_t i = 0; i < c->ground->pieces[p].mesh->its.indices.size(); ++i) if (const size_t k = c->ground->starts[p] + i; on[c->of[k]] && (up.empty() || up[k])) facets[p].push_back(int(i));
    Painter::get().light({}, 0);
    Painter::get().paint(facets, a.at("slot"));
    return told(*c, which.size() == 1 ? int(which.front()) : -1);
}

// {"obj", "from", "slot", "instead"}: from this height up the whole part has this filament (slot 0: none of its own any more). `instead`: the paint of that
// filament goes, it did the same. One step.
static json height(const json &a)
{
    Plater   &p = Plater::get();
    const int o = a.at("obj"), slot = a.at("slot");
    if (o < 0 || o >= int(p.model().objects.size())) throw CommandError("There is no such part.");
    ModelObject &mo = *p.model().objects[o];
    const double from = a.at("from"), top = mo.instance_bounding_box(0).max.z() + 1.;
    const size_t then = p.taken();
    p.take_snapshot("Color by height");
    auto &ranges = mo.layer_config_ranges;
    for (auto it = ranges.begin(); it != ranges.end();) {
        const int had = it->second.has("extruder") ? it->second.opt_int("extruder") : 0;
        if (had < 1 || it->first.second <= from + EPSILON) { ++it; continue; }
        const auto range  = it->first;
        const auto config = it->second;
        it                = ranges.erase(it);
        if (range.first < from - EPSILON) ranges[{range.first, from}] = config;
    }
    if (slot > 0 && from < top - 1.) {
        DynamicPrintConfig config;
        config.set_key_value("layer_height", new ConfigOptionFloat(mo.config.has("layer_height") ? mo.config.opt_float("layer_height") : Core::get().preset_bundle->prints.get_edited_preset().config.opt_float("layer_height")));
        config.set_key_value("extruder", new ConfigOptionInt(slot));
        ranges[{from, top}].assign_config(config);
    }
    p.changed();
    if (a.value("instead", false) && Painter::get().object() == o) {
        std::vector<std::vector<int>> facets;
        for (const auto &part : Painter::get().states()) { facets.emplace_back(); for (size_t i = 0; i < part.size(); ++i) if (part[i] == slot) facets.back().push_back(int(i)); }
        Painter::get().paint(facets, 0);
        p.one_step(then);
    }
    Painter::get().colors_changed();
    return now({});
}

// the painter begins again from the part as it is now
static void paint_on(const Cut &c)
{
    Plater &p = Plater::get();
    if (c.obj >= int(p.model().objects.size())) return;
    p.selection = {{c.obj, 0, -1}};
    Painter::get().set_kind("mmu");
    Painter::get().set({{"tool", "sections"}});
}

// {"text", "x", "y", "size" (mm), "slot"}: the word is laid into the surface at this place of the view, in this filament and only as deep as a color needs to cover.
// One step. null: nothing is there.
static json letters(const json &a)
{
    const auto c = cut();
    if (!c) throw CommandError("The part is not cut into sections yet.");
    int    piece = -1, facet = -1;
    double z = 0.;
    if (!under(*c, a.at("x"), a.at("y"), piece, facet, z)) return nullptr;
    const int slot = a.at("slot");
    if (slot < 1) throw CommandError("no such filament");
    if (a.at("text").get<std::string>().find_first_not_of(" \t\r\n") == std::string::npos) throw CommandError("Type a word first.");
    const Painter::Piece &on = c->ground->pieces[piece];
    const Vec3i32 &t = on.mesh->its.indices[facet];
    const auto at = [&](int k) { return Vec3d(on.matrix * on.mesh->its.vertices[t[k]].cast<double>()); };
    const Vec3d way = (at(1) - at(0)).cross(at(2) - at(0)).normalized();
    // lying, four layers or so cover what is under them; standing, it is the outer walls
    const double depth = std::abs(way.z()) > 0.7 ? 0.8 : 1.2;
    Core        &core = Core::get();
    Plater      &p    = Plater::get();
    const size_t then = p.taken();
    ModelObject &mo   = *p.model().objects.at(c->obj);
    const size_t had  = mo.volumes.size();
    const double unit = core.app_config->get_bool("use_inches") ? 25.4 : 1.;
    const auto back = [&] { text_gizmo_close(); p.take_back(then); paint_on(*c); };
    p.selection = {{c->obj, 0, -1}};
    core.call("text.open", {{"type", "modifier"}, {"x", a.at("x")}, {"y", a.at("y")}});
    const int vol = p.selection.empty() ? -1 : p.selection.begin()->vol;
    if (mo.volumes.size() != had + 1 || vol < 0 || vol > int(had) || !mo.volumes[vol]->is_text()) { back(); throw CommandError("The letters do not fit there."); }
    const json said = core.call("text.set", {{"text", a.at("text")}, {"height", a.at("size").get<double>() / unit}, {"depth", depth / unit}, {"use_surface", true}});
    if (said.value("error", "") != "") { const std::string why = said["error"]; back(); throw CommandError(why); }
    mo.volumes[vol]->config.set("extruder", slot);
    text_gizmo_close();
    p.changed();
    p.one_step(then);
    paint_on(*c);
    return now({});
}

// One step back; "clear": all paint is taken off, and the letters
static json again(const json &a)
{
    Plater    &p = Plater::get();
    const auto c = cut();
    if (a.value("clear", false)) {
        const size_t then = p.taken();
        Painter::get().erase_all();
        if (c && c->obj < int(p.model().objects.size())) {
            ModelObject &mo = *p.model().objects[c->obj];
            if (std::any_of(mo.volumes.begin(), mo.volumes.end(), [](const ModelVolume *v) { return lettered(*v); })) {
                p.take_snapshot("Erase all painting");
                for (size_t i = mo.volumes.size(); i-- > 0;) if (lettered(*mo.volumes[i])) mo.delete_volume(i);
                p.changed();
                p.one_step(then);
            }
        }
    } else p.undo();
    if (c) paint_on(*c);
    return now({});
}

// what is shown is as it was painted or taken back meanwhile
static json now(const json &)
{ const auto c = cut(); return c ? told(*c) : json(nullptr); }

static json done(const json &)
{
    { std::lock_guard<std::mutex> l(s_mutex); if (s_next) s_next->stop = true; s_next.reset(); s_cut.reset(); s_ground.reset(); s_here = {}; }
    Core::get().call("gizmo.set", {{"name", ""}});
    return Plater::get().state();
}

// What the changes of this plate would cost, before it is sliced: {"changes", "mixed", "highest", "layers", "purge" (mm3), "height", "slot": one change at a height
// does the same, "used": [slots], "density", "load" (s for each change), "prime" (mm3 for a layer of the tower), "flow" (mm3/s)}
static json costs(const json &a)
{
    Plater    &p = Plater::get();
    Model     &m = p.model();
    const int  plate = a.value("plate", p.current_plate);
    if (plate < 0 || plate >= int(p.plates.size())) throw CommandError("no such plate");
    const DynamicPrintConfig &c = Core::get().full_config();
    PresetBundle &b = *Core::get().preset_bundle;
    const size_t slots = b.filament_presets.size();
    std::vector<std::shared_ptr<const TriangleMesh>> keep;   // what the list points into
    std::vector<changes_paint> paint;
    std::set<int> used, seen;
    double top = 0.;
    const auto add = [&](int slot, bool body, std::shared_ptr<const TriangleMesh> mesh, const Transform3d &t, double from = 0., double to = 0.) {
        const indexed_triangle_set &its = mesh->its;
        if (its.indices.empty() || slot < 1 || slot > int(slots)) return;
        changes_paint x{uint32_t(slot - 1), body, from, to, {its.vertices.front().data(), its.vertices.size(), its.indices.front().data(), its.indices.size(), {}}};
        for (int r = 0; r < 3; ++r) for (int k = 0; k < 4; ++k) x.part.matrix_3x4_rows[r * 4 + k] = t(r, k);
        keep.push_back(std::move(mesh)); paint.push_back(x); used.insert(slot);
    };
    for (const auto &[o, i] : p.plates[plate].instances) {
        if (o >= int(m.objects.size()) || !seen.insert(o).second) continue;   // copies need the same in the same layers
        const ModelObject *mo = m.objects[o];
        top = std::max(top, mo->instance_bounding_box(i).max.z());
        for (const ModelVolume *v : mo->volumes) {
            const Transform3d t = mo->instances[i]->get_matrix() * v->get_matrix();
            if (lettered(*v)) add(v->config.opt_int("extruder"), true, v->mesh_ptr(), t);
            if (!v->is_model_part()) continue;
            // heights that have a filament of their own are cut out of the body
            double from = 0.;
            for (const auto &[range, config] : mo->layer_config_ranges) {
                const int slot = config.has("extruder") ? config.opt_int("extruder") : 0;
                if (slot < 1) continue;
                if (range.first > from) add(std::max(1, v->extruder_id()), true, v->mesh_ptr(), t, from, range.first);
                add(slot, true, v->mesh_ptr(), t, range.first, range.second);
                from = range.second;
            }
            if (from <= 0.) add(std::max(1, v->extruder_id()), true, v->mesh_ptr(), t); else add(std::max(1, v->extruder_id()), true, v->mesh_ptr(), t, from, 1e6);
            if (v->mmu_segmentation_facets.empty()) continue;
            TriangleSelector sel(v->mesh());
            sel.deserialize(v->mmu_segmentation_facets.get_data(), false, EnforcerBlockerType(std::min<size_t>(slots, size_t(EnforcerBlockerType::ExtruderMax))));
            for (size_t s = 1; s <= slots; ++s) add(int(s), false, std::make_shared<const TriangleMesh>(sel.get_facets(EnforcerBlockerType(s))), t);
        }
    }
    std::vector<double> tops;
    const double first = std::max(0.05, c.opt_float("initial_layer_print_height")), h = std::max(0.04, c.opt_float("layer_height"));
    for (double z = first; tops.size() < 20000; z += h) { tops.push_back(z); if (z >= top - 1e-4) break; }
    // how much each change throws away: the table of the project, times what the person set
    std::vector<double> purge(slots * slots, 0.);
    if (const auto *f = b.project_config.option<ConfigOptionFloats>("flush_volumes_matrix"); f && f->values.size() >= purge.size()) std::copy_n(f->values.begin(), purge.size(), purge.begin());
    double times = 1.;
    if (const auto *f = b.project_config.option<ConfigOptionFloats>("flush_multiplier"); f && !f->values.empty()) times = f->values.front();
    for (double &v : purge) v *= times;
    // printers that purge as much as they like say nothing of it in the print file
    DynamicPrintConfig printer = b.printers.get_edited_preset().config;
    own_settings_resolve(printer);
    const auto purger = InsidePurge::purger(printer.opt_string("change_filament_gcode"), printer.opt_bool("purge_in_prime_tower"));
    double   height = 0.;
    uint32_t slot   = 0;
    const toolpaths_changes r = changes_of(paint.data(), paint.size(), tops.data(), tops.size(), size_t(std::max(1, c.opt_int("top_shell_layers"))), size_t(std::max(1, c.opt_int("bottom_shell_layers"))), purge.data(), slots, &height, &slot);
    const auto number = [&](const char *k, double other) { const auto *o = c.option(k); if (!o) return other; if (o->is_vector()) { const auto *l = dynamic_cast<const ConfigOptionFloats *>(o); return l && !l->values.empty() ? l->values.front() : other; } return o->getFloat(); };
    return {{"changes", r.changes}, {"mixed", r.mixed}, {"highest", r.highest}, {"layers", tops.size()}, {"purge", r.purge}, {"height", height}, {"slot", height > 0. ? int(slot) + 1 : 0}, {"used", used},
            {"density", number("filament_density", 1.24)}, {"load", number("machine_load_filament_time", 0.) + number("machine_unload_filament_time", 0.) + number("machine_tool_change_time", 0.)},
            {"prime", c.opt_bool("enable_prime_tower") ? number("prime_volume", 45.) : 0.}, {"itself", purger == InsidePurge::Purger::Itself}, {"inside", c.opt_bool("purge_inside")}, {"flow", number("filament_max_volumetric_speed", 12.)}};
}

static Commands reg({{"colors.sections", sections}, {"colors.take", take}, {"colors.now", now}, {"colors.done", done}, {"colors.costs", costs}, {"colors.like", like}, {"colors.lit", lit}, {"colors.height", height}, {"colors.again", again}, {"colors.letters", letters}});
static PureCommands pure({{"colors.at", at}, {"colors.show", show}});

} // namespace orca
