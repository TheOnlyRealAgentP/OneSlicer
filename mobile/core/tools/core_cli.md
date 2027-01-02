# core_cli: the slicer's core from the command line

`core_cli` starts the same core as the app (`liborcacore.so`) and sends it the same JSON commands. A script says what to
do, one step a line. The program waits for the events that belong to a step, checks what you ask it to check, and ends
with an error when something fails or hangs. Use it to try a command, to slice without the app, and to compare print
files before and after a change (`core/tests/golden.sh`).

## Start

    linux/core.sh script.steps                              in the Debian 12 system, drawing with the processor
    ON=host linux/core.sh script.steps                      on this computer, with its graphics card
    linux/core.sh -e 'printer "Creality K1C 0.4 nozzle"' -e 'slice'    without a file

`core.sh` only fills in the library, the resources and the paths; `build/rust-linux/release/core_cli --help` lists all
options. The useful ones: `--data DIR` keeps settings and presets between runs (without it every run starts fresh),
`--out DIR` is where files go, `--record FILE` writes every result as JSON, `-v` shows events, dialogs and results,
`--limit SECONDS` is the longest time for one step (900).

It ends with 0 when all went well, 1 when a step failed, 2 for a mistake in the script or the options, 3 when the core
does not start, 4 when something hangs. A crash ends it with a signal, as with every program.

## An example

    # a cube on a K1C, with denser infill and two pictures
    printer {"name": "Creality K1C 0.4 nozzle"}
    project.load {"paths": ["/w/build/models/good/cube.stl"]}
    config.set {"type": "print", "key": "sparse_infill_density", "value": "30%"}
    slice
    expect {"at": "/plates/0/time", "max": 3600}
    gcode "cube.gcode"
    preview {"plate": 0}
    write {"file": "legend.json", "at": "/legend"}
    layers {"to": 40}
    picture {"file": "layers.png", "view": "iso", "zoom_to": "all"}
    project.save {"path": "${out}/cube.3mf"}

More are in `core/tests/scripts/`.

## Steps

A line is `NAME {JSON}`. The JSON may go over several lines. Lines that start with `#` are comments.

A name **with a dot** is a command of the app and goes to the core as it is: `project.load`, `presets.select`,
`config.set`, `object.transform`, `slice.export_gcode` ... Each `Commands reg({...})` in `core/src/*.cpp` lists some.
Paths must be full paths, as from the app.

A name **without a dot** is a step of this program:

| Step | What it does |
|---|---|
| `printer {"name", "process", "filaments": [...]}` | adds the printer through the setup wizard's commands if it is not there, chooses it, then the process and one filament for each slot |
| `slice {"plate", "expect", "cancel_after_ms"}` | slices (the current plate; -1: all) and waits. `expect`: `done`, `error`, `empty` or `canceled`. Gives time, weight, warnings |
| `gcode {"file", "plate"}` | saves the print file |
| `preview {"plate", ...}` | shows the layers and gives what the legend and the sliders show. More fields as in `Preview::apply`: `view_type`, `layer_range`, `view_range`, `toggle_role`, `toggle_option` |
| `layers {"from", "to"}` | moves the layer slider |
| `picture {"file", "width", "height", "view", "zoom_to", "camera", "preview", "first"}` | the 3D view as PNG. `first`: the next frame as it comes, right after a `touch` that turned the view. `view`: iso, top, front ...; `zoom_to`: plate, selection, all; `preview`: true or false switches between layers and models |
| `touch {"do", ...}` | hand and mouse in the 3D view: orbit, pan, zoom, pick, drag_start ... (`core/include/core_api.h`) |
| `presets {"files": [...], "first"}` | opens files with presets as the app does: taken apart, one preset after the other. Gives what is told (`title`, `text`, `button`, `to`, `printer`) and the names of all own presets (`own`). `first`: false when the same files are opened again after `printer.take`, with `came` of the first time |
| `strength {"strength"}`, `{"extra", "on"}`, `{"line", "of", "to"}`, `{"take": true}`, `{"put": true}` | the strengths and extras as the app chooses them (`lookkit/src/easy.rs`). Gives the cards, the lines and `lost`: values set by hand that would go. They go only with `"sure": true`. Without anything: how it is now |
| `setups {"file", "part", "maker"}` | sets up every printer with every nozzle, as the setup does, and writes a line with a sum of all presets and values for each. Two engines treat all printers alike when their files are the same (`core/tests/setups.sh OLD.so NEW.so`). `part`: "0/4" is the first quarter of the makers; `maker`: only this one |
| `print_file {"file"}` | what stands in a print file: its `settings`, the `heats` and `fans` of each tool, and `moves`, a number that is the same when the moves are |
| `answer {"if", "button", "reply", "times"}` | how to answer dialogs that contain the text `if`: a button by its label, or the fields the app would send |
| `wait {"event", "with", "limit"}` | waits for an event whose data has at least the fields in `with` |
| `cancel {"do", "with", "after_ms", "within_ms"}` | runs the command `do` with the arguments `with`, waits until it shows a Cancel button and presses it `after_ms` later, from another thread as the app does. Fails when the command goes on for longer than `within_ms` (1000), shows no button or is done before. Gives `late_ms`, `result`, `error` |
| `never {"event", "with", "ms"}` | fails when such an event came since the last command, or comes within `ms` (300) |
| `expect {"at", ...}` | checks the last result at a JSON pointer: `is`, `not`, `min`, `max`, `near` (`[NUMBER, LIMIT]`), `count`, `count_min`, `has`, `exists` |
| `keep {"name", "at"}` | puts a part of the last result into `${name}` |
| `show "/pointer"`, `write {"file", "at"}` | prints or saves the last result |
| `copy {"file", "to"}`, `same {"file", "as"}` | copies a file; fails when two files differ in a single byte |
| `idle {"ms"}`, `sleep {"ms"}` | waits until the core is quiet, or just waits |

`!` in front of a step means that it has to fail: `! project.load {"paths": ["broken.stl"]}`.

`${out}`, `${here}` (the script's folder), `--set NAME=TEXT` and kept values are filled into every text.

**Dialogs.** Where the app would show a message box, `core_cli` decides by rules. A box with only an OK button is closed;
if it reports an error, the step fails with its text. A question needs an `answer` step before it, otherwise the step
fails and shows the question, so that no script goes on with an answer nobody chose.

## From other programs

The Rust crate `core/rust/core-api` is the same door for other Rust code (`Core::load`, `Engine::call`, `View::draw`).
Everything else can use the plain C interface in `core/include/core_api.h`.
