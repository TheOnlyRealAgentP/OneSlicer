#include "OverhangArcs.hpp"

#include "FillBase.hpp"
#include "../../toolpaths/include/toolpaths.h"
#include "../ClipperUtils.hpp"
#include "../ExPolygon.hpp"
#include "../ExtrusionEntity.hpp"
#include "../ExtrusionEntityCollection.hpp"
#include "../Flow.hpp"
#include "../Layer.hpp"
#include "../Point.hpp"
#include "../Polygon.hpp"
#include "../Print.hpp"
#include "../PrintConfig.hpp"
#include "../Surface.hpp"
#include "../libslic3r.h"

#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <limits>
#include <memory>
#include <utility>
#include <vector>

namespace Slic3r::OverhangArcs {

// Areas as the Rust part takes them
struct Rings
{
    std::vector<double>   points;
    std::vector<uint32_t> counts;

    explicit Rings(const ExPolygons &areas)
    {
        for (const ExPolygon &area : areas)
            for (size_t i = 0; i < area.num_contours(); ++ i) {
                const Polygon &ring = area.contour_or_hole(i);
                counts.emplace_back(uint32_t(ring.size()));
                for (const Point &p : ring.points) {
                    points.emplace_back(unscale<double>(p.x()));
                    points.emplace_back(unscale<double>(p.y()));
                }
            }
    }
    arc_rings view() const { return { points.data(), counts.data(), counts.size() }; }
};

// All loops of the islands this surface belongs to are printed after it.
static void walls_wait(ExtrusionEntitiesPtr &walls, const Surface &surface)
{
    const Point inside = surface.expolygon.contour.points.front();
    for (ExtrusionEntity *island : walls) {
        auto *loops = dynamic_cast<ExtrusionEntityCollection*>(island);
        if (loops == nullptr)
            continue;
        const bool around = std::any_of(loops->entities.begin(), loops->entities.end(), [&inside](const ExtrusionEntity *wall) {
            return wall->is_loop() && static_cast<const ExtrusionLoop*>(wall)->polygon().contains(inside);
        });
        if (around)
            for (ExtrusionEntity *wall : loops->entities)
                if (wall->is_loop())
                    static_cast<ExtrusionLoop*>(wall)->print_after_infill = true;
    }
}

bool fill(Fill &fill, const Layer &layer, LayerRegion &region, const Surface &surface, const FillParams &params)
{
    const PrintRegionConfig &config = region.region().config();
    if (! config.overhang_arcs.value || layer.lower_layer == nullptr || layer.object()->config().enable_support.value || surface.surface_type != stBottomBridge)
        return false;

    // In the air a line is a round thread. A tenth of it presses into the one before.
    const Flow       &flow    = params.flow;
    const double      thread  = std::sqrt(4. * flow.mm3_per_mm() / M_PI);
    const double      spacing = 0.9 * thread;
    const ExPolygons &below   = layer.lower_layer->lslices;
    const ExPolygons  area    = offset_ex(surface.expolygon, - float(scale_(0.5 * thread)));
    if (area.empty())
        return false;

    std::vector<Polyline> lines;
    double                left = 0.;
    const Rings           area_rings(area), firm_rings(below);
    const arc_rings       area_view = area_rings.view(), firm_view = firm_rings.view();
    if (! overhang_arcs(&area_view, &firm_view, spacing, config.overhang_arc_radius.value,
            surface.bridge_angle >= 0. ? surface.bridge_angle : std::numeric_limits<double>::quiet_NaN(), &left,
            [](void *user, const double *points, size_t n) {
                Polyline &line = static_cast<std::vector<Polyline>*>(user)->emplace_back();
                line.points.reserve(n);
                for (size_t i = 0; i < n; ++ i)
                    line.points.emplace_back(Point::new_scale(points[2 * i], points[2 * i + 1]));
            }, &lines))
        return false;
    // Most of it has nothing to hold on to: that is for supports, and nothing gets better here.
    if (lines.empty() || left > 0.5)
        return false;

    for (ExPolygon &firm : intersection_ex(ExPolygons{ surface.expolygon }, below)) {
        Surface part(surface);
        part.expolygon = std::move(firm);
        fill.fill_surface_extrusion(&part, params, region.fills.entities);
    }
    auto arcs = std::make_unique<ExtrusionEntityCollection>();
    arcs->no_sort = true;
    for (Polyline &line : lines) {
        auto *path = new ExtrusionPath(erBridgeInfill, flow.mm3_per_mm(), flow.width(), flow.height());
        path->polyline     = Polyline3(line);
        path->smooth_speed = config.overhang_arc_speed.value;
        path->set_reverse();
        arcs->entities.emplace_back(path);
    }
    region.fills.entities.emplace_back(arcs.release());
    walls_wait(region.perimeters.entities, surface);
    return true;
}

} // namespace Slic3r::OverhangArcs
