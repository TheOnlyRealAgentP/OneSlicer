---
title: The nine test prints
about: All nine calibration prints in OneSlicer: temperature, max flow, pressure advance, flow ratio, retraction, cornering, input shaping and VFA, how to read them.
---
How to start a test and in which order is on the page [Calibration](calibration.md). Here is what each one does, how to read it, and where its value goes.

## Temperature {#temperature}

*In the menu:* Temperature.

A tower whose floors are printed at different temperatures. Each floor is 10 mm high and has its temperature beside it. It begins with the hottest one at the bottom and gets 5 °C cooler with each floor.

| Material | From | To |
|---|---|---|
| PLA | 230 °C | 190 °C |
| PETG | 250 °C | 230 °C |
| ABS, ASA | 270 °C | 230 °C |
| PCTG | 280 °C | 240 °C |
| TPU | 240 °C | 210 °C |
| PA-CF, PET-CF | 320 °C | 280 °C |

*Read it:* Look for clean overhangs, few strings, and sharp letters. Then try to break the tower: floors that snap easily were too cold. Take the lowest temperature that is still firm, or 5 °C more.

*The value goes to:* [Nozzle temperature](settings.md#nozzle_temperature) of the filament. Give the first layer the same or 5 °C more.

> [!WARNING]
> The top values for PA-CF and PET-CF are more than many nozzles can take. Set the highest temperature to what your printer allows.

## Highest flow {#max-flow}

*In the menu:* Max flowrate.

A thin wall that is printed faster and faster. At some height the nozzle can't melt enough filament any more.

*Read it:* Look for the height where the wall gets dull, thin or full of holes. Measure it from the plate in millimeters. Then:

> flow = start + height × step

With the values that are filled in, 5 and 0.5: if the wall gets bad at 20 mm, the flow there was 5 + 20 × 0.5 = 15 mm³/s. The preview shows it, too: choose **Flow** and look at that height.

*The value goes to:* [Max volumetric speed](settings.md#filament_max_volumetric_speed) of the filament. Take 10 to 20 % less than what you found.

## Pressure advance {#pressure-advance}

*In the menu:* Pressure advance.

When the head brakes before a corner, the pressure in the nozzle would push out too much. Pressure advance takes it off in time. Three kinds of test find the value:

| Method | What you see | Read it |
|---|---|---|
| **PA Tower** | a tower with sharp corners. The value grows by one step with each millimeter of height | find the height with the best corners: value = start + height × step |
| **PA Line** | lines on the plate, each with another value, and numbers beside them | take the line that is equally wide everywhere |
| **PA Pattern** | a pattern of corners with numbers | take the one with sharp corners and no gap |

The lines take a minute, but need a perfect first layer. The tower takes longer and works on every plate.

Choose **DDE** for an extruder that sits on the head (direct drive) and **Bowden** when a tube leads to the head. The usual range is 0 to 0.1 for direct drive and 0 to 1 for a tube.

*The value goes to:* switch on [Enable pressure advance](settings.md#enable_pressure_advance) in the filament and type it into [Pressure advance](settings.md#pressure_advance).

If your printer measures it before each print, you don't need this test.

## Flow ratio {#flow-ratio}

*In the menu:* Flow ratio.

Small plates with different amounts of filament. On top you see and feel which one is right.

*Read it:* Stroke the tops with a finger. Too much makes ridges, too little leaves gaps between the lines. The best one is smooth and closed.

Each plate has a number. What you do with it depends on the kind of test:

| Test | New flow ratio |
|---|---|
| **YOLO (Recommended)** and **YOLO (Perfectionist)** | old value + number. Example: 0.98 and the plate "+0.01" give 0.99 |
| **Pass 1 (Coarse)** and **Pass 2 (Fine)** | old value × (100 + number) ÷ 100. Example: 0.98 and the plate "5" give 0.98 × 1.05 = 1.03 |

YOLO needs one print and is right for most people. With the two passes you enter the result of the first one, then print the second.

*The value goes to:* [Flow ratio](settings.md#filament_flow_ratio) of the filament. It is nearly always between 0.95 and 1.05. If you find something far away from that, look for another reason first: a wrong nozzle in the settings, or a worn one.

## Retraction {#retraction}

*In the menu:* Retraction.

Two towers with a gap between them. With every millimeter of height the filament is pulled back a little farther.

*Read it:* Find the lowest height from which on no threads hang between the towers. The first 0.4 mm don't count:

> length = start + whole millimeters above 0.4 × step

With 0 and 0.1: clean from 8.4 mm on means 0.8 mm.

*The value goes to:* [Length](settings.md#retraction_length) in the printer settings, under Extruder, or only for this filament under Setting Overrides. More than about 2 mm is only right with a tube to the head.

If there are strings at every height, the filament is damp or too hot.

## Cornering {#cornering}

*In the menu:* Cornering.

A tower that takes its corners faster with every layer. It finds how sharply the head may change its direction. Depending on the firmware this is called jerk or junction deviation; the program picks the right one.

*Read it:* Look for the height from which on ripples stand behind the corners, or the corners get round. The value grows evenly from the bottom to the top, so the height tells it: at half the height it is in the middle between start and end.

*The value goes to:* [Junction Deviation](settings-speed.md) or Jerk in the process settings under Speed. Stay below what you found.

## Input shaping, frequency {#input-shaping}

*In the menu:* Input Shaping, Input Shaping Frequency.

Fast changes of direction make the printer swing. You see it as ripples behind edges and letters. Klipper and new versions of Marlin and RepRapFirmware can work against it, when they know the frequency.

*Read it:* The frequency grows evenly from bottom to top. Find the height with the fewest ripples, once for the X side and once for the Y side.

> frequency = start + (end − start) × height ÷ whole height

*The value goes to:* the firmware of the printer, not to OneSlicer. In Klipper that is `shaper_freq_x` and `shaper_freq_y` under `[input_shaper]`.

A sensor on the head measures this better than any print. If your printer has one, use it. For Bambu Lab printers the test isn't offered; they measure it themselves.

## Input shaping, damping {#input-shaping-damping}

*In the menu:* Input Shaping, Input Shaping Damping/zeta factor.

The same tower, with the frequencies you just found. Now the damping changes with the height.

*Read it:* the height with the fewest ripples, as before.

*The value goes to:* the firmware, `damping_ratio_x` and `damping_ratio_y` in Klipper.

## Fine upright lines (VFA) {#vfa}

*In the menu:* VFA.

VFA are fine upright lines on smooth walls. They come from the motors and belts, and they depend on the speed. The tower is printed faster from floor to floor, from 40 to 200 mm/s in steps of 10.

*Read it:* Hold the tower against the light and turn it. Some floors show lines, others are smooth.

*The value goes to:* [Outer wall](settings.md#outer_wall_speed) speed of the process. Take a speed from a smooth floor, and stay away from the ones with lines.
