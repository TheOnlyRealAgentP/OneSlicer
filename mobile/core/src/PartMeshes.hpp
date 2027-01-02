// The solid parts of an object, where they are now, as the Rust rules about standing and hanging (toolpaths) take them.
#pragma once
#include <toolpaths.h>
#include <vector>

namespace Slic3r { class ModelObject; }

namespace orca {

std::vector<toolpaths_part> part_meshes(const Slic3r::ModelObject &mo, size_t instance);
// undersides flatter than this get supports (degrees)
double support_angle();

} // namespace orca
