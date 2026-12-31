// The plugins page of the new look: what is installed, how it is, on and off. The making of plugins has its own commands.
#include "Core.hpp"
#include "slic3r/plugin/PluginManager.hpp"
#include "slic3r/plugin/PythonInterpreter.hpp"

namespace orca {
using namespace Slic3r;

static json row(const PluginDescriptor &d)
{
    PluginManager &m = PluginManager::instance();
    json kinds = json::array();
    for (const auto &c : m.get_plugin_capabilities(d.plugin_key, PluginCapabilityType::Unknown, false))
        if (c) kinds.push_back(plugin_capability_type_to_string(c->type()));
    return {{"key", d.plugin_key}, {"name", d.name}, {"author", d.author}, {"version", d.version}, {"about", d.description}, {"kinds", kinds},
            {"on", m.is_plugin_loaded(d.plugin_key)}, {"loading", m.is_plugin_load_in_progress(d.plugin_key)}, {"trouble", d.normalized_error()}, {"broken", d.is_invalid_package()}};
}

static json list(const json &)
{
    json out = json::array();
    for (const PluginDescriptor &d : PluginManager::instance().get_plugin_descriptors(true))
        if (d.has_local_package()) out.push_back(row(d));
    return {{"plugins", out}, {"ready", PythonInterpreter::instance().is_initialized()}, {"trouble", PythonInterpreter::instance().last_error()}};
}

static json turn(const json &a)
{
    PluginManager &m = PluginManager::instance();
    const std::string key = str_arg(a, "key");
    if (a.value("on", true)) m.load_plugin(key);   // works on a thread of its own: "loading" until it is done
    else { m.unload_plugin(key); m.clear_plugin_error(key); }
    return list(a);
}

static json remove(const json &a)
{
    std::string error;
    if (!PluginManager::instance().delete_plugin(str_arg(a, "key"), error)) throw CommandError(error.empty() ? "The plugin could not be removed." : error);
    return list(a);
}

static Commands reg({{"look.plugins", list}, {"look.plugin_turn", turn}, {"look.plugin_remove", remove}});

} // namespace orca
