// Where something new goes on the current plate, so that it does not lie on what is there. The search is Rust (src/platekit).
#pragma once
#include <optional>
#include <set>
#include <utility>
#include <vector>

#include "libslic3r/BoundingBox.hpp"
#include "platekit.h"

namespace orca {

using Instances = std::vector<std::pair<int, int>>;   // (object, instance)

class FreePlaces
{
public:
    explicit FreePlaces(const std::set<std::pair<int, int>> &ignore = {});
    // the middle of the free place nearest to `wanted`; also none when the thing is larger than the plate
    std::optional<Slic3r::Vec2d> find(const Slic3r::Vec2d &size, const Slic3r::Vec2d &wanted) const;
    bool fits_empty_plate(const Slic3r::Vec2d &size) const;
    void take(const Slic3r::BoundingBoxf3 &box);

private:
    platekit_box              m_bed;
    std::vector<platekit_box> m_taken;
};

// Moves things that were just added to free places on the current plate, as near as possible to `beside` (one place for each
// group) or to the middle. What is in one group stays together, as long as it fits on a plate. When the plate is full, the
// user is asked once whether to go on with a new plate.
void place_added(std::vector<Instances> groups, std::vector<Slic3r::Vec2d> beside = {});

} // namespace orca
