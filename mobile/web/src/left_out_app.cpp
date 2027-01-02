// The parts of the app's engine glue (../core/src) that the web build leaves out: the same names, doing nothing.
//   Cloud, Device, SendDialogs, PhysicalPrinter, NetworkTest, Updates    network connections (a web page cannot open them)
//   Plugins, PluginsUi, PluginMaker, WebDialogs                          Python plugins, scripts after slicing
//   QuickPrint                                                           one-tap print from the model sites
//   Home, Troubleshoot, Benchmark                                        not needed for a first version
#include <algorithm>
#include <functional>
#include <string>
#include <nlohmann/json.hpp>

#include "Core.hpp"
#include "Benchmark.hpp"
#include "Host.hpp"
#include "PluginMaker.hpp"
#include "Slicer.hpp"
#include "libslic3r/Config.hpp"
#include "slic3r/GUI/GUI_App.hpp"
#include "slic3r/GUI/NotificationManager.hpp"
#include "slic3r/GUI/Plater.hpp"
#include "slic3r/plugin/PluginFsUtils.hpp"
#include "slic3r/plugin/host/PluginResourceTextures.hpp"
#include "wx/app.h"
#include "wx/filedlg.h"

namespace orca {
void cloud_init() {}
bool cloud_defer_legacy_filament_check() { return false; }
void cloud_delete_preset(const Slic3r::Preset &) {}
void add_to_recent_projects(const std::string &) {}
void plugins_init() {}
void plugins_gl_created() {}
Benchmark &Benchmark::get() { static Benchmark b; return b; }
bool Benchmark::frame() { return false; }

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
// textures that plug-ins bring along: there are none
PluginResourceTextures             &PluginResourceTextures::instance() { static PluginResourceTextures none; return none; }
std::vector<ResourceTextureEntry>   PluginResourceTextures::entries() const { return {}; }
std::vector<std::string>            collect_resource_texture_files(const std::string &, const std::string &, std::string &) { return {}; }
namespace GUI {
// what a tool has to say goes the way of the other short messages
void NotificationManager::push_notification(NotificationType, NotificationLevel, const std::string &text, const std::string &, std::function<bool(wxEvtHandler *)>, int)
{
    orca::Host::event("toast", {{"text", text}});
}
Model &Plater::model() { return orca::Core::get().model; }
}
}

static wxApp g_app;
wxApp *wxTheApp = &g_app;   // the app exists (looked at before its settings are read)
// the file for a texture: the page asks the person and answers with its place in the engine
int wxFileDialog::ShowModal()
{
    m_path = orca::Host::ask({{"kind", "open_file"}, {"title", m_message.ToStdString()}, {"wildcard", m_wildcard.ToStdString()}}).value("path", std::string());
    return m_path.empty() ? wxID_CANCEL : wxID_OK;
}

void wx_call_after(std::function<void()> fn) { orca::Core::call_after(std::move(fn)); }
