// What the rest of the core needs to know about running plugins (PluginMaker.cpp). No Python headers in here.
#pragma once
#include <memory>
#include <string>
#include <nlohmann/json.hpp>

namespace Slic3r {
class DynamicPrintConfig;
struct GCodeProcessorResult;
class Print;
}

namespace orca {

// A question is open or a plugin's window waits on this thread: that time is not the plugin's.
class PluginPause
{
public:
    PluginPause();
    ~PluginPause();
    PluginPause(const PluginPause &)            = delete;
    PluginPause &operator=(const PluginPause &) = delete;
};

void plugins_before_python();   // memory, the watch, and what the last start left behind: before Python starts
void plugins_after_python();    // what plugins print, how they are stopped, the table of functions: right after
void plugins_unloaded(const std::string &key);   // its threads end too
void plugins_slice_begin();     // this thread starts to slice: plugins on it get more time
void plugins_forget_errors();   // what plugin_trouble looks at, before something new begins
bool plugin_took_part();         // one ran on this thread since then
void plugins_cancel_slicing();  // Slicer::cancel: a plugin that does not notice is stopped
bool plugin_holds_engine();     // a plugin works on the engine thread: the screen must not wait for the engine now

// The reason of an error on this thread if a plugin was it, in plain words (explain.rs) with "plugin" and "name"; else null
nlohmann::json plugin_trouble(const std::string &what);
// The same as one sentence; other errors as they are
std::string plugin_error_text(const std::string &what);

// The setting "Post-processing scripts" runs commands of the system, and comes with projects from anywhere: this shows them
// and asks, once for each text. On the engine thread, before something is saved, sent or (Bambu printers) sliced. Throws when
// the person cancels.
void ask_about_scripts(const Slic3r::DynamicPrintConfig &config);

// The last steps on the finished print file: the scripts, when they were agreed to, and the slicing plugins
// (Step.psGCodePostProcess).
// in_place: on the file itself (Bambu printers, before the preview reads it); else on a copy, which is given back
// ("" when no plugin wants it) and belongs to the caller.
std::string plugins_finish_gcode(const std::string &gcode, bool in_place, const std::string &host, std::string &name,
                                 const Slic3r::DynamicPrintConfig &config);

// The same for a copy that is about to be sent or saved. Asks about scripts; errors are sentences (CommandError). Nothing
// happens for Bambu printers (done while slicing) and for a print file that was only opened. name may change.
struct PlateSlice;
void finish_copy(const PlateSlice &ps, const std::string &file, const std::string &host, std::string &name);

} // namespace orca
