#pragma once

#include <cstddef>
#include <functional>
#include <vector>

#include "../Polygon.hpp"

namespace Slic3r {

class PrintObject;

// Top surfaces painted for ironing (ModelVolume::ironing_facets), as areas on the layers whose top they are.
struct PaintedIroning
{
    struct Layer
    {
        Polygons wanted;
        Polygons refused;
        bool     empty() const { return wanted.empty() && refused.empty(); }
    };
    // Empty when nothing is painted.
    std::vector<Layer> layers;

    const Layer* layer(size_t idx) const { return idx < layers.size() && ! layers[idx].empty() ? &layers[idx] : nullptr; }
};

PaintedIroning painted_ironing(const PrintObject &object, const std::function<void()> &throw_if_canceled);

} // namespace Slic3r
