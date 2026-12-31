#pragma once

#include <cstdint>
#include <vector>

#include "../toolpaths/include/toolpaths.h"

namespace Slic3r {

class PrintObject;

// The slices of an object (Layer::lslices, in mm) as the Rust parts take them: src/toolpaths/include/toolpaths.h, tall_slices.
class RustSlices
{
public:
    explicit RustSlices(const PrintObject &object);
    // Valid as long as this object.
    tall_slices view() const;
    size_t      layers() const { return m_tops.size(); }

private:
    std::vector<double>   m_tops, m_heights, m_points;
    std::vector<uint32_t> m_islands, m_loops, m_corners;
};

} // namespace Slic3r
