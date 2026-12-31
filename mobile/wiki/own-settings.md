---
title: One part, own settings
short: Own settings for a part
about: Give one part, one area or one range of heights settings of its own in OneSlicer: more walls here, denser infill there, a hole without changing the model.
---
Not everything on a plate has to be printed the same way. A hook needs more walls than the sign beside it, and only the screw hole of a bracket needs dense infill.

## A whole part {#part}

In **Intermediate** or **Pro**:

1. Press **Objects** beside **Global**. You see the list of parts.
2. Choose a part.
3. Change a setting. It now counts for this part only, and the list shows that the part has settings of its own.

Everything you don't change follows the settings of the plate. **Copy Process Settings** and **Paste Process Settings** in the menu of a part take its settings to another one. **Edit in Parameter Table** shows all parts in one table.

## Only an area {#modifier}

A modifier is a shape that is not printed. Where it overlaps with the part, its settings count.

1. Open the menu of the part (right button or long press).
2. Choose **Add Modifier** and a shape.
3. Move and scale it to the place that needs something else.
4. In the list of parts, choose the modifier and change its settings, for example **Wall loops** or **Sparse infill density**.

This is the way to make a screw hole strong without filling the whole part.

## Only some heights {#height}

**Height Range Modifier** in the menu of a part gives a range of heights its own settings, for example a finer layer height for the letters on top.

To have thin layers only where the shape needs them, there is a [tool that does it by itself](layer-heights.md).

## Cut something away or keep supports off {#types}

A second body can also be something else than a part. **Change Type** in its menu offers:

| Type | What it does |
|---|---|
| Part | is printed |
| Negative Part | takes its shape out of the part |
| Modifier | changes settings where it overlaps |
| Support Blocker | no supports here |
| Support Enforcer | supports here |

For supports, [painting](painting.md#supports) is usually quicker.
