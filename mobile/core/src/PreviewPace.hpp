// When the preview is drawn as the light picture (libvgcode, LightPicture.hpp) instead of the full one: while the view or a slider is moved, on a
// device that needs too long for the full one. How long it needs is measured, not guessed from its name.
#pragma once
#include <algorithm>
#include <atomic>
#include <chrono>

#include <nlohmann/json.hpp>

namespace orca {

bool drawn_by_processor();   // Preview.cpp; GL thread

class PreviewPace
{
public:
    enum Mode { Auto, Always, Never };   // Preferences / the preview's menu: "Lighter preview while it moves"

    // any thread
    void moved() { m_moved = now(); }                                  // the view, or a slider of the preview
    void hold(bool on) { m_held = on; if (!on) moved(); }              // a finger or the mouse button is down, on the view or on a slider
    void set_mode(Mode m) { m_mode = m; }
    Mode mode() const { return m_mode; }

    // GL thread. software: the picture is made by the processor. Until it is measured that is taken for slow.
    void renderer(bool software) { m_software = software; if (m_times == 0) m_each_us = software ? 12. : 0.; }
    // lines: how many the full picture has from here
    bool light(size_t lines)
    {
        m_lines = lines;
        m_full  = m_each_us * double(lines) / 1000.;   // ms
        // Once a print turned out to be too much it stays so until it is far less: no going back and forth. As long as nothing is known of the
        // device, a large print begins with the light picture, too: it is there at once, and then the full one shows how fast it is.
        m_slow = (m_times == 0 && !m_software && lines > 50000) || (m_slow ? m_full > 10. : m_full > 25.);
        m_waits = m_measures = false;
        if (m_mode == Never || (m_mode == Auto && !m_slow)) { m_measures = wants_measure(); return m_light = false; }
        if (m_software && m_full > MOST_AT_REST) return m_light = true;   // at rest, too: nobody waits that long for a picture
        m_waits = now() - m_moved < (m_held ? 600. : 150.);
        if (!m_waits) m_measures = wants_measure();
        return m_light = m_waits;
    }
    // the picture that was just drawn is the light one, and the full one comes when nothing moves any more
    bool waits() const { return m_waits; }
    // Shall the full picture that was just drawn be measured? The first ones, and when there are many more lines than before. Whoever draws reads a
    // point of it when all of it is ordered: then it is finished. That is done a few times only, for it holds up the graphics chip.
    bool measures() const { return m_measures; }
    void measured(double ms)
    {
        const double each = ms * 1000. / double(m_lines);
        m_each_us = m_times == 0 || m_lines > 3 * m_most ? each : std::min(m_each_us, each);   // what disturbed it only made it longer
        m_most = std::max(m_most, m_lines);
        ++m_times;
        m_measures = false;
    }
    nlohmann::json state() const { return {{"light", m_light}, {"lines", m_lines}, {"full_ms", m_full}, {"measured", m_times}, {"software", m_software}}; }
    static double now() { return std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now().time_since_epoch()).count(); }

private:
    static constexpr double MOST_AT_REST = 1000.;
    bool wants_measure() const { return m_lines >= 2000 && (m_times == 0 || m_lines > 3 * m_most || (m_times < 3 && m_lines * 2 > m_most)); }
    std::atomic<double>     m_moved{-1e9};
    std::atomic<bool>       m_held{false};
    std::atomic<Mode>       m_mode{Auto};
    bool                    m_software{false}, m_slow{false}, m_waits{false}, m_measures{false}, m_light{false};
    double                  m_each_us{0}, m_full{0};
    size_t                  m_lines{0}, m_most{0};
    int                     m_times{0};
};

} // namespace orca
