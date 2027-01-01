// A web page shows one printer at a time, and starts anew at every visit. Of all the makers' presets only those that fit this printer are loaded there:
// for a Bambu Lab A1 about 600 of 4000. The others took most of the time of a start and a third of the engine's memory. Everywhere else nothing changes.
#pragma once
#include <set>
#include <string>
#include <vector>

#include "libslic3r/Preset.hpp"

namespace orca {

// Before the engine starts: its first load of the presets takes none of the makers, they come with the printer.
void presets_with_printer();
// The next load of the presets leaves out what fits no variant of this printer and nothing of the person's is based on. `wanted`: materials that stay anyway.
void fit_presets_to(const std::string &maker, const std::string &model, const std::vector<std::string> &wanted);
// A material of the makers that exists but was left out?
bool left_out_material(const std::string &name);
// Takes in what was left out, for something that looks for presets of other printers; without effect when everything is there.
void all_presets();
// The same, only when this name belongs to one of them: nobody may give it to a preset of their own.
void all_presets_for(Slic3r::Preset::Type type, const std::string &name);
// The same, only when a project or print file names a preset that is not there.
void all_presets_for(const Slic3r::DynamicPrintConfig &config);

} // namespace orca
