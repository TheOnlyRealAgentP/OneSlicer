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
- *In:* **File**, **Import**, **Import Configs** reads them. The files are those of OrcaSlicer, in both directions. A printer with everything that belongs to it (.orca_printer) becomes presets of your own, which you can change and delete. If the file is for another printer, the program says which one, and one press takes that printer.
- *Inside a project:* a project saved as 3MF carries all its settings with it.

> [!NOTE]
> Files that you opened with a version before 0.14.0 on Android or Linux stand under **Bundle presets**. They keep working but can't be changed. A change is saved as a preset of your own, or you open the file again.

In the browser press **My presets**. Browsers may clear what a page keeps, so save important presets as a file.

### Several presets in one file {#several}

| Browser | Android and Linux | What is in it |
|---|---|---|
| **A printer with everything** | **Printer config bundle(.orca_printer)** | a printer with your materials and print presets for it, and the picture of its plate |
| **A material with everything** | **Filament bundle(.orca_filament)** | your presets of one material, for all printers |
| **Printers**, **Materials**, **Print presets** | the kinds that end in `.zip` | all presets of one kind, or some of them |

In the browser they are under **My presets**, **Several in one file**. Network addresses, keys and passwords of a printer are left out, so you can give the file to somebody else.

When you open such a file, its presets become your own. If it is for a printer you have not chosen, the program names that printer and a button takes it.

## Settings from a print file {#print-file}

A finished print file says how it was sliced. When a print turned out well, or a friend sends you theirs, you can make presets out of it.

1. *In the program:* open **File**, **Import**, **Settings from a print file**. *In the browser:* **My presets**, **Settings from a print file**.
2. Choose the file. You see which program made it and for which printer.
3. Tick what you want: the print settings, the filament settings, or both. **What changes** lists every value, now and then.
4. Give it a name and press **Save as my presets**.

| File from | What it holds |
|---|---|
| OrcaSlicer, Bambu Studio, OneSlicer (`.gcode`, `.gcode.3mf`, project `.3mf`) | nearly everything |
| PrusaSlicer (`.gcode`, `.bgcode`, project `.3mf`) | most of it. What has another name there is translated |
| Cura (`.gcode`) | only what was changed from Cura's own profile |

The new presets are based on the ones that are chosen now, so choose your printer and filament first. Your printer stays as it is. Look at the speeds: what a fast printer can do may be too much for yours.

Scripts and custom G-code in the file are never imported, because they could do harm. What has no counterpart here is listed under **Not imported**.

## Too many settings changed? {#back}

Choose the maker's preset again and press **Discard**. Or use the arrow of the group. In Easy and Intermediate there is one button that puts everything back.
