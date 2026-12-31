// Test-only referee: roundings, bevels and hollow parts with OpenCASCADE (LGPL-2.1). Prints the volume before and after, and the time.
// FILE: per case one line "N kind size K", then N lines "+ or - shape" (as in referee_occt), then K points that name edges or faces.
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepBuilderAPI_MakeVertex.hxx>
#include <BRepBuilderAPI_Transform.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepExtrema_DistShapeShape.hxx>
#include <BRepFilletAPI_MakeChamfer.hxx>
#include <BRepFilletAPI_MakeFillet.hxx>
#include <BRepGProp.hxx>
#include <BRepOffsetAPI_MakeThickSolid.hxx>
#include <BRepPrimAPI_MakeBox.hxx>
#include <BRepPrimAPI_MakeCone.hxx>
#include <BRepPrimAPI_MakeCylinder.hxx>
#include <GProp_GProps.hxx>
#include <ShapeUpgrade_UnifySameDomain.hxx>
#include <Standard_Failure.hxx>
#include <TopExp.hxx>
#include <TopTools_IndexedMapOfShape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopoDS.hxx>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <fstream>
#include <sstream>
#include <string>
#include <vector>

static TopoDS_Shape shape(std::istringstream& in) {
  std::string kind;
  in >> kind;
  std::vector<double> n;
  for (double x; in >> x;) n.push_back(x);
  size_t k = n.size() - 12;
  TopoDS_Shape s;
  if (kind == "box") s = BRepPrimAPI_MakeBox(n[0], n[1], n[2]).Shape();
  if (kind == "cone") s = n[0] == n[1] ? BRepPrimAPI_MakeCylinder(n[0], n[2]).Shape() : BRepPrimAPI_MakeCone(n[0], n[1], n[2]).Shape();
  gp_Trsf t;
  t.SetValues(n[k], n[k+1], n[k+2], n[k+3], n[k+4], n[k+5], n[k+6], n[k+7], n[k+8], n[k+9], n[k+10], n[k+11]);
  return BRepBuilderAPI_Transform(s, t, true).Shape();
}
static double volume(const TopoDS_Shape& s) {
  GProp_GProps g;
  if (!s.IsNull()) BRepGProp::VolumeProperties(s, g);
  return g.Mass();
}
// The edge or face next to a point.
static TopoDS_Shape nearest(const TopoDS_Shape& s, TopAbs_ShapeEnum what, const gp_Pnt& p) {
  TopTools_IndexedMapOfShape m;
  TopExp::MapShapes(s, what, m);
  TopoDS_Shape best;
  double d = 1e9;
  for (int i = 1; i <= m.Extent(); i++) {
    if (what == TopAbs_EDGE && BRep_Tool::Degenerated(TopoDS::Edge(m(i)))) continue;
    BRepExtrema_DistShapeShape x(BRepBuilderAPI_MakeVertex(p).Vertex(), m(i));
    if (x.IsDone() && x.Value() < d) d = x.Value(), best = m(i);
  }
  return best;
}

int main(int argc, char** argv) {
  std::ifstream in(argc > 1 ? argv[1] : "");
  for (std::string head; std::getline(in, head);) {
    std::istringstream h(head);
    int n, k;
    std::string kind;
    double size, before = NAN, after = NAN, ms = 0;
    h >> n >> kind >> size >> k;
    std::vector<std::string> shapes(n), points(k);
    for (auto& l : shapes) std::getline(in, l);
    for (auto& l : points) std::getline(in, l);
    try {
      TopoDS_Shape s;
      for (auto& l : shapes) {
        std::istringstream x(l);
        std::string op;
        x >> op;
        TopoDS_Shape t = shape(x);
        s = s.IsNull() ? t : op == "+" ? BRepAlgoAPI_Fuse(s, t).Shape() : BRepAlgoAPI_Cut(s, t).Shape();
      }
      ShapeUpgrade_UnifySameDomain u(s, true, true, false);
      u.Build();
      s = u.Shape();
      before = volume(s);
      auto t = std::chrono::steady_clock::now();
      std::vector<gp_Pnt> at;
      for (auto& l : points) {
        std::istringstream x(l);
        double a, b, c;
        x >> a >> b >> c;
        at.emplace_back(a, b, c);
      }
      TopoDS_Shape r;
      if (kind == "round") {
        BRepFilletAPI_MakeFillet m(s);
        for (auto& p : at) m.Add(size, TopoDS::Edge(nearest(s, TopAbs_EDGE, p)));
        m.Build();
        if (m.IsDone()) r = m.Shape();
      } else if (kind == "bevel") {
        BRepFilletAPI_MakeChamfer m(s);
        for (auto& p : at) m.Add(size, TopoDS::Edge(nearest(s, TopAbs_EDGE, p)));
        m.Build();
        if (m.IsDone()) r = m.Shape();
      } else {
        TopTools_ListOfShape faces;
        for (auto& p : at) faces.Append(nearest(s, TopAbs_FACE, p));
        BRepOffsetAPI_MakeThickSolid m;
        m.MakeThickSolidByJoin(s, faces, -size, 1e-4, BRepOffset_Skin, false, false, GeomAbs_Intersection);
        m.Build();
        if (m.IsDone()) r = m.Shape();
      }
      ms = std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - t).count();
      if (!r.IsNull() && BRepCheck_Analyzer(r).IsValid()) after = volume(r);
    } catch (const Standard_Failure&) {
    } catch (...) {
    }
    printf("%.12g %.12g %.4f\n", before, after, ms);
    fflush(stdout);
  }
}
