<img src="mobile/logo/icon-512.png" width="72" alt="">

# OneSlicer

A free, open source 3D printing slicer for **Android, Linux and the browser**. It opens STL, 3MF, STEP and OBJ files and slices them on the device itself, with the engine of [OrcaSlicer](https://github.com/OrcaSlicer/OrcaSlicer) and presets for more than 450 printers. A design tool of its own is built in.

**[OneSlicer Lite in the browser](https://oneslicer3d.com/app/)** · **[Downloads](https://github.com/TheOnlyRealAgentP/OneSlicer/releases)** · **[Wiki](https://oneslicer3d.com/wiki/)** · [More information](https://oneslicer3d.com/)

> **Test version.** It has not been used for a real print yet, and sending to printers was only tested with simulated ones. Check the preview, and stay with the printer for your first prints.

## What it has

- **Easy, Intermediate and Pro**: from a few pictures to choose from up to every setting of OrcaSlicer.
- **Design tool**: shapes, sketches, drawings (DXF, SVG, PDF), rounding, hollowing, threads, gears, patterns and drawing sheets, in mm or inches. Downloaded models can be edited too. Its geometry engine is written from scratch in Rust (`src/solidkit`, `src/cadkit`), with guided lessons (`src/lessons`).
- **What a print costs**: filament by brand with your own prices, supports and purging, electricity, wear and your time.
- **Five strengths** from Light to Impact, each with its time and weight, and extras such as Watertight or Quiet.
- **Supports** that come off easily or leave a smooth underside; thin tips; two kinds in one part.
- **Paths of its own**: slower where a tall part gets thin, lighter inside, ironing where you paint it, a material's own speeds.
- **Spools, prints, queue**: what is left on each spool, a history with pictures, and a queue for each printer.
- **83 useful objects** with sizes to set, and ten guided examples.
- **Models** from Printables, MakerWorld, Thingiverse, Thangs and Creality Cloud. Some of them ask for an account.
- **Printers in the local network**: Bambu Lab, Creality and Klipper, without any maker's cloud. The web page can print through OneSlicer on another device (`src/station`).
- **Python plugins**, with a maker for your own.
- No accounts, no ads, no tracking.

Android and Linux have the full version. **OneSlicer Lite** runs in the browser: the same engine, presets and version number, without Python plugins, and most printers need a [print station](https://oneslicer3d.com/wiki/print-station.html). See [what each can do](https://oneslicer3d.com/wiki/what-each-can-do.html).

## What is different from OrcaSlicer

It is based on OrcaSlicer 2.5.5. New are the screens (Kotlin and Compose in `mobile/app`, Rust for the web page in `mobile/web`), the glue between them and the engine (`mobile/core`) and the Rust parts named above, with `src/printers`, `src/toolpaths`, `src/platekit`, `src/modelsites`, `src/pluginkit` and `src/examples`. The Android app began as [orcaslicer-android](https://github.com/LucasCoraca/orcaslicer-android) 0.2.18 by Lucas Coraca. In the engine there are several fixes, a preview that needs about a quarter of the memory, and no cloud accounts or update check. The changes were made from 28 December 2026 on.

## Building

**Android.** Linux, Android SDK with NDK 28.2.13676358, JDK 21, Rust with the targets `aarch64-linux-android` and `x86_64-linux-android`, CMake, Ninja, ccache.

```bash
mobile/scripts/deps.sh   arm64-v8a configure && mobile/scripts/deps.sh   arm64-v8a build    # libraries, takes hours
mobile/scripts/engine.sh arm64-v8a configure && mobile/scripts/engine.sh arm64-v8a build
mobile/scripts/app.sh assets && mobile/scripts/app.sh apk arm64-v8a release
```

Use `x86_64` for Chromebooks with Intel or AMD processors. The assets step takes Python from the arm64-v8a libraries. Build files go to `../oneslicer-build`, or to the folder in `WORK`.

**Linux.** The scripts want this source as `work/orca` and its folder `mobile` as `app`, side by side in one folder; then see `app/linux/README.md`.

```bash
mkdir oneslicer && cd oneslicer && git clone --depth 1 https://github.com/TheOnlyRealAgentP/OneSlicer.git work/orca && cp -a work/orca/mobile app
```

**Web page.** See `mobile/web/README.md`. **Wiki.** `cargo run --release -- OUT` in `mobile/wiki/build`.

## License and credits

[GNU AGPL, version 3](LICENSE.txt), without any warranty. OneSlicer is based on OrcaSlicer, which builds on Bambu Studio, PrusaSlicer and Slic3r; see [README-OrcaSlicer.md](README-OrcaSlicer.md). Thank you to everybody who made these.

OneSlicer is independent. It is not made, checked or supported by OrcaSlicer, Bambu Lab, Creality, Prusa or any other company named here; their names belong to them.
