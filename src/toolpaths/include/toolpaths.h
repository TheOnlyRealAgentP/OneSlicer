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
/* does a part stand, and what of it hangs in the air (stands.rs): areas in mm2, heights in mm */
typedef struct { double foot, hangs, from; } toolpaths_stands;
typedef struct { const float *corners; size_t n_corners; const int32_t *triangles; size_t n_triangles; double matrix_3x4_rows[12]; } toolpaths_part;
/* all parts of an object together: one that lies on another or reaches into it is held by it */
void stands_add(toolpaths_stands *sum, const toolpaths_part *parts, size_t n, double angle);

#ifdef __cplusplus
}
#endif
#endif
