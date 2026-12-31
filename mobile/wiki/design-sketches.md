---
title: Sketches and drawings
about: Draw an outline and pull it up into a part, use rules like level and parallel, and open or save DXF, SVG and PDF drawings in OneSlicer.
---
Some parts are easier to draw than to build from boxes: a gasket, a bracket with an odd outline, a round knob.

## From a drawing to a part {#pull-up}

1. Press **Draw**. The view looks straight down at the ground. Touch a face of a part first, and you draw on that face.
2. Take **Rectangle**, **Circle**, **Line** or **Arc** and draw. Lines snap to be level, upright, and to ends and middles.
3. Touch a size and type it. What you typed stays; everything else can still be pulled.
4. What is closed all around gets a color. **Take away** removes a piece that is too much.
5. Press **Pull up** and type the height.

A circle inside a rectangle stays open: that is a hole.

To change the drawing later, touch the part and open the drawing in the bar above it. The part follows.

![A drawing with a rectangle and a circle and their sizes](pictures/sketch.webp "What is closed all around has a color and can be pulled up.")

### Round parts {#turn}

Draw half of the outline, choose the line in the middle, and press **Turn around a line**. That makes knobs, bottles and wheels.

## Rules {#rules}

In Intermediate and Pro lines can have rules. Pick one or several things, and the panel offers what fits:

| Rule | What it does |
|---|---|
| Level, Upright | the line stays exactly level or upright |
| Parallel, Square | how two lines lie to each other |
| Equally long | both lines follow one size |
| Same middle | two circles around one point |
| Touching | a line touches a circle without a corner |
| Mirrored | both sides stay the same |

Lines that are settled turn green. The panel says how much can still move. If a new rule doesn't go together with the others, the tool names the one it clashes with, and you choose.

Also there: **Round** for corners, **Beside** for a copy of the outline at a distance, and **Mirror**. **Only a help line** makes a line that is not part of the outline.

## Open a drawing from a file {#files}

DXF and SVG files open as drawings. That is how a drawing from another CAD program becomes a part.

- *DXF:* lines, arcs, circles, polylines, ellipses and splines are read. Texts, sizes and hatches are left out, and the tool tells you how many.
- *SVG:* paths and all basic shapes are read, colors and texts are not.
- If the file doesn't say its unit, the tool takes millimeters and says so. **It is in inches** changes that.
- *Not read:* DWG files, binary DXF files, compressed SVG files. Save them as DXF R12 or as plain SVG.

## A drawing without a part {#flat}

A drawing can stay flat, for a laser cutter or a template on paper. **Save the drawing** writes **DXF**, **SVG** or **PDF**. The PDF has the real size when it is printed at 100 %.

For a sheet with views and sizes of a finished part, see [drawing on paper](design-paper.md).
