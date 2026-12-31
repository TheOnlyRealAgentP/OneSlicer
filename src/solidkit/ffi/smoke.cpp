// Uses the C interface like the app does: make, cut, ask, draw, save, open; and hands in nonsense.
#include "solidkit.h"
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <string>
#include <vector>
#define CHECK(x) do { if (!(x)) { std::printf("line %d: %s (%s)\n", __LINE__, #x, sk_job_message(job)); std::exit(1); } } while (0)
static bool near(double a, double b) { return std::fabs(a - b) < 1e-3 * (std::fabs(b) + 1); }

int main() {
  sk_job* job = sk_job_new(0, 0, 0);
  sk_solid* box = sk_box(40, 20, 5, 1, job);
  const double at[12] = {1, 0, 0, 10, 0, 1, 0, 10, 0, 0, 1, -1};
  sk_solid* pin = sk_cylinder(3, 9, 0, 0, 2, job);
  sk_solid* tool = sk_transformed(pin, at, job);
  sk_effect effect;
  sk_solid* part = sk_cut(box, tool, &effect, job);
  CHECK(part && effect == SK_CHANGED);
  double volume, area, center[3], bounds[6];
  sk_solid_measure(part, &volume, &area, center, bounds);
  CHECK(std::fabs(volume - (4000 - 3.14159 * 45)) < 1 && bounds[3] == 40);
  CHECK(sk_face_count(part) == 7 && sk_edge_count(part) == 14);
  const double none[3] = {0, 0, 0};
  uint32_t wall = sk_find_face(part, 2, 2, 0, none);
  sk_face f;
  CHECK(sk_face_get(part, wall, &f) == 1 && f.kind == SK_CYLINDER && f.hollow == 1 && f.radius == 3 && !sk_face_get(part, 99, &f));
  sk_edge e;
  int circles = 0;
  for (uint32_t i = 0; i < 14; i++) {
    CHECK(sk_edge_get(part, i, &e));
    circles += e.curve == SK_CIRCLE && e.radius == 3;
  }
  CHECK(circles == 2);
  const double eye[3] = {30, 10, 100}, down[3] = {0, 0, -1};
  sk_pick p;
  sk_pick_ray(part, eye, down, 0.01, &p);
  CHECK(p.face == sk_find_face(part, 1, 1, 0, none) && near(p.distance, 95) && p.edge == SK_NONE);
  sk_solid* wide = sk_resize_round(part, wall, 4, 0, 0, job);
  double v2;
  sk_solid_measure(wide, &v2, nullptr, nullptr, nullptr);
  CHECK(std::fabs(volume - v2 - 3.14159 * 35) < 1);
  uint32_t faces[8], n = sk_feature_faces(part, wall, faces, 8);
  sk_solid* plain = sk_remove_faces(part, faces, n, job);
  sk_solid_measure(plain, &v2, nullptr, nullptr, nullptr);
  CHECK(n == 1 && near(v2, 4000));
  sk_solid* thick = sk_pull(part, sk_find_face(part, 1, 1, 0, none), 2, 3, job);
  CHECK(thick);

  sk_picture* pic = sk_picture_new(part, 0.005, 5, 0, job);
  const float *xyz, *normals, *lines;
  const uint32_t *abc, *face_of, *strips;
  uint32_t strip_count;
  CHECK(sk_picture_corners(pic, &xyz, &normals) > 100 && normals && sk_picture_triangles(pic, &abc, &face_of) > 100 && face_of);
  CHECK(sk_picture_lines(pic, &lines, &strips, &strip_count) > 0 && strip_count == 14);
  sk_picture* mesh = sk_slicer_mesh(part, job);
  uint32_t corners = sk_picture_corners(mesh, &xyz, nullptr), tris = sk_picture_triangles(mesh, &abc, nullptr);

  // Back in as a foreign mesh.
  sk_report report;
  sk_solid* opened = sk_open_triangles(xyz, corners, abc, tris, nullptr, &report, job);
  CHECK(opened && report.kept_as_mesh == 0 && report.pieces == 1 && sk_face_count(opened) == 7);
  std::string obj = "v 0 0 0\nv 9 0 0\nv 0 9 0\nv 0 0 9\nf 1 3 2\nf 1 2 4\nf 2 3 4\nf 3 1 4\n";
  sk_solid* corner = sk_open_file(reinterpret_cast<const uint8_t*>(obj.data()), obj.size(), nullptr, &report, job);
  sk_solid_measure(corner, &v2, nullptr, nullptr, nullptr);
  CHECK(near(v2, 121.5));

  sk_bytes* bytes = sk_save(part);
  size_t length;
  const uint8_t* data = sk_bytes_get(bytes, &length);
  sk_solid* again = sk_load(data, length, job);
  CHECK(again && sk_deviation(part, again, nullptr, nullptr, job) < 1e-9);
  CHECK(!sk_load(data, length / 2, job) && sk_job_status(job) == SK_BAD_INPUT && *sk_job_message(job));

  // The same bits everywhere: smoke.mjs builds this part in WebAssembly and compares.
  const double turn[12] = {0.36, 0.48, -0.8, 1, -0.8, 0.6, 0, 2, 0.48, 0.64, 0.6, 3};
  sk_solid* ball = sk_ball(7, 0.002, 2, 5, job);
  sk_solid* turned = sk_transformed(part, turn, job);
  sk_solid* mix = sk_join(turned, ball, nullptr, job);
  // All edges of a block with a hole rounded, then hollow and open below.
  uint32_t all[14], chain[14];
  for (uint32_t i = 0; i < 14; i++) all[i] = i;
  CHECK(sk_smooth_chain(part, all, 1, chain, 14) == 1 && chain[0] == 0);
  sk_solid* soft = sk_round_edges(turned, all, 14, 1, 0, 0, 7, job);
  CHECK(soft);
  CHECK(!sk_round_edges(part, all, 14, 3, 0, 0, 7, job) && sk_job_status(job) == SK_DOES_NOT_FIT);
  double most;
  CHECK(sk_job_number(job, &most) && most > 2.45 && most <= 2.5);
  sk_solid* slope = sk_bevel_edges(part, all, 1, 1, SK_NONE, 0, 7, job);
  sk_solid_measure(slope, &v2, nullptr, nullptr, nullptr);
  CHECK(volume - v2 > 1);
  const uint32_t floor = sk_find_face(soft, 1, 0, 0, none);
  sk_solid* cup = sk_hollow(soft, &floor, 1, 0.75, 8, job);
  CHECK(cup);
  sk_solid* both = sk_join(mix, cup, nullptr, job);
  sk_solid_free(mix), sk_solid_free(soft), sk_solid_free(slope), sk_solid_free(cup);
  mix = both;
  sk_bytes* same = sk_save(mix);
  data = sk_bytes_get(same, &length);
  uint32_t hash = 2166136261u;
  for (size_t i = 0; i < length; i++) hash = (hash ^ data[i]) * 16777619u;
  std::printf("fingerprint %zu %08x\n", length, hash);
  sk_bytes_free(same), sk_solid_free(ball), sk_solid_free(turned), sk_solid_free(mix);

  sk_region* r = sk_region_new(1);
  sk_region_start(r, 5, 0);
  sk_region_arc(r, -5, 0, 1, 7);
  sk_region_line(r, 5, 0, 8);
  sk_solid* half = sk_extrude(r, 2, 0, 0, 0.001, 2, 4, job);
  sk_solid_measure(half, &v2, nullptr, nullptr, nullptr);
  CHECK(std::fabs(v2 - 3.14159 * 25) < 0.1 && sk_find_face(half, 4, 7, 0, none) != SK_NONE);
  sk_solid *above, *below;
  CHECK(sk_split_by_plane(part, eye, down, 9, &above, &below, job) == SK_OK && above && below);

  // Nonsense.
  double number;
  CHECK(!sk_box(-1, 1, 1, 0, job) && sk_job_status(job) == SK_BAD_INPUT);
  CHECK(!sk_extrude(r, 9, 60, 0, 0, 0, 0, job) && sk_job_status(job) == SK_DOES_NOT_FIT && sk_job_number(job, &number) && number > 10);
  CHECK(!sk_cut(nullptr, part, nullptr, job) && !sk_cut(part, nullptr, nullptr, nullptr) && !sk_open_file(nullptr, 5, nullptr, nullptr, nullptr));
  CHECK(sk_face_count(nullptr) == 0 && sk_solid_corners(nullptr, nullptr) == 0);
  sk_job_cancel(job);
  CHECK(!sk_join(part, half, nullptr, job) && sk_job_status(job) == SK_CANCELED);
  for (sk_solid* s : {box, pin, tool, part, wide, plain, thick, opened, corner, again, half, above, below}) sk_solid_free(s);
  sk_solid_free(nullptr);
  sk_picture_free(pic), sk_picture_free(mesh), sk_bytes_free(bytes), sk_region_free(r), sk_job_free(job);
  std::puts("C interface: ok");
}
