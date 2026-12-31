---
title: Hold on the plate
short: First layer, brim, raft
about: Make the first layer stick: clean plate, plate temperature, brim, brim ears, skirt and raft, and what to do when corners lift or a part won't come off.
---
Most failed prints fail in the first layer. A clean plate and the right temperature solve nearly all of it. The settings on this page are for the rest.

## Before you change any setting {#before}

1. *Clean the plate.* Wash it with warm water and dish soap, and don't touch the middle with your fingers afterwards.
2. *Choose the right plate* under **Plate Type**. It decides about the temperature.
3. *Level the plate* or let the printer do it.
4. *Put the largest flat face down* with [Lay on face](move-turn-size.md#lay).

## Brim {#brim}

A brim is a flat edge around the first layer, one line high. It holds tall, thin parts and corners that want to lift. You cut or break it off afterwards.

| In Intermediate | What it does |
|---|---|
| **Where needed** | the program decides from the shape. The default |
| **Around the outside** | always a brim, only outside |
| **Outside and inside** | also around holes |
| **Off** | never |

**Width of the brim**: 5 mm are enough for most parts, 8 to 10 mm for tall, thin ones. In Easy the choice is called **Hold on the plate**.

If the brim is hard to remove, set a small [Brim-object gap](settings.md#brim_object_gap) in Pro: 0.1 mm.

## Brim ears {#ears}

Often only the corners lift. Then a round ear on each corner is enough, and there is much less to cut off.

1. Choose the part and press **Brim ears** (key <kbd>E</kbd>).
2. Press **Auto-generate**: the program puts an ear on each sharp corner. Or press on the part where you want one.
3. **Brim ear radius** sets the size. The right mouse button, or **Remove**, takes one away.
4. Press **Done**.

The box warns you as long as the brim type of the part is another one. Press the line **Set the brim type of this object to "painted"** there. Without that the ears are not printed.

![The box of the tool Brim ears with the radius and the button Auto-generate](pictures/ears.webp "Ears only where corners lift.")

## Skirt {#skirt}

A skirt is a line around everything that doesn't touch the parts. It gets the filament flowing before the first real line. If it doesn't stick, stop the print at once and clean the plate.

## Raft {#raft}

A raft is a base of several layers under the part. It helps on plates that are not flat or hold badly. It costs time and filament and leaves a rough underside. Try a brim first.

## When corners lift {#warping}

Plastic shrinks when it cools, and long parts pull at their corners. In this order:

1. Clean the plate.
2. Give a brim, or ears on the corners.
3. Plate 5 °C warmer.
4. Keep cold air away: close the door and the window. PLA is the exception; it likes a cool room.
5. For ABS and ASA: a closed printer, little fan, and a warm chamber if there is one. A [Draft shield](settings.md#draft_shield) in Pro is a wall around the part for printers without a housing.

## When the part won't come off {#stuck}

- Let the plate cool down completely. Most parts come loose by themselves.
- Take off the steel sheet and bend it a little.
- PETG can stick to smooth PEI so well that it damages the sheet. Use a textured plate, or put a thin layer of glue stick between them ([Prusa on PETG](https://help.prusa3d.com/article/petg_2059)).
