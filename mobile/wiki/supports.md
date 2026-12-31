---
title: Supports
about: When a print needs supports, which kind to choose, how to get them off cleanly, and four ways to print without any.
---
A printer can't print into the air. Supports are thin helpers under what hangs. You break them off after the print.

## Do I need them? {#need}

- *A slope:* most printers manage 45 degrees without help. Flatter than that, the underside droops.
- *A bridge*, held at both ends: a few centimeters work without supports.
- *Anything that begins in the air*, like the hand of a figure: always needs them.

The program looks at your part. In Easy it says under **Supports where needed** whether something hangs, and from which height. In the preview, look for lines with nothing below them.

## Which kind? {#kind}

![The same wall shelf with a board that hangs in the air, once with straight supports and once with a tree](pictures/supports.webp "Normal supports and tree supports under the same board.")

| Kind | Good for | Not so good for |
|---|---|---|
| Tree | figures, round shapes; touches the part in few places | wide flat undersides |
| Normal | wide flat undersides | figures: leaves more marks |

Calculated for the small wall shelf of the guided example, on a Creality K1C:

| | Time | Filament |
|---|---|---|
| No supports | 39 min | 5.8 g |
| Normal | 42 min | 10.1 g |
| Tree | 48 min | 9.0 g |

## Settings that matter {#settings}

| In Intermediate | In Pro | What it does |
|---|---|---|
| **From which angle** | [Threshold angle](settings.md#support_threshold_angle) | flatter than this gets supports. A smaller number gives fewer |
| **Gap to the part** | [Top Z distance](settings.md#support_top_z_distance) | larger comes off more easily, smaller leaves a cleaner underside |
| **Dense layers under the part** | [Top interface layers](settings.md#support_interface_top_layers) | a closed lid on the support makes the underside smoother |
| **Only from the plate** | [On build plate only](settings.md#support_on_build_plate_only) | no supports that stand on the part and leave marks there |

If the supports can't be removed, make the gap one step larger, for example 0.25 instead of 0.2 mm. If the underside is ugly, make it smaller, or use three dense layers.

A gap that is a multiple of the layer height is a good choice.

## Only where you want them {#own}

- [Paint them](painting.md#supports): enforce here, block there.
- A [support blocker](own-settings.md#types) is a shape in which no supports are made.
- [Ignore small overhangs](settings.md#support_remove_small_overhang) leaves out what will most likely print without.

## With a second filament {#second}

With two filaments, the lid of the support can be made of another material. PLA and PETG don't weld to each other, so one is a good separating layer for the other. Choose the filament in Pro under Support: [Support/raft interface](settings.md#support_interface_filament). The gap can then be 0, and the underside gets nearly as smooth as the top.

PVA and BVOH dissolve in water. Use them for places you can't reach with a tool.

## Four ways to print without supports {#without}

1. *Turn the part.* Often one side has nothing that hangs.
2. *[Cut it](cut.md)* and lay both halves on their flat side.
3. *Change the shape.* A slope of 45 degrees under a shelf holds it up. The [design tool](design-tools.md) adds one with a wedge.
4. *Let it be.* Holes up to about 8 mm across in an upright wall usually print well enough.

## Taking them off {#remove}

Do it while the part is still slightly warm, and pull slowly with flat pliers. Wear glasses: thin pieces fly. A knife and a little sandpaper do the rest.
