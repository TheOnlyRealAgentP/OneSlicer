// What "Prints" keeps of a print that starts (lookkit/src/prints.rs): a small picture of the plate, and where its parts stand
// (mm from the front left corner), which arrange can use to spare the plate.
#include <map>
#include <set>

#include <boost/nowide/fstream.hpp>

#include "Core.hpp"
#include "Plater.hpp"
#include "Thumbnails.hpp"
#include "libslic3r/GCode/Thumbnails.hpp"

using namespace Slic3r;

namespace orca {

static json facts(const json &a)
{
    Plater   &p     = Plater::get();
    const int plate = a.value("plate", p.current_plate);
    if (plate < 0 || plate >= int(p.plates.size())) throw CommandError("no such plate");
    // of an opened print file there is no part that could be moved or drawn
    if (p.opened_file()) return {{"spots", json::array()}, {"parts", 0}, {"plate", nullptr}, {"picture", false}, {"movable", false}, {"avoid", json::array()}};
    const ThumbScene    scene = thumb_scene(plate);
    const BoundingBoxf3 bed   = p.plate_box(plate);

    // one box for each copy
    std::map<unsigned, BoundingBoxf3> boxes;
    for (const ThumbScene::Item &i : scene.items) boxes[i.object_id].merge(i.bbox);
    json spots = json::array();
    for (const auto &[id, b] : boxes) spots.push_back({b.min.x() - bed.min.x(), b.min.y() - bed.min.y(), b.size().x(), b.size().y()});
    json out = {{"spots", spots}, {"parts", boxes.size()}, {"plate", {bed.size().x(), bed.size().y()}}, {"picture", false}};

    // may arrange move all of it (lookkit/src/wear.rs)? Only on a plate with four corners, without a prime tower, which has a place of its own
    const DynamicPrintConfig &c     = Core::get().full_config();
    const Pointfs             shape = p.bed_shape();
    const bool corners = std::all_of(shape.begin(), shape.end(), [&](const Vec2d &v) { const double x = std::min(std::abs(v.x() - bed.min.x() + p.plate_origin(plate).x()), std::abs(v.x() - bed.max.x() + p.plate_origin(plate).x())), y = std::min(std::abs(v.y() - bed.min.y() + p.plate_origin(plate).y()), std::abs(v.y() - bed.max.y() + p.plate_origin(plate).y())); return x < 1. && y < 1.; });
    std::set<int> used;
    for (const ThumbScene::Item &i : scene.items) used.insert(i.extruder);
    out["movable"] = corners && shape.size() == 4 && !p.plates[plate].locked && !(used.size() > 1 && c.opt_bool("enable_prime_tower"));
    json avoid = json::array();
    if (const auto *area = c.option<ConfigOptionPoints>("bed_exclude_area"); area && area->values.size() >= 3) {
        const BoundingBoxf box(area->values);
        const BoundingBoxf all(shape);
        avoid.push_back({box.min.x() - all.min.x(), box.min.y() - all.min.y(), box.size().x(), box.size().y()});
    }
    out["avoid"] = avoid;

    if (const std::string path = a.value("picture", std::string()); !path.empty() && !scene.items.empty()) {
        const unsigned      size = unsigned(std::clamp(a.value("size", 240), 32, 1024));
        const ThumbnailData data = render_thumbnail(scene, size, size, ThumbView::Iso);
        const auto          png  = data.is_valid() ? GCodeThumbnails::compress_thumbnail(data, GCodeThumbnailsFormat::PNG) : nullptr;
        if (png && png->data && png->size) {
            boost::nowide::ofstream f(path, std::ios::binary | std::ios::trunc);
            f.write(static_cast<const char *>(png->data), std::streamsize(png->size));
            f.close();
            out["picture"] = f.good();
        }
    }
    return out;
}

static Commands reg({{"print.facts", facts}});

} // namespace orca
