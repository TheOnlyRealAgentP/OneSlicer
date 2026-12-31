---
title: Walls
about: Number of walls, thin places, the order of the walls and exact sizes: how to print strong parts and holes that fit a screw.
---
Walls are the lines that run around the outside of each layer. They carry most of the load.

## How many? {#number}

**Number of walls** in Intermediate, [Wall loops](settings.md#wall_loops) in Pro. With a 0.4 mm nozzle each wall is about 0.42 to 0.45 mm wide. So the wall thickness is about 0.85 mm with 2 walls, 1.3 mm with 3, and 1.7 mm with 4.

| Walls | For |
|---|---|
| 2 | the usual value, models to look at, boxes |
| 3 | parts that are used every day |
| 4 and more | hooks, brackets, screw holes, parts that must be tight |

What a wall costs, calculated for a bracket of 75 × 50 × 14 mm on a Creality K1C with 15 % infill:

| Walls | Time | Filament |
|---|---|---|
| 2 | 30 min | 14.5 g |
| 3 | 31 min | 15.5 g |
| 4 | 33 min | 16.5 g |
| 6 | 37 min | 18.5 g |

## Walls or infill? {#or-infill}

When a part bends, its outside carries the most, and that is where the walls are. They also hold screws. So add walls first and infill second. The comparison with numbers is under [strength against time](strength-and-time.md).

## Thin places {#thin}

A wall of a model that is 1 mm thick can't be filled exactly with lines of 0.42 mm. There are two ways out:

- **Width that fits** (in Pro: Arachne) changes the width of the lines, so that they fill the place. Letters and thin ribs come out best.
- **One width** (in Pro: Classic) keeps all lines the same and fills what is left with thin extra lines. Edges are a little more exact.

Which of the two is on at the start depends on the preset of your printer.

A detail thinner than one line can't be printed. It is missing in the preview. Make it thicker, or take a smaller nozzle.

## Order of the walls {#order}

[Walls printing order](settings.md#wall_sequence) in Pro:

- **Inner/Outer**: best for overhangs, because the outer wall can lean on the inner one.
- **Outer/Inner**: the most exact outside, but weaker at overhangs.
- **Inner/Outer/Inner**: exact and still good at overhangs, when there are at least three walls.

## Holes and sizes that fit {#fit}

Printed holes usually come out a little too small. There are three settings against it:

| Setting | What it does |
|---|---|
| **Size of holes** in Intermediate | makes every hole wider or tighter. Try 0.05 to 0.1 mm first |
| [X-Y contour compensation](settings.md#xy_contour_compensation) in Pro | the same for the outside |
| [Precise wall](settings.md#precise_outer_wall) in Pro | puts the outer wall exactly where it belongs |

To find your value, print the object "Hole test" from the [shelf](useful-objects.md) and try your screws in it.

For two parts that shall fit into each other, leave a gap in the design. 0.2 mm on each side is a good start. The object "Clearance test" shows which gap moves freely on your printer.
