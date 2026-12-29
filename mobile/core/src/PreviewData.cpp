#include "PreviewData.hpp"

#include <cmath>
#include <malloc.h>
#include <oneapi/tbb/scalable_allocator.h>

#include "slic3r/GUI/LibVGCode/LibVGCodeWrapper.hpp"

using namespace Slic3r;

namespace orca {

std::shared_ptr<const PreviewData> PreviewData::take(GCodeProcessorResult &result)
{
    auto data = std::make_shared<PreviewData>();
    data->vertices = libvgcode::take_moves(result, [&d = *data](const GCodeProcessorResult::MoveVertex &move) {
        if (move.internal_only) return;
        const size_t type = size_t(move.type);
        if (type >= TYPES) return;
        ++d.counts[type];
        for (size_t mode = 0; mode < MODES; ++mode) d.times[type][mode] += move.time[mode];
        if (move.type == EMoveType::Retract || move.type == EMoveType::Unretract) d.distances[type] += std::fabs(move.delta_extruder);
        else d.distances[type] += move.travel_dist;
    });
    return data;
}

void return_freed_memory()
{
    // the points of all outlines and paths come from TBB's allocator, everything else from the system's
    scalable_allocation_command(TBBMALLOC_CLEAN_ALL_BUFFERS, nullptr);
#if defined(__BIONIC__)
#ifdef M_PURGE_ALL
    if (mallopt(M_PURGE_ALL, 0) == 1) return;   // Android 14 and up
#endif
    mallopt(M_PURGE, 0);
#elif defined(__GLIBC__)
    malloc_trim(0);
#endif
}

} // namespace orca
