---
title: Calibration: when and in which order
short: When and in which order
about: Which test prints are worth it, in which order, how to start them in OneSlicer and where the values go: temperature, flow, pressure advance and more.
---
A test print finds one value for your printer and your filament. The presets of the makers are good, so most people need two or three of the tests, not all nine.

## Do I need this? {#need}

| Situation | Tests |
|---|---|
| New printer with its maker's filament | none at first. Print, and look |
| A filament without a preset of its own | temperature, then flow ratio |
| Strings | temperature, then retraction |
| Gaps or ridges on top | flow ratio |
| Bulging corners | pressure advance |
| You want to print faster | highest flow |
| Ripples behind corners | input shaping, if your printer doesn't measure it itself |

Before any test: clean the plate, dry the filament, and tighten what is loose. No test can find a good value on a printer that wobbles.

## The order {#order}

Each test builds on the one before. Go from top to bottom, and leave out what you don't need:

1. [Temperature](calibration-tests.md#temperature)
2. [Highest flow](calibration-tests.md#max-flow)
3. [Pressure advance](calibration-tests.md#pressure-advance)
4. [Flow ratio](calibration-tests.md#flow-ratio)
5. [Retraction](calibration-tests.md#retraction)
6. [Cornering](calibration-tests.md#cornering)
7. [Input shaping, frequency](calibration-tests.md#input-shaping)
8. [Input shaping, damping](calibration-tests.md#input-shaping-damping)
9. [Fine upright lines (VFA)](calibration-tests.md#vfa)

The first five belong to the filament. Do them again for every new kind of filament, not for every color. The other four belong to the printer. Do them once, and again when you change something on it.

## Start a test {#start}

1. Choose your printer and the filament you want to test. The test uses their settings.
2. Press **Calibration** in the title bar and choose the test. In the browser the tests are on the page **Models**, under **Calibration**.
3. The values that are filled in are a good start. Press **OK**, in the browser **Put the test on the plate**.
4. Slice and print it.

![The menu Calibration with all test prints](pictures/calibration.webp "All tests are in the menu Calibration.")

> [!NOTE]
> A test takes the place of what is on the plate, so save your project first. The program asks when something isn't saved.

## Enter the result {#enter}

1. Open a new project or go back to yours. In the browser press **Done, back to my settings**.
2. Open the settings of the filament with the pencil, or the process for cornering and VFA.
3. Type the value and save the filament under a name of its own, such as "Inland PLA+, my K1C".

A value that isn't saved is lost with the next change of the preset.

## Printers that calibrate themselves {#automatic}

Newer printers measure some things on their own: Bambu Lab printers their input shaping, and depending on the model the flow; the K1 and K2 from Creality their input shaping. Use the printer's own way for that. A test here is then only a check.

> [!IMPORTANT]
> The test prints are those of OrcaSlicer, made by its engine. In OneSlicer they were sliced and looked at, but not printed yet.
