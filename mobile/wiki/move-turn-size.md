---
title: Move, turn, change the size
about: Move, rotate and scale parts in OneSlicer, lay them on a face, make copies, switch between millimeters and inches, and fix models that are far too small.
---
Choose a part first. Then take a tool from the row over the plate, or press its key.

## Move {#move}

**Move** (key <kbd>M</kbd>) shows three arrows. Pull one of them, or type the place. **Drop** puts a part that floats down onto the plate.

You can also pull a part over the plate without any tool. The arrow keys move it by 10 mm, with <kbd>Shift</kbd> by 1 mm.

## Turn {#turn}

**Rotate** (key <kbd>R</kbd>) shows three rings. Pull a ring, or type the angle. **Relative** turns the part from where it is, **Absolute** counts from how it was in the file. The keys <kbd>PgUp</kbd> and <kbd>PgDn</kbd> turn by 45 degrees.

## Lay it on a face {#lay}

**Lay on face** (key <kbd>F</kbd>) marks the flat faces of the part. Press the one that shall lie on the plate.

This is the most useful tool for good prints:

- A large flat face on the plate holds better.
- Less hangs in the air, so you need fewer supports.
- A part breaks most easily between its layers. Lay it so that the load runs along the layers and not across them. The [guided example "Strong or fast"](guided-examples.md) shows it with a wall hook.

## Change the size {#size}

**Scale** (key <kbd>S</kbd>) takes percent or a length. **Uniform scale** keeps the proportions; switch it off to stretch only one direction.

![The box of the tool Scale with percent and size for X, Y and Z](pictures/scale.webp "Type a percentage above or a length below.")

> [!TIP]
> Don't scale a part that has to fit a screw or another part. A hole scaled to 102 % is not a hole that is 0.2 mm wider. Use **Size of holes** in Intermediate, or change the hole itself in the [design tool](design-models.md).

## The model is far too small or too large {#units}

STL files don't say whether their numbers are millimeters or inches. A part drawn in inches comes in 25.4 times too small. When a model is that small, the program asks whether it shall be made larger. You can also do it yourself: **Convert from Inches** in the menu of the part, **From inches** in the design tool.

## Copies {#copies}

**Add instance** (key <kbd>+</kbd>) puts one more copy on the plate, **Remove instance** takes one away. Copies share all settings: change one, and all follow.

The menu of a part has **Set number of instances** and **Fill bed with instances**. **Clone** makes a copy of its own that can be changed alone.

## Mirror and split {#mirror}

In the menu of a part (right button or long press):

- **Mirror** along one of the three directions. Good for a left and a right half.
- **Split** takes a file with several bodies apart. **To Objects** makes objects that can be moved alone. **To Parts** keeps them together, so that each can get its own filament.

## mm or inches {#inches}

The switch **mm** and **in** is in the title bar, on a phone in the menu. It changes how sizes are shown and typed. The part itself stays the same.

Layer heights, line widths and nozzles stay in millimeters, because printers and presets use them. A new installation begins with the unit of your country.

You can type `1.5`, `1 1/2` or `38 mm` into a field that shows inches.
