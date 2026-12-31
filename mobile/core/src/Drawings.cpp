// Drawings with very many lines: libslic3r asks here for plates from their outlines and for the work an outline is (both done in Rust, src/makers/plate.rs
// through cadkit), and whether to go on.
#include <string>
#include <vector>

#include "cadkit.h"
#include "CadView.hpp"
#include "Core.hpp"
#include "Drawings.hpp"
#include "Host.hpp"
#include "libslic3r/Format/LargeDrawing.hpp"
#include "slic3r/GUI/I18N.hpp"

using namespace Slic3r;

namespace orca {
namespace {

std::atomic<bool>          s_stop{false};
thread_local DrawingWork  *t_now = nullptr;
constexpr auto             SHORT = std::chrono::milliseconds(400), BETWEEN = std::chrono::milliseconds(150);

struct Rings
{
    std::vector<double>   points;
    std::vector<uint32_t> sizes;
    void begin() { sizes.push_back(0); }
    void add(double x, double y) { points.push_back(x); points.push_back(y); ++sizes.back(); }
};

indexed_triangle_set plate(const std::vector<std::vector<Vec2d>> &rings, bool even_odd, double height)
{
    Rings r;
    for (const auto &ring : rings) {
        r.begin();
        for (const Vec2d &p : ring) r.add(p.x(), p.y());
    }
    // with many points this can take seconds, and it says nothing meanwhile
    if (DrawingWork *w = DrawingWork::now()) w->step(r.points.size() > 10000);
    char *error = nullptr;
    std::unique_ptr<CadPlate, void (*)(CadPlate *)> made(
        cad_outline(r.points.data(), r.sizes.data(), uint32_t(r.sizes.size()), even_odd, height, [] { return int32_t(!DrawingWork::stopped()); }, &error), cad_plate_free);
    if (error != nullptr) {
        const std::string why = cad_view::error_sentence(error);
        if (DrawingWork::stopped()) throw LargeDrawing::Stopped(why);
        throw LargeDrawing::Refused(why);
    }
    indexed_triangle_set its;
    if (!made) return its;
    uint32_t body = 0, key = 0; int32_t same = 0;
    const char *name = nullptr; const float *corners = nullptr; const uint32_t *triangles = nullptr;
    uint64_t corner_count = 0, triangle_count = 0;
    cad_plate_part(made.get(), 0, &body, &name, &corners, &corner_count, &triangles, &triangle_count, &key, &same);
    its.vertices.reserve(corner_count);
    for (uint64_t i = 0; i < corner_count; ++i) its.vertices.emplace_back(corners[3 * i], corners[3 * i + 1], corners[3 * i + 2]);
    its.indices.reserve(triangle_count);
    for (uint64_t i = 0; i < triangle_count; ++i) its.indices.emplace_back(int(triangles[3 * i]), int(triangles[3 * i + 1]), int(triangles[3 * i + 2]));
    return its;
}

Vec2d sweep(const Polygons &closed, const Polylines &open)
{
    Rings r;
    auto  add = [&r](const Points &points) {
        r.begin();
        for (const Point &p : points) r.add(double(p.x()), double(p.y()));
    };
    for (const Polygon &p : closed) add(p.points);
    for (const Polyline &p : open) add(p.points);
    double steps[2] = {0, 0};
    cad_sweep(r.points.data(), r.sizes.data(), uint32_t(r.sizes.size()), steps);
    return {steps[1], steps[0]};
}

const bool s_helps = [] {
    LargeDrawing::help() = {plate, sweep, [] { if (DrawingWork *w = DrawingWork::now()) w->step(); }};
    return true;
}();

PureCommands pure({{"svg.cancel", [](const json &) -> json {
    s_stop = true;
    cad_outline_stop();
    return nullptr;
}}});

} // namespace

DrawingWork::DrawingWork() : m_begun(std::chrono::steady_clock::now()), m_told(m_begun), m_outer(t_now)
{
    if (m_outer == nullptr) {
        s_stop = false;
        LargeDrawing::clipper_asks([] { return t_now == nullptr || t_now->go_on(); });
    }
    t_now = this;
}

DrawingWork::~DrawingWork()
{
    t_now = m_outer;
    if (m_outer == nullptr) LargeDrawing::clipper_asks(nullptr);
    if (m_shown) Host::event("progress", {{"text", ""}, {"percent", 100}});
}

DrawingWork *DrawingWork::now() { return t_now; }
bool DrawingWork::stopped() { return s_stop.load(); }
std::shared_ptr<std::atomic<bool>> DrawingWork::flag() { return {std::shared_ptr<void>(), &s_stop}; }

bool DrawingWork::go_on(bool show_now)
{
    const auto t = std::chrono::steady_clock::now();
    if (show_now || (m_shown ? t - m_told > BETWEEN : t - m_begun > SHORT)) {
        // (where the page has no threads, sending this is also when it is looked whether Cancel was pressed)
        Host::event("progress", {{"text", _u8L("Reading the drawing")}, {"cancel", "svg.cancel"}});
        m_shown = true;
        m_told  = t;
    }
    return !stopped();
}

void DrawingWork::step(bool show_now)
{
    if (!go_on(show_now)) throw LargeDrawing::Stopped(_u8L("Canceled"));
}

} // namespace orca
