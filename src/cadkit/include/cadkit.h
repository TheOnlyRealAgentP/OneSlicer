/* The design tool (src/cadkit). One design is open at a time. All functions can be called from any thread; none of them
 * throws. Texts are UTF-8. */
#pragma once
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

/* called from any thread whenever there is something new to show; it must only pass the news on */
void cad_start(void (*news)(void));

/* {"do": "...", ...} -> {"ok": ...} or {"error": {"msg": "...", "args": [...]}}. The commands are in ffi.rs. */
char *cad_call(const char *json);
void cad_text_free(char *text);

/* A touch as a ray: from x y z, direction x y z, millimeters a dp takes where the scene is looked at, distance of that place.
 * phase 0 down (returns 1 when something was taken, else the touch turns the view), 1 moved, 2 up, 3 taken away, 4 tap */
int32_t cad_touch(int32_t phase, const double ray[8]);

typedef struct {
    const float *corners, *normals;          /* 3 numbers each */
    const uint32_t *triangles, *marked;      /* 3 numbers each; marked: what is selected */
    const float *lines;                      /* pairs of points, 3 numbers each */
    uint64_t corner_count, triangle_count, marked_count, line_points;
    uint64_t geometry;                       /* changes when corners, triangles or lines do */
    const float *glow;                       /* one number for each corner, 0 to 1: how bright it is with light behind it; null: seen in the light of the room */
    uint32_t tint;                           /* 0 the part; when comparing 1 what was added, 2 what was taken away; 0x01RRGGBB: this color */
    const uint32_t *light;                   /* few triangles with the same corners, for while the view is turned */
    uint64_t light_count;                    /* 0: all can be drawn */
} CadLayer;
typedef struct CadScene CadScene;
/* the scene if its number is not `known`, else null */
CadScene *cad_scene(uint64_t known);
uint64_t cad_scene_number(const CadScene *scene);
uint32_t cad_scene_layers(const CadScene *scene);
void cad_scene_layer(const CadScene *scene, uint32_t index, CadLayer *out);
/* the box around what is shown, 0: nothing is there */
int32_t cad_bounds(double low[3], double high[3]);
/* edges of a selected shape that cuts: pairs of points */
const float *cad_scene_ghost(const CadScene *scene, uint64_t *points);
void cad_scene_free(CadScene *scene);
/* A large STEP file in pieces of about `most` bytes, each one a complete file with some of the bodies. Null: read it as a whole. Any thread. */
typedef struct StepPieces StepPieces;
StepPieces *step_pieces(const char *path, uint64_t most);
uint32_t step_pieces_count(const StepPieces *pieces);
uint32_t step_piece_bodies(const StepPieces *pieces, uint32_t index);
/* the first product in it is the last one of the piece before: 1 one shape with many bodies, 2 bodies with a shape each; 0 no */
int32_t step_piece_goes_on(const StepPieces *pieces, uint32_t index);
/* the text of a piece; freed with cad_bytes_free */
uint8_t *step_piece(const StepPieces *pieces, uint32_t index, uint64_t *size);
void step_pieces_free(StepPieces *pieces);
/* The part is shown cut open: a point is not drawn when x p.x + y p.y + z p.z > w. 0: it is not */
int32_t cad_section(double plane[4]);

/* Opens a mesh for editing, in the background. about: {"name", "page", "license", "author", "repair", "find_faces",
 * "unit", "tolerance"}, and for one of several parts of an object {"part": its name, "key": its number from 1} */
void cad_open(const float *corners, uint64_t corner_count, const uint32_t *triangles, uint64_t triangle_count, const char *about);

/* The parts for the plate as closed meshes. Null with a text (free it) when there are none. */
typedef struct CadPlate CadPlate;
/* original: not the design, but the models it was made from, as they came */
CadPlate *cad_plate(int32_t original, char **error);
/* one of the useful objects with other values, without the design tool: about = {"path": ".../design.json", "sizes": {"width": 60},
   "texts": {"3": "KEYS"}, "font": "...ttf"}. NULL and an error when these sizes don't go together. */
CadPlate *cad_object(const char *about, char **error);
/* What a maker made (cad_call "make_open" and the others). `key` of each part is its color: 0x01RRGGBB, 0: none. */
CadPlate *cad_made(char **error);
/* The build with this number is wanted from the maker now: work on an older one stops. Takes no time, from any thread. */
void cad_hurry(uint64_t number);
/* A plate from 0 up to `height` from the outlines of a drawing with very many lines: `count` rings with `sizes[i]` points of two numbers each, every ring
 * closed by itself. NULL and an error when it can't be made or was stopped, NULL without one when nothing is inside. `go_on` is asked once, as soon as
 * cad_outline_stop works; 0 stops it then already. */
CadPlate *cad_outline(const double *points, const uint32_t *sizes, uint32_t count, int32_t even_odd, double height, int32_t (*go_on)(void), char **error);
/* Stops cad_outline. Takes no time, from any thread. */
void cad_outline_stop(void);
/* How many steps a sweep over these outlines takes, [0] from below to above, [1] from left to right: what a program like Clipper has to do. */
void cad_sweep(const double *points, const uint32_t *sizes, uint32_t count, double steps[2]);
uint32_t cad_plate_parts(const CadPlate *plate);
void cad_plate_part(const CadPlate *plate, uint32_t index, uint32_t *body, const char **name, const float **corners, uint64_t *corner_count, const uint32_t **triangles, uint64_t *triangle_count,
                    uint32_t *key, int32_t *same);   /* key: which part of the opened object it was (0: none); same: nothing was done to it */
/* how the part was moved, turned and scaled as a whole since it is there: three rows of four numbers */
void cad_plate_moved(const CadPlate *plate, uint32_t index, double rows[12]);
void cad_plate_free(CadPlate *plate);

/* the open design as bytes, for the project file */
uint8_t *cad_save(uint64_t *size);
void cad_bytes_free(uint8_t *data, uint64_t size);
/* 1 when the design was opened */
int32_t cad_load(const uint8_t *data, uint64_t size);
/* which design is open: another number after "new" or a load, the same again after going back to it */
uint32_t cad_link(void);

/* A shelf holds all designs of a project in one block of bytes. Puts the open design there under its number (0: a new one,
 * written back) and gives the new shelf (cad_bytes_free). */
uint8_t *cad_shelve(const uint8_t *shelf, uint64_t size, uint32_t *id, uint64_t *new_size);
/* The designs of two projects in one block (cad_bytes_free). Those of the second get other numbers: each its own plus `by`. */
uint8_t *cad_shelf_join(const uint8_t *shelf, uint64_t size, const uint8_t *more, uint64_t more_size, uint32_t *by, uint64_t *new_size);
/* opens a design from the shelf; 1 when it was there */
int32_t cad_unshelve(const uint8_t *shelf, uint64_t size, uint32_t id);
/* the same for the sheet with this number (0: any); 2: the user is on a later sheet, nothing was opened */
int32_t cad_unshelve_on(const uint8_t *shelf, uint64_t size, uint32_t id, uint64_t sheet);
/* a number that changes with one design on the shelf, 0: not there */
uint64_t cad_shelf_print(const uint8_t *shelf, uint64_t size, uint32_t id);

#ifdef __cplusplus
}
#endif
