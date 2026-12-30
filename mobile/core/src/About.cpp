// Help > About and License Info: our own texts, with upstream's history paragraph, build label and library list.
#include <string>
#include <vector>

#include "Core.hpp"
#include "libslic3r/Utils.hpp"
#include "libslic3r/libslic3r.h"
#include "libslic3r_version.h"
#include "slic3r/GUI/BuildCommit.hpp"
#include "slic3r/GUI/I18N.hpp"
#include "slic3r/GUI/format.hpp"

using namespace Slic3r;

namespace orca {
namespace {
struct CopyrightsDialog
{
    struct Entry {
        Entry(const std::string &lib_name, const std::string &copyright, const std::string &link) : lib_name(lib_name), copyright(copyright), link(link) {}
        std::string lib_name, copyright, link;
    };
    std::vector<Entry> m_entries;
    void fill_entries();
};
#include "slic3r/GUI/AboutEntries.inc"

json about(const json &)
{
    CopyrightsDialog c;
    c.fill_entries();
    c.m_entries.emplace_back("Ruff's Python parser", "Copyright (c) 2022 Charles Marsh, MIT", "https://github.com/astral-sh/ruff");   // the plugin maker
    json libs = json::array();
    for (auto &e : c.m_entries) libs.push_back({{"name", e.lib_name}, {"link", e.link}});
    const bool dark = Core::get().app_config->get("dark_color_mode") == "1";
    return {{"title", (boost::format(_utf8(L("About %s"))) % "OneSlicer").str()},
            {"name", "OneSlicer"},
            {"version", std::string("engine: OrcaSlicer ") + SoftFever_VERSION},
            // TRN %s is the commit the application was built from
            {"build", GUI::format(_u8L("Build %s"), GUI::build_commit_label)},
            {"text", {_u8L("Open-source slicing stands on a tradition of collaboration and attribution. Slic3r, created by Alessandro Ranellucci and the RepRap community, laid the foundation. PrusaSlicer by Prusa Research built on that work, Bambu Studio forked from PrusaSlicer, and SuperSlicer extended it with community-driven enhancements. Each project carried the work of its predecessors forward, crediting those who came before."),
                      "OneSlicer is a changed version of OrcaSlicer, made since December 2026. The Android app began as orcaslicer-android by Lucas Coraca. It is an early test version and comes without any warranty.",
                      "OneSlicer is independent. It is not made, checked or supported by OrcaSlicer, Bambu Lab, Creality, Prusa or any other printer maker."}},
            {"copyright", _u8L("Copyright(C) 2026 OrcaSlicer Pte Ltd All Rights Reserved") + "\nFree software under the GNU AGPL, version 3. Source code:"},
            {"site", "https://github.com/TheOnlyRealAgentP/OneSlicer"},
            {"privacy", "https://theonlyrealagentp.github.io/OneSlicer/privacy.html"},
            {"license_button", _u8L("License Info")},
            // CopyrightsDialog::get_html_text
            {"license", {{"title", _u8L("License")},
                         {"licensed", "OneSlicer and OrcaSlicer are licensed under "},
                         {"gpl", _u8L("GNU Affero General Public License, version 3")},
                         {"gpl_link", "https://www.gnu.org/licenses/agpl-3.0.html"},
                         {"based", std::string("OneSlicer is based on OrcaSlicer. ") + _u8L("Orca Slicer is based on PrusaSlicer and BambuStudio")},
                         {"libraries", _u8L("Libraries")},
                         {"uses", _u8L("This software uses open source components whose copyright and other proprietary rights belong to their respective owners")},
                         {"entries", libs}}}};
}
} // namespace

static Commands reg({{"app.about", about}});

} // namespace orca
