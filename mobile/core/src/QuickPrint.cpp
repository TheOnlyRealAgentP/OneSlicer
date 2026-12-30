// The model sites and the one-tap print: hands the link rules and the words of the Rust library (src/modelsites) through,
// and opens a downloaded file so that it only has to be sliced.
#include "Core.hpp"
#include "Host.hpp"
#include "Plater.hpp"
#include "Slicer.hpp"

#include <array>
#include <boost/algorithm/string/predicate.hpp>
#include <boost/filesystem.hpp>

#include "libslic3r/PresetBundle.hpp"
#include "libslic3r/miniz_extension.hpp"
#include "modelsites.h"

namespace fs = boost::filesystem;
using namespace Slic3r;

namespace orca {

void presets_changed();   // Presets.cpp

static json sites(const char *cmd, const json &a)
{
    char *text = modelsites_call(cmd, a.dump().c_str());
    json  out  = json::parse(text ? text : "", nullptr, false);
    modelsites_free_text(text);
    if (!out.is_object() || !out.contains("ok")) throw CommandError(out.is_object() ? out.value("error", "") : "");
    return out["ok"];
}

namespace {

struct FileInfo
{
    std::string              printer;      // the model it was made for, "" when it does not say
    std::string              variant;      // its nozzle
    bool                     project = false;   // has print settings of this family of slicers
    std::vector<std::string> colors;
};

std::string entry(mz_zip_archive &archive, const char *name, mz_uint64 limit)
{
    const int                i = mz_zip_reader_locate_file(&archive, name, nullptr, 0);
    mz_zip_archive_file_stat stat;
    if (i < 0 || !mz_zip_reader_file_stat(&archive, mz_uint(i), &stat) || stat.m_uncomp_size > limit) return {};
    std::string text(size_t(stat.m_uncomp_size), 0);
    if (text.empty() || !mz_zip_reader_extract_to_mem(&archive, mz_uint(i), text.data(), text.size(), 0)) return {};
    return text;
}

// what a 3MF says about its printer, before anything of it is taken over
FileInfo look_into(const std::string &path)
{
    FileInfo       info;
    mz_zip_archive archive;
    mz_zip_zero_struct(&archive);
    if (!boost::iends_with(path, ".3mf") || !open_zip_reader(&archive, path)) return info;
    const std::string own   = entry(archive, "Metadata/project_settings.config", 32 << 20);
    const std::string prusa = own.empty() ? entry(archive, "Metadata/Slic3r_PE.config", 32 << 20) : std::string();
    close_zip_reader(&archive);
    if (const json c = json::parse(own, nullptr, false); c.is_object()) {
        auto text = [&](const char *key) {
            const auto it = c.find(key);
            return it == c.end() ? std::string() : it->is_string() ? it->get<std::string>() : it->is_array() && !it->empty() && it->front().is_string() ? it->front().get<std::string>() : std::string();
        };
        info.project = true;
        info.printer = text("printer_model");
        info.variant = text("nozzle_diameter");
        if (const auto it = c.find("filament_colour"); it != c.end() && it->is_array())
            for (const json &color : *it) if (color.is_string()) info.colors.push_back(color.get<std::string>());
    } else if (const size_t at = prusa.find("; printer_model = "); at != std::string::npos)
        info.printer = prusa.substr(at + 18, prusa.find_first_of("\r\n", at) - at - 18);
    return info;
}

std::string own_printer() { return Core::get().full_config().opt_string("printer_model"); }

// the owner's printer with the same nozzle: then the file's own settings are the right ones
bool same_printer(const FileInfo &f)
{
    if (!f.project || f.printer.empty() || f.printer != own_printer()) return false;
    const auto *nozzle = Core::get().full_config().option<ConfigOptionFloats>("nozzle_diameter");
    return nozzle && !nozzle->values.empty() && std::abs(std::atof(f.variant.c_str()) - nozzle->values[0]) < 1e-3;
}

// The chosen presets with their unsaved changes, and the filaments of the project
struct Settings
{
    std::string              names[3];
    DynamicPrintConfig       configs[3];
    std::vector<std::string> filaments;
    DynamicPrintConfig       project;

    static std::array<PresetCollection *, 3> collections()
    {
        PresetBundle &b = *Core::get().preset_bundle;
        return {&b.printers, &b.prints, &b.filaments};
    }
    static Settings now()
    {
        Settings s;
        const auto c = collections();
        for (size_t i = 0; i < 3; ++i) {
            s.names[i]   = c[i]->get_selected_preset_name();
            s.configs[i] = c[i]->get_edited_preset().config;
        }
        s.filaments = Core::get().preset_bundle->filament_presets;
        s.project   = Core::get().preset_bundle->project_config;
        return s;
    }
    bool same(const Settings &o) const
    {
        for (size_t i = 0; i < 3; ++i)
            if (names[i] != o.names[i] || !configs[i].equals(o.configs[i])) return false;
        const auto *a = project.option<ConfigOptionStrings>("filament_colour"), *b = o.project.option<ConfigOptionStrings>("filament_colour");
        return filaments == o.filaments && (a ? a->values : std::vector<std::string>()) == (b ? b->values : std::vector<std::string>());
    }
    void put_back() const
    {
        PresetBundle &b = *Core::get().preset_bundle;
        const auto    c = collections();
        for (size_t i = 0; i < 3; ++i) {
            c[i]->discard_current_changes();
            c[i]->select_preset_by_name(names[i], true);
            if (c[i]->get_selected_preset_name() != names[i]) continue;   // deleted meanwhile
            c[i]->get_edited_preset().config = configs[i];
            c[i]->update_dirty();
        }
        b.filament_presets = filaments;
        b.project_config   = project;
        b.update_multi_material_filament_presets();
        b.update_compatible(PresetSelectCompatibleType::Never);
        presets_changed();
    }
};

// What a file brought along (a project's settings, more filaments, supports for one print) goes away with it: the owner's
// settings before the first one-tap print, and how they were left. Only used while nobody has changed anything since.
struct { bool held = false; Settings owner, left; } s_kept;

// Opens model files as a new project. A project for this very printer keeps its settings and its layout, everything else is
// arranged and gets the present settings; its colors are kept, there are as many filaments as the parts need.
json open(const json &a)
{
    Core     &core = Core::get();
    Plater   &p    = Plater::get();
    const auto paths = a.at("paths").get<std::vector<std::string>>();
    if (paths.empty()) throw CommandError("no file");
    const Settings now = Settings::now();
    const bool     put = s_kept.held && now.same(s_kept.left);
    // put back first: whether a project is for the owner's printer is about the owner's
    if (put) s_kept.owner.put_back();
    else s_kept.owner = now;
    s_kept.held = true;
    s_kept.left = Settings::now();   // for a "Cancel" at the question below, or a file that cannot be opened
    const FileInfo info  = paths.size() == 1 ? look_into(paths[0]) : FileInfo();
    const bool     keep  = same_printer(info);
    json load = {{"paths", paths}, {"names", a.value("names", json::array())}, {"new_project", true}, {"load_config", keep}, {"ask_multi", false}};
    json state = core.call("project.load", load);
    if (state.value("canceled", false)) return {{"canceled", true}, {"project", state}};
    if (!keep) {
        size_t used = 1;
        for (const ModelObject *o : p.model().objects)
            for (const ModelVolume *v : o->volumes)
                for (const int e : v->get_extruders()) used = std::max(used, size_t(std::max(e, 1)));
        // a damaged file may name any number
        used = std::min(used, std::max(info.colors.size(), size_t(1)));
        used = std::min(used, size_t(16));
        while (core.preset_bundle->filament_presets.size() < used) {
            const size_t before = core.preset_bundle->filament_presets.size();
            core.call("filaments.add", json::object());
            if (core.preset_bundle->filament_presets.size() <= before) break;
        }
        if (used > 1)
            for (size_t i = 0; i < used && i < info.colors.size() && i < core.preset_bundle->filament_presets.size(); ++i)
                if (info.colors[i].size() >= 7 && info.colors[i][0] == '#' && info.colors[i].find_first_not_of("0123456789abcdefABCDEF", 1) == std::string::npos)
                    core.call("presets.filament_color", {{"slot", i}, {"color", info.colors[i].substr(0, 7)}});
        core.call("arrange", {{"plate", p.current_plate}, {"distance", 6.}});   // by itself parts without a brim may touch
    }
    s_kept.left = Settings::now();
    // only the download is on the plate, nothing of the owner's work: no question about saving it before the next one
    p.dirty = false;
    if (const std::string title = a.value("title", ""); !title.empty()) p.project_name = title;   // names the print file too
    state   = p.state();
    return {{"project", state}, {"presets", core.call("presets.state", json::object())}, {"made_for", info.printer}, {"own_file", keep}, {"plates", p.plates.size()}};
}

// the facts for "sites.notes": what is on the plate and how it stands there
json facts(const json &a)
{
    json out = Core::get().call("look.check", {{"plate", a.value("plate", Plater::get().current_plate)}});
    // a part that is too tall or too wide belongs to no plate at all
    if (out["parts"].empty())
        for (const ModelObject *o : Plater::get().model().objects)
            for (size_t i = 0; i < o->instances.size(); ++i)
                out["parts"].push_back({{"name", o->name}, {"height", o->instance_bounding_box(i).size().z()}, {"outside", true}});
    out["printer"]  = own_printer();
    out["supports"] = Core::get().full_config().opt_bool("enable_support");
    return out;
}

// supports for this one print
json supports(const json &)
{
    for (const auto &[key, value] : {std::pair{"support_type", "tree(auto)"}, std::pair{"enable_support", "1"}})
        Core::get().call("config.set", {{"type", "print"}, {"key", key}, {"value", value}});
    s_kept.left = Settings::now();
    return Core::get().call("presets.state", json::object());
}

Commands reg({{"quick.supports", supports}, {"quick.open", open}, {"quick.facts", facts}});

#define SITES(NAME) {"sites." NAME, [](const json &a) { return sites("sites." NAME, a); }}
PureCommands pure({SITES("list"), SITES("trusted"), SITES("take"), SITES("name"), SITES("notes")});
#undef SITES

} // namespace

} // namespace orca
