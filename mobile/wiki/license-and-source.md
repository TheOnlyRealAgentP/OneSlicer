---
title: License, source, and building it
short: License and source
about: OneSlicer is free software under the AGPL 3.0: what that allows, where the source is, how to build Android, Linux and web versions, and who made the parts.
---

## The license {#license}

OneSlicer is free software under the [GNU Affero General Public License, version 3](https://www.gnu.org/licenses/agpl-3.0.html). You may use it for anything, also for money, pass it on and change it. If you pass on a changed version, or let others use it over a network, they have to get its source under the same license. There is no warranty.

What you make with it is yours: models, print files and prints.

This wiki is under the same license.

## The source {#source}

Everything is on [GitHub](https://github.com/TheOnlyRealAgentP/OneSlicer). Each version has a tag, for example `v0.12.3`.

| Folder | What is in it |
|---|---|
| `src/libslic3r` | the slicing engine of OrcaSlicer |
| `src/solidkit`, `src/cadkit`, `src/lessons` | geometry, design tool, lessons (Rust) |
| `src/printers`, `src/station` | printers and print station (Rust) |
| `src/toolpaths`, `src/platekit`, `src/modelsites`, `src/pluginkit`, `src/examples` | preview, plates, model sites, plugins, examples (Rust) |
| `mobile/app` | the screens for Android and Linux (Kotlin) |
| `mobile/core` | what connects screens and engine (C++) |
| `mobile/web` | OneSlicer Lite, the version for the browser (Rust, a little JavaScript) |
| `mobile/wiki` | this wiki |

## Build it {#build}

You need Linux, much patience and about 12 GB of space for each version. The libraries alone take one to several hours. The exact commands are in the source, where they are kept up to date:

- *Android:* the [README](https://github.com/TheOnlyRealAgentP/OneSlicer#building). Needs the Android SDK with NDK 28.2.13676358, JDK 21, Rust, CMake and Ninja.
- *Linux:* `mobile/linux/README.md`. Everything is built inside a small Debian system in a folder, so nothing is installed on yours.
- *Browser:* `mobile/web/README.md`.
- *Wiki:* `mobile/wiki/README.md`. Takes a minute.

## Built on {#thanks}

OneSlicer stands on the work of many people:

- [OrcaSlicer](https://github.com/OrcaSlicer/OrcaSlicer), which goes back to Bambu Studio, PrusaSlicer and Slic3r. The engine and the presets come from there.
- [orcaslicer-android](https://github.com/LucasCoraca/orcaslicer-android) by Lucas Coraca, with which the Android app began.
- [OpenCASCADE](https://dev.opencascade.org) for STEP files.
- [usb-serial-for-android](https://github.com/mik3y/usb-serial-for-android), which taught the program what the chips in USB cables want to hear.
- [Creality Print](https://github.com/CrealityOfficial/CrealityPrint) by Creality (AGPL-3.0): the steps of a filament change on the K2 Plus.
- The font IBM Plex, under the SIL Open Font License. Many of the small pictures on buttons are from [Lucide](https://lucide.dev).

The complete list with all licenses is in the program under **About OneSlicer**, and in the source.

## Names {#names}

OneSlicer is independent. OrcaSlicer, Bambu Lab, Creality, Prusa and all other makers named here have not made or checked it. Their names belong to them.
