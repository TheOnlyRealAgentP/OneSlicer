---
title: Supports
about: When a print needs supports, which kind to choose, how to get them off cleanly, and four ways to print without any.
---
A printer can't print into the air. Supports are thin helpers under what hangs. You break them off after the print.

## Do I need them? {#need}

- *A slope:* most printers manage 45 degrees without help. Flatter than that, the underside droops.
- *A bridge*, held at both ends: a few centimeters work without supports.
- *Anything that begins in the air*, like the hand of a figure: always needs them.

The program looks at your part. In Easy a [box above the choices](easy.md#fits) says whether something hangs, from which height, and whether the part could lie so that nothing does. In the preview, look for lines with nothing below them.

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

## How supports come off {#come-off}

When supports are on, Easy and Intermediate ask **How supports come off**. Each way is a list of settings, worked out from your preset, the layer height, the material and the shape. You find them under **What changes**, and **Balanced** puts them back.

| Way | What it does |
|---|---|
| **Easy to remove** | slim trees with [thin tips](#tips), a wider gap, more room beside the walls. The underside gets a little rougher |
| **Balanced** | what the preset says |
| **Smooth underside** | three closed layers close under the part. They hold on more |
| **From the other filament** | the layers that touch the part are made of [a second filament](#second), without a gap |

Under a large flat area, thin tips would let it sag. From 600 mm² on, **Easy to remove** takes straight supports with an open top instead.

**From the other filament** is only there when a second filament is loaded that doesn't weld to the first, for example PETG beside PLA. Every layer with both needs a change of filament, which costs time and material.

Slim trees touch the part in the fewest places: 90 instead of 340 for a plate of 40 × 40 mm, counted in our print files. The width of the gap and the 600 mm² are our own guess.

## Only where you want them {#own}

- [Paint them](painting.md#supports): enforce here, block there.
- A [support blocker](own-settings.md#types) is a shape in which no supports are made.
- [Ignore small overhangs](settings.md#support_remove_small_overhang) leaves out what will most likely print without.

## Thin tips {#tips}

Tree supports normally end in a wide top with a closed layer. With **Thin tips** they end in a slim cone instead, like the supports of resin printers. They break off easily and leave only dots. In return the underside gets less even, because less holds it. Use them for figures and curved undersides, and keep the wide tops for flat ones.

In Pro you also set how thick the cone is where it touches the part (0.8 mm at first, never less than one line of the supports) and over which height it grows to the full branch (3 mm). For thin branches as well, lower the branch diameter there. The cones end below the part with the usual gap; they never reach into it.

## Two kinds in one part {#mixed}

A flat area is held best by normal supports, a figure beside it by trees. Give the area a modifier: a shape that encloses it, see [settings for one place](own-settings.md). In the settings of that modifier, under Support, choose **Kind of support here**: normal or tree. Supports have to be on for the part itself, and everything outside of the modifier keeps the kind of the part.

A part with both kinds gets hybrid trees, even where organic, slim or strong ones were chosen before.

## With a second filament {#second}

With two filaments, the lid of the support can be made of another material. PLA and PETG don't weld to each other, so one is a good separating layer for the other. Choose the filament in Pro under Support: [Support/raft interface](settings.md#support_interface_filament). The gap can then be 0, and the underside gets nearly as smooth as the top.

PVA and BVOH dissolve in water. Use them for places you can't reach with a tool.

## Four ways to print without supports {#without}

1. *Turn the part.* Often one side has nothing that hangs.
2. *[Cut it](cut.md)* and lay both halves on their flat side.
3. *Change the shape.* A slope of 45 degrees under a shelf holds it up. The [design tool](design-tools.md) adds one with a wedge.
4. *Let it be.* Holes up to about 8 mm across in an upright wall usually print well enough.

### Arcs in the air (a trial) {#arcs}

> A trial. The paths were checked by computer, but nobody has printed them with OneSlicer yet. Try it on a small part first and stay beside the printer.

A flat underside that hangs in the air at one side can't be bridged: straight lines would have nothing to end on. With **Arc overhangs (trial)** the area is filled with arcs that grow out of the edge. Each arc lies against the one before, so every line has something to hold on to. The walls of that layer are printed after the arcs.

You find it in Pro under Quality, in the group for overhangs. It is off at first. Next to it are the speed of the arcs (5 mm/s) and the largest radius (25 mm). What to expect:

- It is slow: a shelf of 20 × 30 mm takes several minutes for that one layer.
- It needs strong cooling. PLA is the best choice.
- The underside gets rough, and large areas curl up at the edge.
- Places between two firm sides are still bridged with straight lines, and with supports on it does nothing.

The idea comes from the open [arc-overhang](https://github.com/stmcculloch/arc-overhang) scripts by stmcculloch on GitHub. The code here is our own.

## Taking them off {#remove}

Do it while the part is still slightly warm, and pull slowly with flat pliers. Wear glasses: thin pieces fly. A knife and a little sandpaper do the rest.
