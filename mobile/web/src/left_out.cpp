// What the web build leaves out: the same names as the upstream files they replace (see CMakeLists.txt), each says so instead of working.
//   Format/STEP.cpp, Format/svg.cpp OpenCASCADE: a STEP file comes here as meshes, a program of its own made them (step/step.cpp)
//   Format/AssimpImport.cpp           Assimp             SLA/Hollowing.cpp         OpenVDB (resin printers)
//   TexturePainting.cpp, TextureToColor/*, ObjColorUtils.cpp   OpenCV (pictures on models to print colors)
#include <fstream>

#include "libslic3r/Model.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include "libslic3r/Format/STEP.hpp"
#include "libslic3r/Format/svg.hpp"
#include "libslic3r/Format/AssimpImport.hpp"
#include "libslic3r/SLA/Hollowing.hpp"
#include "libslic3r/TexturePainting.hpp"

namespace Slic3r {

static const char *no = "This kind of file cannot be opened in the web version.";

bool load_step(const char *, Model *, bool &, double, double, bool, ImportStepProgressFn, StepIsUtf8Fn, long &) { return false; }
bool StepPreProcessor::preprocess(const char *path, std::string &out) { out = path; return true; }
bool StepPreProcessor::isUtf8File(const char *) { return true; }
bool StepPreProcessor::isUtf8(const std::string) { return true; }
Step::Step(boost::filesystem::path path, ImportStepProgressFn a, StepIsUtf8Fn b) : Step(path.string(), a, b) {}
Step::Step(std::string path, ImportStepProgressFn a, StepIsUtf8Fn b) : m_path(path), m_stepFn(a), m_utf8Fn(b) {}
Step::~Step() = default;
// "SMESH1\n", the number of parts, and for each its name and its triangles, as step/step.cpp writes them
Step::Step_Status Step::load()
{
    char          head[7]{};
    std::ifstream f(m_path, std::ios::binary);
    return f.read(head, 7) && std::string(head, 7) == "SMESH1\n" ? Step_Status::LOAD_SUCCESS : Step_Status::LOAD_ERROR;
}
unsigned int Step::get_triangle_num(double, double) { return 0; }
unsigned int Step::get_triangle_num_tbb(double, double) { return 0; }
void Step::clean_mesh_data() {}
Step::Step_Status Step::mesh(Model *model, bool &, bool, double, double)
{
    std::ifstream f(m_path, std::ios::binary);
    f.seekg(0, std::ios::end);
    const size_t whole = size_t(f.tellg());
    f.seekg(7);
    auto number = [&f] { uint32_t n = 0; f.read(reinterpret_cast<char *>(&n), 4); return f ? n : 0u; };
    ModelObject *object = model->add_object();
    object->name        = m_path.substr(m_path.rfind('/') + 1);
    object->input_file  = m_path;
    for (uint32_t parts = number(); parts > 0 && f; --parts) {
        const uint32_t length = number();
        if (length > whole) break;
        std::string name(length, 0);
        f.read(name.data(), length);
        const uint32_t count = number();
        if (count == 0 || size_t(count) * 36 > whole) break;
        std::vector<float> v(size_t(count) * 9);
        if (!f.read(reinterpret_cast<char *>(v.data()), std::streamsize(v.size() * 4))) break;
        stl_file stl;
        stl.stats.type                = inmemory;
        stl.stats.number_of_facets    = count;
        stl.stats.original_num_facets = int(count);
        stl_allocate(&stl);
        for (uint32_t i = 0; i < count; ++i) {
            stl_facet &t = stl.facet_start[i];
            for (int k = 0; k < 3; ++k) t.vertex[k] = Vec3f(v[i * 9 + k * 3], v[i * 9 + k * 3 + 1], v[i * 9 + k * 3 + 2]);
            stl_normal n;
            stl_calculate_normal(n, &t);
            stl_normalize_vector(n);
            t.normal = n;
        }
        TriangleMesh mesh;
        mesh.from_stl(stl);
        ModelVolume *volume       = object->add_volume(std::move(mesh));
        volume->name              = name;
        volume->source.input_file = m_path;
        volume->source.object_idx = int(model->objects.size()) - 1;
        volume->source.volume_idx = int(object->volumes.size()) - 1;
    }
    if (!object->volumes.empty()) return Step_Status::MESH_SUCCESS;
    model->delete_object(object);
    return Step_Status::MESH_ERROR;
}
void Step::update_process(int, int, int, bool &) {}
bool load_svg(const char *, Model *, std::string &message) { message = no; return false; }
std::vector<std::string> init_occt_fonts() { return {}; }
std::map<std::string, std::string> get_occt_fonts_maps() { return {}; }
bool load_assimp_textured_model(const std::string &, TexturedMesh &, std::string *error) { if (error) *error = no; return false; }

bool texture_to_painting(const TexturedMesh &, PaintedMesh &, const TexturePaintingSettings &, PaintProgressCallback, PaintCancelCallback) { return false; }
bool face_colors_to_painting(const TexturedMesh &, PaintedMesh &, const TexturePaintingSettings &, PaintProgressCallback, PaintCancelCallback) { return false; }
std::vector<FilamentMatch> match_clusters_to_filaments(const std::vector<std::array<std::size_t, 3>> &, const std::vector<std::array<float, 4>> &, const std::vector<std::string> &) { return {}; }
double compute_delta_e(const std::array<std::size_t, 3> &, const std::array<float, 4> &) { return 0.; }
bool apply_painted_mesh_to_volume(const PaintedMesh &, const std::vector<FilamentMatch> &, ModelVolume &) { return false; }
bool decode_texture_to_pixels(const TextureImage &, std::vector<unsigned char> &, int &, int &) { return false; }
bool sample_original_face_colors(const TexturedMesh &, std::vector<std::array<std::size_t, 3>> &) { return false; }

namespace sla {
struct Interior { indexed_triangle_set mesh; };
void InteriorDeleter::operator()(Interior *p) { delete p; }
indexed_triangle_set &get_mesh(Interior &i) { return i.mesh; }
const indexed_triangle_set &get_mesh(const Interior &i) { return i.mesh; }
InteriorPtr generate_interior(const TriangleMesh &, const HollowingConfig &, const JobController &) { return {}; }
void hollow_mesh(TriangleMesh &, const HollowingConfig &, int) {}
void hollow_mesh(TriangleMesh &, const Interior &, int) {}
void remove_inside_triangles(TriangleMesh &, const Interior &, const std::vector<bool> &) {}
double get_distance(const Vec3f &, const Interior &) { return 0.; }
void cut_drainholes(std::vector<ExPolygons> &, const std::vector<float> &, float, const DrainHoles &, std::function<void(void)>) {}
bool DrainHole::operator==(const DrainHole &o) const { return pos == o.pos && normal == o.normal && radius == o.radius && height == o.height; }
bool DrainHole::is_inside(const Vec3f &) const { return false; }
bool DrainHole::get_intersections(const Vec3f &, const Vec3f &, std::array<std::pair<float, Vec3d>, 2> &) const { return false; }
indexed_triangle_set DrainHole::to_mesh() const { return {}; }
}
} // namespace Slic3r
