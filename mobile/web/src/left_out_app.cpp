// The parts of the app's engine glue (../core/src) that the web build leaves out: the same names, doing nothing.
//   Cloud, Device, SendDialogs, PhysicalPrinter, NetworkTest, Updates    network connections (a web page cannot open them)
//   Plugins, PluginsUi, PluginMaker, WebDialogs                          Python plugins, scripts after slicing
//   QuickPrint                                                           one-tap print from the model sites
//   CadView                                                              the design tool
//   Home, Troubleshoot, Benchmark, TextureDisp                           not needed for a first version
#include <algorithm>
#include <functional>
#include <string>
#include <nlohmann/json.hpp>

#include "Core.hpp"
#include "Benchmark.hpp"
#include "CadView.hpp"
#include "Host.hpp"
#include "PluginMaker.hpp"
#include "Slicer.hpp"
#include "libslic3r/Config.hpp"
#include "slic3r/GUI/GUI_App.hpp"
#include "slic3r/GUI/Plater.hpp"

namespace orca {
void cloud_init() {}
bool cloud_defer_legacy_filament_check() { return false; }
void cloud_delete_preset(const Slic3r::Preset &) {}
void add_to_recent_projects(const std::string &) {}
void plugins_init() {}
void plugins_gl_created() {}
Benchmark &Benchmark::get() { static Benchmark b; return b; }
bool Benchmark::frame() { return false; }
void texture_disp_changed() {}
int  texture_disp_mouse(int, double, double) { return -1; }
void texture_disp_open(bool) {}

namespace cad_view {
bool on() { return false; }
bool touch(const Camera &, int, double, double) { return false; }
void draw(const Camera &, const Eigen::Matrix4f &, const Eigen::Matrix4f &) {}
void project_closed() {}
void came_from(const Slic3r::Model &, const Slic3r::Model &, const std::vector<size_t> &) {}
void project_opened(Slic3r::Model &, const Slic3r::Model &, const std::vector<size_t> &) {}
bool box(double *, double *) { return false; }
}

PluginPause::PluginPause() {}
PluginPause::~PluginPause() {}
void plugins_slice_begin() {}
void plugins_cancel_slicing() {}
void plugins_forget_errors() {}
bool plugin_took_part() { return false; }
bool plugin_holds_engine() { return false; }
json plugin_trouble(const std::string &) { return nullptr; }
std::string plugin_error_text(const std::string &what) { return what; }
// a web page cannot start other programs: said once for each slice, instead of leaving the script out without a word
void ask_about_scripts(const Slic3r::DynamicPrintConfig &config)
{
    const auto *scripts = config.option<Slic3r::ConfigOptionStrings>("post_process");
    if (scripts && std::any_of(scripts->values.begin(), scripts->values.end(), [](const std::string &s) { return !s.empty(); }))
        Host::event("toast", {{"text", "These settings have a script that works on the finished print file. A web page cannot run it, so the file is saved without."}});
}
std::string plugins_finish_gcode(const std::string &, bool, const std::string &, std::string &, const Slic3r::DynamicPrintConfig &) { return {}; }   // "": nothing changed
void finish_copy(const PlateSlice &ps, const std::string &, const std::string &, std::string &)
{
    if (ps.print && !ps.print->is_BBL_printer()) ask_about_scripts(ps.print->full_print_config());   // for the others it is asked while slicing
}
}

namespace Slic3r {
void prune_stale_plugin_overrides(DynamicConfig &, const std::string &) {}
namespace GUI {
Model &Plater::model() { return orca::Core::get().model; }
}
}

void wx_call_after(std::function<void()> fn) { orca::Core::call_after(std::move(fn)); }
