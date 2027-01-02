// The design tool in the 3D view. All of it is in Rust (src/cadkit); here its solids are drawn, touches are turned into
// rays, and finished parts go to the plate and back.
#pragma once
#include <nlohmann/json.hpp>
#include <Eigen/Core>
#include <vector>

#include "PreviewPace.hpp"

namespace Slic3r { class Model; }

namespace orca {

struct Camera;

namespace cad_view {

// when a part with very many triangles is drawn with few of them: while the view is turned, on a device that needs too long for all
PreviewPace &pace();

bool on();
// phases of cadkit.h; true when the touch was taken
bool touch(const Camera &cam, int phase, double px, double py);
// GL thread, instead of the plate and its objects. True: once more in a moment, this was the light picture of a part that moves
bool draw(const Camera &cam, const Eigen::Matrix4f &view, const Eigen::Matrix4f &proj);
// the designs in the project file: gone with the project, there again when it is opened
void project_closed();
// models from a file were added: who made them and what is allowed stays known
void came_from(const Slic3r::Model &file, const Slic3r::Model &into, const std::vector<size_t> &objects);
void project_opened(Slic3r::Model &into, const Slic3r::Model &from, const std::vector<size_t> &objects);
// a command of cadkit (cad_call) and its answer; an error is thrown as a whole sentence
nlohmann::json ask(const nlohmann::json &command);
// the sentence of an error that one of the other functions of cadkit gave; the text is freed
std::string error_sentence(char *error);
// the box of the design, to look at it; false when there is nothing
int box(double low[3], double high[3]);   // 0: nothing is there, 1: a design, 2: what a maker made

} // namespace cad_view
} // namespace orca
