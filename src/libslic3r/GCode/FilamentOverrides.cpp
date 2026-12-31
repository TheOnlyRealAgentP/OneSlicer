#include "FilamentOverrides.hpp"

#include "libslic3r/Config.hpp"
#include "libslic3r/PrintConfig.hpp"

#include <boost/algorithm/string/predicate.hpp>
#include <cstddef>
#include <memory>
#include <string>
#include <utility>
#include <vector>

namespace Slic3r {

const std::vector<std::string>& FilamentOverrides::keys()
{
    static const std::vector<std::string> list {
        "outer_wall_speed", "inner_wall_speed", "sparse_infill_speed", "internal_solid_infill_speed", "top_surface_speed",
        "gap_infill_speed", "bridge_speed", "overhang_1_4_speed", "overhang_2_4_speed", "overhang_3_4_speed", "overhang_4_4_speed",
        "support_speed", "support_interface_speed", "initial_layer_speed", "initial_layer_infill_speed",
        "default_acceleration", "outer_wall_acceleration", "inner_wall_acceleration", "top_surface_acceleration", "initial_layer_acceleration"
    };
    return list;
}

static const ConfigOptionVectorBase* own_value(const FullPrintConfig &config, const std::string &key)
{
    return dynamic_cast<const ConfigOptionVectorBase*>(config.option(FilamentOverrides::prefix + key));
}

void FilamentOverrides::init(const FullPrintConfig &config, bool allowed)
{
    m_used.clear();
    m_replaced.clear();
    m_index = size_t(-1);
    if (! allowed)
        return;
    for (const std::string &key : keys())
        if (const ConfigOptionVectorBase *own = own_value(config, key); own != nullptr && ! own->is_nil())
            m_used.push_back({ key, std::unique_ptr<ConfigOption>(config.option(key)->clone()) });
}

void FilamentOverrides::apply(FullPrintConfig &config, const ConfigBase &from, bool ignore_nonexistent, size_t index)
{
    this->take_off(config);
    config.apply(from, ignore_nonexistent);
    this->lay_on(config, index);
}

void FilamentOverrides::set_filament(FullPrintConfig &config, size_t index)
{
    if (m_used.empty() || index == m_index)
        return;
    this->take_off(config);
    this->lay_on(config, index);
}

void FilamentOverrides::lay_on(FullPrintConfig &config, size_t index)
{
    m_index = index;
    if (index == size_t(-1))
        return;
    for (const Setting &setting : m_used) {
        const ConfigOptionVectorBase *own   = own_value(config, setting.key);
        auto                         *print = dynamic_cast<ConfigOptionVectorBase*>(config.option(setting.key));
        if (index >= own->size() || own->is_nil(index) || *print != *setting.print)
            continue;
        // 0 would mean "as fast as the material melts" for a speed; it is no speed of its own
        if (const auto *speed = dynamic_cast<const ConfigOptionVector<double>*>(own); speed != nullptr && boost::ends_with(setting.key, "_speed") && speed->get_at(index) <= 0.)
            continue;
        // One value for every nozzle of the printer: the filament says how fast it can go, not the nozzle.
        std::unique_ptr<ConfigOption> before(print->clone());
        for (size_t i = 0; i < print->size(); ++ i)
            print->set_at(own, i, index);
        m_replaced.push_back({ setting.key, std::move(before) });
    }
}

void FilamentOverrides::take_off(FullPrintConfig &config)
{
    for (const Setting &setting : m_replaced)
        config.option(setting.key)->set(setting.print.get());
    m_replaced.clear();
}

} // namespace Slic3r
