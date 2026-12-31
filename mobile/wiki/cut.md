---
title: Cut a part
short: Cut, pins, dovetail
about: Cut a model that is too large for your printer, join the halves with pins or a dovetail, and lay both halves flat on the plate.
---
Cutting helps in two cases: a part is larger than your printer, or it would need many supports in one piece.

## Cut it in two {#plane}

1. Choose the part and press **Cut** (key <kbd>C</kbd>).
2. Pull the arrow of the plane to the height you want, or type it under **Cut position**. The rings tilt the plane.
3. Choose what happens to the halves: **Keep** one or both, **Place on cut** to stand a half on its cut face, or **Flip** it.
4. Press **Perform cut**.

![The box of the tool Cut with the height of the cut and what becomes of the two halves](pictures/cut.webp "Both halves are kept, and the upper one is placed on its cut.")

**Cut by line** draws the plane across the picture: useful for a slanted cut.

**Cut to parts** keeps both halves together as one object. They stay in place, and each can have its own filament or settings.

## Pins that hold the halves together {#pins}

1. Press **Add connectors** before you cut.
2. Choose the type.
3. Press on the cut face wherever you want a pin. Two are enough to keep the halves from turning.
4. Press **Confirm connectors**, then **Perform cut**.

| Type | What it is |
|---|---|
| **Plug** | a pin on one half and a hole in the other |
| **Dowel** | a hole in both halves and a loose pin that is printed too |
| **Snap** | a pin that snaps in |

A dowel is good when both halves shall lie flat on their cut face, because nothing sticks out then.

The pins get a little play, so that they fit. If they are too tight on your printer, make **Size of holes** a little larger. The object "Clearance test" on the [shelf](useful-objects.md) shows how much play your printer needs.

## Dovetail {#dovetail}

Under **Mode** choose **Dovetail** instead of **Planar**. The halves slide into each other and hold without glue in two directions. Set **Depth**, **Width**, and the angles **Flap Angle** and **Groove Angle** with their gaps. With **Count** in the group **Multiple** there are several grooves side by side.

If the program says that the cut plane with groove is invalid, the groove doesn't fit into the part at this place: make it smaller or move the plane.

## After cutting {#after}

Press **Auto orient** and then arrange the plate. Glue the halves after printing, or push them together.
