// What stays of the moves of a sliced plate for the preview. Made on the thread that slices; the engine's own list of the
// moves (about 100 bytes each, millions of them) is freed while this is made.
#pragma once
#include <array>
#include <memory>

#include "libslic3r/GCode/GCodeProcessor.hpp"
#include "libvgcode/include/PathVertices.hpp"

namespace orca {

struct PreviewData
{
    libvgcode::PathVertices vertices;
    // GCodeViewer::load: sums per move type for the legend
    static constexpr size_t TYPES = size_t(Slic3r::EMoveType::Count), MODES = size_t(Slic3r::PrintEstimatedStatistics::ETimeMode::Count);
    std::array<unsigned, TYPES>                 counts{};
    std::array<std::array<float, MODES>, TYPES> times{};
    std::array<float, TYPES>                    distances{};

    // result.moves is empty afterwards
    static std::shared_ptr<const PreviewData> take(Slic3r::GCodeProcessorResult &result);
};

// Gives memory that was freed, but is still held for reuse, back to the system: after a slice there are hundreds of megabytes of it.
void return_freed_memory();

} // namespace orca
