---
title: Layers and quality
about: How layer height changes the look, the time and the strength of a print, with measured times, and how to get smooth surfaces and clean first layers.
---
The layer height decides more than any other setting how a print looks and how long it takes.

## Layer height {#height}

A slope is printed as steps. Thin layers make small steps, so round and slanted surfaces look smoother. Upright walls look nearly the same at any layer height.

This is what the program calculates for the 3DBenchy, a boat 60 mm long, on a Creality K1C with PLA and the presets of the maker:

| Layer height | Layers | Time | Filament |
|---|---|---|---|
| 0.08 mm | 599 | 1 h 51 min | 11.5 g |
| 0.12 mm | 400 | 1 h 16 min | 11.6 g |
| 0.16 mm | 300 | 59 min | 11.4 g |
| 0.20 mm | 240 | 49 min | 11.3 g |
| 0.24 mm | 200 | 42 min | 11.8 g |

The filament stays the same. You pay for thin layers with time only.

Which one to take, with a 0.4 mm nozzle:

- *0.20 mm* for nearly everything.
- *0.12 mm* for figures, letters and round tops.
- *0.24 mm or 0.28 mm* for large boxes and test prints.

The layer height should stay below 80 % of the nozzle, or the lines are no longer pressed onto each other. For a 0.4 mm nozzle that is 0.32 mm. The presets of your printer keep to its limits.

> [!TIP]
> If only the top of a part is round, let the program [vary the layer height](layer-heights.md): thin layers there, thick ones everywhere else.

## The first layer {#first}

[First layer height](settings.md#initial_layer_print_height) is a setting of its own. A thicker first layer forgives a plate that is not quite level. 0.2 to 0.28 mm is usual for a 0.4 mm nozzle.

The first layer is pressed wide and can stick out at the bottom, the so-called elephant foot. [Edge of the first layer](settings.md#elefant_foot_compensation) in Intermediate draws it in by a little. 0.1 to 0.2 mm is enough for most printers. This matters for parts that slide into each other.

## Surfaces on top {#top}

- *Holes or a pattern on top:* give more **Layers on top**. The thinner the layers, the more you need, because together they should be about 0.8 to 1 mm thick.
- *Ironing:* the hot nozzle goes over the upper surface once more, with very little filament. Flat tops get smooth. It takes a good while longer, and it does nothing for round surfaces. Switch it on with **Ironing** in Intermediate, or see [all its settings](settings.md#ironing_type).
- *The pattern on top* under **Lines on top** is a matter of taste. **Rings** follow the outline of the part.

## The seam {#seam}

Each layer starts and ends somewhere, which leaves a small mark. **Seam** in Intermediate says where:

| Choice | Result |
|---|---|
| **In one line** | one line, hidden in a corner when there is one |
| **At the back** | one line at the back of the plate |
| **Nearest point** | short ways for the head, marks here and there |
| **Spread out** | no line, but small dots everywhere |

On a round part no corner can hide it. There, [paint it](painting.md#seam) where nobody looks, or try [Scarf joint seam](settings.md#seam_slope_type) in Pro, which lets the end of the line run out softly over its beginning.

A vase has no seam at all with **Vase**: the wall goes up in one long spiral. It works for open shapes with one wall. The [guided example "Vase"](guided-examples.md) shows it.
