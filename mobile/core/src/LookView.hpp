// What the new screens need from the 3D view and the presets: colors by role, a view without cube and plate icons, the
// camera for things that lie over the picture, values against the preset, and checks before slicing.
#pragma once
#include <string>
#include "libslic3r/Color.hpp"

namespace orca {

struct LookColors
{
    bool on{false};   // false: everything is drawn as OrcaSlicer draws it
    // sky: what the ground turns into toward the top of the picture; the same color where the background is plain
    Slic3r::ColorRGBA ground{0.10f, 0.11f, 0.12f, 1.f}, sky{0.10f, 0.11f, 0.12f, 1.f}, plate{0.14f, 0.14f, 0.15f, 1.f}, grid{0.2f, 0.2f, 0.2f, 1.f}, grid_bold{0.3f, 0.3f, 0.3f, 1.f},
        rim{0.5f, 0.5f, 0.5f, 1.f}, select{1.f, 0.84f, 0.f, 1.f}, blocked{0.9f, 0.3f, 0.3f, 1.f}, axis_x{0.8f, 0.4f, 0.4f, 1.f}, axis_y{0.4f, 0.7f, 0.4f, 1.f}, axis_z{0.4f, 0.6f, 0.9f, 1.f}, model{0.74f, 0.76f, 0.78f, 1.f};
};
// a copy for one frame, from any thread
LookColors look_colors();
// a material nobody gave a color has OrcaSlicer's teal; the new screens show it in the scheme's gray
Slic3r::ColorRGBA look_material(const std::string &hex, const Slic3r::ColorRGBA &c);
// the preview's lines in the colors of the scheme (GL thread, after libvgcode has loaded or its defaults were put back)
void look_apply_paths();

} // namespace orca
