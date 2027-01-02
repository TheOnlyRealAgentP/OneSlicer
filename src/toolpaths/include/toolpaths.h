/* The compact move store (Rust, src/toolpaths). Rows of 32-bit values are added at the end, then read back bit for bit. */
#ifndef TOOLPATHS_H
#define TOOLPATHS_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef struct toolpaths_store toolpaths_store;
/* bit c of floats: column c holds floats. NULL if columns is not 1 to 32. */
toolpaths_store *toolpaths_new(uint32_t columns, uint32_t floats);
void   toolpaths_free(toolpaths_store *store);
/* One thread at a time until finish; afterwards any number of threads may read. False: the call was wrong and did nothing useful. */
bool   toolpaths_push(toolpaths_store *store, const uint32_t *rows, size_t count);
bool   toolpaths_finish(toolpaths_store *store);
size_t toolpaths_len(const toolpaths_store *store);
size_t toolpaths_bytes(const toolpaths_store *store);
bool   toolpaths_read(const toolpaths_store *store, size_t first, size_t count, uint32_t *out);
bool   toolpaths_read_column(const toolpaths_store *store, uint32_t column, size_t first, size_t count, uint32_t *out);

/* Rows sorted out for drawing by the lower 16 bits of a column: kinds has 65536 entries, 0 leaves a row out, 1 marks it as kind 0
   if its bit in valid is set (bit n % 64 of word n / 64), 2 marks it as kind 1. NULL for a wrong call. */
typedef struct toolpaths_marks toolpaths_marks;
toolpaths_marks *toolpaths_mark(const toolpaths_store *store, uint32_t column, const uint8_t *kinds, const unsigned long long *valid, size_t words);
void            toolpaths_marks_free(toolpaths_marks *marks);
/* The marked rows of a kind in order; gone after drop_lists. */
const uint32_t *toolpaths_marks_list(const toolpaths_marks *marks, uint32_t kind, size_t *count);
void            toolpaths_marks_drop_lists(toolpaths_marks *marks);
/* How many rows below row are marked as kind: the place in the list where the rows from row on begin. SIZE_MAX for a wrong call. */
size_t          toolpaths_marks_before(const toolpaths_marks *marks, const toolpaths_store *store, uint32_t kind, size_t row);
/* The light picture (light.rs): ribbons along the lines that are seen from outside, two corners a point, in three lists that are strips of
   triangles: 0 the walls, 1 what else is always seen, 2 what is seen when the print is cut open. */
typedef struct {
    uint32_t columns[7];   /* x, y, z, height, width, look, layer */
    const uint8_t *kinds;  /* for the lower 16 bits of look: 0 not at all, 1 wall, 2 surface, 3 inside, 4 thin (no material) */
    const uint64_t *seen;  /* from toolpaths_seen: lines of the inside that are seen all the same */
    size_t   seen_words;
    float    tolerance;    /* mm a ribbon may be beside its line */
    float    thin;         /* half the thickness of the thin ones, mm */
    uint32_t merge;        /* 1; or more: only walls, one for so many layers */
    uint32_t layers;
    float    low[3];       /* the lowest place of the print */
    float    step;         /* mm of one step of a corner's position */
} toolpaths_light_wanted;
/* position: steps from low; across: to the right of the line, 1.0 is 8192; half: width and height, 1 mm is 4096, the height negative
   for the second corner of a point */
typedef struct { uint16_t position[3]; uint16_t layer; int16_t across[2]; int16_t half[2]; } toolpaths_corner;
typedef struct toolpaths_ribbons toolpaths_ribbons;
/* sets a bit for each row where a line of the inside begins which is seen from above or from below; words: one for each 64 rows */
bool               toolpaths_seen(const toolpaths_store *store, const uint32_t columns[7], const uint8_t *kinds, uint64_t *out, size_t words);
/* the lines which begin at the rows first <= n < last; may be called by several threads for several parts */
toolpaths_ribbons *toolpaths_light(const toolpaths_store *store, const toolpaths_light_wanted *wanted, size_t first, size_t last);
/* takes the parts, in the order of the print */
toolpaths_ribbons *toolpaths_light_join(toolpaths_ribbons *const *parts, size_t count);
void               toolpaths_light_free(toolpaths_ribbons *ribbons);
/* ids: for each corner the vertex it comes from, to be replaced by its color */
const toolpaths_corner *toolpaths_light_corners(toolpaths_ribbons *ribbons, uint32_t list, uint32_t **ids, size_t *count);
void               toolpaths_light_drop_corners(toolpaths_ribbons *ribbons);
/* the first corner of the lines which begin at row id or later */
size_t             toolpaths_light_before(const toolpaths_ribbons *ribbons, uint32_t list, uint32_t id);

/* does a part stand, and what of it hangs in the air (stands.rs): areas in mm2, heights in mm */
typedef struct { double foot, hangs, from; } toolpaths_stands;
typedef struct { const float *corners; size_t n_corners; const int32_t *triangles; size_t n_triangles; double matrix_3x4_rows[12]; } toolpaths_part;
/* all parts of an object together: one that lies on another or reaches into it is held by it */
void stands_add(toolpaths_stands *sum, const toolpaths_part *parts, size_t n, double angle);
/* what supports would have to hold (undersides.rs): the largest level underside in the air in mm2; is only the plate below all that hangs: 1 yes, 0 no,
   -1 nothing hangs */
typedef struct { double flat; int32_t plate_below; } toolpaths_undersides;
toolpaths_undersides undersides_of(const toolpaths_part *parts, size_t n, double angle);
/* on which sides a part can lie (ways.rs), the largest first: where that side looks to now, and what touches the plate, hangs in the air and how high it
   and wide it is then. Writes at most `room`, says how many. */
typedef struct { double to[3], foot, hangs, height, wide[2]; } toolpaths_way;
size_t ways_to_lie(const toolpaths_part *parts, size_t n, double angle, toolpaths_way *out, size_t room);
/* places for the pins of a cut: the outlines of the cut as x, y in mm, `room` mm away from every edge. Writes at most two places into out[4]. */
size_t cut_pins(const double *points, const uint32_t *loops, size_t n_loops, double room, double *out);

/* the sections of a part (sections.rs): cut where neighbors meet at more than `angle` degrees, areas under `crumb` mm2 go to a neighbor; the largest first.
   kind: 0 flat (value: how far it is along `way`), 1 tube, 2 hole (value: radius, way: axis), 3 curved. `reach`: how far it goes along its own three ways. */
typedef struct toolpaths_sections toolpaths_sections;
typedef struct { double area, low[3], high[3], way[3], value, reach[3]; uint32_t kind, triangles; } toolpaths_section;
/* what does not depend on the angle is made once, then each angle is only another walk. Null when it was stopped: `stop` (may be null) is a byte that another
   thread sets */
typedef struct toolpaths_ground toolpaths_ground;
toolpaths_ground *sections_ground(const toolpaths_part *parts, size_t n, const uint8_t *stop);
toolpaths_sections *sections_cut(const toolpaths_ground *g, double angle, double crumb, const uint8_t *stop);
void sections_ground_free(toolpaths_ground *g);
void sections_view(const toolpaths_sections *s, const uint32_t **of, size_t *triangles, const toolpaths_section **list, size_t *count);
/* those that look like section i (what 0) or lie level with it (what 1); all letters of a sign (2) or the whole of a hole (3), with section i itself.
   Writes at most `room`, says how many there are */
size_t sections_like(const toolpaths_sections *s, size_t i, uint32_t what, uint32_t *out, size_t room);
void sections_free(toolpaths_sections *s);
/* which triangles look up, no more than `angle` degrees away from it: 1 or 0 for each */
void sections_up(const toolpaths_ground *g, double angle, uint8_t *out, size_t room);

/* how often the filament changes (changes.rs), before anything is sliced. `purge`: slots * slots in mm3, from * slots + to. slot counts from 0 here. */
typedef struct { uint32_t slot, body; double from, to; toolpaths_part part; } changes_paint;   /* from, to: of a body, only between these heights */
typedef struct { uint32_t changes, mixed, highest; double purge; } toolpaths_changes;
/* height and slot are set when one change at a height does the same, else the height is 0 */
toolpaths_changes changes_of(const changes_paint *paint, size_t n, const double *tops, size_t layers, size_t top, size_t bottom, const double *purge, size_t slots, double *height, uint32_t *slot);

/* Tall, thin parts printed slower (tall.rs). Layers of an object from the bottom up: tops and heights in mm and islands per layer (n each),
   loops per island (the outline first), corners per loop, all corners one after the other as x, y in mm. */
typedef struct {
  const double *tops, *heights; const uint32_t *islands; size_t n;
  const uint32_t *loops; size_t n_islands; const uint32_t *corners; size_t n_loops; const double *points; size_t n_points;
} tall_slices;
/* out[n]: height divided by thickness at each layer. False and zeros if the numbers do not fit together. */
bool tall_ratios(const tall_slices *slices, double *out);
/* From start to end speed and acceleration fall evenly to these shares (0 to 1). */
typedef struct { double start, end, speed, acceleration; } tall_rule;
typedef struct { double speed, acceleration; } tall_share_t;
tall_share_t tall_share(tall_rule rule, double at);
/* The speed of a line in mm/s with this share; least: the filament's lowest speed, outer: the speed of the outer wall. */
double tall_speed(double now, double share, double least, double outer);
/* Moves that are written down already, slower: hands the text to take, which copies it. */
void tall_slower_text(const char *text, size_t length, tall_share_t share, void (*take)(void *user, const char *text, size_t length), void *user);
/* A printer whose plate moves back and forth, by the name of its model; for profiles that do not say it. */
bool tall_bed_moves(const char *model);
/* What the maker of a printer does about it: from start to end the acceleration falls to `acceleration` percent, `least` mm/s2. */
typedef struct { double start, end, speed, acceleration, least; } tall_advice_t;
bool tall_advice(const char *model, const char *preset, double acceleration, tall_advice_t *out);

/* Infill of straight lines, lighter further inside (graded.rs). The object once for all layers; NULL if the numbers do not fit together. */
typedef struct graded_object graded_object;
graded_object *graded_new(const tall_slices *slices);
void           graded_free(graded_object *object);
/* parallel lines: normal * place = first + number * spacing, in mm */
typedef struct { double normal[2], first, spacing; } graded_family;
typedef struct { double from[2], to[2]; uint32_t family; } graded_line;
/* steps halves of the density until depth below the walls and the closed layers on top; an end stops `short_of` before the line it meets */
typedef struct { uint32_t steps; double depth, walls, top; bool near_walls; double short_of; } grading_t;
/* Halvings from the density outside that keep the inside at least as dense as wanted. */
uint32_t graded_steps(double outside, double inside);
/* Hands each line as it is printed to take: n corners, two numbers each. Any number of threads at a time. */
void graded_grade(const graded_object *object, size_t layer, const graded_family *families, size_t n_families, const graded_line *lines, size_t n_lines,
                  const grading_t *grading, void (*take)(void *user, const double *corners, size_t n), void *user);

/* No tower: where the old color goes after a change of filament (inside.rs). may: one bit for each change after which this piece may be printed;
   poor: the same where the color would shine through, used only when nothing else is left; hidden: mm of plastic that hide it.
   after[n_places]: the change each one follows, or 255: printed as always. left, shining [n_changes]: mm3 without room, mm3 that shine through. */
typedef struct { double volume; uint32_t may, poor; double hidden; } inside_place;
void   inside_plan(const double *need, size_t n_changes, const inside_place *places, size_t n_places, uint8_t *after, double *left, double *shining);
/* Infill density from 0 to 1 with which `need` mm3 more fit on a layer; below 0: not even full. */
double inside_density(double need, double area, double height, double now);
/* The least to purge when these filaments follow each other in the best order; table: n x n, from * n + to. */
double inside_least(const double *table, size_t n, const uint32_t *filaments, size_t n_filaments);
/* How much a color shines through a wall: from about 5 on one begins to see it. A guess. */
double inside_shines_through(const uint8_t inside[3], const uint8_t wall[3], double thickness);

/* Looks through a finished print file before a printer gets it: JSON as Report::json in check.rs says it, to be given to print_file_check_free.
   Null: it can't be read, or go_on said false. */
char *print_file_check(const char *path, bool (*go_on)(void *user), void *user);
void  print_file_check_free(char *text);

/* Does a G-code template have expressions within each other so deeply that reading them would end the program? whole: the text is one expression,
   without braces around it (nesting.rs) */
bool gcode_nested_too_deeply(const char *text, bool whole);
/* The same for a model in FBX or glTF with parts within parts, which Assimp reads; other files: false. */
bool model_nested_too_deeply(const char *path);

/* The change of filament of this printer (printer_model) step by step, with placeholders, so that the print file decides how much is purged; first:
   what stands in the start instead of its T command. Null: not known for this printer (change.rs). */
const char *change_by_file(const char *printer, bool first);

/* Radius of a tree support `below` mm under the part when its tip is thin: a cone from tip to branch over length, then growth per mm (thin.rs). */
double thin_tip_radius(double below, double branch, double tip, double length, double growth);

/* Arcs for an overhang without support (arcs.rs). Rings: outlines and holes in mm, counts points each. area: where the middles of the lines go;
   firm: the layer below. bridge: the way straight lines would go, in radians, or NAN. False: it is a bridge after all, or too large, or the
   numbers do not fit together. left: the share of the overhang no line reaches. The lines come in the order in which they have to be printed. */
typedef struct { const double *points; const uint32_t *counts; size_t n; } arc_rings;
bool overhang_arcs(const arc_rings *area, const arc_rings *firm, double spacing, double widest, double bridge, double *left,
                   void (*take)(void *user, const double *points, size_t n), void *user);

#ifdef __cplusplus
}
#endif
#endif
