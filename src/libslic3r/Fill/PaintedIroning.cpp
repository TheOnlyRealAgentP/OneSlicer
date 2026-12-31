#include "PaintedIroning.hpp"

#include "../Layer.hpp"
#include "../Model.hpp"
#include "../Point.hpp"
#include "../Print.hpp"
#include "../TriangleMesh.hpp"
#include "../TriangleMeshSlicer.hpp"
#include "../TriangleSelector.hpp"

namespace Slic3r {

PaintedIroning painted_ironing(const PrintObject &object, const std::function<void()> &throw_if_canceled)
{
    PaintedIroning out;
    if (object.layers().empty() || ! object.model_object()->is_ironing_painted())
        return out;
    // As the top surfaces painted for a color are found (MultiMaterialSegmentation.cpp): a triangle that looks up belongs to
    // the last layer that was cut below it.  Zero goes first, for parts that reach below the plate.
    std::vector<float> zs{ 0.f };
    for (const Layer *layer : object.layers())
        zs.emplace_back(float(layer->slice_z));
    out.layers.resize(object.layers().size());
    for (const ModelVolume *volume : object.model_object()->volumes) {
        if (! volume->is_model_part() || ! volume->is_ironing_painted())
            continue;
        const Transform3d trafo = object.trafo_sliced() * volume->get_matrix();
        for (const EnforcerBlockerType type : { EnforcerBlockerType::ENFORCER, EnforcerBlockerType::BLOCKER }) {
            const indexed_triangle_set facets = volume->ironing_facets.get_facets_strict(*volume, type);
            if (facets.indices.empty())
                continue;
            std::vector<Polygons> top;
            slice_mesh_slabs(facets, zs, trafo, &top, nullptr, nullptr, throw_if_canceled);
            for (size_t i = 1; i < top.size() && i <= out.layers.size(); ++ i) {
                PaintedIroning::Layer &layer = out.layers[i - 1];
                polygons_append(type == EnforcerBlockerType::ENFORCER ? layer.wanted : layer.refused, std::move(top[i]));
            }
        }
    }
    return out;
}

} // namespace Slic3r
