---
title: Filaments and brands
short: Filaments
about: Find your filament brand in OneSlicer, Inland and Insignia too, make a preset of your own for a new filament, and know which values to take from the spool.
---
A filament preset holds the temperatures, the flow and the fan for one filament. The right one saves most of the trouble.

## Find yours {#find}

1. Press the name of the filament in the column at the left.
2. The list begins with what fits your printer. Type a few letters to search, for example `inland` or `petg`.
3. **More brands** shows brands that are not switched on yet. Choosing one switches it on.

There are more than 7,300 filament presets, among them those of Bambu Lab, Creality, Anycubic, Elegoo, eSUN, Hatchbox, Overture, Polymaker, Prusa, SUNLU, Inland and Insignia.

### Inland {#inland}

The filaments of Inland, the brand of Micro Center, have presets of their own: PLA, PLA+, PLA Basic, Matte, Silk, Glow and High Speed, PLA-CF, PETG and PETG+, ABS, ASA, TPU, PC and nylon.

### Insignia {#insignia}

The filaments of Insignia, the brand of Best Buy, have presets of their own: PLA, PLA+, PLA Matte, PLA Silk, PETG, ABS and TPU. The temperatures come from Best Buy's product pages; the plate temperature for PETG comes from [3dfilamentprofiles.com](https://3dfilamentprofiles.com/). Flow and cooling are general values for each material, and nobody has printed with these presets yet. If the label on your box says something else, the label is right.

### My brand isn't there {#not-there}

Take the plain preset of the same material:

| On the spool | Preset |
|---|---|
| PLA, PLA+, matte PLA | **Generic PLA** |
| High speed PLA | Generic PLA High Speed |
| Silk PLA | Generic PLA Silk |
| PETG | Generic PETG |
| ABS, ASA | Generic ABS, Generic ASA |
| TPU 95A | Generic TPU |

Then look at the label. If it gives another range of temperatures, set the nozzle to the middle of it.

## Make one of your own {#own}

1. Choose the preset that comes closest.
2. Press the pencil beside it.
3. Change what the label says: nozzle and plate temperature. Under Basic information you can also enter brand, density and price.
4. Save it under a name of its own.
5. Print the [test prints](calibration.md), at least for temperature and flow, and enter the results.

What each value means is in the [filament settings](settings-filament.md).

## The values that matter most {#values}

| Value | Where it comes from |
|---|---|
| [Nozzle temperature](settings.md#nozzle_temperature) | the label, then the temperature tower |
| Plate temperature | the label; each plate type has its own |
| [Flow ratio](settings.md#filament_flow_ratio) | the flow test. Usually between 0.95 and 1.05 |
| [Max volumetric speed](settings.md#filament_max_volumetric_speed) | the test for the highest flow |
| [Pressure advance](settings.md#pressure_advance) | its test. Many new printers measure it themselves |
| [Price](settings.md#filament_cost) | your receipt. For [what a print costs](cost.md) |

## Speeds and walls of its own {#speeds}

A material can bring its own speeds, accelerations and number of walls. Soft TPU then prints slowly and with more walls, and PLA on the same plate keeps the full speed. In Pro these values are among the material's settings, under **Setting Overrides**: tick one and type the value. As long as it is not ticked, the value of the print settings is shown and used. In Intermediate you find the two that people change most, *Walls of this material* and *Outer wall of this material*.

What counts when several places say something:

1. a value you gave to a single object, part or height range,
2. the material's own value,
3. the print settings.

The limit for the melted material (*Most the nozzle melts*) still holds above all of them. Percentages follow along: small outlines at 50% are half of the material's own outer wall speed. The number of walls comes from the material of the outer wall. Areas you painted with another color keep the number of the part they are on, and a spiral vase always has one wall. A calibration print ignores these values, because it tries out its own.

A print setting that a material replaces says so in its explanation. If you change the number of walls and nothing happens, look there first.

## Colors {#colors}

The color of a filament in the project is only for the picture and for finding the right slot. It doesn't change the print. But a dark and a light color of the same brand can behave a little differently, so test again if a new color looks worse.

Two filaments can also be mixed: **Add Mixed Filament** prints thin layers of both in turn, which looks like [a new color](several-filaments.md#mixed) from a distance. It is for printers that change filaments by themselves.
