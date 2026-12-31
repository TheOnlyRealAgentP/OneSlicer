#include "OverhangFan.hpp"

#include "ExtrusionProcessor.hpp"
#include "../ExtrusionEntity.hpp"
#include "../Point.hpp"
#include "../PrintConfig.hpp"

#include <algorithm>
#include <array>
#include <charconv>
#include <cstddef>
#include <cstring>
#include <iterator>
#include <string>
#include <vector>

namespace Slic3r {

// So much of the line lies on the layer below where a step begins, the same borders as for the speeds of overhangs
static constexpr std::array<float, 5> borders { 0.9f, 0.75f, 0.5f, 0.25f, 0.05f };

// 0: no overhang, 1 to 4: steeper and steeper, 5: in the air
static int step_of(float overlap) { return int(std::count_if(borders.begin(), borders.end(), [overlap](float b) { return overlap <= b; })); }

void OverhangFan::prepare(FullPrintConfig &config)
{
    for (size_t i = 0; i < config.overhang_fan_steps.values.size() && i < config.overhang_fan_threshold.values.size(); ++ i)
        if (config.overhang_fan_steps.values[i])
            config.overhang_fan_threshold.values[i] = int(Overhang_threshold_1_4);
}

bool OverhangFan::in_steps(const PrintConfig &config, size_t filament)
{
    return config.overhang_fan_steps.get_at(filament) && config.enable_overhang_bridge_fan.get_at(filament);
}

bool OverhangFan::split(std::vector<ProcessedPoint> &points)
{
    bool changes = false;
    std::vector<ProcessedPoint> out;
    out.reserve(points.size());
    for (const ProcessedPoint &p : points) {
        if (! out.empty() && step_of(out.back().overlap) != step_of(p.overlap)) {
            changes = true;
            const ProcessedPoint from   = out.back();
            const double         length = (p.p - from.p).cast<double>().norm();
            // The borders in between, in the order they are crossed. A piece shorter than a tenth of a millimeter is not worth a point.
            std::vector<double> at;
            for (const float b : borders)
                if ((from.overlap - b) * (p.overlap - b) < 0.f)
                    at.emplace_back((from.overlap - b) / (from.overlap - p.overlap));
            std::sort(at.begin(), at.end());
            double before = 0.;
            for (const double t : at) {
                if ((t - before) * length < scale_(0.1) || (1. - t) * length < scale_(0.1))
                    continue;
                ProcessedPoint m = from;
                m.p       = from.p + ((p.p - from.p).cast<double>() * t).cast<coord_t>();
                m.overlap = float(from.overlap + (p.overlap - from.overlap) * t);
                out.emplace_back(m);
                before = t;
            }
        }
        out.emplace_back(p);
    }
    points = std::move(out);
    return changes;
}

std::string OverhangFan::marker(const PrintConfig &config, size_t filament, int layer, ExtrusionRole role, float overlap_from, float overlap_to)
{
    const int step = role == erBridgeInfill || role == erOverhangPerimeter ? 5 : std::min(step_of(overlap_from), step_of(overlap_to));
    if (step == 0)
        return {};
    const int speed = (step == 1 ? config.overhang_fan_speed_25 : step == 2 ? config.overhang_fan_speed_50 : step == 3 ? config.overhang_fan_speed_75 :
                       step == 4 ? config.overhang_fan_speed_100 : config.overhang_fan_speed).get_at(filament);
    // CoolingBuffer looks at each layer for itself
    if (speed == m_speed && layer == m_layer)
        return {};
    m_speed = speed;
    m_layer = layer;
    return tag + std::to_string(speed) + "\n";
}

int OverhangFan::read(const char *begin, const char *end)
{
    int step = -1;
    if (const char *number = begin + std::strlen(tag); number < end)
        std::from_chars(number, end, step);
    return step;
}

int OverhangFan::speed(const PrintConfig &config, size_t filament, int step, int overhangs, int layer)
{
    if (step < 0 || ! in_steps(config, filament))
        return overhangs;
    // On the first layers the overhang fan runs with a part of its speed; the steps do the same.
    const int full = config.overhang_fan_speed.get_at(filament);
    return std::max(layer, full > 0 ? (step * overhangs + full / 2) / full : step);
}

} // namespace Slic3r
