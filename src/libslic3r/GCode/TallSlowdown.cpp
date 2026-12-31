#include "TallSlowdown.hpp"

#include <algorithm>
#include <string>
#include <utility>

#include "../../toolpaths/include/toolpaths.h"
#include "../Layer.hpp"
#include "../Print.hpp"
#include "../PrintConfig.hpp"
#include "../RustSlices.hpp"
#include "../libslic3r.h"

namespace Slic3r {

// Height divided by thickness at each layer.
static std::vector<double> thinness(const PrintObject &object)
{
    const RustSlices    rust(object);
    const tall_slices   slices = rust.view();
    std::vector<double> out(rust.layers(), 0.);
    if (! out.empty())
        tall_ratios(&slices, out.data());
    return out;
}

void TallSlowdown::prepare(const Print &print)
{
    m_objects.clear();
    m_last_z   = std::numeric_limits<double>::quiet_NaN();
    const PrinterStructure     structure = print.config().printer_structure.value;
    const ConfigOptionString  *model     = print.full_print_config().option<ConfigOptionString>("printer_model");
    const bool                 bed_moves = structure == PrinterStructure::psI3 ||
        (structure == PrinterStructure::psUndefine && model != nullptr && tall_bed_moves(model->value.c_str()));
    m_together = bed_moves && print.config().print_sequence.value == PrintSequence::ByLayer;
    // On a belt the layers lie at an angle and the part grows along the belt.
    if (print.config().belt_printer.value)
        return;
    for (const PrintObject *object : print.objects()) {
        const PrintObjectConfig &config = object->config();
        const TallSlowdownMode   mode   = config.tall_slowdown.value;
        if (mode == TallSlowdownMode::Off || object->layers().empty())
            continue;
        const bool      thin = mode == TallSlowdownMode::Thin;
        const tall_rule rule{ thin ? config.tall_slowdown_start_ratio.value : config.tall_slowdown_start_height.value,
                              thin ? config.tall_slowdown_end_ratio.value : config.tall_slowdown_end_height.value,
                              0.01 * config.tall_slowdown_speed.value, 0.01 * config.tall_slowdown_acceleration.value };
        const std::vector<double> ratios = thin ? thinness(*object) : std::vector<double>();
        std::vector<Step>         steps;
        for (size_t i = 0; i < object->layers().size(); ++ i) {
            const double       z     = object->layers()[i]->print_z;
            const tall_share_t share = tall_share(rule, thin ? ratios[i] : z);
            steps.push_back({ z, { share.speed, share.acceleration } });
        }
        m_objects.emplace(object, std::move(steps));
    }
}

TallSlowdown::Share TallSlowdown::share(const Layer *layer, double print_z) const
{
    if (m_objects.empty())
        return {};
    // The first layer that reaches this height; supports above the object swing with it.  An object that has ended
    // further down no longer counts for the others.
    auto at = [](const std::vector<Step> &steps, double z, bool own) {
        auto it = std::lower_bound(steps.begin(), steps.end(), z - EPSILON, [](const Step &s, double z) { return s.top < z; });
        return it != steps.end() ? it->share : own ? steps.back().share : Share();
    };
    if (! m_together) {
        auto it = layer == nullptr ? m_objects.end() : m_objects.find(layer->object());
        return it == m_objects.end() ? Share() : at(it->second, layer->print_z, true);
    }
    if (print_z != m_last_z) {
        m_last_z = print_z;
        m_last   = {};
        for (const auto &object : m_objects) {
            const Share share   = at(object.second, print_z, layer != nullptr && layer->object() == object.first);
            m_last.speed        = std::min(m_last.speed, share.speed);
            m_last.acceleration = std::min(m_last.acceleration, share.acceleration);
        }
    }
    return m_last;
}

std::string TallSlowdown::slower_tower(std::string &&gcode, double print_z) const
{
    const Share left = m_together ? this->share(nullptr, print_z) : Share();
    if (left.all())
        return std::move(gcode);
    std::string out;
    tall_slower_text(gcode.data(), gcode.size(), { left.speed, left.acceleration },
        [](void *user, const char *text, size_t length) { static_cast<std::string*>(user)->assign(text, length); }, &out);
    return out.empty() ? std::move(gcode) : out;
}

} // namespace Slic3r
