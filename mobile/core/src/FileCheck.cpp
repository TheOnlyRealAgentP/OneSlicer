// Every print file is looked through before a printer gets it, also those of other programs.
#include "FileCheck.hpp"

#include "toolpaths.h"
#include "Core.hpp"
#include "Host.hpp"
#include "I18n.hpp"
#include "Plater.hpp"
#include "Slicer.hpp"

namespace orca {

json file_check(const std::string &path, const std::atomic<bool> *cancel)
{
    char *text = print_file_check(path.c_str(), [](void *c) { return c == nullptr || ! static_cast<const std::atomic<bool> *>(c)->load(); },
                                  const_cast<std::atomic<bool> *>(cancel));
    if (text == nullptr) return nullptr;
    json out = json::parse(text, nullptr, false);
    print_file_check_free(text);
    return out.is_discarded() ? json() : out;
}

static bool may_leave(PlateSlice &slice)
{
    if (slice.allowed || !slice.check.is_object() || !slice.check.value("stop", false)) return true;
    std::string text;
    for (const json &t : slice.check["troubles"])
        if (t.value("stop", false)) text += t.value("text", "") + "\n";
    const json answer = Host::ask({{"kind", "message"}, {"caption", _u8L("Don't print this yet")}, {"message", text + "\n" + _u8L("Save or send it anyway?")}, {"icon", "warning"}, {"main", 0},
                                   {"buttons", json::array({{{"id", 0}, {"label", _u8L("Back")}}, {{"id", 1}, {"label", _u8L("Anyway")}}})}});
    return slice.allowed = answer.value("id", 0) == 1;
}

void before_it_leaves(PlateSlice &slice)
{
    if (!may_leave(slice)) throw CommandError(_u8L("Nothing was saved or sent."));
}

// Asked before the person chooses where to save: {plate}, none: every plate that is sliced. True: go on. The ways out ask the same, but not twice.
static json may_leave_command(const json &a)
{
    const int only = a.value("plate", -1);
    for (int i = 0; i < int(Plater::get().plates.size()); ++i)
        if (only < 0 || i == only)
            if (PlateSlice *ps = Slicer::get().current(i); ps && !may_leave(*ps)) return false;
    return true;
}

// {path} of any print file, or {plate}: the one sliced last
static json check(const json &a)
{
    if (a.contains("path")) return file_check(a.at("path").get<std::string>());
    PlateSlice *ps = Slicer::get().slice(a.value("plate", Plater::get().current_plate));
    return ps && ps->valid ? file_check(ps->gcode_path) : json();
}

// {plate}: what was found when it was sliced or opened; null: nothing is known, or it is no longer the plate as it stands
static json found(const json &a)
{
    const int   plate = a.value("plate", Plater::get().current_plate);
    PlateSlice *ps    = Slicer::get().current(plate);
    return ps && ps->valid ? ps->check : json();
}

static Commands reg({{"print_file.check", check}, {"print_file.found", found}, {"print_file.may_leave", may_leave_command}});

} // namespace orca
