/* C interface of solidkit, the geometry engine. SPDX-License-Identifier: AGPL-3.0-or-later
 *
 * Solids never change and can be used from any thread. Every function that makes one returns NULL when it fails; then
 * sk_job_status(job) says why. Pointers returned by a "get" function live as long as the object they come from.
 * A job may be NULL: no cancel, usual limits, no reason. Lengths in millimeters, angles in degrees. */
#ifndef SOLIDKIT_H
#define SOLIDKIT_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

typedef struct sk_solid sk_solid;
typedef struct sk_job sk_job;
typedef struct sk_region sk_region;
typedef struct sk_picture sk_picture;
typedef struct sk_bytes sk_bytes;

typedef enum { SK_OK, SK_CANCELED, SK_TIME_UP, SK_TOO_LARGE, SK_BAD_INPUT, SK_DOES_NOT_FIT, SK_NOT_POSSIBLE, SK_INTERNAL } sk_status;
typedef enum { SK_CHANGED, SK_NOTHING, SK_EMPTY } sk_effect; /* the cut missed; nothing is left */
typedef enum { SK_PLANE, SK_CYLINDER, SK_CONE, SK_SPHERE, SK_TORUS, SK_EXTRUDED, SK_REVOLVED, SK_FREE } sk_kind;
typedef enum { SK_LINE, SK_CIRCLE, SK_OTHER } sk_curve;
#define SK_NONE UINT32_MAX

/* ---- jobs ---- */
sk_job* sk_job_new(uint64_t max_triangles, uint64_t max_bytes, uint32_t max_milliseconds); /* 0: usual limit */
void sk_job_free(sk_job*);
void sk_job_cancel(const sk_job*);                                   /* from any thread */
void sk_job_progress(const sk_job*, uint32_t* stage, float* part);   /* from any thread; stages as in job.rs */
sk_status sk_job_status(const sk_job*);                              /* of the last call that used this job */
const char* sk_job_message(const sk_job*);                           /* for the log, English; valid until the next call */
int sk_job_point(const sk_job*, double point[3]);                    /* 1 if the error has a place */
int sk_job_number(const sk_job*, double* number);                    /* 1 if there is one, e.g. the largest value that fits */

/* ---- solids ---- */
void sk_solid_free(sk_solid*);
sk_solid* sk_solid_copy(const sk_solid*);                            /* costs nothing */
uint32_t sk_solid_corners(const sk_solid*, const double** xyz);      /* returns the count; xyz may be NULL */
uint32_t sk_solid_triangles(const sk_solid*, const uint32_t** abc);
const uint32_t* sk_solid_face_of_triangle(const sk_solid*);
void sk_solid_measure(const sk_solid*, double* volume, double* area, double center[3], double bounds[6]); /* each may be NULL */
double sk_solid_tolerance(const sk_solid*);
uint32_t sk_solid_pieces(const sk_solid*, sk_solid** out, uint32_t room); /* returns how many there are; fills up to room */
sk_solid* sk_transformed(const sk_solid*, const double rows[12], sk_job*);  /* 3 x 4 matrix by rows */

/* ---- making; height and angle: fineness of round faces (0: usual) ---- */
sk_solid* sk_box(double x, double y, double z, uint32_t step, sk_job*);
sk_solid* sk_wedge(double x, double y, double z, double top_x, uint32_t step, sk_job*);
sk_solid* sk_cylinder(double r, double h, double height, double angle, uint32_t step, sk_job*);
sk_solid* sk_cone(double r_bottom, double r_top, double h, double height, double angle, uint32_t step, sk_job*);
sk_solid* sk_tube(double r_outer, double r_inner, double h, double height, double angle, uint32_t step, sk_job*);
sk_solid* sk_ball(double r, double height, double angle, uint32_t step, sk_job*);
sk_solid* sk_ring(double r_ring, double r_tube, double height, double angle, uint32_t step, sk_job*);
typedef struct { double radius, depth, tip_angle, sink_radius, sink_angle, bore_radius, bore_depth, above; } sk_hole; /* 0: none */
sk_solid* sk_hole_cutter(const sk_hole*, double height, double angle, uint32_t step, sk_job*);

sk_region* sk_region_new(int non_zero);                              /* 0: even-odd rule */
void sk_region_free(sk_region*);
void sk_region_start(sk_region*, double x, double y);                /* begins a new loop */
void sk_region_line(sk_region*, double x, double y, uint32_t id);    /* id SK_NONE: numbered by itself */
void sk_region_arc(sk_region*, double x, double y, double bulge, uint32_t id);
void sk_region_quad(sk_region*, double cx, double cy, double x, double y, uint32_t id);
void sk_region_cubic(sk_region*, double ax, double ay, double bx, double by, double x, double y, uint32_t id);
sk_solid* sk_extrude(const sk_region*, double h, double taper, double twist, double height, double angle, uint32_t step, sk_job*);
sk_solid* sk_revolve(const sk_region*, double turn, double height, double angle, uint32_t step, sk_job*);

/* ---- combining; effect may be NULL ---- */
sk_solid* sk_join(const sk_solid* a, const sk_solid* b, sk_effect*, sk_job*);
sk_solid* sk_cut(const sk_solid* a, const sk_solid* b, sk_effect*, sk_job*);
sk_solid* sk_common(const sk_solid* a, const sk_solid* b, sk_effect*, sk_job*);
sk_solid* sk_join_all(const sk_solid* const* list, uint32_t count, sk_job*);
sk_solid* sk_cut_all(const sk_solid* a, const sk_solid* const* list, uint32_t count, sk_effect*, sk_job*);
sk_status sk_split_by_plane(const sk_solid*, const double point[3], const double normal[3], uint32_t step, sk_solid** above, sk_solid** below, sk_job*);

/* ---- changing ---- */
sk_solid* sk_pull(const sk_solid*, uint32_t face, double distance, uint32_t step, sk_job*);
sk_solid* sk_resize_round(const sk_solid*, uint32_t face, double radius, double height, double angle, sk_job*);
sk_solid* sk_remove_faces(const sk_solid*, const uint32_t* faces, uint32_t count, sk_job*);
sk_solid* sk_move_faces(const sk_solid*, const uint32_t* faces, uint32_t count, const double rows[12], sk_job*);
/* Rounding and bevel of straight and circular edges; edges that go on without a kink come along. SK_DOES_NOT_FIT: sk_job_number is the
   largest size that fits. sk_smooth_chain gives all edges that will be changed. */
sk_solid* sk_round_edges(const sk_solid*, const uint32_t* edges, uint32_t count, double radius, double height, double angle, uint32_t step, sk_job*);
/* face SK_NONE: `distance` on both sides; else `distance` on this face and `other` on the faces across. */
sk_solid* sk_bevel_edges(const sk_solid*, const uint32_t* edges, uint32_t count, double distance, uint32_t face, double other, uint32_t step, sk_job*);
uint32_t sk_smooth_chain(const sk_solid*, const uint32_t* edges, uint32_t count, uint32_t* out, uint32_t room);
/* Walls of this thickness; the open faces get none (count 0: a closed cavity). */
sk_solid* sk_hollow(const sk_solid*, const uint32_t* open_faces, uint32_t count, double thickness, uint32_t step, sk_job*);
uint32_t sk_feature_faces(const sk_solid*, uint32_t face, uint32_t* out, uint32_t room);

/* ---- faces and edges ---- */
typedef struct {
  uint32_t step, role, piece;   /* the name */
  sk_kind kind;
  int hollow;                   /* solid outside: a hole */
  double area, center[3];
  double origin[3], axis[3];    /* plane: point and outward normal; cone: tip; ball: middle, no axis */
  double radius, second;        /* cylinder, ball; ring: both radii; cone: half angle in second */
  uint32_t loops;
} sk_face;
typedef struct {
  uint32_t faces[2], piece;
  sk_curve curve;
  double length, center[3];     /* circle: its middle; else the middle of the edge */
  double axis[3], radius;       /* circle */
  int inner, smooth, closed;
  uint32_t corners;
} sk_edge;
uint32_t sk_face_count(const sk_solid*);
int sk_face_get(const sk_solid*, uint32_t face, sk_face*);           /* 1 if there is such a face */
uint32_t sk_edge_count(const sk_solid*);
int sk_edge_get(const sk_solid*, uint32_t edge, sk_edge*);
uint32_t sk_edge_corners(const sk_solid*, uint32_t edge, const uint32_t** corners);
uint32_t sk_find_face(const sk_solid*, uint32_t step, uint32_t role, uint32_t piece, const double near_point[3]);  /* or SK_NONE */
uint32_t sk_find_edge(const sk_solid*, uint32_t face_a, uint32_t face_b, uint32_t piece, const double near_point[3]);

typedef struct {
  uint32_t face, triangle, edge, corner;   /* SK_NONE where nothing was hit */
  double point[3], normal[3], distance;    /* of the face */
  double edge_point[3], corner_point[3];
} sk_pick;
void sk_pick_ray(const sk_solid*, const double from[3], const double dir[3], double spread, sk_pick*);  /* spread in radians */

/* ---- picture, slicer mesh, saving ---- */
sk_picture* sk_picture_new(const sk_solid*, double height, double angle, double crease, sk_job*); /* height 0: as it is */
void sk_picture_free(sk_picture*);
uint32_t sk_picture_corners(const sk_picture*, const float** xyz, const float** normals);
uint32_t sk_picture_triangles(const sk_picture*, const uint32_t** abc, const uint32_t** faces);
uint32_t sk_picture_lines(const sk_picture*, const float** xyz, const uint32_t** strips, uint32_t* strip_count); /* strip: first, count, edge, smooth */
sk_picture* sk_slicer_mesh(const sk_solid*, sk_job*);                /* only corners and triangles, closed after rounding */
sk_solid* sk_refined(const sk_solid*, double height, double angle, sk_job*);
sk_bytes* sk_save(const sk_solid*);
const uint8_t* sk_bytes_get(const sk_bytes*, size_t* length);
void sk_bytes_free(sk_bytes*);
sk_solid* sk_load(const uint8_t*, size_t length, sk_job*);
double sk_deviation(const sk_solid* a, const sk_solid* b, double at[3], double* mean, sk_job*); /* largest distance; negative on failure */

/* ---- opening files and meshes ---- */
typedef struct {
  int no_repair, no_faces;      /* 0: repair and look for faces */
  int unit;                     /* 0 guess, then micron, mm, cm, inch, foot, meter */
  double tolerance;             /* 0: from the model */
  uint32_t step;
} sk_open_options;
typedef struct {
  int unit, unit_reason;        /* reason: 0 usual, 1 asked, 2 from the file, 3 too small otherwise */
  uint32_t repairs[9];          /* bad numbers, zero, double, flipped, gaps, sides split, holes, shells turned, crossings */
  uint32_t open_before, pieces;
  float share[8];               /* of the surface by sk_kind */
  double largest_distance, mean_distance, tolerance, largest_hole;
  int kept_as_mesh;             /* 0 no, 1 not asked, 2 nothing found, 3 would be too far off */
  uint32_t unresolved;          /* places where the surface ran through itself and was left as it was in the file */
  double unresolved_box[6];     /* the largest of them: x, y, z from, x, y, z to */
  int in_doubt;                 /* 1: rays through the file and the solid disagree at `doubt`: a piece is missing or too much */
  double doubt[3];
} sk_report;
sk_solid* sk_open_file(const uint8_t* bytes, size_t length, const sk_open_options*, sk_report*, sk_job*); /* STL, OBJ, 3MF */
sk_solid* sk_open_triangles(const float* xyz, uint32_t corners, const uint32_t* abc, uint32_t triangles, const sk_open_options*, sk_report*, sk_job*);

#ifdef __cplusplus
}
#endif
#endif
