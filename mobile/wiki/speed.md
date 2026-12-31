---
title: Speed
about: Why a higher number often doesn't print faster: maximum flow, acceleration and cooling, and which speeds change the look of a print.
---
The settings have many speeds, one for each kind of line. The number you type is only the highest speed that is allowed. Three things can hold it back.

## What limits the speed {#limits}

*The filament has to melt.* A nozzle can melt only so much in a second. The setting for it is **Most the nozzle melts** in Intermediate, [Max volumetric speed](settings.md#filament_max_volumetric_speed) in Pro, in cubic millimeters per second.

You can work it out: line width × layer height × speed. With 0.42 mm × 0.2 mm × 200 mm/s the nozzle has to melt about 17 mm³ in a second. If the filament allows only 12, the program slows the line down to 143 mm/s, whatever you typed.

*The head has to speed up.* On a wall of 20 mm the head reaches 200 mm/s only for a moment. The acceleration decides then, not the speed.

*The layer has to cool down.* When a layer takes only a few seconds, the next one would be printed on soft plastic. The program slows down for it: [Slow printing down for better layer cooling](settings.md#slow_down_for_layer_cooling) and [Layer time](settings.md#slow_down_layer_time). Print two copies at once, and each has more time to cool.

In the preview you see what is left of your numbers: choose **Speed** or **Flow** instead of **Line Type**.

## Which speed matters for what {#which}

| Setting in Intermediate | Slower gives | Faster gives |
|---|---|---|
| **Outer wall** | a smoother surface | ripples behind corners, matte and shiny bands |
| **Inner walls** | little | time, and nobody sees them |
| **Infill** | little | time |
| **First layer** | better hold on the plate | lines that come loose |
| **Moves without printing** | little | fewer strings; too fast can shift layers |

So leave the outer wall alone and give the infill and the inner walls the speed.

## Printing slower on purpose {#slower}

- *Overhangs:* [Slow down for overhangs](settings.md#enable_overhang_speed) is on in most presets. Leave it on.
- *Small towers and tips:* a second copy on the plate helps more than a lower speed.
- *TPU:* soft filament can't be pushed quickly. Its presets have a low maximum flow for this reason.

## Find the limits of your printer {#test}

Three of the [test prints](calibration-tests.md) belong to speed: **Max flowrate** finds what your nozzle melts, **Cornering** how fast it may take a corner, and **VFA** at which speeds the outer wall looks best.
