// Places on the build plate (Rust, src/platekit). All lengths in millimeters.
#pragma once
#include <stddef.h>
#ifdef __cplusplus
extern "C" {
#endif

typedef struct { double min_x, min_y, max_x, max_y; } platekit_box;

// The free place nearest to (x, y) for something `width` by `depth`: writes the middle of it to `x` and `y`.
// It lies wholly inside `bed` and keeps `gap` to every box in `taken`. False when there is no such place (x and y stay).
bool platekit_free_place(const platekit_box *bed, const platekit_box *taken, size_t count, double width, double depth, double gap, double *x, double *y);

#ifdef __cplusplus
}
#endif
