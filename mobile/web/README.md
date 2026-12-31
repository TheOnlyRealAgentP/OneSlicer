# The slicer in a web page

The app's engine and its JSON commands (`../core`), compiled to WebAssembly, under a page of its own with three modes: Easy, Intermediate (the
settings people really change, each with a drawing) and Pro (every setting). Everything runs in the browser; the web space only hands out files, for example GitHub Pages. License: AGPL-3.0, like the engine.

## Build
On Linux. `SLICERS` is a folder for tools and results, about 12 GB; nothing goes into the system. The libraries and the engine take one to two hours.

    export SLICERS=$HOME/oneslicer-web
    web/setup.sh tests                    # Emscripten 7.0.5, Rust 1.100, wasm-bindgen, two Python packages, Chrome for Testing
    web/deps.sh mt && web/deps.sh st      # libraries, with and without threads
    web/engine.sh mt configure && web/engine.sh mt build        # the same for st
    web/test/caches.sh $SLICERS/build/web-engine-mt $SLICERS/build/caches      # fast preset files, again after every change of presets
    web/page.sh OUT --mt $SLICERS/build/web-engine-mt --st $SLICERS/build/web-engine-st --caches $SLICERS/build/caches --source ADDRESS

The engine's source is found by itself: two folders up, or in `../../work/orca`.

`OUT` is what goes on the web space, at any address. `--source` is the public address of the source code, which the license asks for; without
it the page calls itself a test copy.

`mt` needs memory shared between threads, which a browser gives only to pages with two special headers. GitHub Pages cannot send them, so
`page/sw.js` (a service worker) adds them; the page loads itself once more on the first visit. Without them the page takes `st`.

## What is where
- `CMakeLists.txt`: takes the engine and the glue as they are and swaps out what the page leaves out
- `src/Main_web.cpp`, `src/Host_web.cpp`: the page's side of the glue (what `Jni.cpp` and `Host.cpp` are on Android)
- `src/left_out.cpp`, `src/left_out_app.cpp`, `shim/`: stand-ins for what is left out
- `pagekit/`: the page itself in Rust. `state`, `view`, `panel`, `settings`, `tools`, `models`, `words`, `draw` know nothing of the browser and are tested with `cargo test`; `page` connects them.
  The settings of Intermediate and the drawings are `../lookkit` (`middle.rs`, `drawings.rs`), which the app uses too; the pages of Pro are `layout.json`, made by `../tools/gen_settings_layout.py`.
  Which links to the model sites count and what is said about a print is `src/modelsites` of the engine, which the app uses too.
  `learn` shows the examples: the guided ones and when a step of theirs is done are `src/examples`, the useful objects lie in `resources/objects`.
  Pages fetch those only when somebody looks at them.
- `page/`: `start.js` (can this browser do it, threads or not), `worker.js` (loads the engine, draws the 3D view), `sw.js`, style sheet; `icons/` is made by `../lookkit` (`src/bin/logo.rs`)
- `setup.sh`, `where.sh`: the tools, and where the engine's source is
- `test/page.mjs`: the page as a person uses it (its first line says how to start it; `test/models.py` makes most of the models). `test/settings.mjs`: its tests of Intermediate and Pro, among them that every setting of Intermediate changes the print file. `test/tools.mjs`: the tools, parts, plates and the preview, and `atonce`:
  slicing at the first moment with fresh engines, while other threads ask for the same plate. `test/models.mjs`: the Models page (links, ZIP files,
  files opened with the installed page, nothing sent) and the materials of every brand; a server on this computer stands in for the sites.
  `test/learn.mjs`: the guided examples, gone through by pressing only what they mark, and the shelf. `pressed` in `page.mjs` uses every kind
  of control once and names orders that no test uses.
  `test/look.mjs`: pictures of the modes. `test/data.mjs`: takes the engine's answers that `pagekit`'s own tests read (again after a change of presets or settings). `test/bench.mjs` with `test/trial/`: measuring. `test/linux.sh` and `test/compare.py`: print files
  against the normal engine

## On a phone
Up to 760 points wide, or lying and up to 460 high, the page is built differently (`State::phone`; `[data-phone]` in the style sheet; `page.rs`, "a small screen"):
the picture fills the screen, the panel is a sheet with three heights, a tool takes its place and is as low as it can be. One finger turns, two
move and enlarge, two taps show everything, a long press chooses. The canvas always ends where the sheet begins, so a part is never behind it.
What the picture has too many points for is drawn with fewer while it moves (`worker.js`). The plate is put into the browser's storage when the page
goes out of sight, because a phone may end it there. `test/phone.mjs` has the tests, `test/slow.mjs` measures with a slow line and little time on the
processor. Rules inside of rules in `app.css` are written out by `make_page.py`: older phones don't know them.

Not possible, or not known: Chrome on Android takes no 3MF or G-code files into the system's menu for sharing (the button is only shown where
the browser says it does); Safari has not been tried.

## Millimeters and inches
Everything is kept in mm: the engine, the project, the choices that are stored. `State::unit()` only says how sizes are shown and typed; `units.rs`
is the app's own (`lookkit/src/units.rs`). It begins with what the country in the browser's language measures in and is stored as soon as somebody
chooses. Lengths of models, places, cuts, plates and filament follow it; layer heights, line widths, nozzles, speeds, grams and °C stay (°F, oz and ft
are shown small beside them). A field only sends what was typed, so looking at a size never changes it. The app's sentences carry their lengths in mm;
`words::measured` writes them in inches. `test/units.mjs` has the tests: the print file is the same byte for byte after a switch.

## The build plates
The engine draws the printer's own plate when its files are there: its model and picture from `profiles/BRAND`, and what is printed on it for each kind of
plate from `images`. They are packs of their own, `res/BRAND.plate.pack` for each brand and `res/plates.pack` for the labels, and are fetched when the page
can be used already (`maker_plate` in `page.rs`), the labels first: the engine looks for files again when it is told its colors (`look.scene`) after the
brand's files appeared. Without them the plain grid stays, and nothing is said. `test/plate.mjs` has the tests.

## Printing over the network
A web page cannot speak to Bambu Lab and Creality printers, so it speaks to a print station: OneSlicer on another device in the same network, which has
the printers already (`src/station` in the engine's repository: protocol, station, and the client for the page in `web.rs`). Klipper and OctoPrint can also be
reached directly once their owner allows this page there. `network.rs` has every box and sentence and knows nothing of the browser; the `net_*` functions
in `page.rs` hold the connection. Rules that are tested:
- nothing is contacted before the person presses a button; opening the page, slicing and opening the box contact nothing
- nothing is printed before "Is the plate empty?" was answered; the first print of a browser is confirmed on the station
- the key of the station stays in `localStorage` and is never in an address or a message
- a browser that refuses, by the person, an administrator or because it can't, leads back to saving the file

`test/station.sh` runs page, station and simulated printers in a network namespace without a way out. The browser's own question about the local network
cannot be shown there: the tests set its answer. Works in Chrome and Edge from version 147, not in Firefox, Safari and any browser on an iPhone.

## Left out
STEP and SVG as models (OpenCASCADE), Draco, FBX/GLB (Assimp), pictures to print colors (OpenCV), hollowing for resin printers (OpenVDB),
the CAD part, Python plugins, accounts, updates.

## Traps
- Chrome started by a test asks systemd for a group of its own: then no limit on memory holds, and it goes on when the test is stopped.
  `drive.mjs` takes the session's bus away from it.
- `size_t` has 32 bits here: `x = v.size() - 1` into a 64-bit number is 4294967295 for an empty `v`, not -1 (fixed in `SkeletalTrapezoidation.cpp`).
- WebAssembly cannot change the rounding direction. CGAL needs `CGAL_ALWAYS_ROUND_TO_NEAREST`, or its exact tests can get a wrong sign.
- TBB gives its threads 64 KB of stack in its WebAssembly settings and adds a second kind of exceptions; `deps.sh` changes both.
- Threads can only be started, and files only be opened, by the worker that loaded the module, and only while it is idle. So the engine has its own
  thread, and TBB is told the number of threads the page wants (`__wrap_emscripten_num_logical_cores`), or its first loop waits forever.
- The worker's own thread must never wait for the engine: the engine may wait for it (an answer, a new thread) and then nothing goes on. So the view
  only tries locks, stopping is a command like the others, and the parts that used to start threads of their own use TBB's or none.
- `FS.writeFile` of the shared file system appends to a file that is there. The one of the older file system does not, but there every file
  operation of the engine waits for the worker's thread, also while it draws.
- Preset files (`.opc`) of an older engine are read without a word and give other values. `make_page.py` checks what they were made from.
- The heap has a limit that fits the device (`words::heap_limit`), so that a model that is too large ends in a message and not in a dead page.
