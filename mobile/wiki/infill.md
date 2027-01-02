---
title: Infill
about: How much infill a print needs and which pattern to take, with time and weight calculated for each pattern and amount.
---
Infill is the grid inside a part. It holds up the top and keeps the walls apart. Most parts need far less than people think.

## How much? {#amount}

**Amount of infill** in Intermediate, [Sparse infill density](settings.md#sparse_infill_density) in Pro.

| Amount | For |
|---|---|
| 0 % | open vessels, test pieces without a top |
| 10 % | models to look at |
| 15 % | nearly everything |
| 25 to 40 % | parts that carry something |
| more than 50 % | rarely worth it: walls help more |
| 100 % | small solid parts, washers |

Calculated for a bracket of 75 × 50 × 14 mm on a Creality K1C with 2 walls:

| Amount | Time | Filament |
|---|---|---|
| 0 % | 25 min | 9.9 g |
| 10 % | 28 min | 13.0 g |
| 15 % | 30 min | 14.5 g |
| 30 % | 34 min | 18.6 g |
| 50 % | 39 min | 24.1 g |
| 100 % | 53 min | 38.2 g |

## Which pattern? {#pattern}

The same bracket with 15 %:

| Pattern | Time | Filament | Good for |
|---|---|---|---|
| Grid | 30 min | 14.5 g | quick and simple. Its lines cross in each layer, so the nozzle can brush over them |
| Cubic | 29 min | 14.4 g | equally strong in all directions |
| Gyroid | 33 min | 14.2 g | equally strong in all directions, lines never cross in a layer |
| Cross Hatch | 31 min | 14.4 g | like gyroid, printed a little faster |
| Honeycomb | 35 min | 15.7 g | strong from above, slow |
| Lightning | 28 min | 11.8 g | only holds up the top. Saves the most, adds no strength |
| Concentric | 31 min | 14.6 g | follows the outline: bendable parts |
| Adaptive Cubic | 28 min | 13.4 g | dense near the walls, open in the middle. Best for large parts |

One layer of each pattern with 15 %, seen from above, as the program lays it. Where a second set of lines is paler, it belongs to the layer below:

{{patterns}}

**Zig Zag** and **Cross Zag** lay their lines like **Rectilinear** and join them in another way. **Locked Zag** fills the edge near the walls and the inside each for itself.

In doubt take **Gyroid** or **Cubic**. For figures and decoration **Lightning** saves filament.

## Lighter inside {#lighter}

The walls carry the load, and the top rests on the infill. In the middle of a large part less will do.

**Lighter inside** in Intermediate, [the same](settings.md#graded_infill) in Pro, works with Grid, Triangles, Cubic, Rectilinear and Aligned Rectilinear:

- **Dense near walls and top**: the amount of infill you chose is used near both. Further in every second line ends, and further in again every second of the rest.
- **Dense only under the top**: light everywhere, until the top comes near. For decoration and boxes.

A line never ends in the air: it goes on until it meets one that stays. A boat 180 mm long with a grid of 25 % needs 177 g instead of 200 g with it. In Pro you set from which depth the infill is lightest (8 mm) and how light it may get (5 %). The density is only ever halved, so 15 % becomes 7.5 %, and 40 % goes over 20 % and 10 % to 5 %.

For Gyroid the engine has its own [Adaptive density](settings.md#adaptive_infill_mode), and **Adaptive Cubic** is a pattern of its own. Small parts gain nothing: up to about 20 mm everything is near a wall.

## Only where it is needed {#where}

- [A modifier](own-settings.md#modifier) gives one area more infill, for example around a screw hole.
- [Infill combination](settings.md#infill_combination) prints the infill of several layers at once. The walls stay fine.
- The [design tool](design-tools.md#hollow) can hollow out a part. For large parts that saves a lot; for small ones it doesn't, because the new inner walls need filament as well. The program tells you which one it is.

## The top sags into the infill {#sagging}

Give one or two more **Layers on top**, or a little more infill. The first layer above the infill is printed as small bridges, and those need something to rest on.
