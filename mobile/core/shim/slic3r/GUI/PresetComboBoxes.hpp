// Stand-in for slic3r/GUI/PresetComboBoxes.hpp: the app's preset lists ("presets.list"), in which a plugin finds a
// preset by the name people see (PluginHostPresets.cpp; PluginPresets.cpp fills them)
#pragma once
#include <cstddef>
#include <string>
#include <utility>
#include <vector>
#include "libslic3r/Preset.hpp"
#include "wx/string.h"

namespace Slic3r { namespace GUI {

class PresetComboBox
{
public:
    enum LabelItemType : std::size_t { LABEL_ITEM_DISABLED = 0xffffff03, LABEL_ITEM_MAX = 0xffffff0b };
    enum FilamentAMSType : unsigned int { ORIGINAL, FROM_AMS };

    explicit PresetComboBox(Preset::Type type) : m_type(type) {}
    void     update();
    int      GetCount() const { return int(m_items.size()); }
    wxString GetItemAlias(int item) const { return m_items[size_t(item)].first; }   // the preset's own name
    wxString GetString(int item) const { return m_items[size_t(item)].second; }     // the name shown
    void    *GetClientData(int) const { return nullptr; }                           // no headings between the presets
    int      GetFlag(int) const { return ORIGINAL; }
    void     set_filament_idx(int) {}
    void     set_sync_badge(bool) {}

private:
    Preset::Type                                     m_type;
    std::vector<std::pair<std::string, std::string>> m_items;
};
class TabPresetComboBox : public PresetComboBox { public: using PresetComboBox::PresetComboBox; };
class PlaterPresetComboBox : public PresetComboBox { public: using PresetComboBox::PresetComboBox; };

}} // namespace Slic3r::GUI
