#include "CadView.hpp"

#include <GLES3/gl3.h>
#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <map>
#include <set>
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
#include "Preview.hpp"
#include "Shaders.hpp"
#include "Viewport.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include "libslic3r/Utils.hpp"

using namespace Slic3r;

namespace orca {
namespace {

std::atomic<bool> s_on{false};
std::atomic<bool> s_started{false};
std::atomic<int64_t> s_drawn{-1};   // the scene that was drawn last, for the page: it asks until that is the latest one
// The same for the place where the part is cut open, which is no matter of the scene: a number for each place, and the one drawn last.
std::atomic<int64_t> s_cut_drawn{0};
int64_t cut_number(double plane[4], bool &cut)
{
    static std::mutex            lock;
    static std::array<double, 5> last{};
    static int64_t               number = 0;
    std::lock_guard<std::mutex>  l(lock);
    std::array<double, 5>        now{};
    cut = cad_section(now.data()) != 0;
    now = cut ? std::array<double, 5>{now[0], now[1], now[2], now[3], 1.} : std::array<double, 5>{};
    std::copy_n(now.begin(), 4, plane);
    if (now != last) { last = now; ++number; }
    return number;
}
// where a design belongs on the plate (engine thread)
struct Link
{
    uint32_t    design{0};   // its number on the shelf of the open project, 0: not there yet
    ObjectID    object;      // the object it was made from, and what takes the design to its coordinates
    Transform3d to_object{Transform3d::Identity()};
    std::vector<ObjectID> volumes;   // the parts of an object that has several, by the number they were opened with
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
// the words are filled in here, so that every caller shows a whole sentence
std::string sentence(const json &error)
{
    std::string m = error.value("msg", "");
    int         n = 1;
    for (const json &a : error.value("args", json::array())) {
        const std::string gap = "%" + std::to_string(n++) + "%";
        for (size_t p; (p = m.find(gap)) != std::string::npos;) m.replace(p, gap.size(), a.get<std::string>());
    }
    return m;
}
std::mutex s_eye_lock;
Vec3d      s_eye{100, -300, 200};   // where the last picture was seen from
json say(const json &given)
{
    json command = given;
    if (command.value("do", "") == "section" && !command.contains("eye")) {   // cut open on the side one looks from
        std::lock_guard<std::mutex> lock(s_eye_lock);
        command["eye"] = {s_eye.x(), s_eye.y(), s_eye.z()};
    }
    json j = answer(cad_call(command.dump(-1, ' ', false, json::error_handler_t::replace).c_str()));
    if (j.contains("error")) throw CommandError(sentence(j["error"]));
    json &r = j["ok"];
    if (r.is_object() && r.contains("scene")) {
        double plane[4];
        bool   cut;
        r["drawn"]     = s_drawn.load();
        r["cut"]       = cut_number(plane, cut);
        r["cut_drawn"] = s_cut_drawn.load();
    }
    return r;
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

struct Gpu { GLuint vao{0}, vbo{0}, ibo{0}, lines_vao{0}, lines_vbo{0}, marked_vao{0}, marked_ibo{0}, light_vao{0}, light_ibo{0}; bool glows{false}; GLsizei triangles{0}, marked{0}, lines{0}, light{0}; uint32_t tint{0}; };
constexpr GLsizei MANY = 120000;            // corners of edges that are left out of the light picture
constexpr size_t  TRIANGLES_A_LINE = 16;    // the pace counts in lines of the preview, which take as long as so many triangles of a part
// what was added to an opened model and what was taken away; blue and orange can be told apart by everybody (CadPage.kt shows the same)
const ColorRGBA TINTS[] = {{}, {0.20f, 0.56f, 0.90f, 1.f}, {0.93f, 0.49f, 0.16f, 1.f}};
ColorRGBA tint(uint32_t t, const ColorRGBA &usual)
{
    if (t >> 24) return {float(t >> 16 & 255) / 255.f, float(t >> 8 & 255) / 255.f, float(t & 255) / 255.f, 1.f};
    return t == 1 || t == 2 ? TINTS[t] : usual;
}
std::map<uint64_t, Gpu> s_gpu;
std::vector<uint64_t>   s_layers;
std::vector<float>      s_ghost;
uint64_t                s_scene{~uint64_t(0)};
unsigned                s_context{0};
GLuint                  s_lit{0}, s_flat{0}, s_glow{0}, s_cut{0};
// a lithophane with a warm lamp behind it: as bright as its corners say, with a little light from the front so that it keeps its shape
const char *GLOW_VS = R"(#version 300 es
layout(location = 0) in vec3 v_position; layout(location = 1) in vec3 v_normal; layout(location = 2) in float v_glow;
uniform mat4 mvp; out float glow; out float side;
void main() { glow = v_glow; side = v_normal.y; gl_Position = mvp * vec4(v_position, 1.0); })";
const char *GLOW_FS = R"(#version 300 es
precision mediump float;
in float glow; in float side; out vec4 color;
void main() { color = vec4(glow * vec3(1.0, 0.95, 0.84) + (1.0 - glow) * vec3(0.10, 0.085, 0.07) * (1.0 - 0.6 * side), 1.0); })";

// The part cut open at a plane. What lies in front of the plane is left out; where the inside of a wall is the first thing seen behind it, the plane runs
// through solid material there, so that place gets the color of the cut, hatched. Nothing has to be computed for it, whatever the size of the part.
const char *CUT_VS = R"(#version 300 es
precision highp float;
layout(location = 0) in vec3 v_position; layout(location = 1) in vec3 v_normal;
uniform mat4 view_model_matrix; uniform mat4 projection_matrix; uniform mat3 view_normal_matrix;
out vec3 at; out vec3 seen; out vec3 normal;
void main() {
    at = v_position; normal = view_normal_matrix * v_normal;
    vec4 p = view_model_matrix * vec4(v_position, 1.0);
    seen = p.xyz; gl_Position = projection_matrix * p;
})";
const char *CUT_FS = R"(#version 300 es
precision highp float;
uniform vec4 uniform_color; uniform vec4 line_color;
uniform vec4 plane;       // not seen: dot(plane.xyz, p) > plane.w
uniform vec4 eye;         // w 1: where it is, w 0: the direction it looks in
uniform vec4 hatch;       // the direction across the lines, and from one to the next
uniform float pixel;      // millimeters
uniform int what;         // 0 surfaces, 1 edges, 2 the cut
in vec3 at; in vec3 seen; in vec3 normal; out vec4 color;
void main() {
    float over = dot(plane.xyz, at) - plane.w, slope = length(vec2(dFdx(over), dFdy(over)));
    if (over > 1e-4) discard;
    if (what == 1) { color = uniform_color; return; }
    // the line around the cut: where a wall meets the plane (one that lies almost in it has none)
    bool edge = -over < 1.3 * slope && slope > 0.03 * pixel;
    if (what == 0) {
        vec3 n = normalize(normal);
        float top = max(dot(n, vec3(-0.4574957, 0.4574957, 0.7624929)), 0.0), front = max(dot(n, vec3(0.6985074, 0.1397015, 0.6985074)), 0.0);
        float shine = 0.075 * pow(max(dot(-normalize(seen), reflect(-vec3(-0.4574957, 0.4574957, 0.7624929), n)), 0.0), 20.0);
        color = vec4(uniform_color.rgb * (0.3 + 0.48 * top + 0.18 * front) + shine, 1.0);
    } else {
        vec3 way = eye.w > 0.5 ? at - eye.xyz : eye.xyz;
        vec3 q = at - way * (over / dot(plane.xyz, way));
        float u = dot(hatch.xyz, q) / hatch.w, away = abs(fract(u) - 0.5) * hatch.w / pixel;
        color = vec4(mix(mix(uniform_color.rgb, line_color.rgb, 0.45), uniform_color.rgb, smoothstep(0.3, 1.3, away)), 1.0);
    }
    if (edge) color = vec4(line_color.rgb, 1.0);
    if (what == 2) color.a = 0.0;   // the mark of the cut: see draw_cut_open
})";

void drop(Gpu &g)
{
    const GLuint b[] = {g.vbo, g.ibo, g.lines_vbo, g.marked_ibo, g.light_ibo}, a[] = {g.vao, g.lines_vao, g.marked_vao, g.light_vao};   // (0 is ignored)
    glDeleteBuffers(5, b);
    glDeleteVertexArrays(4, a);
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
        s_glow = gl::program(GLOW_VS, GLOW_FS);
        s_cut = gl::program(CUT_VS, CUT_FS);
        cad_view::pace().renderer(drawn_by_processor());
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
            g.glows = l.glow != nullptr;
            glBufferData(GL_ARRAY_BUFFER, 2 * size + (g.glows ? size / 3 : 0), nullptr, GL_STATIC_DRAW);
            if (g.glows) glBufferSubData(GL_ARRAY_BUFFER, 2 * size, size / 3, l.glow);
            glBufferSubData(GL_ARRAY_BUFFER, 0, size, l.corners);
            glBufferSubData(GL_ARRAY_BUFFER, size, size, l.normals);
            glBindVertexArray(g.vao);
            attributes(g.vbo, size);
            if (g.glows) { glEnableVertexAttribArray(2); glVertexAttribPointer(2, 1, GL_FLOAT, GL_FALSE, 0, reinterpret_cast<void *>(2 * size)); }
            glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, g.ibo);
            glBufferData(GL_ELEMENT_ARRAY_BUFFER, GLsizeiptr(l.triangle_count * 12), l.triangles, GL_STATIC_DRAW);
            glBindVertexArray(g.marked_vao);
            attributes(g.vbo, size);
            glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, g.marked_ibo);
            if (l.light_count > 0) {
                glGenVertexArrays(1, &g.light_vao);
                glGenBuffers(1, &g.light_ibo);
                glBindVertexArray(g.light_vao);
                attributes(g.vbo, size);
                glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, g.light_ibo);
                glBufferData(GL_ELEMENT_ARRAY_BUFFER, GLsizeiptr(l.light_count * 12), l.light, GL_STATIC_DRAW);
                g.light = GLsizei(l.light_count * 3);
            }
            glBindVertexArray(g.lines_vao);
            glBindBuffer(GL_ARRAY_BUFFER, g.lines_vbo);
            glBufferData(GL_ARRAY_BUFFER, GLsizeiptr(l.line_points * 12), l.lines, GL_STATIC_DRAW);
            glEnableVertexAttribArray(0);
            glVertexAttribPointer(0, 3, GL_FLOAT, GL_FALSE, 0, nullptr);
            g.triangles = GLsizei(l.triangle_count * 3);
            g.tint = l.tint;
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

// The picture with few triangles: of the layers that have one, and without the edges when those are very many, too.
bool       s_light{false};
void surfaces(const Gpu &g)
{
    const bool few = s_light && g.light > 0;
    glBindVertexArray(few ? g.light_vao : g.vao);
    glDrawElements(GL_TRIANGLES, few ? g.light : g.triangles, GL_UNSIGNED_INT, nullptr);
}
void selected(const Gpu &g)
{
    if (g.marked == 0) return;
    if (g.marked == g.triangles) return surfaces(g);   // the whole part: with as few triangles as the part itself
    glBindVertexArray(g.marked_vao);
    glDrawElements(GL_TRIANGLES, g.marked, GL_UNSIGNED_INT, nullptr);
}
void edges(const Gpu &g)
{
    if (s_light && g.lines > MANY) return;
    glBindVertexArray(g.lines_vao);
    glDrawArrays(GL_LINES, 0, g.lines);
}

// The layers cut open at this plane: surfaces that look at the eye, what is selected, then the insides of the walls as the cut, and the edges. Whatever
// is seen lies behind the plane, so on the cut no edge can be seen: it leaves its mark in the alpha of the picture, and the edges are drawn by that. A picture
// without alpha has the edges before the cut, which then covers those that lie on its walls by being a hair closer.
void draw_cut_open(const Camera &cam, const Eigen::Matrix4f &view, const Eigen::Matrix4f &proj, const double plane[4], const LookColors &look, const ColorRGBA &marked)
{
    const Eigen::Matrix3f normal = view.block<3, 3>(0, 0).inverse().transpose();
    const Eigen::Matrix4f back = view.inverse();
    const bool            flat = std::abs(proj(3, 3)) > 0.5f;   // no perspective
    const Eigen::Vector3f eye = flat ? Eigen::Vector3f(-back.block<3, 1>(0, 2)) : Eigen::Vector3f(back.block<3, 1>(0, 3));
    const Eigen::Vector3f out = Eigen::Vector3d(plane[0], plane[1], plane[2]).cast<float>();
    const float           pixel = float(Gizmos::get().inv_zoom(cam));
    // as far apart as about 9 points, in steps of two, so that the lines stay where they are while one comes closer
    const float           gap = std::exp2(std::round(std::log2(9.f * pixel * Gizmos::get().ui_scale())));
    const auto            at = [](const char *name) { return glGetUniformLocation(s_cut, name); };
    const auto            use = [&](const ColorRGBA &c) { glUniform4f(at("uniform_color"), c.r(), c.g(), c.b(), 1.f); };
    const auto            pass = [&](int what, float closer) {
        Eigen::Matrix4f p = proj;
        p.row(2) -= closer * proj.row(3);
        glUniformMatrix4fv(at("projection_matrix"), 1, GL_FALSE, p.data());
        glUniform1i(at("what"), what);
    };
    glUseProgram(s_cut);
    glUniformMatrix4fv(at("view_model_matrix"), 1, GL_FALSE, view.data());
    glUniformMatrix3fv(at("view_normal_matrix"), 1, GL_FALSE, normal.data());
    glUniform4f(at("plane"), out.x(), out.y(), out.z(), float(plane[3]));
    glUniform4f(at("eye"), eye.x(), eye.y(), eye.z(), flat ? 0.f : 1.f);
    glUniform1f(at("pixel"), pixel);
    glUniform4f(at("line_color"), look.ground.r(), look.ground.g(), look.ground.b(), 1.f);
    glEnable(GL_CULL_FACE); glFrontFace(GL_CCW); glCullFace(GL_BACK);
    pass(0, 0.f);
    for (uint64_t k : s_layers) { use(tint(s_gpu[k].tint, look.model)); surfaces(s_gpu[k]); }
    glDepthFunc(GL_LEQUAL);
    use(marked);
    for (uint64_t k : s_layers) selected(s_gpu[k]);
    const auto edge_lines = [&] {
        pass(1, 2e-5f);
        use(look.ground);
        glLineWidth(1.5f * Gizmos::get().ui_scale());
        for (uint64_t k : s_layers) edges(s_gpu[k]);
    };
    GLint alpha = 0;
    glGetIntegerv(GL_ALPHA_BITS, &alpha);
    if (alpha == 0) edge_lines();
    // across the lines: aslant in the plane, for the next part to the other side
    const Eigen::Vector3f a = (std::abs(out.z()) > 0.9f ? Eigen::Vector3f::UnitX() : Eigen::Vector3f::UnitZ()).cross(out).normalized(), b = out.cross(a);
    pass(2, alpha == 0 ? 4e-5f : 0.f);
    glCullFace(GL_FRONT);
    int n = 0;
    for (uint64_t k : s_layers) {
        const ColorRGBA       c = tint(s_gpu[k].tint, look.model);
        const Eigen::Vector3f h = (a + (n % 2 ? -b : b)).normalized();
        glUniform4f(at("hatch"), h.x(), h.y(), h.z(), gap * (n % 4 < 2 ? 1.f : 1.5f));
        use({0.55f * c.r() + 0.45f, 0.55f * c.g() + 0.42f, 0.55f * c.b() + 0.36f, 1.f});
        surfaces(s_gpu[k]);
        ++n;
    }
    glCullFace(GL_BACK);
    glDisable(GL_CULL_FACE);
    if (alpha > 0) {
        glEnable(GL_BLEND);
        glBlendFuncSeparate(GL_DST_ALPHA, GL_ONE_MINUS_DST_ALPHA, GL_ZERO, GL_ONE);
        edge_lines();
        glDisable(GL_BLEND);
        // the marks go: the picture is solid everywhere
        GLfloat clear[4];
        glGetFloatv(GL_COLOR_CLEAR_VALUE, clear);
        glColorMask(GL_FALSE, GL_FALSE, GL_FALSE, GL_TRUE);
        glClearColor(0.f, 0.f, 0.f, 1.f);
        glClear(GL_COLOR_BUFFER_BIT);
        glColorMask(GL_TRUE, GL_TRUE, GL_TRUE, GL_TRUE);
        glClearColor(clear[0], clear[1], clear[2], clear[3]);
    }
    glDepthFunc(GL_LESS);
    glBindVertexArray(0);
}

// ---- to the plate and back (engine thread) ----

const char *LINK = "design ";

using Moves = std::map<uint32_t, Transform3d>;   // how each part of a design was moved as a whole when its mesh was made
using Kept  = std::set<uint32_t>;                // parts that are still what was opened: a text stays one that can be typed

void write_matrix(std::ostream &s, const Transform3d &t) { for (int r = 0; r < 3; ++r) for (int c = 0; c < 4; ++c) s << ' ' << t.matrix()(r, c); }
Transform3d read_matrix(std::istream &s)
{
    Transform3d t = Transform3d::Identity();
    for (int r = 0; r < 3; ++r) for (int c = 0; c < 4; ++c) s >> t.matrix()(r, c);
    return t;
}
bool usable(const Transform3d &t) { return t.matrix().allFinite() && std::abs(t.matrix().determinant()) > 1e-12; }

std::string link_text(uint32_t design, const std::vector<uint32_t> &bodies, const Transform3d &t, const Moves &moves, const Kept &kept)
{
    std::ostringstream s;
    s.imbue(std::locale::classic());
    s.precision(17);
    s << LINK << design << ' ' << (bodies.empty() ? 0 : bodies.front());
    write_matrix(s, t);
    // an object of several parts: which body each of them is, in their order
    if (bodies.size() > 1) { s << " parts"; for (uint32_t b : bodies) s << ' ' << b; }
    for (const auto &[body, m] : moves) if (std::count(bodies.begin(), bodies.end(), body) && !m.isApprox(Transform3d::Identity(), 1e-9)) { s << " moved " << body; write_matrix(s, m); }
    if (!kept.empty()) { s << " kept"; for (uint32_t b : kept) s << ' ' << b; }
    return s.str();
}
bool read_link(const std::string &text, uint32_t &design, std::vector<uint32_t> &bodies, Transform3d &t, Moves *moves = nullptr, Kept *kept = nullptr)
{
    if (text.rfind(LINK, 0) != 0) return false;
    std::istringstream s(text.substr(strlen(LINK)));
    s.imbue(std::locale::classic());
    uint32_t body = 0;
    s >> design >> body;
    t = read_matrix(s);
    const bool good = bool(s) && design > 0 && usable(t);
    bodies = {body};
    std::vector<std::string> words;
    for (std::string w; s >> w;) words.push_back(w);
    for (size_t i = 0; i < words.size();) {
        const std::string kind = words[i++];
        size_t end = i;
        while (end < words.size() && words[end] != "parts" && words[end] != "moved" && words[end] != "kept") ++end;
        std::ostringstream one;
        for (; i < end; ++i) one << words[i] << ' ';
        std::istringstream in(one.str());
        in.imbue(std::locale::classic());
        if (kind == "parts") { bodies.clear(); for (uint32_t b; in >> b;) bodies.push_back(b); }
        if (kind == "kept" && kept) for (uint32_t b; in >> b;) kept->insert(b);
        uint32_t b = 0;
        if (kind == "moved" && in >> b) { const Transform3d m = read_matrix(in); if (in && usable(m) && moves) (*moves)[b] = m; }
    }
    return good && !bodies.empty();
}

// one part of the design, on its way to the plate
struct Piece
{
    uint32_t     body{0}, key{0};
    bool         same{false};   // nothing was done to it since it was opened
    std::string  name;
    TriangleMesh mesh;
    Transform3d  moved{Transform3d::Identity()};   // as a whole, since it is in the design
};
Piece piece_of(const CadPlate *plate, uint32_t i)
{
    Piece       piece;
    const char *n = ""; const float *c = nullptr; const uint32_t *t = nullptr; uint64_t cn = 0, tn = 0; int32_t same = 0;
    cad_plate_part(plate, i, &piece.body, &n, &c, &cn, &t, &tn, &piece.key, &same);
    piece.same = same != 0;
    indexed_triangle_set its;
    its.vertices.reserve(cn);
    for (uint64_t k = 0; k < cn; ++k) its.vertices.emplace_back(c[3 * k], c[3 * k + 1], c[3 * k + 2]);
    its.indices.reserve(tn);
    for (uint64_t k = 0; k < tn; ++k) its.indices.emplace_back(int(t[3 * k]), int(t[3 * k + 1]), int(t[3 * k + 2]));
    double m[12];
    cad_plate_moved(plate, i, m);
    for (int k = 0; k < 12; ++k) piece.moved.matrix()(k / 4, k % 4) = m[k];
    piece.name = n;
    piece.mesh = TriangleMesh(std::move(its));
    return piece;
}

std::vector<size_t> solid_parts(const ModelObject &o)
{
    std::vector<size_t> parts;
    for (size_t i = 0; i < o.volumes.size(); ++i) if (o.volumes[i]->is_model_part()) parts.push_back(i);
    return parts;
}

// How much is painted, in square millimeters, by kind.
struct Painted
{
    static constexpr int         KINDS        = 5;
    static constexpr const char *NAMES[KINDS] = {"supports", "seam", "color", "fuzzy", "ironing"};
    double area[KINDS]{};
    // `larger`: the part was scaled since then, so that its volume is this many times what it was
    void add(const ModelVolume &v, double larger)
    {
        const FacetsAnnotation *facets[KINDS] = {&v.supported_facets, &v.seam_facets, &v.mmu_segmentation_facets, &v.fuzzy_skin_facets, &v.ironing_facets};
        const double            by        = std::pow(std::abs(larger), 2. / 3.);
        for (int k = 0; k < KINDS; ++k) {
            if (facets[k]->empty()) continue;
            const auto &used = facets[k]->get_data().used_states;
            for (size_t state = 1; state < used.size(); ++state) if (used[state]) area[k] += by * its_area(facets[k]->get_facets(v, EnforcerBlockerType(state)));
        }
    }
    static double its_area(const indexed_triangle_set &its)
    {
        double a = 0;
        for (const auto &t : its.indices) a += double((its.vertices[t[1]] - its.vertices[t[0]]).cross(its.vertices[t[2]] - its.vertices[t[0]]).norm()) / 2;
        return a;
    }
};

constexpr uint32_t GONE = UINT32_MAX;   // a part whose body is not in the design any more

// Gives the solid parts of an object the meshes of the design. `bodies`: which body each of them is, 0 none of the design.
// Place, colors and settings stay, and so do supports, modifiers and other extras. `untouched`: the parts are still the
// ones that were opened, so what nobody changed stays as it is, with everything painted on it.
// `before`: how the parts were moved when the meshes that are there now were made.
void put_into(ModelObject &o, std::vector<Piece *> pieces, std::vector<uint32_t> &bodies, const Transform3d &to_object, bool untouched, const Moves &before, Kept &kept, Painted &was, Painted &is)
{
    const std::vector<size_t> parts = solid_parts(o);
    std::vector<size_t>       gone;
    for (size_t n = 0; n < parts.size(); ++n) {
        const auto it = std::find_if(pieces.begin(), pieces.end(), [&](const Piece *x) { return x->body == bodies[n]; });
        if (it == pieces.end()) {
            if (bodies[n] != 0) gone.push_back(n);
            continue;
        }
        Piece &piece = **it;
        if (piece.same && (untouched || kept.count(piece.body))) { kept.insert(piece.body); continue; }
        kept.erase(piece.body);
        ModelVolume *old = o.volumes[parts[n]];
        piece.mesh.transform(to_object, true);
        ModelVolume *v = o.add_volume(std::move(piece.mesh), false);
        v->name = piece.name;
        v->config.assign_config(old->config);
        // painted supports, seams and colors go along with the part, and stay where the surface is still the same
        if (auto painted = old->save_painting()) {
            const auto        b    = before.find(piece.body);
            const Transform3d then = b == before.end() ? Transform3d::Identity() : b->second;
            painted->mesh.transform(to_object * piece.moved * then.inverse() * to_object.inverse() * old->get_matrix());
            v->restore_painting(painted);
            was.add(*old, piece.moved.linear().determinant() / then.linear().determinant());
            is.add(*v, 1);
        }
        std::swap(o.volumes[parts[n]], o.volumes.back());
        o.delete_volume(o.volumes.size() - 1);
    }
    for (size_t k = gone.size(); k-- > 0;) {
        if (solid_parts(o).size() < 2) break;
        o.delete_volume(parts[gone[k]]);
        bodies.erase(bodies.begin() + gone[k]);
    }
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

    std::vector<Piece> pieces;
    for (uint32_t i = 0; i < cad_plate_parts(plate); ++i) pieces.push_back(piece_of(plate, i));
    if (original) for (Piece &x : pieces) x.same = true;   // what was never changed is the original already
    // where each of them belongs: the object that is linked with this design, or the one it was opened from
    struct Target { int object; Transform3d to_object; std::vector<uint32_t> bodies; bool untouched; std::vector<Piece *> pieces; Moves moves; Kept kept; };
    Moves   moves;
    Painted was, is;
    bool    heights = false;
    for (const Piece &x : pieces) moves[x.body] = x.moved;
    std::vector<Target> targets;
    for (size_t k = 0; k < model.objects.size(); ++k) {
        const ModelObject          &o = *model.objects[k];
        const std::vector<size_t>   parts = solid_parts(o);
        uint32_t d = 0;
        Target   t{int(k), Transform3d::Identity(), {}, false, {}, {}, {}};
        if (read_link(o.module_name, d, t.bodies, t.to_object, &t.moves, &t.kept) && own.design && d == own.design) {
            if (t.bodies.size() != parts.size()) {   // parts were added or taken away on the plate: their names tell
                std::vector<uint32_t> now(parts.size(), 0);
                for (size_t n = 0; n < parts.size(); ++n)
                    for (const Piece &x : pieces) if (x.name == o.volumes[parts[n]]->name && std::count(t.bodies.begin(), t.bodies.end(), x.body)) now[n] = x.body;
                if (std::all_of(now.begin(), now.end(), [](uint32_t b) { return b == 0; }) && !now.empty()) now[0] = t.bodies.front();
                t.bodies = now;
            }
            targets.push_back(t);
        } else if (own.object.valid() && o.id() == own.object) {
            t = {int(k), own.to_object, std::vector<uint32_t>(parts.size(), 0), true, {}, {}, {}};
            if (own.volumes.size() > 1) {
                for (size_t n = 0; n < parts.size(); ++n)
                    for (size_t v = 0; v < own.volumes.size(); ++v) if (o.volumes[parts[n]]->id() == own.volumes[v]) {
                        t.bodies[n] = GONE;
                        for (const Piece &x : pieces) if (x.key == v + 1) t.bodies[n] = x.body;
                    }
            } else if (!parts.empty()) t.bodies[0] = pieces.front().body;
            targets.push_back(t);
        }
    }
    int       first = -1;
    Link      last;
    Instances added;   // new objects
    for (Piece &piece : pieces) {
        const auto mine = std::find_if(targets.begin(), targets.end(), [&](const Target &t) { return std::count(t.bodies.begin(), t.bodies.end(), piece.body) > 0; });
        if (mine != targets.end()) { mine->pieces.push_back(&piece); continue; }
        // as it lies in the design; all new ones together find a free place below
        const Vec3d low = piece.mesh.bounding_box().min, middle = piece.mesh.bounding_box().center();
        Model       fresh;
        ModelObject *o = fresh.add_object();
        o->name = piece.name;
        o->add_volume(std::move(piece.mesh))->name = piece.name;
        o->center_around_origin();
        o->add_instance()->set_offset(Vec3d(middle.x(), middle.y(), 0));
        const int at = int(load_model_objects({o}, false, true).front());
        added.emplace_back(at, 0);
        Transform3d to_object = Transform3d::Identity();
        to_object.translate(model.objects[at]->raw_mesh_bounding_box().min - low);
        model.objects[at]->module_name = original ? std::string() : link_text(own.design, {piece.body}, to_object, moves, {});
        if (first < 0) { first = at; last = {own.design, original ? model.objects[at]->id() : ObjectID(), to_object, {}, on_shelf(model, own.design)}; }
    }
    for (Target &t : targets) {
        if (t.pieces.empty()) continue;
        ModelObject &o = *model.objects[t.object];
        const double high = o.instances.empty() ? 0 : o.instance_bounding_box(0).size().z();
        put_into(o, t.pieces, t.bodies, t.to_object, t.untouched && !original, t.moves, t.kept, was, is);
        // layer heights drawn for another height: the slicer would leave them out without a word
        if (!o.layer_height_profile.empty() && !o.instances.empty() && std::abs(o.instance_bounding_box(0).size().z() - high) > 1e-3) {
            o.layer_height_profile.clear();
            heights = true;
        }
        o.module_name = original ? std::string() : link_text(own.design, t.bodies, t.to_object, moves, t.kept);
        if (first < 0 || added.empty() || first == added.front().first) {
            first = t.object;
            last = {own.design, original ? o.id() : ObjectID(), t.to_object, {}, on_shelf(model, own.design)};
            // undo in the design tool leads back to the parts by the number they were opened with
            const std::vector<size_t> parts = solid_parts(o);
            if (original && parts.size() > 1) {
                last.volumes.resize(parts.size());
                for (const Piece *x : t.pieces) for (size_t n = 0; n < parts.size(); ++n) if (t.bodies[n] == x->body && x->key > 0 && x->key <= parts.size()) last.volumes[x->key - 1] = o.volumes[parts[n]]->id();
            }
        }
    }
    own = last;
    if (original) say({{"do", "new"}});
    if (!added.empty()) place_added({added});
    p.update_plates();
    p.changed();
    json r = Core::get().call("selection.set", {{"items", json::array({{{"obj", first}, {"inst", -1}, {"vol", -1}}})}, {"add", false}});
    // what went with the surface it was painted on, as a part of all of it
    json lost = json::object();
    for (int k = 0; k < Painted::KINDS; ++k) if (was.area[k] > 0 && is.area[k] < 0.98 * was.area[k]) lost[Painted::NAMES[k]] = 1 - is.area[k] / was.area[k];
    r["paint_lost"] = lost;
    r["heights_lost"] = heights;
    return r;
}

// who made a model and what is allowed, as far as its file says it (3MF files of the model sites do)
struct Maker { std::string author, license; };
std::map<size_t, Maker> s_makers;   // by object, for models that were added to a project
Maker maker_of(const Model &m)
{
    Maker maker;
    if (m.design_info) maker.author = m.design_info->Designer;
    if (m.model_info) {
        const auto item = [&](const char *k) { const auto it = m.model_info->metadata_items.find(k); return it == m.model_info->metadata_items.end() ? std::string() : it->second; };
        maker.license = m.model_info->license;
        if (maker.license.empty()) maker.license = item("LicenseTerms");
        if (maker.author.empty()) maker.author = item("Designer");
    }
    return maker;
}

void open_mesh(const TriangleMesh &mesh, const json &about)
{
    static_assert(sizeof(stl_vertex) == 12 && sizeof(stl_triangle_vertex_indices) == 12);
    cad_open(reinterpret_cast<const float *>(mesh.its.vertices.data()), mesh.its.vertices.size(), reinterpret_cast<const uint32_t *>(mesh.its.indices.data()), mesh.its.indices.size(), about.dump(-1, ' ', false, json::error_handler_t::replace).c_str());
}

// opens the selected object for editing: its design if it has one, else its mesh as it stands on the plate
json edit(const json &a)
{
    start();
    Model    &model = Plater::get().model();
    const int i = a.value("obj", -1);
    if (i < 0 || i >= int(model.objects.size())) throw CommandError("Select a part first.");
    ModelObject &o = *model.objects[i];
    uint32_t              design = 0;
    std::vector<uint32_t> bodies;
    Transform3d           t;
    const bool            linked = read_link(o.module_name, design, bodies, t);
    // the user may have tapped "New part" since then
    const uint64_t sheet = a.value("sheet", uint64_t(0));
    if (sheet && say({{"do", "sheet"}, {"sheet", sheet}}).value("left", false)) return say({{"do", "show"}});
    // it was left in the middle of the work: go on with that
    const Link  &own = link();
    if ((linked ? own.design == design && own.print == on_shelf(model, design) : own.object.valid() && own.object == o.id()) && !say({{"do", "show"}}).value("empty", true)) {
        say({{"do", "disarm"}});
        return say({{"do", "act"}, {"what", "deselect"}});
    }
    const int found = linked ? cad_unshelve_on(reinterpret_cast<const uint8_t *>(model.cad_recipe.data()), model.cad_recipe.size(), design, sheet) : 0;
    if (found == 2) return say({{"do", "show"}});
    if (found == 1) {
        link() = Link{design, ObjectID(), Transform3d::Identity(), {}, on_shelf(model, design)};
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
    say({{"do", "new"}, {"sheet", sheet}, {"again", true}});
    link() = Link{0, o.id(), (place * turn).inverse()};
    json about = {{"name", o.name}, {"page", a.value("page", "")}, {"license", a.value("license", "")}, {"unit", "mm"}, {"sheet", sheet}};
    for (const char *k : {"repair", "find_faces", "tolerance"}) if (a.contains(k)) about[k] = a[k];
    // the file may say who made it and what is allowed
    const auto   known = s_makers.find(o.id().id);
    const Maker  maker = known != s_makers.end() ? known->second : maker_of(model);
    if (about["license"] == "") about["license"] = maker.license;
    about["author"] = maker.author;
    const std::vector<size_t> parts = solid_parts(o);
    if (parts.size() < 2) {
        open_mesh(mesh, about);
        return say({{"do", "show"}});
    }
    // several solid parts stay several: each at its place, with its name and its number
    for (size_t n = 0; n < parts.size(); ++n) {
        const ModelVolume &v = *o.volumes[parts[n]];
        TriangleMesh       one = v.mesh();
        one.transform(v.get_matrix(), true);
        one.transform(turn, true);
        one.transform(place, true);
        link().volumes.push_back(v.id());
        about["part"] = v.name.empty() ? "Part " + std::to_string(n + 1) : v.name;
        about["key"]  = n + 1;
        open_mesh(one, about);
    }
    return say({{"do", "show"}});
}

// a file goes straight into the open design, read by the slicer's own readers
json open_file(const json &a)
{
    start();
    const std::string path = str_arg(a, "path");
    // a flat drawing goes to the design tool as it is
    if (boost::iends_with(path, ".dxf") || boost::iends_with(path, ".svg"))
        return say({{"do", "open_drawing"}, {"path", path}, {"name", a.value("name", std::string())}, {"sheet", a.value("sheet", uint64_t(0))}, {"stage", a.value("stage", uint64_t(0))}});
    static const char *const KINDS[] = {".stl", ".obj", ".3mf", ".amf", ".step", ".stp"};
    if (std::none_of(std::begin(KINDS), std::end(KINDS), [&](const char *k) { return boost::iends_with(path, k); }))
        throw CommandError("This is not a file one can work on here. It can be a model (STL, 3MF, OBJ, AMF, STEP) or a drawing (DXF, SVG).");
    Model model = read_model(path);
    TriangleMesh mesh = model.mesh();
    if (mesh.empty()) throw CommandError("This file has no surface to work on.");
    const BoundingBoxf3 b = mesh.bounding_box();
    mesh.translate(Vec3f(float(-b.center().x()), float(-b.center().y()), float(-b.min.z())));
    json about = {{"name", a.value("name", std::string("Model"))}};
    // sheet, stage: what it was chosen for; the user may be somewhere else when it has been read
    for (const char *k : {"repair", "find_faces", "unit", "tolerance", "page", "license", "sheet", "stage"}) if (a.contains(k)) about[k] = a[k];
    const Maker maker = maker_of(model);
    if (!about.contains("license")) about["license"] = maker.license;
    about["author"] = maker.author;
    open_mesh(mesh, about);
    return say({{"do", "show"}});
}

// what the part would be printed with, for what hollowing saves: only the engine's thread may read the settings
json print_with(const json &)
{
    start();
    const DynamicPrintConfig &c = Core::get().full_config();
    const double nozzle = c.option<ConfigOptionFloats>("nozzle_diameter")->get_at(0), layer = c.opt_float("layer_height");
    auto wide = [&](const char *k) { const double w = c.get_abs_value(k, nozzle); return w > 0 ? w : 1.125 * nozzle; };
    const int walls = c.opt_int("wall_loops");
    // lines lie a little into each other
    const double lap = layer * (1. - M_PI / 4.);
    auto thick = [&](const char *n, const char *t) { return std::max(c.opt_int(n) * layer, c.opt_int(n) > 0 ? c.opt_float(t) : 0.); };
    const auto *density = c.option<ConfigOptionFloats>("filament_density");
    return say({{"do", "print_with"}, {"walls", walls > 0 ? wide("outer_wall_line_width") + (walls - 1) * wide("inner_wall_line_width") - walls * lap : 0.}, {"top", thick("top_shell_layers", "top_shell_thickness")},
        {"bottom", thick("bottom_shell_layers", "bottom_shell_thickness")}, {"nozzle", nozzle}, {"infill", c.option<ConfigOptionPercent>("sparse_infill_density")->value / 100.}, {"density", density && density->get_at(0) > 0 ? density->get_at(0) : 1.24},
        {"filaments", c.option<ConfigOptionStrings>("filament_colour") ? c.option<ConfigOptionStrings>("filament_colour")->values.size() : 1}});
}

// A useful object with other sizes: the design tool builds it (cadkit, without a session) into a binary STL at "stl".
// {"about": {"path", "sizes", "texts"}, "stl"}
json build_object(const json &a)
{
    json about = a.at("about");
    about["font"] = resources_dir() + "/fonts/HarmonyOS_Sans_SC_Regular.ttf";
    char     *error = nullptr;
    CadPlate *plate = cad_object(about.dump().c_str(), &error);
    if (!plate) {
        const std::string said = error ? error : "";
        if (error) cad_text_free(error);
        const json e = json::parse(said, nullptr, false);
        throw CommandError(e.is_object() ? e.value("msg", std::string("These sizes don't go together.")) : std::string("These sizes don't go together."));
    }
    std::unique_ptr<CadPlate, void (*)(CadPlate *)> guard(plate, cad_plate_free);
    indexed_triangle_set all;
    for (uint32_t i = 0; i < cad_plate_parts(plate); ++i) {
        uint32_t body = 0, key = 0; int32_t same = 0; const char *name = ""; const float *c = nullptr; const uint32_t *t = nullptr; uint64_t cn = 0, tn = 0;
        cad_plate_part(plate, i, &body, &name, &c, &cn, &t, &tn, &key, &same);
        const int first = int(all.vertices.size());
        for (uint64_t k = 0; k < cn; ++k) all.vertices.emplace_back(c[3 * k], c[3 * k + 1], c[3 * k + 2]);
        for (uint64_t k = 0; k < tn; ++k) all.indices.emplace_back(first + int(t[3 * k]), first + int(t[3 * k + 1]), first + int(t[3 * k + 2]));
    }
    if (all.indices.empty() || !its_write_stl_binary(a.at("stl").get<std::string>().c_str(), "", all))
        throw CommandError("The object could not be written.");
    return json::object();
}

Commands reg({{"cad.print", print}, {"cad.edit", edit}, {"cad.open_file", open_file}, {"cad.print_with", print_with}, {"examples.build", build_object}});

// not on the engine thread: the design tool answers while the slicer works
PureCommands pure({
    {"cad.call", [](const json &a) { start(); return say(a); }},
    // the build with this number is wanted from a maker now; answered beside everything else, so work on an older one stops at once
    {"make.hurry", [](const json &a) { cad_hurry(a.value("number", uint64_t(0))); return json(nullptr); }},
    // the 3D view shows the design (on) or the plate
    {"cad.view", [](const json &a) {
        start();
        const bool on = a.value("on", false);
        s_drawn = -1;
        if (on != s_on.exchange(on)) Viewport::get().set_design(on);
        return json(nullptr);
    }},
});

} // namespace

namespace cad_view {

std::string error_sentence(char *error) { return sentence(answer(error)); }

bool on() { return s_on; }

void project_closed()
{
    s_links.clear();
    s_makers.clear();
}

void came_from(const Model &file, const Model &into, const std::vector<size_t> &objects)
{
    const Maker maker = maker_of(file);
    if (!maker.author.empty() || !maker.license.empty()) for (size_t i : objects) s_makers[into.objects[i]->id().id] = maker;
}

void project_opened(Model &into, const Model &from, const std::vector<size_t> &objects)
{
    if (into.cad_recipe.empty()) {
        into.cad_recipe = from.cad_recipe;
        return;
    }
    // two projects in one: the designs of the second get other numbers, and their parts are told
    uint32_t       by = 0;
    uint64_t       size = 0;
    uint8_t *const all = cad_shelf_join(reinterpret_cast<const uint8_t *>(into.cad_recipe.data()), into.cad_recipe.size(), reinterpret_cast<const uint8_t *>(from.cad_recipe.data()), from.cad_recipe.size(), &by, &size);
    into.cad_recipe.assign(reinterpret_cast<const char *>(all), size);
    cad_bytes_free(all, size);
    for (size_t i : objects) {
        std::string &link = into.objects[i]->module_name;
        if (link.rfind(LINK, 0) != 0) continue;
        const char *const at = link.c_str() + strlen(LINK);
        char             *end = nullptr;
        const unsigned long long n = std::strtoull(at, &end, 10);
        if (end == at || n == 0 || n + by > UINT32_MAX) link.clear();
        else link = LINK + std::to_string(n + by) + end;
    }
}

bool touch(const Camera &cam, int phase, double px, double py)
{
    Vec3d o, d;
    cam.ray(px, py, o, d);
    const double ray[8] = {o.x(), o.y(), o.z(), d.x(), d.y(), d.z(), Gizmos::get().inv_zoom(cam) * Gizmos::get().ui_scale(), cam.distance};
    return cad_touch(phase, ray) != 0;
}

int box(double low[3], double high[3])
{
    start();
    return cad_bounds(low, high);
}
json ask(const json &command)
{
    start();
    return say(command);
}

PreviewPace &pace() { static PreviewPace p; return p; }

bool draw(const Camera &cam, const Eigen::Matrix4f &view, const Eigen::Matrix4f &proj)
{
    const double began = PreviewPace::now();
    upload();
    size_t all = 0;
    bool   few = false;
    for (uint64_t k : s_layers) { all += size_t(s_gpu[k].triangles) / 3; few |= s_gpu[k].light > 0; }
    pace().set_mode(Preview::get().pace().mode());
    // (cut open always in full: a triangle of the light one that folds over would look like the inside)
    double        plane[4];
    bool          cut;
    const int64_t place = cut_number(plane, cut);
    s_light = few && pace().light(all / TRIANGLES_A_LINE) && !cut;
    const LookColors      look = look_colors();
    const Eigen::Matrix4f vp = proj * view;
    { std::lock_guard<std::mutex> lock(s_eye_lock); s_eye = view.inverse().block<3, 1>(0, 3).cast<double>(); }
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
        // a part stands right on it: where it is cut open one would see the lines through its bottom
        const bool under = cut && view.inverse()(2, 3) > 0;
        if (under) glDepthMask(GL_FALSE);
        gl_draw_flat(thin, GL_LINES, vp, look.grid);
        gl_draw_flat(bold, GL_LINES, vp, look.grid_bold);
        glDepthMask(GL_TRUE);
    }
    const ColorRGBA &m = look.model, &s = look.select;
    const ColorRGBA  marked(m.r() * 0.72f + s.r() * 0.28f, m.g() * 0.72f + s.g() * 0.28f, m.b() * 0.72f + s.b() * 0.28f, 1.f);
    if (cut) {
        draw_cut_open(cam, view, proj, plane, look, marked);
    } else {
    glEnable(GL_POLYGON_OFFSET_FILL);
    lit(view, proj);
    glPolygonOffset(1.f, 1.f);
    for (uint64_t k : s_layers) { const Gpu &g = s_gpu[k]; if (g.glows) continue; color(s_lit, tint(g.tint, look.model)); surfaces(g); }
    if (std::any_of(s_layers.begin(), s_layers.end(), [](uint64_t k) { return s_gpu[k].glows; })) {
        glUseProgram(s_glow);
        glUniformMatrix4fv(glGetUniformLocation(s_glow, "mvp"), 1, GL_FALSE, vp.data());
        // no edges are drawn on it, so it needs no room for them: the offset grows with the slope, and at steep edges the dark back came through.
        // What looks away is never seen in a closed body
        glPolygonOffset(0.f, 0.f);
        glEnable(GL_CULL_FACE); glCullFace(GL_BACK); glFrontFace(GL_CCW);
        for (uint64_t k : s_layers) if (s_gpu[k].glows) { glBindVertexArray(s_gpu[k].vao); glDrawElements(GL_TRIANGLES, s_gpu[k].triangles, GL_UNSIGNED_INT, nullptr); }
        glDisable(GL_CULL_FACE);
        glUseProgram(s_lit);
    }
    // what is selected, on top of the same surface
    glPolygonOffset(0.5f, 0.5f);
    color(s_lit, marked);
    for (uint64_t k : s_layers) selected(s_gpu[k]);
    glDisable(GL_POLYGON_OFFSET_FILL);
    glUseProgram(s_flat);
    glUniformMatrix4fv(glGetUniformLocation(s_flat, "mvp"), 1, GL_FALSE, vp.data());
    color(s_flat, look.ground);
    glLineWidth(1.5f * Gizmos::get().ui_scale());
    for (uint64_t k : s_layers) edges(s_gpu[k]);
    glBindVertexArray(0);
    }
    if (!s_ghost.empty()) {   // the outline of a cutter shows through the part
        glDisable(GL_DEPTH_TEST);
        gl_draw_flat(s_ghost, GL_LINES, vp, look.select, 1.5f * Gizmos::get().ui_scale());
        glEnable(GL_DEPTH_TEST);
    }
    s_drawn     = int64_t(s_scene);
    s_cut_drawn = place;
    // (a point that is read back waits until all of it is drawn; that is done a few times only)
    if (few && !s_light && pace().measures()) {
        uint32_t point = 0;
        glReadPixels(0, 0, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, &point);
        pace().measured(PreviewPace::now() - began);
    }
    return s_light && pace().waits();
}

} // namespace cad_view
} // namespace orca
