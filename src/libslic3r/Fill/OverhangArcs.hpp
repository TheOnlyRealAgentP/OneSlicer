#pragma once

namespace Slic3r {

class Fill;
class Layer;
class LayerRegion;
class Surface;
struct FillParams;

// Overhangs without supports, filled with arcs that grow out of the edge (overhang_arcs, a trial). The lines are made in
// src/toolpaths/src/arcs.rs; here they become paths.
namespace OverhangArcs {

// Fills a surface that hangs in the air at one side: first what lies on the layer below, as `fill` always does it, then the arcs. The walls of
// this layer wait for them (ExtrusionLoop::print_after_infill), they would hang in the air as well.
// False: the setting is off, there are supports, or a bridge holds. Then nothing was done.
bool fill(Fill &fill, const Layer &layer, LayerRegion &region, const Surface &surface, const FillParams &params);

} // namespace OverhangArcs
} // namespace Slic3r
