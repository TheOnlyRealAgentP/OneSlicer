# The slicer in a web page

The app's engine and its JSON commands (`../core`), compiled to WebAssembly, under a page of its own with three modes: Easy, Intermediate (the
settings people really change, each with a drawing) and Pro (every setting). Everything runs in the browser; the web space only hands out files, for example GitHub Pages. License: AGPL-3.0, like the engine.

## Build
On Linux. `SLICERS` is a folder for tools and results, about 12 GB; nothing goes into the system. The libraries and the engine take one to two hours.

    export SLICERS=$HOME/oneslicer-web
    web/setup.sh tests                    # Emscripten 7.0.5, Rust 1.100, wasm-bindgen, two Python packages, Chrome for Testing
    web/deps.sh mt && web/deps.sh st      # libraries, with and without threads
    web/engine.sh mt configure && web/engine.sh mt build        # the same for st
    web/deps.sh st occt && web/engine.sh step                   # OpenCASCADE and the small program for STEP files
    web/test/caches.sh $SLICERS/build/web-engine-mt $SLICERS/build/caches      # fast preset files, again after every change of presets
    web/page.sh OUT --mt $SLICERS/build/web-engine-mt --st $SLICERS/build/web-engine-st --step $SLICERS/build/web-step --caches $SLICERS/build/caches --source ADDRESS

The engine's source is found by itself: two folders up, or in `../../work/orca`.

`OUT` is what goes on the web space, at any address. `--source` is the public address of the source code, which the license asks for; without
it the page calls itself a test copy.

`mt` needs memory shared between threads, which a browser gives only to pages with two special headers. GitHub Pages cannot send them, so
`page/sw.js` (a service worker) adds them; the page loads itself once more on the first visit. Without them the page takes `st`.

## What is where
- `CMakeLists.txt`: takes the engine and the glue as they are and swaps out what the page leaves out
- `src/Main_web.cpp`, `src/Host_web.cpp`: the page's side of the glue (what `Jni.cpp` and `Host.cpp` are on Android)
- `src/left_out.cpp`, `src/left_out_app.cpp`, `shim/`: stand-ins for what is left out
- `pagekit/`: the page itself in Rust. `state`, `view`, `panel`, `settings`, `tools`, `models`, `design`, `paper`, `words`, `draw` know nothing of the browser and are tested with `cargo test`; `page` connects them.
  The settings of Intermediate and the drawings are `../lookkit` (`middle.rs`, `drawings.rs`), which the app uses too; the pages of Pro are `layout.json`, made by `../tools/gen_settings_layout.py`.
  Which links to the model sites count and what is said about a print is `src/modelsites` of the engine, which the app uses too.
  `extra` is the object tools of the app (text, SVG, measure, simplify, combine, dovetail cut, the menu of a part, plate settings, arrange with choices,
  STL and OBJ export, the print code), each in a file of its own; their tests in the browser are `test/extras.mjs`.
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

## Files of single tools
A tool that is more than a few lines has a file of its own in `pagekit/src` (`network`, `heights`, `changes`, `calib`, `step`): what it shows first, tested
with `cargo test`, and below that what it does, in a module that only exists in a browser. `page.rs` and `tools.rs` only call it.
- `heights.rs`: layers of different heights, fitted to the shape or between two heights. The engine keeps one of the two; what is set last replaces the other.
- `changes.rs`: a pause, another filament or own code at a layer of the preview. A printer whose settings have no command for a pause gets no such button.
  The plate is sliced again by itself afterwards. `test/heights.mjs` has the tests of both.
- `calib.rs`: the nine test prints, on the Models page. They bring settings of their own, so what the person had is kept aside and comes back with one press,
  and also when the page is closed in between (`remember` in `page.rs`). Their parts are `res/calib.pack`, fetched when one is made. `test/calib.mjs`.
- `placeholders.rs`: the values the slicer fills into own print code, searched, explained and put in where the cursor stands. `test/placeholders.mjs`.
- `bundle.rs`: several presets in one file, written by the engine (`bundle.*`). Files that are opened are taken apart by `../lookkit/src/preset_files.rs`, as in the app, and not by the engine: it would keep
  a packed printer in a folder of its own, where its presets can neither be changed nor deleted. A file for a printer that is not set yet is kept until the
  person takes that printer. `test/bundle.mjs`.
- `leaflet.rs`: what a project says about itself, and its pictures and guides (`projectinfo.aux*`). They go when the parts they are about are gone and
  something else is put on the plate. `test/leaflet.mjs`.
- `curve.rs`: the line of a gradient, in the box of `mixing.rs`. While a finger holds a point only attributes are changed: a control that is drawn anew under
  a finger ends the touch. `apart.rs`: a color made from others. `test/mixing.mjs`.
- `wiki.rs`: the links into the wiki (`../wiki`), under each setting, at the test prints and in the box about the page. The address is in `../core/src/AppName.h`.
- `step.rs`, `page/step.js`, `step/step.cpp`: a STEP file is made into meshes by a program of its own with OpenCASCADE, in a worker that is started for this
  file and ended after it, also when the person cancels. It is fetched only then. The engine reads the meshes under the name of the STEP file (`Step` in
  `src/left_out.cpp`). When there are more triangles than the device can take they are made again, coarser, which the page says with a way back.
  The meshes are those of the app: the same parts, names, sizes and volumes. `test/stepfiles.mjs`, `test/step.mjs` (the program by itself), `test/bigstep.cpp` (makes large files).
  OpenCASCADE is under the LGPL 2.1 with an exception: `step.wasm` is a file of its own that anybody can build again with a changed OpenCASCADE, with the
  two commands above (`deps.sh st occt`, `engine.sh step`); our changes to it are `patches/occt-*.patch` and the engine's `deps/OCCT/0001-*.patch`.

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

## What it costs
`costs.rs` shows the box behind the cost in the preview; what is in it is `../lookkit/src/cost.rs`, the app's own, from what the engine says with every
slice (`cost_facts`, `../core/src/Cost.cpp`; an engine without it shows no cost). What the person typed is kept in `localStorage` as
`oneslicer-web.prices`, never sent. Currency and numbers follow the browser's language with its country. `test/cost.mjs` has the tests.

## My spools, Prints, Compare
`stock_box.rs`, `prints_box.rs` and `compare_box.rs` show them; what they say is `../lookkit/src/stock.rs` and `compare.rs`, the app's own. The two lists are
kept in the Cache API under `oneslicer-stock` (not `oneslicer-web-...`: those are the versions of the page, and an update clears them), with the small
pictures of the last 200 prints. `oneslicer-web.stock` in `localStorage` is a stamp: another window of the page sees it change and takes in what was written.
A list that cannot be read is put aside as `...damaged-TIME`. A browser that keeps nothing says so in the box, and a copy can be saved and taken in again.
`test/spools.mjs`, `test/prints.mjs` and `test/compare.mjs` have the tests.

## Printing over the network
A web page cannot speak to Bambu Lab and Creality printers, so it speaks to a print station: OneSlicer on another device in the same network, which has
the printers already (`src/station` in the engine's repository: protocol, station, and the client for the page in `web.rs`). Klipper and OctoPrint can also be
reached directly once their owner allows this page there. `network.rs` has every box and sentence and knows nothing of the browser; the `net_*` functions
in `page.rs` hold the connection. Rules that are tested:
- nothing is contacted before the person presses a button; opening the page, slicing and opening the box contact nothing
- nothing is printed before "Is the plate empty?" was answered; the first print of a browser is confirmed on the station
- the key of the station stays in `localStorage` and is never in an address or a message
- a browser that refuses, by the person, an administrator or because it can't, leads back to saving the file

`test/station.sh` runs page, station and simulated printers in a network namespace without a way out. `--older PROGRAM` is a `try-station`
built from a release before this one: a page is often newer than the program on the tablet, and what that one cannot do is said in words. The browser's own question about the local network
cannot be shown there: the tests set its answer. Works in Chrome and Edge from version 147, not in Firefox, Safari and any browser on an iPhone.

## Questions of the engine
With threads the engine waits for the answer (`Host::ask`, event `ask`). Without threads it cannot: it goes on with what closing the box means and
tells what it asked, what it took for the answer (`taken`) and where the command began (event `not_asked`). `asked_after` in `page.rs` then shows the
same boxes; when somebody says something else it takes the command back (`host.back`, through the undo history) and gives it once more with the answers
(`host.answers`). So a new question needs nothing of its own here, as long as its command takes a snapshot before it changes the project. Tests run
without threads with `--kind st`; `blockedproject`, `blockedroom` and `blockedvase` are always without.

## The design tool
The tab Design is the design tool of the app: `src/cadkit` and `src/solidkit` in the engine's repository decide everything, `core/src/CadView.cpp` draws the
part, and the page shows what the engine says. `design.rs` (panel, tools, sizes and handles over the picture, lessons) and `paper.rs` (the drawing on
paper) know nothing of the browser; `designing.rs` belongs to `page` and holds what a press does. Tools, words and order are those of the app
(`CadPage.kt`, `LeafPage.kt`): whoever changes one changes the other.
- `cad.call` and `cad.view` do not wait in the line of the engine's commands: with threads they have a thread of their own (`Main_web.cpp`), so one can
  design while the slicer works. Without threads cadkit does its work inside of the question.
- The page asks (`{"do": "show"}`) until the tool is finished and its latest scene was drawn; the event `cad` only makes it ask sooner.
- The worker says where the picture is seen from after each picture (event `camera`: a matrix, the eye, the size). With that the page puts lines, sizes and
  handles over it as SVG. The page says which part of the picture is free (`{"do": "free"}`), and what one looks at is in the middle of that.
- The letters are the program's own font file, unchanged, 5.5 MB in `res/letters.pack`: other letters would make another part. They are fetched once,
  when a design gets its first text.
- What is open is kept in the browser (Cache storage `oneslicer-design`): cadkit writes it to `/data/design` after each change, the page copies it from
  there. When the engine stopped while the tool was open, the design is only opened again when somebody asks for it.
- Rust's own library is built with exceptions here (`src/oneslicer-rs/CMakeLists.txt`): a fault in the design tool ends in a sentence, not in a dead engine.

It takes 1.3 MB more to fetch, and nothing measurable at the start. Tests: `test/design.mjs` (run by `page.mjs`: every tool, drawings and their files, models
opened, changed and put back, what is kept, paper, inches, phones, all lessons; `designslow` with a processor slowed four times), `test/design.sh`
(designs saved by the program for Linux and by the page, each opened by the other), `test/designs.mjs` (all lessons in the bare engine, compared with
`cargo run --release --example lessons` in `src/cadkit`).

STEP files come in as meshes, through the same program as on the plate (`step.rs`). Not here: STEP files out of a design. Other sizes and words for a useful object are made right on its card (`sizes.rs`, the engine's `examples.build`).

## Only the presets of the chosen printer
The page shows one printer at a time and starts anew at every visit. So `printer.only` loads only those of the makers' presets that fit this printer
(`core/src/FitPrinter.cpp`): for a Bambu Lab A1 that saves 70 MB of memory and most of the time the presets took. What a person's own presets are based on,
what is chosen now and what is switched on stays. `init` with `presets_with_printer` loads none at all before that. Whoever needs presets of other
printers in the engine calls `all_presets()` first, or `all_presets_for(config)` with the settings of a file; projects, print files, preset files, the check
of new names and the lists of what does not fit do. Tests: `chosen` and `fitting` in `test/chosen.mjs`; `test/all_printers.mjs` compares every printer with
every nozzle with another version of the page. Android and Linux load everything as before.

## Updates
All files of a version lie in a folder named after their contents. So that an update does not fetch what is still the same, `make_page.py --before FOLDER...` is given the
versions that were online (the last two or three), compares the files and writes into `sw.js` which ones each of them shares with the new one (`SAME`). The service
worker takes those from the box of the version before, under their new address; also what somebody needed once, like the letters or the program for STEP
files. `start.js` lets it take over before anything large is asked for. A change of a style costs 0.14 MB instead of 12. `updatesmall`, `update` and `updateold` in
`test/page.mjs` have the tests.

The engine, the page's own part and the STEP program also lie there packed with brotli (`*.wasm.br`), a third smaller than what the web space sends with
gzip. Browsers only unpack brotli when the server says so, which GitHub Pages cannot, so the service worker does it while the file comes, with a small
Rust program (`unpack/`, 200 kB, most of it the word list of the format) and a checksum. Whatever goes wrong there, the usual file is fetched and the packed ones are left alone from then on.
Without a service worker (private windows of some browsers) the usual files come. Packing takes a few minutes an engine; the result is kept in
`--packed DIR` by the sum of the file, and `--quality 4` is enough for trying things out.

## How fast is this device?
`./?measure`, or `speed/`: a window that starts the page as a visit does, slices a 3DBenchy, turns the preview, makes a small design and says how long each took
(`speed.rs`). It begins with the same printer everywhere, reads nothing of the person's and keeps nothing (`came()` in `page.rs`). The browser's count of its memory
comes after a minute. Test: `test/speed.mjs`.

## The preview on slow devices
The engine draws the lines (`src/libvgcode`), with one program for Android, Linux and the page. The full picture has eight corners a line, whose places the
graphics chip works out itself from textures. That is too much for the chip of a school's Chromebook, and for a browser without a driver, where the processor draws.
- While the view or a slider moves there is a *light picture* (`LightPicture`, `ViewerImplLight.cpp`; how it is made: `src/toolpaths/src/light.rs`): ribbons along the
  lines that are seen from outside, two corners a point, their places computed beforehand. What is seen from outside is found with a grid (`exposure.rs`). The
  layer the slider is on is drawn as in the full picture.
- `../core/src/PreviewPace.hpp` decides, by the time a full picture took. The page tells it when a finger is down (`hold`), so that a slow turn is not interrupted.
- The engine tells the legend ten times a second while a slider is pulled, and the page draws itself once for several steps (`render_soon`).
- Without a graphics chip `worker.js` uses fewer points while something moves and more while it rests, instead of smooth edges.
- `test/pace.mjs` compares both pictures. `test/chromebook.mjs` measures as a small Chromebook.

## Left out
SVG as a model (OpenCASCADE), FBX/GLB (Assimp), pictures to print colors (OpenCV), hollowing for resin printers (OpenVDB),
Python plugins, accounts, updates.

## Traps
- Chrome started by a test asks systemd for a group of its own: then no limit on memory holds, and it goes on when the test is stopped.
  `home.mjs` takes the session's bus away from it.
- A page that a test installs as an app goes into the menu and onto the desktop of the person at the computer, and stays there. Every browser of a test
  gets a home of its own from `home.mjs`; a test that starts one without it is wrong. At the end it looks whether something new is in the real menu.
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
- Emscripten 7.0.5 does not know that limit: it takes `MAXIMUM_MEMORY` (4 GB) for it and asks for at least 5 % more than the heap has, so the last 5 %
  below the real limit could never be had. `patches/emscripten-grow-exactly.patch` adds one more try with just what is needed. `setup.sh` names the version,
  `engine.sh` ends when a patch doesn't fit, and `make_page.py` takes no engine that was linked without it. When Emscripten is raised, look whether
  `emscripten_resize_heap` in `src/lib/libcore.js` still needs it.
