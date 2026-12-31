#include <catch2/catch_all.hpp>
#include <catch2/catch_test_macros.hpp>
#include <catch2/catch_approx.hpp>

#include <igl/Hit.h>
#include <cstddef>
#include <libslic3r/TriangleMesh.hpp>
#include <libslic3r/AABBTreeIndirect.hpp>
#include <libslic3r/AABBTreeLines.hpp>
#include <vector>
#include "libslic3r/Point.hpp"

using namespace Slic3r;

TEST_CASE("Building a tree over a box, ray caster and closest query", "[AABBIndirect]")
{
    TriangleMesh tmesh = make_cube(1., 1., 1.);

    auto tree = AABBTreeIndirect::build_aabb_tree_over_indexed_triangle_set(tmesh.its.vertices, tmesh.its.indices);
    REQUIRE(! tree.empty());

    igl::Hit<float> hit;
	bool intersected = AABBTreeIndirect::intersect_ray_first_hit(
		tmesh.its.vertices, tmesh.its.indices,
		tree,
		Vec3d(0.5, 0.5, -5.),
		Vec3d(0., 0., 1.),
		hit);

    REQUIRE(intersected);
    REQUIRE(hit.t == Catch::Approx(5.));

    std::vector<igl::Hit<float>> hits;
	bool intersected2 = AABBTreeIndirect::intersect_ray_all_hits(
		tmesh.its.vertices, tmesh.its.indices,
		tree,
        Vec3d(0.3, 0.5, -5.),
		Vec3d(0., 0., 1.),
		hits);
    REQUIRE(intersected2);
    REQUIRE(hits.size() == 2);
    REQUIRE(hits.front().t == Catch::Approx(5.));
    REQUIRE(hits.back().t == Catch::Approx(6.));

    size_t hit_idx;
    Vec3d  closest_point;
    double squared_distance = AABBTreeIndirect::squared_distance_to_indexed_triangle_set(
		tmesh.its.vertices, tmesh.its.indices,
		tree,
        Vec3d(0.3, 0.5, -5.),
		hit_idx, closest_point);
    REQUIRE(squared_distance == Catch::Approx(5. * 5.));
    REQUIRE(closest_point.x() == Catch::Approx(0.3));
    REQUIRE(closest_point.y() == Catch::Approx(0.5));
    REQUIRE(closest_point.z() == Catch::Approx(0.));

    squared_distance = AABBTreeIndirect::squared_distance_to_indexed_triangle_set(
		tmesh.its.vertices, tmesh.its.indices,
		tree,
        Vec3d(0.3, 0.5, 5.),
		hit_idx, closest_point);
    REQUIRE(squared_distance == Catch::Approx(4. * 4.));
    REQUIRE(closest_point.x() == Catch::Approx(0.3));
    REQUIRE(closest_point.y() == Catch::Approx(0.5));
    REQUIRE(closest_point.z() == Catch::Approx(1.));
}

// Boxes of 64 bit numbers are compared in halves on some processors: a lower half has no sign (deps/Eigen, the patch for it).
TEST_CASE("Lines many meters apart are found in their tree", "[AABBIndirect]")
{
    Lines lines;
    for (coord_t i = 0; i < 4000; ++i) {   // zigzags in a row of 40 m
        const coord_t x = i * 10'000'000;
        lines.emplace_back(Point(x, coord_t(0)), Point(x + 9'000'000, coord_t(5'000'000)));
        lines.emplace_back(Point(x, coord_t(5'000'000)), Point(x + 9'000'000, coord_t(0)));
    }
    const auto tree = AABBTreeLines::build_aabb_tree_over_indexed_lines(lines);
    size_t found = 0;
    for (const Line &line : lines)
        found += AABBTreeLines::get_intersections_with_line<false, Point, Line>(lines, tree, line).size();
    REQUIRE(found == lines.size());
}
