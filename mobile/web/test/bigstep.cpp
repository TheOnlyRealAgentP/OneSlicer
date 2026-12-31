// makes a large STEP file for tests: a plate with rows of holes, bosses and rounded edges. usage: bigstep OUT ROWS COLUMNS
#include <BRepAlgoAPI_BooleanOperation.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepBuilderAPI_Copy.hxx>
#include <BRepBuilderAPI_Transform.hxx>
#include <BRepPrimAPI_MakeBox.hxx>
#include <BRepPrimAPI_MakeCylinder.hxx>
#include <BRepPrimAPI_MakeSphere.hxx>
#include <BRepPrimAPI_MakeTorus.hxx>
#include <STEPControl_Writer.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Builder.hxx>
#include <gp_Trsf.hxx>
#include <cstdlib>
#include <iostream>
int main(int n, char **v)
{
    const int rows = atoi(v[2]), cols = atoi(v[3]);
    TopoDS_Compound all; TopoDS_Builder b; b.MakeCompound(all);
    // one tile: a block with a stepped hole and a ball cut out of its corner
    TopoDS_Shape tile = BRepPrimAPI_MakeBox(10., 10., 6.).Shape();
    tile = BRepAlgoAPI_Cut(tile, BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(5, 5, -1), gp_Dir(0, 0, 1)), 2., 9.).Shape()).Shape();
    tile = BRepAlgoAPI_Cut(tile, BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(5, 5, 3), gp_Dir(0, 0, 1)), 3.5, 9.).Shape()).Shape();
    tile = BRepAlgoAPI_Cut(tile, BRepPrimAPI_MakeSphere(gp_Pnt(10, 10, 6), 2.5).Shape()).Shape();
    tile = BRepAlgoAPI_Cut(tile, BRepPrimAPI_MakeTorus(gp_Ax2(gp_Pnt(0, 0, 6), gp_Dir(0, 0, 1)), 3., .8).Shape()).Shape();
    for (int i = 0; i < rows; ++i) for (int k = 0; k < cols; ++k) { gp_Trsf t; t.SetTranslation(gp_Vec(i * 11., k * 11., 0)); b.Add(all, BRepBuilderAPI_Transform(tile, t, true).Shape()); }
    STEPControl_Writer w; w.Transfer(all, STEPControl_AsIs); std::cout << (w.Write(v[1]) == IFSelect_RetDone ? "written\n" : "failed\n");
}
