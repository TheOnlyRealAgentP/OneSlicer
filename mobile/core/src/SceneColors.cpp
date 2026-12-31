// 3DScene.cpp's adjust_color_for_rendering with its thresholds, compiled from upstream: black is lifted so that its
// shading shows, a clear filament keeps its hue at the least opacity that still shows it.
#include <algorithm>

#include "slic3r/GUI/3DScene.hpp"

#include "slic3r/GUI/SceneColors.inc"
