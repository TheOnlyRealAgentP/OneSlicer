---
title: Every tool for shaping
short: The tools
about: All tools of the design tool in OneSlicer: shapes, hole, text, round, bevel, hollow, pull a face, copy, repeat, mirror, combine and split.
---
The tools stand at the left. What doesn't fit there is behind **More**.

## Shapes {#shapes}

**Box**, **Cylinder**, **Sphere**, **Cone**, **Tube**, **Wedge**, **Ring** and **Slot**. Press one, and it stands on the ground. Touch a face of the part first, and it stands there.

Each shape can do three things:

| Choice | What happens |
|---|---|
| **Adds** | it grows together with the part |
| **Cuts** | it takes its shape out of the part |
| **Separate** | it stays a part of its own, for example a lid |

So a pen cup is a cylinder with a second one that cuts. A slot is a hole with straight sides, for a screw that has to move.

**Text** works the same way: raised, cut in, or separate.

## Hole {#hole}

Press **Hole** and touch any flat face. It goes in at a right angle. Type its diameter and depth, and the distance to the edges. The hole keeps that distance when the part gets longer.

Printed holes come out a little small. For a screw that shall slide through, add 0.4 mm: 4.4 for M4.

## Pull a face {#pull}

Touch a flat side and pull the arrow. The part gets longer or shorter there. This works with downloaded models too.

## Round and bevel {#edges}

**Round** makes edges soft, **Bevel** cuts them at 45 degrees. Touch one edge after the other; they all belong to the same step. Then type the radius or pull the arrow.

If a radius is too large for the edge, the tool says how large it can be.

> [!TIP]
> Round upright edges, but bevel the edge that lies on the plate. A rounded edge at the bottom begins nearly flat in the air and prints badly.

## Hollow {#hollow}

**Hollow** takes out the inside and leaves a wall. Touch the side that shall stay open first, for example the top of a box. Type how thick the wall is; 2 mm is the usual value.

Below, the tool tells what that means for the filament. Hollowing pays off only for large parts, because the new inner side needs walls as well. Examples, calculated with 2 mm walls and 15 % infill:

| Part | Solid | Hollow |
|---|---|---|
| Boat, 60 mm long | 11.3 g | 13.3 g |
| Ball, 100 mm | 128 g | 72 g |
| Box, 160 mm | 441 g | 210 g |

A closed hollow space has a ceiling that is printed in the air. The tool warns you about it.

## Copy, repeat, mirror {#many}

- **Copy** makes one more of a shape.
- **Repeat** makes a **Row**, a **Grid** or a **Circle** of it. Type how many and how far apart. Change the first one, and all others follow.
- **Mirror** needs a flat side of the part. The mirrored half can be **Joined**, **Separate**, or you keep **Only it**.

## Combine and take apart {#combine}

**Combine** makes one part from several: **Join**, **Cut away** or **Keep the overlap**.

## Bolts, nuts and gears {#ready}

**Bolt**, **Nut**, **Screw cap** and **Gear** are ready-made. **Thread** cuts one into a round pin or a hole. They have a [page of their own](design-threads.md).

## A flat bottom {#flat}

**Flat bottom** cuts off a little below, so that a round part stands on the plate.

## Look inside {#look-inside}

**Look inside** cuts the part open in the picture, so that you see walls, hollows and threads. The part itself stays whole, and so does what you print.

![The jar with its lid, cut open from the front: walls, floor and thread are seen, and at the right the buttons for it](pictures/design-inside.webp "The jar from the useful objects, cut open from the front")

Choose **Front**, **Side** or **Top**. Type how much is **Cut away**, move the slider, or pull the arrow at the cut. When a hole is near, the cut goes through its middle. **The other half** shows the other side, and **Whole again** ends it.

What is cut away can't be touched. So you reach faces inside that are hidden otherwise. To cut along a flat side of the part, touch it first and press **Along this face**.

## Parts with many steps {#first-look}

A change shows at once, also in a part with many steps. The exact part is worked out behind it, and the line under the name of the part is colored as long as that takes. You don't have to wait for it, just go on. **Print this** waits by itself.

## When something doesn't work {#trouble}

The tool says what is wrong, where, and what helps, for example "Radius 6 mm does not fit here. 4.8 mm is the largest." The step is not made then, and nothing changes.

Long steps show how far they are, and **Cancel** stops them.
