#pragma once
#include "Core.hpp"

namespace orca {
struct PlateSlice;
// what the print of this plate needs, as it was sliced; the caller holds Slicer::result_mutex. `file`: what an opened print file says of itself
json cost_facts(const PlateSlice &ps, int plate, const Slic3r::DynamicPrintConfig *file = nullptr);
} // namespace orca
