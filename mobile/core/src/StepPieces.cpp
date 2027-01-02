#include "StepPieces.hpp"

#include <atomic>
#include <cstdlib>
#include <fstream>

#include <boost/filesystem.hpp>

#include "Core.hpp"
#include "Host.hpp"
#include "libslic3r/LocalesUtils.hpp"
#include "slic3r/GUI/format.hpp"
#include "slic3r/GUI/I18N.hpp"

namespace orca {
namespace {

std::atomic<bool> s_stop{false};
// Cancel has to get past the thread that loads
PureCommands pure({{"step.cancel", [](const json &) -> json { s_stop = true; return nullptr; }}});

// Smaller files are read as a whole: that is quick enough. (A test can set another size, to see small assemblies in pieces.)
uint64_t large()
{
    const uint64_t set = std::strtoull(Core::get().app_config->get("mobile_step_large").c_str(), nullptr, 10);
    return set > 0 ? set : 8u << 20;
}
// Bytes of memory that are free; 0: nobody says. (A test can set another number, in MB.)
double free_memory()
{
    const double set = std::atof(Core::get().app_config->get("mobile_step_memory").c_str());
    if (set > 0) return set * 1e6;
    std::ifstream f("/proc/meminfo");
    for (std::string l; std::getline(f, l);) if (l.rfind("MemAvailable:", 0) == 0) return double(std::stoll(l.substr(13))) * 1024;
    return 0;
}
// Measured: what a triangle takes until it stands on the plate and is drawn, and a byte of a file that is read as a whole.
constexpr double A_TRIANGLE = 230, A_BYTE = 65;
bool too_much(double need, double free) { return free > 0 && need >= free * 0.9; }
[[noreturn]] void no_room(double need, double free)
{
    const auto gb = [](double b) { return Slic3r::float_to_string_decimal_point(std::max(0.1, b / 1e9), 1); };
    throw Slic3r::RuntimeError(Slic3r::GUI::format(_u8L("This file needs about %1% GB of memory, and %2% GB are free. Close other programs, or open it with a coarser mesh."), gb(need), gb(free)));
}

} // namespace

StepWork::StepWork(const std::string &name) : m_name(name), m_begun(std::chrono::steady_clock::now()) { s_stop = false; }
bool StepWork::go_on(int percent) const
{
    // (what is done at once shows no button)
    if (percent != m_told && std::chrono::steady_clock::now() - m_begun > std::chrono::milliseconds(300)) {
        Host::event("progress", {{"text", _u8L("Loading file") + ": " + m_name}, {"percent", percent}, {"cancel", "step.cancel"}});
        m_told = percent;
    }
    return !s_stop;
}
void StepWork::stop_if_asked() const { if (s_stop) throw StepStopped{}; }
void StepWork::is_read() const
{
    if (m_told != -2) Host::event("progress", {{"text", _u8L("Loading file") + ": " + m_name}, {"percent", 99}});
    stop_if_asked();
}

void step_as_a_whole_has_room(const std::string &path)
{
    boost::system::error_code ec;
    const auto                size = boost::filesystem::file_size(path, ec);
    if (const double free = free_memory(); !ec && too_much(double(size) * A_BYTE, free)) no_room(double(size) * A_BYTE, free);
}

} // namespace orca

#ifndef __EMSCRIPTEN__   // the page gets STEP files as meshes, a program of its own made them

#include <algorithm>
#include <chrono>
#include <memory>
#include <mutex>
#include <sstream>
#include <streambuf>
#include <thread>
#include <vector>

#include <tbb/parallel_for.h>
#include <tbb/task_arena.h>

#include <BRepBuilderAPI_Transform.hxx>
#include <BRepMesh_IncrementalMesh.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <IMeshTools_Parameters.hxx>
#include <Message_ProgressIndicator.hxx>
#include <Poly_Triangulation.hxx>
#include <STEPCAFControl_Reader.hxx>
#include <Standard_Failure.hxx>
#include <TDataStd_Name.hxx>
#include <TDocStd_Document.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <XCAFApp_Application.hxx>
#include <XCAFDoc_DocumentTool.hxx>
#include <XCAFDoc_ShapeTool.hxx>

#include "cadkit.h"
#include "libslic3r/Format/STEP.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include "libslic3r/Utils.hpp"

using namespace Slic3r;

namespace orca {
namespace {

uint64_t piece_size() { return std::min<uint64_t>(large() / 4, 2u << 20); }   // takes about 100 MB while it is read

// One part, or one body of a product with several
struct Part
{
    std::string  name, place;       // where it stands, to recognize the same product in the next piece
    std::string  kind;              // of a product with several: "SOLID", "SHELL" or nothing for loose faces
    bool         several{false};
    TriangleMesh mesh;
};

// Open CASCADE asks on its way whether it shall go on.
class Asking : public Message_ProgressIndicator
{
public:
    explicit Asking(const std::atomic<bool> &stop) : m_stop(stop) {}
    bool UserBreak() override { return m_stop; }
    void Show(const Message_ProgressScope &, const bool) override {}
private:
    const std::atomic<bool> &m_stop;
};

TriangleMesh mesh_of(const TopoDS_Shape &shape, double linear, double angle, const std::atomic<bool> &stop)
{
    IMeshTools_Parameters how;
    how.Deflection = linear;
    how.Angle      = angle;
    Handle(Asking)           asking = new Asking(stop);
    BRepMesh_IncrementalMesh work(shape, how, asking->Start());
    if (stop) return {};
    size_t                   count = 0;
    const auto each = [&](const auto &f) {
        for (TopExp_Explorer e(shape, TopAbs_FACE); e.More(); e.Next()) {
            TopLoc_Location at;
            Handle(Poly_Triangulation) t = BRep_Tool::Triangulation(TopoDS::Face(e.Current()), at);
            if (!t.IsNull()) f(*t, at.Transformation(), e.Current().Orientation() == TopAbs_REVERSED);
        }
    };
    each([&](const Poly_Triangulation &t, const gp_Trsf &, bool) { count += size_t(t.NbTriangles()); });
    TriangleMesh mesh;
    if (count == 0) return mesh;
    stl_file stl;
    stl.stats.type = inmemory;
    stl.stats.number_of_facets = stl.stats.original_num_facets = uint32_t(count);
    stl_allocate(&stl);
    size_t n = 0;
    each([&](const Poly_Triangulation &t, const gp_Trsf &at, bool turned) {
        for (int i = 1; i <= t.NbTriangles(); ++i) {
            int v[3];
            t.Triangle(i).Get(v[0], v[1], v[2]);
            if (turned) std::swap(v[1], v[2]);
            stl_facet f;
            for (int k = 0; k < 3; ++k) { const gp_Pnt p = t.Node(v[k]).Transformed(at); f.vertex[k] = Vec3f(float(p.X()), float(p.Y()), float(p.Z())); }
            f.extra[0] = f.extra[1] = 0;
            stl_normal normal;
            stl_calculate_normal(normal, &f);
            stl_normalize_vector(normal);
            f.normal = normal;
            stl.facet_start[n++] = f;
        }
    });
    mesh.from_stl(stl);
    return mesh;
}

std::string words(const TopLoc_Location &at)
{
    std::ostringstream s;
    s.precision(9);
    for (int r = 1; r <= 3; ++r) for (int c = 1; c <= 4; ++c) s << at.Transformation().Value(r, c) + 0. << ' ';
    return s.str();
}

// the products of one piece, as getNamedSolids in STEP.cpp goes through them
void walk(const TopLoc_Location &before, const std::string &of, const Handle(XCAFDoc_ShapeTool) &tool, const TDF_Label &label, bool split, double linear, double angle, const std::atomic<bool> &stop, std::vector<Part> &out)
{
    TDF_Label product = label;
    if (tool->IsReference(label)) tool->GetReferredShape(label, product);
    std::string               name;
    Handle(TDataStd_Name)     given;
    if (product.FindAttribute(TDataStd_Name::GetID(), given) || label.FindAttribute(TDataStd_Name::GetID(), given)) name = TCollection_AsciiString(given->Get()).ToCString();
    if (!of.empty() && StepPreProcessor::isKind(name)) name = of;
    if (!StepPreProcessor::isUtf8(name)) name.clear();
    const TopLoc_Location          at = before * tool->GetLocation(label);
    NCollection_Sequence<TDF_Label> inside;
    if (tool->GetComponents(product, inside)) {
        for (int i = 1; i <= inside.Length(); ++i) walk(at, name, tool, inside.Value(i), split, linear, angle, stop, out);
        return;
    }
    TopoDS_Shape shape;
    if (!tool->GetShape(product, shape) || shape.IsNull()) return;   // its bodies are in other pieces
    const TopoDS_Shape moved = BRepBuilderAPI_Transform(shape, at, true).Shape();
    const auto add = [&](const TopoDS_Shape &s, const char *kind, bool several) {
        if (stop) return;
        TriangleMesh mesh = mesh_of(s, linear, angle, stop);
        if (!mesh.empty()) out.push_back({name, words(at), kind, several, std::move(mesh)});
    };
    const TopAbs_ShapeEnum type = shape.ShapeType();
    if (type == TopAbs_SOLID || type == TopAbs_SHELL) return add(moved, type == TopAbs_SOLID ? "SOLID" : "SHELL", false);
    if (type != TopAbs_COMPOUND && type != TopAbs_COMPSOLID) return;
    if (!split) return add(moved, "", true);
    for (TopExp_Explorer e(moved, TopAbs_SOLID); e.More(); e.Next()) add(e.Current(), "SOLID", true);
    // surface models have no solids: each shell outside a solid is a part, and loose faces stay together
    for (TopExp_Explorer e(moved, TopAbs_SHELL, TopAbs_SOLID); e.More(); e.Next()) add(e.Current(), "SHELL", true);
    TopoDS_Compound loose;
    BRep_Builder    builder;
    builder.MakeCompound(loose);
    bool any = false;
    for (TopExp_Explorer e(moved, TopAbs_FACE, TopAbs_SHELL); e.More(); e.Next()) { builder.Add(loose, e.Current()); any = true; }
    if (any) add(loose, "", true);
}

struct Bytes : std::streambuf
{
    Bytes(char *b, size_t n) { setg(b, b, b + n); }
    pos_type seekoff(off_type o, std::ios_base::seekdir d, std::ios_base::openmode) override { char *p = (d == std::ios_base::beg ? eback() : d == std::ios_base::cur ? gptr() : egptr()) + o; if (p < eback() || p > egptr()) return pos_type(off_type(-1)); setg(eback(), p, egptr()); return p - eback(); }
    pos_type seekpos(pos_type p, std::ios_base::openmode m) override { return seekoff(off_type(p), std::ios_base::beg, m); }
};

// False when the piece does not hold what it should: then the whole file is asked.
bool read_piece(const StepPieces *pieces, uint32_t i, bool split, double linear, double angle, const std::atomic<bool> &stop, std::vector<Part> &out)
{
    static std::mutex lock;   // the list of documents is one for all
    Handle(TDocStd_Document) doc;
    const auto app = XCAFApp_Application::GetApplication();
    { std::lock_guard<std::mutex> l(lock); app->NewDocument(TCollection_ExtendedString("BinXCAF"), doc); }
    const auto close = [&](void *) { std::lock_guard<std::mutex> l(lock); app->Close(doc); };
    std::unique_ptr<void, decltype(close)> guard(&doc, close);
    try {
        {
            STEPCAFControl_Reader reader;
            reader.SetNameMode(true);
            reader.SetColorMode(false);
            reader.SetLayerMode(false);
            reader.SetPropsMode(false);
            {
                uint64_t size = 0;
                uint8_t *text = step_piece(pieces, i, &size);
                std::unique_ptr<uint8_t, std::function<void(uint8_t *)>> owner(text, [&](uint8_t *t) { cad_bytes_free(t, size); });
                if (size == 0) return false;
                Bytes        bytes(reinterpret_cast<char *>(text), size);
                std::istream in(&bytes);
                if (reader.ReadStream("piece", in) != IFSelect_RetDone) return false;
            }
            Handle(Asking) asking = new Asking(stop);
            if (!reader.Transfer(doc, asking->Start()) || stop) return false;
        }
        const Handle(XCAFDoc_ShapeTool) tool = XCAFDoc_DocumentTool::ShapeTool(doc->Main());
        NCollection_Sequence<TDF_Label> top;
        tool->GetFreeShapes(top);
        // (one body can stand in several places, but none may be missing)
        uint32_t bodies = 0;
        for (int k = 1; k <= top.Length(); ++k) {
            TopoDS_Shape s;
            if (!tool->GetShape(top.Value(k), s) || s.IsNull()) continue;
            for (TopExp_Explorer e(s, TopAbs_SOLID); e.More(); e.Next()) ++bodies;
            for (TopExp_Explorer e(s, TopAbs_SHELL, TopAbs_SOLID); e.More(); e.Next()) ++bodies;
        }
        if (bodies < step_piece_bodies(pieces, i)) return false;
        for (int k = 1; k <= top.Length(); ++k) if (!stop) walk(TopLoc_Location{}, {}, tool, top.Value(k), split, linear, angle, stop, out);
        return true;
    } catch (const Standard_Failure &) {
        return false;
    } catch (const std::exception &) {
        return false;
    }
}

// As many at the same time as there are cores, and as there is memory for.
int workers()
{
    const int    n    = int(std::max(1u, std::thread::hardware_concurrency()));
    const double free = free_memory();
    return free > 0 ? std::min(n, std::max(1, int(free / 300e6))) : n;
}
} // namespace

std::optional<Model> read_step_in_pieces(const std::string &path, double linear, double angle, bool split, const std::function<bool(int, int)> &go_on)
{
    if (!step_is_large(path) || !StepPreProcessor::isUtf8File(path.c_str())) return {};
    std::unique_ptr<StepPieces, void (*)(StepPieces *)> pieces(step_pieces(path.c_str(), piece_size()), step_pieces_free);
    if (!pieces) return {};
    const uint32_t                 n = step_pieces_count(pieces.get());
    std::vector<std::vector<Part>> found(n);
    std::atomic<uint32_t>          next{0}, done{0};
    std::atomic<bool>              stop{false}, unsure{false}, ended{false};
    std::atomic<uint64_t>          triangles{0};
    const double                   free = free_memory();
    double                         need = 0;
    std::thread work([&] {
        try {
        tbb::task_arena arena(workers());
        arena.execute([&] { tbb::parallel_for(uint32_t(0), uint32_t(arena.max_concurrency()), [&](uint32_t) {
            CNumericLocalesSetter locale;
            for (uint32_t i; !stop && !unsure && (i = next++) < n; ++done) {
                if (!read_piece(pieces.get(), i, split, linear, angle, stop, found[i])) { unsure = true; continue; }
                uint64_t here = 0;
                for (const Part &p : found[i]) here += p.mesh.its.indices.size();
                triangles += here;
            }
        }, tbb::simple_partitioner()); });
        } catch (...) { unsure = true; }   // (an exception that leaves a thread ends the program)
        ended = true;
    });
    while (!ended) {
        std::this_thread::sleep_for(std::chrono::milliseconds(50));
        if (go_on && !stop && !go_on(int(done), int(n))) stop = true;
        // after the first pieces it is known how much is to come
        if (const uint32_t d = done; !stop && free > 0 && d >= std::max(2u, n / 10)) {
            need = double(triangles) / d * n * A_TRIANGLE;
            if (too_much(need, free)) stop = true; else need = 0;
        }
    }
    work.join();
    if (need > 0) { found.clear(); no_room(need, free); }
    if (stop) return Model{};
    if (unsure) return {};

    // a product with too many bodies for one piece goes on in the next
    std::vector<Part> all;
    size_t            last = 0;   // where the parts of the piece before begin
    for (uint32_t i = 0; i < n; ++i) {
        const size_t from = all.size();
        const bool   on   = step_piece_goes_on(pieces.get(), i) == 1;
        for (Part &p : found[i]) {
            auto same = all.end();
            if (on) for (size_t k = last; k < from; ++k) if (all[k].name == p.name && all[k].place == p.place) same = all.begin() + ptrdiff_t(k);
            if (same != all.end()) {
                for (size_t k = last; k < from; ++k) if (all[k].name == p.name && all[k].place == p.place) all[k].several = true;
                p.several = true;
                if (!split) { same->mesh.merge(p.mesh); continue; }
            }
            all.push_back(std::move(p));
        }
        found[i].clear();
        // (a product can go on over several pieces: when all of this one went into the parts before, those still count)
        if (all.size() > from) last = on && !split ? std::min(last, from) : from;
    }
    if (all.empty()) return {};
    Model        model;
    ModelObject *object = model.add_object();
    object->name = boost::filesystem::path(path).filename().string();
    object->input_file = path;
    std::map<std::string, int> count;
    int                        id = 0;
    for (Part &p : all) {
        std::string name = p.name.empty() ? std::to_string(++id) : p.name;
        if (split && p.several && !p.kind.empty()) name += "-" + p.kind + "-" + std::to_string(++count[p.name + '\n' + p.place + '\n' + p.kind]);
        ModelVolume *v = object->add_volume(std::move(p.mesh));
        v->name = name;
        v->source.input_file = path;
        v->source.object_idx = 0;
        v->source.volume_idx = int(object->volumes.size()) - 1;
    }
    return model;
}

} // namespace orca

#else

namespace orca {
std::optional<Slic3r::Model> read_step_in_pieces(const std::string &, double, double, bool, const std::function<bool(int, int)> &) { return {}; }
} // namespace orca

#endif

using namespace Slic3r;

namespace orca {

bool step_is_large(const std::string &path)
{
    boost::system::error_code ec;
    const auto size = boost::filesystem::file_size(path, ec);
    return !ec && size >= large();
}

Model read_step(const std::string &path, LoadStrategy strategy, double linear, double angle, bool split)
{
    const StepWork work(boost::filesystem::path(path).filename().string());
    Model          model;
    try {
        if (std::optional<Model> m = read_step_in_pieces(path, linear, angle, split, [&](int done, int of) { return work.go_on(99 * done / of); })) {
            for (ModelObject *o : m->objects) o->input_file = path;
            if (strategy & LoadStrategy::AddDefaultInstances) m->add_default_instances();
            model = std::move(*m);
        } else {
            step_as_a_whole_has_room(path);
            model = Model::read_from_step(path, strategy, [&](int, int, int, bool &cancel) { cancel = !work.go_on(-1); }, nullptr, nullptr, linear, angle, split);
        }
        work.is_read();
    } catch (const StepStopped &) {
        throw CommandError(_u8L("Canceled"));
    } catch (const std::exception &e) {
        if (s_stop) throw CommandError(_u8L("Canceled"));
        throw CommandError(e.what());
    }
    return model;
}

} // namespace orca
