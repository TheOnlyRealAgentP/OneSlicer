// SavePresetDialog.hpp's name check, shared by saving a preset and the printer connection dialog (Presets.cpp compiles it)
#pragma once
#include <string>

#include "libslic3r/Preset.hpp"
#include "wx/string.h"

namespace Slic3r { namespace GUI {
#include "slic3r/GUI/PresetNameStatus.inc"
PresetNameStatus check_preset_name(const PresetCollection &presets, const std::string &name, wxString &info_line);
}} // namespace Slic3r::GUI
