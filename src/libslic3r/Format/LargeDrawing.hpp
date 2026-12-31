#pragma once
// Drawings with very many lines (SVG files). The program around this library can lend a hand with them: it makes plates from their outlines, says how much
// work an outline is, and lets people stop. Where nobody does, everything goes the usual way.
#include <cstddef>
#include <functional>
#include <stdexcept>
#include <vector>

#include "../Point.hpp"
#include "../Polygon.hpp"
#include "../Polyline.hpp"
#include "../TriangleMesh.hpp"

namespace Slic3r::LargeDrawing {

struct Stopped : std::runtime_error { using std::runtime_error::runtime_error; };   // by the user
struct Refused : std::runtime_error { using std::runtime_error::runtime_error; };   // with a sentence for the user

struct Help
{
    // A closed plate from 0 up to `height`; empty when nothing is inside. Every ring is closed by itself. Throws Refused or Stopped.
    std::function<indexed_triangle_set(const std::vector<std::vector<Vec2d>> &rings, bool even_odd, double height)> plate;
    // How many steps a sweep over these outlines takes: x() from left to right, y() from below to above, as Clipper goes.
    std::function<Vec2d(const Polygons &closed, const Polylines &open)> sweep;
    // Called between two steps of the work. Throws Stopped.
    std::function<void()> go_on;
};
Help &help();
inline void go_on() { if (help().go_on) help().go_on(); }
// Clipper asks this in the thread that called here, at every height its sweep comes to; false stops it, and what it gives then is worth nothing: go_on has to
// follow. nullptr: it asks nobody.
void clipper_asks(bool (*keep_going)());

// Throws Refused when Clipper would be busy for too long with these outlines (LargeDrawing.cpp: how long that is).
void check_sweep(const Polygons &closed, const Polylines &open);
// Is this line work for Clipper only when it is turned by 90 degrees? Throws Refused when it would be busy for too long either way.
bool turn_for_sweep(const Polyline &open);

} // namespace Slic3r::LargeDrawing
