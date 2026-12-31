#pragma once

#include <limits>
#include <map>
#include <string>
#include <vector>

namespace Slic3r {

class Layer;
class Print;
class PrintObject;

// Tall, thin objects swing while they are printed: how much slower they are printed at each height
// (tall_slowdown).  The rules are in Rust, src/toolpaths/src/tall.rs; this only hands them the slices.
class TallSlowdown
{
public:
    struct Share
    {
        double speed        = 1.;
        double acceleration = 1.;
        bool   all() const { return speed >= 1. && acceleration >= 1.; }
    };

    // Forgets everything and looks at the objects of a print.  Without the option on any of them, share() costs nothing.
    void  prepare(const Print &print);
    bool  active() const { return !m_objects.empty(); }
    // What is left of speed and acceleration on this layer.  Where the plate moves under the parts, all of them are shaken
    // together, so the one that needs it most counts for all; else only the object the layer belongs to.
    Share share(const Layer *layer, double print_z) const;
    // The finished moves of the prime tower, slowed with the layer where the plate moves.
    std::string slower_tower(std::string &&gcode, double print_z) const;

private:
    struct Step
    {
        double top;
        Share  share;
    };
    std::map<const PrintObject*, std::vector<Step>> m_objects;
    bool                                            m_together = false;
    // the last answer for all objects: asked for every path of a layer
    mutable double                                  m_last_z = std::numeric_limits<double>::quiet_NaN();
    mutable Share                                   m_last;
};

} // namespace Slic3r
