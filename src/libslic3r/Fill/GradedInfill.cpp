#include "GradedInfill.hpp"

#include <algorithm>
#include <cmath>
#include <cstddef>
#include <tuple>

#include "../../toolpaths/include/toolpaths.h"
#include "../Layer.hpp"
#include "../Point.hpp"
#include "../Print.hpp"
#include "../RustSlices.hpp"

namespace Slic3r {

bool Grading::operator<(const Grading &rhs) const
{
    return std::tie(steps, depth, walls, top, near_walls) < std::tie(rhs.steps, rhs.depth, rhs.walls, rhs.top, rhs.near_walls);
}

void GradedInfill::Free::operator()(graded_object *object) const { graded_free(object); }

GradedInfill::GradedInfill(const PrintObject &object)
{
    const RustSlices  slices(object);
    const tall_slices view = slices.view();
    m_object.reset(graded_new(&view));
    for (const Layer *layer : object.layers())
        m_tops.emplace_back(layer->print_z);
}

Polylines GradedInfill::grade(coordf_t print_z, const std::vector<Family> &families, Polylines &&lines, const std::vector<unsigned> &families_of,
                              const Grading &grading, coordf_t spacing) const
{
    const auto layer = std::lower_bound(m_tops.begin(), m_tops.end(), print_z - EPSILON);
    if (grading.steps < 1 || ! m_object || layer == m_tops.end() || lines.size() != families_of.size())
        return std::move(lines);
    std::vector<graded_family> f;
    for (const Family &family : families)
        f.push_back({ { std::cos(family.normal_angle), std::sin(family.normal_angle) }, unscaled(family.first), unscaled(family.spacing) });
    std::vector<graded_line> l;
    l.reserve(lines.size());
    for (size_t i = 0; i < lines.size(); ++ i) {
        const Vec2d a = unscaled(lines[i].first_point()), b = unscaled(lines[i].last_point());
        l.push_back({ { a.x(), a.y() }, { b.x(), b.y() }, families_of[i] });
    }
    // An end stops a quarter of a line before the middle of the line it meets.
    const grading_t g{ uint32_t(grading.steps), grading.depth, grading.walls, grading.top, grading.near_walls, 0.25 * spacing };
    Polylines       out;
    graded_grade(m_object.get(), size_t(layer - m_tops.begin()), f.data(), f.size(), l.data(), l.size(), &g,
        [](void *user, const double *corners, size_t n) {
            Polyline &line = static_cast<Polylines*>(user)->emplace_back();
            for (size_t i = 0; i < n; ++ i)
                line.points.emplace_back(Point::new_scale(corners[2 * i], corners[2 * i + 1]));
        }, &out);
    return out;
}

} // namespace Slic3r
