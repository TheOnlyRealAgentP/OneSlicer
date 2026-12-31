---
title: Paint on a part
short: Paint supports, seam, colors
about: Paint where supports go, where the seam runs, which color a face has, and where the surface gets a rough skin, right on the model.
---
Some things are easier to show than to describe. Choose a part, take one of the five painting tools, and paint on it. Beside the part, dragging still turns the view.

| Tool | Key | What you paint |
|---|---|---|
| **Support painting** | <kbd>L</kbd> | where supports have to be, and where not |
| **Seam painting** | <kbd>P</kbd> | where the seam goes |
| **Color painting** | <kbd>N</kbd> | which filament a face is printed with |
| **Fuzzy skin painting** | <kbd>H</kbd> | where the surface gets rough |
| **Ironing painting** | | which upper surfaces are [ironed](settings.md#ironing_type), and which never |

![The box of Support painting: enforce, block and erase, the kinds of brush, the size of the brush and a mark for overhangs](pictures/paint.webp "All tools work alike.")

## The brushes {#brushes}

Under **Tool type** you choose how a touch paints. With a keyboard:

| Brush | Key | Good for |
|---|---|---|
| Circle | <kbd>C</kbd> | painting by hand |
| Sphere | <kbd>S</kbd> | everything within a ball, around corners too |
| Triangle | <kbd>T</kbd> | single triangles of the model |
| Fill | <kbd>F</kbd> | a whole face; **Smart fill angle** says at which edge it ends |
| Height Range | <kbd>H</kbd> | a band around the part |
| Gap Fill | <kbd>G</kbd> | small spots that were left out |

**Color painting** has all six. The other tools have those that make sense there.

**Brush size** changes the brush, <kbd>Ctrl</kbd> with the mouse wheel too. **Erase** takes paint away, **Erase all** takes all of it.

## Ironing {#ironing}

[Ironing](settings.md#ironing_type) lets the hot nozzle go over a finished surface once more, which makes it smooth. It takes long, so it pays to choose where.

- **Iron here** irons a face even when ironing is off in the settings. Only surfaces that look up can be ironed.
- **Not here** keeps a face as it is, for example one with fine letters.
- Without painting: [Smallest area](settings.md#ironing_min_area) leaves small surfaces alone, where the nozzle would stay too long in one place. For parts that are ironed on all solid layers, [Only every ... layers](settings.md#ironing_every_layers) saves time.

## Supports {#supports}

1. Press **Support painting**.
2. Paint with **Enforce supports** where something must be held, or with **Block supports** where a mark would show.
3. **Highlight overhangs** colors what is flatter than an angle. With **On highlighted overhangs only** the brush skips everything else.
4. Press **Done** and check that supports are on in the settings.

To get supports only where you painted, choose **Tree (manual)** or **Normal (manual)** in Pro under Support, [Type](settings.md#support_type).

## Seam {#seam}

Every layer starts and ends somewhere and leaves a small mark. Together the marks make a line, the seam. Paint **Enforce seam** along an edge or at the back, and it goes there. **Block seam** keeps it away from a place.

## Colors {#colors}

You need at least two filaments in the list. Choose one under **Filaments** and paint. The colors also go into the first few lines behind the surface, so that they don't shine through.

Every change of color costs time and filament, once for each layer that has both colors. The page on [less waste](less-waste.md) says how much, and how to keep it low.

## Rough skin {#fuzzy}

Fuzzy skin makes the head tremble on the outer wall. It hides layer lines and gives grip. Paint it on a handle, and leave the faces smooth that have to fit something. To have it all around, use **Rough skin** in Intermediate, under Special.

## What happens to the paint later {#later}

The paint stays with the surface when you move, turn or scale the part. Cutting or simplifying the part takes it away, so paint last. **Preferences** has an experimental switch that tries to keep it.
