#pragma once
#include <atomic>
#include <nlohmann/json.hpp>
#include <string>

namespace orca {

// What would go wrong if a printer got this print file (src/toolpaths/src/check.rs, the words are lookkit/src/file_check.rs). Null when it can't be
// read or `cancel` was set meanwhile.
nlohmann::json file_check(const std::string &path, const std::atomic<bool> *cancel = nullptr);

struct PlateSlice;
// Before a print file is saved or sent: what would spoil the print is asked about, once for each slicing. Throws when the person goes back.
void before_it_leaves(PlateSlice &slice);

} // namespace orca
