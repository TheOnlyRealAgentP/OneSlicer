#include "CadView.hpp"

#include <GLES3/gl3.h>
#include <algorithm>
#include <atomic>
#include <cmath>
#include <map>
#include <memory>
#include <mutex>
#include <sstream>
#include <string>
#include <vector>

#include <boost/algorithm/string/predicate.hpp>

#include "cadkit.h"
#include "Core.hpp"
#include "Edit.hpp"
#include "Gizmos.hpp"
#include "Host.hpp"
#include "LookView.hpp"
#include "Place.hpp"
#include "Plater.hpp"
#include "Shaders.hpp"
#include "Viewport.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/TriangleMesh.hpp"

using namespace Slic3r;

namespace orca {
namespace {

std::atomic<bool> s_on{false};
std::atomic<bool> s_started{false};
// where a design belongs on the plate (engine thread)
struct Link
{
    uint32_t    design{0};   // its number on the shelf of the open project, 0: not there yet
    ObjectID    object;      // the object it was made from, and what takes the design to its coordinates
    Transform3d to_object{Transform3d::Identity()};
    uint64_t    print{0};    // what the shelf holds of it, to notice when undo on the plate changed that
};
std::map<uint32_t, Link> s_links;
Link &link() { return s_links[cad_link()]; }
uint64_t on_shelf(const Model &m, uint32_t design) { return cad_shelf_print(reinterpret_cast<const uint8_t *>(m.cad_recipe.data()), m.cad_recipe.size(), design); }

json answer(char *text)
{
    json j = json::parse(text, nullptr, false);
    cad_text_free(text);
    return j;
}
json say(const json &command)
{
    json j = answer(cad_call(command.dump(-1, ' ', false, json::error_handler_t::replace).c_str()));
    if (j.contains("error")) {
        // the words are filled in here, so that every caller shows a whole sentence
        std::string m = j["error"].value("msg", "");
        int         n = 1;
        for (const json &a : j["error"].value("args", json::array())) {
            const std::string gap = "%" + std::to_string(n++) + "%";
            for (size_t p; (p = m.find(gap)) != std::string::npos;) m.replace(p, gap.size(), a.get<std::string>());
        }
        throw CommandError(m);
    }
    return j["ok"];
}

void start()
{
    if (s_started.exchange(true)) return;
    cad_start([] {
        Host::event("cad", json::object());
        Viewport::get().request_redraw();
    });
}

// ---- drawing (GL thread) ----

struct Gpu { GLuint vao{0}, vbo{0}, ibo{0}, lines_vao{0}, lines_vbo{0}, marked_vao{0}, marked_ibo{0}; GLsizei triangles{0}, marked{0}, lines{0}; };
std::map<uint64_t, Gpu> s_gpu;
std::vector<uint64_t>   s_layers;
std::vector<float>      s_ghost;
uint64_t                s_scene{~uint64_t(0)};
unsigned                s_context{0};
GLuint                  s_lit{0}, s_flat{0};

void drop(Gpu &g)
{
    const GLuint b[] = {g.vbo, g.ibo, g.lines_vbo, g.marked_ibo}, a[] = {g.vao, g.lines_vao, g.marked_vao};
    glDeleteBuffers(4, b);
    glDeleteVertexArrays(3, a);
}

void attributes(GLuint vbo, GLsizeiptr normals)
{
    glBindBuffer(GL_ARRAY_BUFFER, vbo);
    glEnableVertexAttribArray(0);
    glVertexAttribPointer(0, 3, GL_FLOAT, GL_FALSE, 0, nullptr);
    glEnableVertexAttribArray(1);
    glVertexAttribPointer(1, 3, GL_FLOAT, GL_FALSE, 0, reinterpret_cast<void *>(normals));
}

void upload()
{
    if (s_context != Viewport::gl_generation()) {   // a new context: the old names mean nothing any more
        s_context = Viewport::gl_generation();
        s_gpu.clear();
        s_scene = ~uint64_t(0);
        s_lit = gl::program(gl::LIT_VS, gl::LIT_FS);
        s_flat = gl::program(gl::FLAT_VS, gl::FLAT_FS);
    }
    CadScene *scene = cad_scene(s_scene);
    if (!scene) return;
    s_scene = cad_scene_number(scene);
    std::map<uint64_t, Gpu> now;
    s_layers.clear();
    for (uint32_t i = 0; i < cad_scene_layers(scene); ++i) {
        CadLayer l{};
        cad_scene_layer(scene, i, &l);
        Gpu g;
        if (auto it = s_gpu.find(l.geometry); it != s_gpu.end()) {
            g = it->second;
            s_gpu.erase(it);
        } else {
            const GLsizeiptr size = GLsizeiptr(l.corner_count * 12);
            glGenVertexArrays(1, &g.vao);
            glGenVertexArrays(1, &g.marked_vao);
            glGenVertexArrays(1, &g.lines_vao);
            glGenBuffers(1, &g.vbo);
            glGenBuffers(1, &g.ibo);
            glGenBuffers(1, &g.marked_ibo);
            glGenBuffers(1, &g.lines_vbo);
            glBindBuffer(GL_ARRAY_BUFFER, g.vbo);
            glBufferData(GL_ARRAY_BUFFER, 2 * size, nullptr, GL_STATIC_DRAW);
            glBufferSubData(GL_ARRAY_BUFFER, 0, size, l.corners);
            glBufferSubData(GL_ARRAY_BUFFER, size, size, l.normals);
            glBindVertexArray(g.vao);
            attributes(g.vbo, size);
            glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, g.ibo);
            glBufferData(GL_ELEMENT_ARRAY_BUFFER, GLsizeiptr(l.triangle_count * 12), l.triangles, GL_STATIC_DRAW);
            glBindVertexArray(g.marked_vao);
            attributes(g.vbo, size);
            glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, g.marked_ibo);
            glBindVertexArray(g.lines_vao);
            glBindBuffer(GL_ARRAY_BUFFER, g.lines_vbo);
            glBufferData(GL_ARRAY_BUFFER, GLsizeiptr(l.line_points * 12), l.lines, GL_STATIC_DRAW);
            glEnableVertexAttribArray(0);
            glVertexAttribPointer(0, 3, GL_FLOAT, GL_FALSE, 0, nullptr);
            g.triangles = GLsizei(l.triangle_count * 3);
            g.lines = GLsizei(l.line_points);
        }
        glBindVertexArray(g.marked_vao);
        glBufferData(GL_ELEMENT_ARRAY_BUFFER, GLsizeiptr(l.marked_count * 12), l.marked, GL_DYNAMIC_DRAW);
        g.marked = GLsizei(l.marked_count * 3);
        glBindVertexArray(0);
        // the same solid can be there twice
        uint64_t key = l.geometry;
        while (now.count(key)) ++key;
        now[key] = g;
        s_layers.push_back(key);
    }
    for (auto &old : s_gpu) drop(old.second);
    s_gpu = std::move(now);
    uint64_t     n = 0;
    const float *ghost = cad_scene_ghost(scene, &n);
    s_ghost.assign(ghost, ghost + n * 3);
    cad_scene_free(scene);
}

void color(GLuint program, const ColorRGBA &c) { glUniform4f(glGetUniformLocation(program, "uniform_color"), c.r(), c.g(), c.b(), c.a()); }

void lit(const Eigen::Matrix4f &view, const Eigen::Matrix4f &proj)
{
    const Eigen::Matrix4f id = Eigen::Matrix4f::Identity();
    const Eigen::Matrix3f normal = view.block<3, 3>(0, 0).inverse().transpose();
    glUseProgram(s_lit);
    glUniformMatrix4fv(glGetUniformLocation(s_lit, "view_model_matrix"), 1, GL_FALSE, view.data());
    glUniformMatrix4fv(glGetUniformLocation(s_lit, "projection_matrix"), 1, GL_FALSE, proj.data());
    glUniformMatrix4fv(glGetUniformLocation(s_lit, "model_matrix"), 1, GL_FALSE, id.data());
    glUniformMatrix3fv(glGetUniformLocation(s_lit, "view_normal_matrix"), 1, GL_FALSE, normal.data());
    glUniform1f(glGetUniformLocation(s_lit, "sinking_z"), -1e9f);
}

// ---- to the plate and back (engine thread) ----

const char *LINK = "design ";

std::string link_text(uint32_t design, uint32_t body, const Transform3d &t)
{
    std::ostringstream s;
    s.imbue(std::locale::classic());
    s.precision(17);
    s << LINK << design << ' ' << body;
    for (int r = 0; r < 3; ++r) for (int c = 0; c < 4; ++c) s << ' ' << t.matrix()(r, c);
    return s.str();
}
bool read_link(const std::string &text, uint32_t &design, uint32_t &body, Transform3d &t)
{
    if (text.rfind(LINK, 0) != 0) return false;
    std::istringstream s(text.substr(strlen(LINK)));
    s.imbue(std::locale::classic());
    s >> design >> body;
    t = Transform3d::Identity();
    for (int r = 0; r < 3; ++r) for (int c = 0; c < 4; ++c) s >> t.matrix()(r, c);
    return bool(s) && design > 0 && t.matrix().allFinite() && std::abs(t.matrix().determinant()) > 1e-12;
}

TriangleMesh mesh_of(const CadPlate *plate, uint32_t i, uint32_t &body, std::string &name)
{
    const char *n = ""; const float *c = nullptr; const uint32_t *t = nullptr; uint64_t cn = 0, tn = 0;
    cad_plate_part(plate, i, &body, &n, &c, &cn, &t, &tn);
    indexed_triangle_set its;
    its.vertices.reserve(cn);
    for (uint64_t k = 0; k < cn; ++k) its.vertices.emplace_back(c[3 * k], c[3 * k + 1], c[3 * k + 2]);
    its.indices.reserve(tn);
    for (uint64_t k = 0; k < tn; ++k) its.indices.emplace_back(int(t[3 * k]), int(t[3 * k + 1]), int(t[3 * k + 2]));
    name = n;
    return TriangleMesh(std::move(its));
}

// gives an object the mesh of the design; its place, colors and settings stay
void replace_mesh(ModelObject &o, TriangleMesh mesh, const Transform3d &to_object, const std::string &name)
{
    mesh.transform(to_object, true);
    ModelVolume *v = o.add_volume(std::move(mesh), false);
    v->name = name;
    // the settings and the color of its first solid part
    for (size_t i = 0; i + 1 < o.volumes.size(); ++i) if (o.volumes[i]->is_model_part()) { v->config.assign_config(o.volumes[i]->config); break; }
    // supports, modifiers and other extras of the object stay; its solid parts are now this one
    for (size_t i = o.volumes.size() - 1; i-- > 0;) if (o.volumes[i]->is_model_part()) o.delete_volume(i);
    o.sort_volumes(true);
    o.invalidate_bounding_box();
    o.ensure_on_bed();
}

// "original": the model as it came, in place of what was made of it; the design is left, and undo in the design tool leads back to it
json print(const json &a)
{
    const bool original = a.value("original", false);
    char     *error = nullptr;
    CadPlate *plate = cad_plate(original, &error);
    if (!plate) {
        const json e = answer(error);
        throw CommandError(e.value("msg", "There is no part yet."));
    }
    std::unique_ptr<CadPlate, void (*)(CadPlate *)> guard(plate, cad_plate_free);
    Plater &p = Plater::get();
    Model  &model = p.model();
    p.take_snapshot("Design");
    Link &own = link();
    uint64_t size = 0;
    if (!original) {
        uint8_t *shelf = cad_shelve(reinterpret_cast<const uint8_t *>(model.cad_recipe.data()), model.cad_recipe.size(), &own.design, &size);
        model.cad_recipe.assign(reinterpret_cast<const char *>(shelf), size);
        cad_bytes_free(shelf, size);
    }

    int  first = -1;
    Link last;
    bool edited = false;
    Instances added;   // new objects
    for (uint32_t i = 0; i < cad_plate_parts(plate); ++i) {
        uint32_t     body = 0;
        std::string  name;
        TriangleMesh mesh = mesh_of(plate, i, body, name);
        int          at = -1;
        Transform3d  to_object = Transform3d::Identity();
        for (size_t k = 0; k < model.objects.size() && at < 0; ++k) {
            uint32_t d = 0, b = 0;
            Transform3d t;
            if (read_link(model.objects[k]->module_name, d, b, t) && own.design && d == own.design && b == body) { at = int(k); to_object = t; }
        }
        // the object this design was made from
        if (at < 0 && !edited && own.object.valid())
            for (size_t k = 0; k < model.objects.size(); ++k) if (model.objects[k]->id() == own.object) { at = int(k); to_object = own.to_object; }
        if (at >= 0) {
            edited = true;
            replace_mesh(*model.objects[at], std::move(mesh), to_object, name);
        } else {
            // as it lies in the design; all of them together find a free place below
            const Vec3d low = mesh.bounding_box().min, middle = mesh.bounding_box().center();
            Model       fresh;
            ModelObject *o = fresh.add_object();
            o->name = name;
            o->add_volume(std::move(mesh))->name = name;
            o->center_around_origin();
            o->add_instance()->set_offset(Vec3d(middle.x(), middle.y(), 0));
            at = int(load_model_objects({o}, false, true).front());
            added.emplace_back(at, 0);
            to_object = Transform3d::Identity();
            to_object.translate(model.objects[at]->raw_mesh_bounding_box().min - low);
        }
        model.objects[at]->module_name = original ? std::string() : link_text(own.design, body, to_object);
        if (first < 0) {
            first = at;
            last = {own.design, original ? model.objects[at]->id() : ObjectID(), to_object, on_shelf(model, own.design)};
        }
    }
    own = last;
    if (original) say({{"do", "new"}});
    if (!added.empty()) place_added({added});
    p.update_plates();
    p.changed();
    return Core::get().call("selection.set", {{"items", json::array({{{"obj", first}, {"inst", -1}, {"vol", -1}}})}, {"add", false}});
}

// opens the selected object for editing: its design if it has one, else its mesh as it stands on the plate
json edit(const json &a)
{
    start();
    Model    &model = Plater::get().model();
    const int i = a.value("obj", -1);
    if (i < 0 || i >= int(model.objects.size())) throw CommandError("Select a part first.");
    ModelObject &o = *model.objects[i];
    uint32_t     design = 0, body = 0;
    Transform3d  t;
    const bool   linked = read_link(o.module_name, design, body, t);
    // it was left in the middle of the work: go on with that
    const Link  &own = link();
    if ((linked ? own.design == design && own.print == on_shelf(model, design) : own.object.valid() && own.object == o.id()) && !say({{"do", "show"}}).value("empty", true)) {
        say({{"do", "disarm"}});
        return say({{"do", "act"}, {"what", "deselect"}});
    }
    if (linked && cad_unshelve(reinterpret_cast<const uint8_t *>(model.cad_recipe.data()), model.cad_recipe.size(), design)) {
        link() = Link{design, ObjectID(), Transform3d::Identity(), on_shelf(model, design)};
        return say({{"do", "show"}});
    }
    TriangleMesh mesh = o.raw_mesh();
    if (o.instances.empty() || mesh.empty()) throw CommandError("This part has no surface to work on.");
    Transform3d turn = o.instances.front()->get_transformation().get_matrix_no_offset();
    mesh.transform(turn, true);
    const BoundingBoxf3 b = mesh.bounding_box();
    // it stands on the ground, around the middle, like a part that was made here
    Transform3d place = Transform3d::Identity();
    place.translate(Vec3d(-b.center().x(), -b.center().y(), -b.min.z()));
    mesh.transform(place, true);
    say({{"do", "new"}});
    link() = Link{0, o.id(), (place * turn).inverse()};
    static_assert(sizeof(stl_vertex) == 12 && sizeof(stl_triangle_vertex_indices) == 12);
    json about = {{"name", o.name}, {"page", a.value("page", "")}, {"license", a.value("license", "")}, {"unit", "mm"}};
    for (const char *k : {"repair", "find_faces", "unit", "tolerance"}) if (a.contains(k)) about[k] = a[k];
    cad_open(reinterpret_cast<const float *>(mesh.its.vertices.data()), mesh.its.vertices.size(), reinterpret_cast<const uint32_t *>(mesh.its.indices.data()), mesh.its.indices.size(), about.dump().c_str());
    return say({{"do", "show"}});
}

// a file goes straight into the open design, read by the slicer's own readers
json open_file(const json &a)
{
    start();
    const std::string path = str_arg(a, "path");
    static const char *const KINDS[] = {".stl", ".obj", ".3mf", ".amf", ".step", ".stp"};
    if (std::none_of(std::begin(KINDS), std::end(KINDS), [&](const char *k) { return boost::iends_with(path, k); }))
        throw CommandError("This is not a file with a model. It can be an STL, 3MF, OBJ, AMF or STEP file.");
    Model model = read_model(path);
    TriangleMesh mesh = model.mesh();
    if (mesh.empty()) throw CommandError("This file has no surface to work on.");
    const BoundingBoxf3 b = mesh.bounding_box();
    mesh.translate(Vec3f(float(-b.center().x()), float(-b.center().y()), float(-b.min.z())));
    json about = {{"name", a.value("name", std::string("Model"))}};
    for (const char *k : {"repair", "find_faces", "unit", "tolerance", "page", "license"}) if (a.contains(k)) about[k] = a[k];
    cad_open(reinterpret_cast<const float *>(mesh.its.vertices.data()), mesh.its.vertices.size(), reinterpret_cast<const uint32_t *>(mesh.its.indices.data()), mesh.its.indices.size(), about.dump().c_str());
    return say({{"do", "show"}});
}

Commands reg({{"cad.print", print}, {"cad.edit", edit}, {"cad.open_file", open_file}});

// not on the engine thread: the design tool answers while the slicer works
PureCommands pure({
    {"cad.call", [](const json &a) { start(); return say(a); }},
    // the 3D view shows the design (on) or the plate
    {"cad.view", [](const json &a) {
        start();
        const bool on = a.value("on", false);
        if (on != s_on.exchange(on)) Viewport::get().set_design(on);
        return json(nullptr);
    }},
});

} // namespace

namespace cad_view {

bool on() { return s_on; }

void project_closed()
{
    s_links.clear();
}

void project_opened(Model &into, const Model &from, const std::vector<size_t> &objects)
{
    if (into.cad_recipe.empty()) {
        into.cad_recipe = from.cad_recipe;
        return;
    }
    // two projects in one: numbers of designs would get mixed up, so these objects are edited as meshes from now on
    for (size_t i : objects) if (into.objects[i]->module_name.rfind(LINK, 0) == 0) into.objects[i]->module_name.clear();
}

bool touch(const Camera &cam, int phase, double px, double py)
{
    Vec3d o, d;
    cam.ray(px, py, o, d);
    const double ray[8] = {o.x(), o.y(), o.z(), d.x(), d.y(), d.z(), Gizmos::get().inv_zoom(cam) * Gizmos::get().ui_scale(), cam.distance};
    return cad_touch(phase, ray) != 0;
}

bool box(double low[3], double high[3])
{
    json s = say({{"do", "show"}});
    if (s["size"].is_null()) return false;
    for (int i = 0; i < 3; ++i) { low[i] = s["low"][i]; high[i] = s["high"][i]; }
    return true;
}

void draw(const Camera &cam, const Eigen::Matrix4f &view, const Eigen::Matrix4f &proj)
{
    upload();
    const LookColors      look = look_colors();
    const Eigen::Matrix4f vp = proj * view;
    // the ground: lines every 10 mm, bold ones every 50, finer ones when one is close
    {
        const double       step = cam.distance < 60 ? 1 : cam.distance > 900 ? 100 : 10;
        const int          n = 20;
        std::vector<float> thin, bold;
        for (int i = -n; i <= n; ++i) {
            std::vector<float> &l = i % 5 == 0 ? bold : thin;
            const float v = float(i * step), e = float(n * step);
            l.insert(l.end(), {v, -e, 0.f, v, e, 0.f, -e, v, 0.f, e, v, 0.f});
        }
        gl_draw_flat(thin, GL_LINES, vp, look.grid);
        gl_draw_flat(bold, GL_LINES, vp, look.grid_bold);
    }
    glEnable(GL_POLYGON_OFFSET_FILL);
    lit(view, proj);
    glPolygonOffset(1.f, 1.f);
    color(s_lit, look.model);
    for (uint64_t k : s_layers) { glBindVertexArray(s_gpu[k].vao); glDrawElements(GL_TRIANGLES, s_gpu[k].triangles, GL_UNSIGNED_INT, nullptr); }
    // what is selected, on top of the same surface
    glPolygonOffset(0.5f, 0.5f);
    const ColorRGBA &m = look.model, &s = look.select;
    color(s_lit, ColorRGBA(m.r() * 0.72f + s.r() * 0.28f, m.g() * 0.72f + s.g() * 0.28f, m.b() * 0.72f + s.b() * 0.28f, 1.f));
    for (uint64_t k : s_layers) if (s_gpu[k].marked > 0) { glBindVertexArray(s_gpu[k].marked_vao); glDrawElements(GL_TRIANGLES, s_gpu[k].marked, GL_UNSIGNED_INT, nullptr); }
    glDisable(GL_POLYGON_OFFSET_FILL);
    glUseProgram(s_flat);
    glUniformMatrix4fv(glGetUniformLocation(s_flat, "mvp"), 1, GL_FALSE, vp.data());
    color(s_flat, look.ground);
    glLineWidth(1.5f * Gizmos::get().ui_scale());
    for (uint64_t k : s_layers) { glBindVertexArray(s_gpu[k].lines_vao); glDrawArrays(GL_LINES, 0, s_gpu[k].lines); }
    glBindVertexArray(0);
    if (!s_ghost.empty()) {   // the outline of a cutter shows through the part
        glDisable(GL_DEPTH_TEST);
        gl_draw_flat(s_ghost, GL_LINES, vp, look.select, 1.5f * Gizmos::get().ui_scale());
        glEnable(GL_DEPTH_TEST);
    }
}

} // namespace cad_view
} // namespace orca
