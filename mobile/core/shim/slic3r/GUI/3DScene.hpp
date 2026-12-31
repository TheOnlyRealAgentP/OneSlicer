// Stand-in for slic3r/GUI/3DScene.hpp: how a filament colour is drawn (SceneColors.cpp, upstream's function).
#pragma once
#include "libslic3r/Color.hpp"

extern float             FullyTransparentMaterialThreshold;
extern Slic3r::ColorRGBA adjust_color_for_rendering(const Slic3r::ColorRGBA &colors);
