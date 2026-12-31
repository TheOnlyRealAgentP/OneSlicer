#pragma once

#include "ExtrusionProcessor.hpp"
#include "../ExtrusionEntity.hpp"

#include <cstddef>
#include <string>
#include <vector>

namespace Slic3r {

class FullPrintConfig;
class PrintConfig;

// The fan by steepness of an overhang (overhang_fan_steps). OrcaSlicer switches the overhang fan on and off with markers in the G-code that
// CoolingBuffer turns into commands. Here comes one more marker, with the speed for the step the line is in.
class OverhangFan
{
public:
    // An overhang begins where a tenth of the line has nothing below it, whatever the threshold says.
    static void prepare(FullPrintConfig &config);
    static bool in_steps(const PrintConfig &config, size_t filament);

    // Splits a path where the step changes between two points, and tells whether it changes at all.
    static bool split(std::vector<ProcessedPoint> &points);
    // The marker for a line between two points, or for a whole path without any. Empty while the speed stays.
    std::string marker(const PrintConfig &config, size_t filament, int layer, ExtrusionRole role, float overlap_from, float overlap_to);

    static constexpr const char *tag = ";_OVERHANG_FAN_STEP ";
    // CoolingBuffer: what the marker says, in percent
    static int  read(const char *begin, const char *end);
    // CoolingBuffer: the fan speed for it. `overhangs`: that for overhangs and bridges on this layer, lower on the first layers;
    // `layer`: that of the layer.
    static int  speed(const PrintConfig &config, size_t filament, int step, int overhangs, int layer);

private:
    int m_speed { -1 };
    int m_layer { -1 };
};

} // namespace Slic3r
