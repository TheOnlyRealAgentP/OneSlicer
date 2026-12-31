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

// What a Bambu model says about the labels on its plate; null texts are empty ones.
typedef struct { float width, depth; bool wide; const char *end_name, *bottom, *bottom_longer, *middle; } platekit_plate;
// A picture in resources/images, and its left, front, width and depth on the plate.
typedef struct { char file[64]; float place[4]; } platekit_label;

// The labels for a kind of plate (OrcaSlicer's BedType); how many were written to `out`.
size_t platekit_labels(const platekit_plate *plate, int kind, platekit_label *out, size_t room);
// The names of the strips that only one of two nozzles reaches. Areas: left, front, right, back.
size_t platekit_nozzle_labels(const float plate[4], const float left[4], const float right[4], bool chinese, platekit_label *out, size_t room);
// Turns the lightness of a picture around, for a light plate: white lines become dark, hues stay.
void platekit_for_light_plate(unsigned char *rgba, size_t bytes);

#ifdef __cplusplus
}
#endif
