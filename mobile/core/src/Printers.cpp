// Printers in the local network: hands the commands and events of the Rust library (src/printers, see PRINTERS.md)
// through, and makes the file that is sent.
#include "AppName.h"
#include "Core.hpp"
#include "FileCheck.hpp"
#include "Host.hpp"
#include "Plater.hpp"
#include "PluginMaker.hpp"
#include "Slicer.hpp"

#include <boost/filesystem.hpp>
#include <boost/log/trivial.hpp>
#include <map>
#include <mutex>

#include "libslic3r/Format/bbs_3mf.hpp"
#include "libslic3r/PresetBundle.hpp"
#include "libslic3r/Print.hpp"
#include "libslic3r/Utils.hpp"
#include "libslic3r_version.h"
#include "slic3r/Utils/ASCIIFolding.hpp"
#include "I18n.hpp"
#include "printers.h"
#include "station.h"

namespace fs = boost::filesystem;
using namespace Slic3r;

namespace orca {

void export_3mf_file(const std::string &path, SaveStrategy strategy, int export_plate_idx);   // ProjectIO.cpp

static const std::string COPY_PREFIX = "." SLIC3R_APP_KEY ".print.";
static std::mutex                    s_copies_mutex;
static std::map<uint64_t, fs::path>  s_copies;   // job -> the copy it sends, deleted when the job has ended

static void on_event(void *, const char *kind, const char *data)
{
    json d = json::parse(data, nullptr, false);
    if (d.is_discarded()) return;
    if (std::string(kind) == "printer_send") {
        const std::string state = d.value("state", "");
        if (state == "done" || state == "error" || state == "canceled") {
            std::lock_guard<std::mutex> l(s_copies_mutex);
            if (auto it = s_copies.find(d.value("job", uint64_t(0))); it != s_copies.end()) {
                boost::system::error_code ec;
                fs::remove(it->second, ec);
                s_copies.erase(it);
            }
        }
    }
    Host::event(kind, d);
}

// The newest picture of each camera waits here until the screen fetches it. It is told of one only when it has taken the last, so nothing piles up.
static std::mutex                                  s_pictures_mutex;
static std::map<std::string, std::vector<uint8_t>> s_pictures;

static void on_picture(void *, const char *id, const uint8_t *picture, size_t size)
{
    {
        std::lock_guard<std::mutex> l(s_pictures_mutex);
        std::vector<uint8_t> &last = s_pictures[id];
        const bool waits = !last.empty();
        last.assign(picture, picture + size);
        if (waits) return;
    }
    Host::event("printer_picture", {{"id", id}});
}

std::vector<uint8_t> printers_take_picture(const std::string &id)
{
    std::lock_guard<std::mutex> l(s_pictures_mutex);
    auto it = s_pictures.find(id);
    std::vector<uint8_t> out;
    if (it != s_pictures.end()) { out.swap(it->second); s_pictures.erase(it); }
    return out;
}

static printers *hub()
{
    // lives as long as the process
    static printers *const hub = [] {
        const json config = {{"client", APP_NAME "/" SoftFever_VERSION}, {"trust_file", (fs::path(data_dir()) / "printers.json").string()},
                             {"folder", (fs::path(data_dir()) / "prints").string()}};
        return printers_new(config.dump().c_str(), on_event, on_picture, nullptr);
    }();
    return hub;
}

// These need nothing of the engine and never wait for it: a print has to be stoppable while something is being sliced.
static json pass(const char *cmd, const json &a)
{
    // a job's end may be told before its number is known here, so both happen under the lock
    std::unique_lock<std::mutex> l(s_copies_mutex, std::defer_lock);
    const bool send = std::string(cmd) == "printers.send";
    if (send) l.lock();
    char *text = printers_call(hub(), cmd, a.dump().c_str());
    json  out  = json::parse(text ? text : "", nullptr, false);
    printers_free_text(text);
    const fs::path file(a.is_object() ? a.value("file", "") : std::string());
    if (std::string(cmd) == "printers.queue_add" && file.filename().string().rfind(COPY_PREFIX, 0) == 0) {
        // the queue has a copy of its own
        boost::system::error_code ec;
        fs::remove(file, ec);
    }
    if (out.is_object() && out.contains("ok")) {
        if (send && file.filename().string().rfind(COPY_PREFIX, 0) == 0) s_copies[out["ok"].value("job", uint64_t(0))] = file;
        return out["ok"];
    }
    // the screen shows text and hint, so the whole error is passed on
    return {{"failed", out.is_object() ? out.value("error", json::object()) : json::object()}};
}

void refuse_to_pack_unknown();   // ProjectIO.cpp

static PlateSlice &sliced_plate(int plate)
{
    PlateSlice *ps = Slicer::get().current(plate);
    if (!ps) throw CommandError(_u8L("The plate is not sliced"));
    return *ps;
}

// what the plate needs: a name for the file, the time, and every filament of the project with whether this plate uses it
static json print_info(const json &a)
{
    Plater     &p     = Plater::get();
    const int   plate = a.value("plate", p.current_plate);
    PlateSlice &ps    = sliced_plate(plate);
    // an opened print file is for the printer and of the filaments that stand in it
    const auto *file = p.opened_file();
    std::string name, model;
    std::vector<std::string> types, colors;
    if (file) {
        name  = file->name;
        model = file->printer();
        size_t n = 0;
        if (const auto *o = file->config.option<ConfigOptionStrings>("filament_type")) n = o->values.size();
        for (const auto &[filament, volume] : ps.result.print_statistics.total_volumes_per_extruder) n = std::max(n, filament + 1);
        for (size_t i = 0; i < n; ++i) { types.push_back(file->of_filament("filament_type", i)); colors.push_back(file->of_filament("filament_colour", i)); }
    } else {
        try {
            name = fs::path(ps.print->output_filepath("", p.project_name.empty() ? std::string("Untitled") : p.project_name)).filename().string();
        } catch (const std::exception &ex) {
            throw CommandError(ex.what());
        }
        DynamicPrintConfig cfg = Core::get().preset_bundle->full_config();
        model = cfg.opt_string("printer_model");
        if (const auto *o = cfg.option<ConfigOptionStrings>("filament_type")) types = o->values;
        if (const auto *o = cfg.option<ConfigOptionStrings>("filament_colour")) colors = o->values;
    }
    json filaments = json::array();
    for (size_t i = 0; i < types.size(); ++i)
        filaments.push_back({{"material", types[i]}, {"color", i < colors.size() ? colors[i] : std::string()}, {"used", false}});
    PlateData d;
    d.parse_filament_info(&ps.result);
    for (const FilamentInfo &f : d.slice_filaments_info)
        if (f.id >= 0 && size_t(f.id) < filaments.size()) {
            filaments[f.id]["used"]  = true;
            filaments[f.id]["grams"] = f.used_g;
        }
    return {{"plate", plate}, {"name", fold_utf8_to_ascii(name)}, {"model", model}, {"opened", file != nullptr}, {"seconds", ps.result.print_statistics.modes[0].time}, {"filaments", filaments},
            // how many things lie on the plate, and whether the print code names them, so that one can be left out later
            {"parts", ps.print->num_object_instances()}, {"names", ps.result.label_object_enabled},
            // what the look through the file found, for the card that asks whether to print (FileCheck.cpp)
            {"check", ps.check}};
}

// a copy of the plate's G-code, or the plate as a .gcode.3mf ("project": Bambu Lab printers want that)
static json print_file(const json &a)
{
    const int   plate = a.value("plate", Plater::get().current_plate);
    PlateSlice &ps    = sliced_plate(plate);
    before_it_leaves(ps);
    fs::path    file  = fs::path(temporary_dir()) / fs::unique_path(COPY_PREFIX + "%%%%-%%%%-%%%%");
    if (a.value("project", false)) {
        refuse_to_pack_unknown();
        file += ".gcode.3mf";
        export_3mf_file(file.string(), SaveStrategy::Silence | SaveStrategy::SkipModel | SaveStrategy::WithGcode | SaveStrategy::SkipAuxiliary, plate);
    } else {
        file += ".gcode";
        std::string error;
        if (copy_file(ps.gcode_path, file.string(), error) != SUCCESS)
            throw CommandError(_u8L("Copying of the temporary G-code to the output G-code failed."));
        // scripts and plugins work on this copy
        std::string name = a.value("name", std::string("print.gcode"));
        try {
            finish_copy(ps, file.string(), "Printer", name);
        } catch (...) {
            boost::system::error_code ec;
            fs::remove(file, ec);
            throw;
        }
    }
    return {{"file", file.string()}};
}

// The print station (src/station): a web page hands its print files to these printers. Off until somebody switches it on.
static json station_pass(const char *cmd, const json &a)
{
    static station *const own = [] {
        const json config = {{"pages", json::array({APP_PAGE, APP_PAGE_BEFORE})}, {"folder", (fs::path(data_dir()) / "station").string()}};
        return station_new(hub(), config.dump().c_str(), [](void *, const char *kind, const char *data) {
            const json d = json::parse(data, nullptr, false);
            if (!d.is_discarded()) Host::event(kind, d);
        }, nullptr);
    }();
    char *text = station_call(own, cmd, a.dump().c_str());
    json  out  = json::parse(text ? text : "", nullptr, false);
    station_free_text(text);
    if (out.is_object() && out.contains("ok")) return out["ok"];
    return {{"failed", out.is_object() ? out.value("error", json::object()) : json::object()}};
}

#define STATION(name) {"station." name, [](const json &a) { return station_pass("station." name, a); }}
static PureCommands station_pure({
    STATION("state"), STATION("start"), STATION("stop"), STATION("code"), STATION("no_code"), STATION("remove"), STATION("ask"), STATION("camera"), STATION("hands"), STATION("answer"), STATION("names"),
});
#undef STATION

#define PASS(name) {"printers." name, [](const json &a) { return pass("printers." name, a); }}
static PureCommands pure({
    PASS("families"), PASS("ports"), PASS("scan"), PASS("probe"), PASS("connect"), PASS("disconnect"), PASS("list"), PASS("status"), PASS("act"), PASS("send"), PASS("cancel"),
    PASS("match"), PASS("presets"), PASS("camera"), PASS("camera_stop"), PASS("camera_greet"), PASS("parts"), PASS("mesh"), PASS("mesh_view"), PASS("records"), PASS("settings"), PASS("trust"), PASS("queue"), PASS("queue_add"), PASS("queue_move"), PASS("queue_remove"), PASS("queue_change"), PASS("queue_times"), PASS("queue_time"), PASS("queue_start"),
    PASS("journal"), PASS("journal_told"), PASS("spoolman"), PASS("spoolman_set"), PASS("spoolman_sync"), PASS("spoolman_heard"), PASS("forget"), PASS("certificates"), PASS("wake"), PASS("sleep"),
    PASS("fill"), PASS("fill_back"), PASS("fill_again"), PASS("fill_forget"), PASS("tag"),
    PASS("desk"), PASS("touch"), PASS("cool"), PASS("leave"), PASS("heat_off"),
    PASS("units"), PASS("unit_plan"), PASS("unit_check"), PASS("unit_changed"),
});
#undef PASS

// The filament settings for the chosen printer. `hidden`: those that are not switched on, too: a spool with a name of its own gets its own setting, which
// is switched on when it is taken over.
static json filament_settings()
{
    json known = json::array(), hidden = json::array();
    for (const Preset &f : Core::get().preset_bundle->filaments.get_presets())
        if (f.is_compatible && !f.is_default && (f.is_visible || f.is_system))
            (f.is_visible ? known : hidden).push_back({{"name", f.name}, {"material", f.config.opt_string("filament_type", 0u)}, {"brand", f.config.opt_string("filament_vendor", 0u)}});
    return {{"presets", known}, {"hidden", hidden}};
}

// what is in the slots of the printer, each with the filament setting that suits it: `[{id, label, material, name, color, preset}]`
static json loaded_slots(const json &a)
{
    json ask = filament_settings();
    ask["id"] = a.at("id");
    return pass("printers.presets", ask);
}

// the filament setting for a spool that a tag tells of: {"brand", "name", "material"} -> {"preset", "fresh", "exact"}
static json setting_for(const json &a)
{
    json ask = filament_settings();
    ask["spool"] = a;
    return pass("printers.setting", ask);
}

// the filaments in the slots of the printer become those of the project, in their order; surplus ones of the project stay.
// "slots": what loaded_slots gave, after somebody has looked at it
static json take_slots(const json &a)
{
    Core         &core   = Core::get();
    PresetBundle &bundle = *core.preset_bundle;
    json slots = a.contains("slots") ? a["slots"] : loaded_slots(a);
    if (!slots.is_array()) return slots;   // "failed"
    if (!a.contains("slots"))
        slots.erase(std::remove_if(slots.begin(), slots.end(), [](const json &s) { return !s.value("filled", false); }), slots.end());
    if (slots.empty()) throw CommandError(_u8L("No filament is loaded in the printer."));
    json left = json::array();             // materials the slicer has no filament for
    for (size_t i = 0; i < slots.size(); ++i) {
        if (i >= bundle.filament_presets.size()) {
            core.call("filaments.add", json::object());
            if (i >= bundle.filament_presets.size()) break;
        }
        if (slots[i]["preset"].is_string()) core.call("presets.select", {{"type", "filament"}, {"slot", i}, {"name", slots[i]["preset"]}});
        else left.push_back(slots[i].value("material", ""));
        if (slots[i]["color"].is_string()) core.call("presets.filament_color", {{"slot", i}, {"color", slots[i]["color"]}});
    }
    return {{"presets", core.call("presets.state", json::object())}, {"count", slots.size()}, {"unknown", left}};
}

static Commands reg({{"printers.take_slots", take_slots},
    {"printers.loaded_slots", loaded_slots},
    {"printers.setting_for", setting_for},
    // Android: a USB device the person has allowed (UsbManager), for the next connection
    {"printers.give_cable", [](const json &a) { return json(printers_give_cable(a.value("address", std::string()).c_str(), a.value("fd", -1))); }},
    {"printers.print_info", print_info},
    {"printers.print_file", print_file},
});

} // namespace orca
