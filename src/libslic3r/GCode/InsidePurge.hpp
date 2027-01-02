#pragma once

#include <cstddef>
#include <map>
#include <memory>
#include <string>
#include <tuple>
#include <utility>
#include <vector>

namespace Slic3r {

class Fill;
class Layer;
class LayerRegion;
class Print;
class PrintConfig;
class Surface;
struct FillParams;
class ToolOrdering;

// No tower (purge_inside): after a change of filament the old color goes into infill and supports, before a visible line begins. OrcaSlicer
// can do that beside a prime tower (WipingExtrusions, flush_into_infill); here it is planned without one, over the whole layer at once, and
// what finds no room is known: the printer's own purge gets it, or the person is told. The plan itself is src/toolpaths/src/inside.rs.
class InsidePurge
{
public:
    // One change of filament that could not get rid of everything
    struct Short { double z, need, left; int from, to; };

    static bool active(const Print &print);
    // Who gets rid of the old color without us: nobody, so that a tower is needed (we can do it instead), the printer as much as it is told,
    // or the printer by itself at every change, whatever we do.
    enum class Purger { Tower, Told, Itself };
    static Purger purger(const std::string &change_filament_gcode, bool purge_in_prime_tower);

    // Layer::make_fills, after sparse infill: more lines across it, as many as the old color may need on this layer and purge_inside_density
    // allows. plan() prints those that are needed and leaves out the others.
    static void add_room(const Fill &fill, const Layer &layer, LayerRegion &region, const Surface &surface, const FillParams &params);
    // Print::invalidate_state_by_config_options: these lines are other ones then
    static bool infill_depends_on(const PrintConfig &config, const std::string &opt_key);

    // Layer::make_fills: cuts infill into pieces small enough to be shared between the changes of a layer. Their order stays.
    static void cut(Layer &layer);

    // Print::process: marks which lines follow which change, in `order`, and keeps what is left over.
    static std::shared_ptr<const InsidePurge> plan(const Print &print, ToolOrdering &order);

    // GCode::set_extruder: what is still to be purged for this change, of `all` mm³
    double left(double z, int from, int to, double all) const;

    // For the person; empty when everything fits, or when the printer throws the rest away
    std::string warning() const;
    const std::vector<Short>& shortages() const { return m_short; }
    double                    inside() const { return m_inside; }
    // What shines through the walls most: the distance of the colors as it is seen, see inside_shines_through()
    double                    shines() const { return m_shines; }
    // mm³ that went to where it is seen, for want of a better place
    double                    shining() const { return m_shining; }
    // which filament shines through the walls of which
    std::pair<int, int>       shines_pair() const { return m_shines_pair; }

private:
    static double density(const Layer &layer, const LayerRegion &region, double now);

    std::map<std::tuple<long, int, int>, double> m_left;
    std::vector<Short>                           m_short;
    double                                       m_inside { 0. };
    bool                                         m_told { false };
    double                                       m_shines { 0. };
    double                                       m_shining { 0. };
    std::pair<int, int>                          m_shines_pair { -1, -1 };
};

} // namespace Slic3r
