---
title: Measure, combine, simplify
short: Measure, combine, repair
about: Measure distances and angles on a model, join or subtract parts, place parts against each other, repair broken meshes and reduce triangles.
---

These tools help with models from other people: how large is this hole, does it fit, and what to do with a broken file.

## Measure {#measure}

1. Press **Measure** (key <kbd>U</kbd>).
2. Press a corner, an edge, a circle or a face. The box shows its size: a length, or the diameter of a circle.
3. Press a second one. Now you see the distance and the angle between both.

The button **Select point**, or <kbd>Shift</kbd> while you click, takes a point instead of a face.

A measured length can also set the size of the part: change the number, and the program offers **Scale all**. This helps when you know that one side has to be exactly 40 mm.

## Place parts against each other {#assemble}

**Assemble** (key <kbd>Y</kbd>) moves one part to another. Choose **Face and face assembly** and press a face on each part. **Parallel** lays them against each other, **Center coincidence** also puts their middles together. **Point and point assembly** does the same with points or circles and a distance.

Only parts of one object can float above the plate. So combine the parts first: choose them and take **Assemble** in the menu.

## Combine two parts {#boolean}

**Mesh boolean** (key <kbd>B</kbd>) makes one shape from two parts of an object:

| Choice | Result |
|---|---|
| **Union** | both together, without walls inside |
| **Difference** | the first one, without the space of the second |
| **Intersection** | only what both share |

The two parts have to be in one object. If they are two objects, choose both and take **Assemble** in the menu first.

**Delete input** removes the two parts and leaves only the result.

It works well with closed, clean models. When it fails, repair both first.

## Fewer triangles {#simplify}

Scanned models and figures can have millions of triangles. That makes everything slow, and the nozzle can't print such detail anyway.

**Simplify Model** in the menu of a part has a **Detail level** and a **Decimate ratio**. The picture shows the result before you press **Apply**. Turn on **Show wireframe** to see the triangles.

> [!NOTE]
> Simplifying takes supports and colors you painted off the part. Simplify first, then paint.

## Repair a broken model {#repair}

A good model is closed, like a balloon. Holes, double walls and turned faces lead to missing layers or to walls where none should be. The program marks such models with a warning in the list of parts.

- **Fix Model** in the menu of the part closes holes and turns faces around.
- Opening the model with **Edit it first** also repairs it: the [design tool](design-models.md) closes gaps and joins shells that overlap.
- If a face is missing on purpose, for example in a sheet without thickness, no repair can help. The model needs a wall.
