// See FitPrinter.hpp.
#include "FitPrinter.hpp"

#include <algorithm>
#include <array>
#include <map>
#include <mutex>
#include <unordered_map>

#include <boost/algorithm/string.hpp>
#include <boost/filesystem.hpp>
#include <boost/log/trivial.hpp>
#include <boost/nowide/fstream.hpp>
#include <tbb/parallel_for.h>

#include "Core.hpp"
#include "libslic3r/PresetCacheFormat.hpp"
#include "libslic3r/Utils.hpp"

namespace fs = boost::filesystem;
using namespace Slic3r;

namespace orca {

namespace {

enum Kind { MACHINE, FILAMENT, PROCESS, KINDS };
const std::array<const char *, KINDS> FOLDERS{PRESET_PRINTER_NAME, PRESET_FILAMENT_NAME, PRESET_PRINT_NAME};

std::mutex                             guard;       // the makers are read side by side
std::map<std::string, VendorCacheData> next;        // what the next load of the presets takes, by maker
std::set<std::string>                  materials;   // the names of all makers' materials, also of those that were left out
std::array<std::string, KINDS>         missing;     // one that was left out of each kind: when it is there, all are
std::array<std::set<std::string>, KINDS> taken;     // the names of those that were left out, and the short ones without the printer

std::vector<CachedPreset> &list(VendorCacheData &d, int kind) { return kind == MACHINE ? d.machine_entries : kind == FILAMENT ? d.filament_entries : d.process_entries; }
PresetCollection &collection_of(PresetBundle &b, int kind) { return kind == MACHINE ? static_cast<PresetCollection &>(b.printers) : kind == FILAMENT ? b.filaments : b.prints; }
bool is_base(const CachedPreset &e) { return e.instantiation == "false"; }

// All makers' entries, and which of them stay. An entry finds what it is based on with its own maker first, then in the filament library, as the
// loading does (PresetBundle::resolve_vendor_preset).
struct Makers
{
    struct Shelf
    {
        std::vector<CachedPreset>              *all;
        std::unordered_map<std::string, size_t> at;
        std::vector<char>                       stays;
    };
    using Place = std::pair<Shelf *, size_t>;   // no shelf: not there
    std::map<std::string, std::array<Shelf, KINDS>> shelves;

    explicit Makers(std::map<std::string, VendorCacheData> &data)
    {
        for (auto &[maker, d] : data)
            for (int k = 0; k < KINDS; ++k) {
                Shelf &s = shelves[maker][k];
                s.all = &list(d, k);
                s.stays.assign(s.all->size(), 0);
                for (size_t i = 0; i < s.all->size(); ++i) s.at.emplace((*s.all)[i].name, i);
            }
    }
    Place find(const std::string &maker, int kind, const std::string &name)
    {
        for (const std::string &m : {maker, std::string(PresetBundle::ORCA_FILAMENT_LIBRARY)})
            if (auto s = shelves.find(m); s != shelves.end())
                if (auto i = s->second[kind].at.find(name); i != s->second[kind].at.end()) return {&s->second[kind], i->second};
        return {nullptr, 0};
    }
    // The value of an entry, its own or that of what it is based on.
    template<class T> const T *value(const std::string &maker, int kind, const CachedPreset &e, const char *key, int deep = 0)
    {
        if (const T *v = e.config_src.option<T>(key)) return v;
        if (deep > 40) return nullptr;
        for (auto i = e.includes.rbegin(); i != e.includes.rend(); ++i)
            if (auto [s, n] = find(maker, kind, *i); s)
                if (const T *v = value<T>(maker, kind, (*s->all)[n], key, deep + 1)) return v;
        if (!e.inherits.empty())
            if (auto [s, n] = find(maker, kind, e.inherits); s) return value<T>(maker, kind, (*s->all)[n], key, deep + 1);
        return nullptr;
    }
    // It stays, with all that it is based on.
    void stay(const std::string &maker, int kind, Place p)
    {
        if (!p.first || p.first->stays[p.second]) return;
        p.first->stays[p.second] = 1;
        const CachedPreset &e = (*p.first->all)[p.second];
        for (const std::string &i : e.includes) stay(maker, kind, find(maker, kind, i));
        if (!e.inherits.empty()) stay(maker, kind, find(maker, kind, e.inherits));
    }
};

// What the person's own presets are based on.
std::array<std::set<std::string>, KINDS> bases_of_own_presets()
{
    std::array<std::set<std::string>, KINDS> out;
    const fs::path                           root = fs::path(data_dir()) / PRESET_USER_DIR;
    boost::system::error_code                ec;
    for (fs::recursive_directory_iterator it(root, ec), end; !ec && it != end; it.increment(ec)) {
        if (!boost::iends_with(it->path().filename().string(), ".json")) continue;
        int kind = 0;
        for (const fs::path &p : it->path().parent_path())
            if (auto f = std::find(FOLDERS.begin(), FOLDERS.end(), p.string()); f != FOLDERS.end()) kind = int(f - FOLDERS.begin());
        boost::nowide::ifstream in(it->path().string());
        const json              j = json::parse(in, nullptr, false);
        if (j.is_object() && j.contains("inherits") && j["inherits"].is_string() && !j["inherits"].get<std::string>().empty()) out[kind].insert(j["inherits"].get<std::string>());
    }
    return out;
}

// What is chosen now, and what the settings remember as chosen: the next printer gets the material and the print preset that are most like these
// (PresetBundle::load_selections and update_compatible), so they are looked at once more even when they don't fit it.
void add_chosen(std::array<std::set<std::string>, KINDS> &out)
{
    const PresetBundle &b   = *Core::get().preset_bundle;
    AppConfig          &app = *Core::get().app_config;
    out[FILAMENT].insert(b.filament_presets.begin(), b.filament_presets.end());
    out[FILAMENT].insert(b.filaments.get_selected_preset_name());
    out[PROCESS].insert(b.prints.get_selected_preset_name());
    const std::string printer = app.get("presets", PRESET_PRINTER_NAME);
    for (const std::string &p : {printer, b.printers.get_selected_preset_name()}) {
        out[PROCESS].insert(app.get_printer_setting(p, PRESET_PRINT_NAME));
        out[FILAMENT].insert(app.get_printer_setting(p, PRESET_FILAMENT_NAME));
        for (int i = 1; i < 1000; ++i) {
            char key[32];
            snprintf(key, sizeof key, "filament_%02d", i);
            const std::string name = app.get_printer_setting(p, key);
            if (name.empty()) break;
            out[FILAMENT].insert(name);
        }
    }
}

bool give(const std::string &maker, VendorCacheData &data)
{
    std::lock_guard lock(guard);
    auto            it = next.find(maker);
    if (it == next.end()) return false;
    data = std::move(it->second);
    next.erase(it);
    return true;
}

} // namespace

void presets_with_printer()
{
    PresetBundle::vendor_cache_source = [](const std::string &maker, VendorCacheData &data) {
        VendorProfile v(maker);
        if (!VendorCacheFile::load_vendor_profile((fs::path(data_dir()) / PRESET_SYSTEM_DIR / (maker + ".opc")).string(), maker, Semver::inf(), v)) return false;
        data.vendors.emplace(maker, std::move(v));
        return true;
    };
}

void fit_presets_to(const std::string &maker, const std::string &model, const std::vector<std::string> &wanted)
{
    std::vector<std::string>  makers;
    const fs::path            dir = fs::path(data_dir()) / PRESET_SYSTEM_DIR;
    boost::system::error_code ec;
    for (fs::directory_iterator it(dir, ec), end; !ec && it != end; it.increment(ec))
        // a maker that comes as single files is loaded from them, whole
        if (it->path().extension() == ".opc" && !fs::exists(fs::path(it->path()).replace_extension(".json"))) makers.push_back(it->path().stem().string());
    std::vector<VendorCacheData> read(makers.size());
    std::vector<char>            good(makers.size());
    tbb::parallel_for(size_t(0), makers.size(), [&](size_t i) { good[i] = VendorCacheFile::load((dir / (makers[i] + ".opc")).string(), makers[i], Semver::inf(), read[i]); });
    std::map<std::string, VendorCacheData> data;
    for (size_t i = 0; i < makers.size(); ++i)
        if (good[i]) data.emplace(makers[i], std::move(read[i]));

    Makers                        all(data);
    auto                          own = bases_of_own_presets();
    std::set<std::string>         printers;   // the names of those that stay, old ones too
    own[FILAMENT].insert(wanted.begin(), wanted.end());
    add_chosen(own);
    const auto asked_for = [&own](int kind, const CachedPreset &e) {
        return own[kind].count(e.name) || std::any_of(e.renamed_from.begin(), e.renamed_from.end(), [&](const std::string &n) { return own[kind].count(n) > 0; });
    };
    std::set<std::string> names;
    std::array<std::string, KINDS> first;
    for (int kind = 0; kind < KINDS; ++kind)
        for (auto &[m, shelves] : all.shelves) {
            auto &s = shelves[kind];
            for (size_t i = 0; i < s.all->size(); ++i) {
                const CachedPreset &e = (*s.all)[i];
                if (is_base(e)) continue;
                if (kind == FILAMENT) names.insert(e.name);
                bool fits = asked_for(kind, e);
                if (kind == MACHINE) {
                    const auto *of = all.value<ConfigOptionString>(m, kind, e, "printer_model");
                    fits |= m == maker && of && of->value == model;
                } else if (!fits) {
                    const auto *to = all.value<ConfigOptionStrings>(m, kind, e, "compatible_printers");
                    fits = !to || to->values.empty() || std::any_of(to->values.begin(), to->values.end(), [&](const std::string &p) { return printers.count(p) > 0; });
                }
                if (!fits) continue;
                all.stay(m, kind, {&s, i});
                if (kind == MACHINE) { printers.insert(e.name); printers.insert(e.renamed_from.begin(), e.renamed_from.end()); }
            }
        }
    std::array<std::set<std::string>, KINDS> names_taken;
    size_t had = 0, stay = 0;
    for (auto &[m, shelves] : all.shelves)
        for (int kind = 0; kind < KINDS; ++kind) {
            auto &s = shelves[kind];
            std::vector<CachedPreset> left;
            for (size_t i = 0; i < s.all->size(); ++i)
                if (s.stays[i]) left.push_back(std::move((*s.all)[i]));
                else if (const std::string &n = (*s.all)[i].name; !is_base((*s.all)[i])) {
                    if (first[kind].empty()) first[kind] = n;
                    names_taken[kind].insert(n);
                    names_taken[kind].insert(boost::trim_copy(n.substr(0, n.find('@'))));
                }
            had += s.all->size(); stay += left.size();
            *s.all = std::move(left);
        }
    BOOST_LOG_TRIVIAL(info) << "fit_presets_to " << model << ": " << stay << " of " << had << " entries";
    std::lock_guard lock(guard);
    next      = std::move(data);
    materials = std::move(names);
    missing   = first;
    taken     = std::move(names_taken);
    PresetBundle::vendor_cache_source = give;
}

bool left_out_material(const std::string &name) { return materials.count(name) > 0; }

void all_presets()
{
    PresetBundle &b = *Core::get().preset_bundle;
    bool          part = false;
    for (int kind = 0; kind < KINDS; ++kind) part |= !missing[kind].empty() && !collection_of(b, kind).find_preset(missing[kind], false, true);
    if (!part) return;
    b.add_left_out_presets(*Core::get().app_config);
    Core::get().invalidate_full_config();
}

void all_presets_for(Preset::Type type, const std::string &name)
{
    if (taken[type == Preset::TYPE_PRINTER ? MACHINE : type == Preset::TYPE_FILAMENT ? FILAMENT : PROCESS].count(name)) all_presets();
}

void all_presets_for(const DynamicPrintConfig &config)
{
    PresetBundle &b = *Core::get().preset_bundle;
    const auto    there = [&b](const std::string &name) {
        if (name.empty()) return true;
        for (int kind = 0; kind < KINDS; ++kind) if (collection_of(b, kind).find_preset(name, false, true)) return true;
        return false;
    };
    for (const char *key : {"printer_settings_id", "print_settings_id", "filament_settings_id", "inherits", "inherits_group"}) {
        if (const auto *one = config.option<ConfigOptionString>(key); one && !there(one->value)) return all_presets();
        if (const auto *more = config.option<ConfigOptionStrings>(key); more && !std::all_of(more->values.begin(), more->values.end(), there)) return all_presets();
    }
}

} // namespace orca
