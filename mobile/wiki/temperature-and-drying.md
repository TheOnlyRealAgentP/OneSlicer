---
title: Temperature and drying
about: Nozzle and plate temperatures of common materials as OneSlicer sets them, how to tell damp filament, and drying temperatures with their source.
---
Two things decide about most filament problems: is it hot enough, and is it dry?

## Usual temperatures {#temperatures}

These are the values of the plain presets in the program. The label on your spool counts more.

| Material | Nozzle | Range | Plate | Fan |
|---|---|---|---|---|
| PLA | 220 °C | 190 to 240 °C | 55 °C | full |
| PETG | 255 °C | 220 to 260 °C | 80 °C | some |
| ABS, ASA | 260 °C | 240 to 280 °C | 100 °C | little |
| TPU | 240 °C | 200 to 250 °C | 35 °C | full |
| PC | 280 °C | 260 to 290 °C | 110 °C | little |
| PA (nylon) | 280 °C | 260 to 300 °C | 100 °C | little |

The plate values are for PEI plates. Some materials can't be printed on every kind of plate.

### Too hot or too cold? {#signs}

| Too cold | Too hot |
|---|---|
| layers can be pulled apart | strings and small drops |
| matte surface, gaps in fast lines | overhangs droop, edges look melted |
| the feeder clicks | shiny spots, fine details run together |

Change in steps of 5 °C. The [temperature tower](calibration-tests.md#temperature) shows it all in one print.

> [!WARNING]
> Look up what your nozzle can take before you go above 240 °C. In many older printers a PTFE tube reaches down into the hot part. It breaks down when it gets too hot; [the guide for FIRST robotics teams](https://ftc-docs.firstinspires.org/manufacturing/3d_printing/filament_choice/advanced_filaments/advanced_filaments.html) says not to print at 250 °C or more with such a nozzle. ABS, ASA and nylon also need fresh air in the room.

### More fan where it is steep {#fan-steps}

A wall that leans out a little needs little extra air, one that nearly hangs in the air needs a lot. With **Fan by steepness of the overhang** the fan gets faster in four steps. You find it in Pro, in the material's settings under Cooling, below the fan speed for overhangs. Each step has its own speed; the steps say how much of the line has nothing below it. Bridges keep the fan speed for overhangs and bridges. The steps are used on layers where that speed is higher than the normal fan speed, and the fan never gets slower than the normal speed.

This helps with PETG, ABS and ASA, which should get little air on normal walls. With PLA the fan is at full speed most of the time anyway.

## Is it damp? {#damp}

Filament takes up water from the air, nylon and TPU quickly, PLA more slowly. In the nozzle the water turns to steam. You notice it by

- fine strings everywhere, although the settings were good before,
- crackling and popping at the nozzle,
- a rough or foamy surface,
- PLA that breaks when you bend it.

No setting helps against this. The filament has to be dried.

## Dry it {#dry}

| Material | Temperature | Time |
|---|---|---|
| PLA | 45 °C | 6 hours |
| PETG | 55 °C | 6 hours |
| TPU | 60 °C | 4 to 6 hours |
| ASA | 80 °C | 4 hours |
| PC blend | 85 °C | 5 hours |

These numbers are from [Prusa's page on drying filament](https://help.prusa3d.com/article/drying-filament_332086), for Prusa's own materials. Other makers give other numbers; theirs count for their filament.

A filament dryer is made for this. A kitchen oven is risky: many can't be set low enough, and their temperature goes up and down. PLA gets soft and sticks together on the spool. Always check with a second thermometer.

Afterwards keep the spool in a closed box or bag with drying agent.
