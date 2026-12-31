---
title: Presets and own profiles
short: Presets
about: Printer, filament and process presets in OneSlicer: how they work together, how to save your own, take them to another device or go back.
---
A preset is a set of values with a name. There are three kinds, and one of each is always active:

| Kind | Holds | Example |
|---|---|---|
| Printer | plate, nozzle, limits, start and end code | Creality K1C 0.4 nozzle |
| Filament | temperatures, flow, fan | Generic PLA |
| Process | layers, walls, infill, speeds, supports | 0.20mm Standard |

They belong together. When you change the printer, the lists of filaments and processes show only what fits it.

## See what you changed {#changes}

A value that differs from the preset is marked, in Pro with a yellow edge. The arrow beside it puts the old value back.

When you switch to another preset with changes that are not saved, the program asks what to do with them: **Save**, **Transfer** them to the new preset, or **Discard** them.

## Save your own {#save}

1. Change what you want.
2. Press the disk beside the name of the preset.
3. Give it a name that says what it is for, such as "0.20 strong hooks".

Your own presets stand in the same list. They are based on the maker's preset and follow it: when an update changes a value you didn't touch, yours changes too.

The maker's presets can't be overwritten. So there is always a way back.

## Take presets to another device {#take-along}

- *Out:* **File**, **Export**, **Export Preset Bundle** saves your presets as a file.
- *In:* **File**, **Import**, **Import Configs** reads them. The files are those of OrcaSlicer, in both directions.
- *Inside a project:* a project saved as 3MF carries all its settings with it.

In the browser press **My presets**. Browsers may clear what a page keeps, so save important presets as a file.

## Too many settings changed? {#back}

Choose the maker's preset again and press **Discard**. Or use the arrow of the group. In Easy and Intermediate there is one button that puts everything back.
