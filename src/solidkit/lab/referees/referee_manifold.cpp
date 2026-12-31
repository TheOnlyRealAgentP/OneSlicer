// Test-only referee: runs the same operations with the Manifold library (Apache-2.0) and prints volume, area, triangles and time.
// usage: referee_manifold FILE REPEAT
// FILE: repeated { u32 op (0 join, 1 cut, 2 common), mesh a, mesh b }, mesh: u32 corners, u32 triangles, f64 xyz..., u32 abc...
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <vector>
#include "manifold/manifold.h"

using namespace manifold;
using Clock = std::chrono::steady_clock;

static bool read_mesh(FILE* f, MeshGL64& m) {
  uint32_t n[2];
  if (fread(n, 4, 2, f) != 2) return false;
  m.numProp = 3;
  m.vertProperties.resize(size_t(n[0]) * 3);
  std::vector<uint32_t> t(size_t(n[1]) * 3);
  if (fread(m.vertProperties.data(), 8, m.vertProperties.size(), f) != m.vertProperties.size()) return false;
  if (fread(t.data(), 4, t.size(), f) != t.size()) return false;
  m.triVerts.assign(t.begin(), t.end());
  return true;
}
static double ms(Clock::time_point a) { return std::chrono::duration<double, std::milli>(Clock::now() - a).count(); }

int main(int argc, char** argv) {
  if (argc < 2) return 2;
  int repeat = argc > 2 ? atoi(argv[2]) : 1;
  FILE* f = fopen(argv[1], "rb");
  if (!f) return 2;
  uint32_t op;
  while (fread(&op, 4, 1, f) == 1) {
    MeshGL64 a, b;
    if (!read_mesh(f, a) || !read_mesh(f, b)) return 3;
    auto t0 = Clock::now();
    Manifold x(a), y(b);
    int bad = x.Status() != Manifold::Error::NoError || y.Status() != Manifold::Error::NoError;
    double load = ms(t0), best = 1e300, vol = 0, area = 0;
    size_t tris = 0, parts = 0;
    for (int i = 0; i < repeat; i++) {
      auto t1 = Clock::now();
      Manifold r = x.Boolean(y, op == 0 ? OpType::Add : op == 1 ? OpType::Subtract : OpType::Intersect);
      bad |= (r.Status() != Manifold::Error::NoError) * 2;
      double t = ms(t1);
      if (t < best) best = t;
      if (i == 0) vol = r.Volume(), area = r.SurfaceArea(), tris = r.NumTri(), parts = repeat > 1 ? 0 : r.Decompose().size();
    }
    printf("%d %.17g %.17g %zu %zu %.4f %.4f\n", bad, vol, area, tris, parts, best, load);
    fflush(stdout);
  }
  return 0;
}
