// Stand-in for slic3r/GUI/Tab.hpp: the settings tabs follow a preset reload (the app reloads its pages from the
// "presets" event); a plugin selects a preset and changes its settings through them (PluginPresets.cpp)
#pragma once
#include <string>
#include <utility>
#include <vector>
#include <boost/any.hpp>
#include "libslic3r/PresetBundle.hpp"
#include "slic3r/GUI/PresetComboBoxes.hpp"

namespace Slic3r { namespace GUI {
class Tab
{
public:
    explicit Tab(Preset::Type type);
    void reload_config() {}
    void update_changed_ui() {}

    bool               supports_printer_technology(const PrinterTechnology tech) const { return m_type == Preset::TYPE_PRINTER || tech == ptFFF; }
    TabPresetComboBox *get_combo_box();
    // the app's preset selection with its question about unsaved changes; false when the person kept the old preset
    bool               select_preset(const std::string &name);
    // compiled from upstream: every value is checked first, a failure puts the old settings back
    void               apply_preset_config_values(const std::vector<std::pair<std::string, std::string>> &values);

private:
    bool commit_preset_config_value(const std::string &opt_key);
    void load_key_value(const std::string &, const boost::any &, bool = false) {}
    void update_dirty();
    void update() {}

    Preset::Type        m_type;
    PresetBundle       *m_preset_bundle;
    PresetCollection   *m_presets;
    DynamicPrintConfig *m_config;
    TabPresetComboBox   m_combo;
};
}} // namespace Slic3r::GUI
