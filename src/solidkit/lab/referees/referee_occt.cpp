// Test-only referee: the same two shapes and three operations with OpenCASCADE (LGPL-2.1). Prints volume and time of each.
// FILE: two lines per pair, "kind numbers... 12 numbers of a 3 x 4 matrix by rows".
#include <BRepAlgoAPI_Common.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepBuilderAPI_Transform.hxx>
#include <BRepGProp.hxx>
#include <BRepPrimAPI_MakeBox.hxx>
#include <BRepPrimAPI_MakeCone.hxx>
#include <BRepPrimAPI_MakeCylinder.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepPrimAPI_MakeSphere.hxx>
#include <BRepPrimAPI_MakeTorus.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakePolygon.hxx>
#include <GProp_GProps.hxx>
#include <Standard_Failure.hxx>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <fstream>
#include <sstream>
#include <string>
#include <vector>

static TopoDS_Shape shape(const std::string& line) {
  std::istringstream in(line);
  std::string kind;
  in >> kind;
  std::vector<double> n;
  for (double x; in >> x;) n.push_back(x);
  size_t k = n.size() - 12;
  TopoDS_Shape s;
  if (kind == "box") s = BRepPrimAPI_MakeBox(n[0], n[1], n[2]).Shape();
  if (kind == "wedge") {
    BRepBuilderAPI_MakePolygon p;
    p.Add(gp_Pnt(0, 0, 0)); p.Add(gp_Pnt(n[0], 0, 0));
    if (n[3] > 0) p.Add(gp_Pnt(n[3], 0, n[2]));
    p.Add(gp_Pnt(0, 0, n[2])); p.Close();
    s = BRepPrimAPI_MakePrism(BRepBuilderAPI_MakeFace(p.Wire()).Face(), gp_Vec(0, n[1], 0)).Shape();
  }
  if (kind == "cone") s = n[0] == n[1] ? BRepPrimAPI_MakeCylinder(n[0], n[2]).Shape() : BRepPrimAPI_MakeCone(n[0], n[1], n[2]).Shape();
  if (kind == "tube") s = BRepAlgoAPI_Cut(BRepPrimAPI_MakeCylinder(n[0], n[2]).Shape(), BRepPrimAPI_MakeCylinder(n[1], n[2]).Shape()).Shape();
  if (kind == "ball") s = BRepPrimAPI_MakeSphere(n[0]).Shape();
  if (kind == "ring") s = BRepPrimAPI_MakeTorus(n[0], n[1]).Shape();
  gp_Trsf t;
  t.SetValues(n[k], n[k+1], n[k+2], n[k+3], n[k+4], n[k+5], n[k+6], n[k+7], n[k+8], n[k+9], n[k+10], n[k+11]);
  return BRepBuilderAPI_Transform(s, t, true).Shape();
}

int main(int argc, char** argv) {
  std::ifstream in(argc > 1 ? argv[1] : "");
  for (std::string a, b; std::getline(in, a) && std::getline(in, b);) {
    for (int op = 0; op < 3; op++) {
      double v = NAN, ms = 0;
      try {
        TopoDS_Shape x = shape(a), y = shape(b);
        auto t = std::chrono::steady_clock::now();
        TopoDS_Shape r = op == 0 ? BRepAlgoAPI_Fuse(x, y).Shape() : op == 1 ? BRepAlgoAPI_Cut(x, y).Shape() : BRepAlgoAPI_Common(x, y).Shape();
        ms = std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - t).count();
        GProp_GProps g;
        if (!r.IsNull()) BRepGProp::VolumeProperties(r, g);
        v = g.Mass();
      } catch (const Standard_Failure&) {
      }
      printf("%.12g %.4f ", v, ms);
    }
    printf("\n");
    fflush(stdout);
  }
}
