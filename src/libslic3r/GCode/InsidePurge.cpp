#include "InsidePurge.hpp"

#include "ToolOrdering.hpp"
#include "../../toolpaths/include/toolpaths.h"
#include "../BoundingBox.hpp"
#include "../Color.hpp"
#include "../ExtrusionEntity.hpp"
#include "../Fill/FillBase.hpp"
#include "../ExtrusionEntityCollection.hpp"
#include "../Flow.hpp"
#include "../I18N.hpp"
#include "../LocalesUtils.hpp"
#include "../format.hpp"
#include "../Layer.hpp"
#include "../Print.hpp"
#include "../PrintConfig.hpp"
#include "../Surface.hpp"
#include "../ExPolygon.hpp"
#include "../libslic3r.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <map>
#include <memory>
#include <string>
#include <tuple>
#include <utility>
#include <vector>

namespace Slic3r {

// mm³ of one piece: about a tenth of what a usual change has to get rid of
static constexpr double PIECE = 12.;
// mm³ after every change, also where nothing has to be purged: the pressure in the nozzle builds up out of sight
static constexpr double START = 5.;

static long key_of(double z) { return std::lround(z * 1000.); }

// Marks infill that is only there to take up the old color (ExtrusionEntity::inset_idx, which infill does not use), and the filament that
// never comes: what is left of it is printed by nobody.
static constexpr int SPARE  = -77;
static constexpr int NOBODY = 100000;

// From here on a color is seen through what hides it, see inside_shines_through()
static constexpr double SEEN = 5.;

// Infill nobody sees; closed: it fills the layer, so that it is near a surface. Closed infill comes together with what fills its gaps.
enum class Hidden { No, Open, Closed };
static Hidden hidden_infill(const ExtrusionEntityCollection &fill)
{
    Hidden out = Hidden::No;
    for (const ExtrusionEntity *line : fill.entities)
        if (line->role() == erSolidInfill)
            out = Hidden::Closed;
        else if (line->role() == erInternalInfill)
            out = out == Hidden::Closed ? out : Hidden::Open;
        else if (line->role() != erGapFill)
            return Hidden::No;
    return out;
}

// A long line as pieces that follow each other without a gap, each of about PIECE mm³.
static void cut_line(ExtrusionEntity *line, ExtrusionEntitiesPtr &out)
{
    auto *path = dynamic_cast<ExtrusionPath*>(line);
    if (path == nullptr || path->mm3_per_mm <= 0. || path->total_volume() < 2. * PIECE) {
        out.emplace_back(line);
        return;
    }
    const Points3 &points = path->polyline.points;
    const double   longest = PIECE / path->mm3_per_mm;
    Points3        part { points.front() };
    double         length = 0.;
    auto finish = [&]() {
        auto *piece = new ExtrusionPath(*path);
        piece->polyline = Polyline3(part);
        out.emplace_back(piece);
    };
    for (size_t i = 1; i < points.size(); ++ i) {
        part.emplace_back(points[i]);
        length += unscale<double>((points[i] - points[i - 1]).cast<double>().norm());
        if (length >= longest && i + 1 < points.size()) {
            finish();
            part.assign(1, points[i]);
            length = 0.;
        }
    }
    finish();
    delete path;
}

InsidePurge::Purger InsidePurge::purger(const std::string &change_filament_gcode, bool purge_in_prime_tower)
{
    return change_filament_gcode.find("flush_length") != std::string::npos ? Purger::Told : purge_in_prime_tower ? Purger::Tower : Purger::Itself;
}

static InsidePurge::Purger purger_of(const PrintConfig &config)
{
    return InsidePurge::purger(config.change_filament_gcode.value, config.purge_in_prime_tower.value);
}

bool InsidePurge::active(const Print &print)
{
    const PrintConfig &config = print.config();
    return config.purge_inside.value && ! print.has_wipe_tower() && config.print_sequence.value == PrintSequence::ByLayer &&
           ! config.spiral_mode.value && ! config.belt_printer.value && purger_of(config) != Purger::Itself && config.filament_colour.values.size() > 1;
}

void InsidePurge::cut(Layer &layer)
{
    if (! active(*layer.object()->print()) || layer.object()->print()->extruders().size() < 2)
        return;
    for (LayerRegion *region : layer.regions()) {
        ExtrusionEntitiesPtr out;
        for (ExtrusionEntity *entity : region->fills.entities) {
            auto *fill = dynamic_cast<ExtrusionEntityCollection*>(entity);
            if (fill == nullptr || hidden_infill(*fill) == Hidden::No || fill->total_volume() < 1.5 * PIECE) {
                out.emplace_back(entity);
                continue;
            }
            // The lines of the collection in their order, handed over to smaller ones.
            std::unique_ptr<ExtrusionEntityCollection> part;
            double volume = 0.;
            ExtrusionEntitiesPtr lines;
            for (ExtrusionEntity *line : fill->entities)
                cut_line(line, lines);
            for (ExtrusionEntity *line : lines) {
                if (part == nullptr) {
                    part          = std::make_unique<ExtrusionEntityCollection>();
                    part->no_sort = fill->no_sort;
                    part->inset_idx = fill->inset_idx;
                    if (! fill->no_sort && ! fill->can_reverse())
                        part->set_reverse();
                    volume        = 0.;
                }
                volume += line->total_volume();
                part->entities.emplace_back(line);
                if (volume >= PIECE)
                    out.emplace_back(part.release());
            }
            if (part != nullptr)
                out.emplace_back(part.release());
            fill->entities.clear(); // they have moved
            delete fill;
        }
        region->fills.entities = std::move(out);
    }
}

// What a change has to get rid of, as GCode::set_extruder works it out: with the table of the nozzle that prints next, less what the
// printer pushes out by itself. `from` is the filament that was in this nozzle before, -1: none, it is clean.
static double volume_of(const PrintConfig &config, int from, int to)
{
    const size_t n = config.filament_colour.values.size();
    if (from < 0 || from == to || size_t(from) >= n || size_t(to) >= n)
        return 0.;
    const size_t nozzle = get_extruder_index(config, unsigned(to));
    const auto   matrix = get_flush_volumes_matrix(config.flush_volumes_matrix.values, nozzle, config.nozzle_diameter.values.size());
    const size_t at     = size_t(from) * n + size_t(to);
    return at < matrix.size() ? std::max(0., matrix[at] * config.flush_multiplier.get_at(nozzle) - config.grab_length.get_at(nozzle) * 2.4) : 0.;
}

static std::array<uint8_t, 3> color_of(const PrintConfig &config, int filament)
{
    ColorRGB color;
    if (! decode_color(config.filament_colour.get_at(filament), color))
        return { 128, 128, 128 };
    return { color.r_uchar(), color.g_uchar(), color.b_uchar() };
}

double InsidePurge::density(const Layer &layer, const LayerRegion &region, double now)
{
    const Print       &print  = *layer.object()->print();
    const PrintConfig &config = print.config();
    const double       most   = config.purge_inside_density.value;
    // A printer that purges as much as it is told gets the rest: that is the same amount, without denser infill.
    if (now <= 0. || now >= most || ! active(print) || purger_of(config) == Purger::Told)
        return now;
    // All areas on this height with a color of their own, and the filaments they bring.
    struct Area { double size; int wall; double thick; };
    std::vector<Area>     areas;
    std::vector<uint32_t> filaments;
    for (const PrintObject *object : print.objects())
        if (const Layer *other = object->get_layer_at_printz(layer.print_z, EPSILON))
            for (const LayerRegion *r : other->regions())
                if (! r->slices.empty()) {
                    const PrintRegionConfig &c = r->region().config();
                    areas.push_back({ area(to_expolygons(r->slices.surfaces)) * double(object->instances().size()), c.outer_wall_filament_id.value - 1,
                                      c.wall_loops.value * r->flow(frPerimeter).spacing() });
                    for (const int filament : { c.outer_wall_filament_id.value, c.sparse_infill_filament_id.value })
                        if (filament > 0)
                            filaments.emplace_back(uint32_t(filament - 1));
                }
    const size_t        n = config.filament_colour.values.size();
    std::vector<double> table(n * n);
    for (size_t from = 0; from < n; ++ from)
        for (size_t to = 0; to < n; ++ to)
            // another nozzle keeps its color
            table[from * n + to] = get_extruder_index(config, unsigned(from)) == get_extruder_index(config, unsigned(to)) ? volume_of(config, int(from), int(to)) : 0.;
    double need = inside_least(table.data(), n, filaments.data(), filaments.size());
    if (need <= 0.)
        return now;
    // The areas whose walls let no other color through take it all, as far as it goes. Three quarters of an area are about what the walls leave.
    auto hides = [&](int wall, double thick) {
        return std::none_of(filaments.begin(), filaments.end(), [&](uint32_t inside) {
            return inside_shines_through(color_of(config, int(inside)).data(), color_of(config, wall).data(), thick) >= SEEN; });
    };
    double hiding = 0., showing = 0.;
    for (const Area &a : areas)
        (hides(a.wall, a.thick) ? hiding : showing) += a.size;
    const double mm2     = SCALING_FACTOR * SCALING_FACTOR;
    const double own     = area(to_expolygons(region.slices.surfaces));
    const bool   hidden  = hides(region.region().config().outer_wall_filament_id.value - 1, region.region().config().wall_loops.value * region.flow(frPerimeter).spacing());
    if (! hidden)
        need = std::max(0., need - 0.75 * hiding * mm2 * layer.height * most / 100.);
    const double all  = hidden ? hiding : showing;
    double       room = 0.;
    for (const Surface &surface : region.fill_surfaces.surfaces)
        if (surface.surface_type == stInternal)
            room += surface.area();
    // Below zero: not even full infill is enough. Then as much as is allowed.
    const double fits = all > 0. ? 100. * inside_density(need * own / all, room * mm2, layer.height, now / 100.) : now;
    return fits < 0. ? most : std::min(fits, most);
}

// How much plastic lies above and below closed infill, in mm: up to the next surface one sees, where one is above or below it.
class Cover
{
public:
    explicit Cover(const PrintObject &object) : m_object(object), m_seen(object.layer_count()) {}

    double of(const Layer &layer, const ExtrusionEntityCollection &fill)
    {
        Points points;
        fill.collect_points(points);
        const BoundingBox box(points);
        const int         at = int(layer.id()) - int(m_object.layers().front()->id());
        for (int step = 1; step <= FAR; ++ step) {
            const int above = at + step, below = at - step;
            if (above < int(m_seen.size()) && hit(above, true, box))
                return m_object.get_layer(above)->print_z - layer.print_z;
            if (below >= 0 && hit(below, false, box))
                return layer.bottom_z() - m_object.get_layer(below)->bottom_z();
        }
        return FAR * layer.height;
    }

private:
    static constexpr int FAR = 8;
    struct Boxes { bool known { false }; std::vector<BoundingBox> top, bottom; };

    bool hit(int at, bool top, const BoundingBox &box)
    {
        Boxes &seen = m_seen[at];
        if (! seen.known) {
            seen.known = true;
            for (const LayerRegion *region : m_object.get_layer(at)->regions())
                for (const Surface &surface : region->fill_surfaces.surfaces)
                    if (surface.is_top() || surface.is_bottom())
                        (surface.is_top() ? seen.top : seen.bottom).emplace_back(get_extents(surface.expolygon));
        }
        const std::vector<BoundingBox> &boxes = top ? seen.top : seen.bottom;
        return std::any_of(boxes.begin(), boxes.end(), [&box](const BoundingBox &other) { return other.overlap(box); });
    }

    const PrintObject &m_object;
    std::vector<Boxes> m_seen;
};

void InsidePurge::add_room(const Fill &fill, const Layer &layer, LayerRegion &region, const Surface &surface, const FillParams &params)
{
    if (surface.surface_type != stInternal || params.density <= 0.f || ! active(*layer.object()->print()))
        return;
    const PrintConfig &config   = layer.object()->print()->config();
    const unsigned int filament = unsigned(region.region().config().sparse_infill_filament_id.value - 1);
    if (config.filament_soluble.get_at(filament) || config.filament_is_support.get_at(filament))
        return;
    const double now = 100. * params.density, wanted = density(layer, region, now);
    if (wanted < now + 1.)
        return;
    const std::unique_ptr<Fill> more(Fill::new_from_type(ipRectilinear));
    more->set_bounding_box(fill.bounding_box);
    more->layer_id            = fill.layer_id;
    more->z                   = fill.z;
    more->angle               = fill.angle + float(M_PI / 4.); // across the lines that are there
    more->spacing             = params.flow.spacing();
    more->print_config        = fill.print_config;
    more->print_object_config = fill.print_object_config;
    more->no_overlap_expolygons = fill.no_overlap_expolygons;
    FillParams extra        = params;
    extra.pattern           = ipRectilinear;
    extra.density           = float((wanted - now) / 100.);
    extra.multiline         = 1;
    extra.grading           = {};
    extra.adaptive_infill_mode = AdaptiveInfillMode::Disabled;
    const size_t before = region.fills.entities.size();
    more->fill_surface_extrusion(&surface, extra, region.fills.entities);
    for (size_t i = before; i < region.fills.entities.size(); ++ i)
        region.fills.entities[i]->inset_idx = SPARE;
}

bool InsidePurge::infill_depends_on(const PrintConfig &config, const std::string &opt_key)
{
    return config.purge_inside.value && (opt_key == "enable_prime_tower" || opt_key == "print_sequence" || opt_key == "flush_volumes_matrix" ||
                                         opt_key == "flush_multiplier" || opt_key == "filament_colour" || opt_key == "change_filament_gcode");
}

std::shared_ptr<const InsidePurge> InsidePurge::plan(const Print &print, ToolOrdering &order)
{
    if (! active(print))
        return nullptr;
    auto               out    = std::make_shared<InsidePurge>();
    const PrintConfig &config = print.config();
    auto alone = [&config](unsigned int filament) { return config.filament_soluble.get_at(filament) || config.filament_is_support.get_at(filament); };

    // What comes out of the nozzle is less than the paths say when a filament has a flow below one.
    double flow = 1.;
    for (const unsigned int filament : print.extruders())
        flow = std::min(flow, config.filament_flow_ratio.get_at(filament));

    // A printer that purges by itself gets what would shine through. Without one a wall that shines is better than one that is tinted.
    const bool purges = purger_of(config) == Purger::Told;
    out->m_told       = purges;
    std::map<const PrintObject*, Cover> covers;
    for (const PrintObject *object : print.objects())
        covers.emplace(object, *object);

    // the filament in the nozzle at work, and what each nozzle has in it
    int                   now = int(order.first_extruder());
    std::map<size_t, int> loaded { { get_extruder_index(config, unsigned(now)), now } };
    for (LayerTools &tools : order.layer_tools()) {
        std::vector<double>              need;
        std::vector<std::pair<int, int>> changes;
        for (const unsigned int filament : tools.extruders) {
            if (int(filament) == now)
                continue;
            changes.emplace_back(now, int(filament));
            const auto in_it = loaded.find(get_extruder_index(config, filament));
            need.emplace_back(volume_of(config, in_it == loaded.end() ? -1 : in_it->second, int(filament)));
            now = int(filament);
            loaded[get_extruder_index(config, filament)] = now;
        }
        // After a change to a filament that dissolves, or away from one, nothing may be mixed into the part.
        uint32_t good = 0;
        for (size_t k = 0; k < changes.size() && k < 32; ++ k)
            if (! alone(changes[k].first) && ! alone(changes[k].second))
                good |= uint32_t(1) << k;

        // fill: a piece of infill; without one it is the support of an object, or its interface
        struct Where { const ExtrusionEntity *fill; const PrintObject *object; size_t copy, copies; int wall; bool interface, spare; };
        std::vector<inside_place> places;
        std::vector<Where>        where;
        for (const PrintObject *object : print.objects()) {
            // Supports are thrown away. All of them on this layer follow the same change, that is how the engine keeps it.
            if (const SupportLayer *supports = object->get_support_layer_at_printz(tools.print_z, EPSILON)) {
                double body = 0., interface = 0.;
                for (const ExtrusionEntity *entity : supports->support_fills.entities)
                    (entity->role() == erSupportMaterialInterface ? interface : body) += entity->role() == erMixed ? 0. : entity->total_volume();
                const double copies = double(object->instances().size());
                if (body > 0. && object->config().support_filament.value == 0) {
                    places.push_back({ body * copies * flow, good, 0, 1000. });
                    where.push_back({ nullptr, object, 0, object->instances().size(), 0, false, false });
                }
                if (interface > 0. && object->config().support_interface_filament.value == 0) {
                    places.push_back({ interface * copies * flow, good, 0, 999. });
                    where.push_back({ nullptr, object, 0, object->instances().size(), 0, true, false });
                }
            }
            const Layer *layer = object->get_layer_at_printz(tools.print_z, EPSILON);
            if (layer == nullptr)
                continue;
            for (size_t copy = 0; copy < object->instances().size(); ++ copy)
                for (const LayerRegion *region : layer->regions()) {
                    const PrintRegionConfig &region_config = region->region().config();
                    const double walls = region_config.wall_loops.value * region->flow(frPerimeter).spacing();
                    const double shell = std::max<double>(region_config.top_shell_layers.value * layer->height, region_config.top_shell_thickness.value);
                    const int    wall  = region_config.outer_wall_filament_id.value - 1;
                    for (const ExtrusionEntity *entity : region->fills.entities) {
                        const auto *fill = dynamic_cast<const ExtrusionEntityCollection*>(entity);
                        if (fill == nullptr || hidden_infill(*fill) == Hidden::No || alone(tools.extruder(*fill, region->region())))
                            continue;
                        const bool   closed = hidden_infill(*fill) == Hidden::Closed;
                        const double hidden = std::min(walls, closed ? covers.at(object).of(*layer, *fill) : shell);
                        uint32_t     may = 0, poor = 0;
                        for (size_t k = 0; k < changes.size() && k < 32; ++ k)
                            if (good >> k & 1) {
                                // both colors come to lie behind this wall: the old one as long as it runs on, then the new one
                                const auto shines = [&](int inside) { return inside_shines_through(color_of(config, inside).data(), color_of(config, wall).data(), hidden); };
                                const bool seen   = std::max(need[k] > 0. ? shines(changes[k].first) : 0., shines(changes[k].second)) >= SEEN;
                                if (! seen)
                                    may |= uint32_t(1) << k;
                                else if (! closed && ! purges)
                                    poor |= uint32_t(1) << k;
                            }
                        // the infill that is printed anyway comes first
                        const bool spare = fill->inset_idx == SPARE;
                        places.push_back({ fill->total_volume() * flow, may, poor, spare ? hidden - 500. : hidden });
                        where.push_back({ fill, object, copy, object->instances().size(), wall, false, spare });
                    }
                }
        }

        std::vector<uint8_t> after(places.size());
        std::vector<double>  left(need.size()), shining(need.size());
        std::vector<double>  asked(need);
        for (double &volume : asked)
            volume = std::max(volume, START);
        inside_plan(asked.data(), asked.size(), places.data(), places.size(), after.data(), left.data(), shining.data());
        for (size_t i = 0; i < places.size(); ++ i)
            if (after[i] < changes.size()) {
                WipingExtrusions &wiping = tools.wiping_extrusions();
                const int         to     = changes[after[i]].second;
                out->m_inside += places[i].volume;
                if (where[i].fill == nullptr) {
                    if (where[i].interface)
                        wiping.set_support_interface_extruder_override(where[i].object, 0, to, where[i].copies);
                    else
                        wiping.set_support_extruder_override(where[i].object, 0, to, where[i].copies);
                    continue;
                }
                wiping.set_extruder_override(where[i].fill, where[i].object, where[i].copy, to, where[i].copies);
                for (const int inside : { need[after[i]] > 0. ? changes[after[i]].first : to, to }) {
                    const double shines = inside_shines_through(color_of(config, inside).data(), color_of(config, where[i].wall).data(), places[i].hidden + (where[i].spare ? 500. : 0.));
                    if (shines > out->m_shines) {
                        out->m_shines      = shines;
                        out->m_shines_pair = { inside, where[i].wall };
                    }
                }
            } else if (where[i].spare)
                tools.wiping_extrusions().set_extruder_override(where[i].fill, where[i].object, where[i].copy, NOBODY, where[i].copies);
        for (size_t k = 0; k < changes.size(); ++ k) {
            out->m_shining += shining[k];
            left[k] = std::max(0., need[k] - (asked[k] - left[k]));
            out->m_left[{ key_of(tools.print_z), changes[k].first, changes[k].second }] = left[k];
            if (left[k] > 1.)
                out->m_short.push_back({ tools.print_z, need[k], left[k], changes[k].first, changes[k].second });
        }
    }
    return out;
}

std::string InsidePurge::warning() const
{
    if (m_short.empty() || m_told)
        return {};
    double left = 0.;
    for (const Short &s : m_short)
        left += s.left;
    const auto worst = std::max_element(m_short.begin(), m_short.end(), [](const Short &a, const Short &b) { return a.left < b.left; });
    return Slic3r::format(_u8L("The old color does not fit into the part everywhere. After %1% changes of filament some of it is left, %2% mm³ in all and at most %3% mm³ at a height of %4% mm. "
                               "It tints the walls there. Denser infill, a smaller amount to purge or a prime tower helps."),
                          m_short.size(), int(std::ceil(left)), int(std::ceil(worst->left)), float_to_string_decimal_point(worst->z, 2));
}

double InsidePurge::left(double z, int from, int to, double all) const
{
    const auto it = m_left.find({ key_of(z), from, to });
    return it == m_left.end() ? all : std::min(all, it->second);
}

} // namespace Slic3r
