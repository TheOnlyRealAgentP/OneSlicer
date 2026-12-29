<img src="mobile/branding/web/image/logo.png" width="72" alt="">

# OneSlicer

A free, open source 3D printing slicer for **Android tablets, phones and Chromebooks**. It opens STL, 3MF, STEP and OBJ files and slices them on the device itself, with the engine of [OrcaSlicer](https://github.com/OrcaSlicer/OrcaSlicer) and presets for more than 450 printers.

**[Download and more information](https://theonlyrealagentp.github.io/OneSlicer/)** · [All releases](https://github.com/TheOnlyRealAgentP/OneSlicer/releases)

> **Early test version.** It has not been used for a real print yet, and sending to printers is untested. Check the preview, and stay with the printer for your first prints.

## What is different from OrcaSlicer

- An Android app with its own screens (Kotlin, Jetpack Compose) around OrcaSlicer's engine. It began as [orcaslicer-android](https://github.com/LucasCoraca/orcaslicer-android) 0.2.18 by Lucas Coraca.
- Layouts for phones, tablets and Chromebook windows.
- A Models tab with Printables, MakerWorld, Thingiverse, Thangs and Creality Cloud.
- The layer preview needs about a quarter of the memory, and moving the layer slider no longer rebuilds it. The moves are kept in a compact, lossless store written in Rust (`src/toolpaths`).
- Several fixes in the preview: missing lines when a texture is exactly full, a division by zero in very large prints, reading past the list of tool colors.
- No cloud accounts and no update check.

The changes were made from 28 December 2026 on, based on OrcaSlicer commit `1ee0b730` (17 October 2026). `git log 1ee0b730..` shows them.

## Building

Linux, Android SDK with NDK 28.2.13676358, JDK 21, Rust with the targets `aarch64-linux-android` and `x86_64-linux-android`, CMake, Ninja, ccache.

```bash
mobile/scripts/deps.sh   arm64-v8a configure && mobile/scripts/deps.sh   arm64-v8a build    # libraries, takes hours
mobile/scripts/engine.sh arm64-v8a configure && mobile/scripts/engine.sh arm64-v8a build
mobile/scripts/app.sh assets && mobile/scripts/app.sh apk arm64-v8a release
```

Use `x86_64` for Chromebooks with Intel or AMD processors. The assets step takes Python from the arm64-v8a libraries. Build files go to `../oneslicer-build`, or to the folder in `WORK`.

## License and credits

[GNU AGPL, version 3](LICENSE.txt), without any warranty. OneSlicer is based on OrcaSlicer, which builds on Bambu Studio, PrusaSlicer and Slic3r; see [README-OrcaSlicer.md](README-OrcaSlicer.md). Thank you to everybody who made these.

OneSlicer is independent. It is not made, checked or supported by OrcaSlicer, Bambu Lab, Creality, Prusa or any other company named here; their names belong to them.
