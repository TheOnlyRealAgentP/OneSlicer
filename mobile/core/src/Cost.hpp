#pragma once
#include "Core.hpp"

namespace orca {
struct PlateSlice;
// what the print of this plate needs, as it was sliced; the caller holds Slicer::result_mutex
json cost_facts(const PlateSlice &ps, int plate);
} // namespace orca
