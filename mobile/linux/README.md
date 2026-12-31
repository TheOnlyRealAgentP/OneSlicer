# Linux

Everything for Linux is built and tested in a small Debian 12 system in a folder, without root rights. The finished
program therefore runs on glibc 2.36 and newer, which is also what Chromebooks offer under Linux.

| Script | What it does |
|---|---|
| `root.sh make` | downloads Debian's official image, checks it, installs the build tools (1.3 GB, once) |
| `root.sh run CMD` | runs a command in it. The project folder is `/w` there, so no private path gets into the programs |
| `root.sh clean`, `root.sh plain CMD` | a second system with only what a normal desktop has, to try the finished program in |
| `deps.sh configure`, `fetch`, `build` | OrcaSlicer's own pinned libraries (`deps-linux/`), no wxWidgets, no WebKit |
| `engine.sh configure`, `build` | the core of the app, `build/engine-linux/mobile-core/liborcacore.so` |
| `engine.sh build tests`, `test` | OrcaSlicer's own test programs |
| `engine.sh resources` | the resources folder the core needs, `build/resources-linux` |
| `rust.sh fetch`, `build`, `test` | the Rust programs on top of the core: `build/rust-linux/release/core_cli` |

From nothing to a sliced cube:

    linux/root.sh make
    linux/deps.sh configure && linux/deps.sh fetch && linux/deps.sh build
    linux/engine.sh configure && linux/engine.sh build && linux/engine.sh resources
    linux/rust.sh fetch && linux/rust.sh build
    linux/core.sh core/tests/scripts/first.steps

`linux/core.sh` starts `core_cli` with the right library and resources; how to write scripts is in
`core/tools/core_cli.md`. With `KIND=san` in the environment, `engine.sh` and `core.sh` work on a second build with the
address and undefined behavior sanitizers.

`SLICERS` is the project folder (the one that holds `app/` and `work/orca`); it is found from the script's place when unset.
Big builds wait for free memory (`port/scripts/heavy.sh`); `JOBS` and `MEM` (GB) change what they ask for.

## How the core differs between Android and Linux

Only in `core/platform/`: one folder per system with the environment, the system's fonts, the log and the way to a
picture without a window. The interfaces are the same: `Jni.cpp` for Java programs, `include/core_api.h` for all others.
A Java desktop program gets the 3D view through `glOpen`, `glSize`, `glFrame`, `glRead` and `glClose`
(`core/platform/linux/JniView.cpp`).

## The program (app/desk)

The app's own screens (`app/app`, `app/ui`) compiled for the Java machine. `src/standins` holds the few Android classes they
name (files, preferences, keys, `GLSurfaceView`, `WebView`, file pickers), made of what a Linux desktop offers; `src/main/desk`
has the window and the desktop's own pages: setup, models, home. `deskkit` (Rust) talks to the desktop: portals for file
dialogs, browser and light or dark, one running copy, and a small server only this computer reaches, which lends the
program's own web pages (plugins) to the user's browser.

| | |
|---|---|
| `linux/desk.sh build` | the libraries for it, the Kotlin part (`jar`: only that) |
| `linux/pack.sh all` | `out/linux`: a folder with everything (own Java), an AppImage, a Debian package |
| `linux/try-desk.sh < commands` | starts it on a display in memory without network and drives it (`src/test/desk/Remote.kt`: `click TEXT`, `key CONTROL+I`, `files PATH`, `shot FILE`, `state` ...). `APP=` a package instead, `PRINTER=creality-k2` a printer made of code beside it (`linux/standins.sh build`) |
| `linux/root.sh install FILE.deb DIR` | the small Debian system with that package installed; `PLAIN_ROOT=DIR` uses it |
| `linux/desk-tests.sh [NAME...]` | plays the scripts in `app/desk/src/test/scripts` with it and tells which failed. `slow 300 cad` makes every event of that kind late, `seen 5 X Y W H` looks whether a model is in that part of the picture |
| `linux/try-portal.sh` | deskkit against the real GTK file dialogs |
| `linux/scripts.sh [NAME...]` | the test scripts of the core, showing only what failed |

It runs on X11 and, through XWayland, on Wayland. An AppImage needs FUSE; without it: `APPIMAGE_EXTRACT_AND_RUN=1`.
Settings and presets are in `~/.local/share/oneslicer`, downloads and crash reports in `~/.cache/oneslicer`.

