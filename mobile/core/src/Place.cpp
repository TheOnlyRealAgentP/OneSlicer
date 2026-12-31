#include "Place.hpp"
#include "Core.hpp"
#include "I18n.hpp"
#include "Plater.hpp"
#include "PrimeTower.hpp"
#include "libslic3r/ClipperUtils.hpp"
#include "libslic3r/Model.hpp"
#include "slic3r/GUI/I18N.hpp"
#include "slic3r/GUI/MsgDialog.hpp"

using namespace Slic3r;

namespace orca {

Vec2f nearest_empty_cell(Plater &p, Vec2f start_point, Vec2f step);   // Project.cpp

namespace {

constexpr double GAP       = 5.;   // between two things: room for a brim and for the nozzle
constexpr size_t MAX_PLATES = 36;  // PartPlateList::MAX_PLATES_COUNT

platekit_box flat(const BoundingBoxf3 &b) { return {b.min.x(), b.min.y(), b.max.x(), b.max.y()}; }

Vec2d plate_middle()
{
    const BoundingBoxf3 b = Plater::get().plate_box(Plater::get().current_plate);
    return {b.center().x(), b.center().y()};
}

BoundingBoxf3 box_of(const Instances &things)
{
    BoundingBoxf3 all;
    for (auto &[o, i] : things) all.merge(Plater::get().model().objects[o]->instance_bounding_box(i));
    return all;
}

void move_to(const Instances &things, const BoundingBoxf3 &box, const Vec2d &middle)
{
    const Vec3d by(middle.x() - box.center().x(), middle.y() - box.center().y(), 0.);
    for (auto &[o, i] : things) {
        ModelObject *mo = Plater::get().model().objects[o];
        mo->instances[i]->set_offset(mo->instances[i]->get_offset() + by);
        mo->invalidate_bounding_box();
    }
}

} // namespace

FreePlaces::FreePlaces(const std::set<std::pair<int, int>> &ignore)
{
    Plater &p = Plater::get();
    p.update_plates();
    const BoundingBoxf3 bed = p.plate_box(p.current_plate);
    m_bed = flat(bed);
    // a round or cut plate: only the square that is on it for certain
    const Pointfs shape = p.bed_shape();
    double twice_area = 0;
    for (size_t i = 0; i < shape.size(); ++i) twice_area += cross2(shape[i], shape[(i + 1) % shape.size()]);
    if (std::abs(twice_area) / 2 < 0.98 * bed.size().x() * bed.size().y()) {
        const double x = bed.size().x() * (1 - M_SQRT1_2) / 2, y = bed.size().y() * (1 - M_SQRT1_2) / 2;
        m_bed = {m_bed.min_x + x, m_bed.min_y + y, m_bed.max_x - x, m_bed.max_y - y};
    }
    const Model &m = p.model();
    for (int o = 0; o < int(m.objects.size()); ++o)
        for (int i = 0; i < int(m.objects[o]->instances.size()); ++i)
            if (!ignore.count({o, i})) take(m.objects[o]->instance_bounding_box(i));
    for (const BoundingBoxf3 &b : exclude_boxes(p.plate_origin(p.current_plate))) take(b);
    for (const TowerVolume &t : wipe_tower_volumes())
        if (t.plate == p.current_plate) take(t.bbox);
}

void FreePlaces::take(const BoundingBoxf3 &box)
{
    if (box.defined) m_taken.push_back(flat(box));
}

bool FreePlaces::fits_empty_plate(const Vec2d &size) const { return size.x() <= m_bed.max_x - m_bed.min_x && size.y() <= m_bed.max_y - m_bed.min_y; }

std::optional<Vec2d> FreePlaces::find(const Vec2d &size, const Vec2d &wanted) const
{
    for (const double gap : {GAP, 1.}) {
        double x = wanted.x(), y = wanted.y();
        if (platekit_free_place(&m_bed, m_taken.data(), m_taken.size(), size.x(), size.y(), gap, &x, &y)) return Vec2d(x, y);
    }
    return std::nullopt;
}

void place_added(std::vector<Instances> groups, std::vector<Vec2d> beside)
{
    Plater &p = Plater::get();
    std::set<std::pair<int, int>> waiting;
    for (const Instances &g : groups) waiting.insert(g.begin(), g.end());
    if (groups.empty()) return;
    p.update_plates();
    const auto &there = p.plates[p.current_plate].instances;
    bool       empty  = std::all_of(there.begin(), there.end(), [&](const auto &i) { return waiting.count(i) > 0; });
    FreePlaces places(waiting);
    bool       asked = false, more_plates = false;
    for (size_t n = 0; n < groups.size(); ++n) {
        const Instances things = groups[n];
        if (things.empty()) continue;
        BoundingBoxf3 box = box_of(things);
        const Vec2d   size(box.size().x(), box.size().y());
        if (things.size() > 1 && !places.fits_empty_plate(size)) {   // too much for one plate: one by one
            for (const auto &one : things) {
                groups.push_back({one});
                if (!beside.empty()) beside.push_back(beside[n]);
            }
            continue;
        }
        Vec2d to = beside.empty() ? plate_middle() : beside[n];
        if (!empty) {
            std::optional<Vec2d> free = places.find(size, to);
            if (!free && places.fits_empty_plate(size) && p.plates.size() < MAX_PLATES) {
                if (!asked) {
                    GUI::MessageDialog dlg(nullptr, _u8L("There is no room left on this plate. Go on with a new plate?"), _u8L("The plate is full"),
                                           wxYES_NO | wxYES_DEFAULT | wxICON_QUESTION);
                    dlg.SetButtonLabel(wxID_YES, _u8L("New plate"), true);
                    dlg.SetButtonLabel(wxID_NO, _u8L("Leave it here"));
                    more_plates = dlg.ShowModal() == wxID_YES;
                    asked       = true;
                }
                if (more_plates) {
                    p.resize_plates(p.plates.size() + 1);
                    p.current_plate = int(p.plates.size()) - 1;
                    beside.clear();   // the rest belongs to the new plate
                    places = FreePlaces(waiting);
                    box    = box_of(things);   // the plates may have moved
                    free   = plate_middle();
                }
            }
            if (free) to = *free;
            else {
                const Vec2f cell = nearest_empty_cell(p, to.cast<float>(), {10, 10});
                to = cell.cast<double>();
            }
        }
        move_to(things, box, to);
        for (const auto &one : things) waiting.erase(one);
        places.take(box_of(things));
        empty = false;
    }
    p.update_plates();
}

} // namespace orca
