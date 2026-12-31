#pragma once

#include "../ExPolygon.hpp"
#include "../libslic3r.h"

namespace Slic3r {

class Layer;
class ModelObject;
class PrintObject;
class PrintObjectConfig;

// Choices for supports that OrcaSlicer does not have: thin tips (support_thin_tips), and normal supports and trees in one object
// (support_kind). TreeSupport asks here.
namespace SupportChoices {

// Carries both out with settings the supports know already: thin tips have no solid layer on top, and an object with both kinds is
// one with hybrid trees, whose overhangs Kinds tells apart.
void apply(PrintObjectConfig &config, const ModelObject &object);

// Radius of a branch `below` mm under the part, in mm. `line`: width of a line of support, which has to fit into the tip.
coordf_t thin_tip_radius(const PrintObjectConfig &config, coordf_t line, coordf_t below, coordf_t branch, coordf_t growth);

class Kinds
{
public:
    explicit Kinds(const PrintObject &object);
    // Does a part, a modifier or a height range ask for another kind than the object has?
    bool mixed() const { return m_mixed; }
    // What of an overhang of this layer gets branches and what normal supports. `big`: where nobody asks and the object has hybrid
    // trees, larger areas than this get normal ones.
    void split(const Layer &layer, const ExPolygon &overhang, double big, ExPolygons &branches, ExPolygons &normal) const;

private:
    bool m_mixed  { false };
    // what the object has where nobody asks
    bool m_normal { false };
    bool m_hybrid { false };
};

} // namespace SupportChoices
} // namespace Slic3r
