// The presets as a plugin changes them (slic3r/plugin/host/PluginHostPresets.cpp, compiled from upstream): it selects a
// preset and sets values through the Tab stand-in, which are the app's own "presets.select" and "config.set" commands,
// so a plugin's change passes the same checks and questions as one made by hand.
#include <map>
#include <memory>
#include <set>

#include "Core.hpp"
#include "Host.hpp"
#include "Plater.hpp"
#include "libslic3r/PresetBundle.hpp"
#include "slic3r/GUI/GUI_App.hpp"
#include "slic3r/GUI/PresetComboBoxes.hpp"
#include "slic3r/GUI/Tab.hpp"
#include "slic3r/GUI/format.hpp"

using namespace Slic3r;

namespace orca {
void presets_changed();                // Presets.cpp
void filaments_auto_flush(int idx);    // Filaments.cpp
}

namespace Slic3r { namespace GUI {

static const char *command_type(Preset::Type type) { return type == Preset::TYPE_PRINT ? "print" : type == Preset::TYPE_FILAMENT ? "filament" : "printer"; }

void PresetComboBox::update()
{
    m_items.clear();
    for (const orca::json &p : orca::Core::get().call("presets.list", {{"type", command_type(m_type)}}))
        m_items.emplace_back(p.at("name").get<std::string>(), p.at("label").get<std::string>());
}

Tab::Tab(Preset::Type type)
    : m_type(type), m_preset_bundle(orca::Core::get().preset_bundle.get()), m_presets(&orca::collection(type)),
      m_config(&m_presets->get_edited_preset().config), m_combo(type) {}

TabPresetComboBox *Tab::get_combo_box()
{
    m_combo.update();
    return &m_combo;
}

bool Tab::select_preset(const std::string &name)
{
    // the Filament page edits the first slot, so the app gives that slot the preset too; a plugin names its slot itself
    std::vector<std::string> &slots = m_preset_bundle->filament_presets;
    const std::string first = slots.empty() ? std::string() : slots.front();
    const orca::json state = orca::Core::get().call("presets.select", {{"type", command_type(m_type)}, {"name", name}});
    if (m_type == Preset::TYPE_FILAMENT && !slots.empty() && slots.front() != first) {
        m_preset_bundle->set_filament_preset(0, first);
        orca::presets_changed();
    }
    return !state.value("canceled", false);
}

// the value is in the edited preset already: "config.set" takes it through the follow-ups of a change by hand
bool Tab::commit_preset_config_value(const std::string &opt_key)
{
    const ConfigOption *opt = m_config->option(opt_key);
    const std::string value = opt->type() == coString ? static_cast<const ConfigOptionString *>(opt)->value : opt->serialize();
    orca::Core::get().call("config.set", {{"type", command_type(m_type)}, {"key", opt_key}, {"value", value}});
    return true;
}

void Tab::update_dirty()
{
    m_presets->update_dirty();
    orca::presets_changed();
}

#include "slic3r/GUI/PluginsApp.inc.tabfn"
#include "slic3r/GUI/PluginsApp.inc.tab"

Tab *GUI_App::get_tab(Preset::Type type)
{
    if (type != Preset::TYPE_PRINT && type != Preset::TYPE_FILAMENT && type != Preset::TYPE_PRINTER) return nullptr;
    static std::map<Preset::Type, std::unique_ptr<Tab>> tabs;
    std::unique_ptr<Tab> &tab = tabs[type];
    if (!tab) tab = std::make_unique<Tab>(type);
    return tab.get();
}

std::vector<PlaterPresetComboBox *> &Sidebar::combos_filament()
{
    static std::vector<std::unique_ptr<PlaterPresetComboBox>> combos;
    static std::vector<PlaterPresetComboBox *>                list;
    const size_t n = orca::Core::get().preset_bundle->filament_presets.size();
    while (combos.size() < n) combos.push_back(std::make_unique<PlaterPresetComboBox>(Preset::TYPE_FILAMENT));
    list.clear();
    for (size_t i = 0; i < n; ++i) {
        combos[i]->update();
        list.push_back(combos[i].get());
    }
    return list;
}

void Sidebar::auto_calc_flushing_volumes(int filament_idx) { orca::filaments_auto_flush(filament_idx); }

void Plater::update_project_dirty_from_presets()
{
    orca::Plater::get().dirty = true;
    orca::presets_changed();
}

}} // namespace Slic3r::GUI
