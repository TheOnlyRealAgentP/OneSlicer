# OneSlicer in the browser: source

This branch holds the complete source of the web page at **https://theonlyrealagentp.github.io/OneSlicer/app/**: a free, open source 3D printing slicer that runs in the browser. It opens STL, 3MF and OBJ files and slices them on your own device; nothing is uploaded. It has an Easy, an Intermediate and a Pro mode. The engine is that of [OrcaSlicer](https://github.com/OrcaSlicer/OrcaSlicer) 2.5.5, with presets for more than 450 printers.

> **Early test version.** No file from it has been printed yet. Check the preview, and stay with the printer for your first prints.

The source of the Android app is in the branch [`oneslicer`](https://github.com/TheOnlyRealAgentP/OneSlicer/tree/oneslicer).

## What is where

- `mobile/web`: the page, its build scripts and its tests. [Its README](mobile/web/README.md) says how to build it on Linux.
- `mobile/core`: the engine's commands, shared with the app. `mobile/lookkit`, `mobile/app/ui`: colors, search, icons and letters, shared with the app.
- everything else: OrcaSlicer 2.5.5 with the changes for this program.

The design tool of the app (CAD) is not in the page and not in this branch. `mobile/core/src/CadView.cpp` belongs to it and is not built here.

## What was changed in OrcaSlicer

The changes were made in December 2026. `git diff v2.5.5 -- src deps_src resources` shows them, when the tags of OrcaSlicer are fetched too. The main ones:

- The layer preview needs about a quarter of the memory. The moves are kept in a compact, lossless store written in Rust (`src/toolpaths`).
- New models go to a free place on the plate (`src/platekit`), and parts that hang in the air are found before slicing.
- Damaged files are refused with a message: broken STL numbers, archives that unpack to gigabytes, a layer height of zero.
- New printers start with the plate their own model file names.
- For the browser: 32-bit sizes, rounding, threads; the parts for windows, networks and plugins are left out (`mobile/web/CMakeLists.txt`).

It also holds the patch that began the Android version, from [orcaslicer-android](https://github.com/LucasCoraca/orcaslicer-android) 0.2.18 by Lucas Coraca.

## License and credits

[GNU AGPL, version 3](LICENSE.txt), without any warranty. OneSlicer is based on OrcaSlicer, which builds on Bambu Studio, PrusaSlicer and Slic3r; see [README-OrcaSlicer.md](README-OrcaSlicer.md). The page lists the notices of every library in it under "source and licenses".

OneSlicer is independent. It is not made, checked or supported by OrcaSlicer, Bambu Lab, Creality, Prusa or any other company named here; their names belong to them.
