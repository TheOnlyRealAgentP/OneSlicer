#include "Wiki.hpp"
#include "AppName.h"
#include "Core.hpp"

namespace orca {

std::string wiki_page(const std::string &page)
{
    const size_t at = page.find('#');
    const std::string name = page.substr(0, at);
    return APP_WIKI + (name.empty() ? name : name + ".html") + (at == std::string::npos ? std::string() : page.substr(at));
}

std::string wiki_instead_of(const std::string &link)
{
    static const std::string theirs = "https://www.orcaslicer.com/wiki/";
    if (link.compare(0, theirs.size(), theirs) != 0) return link;
    // the tips of the day (resources/data/hints.ini)
    static const std::map<std::string, const char *> places = {
        {"quality_settings_precision#precise-wall", "settings#precise_outer_wall"},
        {"material_temperatures#print-chamber-temperature", "settings#chamber_temperature"},
        {"material_cooling#auxiliary-part-cooling-fan", "settings#additional_cooling_fan_speed"},
        {"material_cooling#activate-air-filtration", "settings#activate_air_filtration"},
        {"calibration_guide", "calibration"},
    };
    const auto it = places.find(link.substr(theirs.size()));
    return it == places.end() ? std::string() : wiki_page(it->second);
}

} // namespace orca

// for the screens; without the engine, so that help also opens while it slices
static orca::PureCommands reg({{"wiki.url", [](const orca::json &a) -> orca::json { return orca::wiki_page(a.value("page", std::string())); }}});
