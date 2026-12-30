// Settings.cpp takes one function from the plugin system, which the web build leaves out (src/left_out_app.cpp).
#pragma once
#include <string>
namespace Slic3r {
class DynamicConfig;
void prune_stale_plugin_overrides(DynamicConfig &config, const std::string &overrides_key);
}
