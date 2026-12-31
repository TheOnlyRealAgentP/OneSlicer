#include "RustSlices.hpp"

#include "ExPolygon.hpp"
#include "Layer.hpp"
#include "Print.hpp"
#include "libslic3r.h"

namespace Slic3r {

RustSlices::RustSlices(const PrintObject &object)
{
    for (const Layer *layer : object.layers()) {
        m_tops.emplace_back(layer->print_z);
        m_heights.emplace_back(layer->height);
        m_islands.emplace_back(uint32_t(layer->lslices.size()));
        for (const ExPolygon &island : layer->lslices) {
            m_loops.emplace_back(uint32_t(island.num_contours()));
            for (size_t i = 0; i < island.num_contours(); ++ i) {
                const Points &ring = island.contour_or_hole(i).points;
                m_corners.emplace_back(uint32_t(ring.size()));
                for (const Point &p : ring) {
                    m_points.emplace_back(unscale<double>(p.x()));
                    m_points.emplace_back(unscale<double>(p.y()));
                }
            }
        }
    }
}

tall_slices RustSlices::view() const
{
    return { m_tops.data(), m_heights.data(), m_islands.data(), m_tops.size(), m_loops.data(), m_loops.size(),
             m_corners.data(), m_corners.size(), m_points.data(), m_points.size() / 2 };
}

} // namespace Slic3r
