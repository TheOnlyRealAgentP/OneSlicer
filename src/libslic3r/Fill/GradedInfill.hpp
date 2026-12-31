#pragma once

#include <memory>
#include <utility>
#include <vector>

#include "../Polyline.hpp"
#include "../libslic3r.h"

struct graded_object;

namespace Slic3r {

class PrintObject;

// Infill of straight lines that is lighter further inside (graded_infill).  The rules are in Rust,
// src/toolpaths/src/graded.rs; this hands over the slices and the lines.
struct Grading
{
    // How often the density is halved, 0: the feature is off.
    int   steps      = 0;
    // The lightest infill begins this far below the inside of the walls and of the top shell, in mm.
    float depth      = 0.f;
    float walls      = 0.f;
    float top        = 0.f;
    bool  near_walls = true;

    bool operator==(const Grading &rhs) const
    {
        return steps == rhs.steps && depth == rhs.depth && walls == rhs.walls && top == rhs.top && near_walls == rhs.near_walls;
    }
    bool operator<(const Grading &rhs) const;
};

class GradedInfill
{
public:
    // Parallel lines at first + n * spacing along the direction normal_angle, scaled.
    struct Family
    {
        double normal_angle;
        double first;
        double spacing;
    };

    explicit GradedInfill(const PrintObject &object);
    // `lines` are straight; `families_of` says for each which family it is from.  Without anything to go by they come back as they are.
    Polylines grade(coordf_t print_z, const std::vector<Family> &families, Polylines &&lines, const std::vector<unsigned> &families_of,
                    const Grading &grading, coordf_t spacing) const;

private:
    struct Free { void operator()(graded_object *object) const; };
    std::unique_ptr<graded_object, Free> m_object;
    std::vector<double>                  m_tops;
};

} // namespace Slic3r
