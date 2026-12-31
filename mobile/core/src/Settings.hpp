#pragma once
#include <nlohmann/json.hpp>
#include <string>

namespace orca {
nlohmann::json presets_state();
void           presets_changed();
// what holds while the setting `key` of a material is not set ("nil"): the value of the printer or, then *by_print, of the print settings; empty: it is no such setting
std::string    value_instead(const std::string &key, bool *by_print = nullptr);
// for a print setting: which materials of the project have a value of their own instead, in words; empty: none
std::string    own_values_of_materials(const std::string &key);
bool           may_leave_presets(const std::string &new_name);   // asks about unsaved changes (Presets.cpp)
std::string    next_filament_color();   // Plater::get_next_color_for_filament (Presets.cpp)
} // namespace orca
