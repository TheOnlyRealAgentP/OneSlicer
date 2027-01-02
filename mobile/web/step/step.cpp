// STEP files for the web page: a small program of its own around OpenCASCADE, fetched only when somebody opens a STEP file. It makes meshes of the
// solids, the engine takes them from there (Step in ../src/left_out.cpp). The walk through the document is that of the engine's Format/STEP.cpp.
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <new>
#include <string>
#include <vector>

#include <emscripten.h>

#include <BRepBuilderAPI_Transform.hxx>
#include <BRepMesh_IncrementalMesh.hxx>
#include <BRepTools.hxx>
#include <BRep_Tool.hxx>
#include <Message.hxx>
#include <Message_Messenger.hxx>
#include <Message_ProgressIndicator.hxx>
#include <NCollection_Sequence.hxx>
#include <Poly_Triangulation.hxx>
#include <STEPCAFControl_Reader.hxx>
#include <Standard_Failure.hxx>
#include <TCollection_AsciiString.hxx>
#include <TDF_Label.hxx>
#include <TDataStd_Name.hxx>
#include <TDocStd_Document.hxx>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Builder.hxx>
#include <TopoDS_Compound.hxx>
#include <XCAFApp_Application.hxx>
#include <XCAFDoc_DocumentTool.hxx>
#include <XCAFDoc_ShapeTool.hxx>

// percent of the way, from 0 to 100
EM_JS(void, tell, (double percent), { Module.onProgress && Module.onProgress(percent); });

namespace {

class Progress : public Message_ProgressIndicator
{
public:
    bool UserBreak() override { return false; }
    void Show(const Message_ProgressScope &, const bool) override
    {
        const int now = int(GetPosition() * 100);
        if (now != m_last) tell(20 + 0.4 * (m_last = now));
    }
private:
    int m_last{-1};
};

struct Part { TopoDS_Shape shape; std::string name; };

bool is_utf8(const std::string &s)
{
    for (size_t i = 0; i < s.size();) {
        const unsigned char c = s[i];
        const size_t        n = c < 0x80 ? 1 : (c >> 5) == 6 ? 2 : (c >> 4) == 14 ? 3 : (c >> 3) == 30 ? 4 : 0;
        if (n == 0 || i + n > s.size()) return false;
        for (size_t k = 1; k < n; ++k)
            if ((static_cast<unsigned char>(s[i + k]) & 0xc0) != 0x80) return false;
        i += n;
    }
    return true;
}

// `of`: the product it is in
void collect(const TopLoc_Location &at, const std::string &of, unsigned &id, const occ::handle<XCAFDoc_ShapeTool> &tool, const TDF_Label &label, std::vector<Part> &out)
{
    TDF_Label referred{label};
    if (tool->IsReference(label)) tool->GetReferredShape(label, referred);
    std::string                name;
    occ::handle<TDataStd_Name> said;
    if (referred.FindAttribute(TDataStd_Name::GetID(), said) || label.FindAttribute(TDataStd_Name::GetID(), said)) name = TCollection_AsciiString(said->Get()).ToCString();
    // a body that only says what it is gets its product's name, as in the apps
    if (!of.empty() && (name == "SOLID" || name == "SHELL" || name == "COMPOUND" || name == "COMPSOLID")) name = of;
    if (name.empty() || !is_utf8(name)) name = std::to_string(id++);
    const TopLoc_Location         here = at * tool->GetLocation(label);
    NCollection_Sequence<TDF_Label> components;
    if (tool->GetComponents(referred, components)) {
        for (int i = 1; i <= components.Length(); ++i) collect(here, name, id, tool, components.Value(i), out);
        return;
    }
    TopoDS_Shape shape;
    tool->GetShape(referred, shape);
    if (shape.IsNull()) return;
    switch (shape.ShapeType()) {
    case TopAbs_COMPOUND: case TopAbs_COMPSOLID: case TopAbs_SOLID: case TopAbs_SHELL:
        out.push_back({BRepBuilderAPI_Transform(shape, here, true).Shape(), name});
        break;
    default: break;
    }
}

// how many triangles a shape has now
size_t count_of(const TopoDS_Shape &shape)
{
    size_t n = 0;
    for (TopExp_Explorer f(shape, TopAbs_FACE); f.More(); f.Next()) {
        TopLoc_Location at;
        if (occ::handle<Poly_Triangulation> t = BRep_Tool::Triangulation(TopoDS::Face(f.Current()), at); !t.IsNull()) n += size_t(t->NbTriangles());
    }
    return n;
}

// the triangles of a shape, nine numbers each
void triangles(const TopoDS_Shape &shape, std::vector<float> &out)
{
    for (TopExp_Explorer f(shape, TopAbs_FACE); f.More(); f.Next()) {
        TopLoc_Location                 at;
        occ::handle<Poly_Triangulation> t = BRep_Tool::Triangulation(TopoDS::Face(f.Current()), at);
        if (t.IsNull()) continue;
        const gp_Trsf move = at.Transformation();
        std::vector<gp_Pnt> p;
        p.reserve(t->NbNodes());
        for (int i = 1; i <= t->NbNodes(); ++i) p.push_back(t->Node(i).Transformed(move));
        for (int i = 1; i <= t->NbTriangles(); ++i) {
            int a, b, c;
            t->Triangle(i).Get(a, b, c);
            if (f.Current().Orientation() == TopAbs_REVERSED) std::swap(b, c);
            for (int k : {a, b, c}) { const gp_Pnt &q = p[k - 1]; out.insert(out.end(), {float(q.X()), float(q.Y()), float(q.Z())}); }
        }
    }
}

} // namespace

extern "C" {
// how far the triangles are from the surfaces in what was written last, in mm
static double s_linear = 0;
EMSCRIPTEN_KEEPALIVE double step_linear() { return s_linear; }

// Reads the STEP file and writes "SMESH1\n", the number of parts, and for each its name and its triangles. Returns an empty text, or what is wrong.
// `linear`: how far the triangles may be from the surfaces. When that gives more than `most` triangles they are made again, coarser; the coarsest may
// have up to `all` of them.
EMSCRIPTEN_KEEPALIVE const char *step_mesh(const char *path, const char *to, double linear, double angle, double most, double all)
{
    static std::string said;
    said.clear();
    FILE *f = nullptr;
    try {
        for (auto &m : Message::DefaultMessenger()->Printers()) m->SetTraceLevel(Message_Fail);
        occ::handle<TDocStd_Document> document;
        XCAFApp_Application::GetApplication()->NewDocument("BinXCAF", document);
        STEPCAFControl_Reader reader;
        reader.SetNameMode(true);
        tell(2);
        if (reader.ReadFile(path) != IFSelect_RetDone) return (said = "unreadable").c_str();
        tell(20);
        occ::handle<Progress> progress = new Progress();
        if (!reader.Transfer(document, progress->Start())) return (said = "unreadable").c_str();
        occ::handle<XCAFDoc_ShapeTool> tool = XCAFDoc_DocumentTool::ShapeTool(document->Main());
        NCollection_Sequence<TDF_Label> top;
        tool->GetFreeShapes(top);
        std::vector<Part> parts;
        unsigned          id = 1;
        for (int i = 1; i <= top.Length(); ++i) collect(TopLoc_Location{}, {}, id, tool, top.Value(i), parts);
        if (parts.empty()) return (said = "empty").c_str();
        tell(60);
        std::vector<double> tries{linear};
        for (double x : {0.01, 0.03, 0.1, 0.3}) if (x > linear && most > 0) tries.push_back(x);
        for (size_t k = 0; k < tries.size(); ++k) {
            const bool   last = k + 1 == tries.size();
            const double room = most <= 0 ? 1e12 : last ? all : most;
            f = fopen(to, "wb");
            if (!f) return (said = "no room").c_str();
            fwrite("SMESH1\n", 1, 7, f);
            uint32_t   count = 0;
            const long where = ftell(f);
            fwrite(&count, 4, 1, f);
            double n = 0;
            for (size_t i = 0; i < parts.size() && n <= room; ++i) {
                // the angle between neighbors is what makes small round things fine: it grows with the distance
                BRepMesh_IncrementalMesh mesh(parts[i].shape, tries[k], false, angle * (1 + 0.4 * k), false);
                n += double(count_of(parts[i].shape));
                std::vector<float> t;
                if (n <= room) triangles(parts[i].shape, t);
                BRepTools::Clean(parts[i].shape);
                tell(60 + 40. * (i + 1) / parts.size());
                if (t.empty()) continue;
                const uint32_t name = uint32_t(parts[i].name.size()), m = uint32_t(t.size() / 9);
                fwrite(&name, 4, 1, f); fwrite(parts[i].name.data(), 1, name, f); fwrite(&m, 4, 1, f); fwrite(t.data(), 4, t.size(), f);
                ++count;
            }
            fseek(f, where, SEEK_SET);
            fwrite(&count, 4, 1, f);
            const bool whole = ferror(f) == 0;
            fclose(f);
            f = nullptr;
            if (!whole) { said = "no room"; break; }
            if (n > room) { if (last) said = "too many"; else continue; }
            else if (count == 0) said = "empty";
            s_linear = tries[k];
            break;
        }
        XCAFApp_Application::GetApplication()->Close(document);
    } catch (const Standard_Failure &e) { said = std::string("broken: ") + (e.what() ? e.what() : "");
    } catch (const std::bad_alloc &) { said = "no room";
    } catch (const std::exception &e) { said = std::string("broken: ") + e.what();
    } catch (...) { said = "broken"; }
    if (f) fclose(f);
    return said.c_str();
}
}
