# Plugins

OrcaSlicer's Python plugin system (`src/slic3r/plugin`), with a watch around it and a maker. Parts:

| Where | What |
|---|---|
| `work/orca/src/slic3r/plugin` | upstream: finding, installing, loading, the `orca` module, the audit. Ours in it: the call watch, the load gate, small fixes |
| `work/orca/src/pluginkit` (Rust, part of `oneslicer-rs`) | text, colors, checks, help, templates, versions, package reader, limits, crash notes, who may run. Commands in `commands.rs`, all reachable as `maker.<name>` |
| `app/core/src/PluginMaker.cpp` | passes the commands on, and does what needs Python or the slicer: printing, stopping, installing, running, trying |
| `app/core/src/Plugins.cpp`, `PluginsUi.cpp` | start, pages, windows, docked panels, progress, notifications |
| `app/app/ui/.../bench/plugins` | the screens (no Android classes) |
| `app/app/app/.../plugins/PluginLayer.kt` | their way to the engine |
| `app/tools/plugin_tests` | the tests on the device |

## A plugin
One `.py` file with a title block (PEP 723), or one `.whl` package:

```python
# /// script
# dependencies = ["numpy>=2"]
#
# [tool.orcaslicer.plugin]
# name = "Wavy walls"
# author = "Kim"
# version = "1.0"
# icon = "wave"
# ///
import orca

class Waves(orca.slicing.SlicingPipelineCapabilityBase):   # a part; a plugin can have several
    def get_name(self): return "Wavy walls"
    def execute(self, ctx): return orca.ExecutionResult.success()

@orca.plugin
class Package(orca.base):
    def register_capabilities(self): orca.register_capability(Waves)
```

`name` is needed. `icon` is ours. Two parts of the same kind and name cannot be on at the same time, and a name must not have a `;`.

## Kinds
| Kind | When it runs | What it gets | On Android |
|---|---|---|---|
| script | a press on Run, on a thread of its own | `orca.host`: model, plates, presets (it may change them), windows, dialogs, docked panels, notifications | as on the desktop; changed settings are listed after the run and can be taken back |
| slicing-pipeline | after every step of a slicing, on its thread, and once on the finished print file (`Step.psGCodePostProcess`) | the layers and can change them, all settings, the file | the last step runs on saving, sending and, for Bambu printers, right after slicing |
| pages | its page is opened or sends something | an own tab with HTML; `window.orca.postMessage` and `on_message` | as on the desktop |
| resource-texture | when it is turned on | a folder with up to 64 pictures inside its own folder, for the texture tool | as on the desktop |
| printer-connection | never here | | loads and answers, but nothing asks it: the device part of the desktop is not in the app |

A slicing plugin works only when the process settings name it: option `slicing_pipeline_plugin`, "Use it when slicing" in the plugin list. Several run in the order in which they stand there; each gets what the one before left.

Events (`on_lifecycle_event`): slice started, geometry finished, print file started and finished, preset saved, upload started and finished. The desktop's events for projects, objects and plates do not come on Android.

## Found, installed, turned on
- `<data>` is the app's folder `files/OrcaSlicer`. A plugin lies in `<data>/orca_plugins/<file name>/<file>`, next to it `.install_state.json` (on or off, parts, permissions). Its key is the file name without ending.
- `<data>/orca_plugins/plugin_data/<key>` is its own folder (`orca.host.plugin.storage()`), `orca_plugins/config.json` its settings, `<data>/python/packages` the packages it needs, `<data>/python/cache` compiled texts, `<data>/log/plugins.log` what plugins printed (1 MB, and the one of the last start).
- The maker keeps its things in `<data>/plugin_maker`: `mine/<id>` (text, draft, versions), `trash` (30 days), `trust.json`, `notes.json`, `running`.
- Installing: the file is read completely first (`package.rs`): zip bombs, paths that leave the folder, damaged files, names that belong to Python are refused; other names are made safe.
- **The gate** (`PluginManager::set_load_gate_fn`): before a plugin is loaded, the app asks once for each file: who made it, what it can reach. The yes belongs to the exact file (SHA-256). A changed file, or one that somebody copied into the folder, is off at the next start, with a note.
- Loading runs on a thread of its own, one plugin at a time. Packages are fetched with pip only when something is missing (`needs.rs`), so an installed plugin works offline. Only ready-made wheels are used.

## What a plugin may do
Upstream's permissions (`PluginAuditManager`, since 2.5.5). While a plugin has the word, its Python calls are looked at:
- free: reading the app's resources, reading and writing below `<data>`;
- never: the app's settings file, tokens, `.install_state.json`, anything called secret, cert or conf;
- everything else asks the person once and is remembered for this plugin: other files, addresses in the network, programs, threads. A plugin can ask for all of it at the start with `orca.request_permissions(...)`. Off the engine's thread the first try is refused while the question comes up; it works the next time.

The plugin's page lists what was allowed, with a cross to take it back. What the app says **before** a plugin runs the first time comes from reading its text (`reach.rs`), because then nothing was allowed yet. Two fixes of ours in the audit: a file that is open already is not asked about again (Python does that for every compiled file), and threads of Python 3.13 and newer are asked about.

This is no sandbox. A plugin runs inside the app; one that wants to can get around it (`ctypes`). The app says so before it is turned on.

## The watch
Every step into a plugin is noted (`guard.rs`): who, where, since when.
- after 2 s a line with a stop button; after 45 s (12 s on the engine's thread, 20 s while loading) the question "still running, stop it?". Time in which it waits for a person does not count.
- Stop raises `PluginStopped` in the plugin, again every 0.3 s; on the engine's thread also an interrupt like Ctrl+C. `time.sleep`, waiting for threads and locks happens in short pieces so that this gets through. Canceling a slicing gives a plugin 1.2 s, then stops it.
- One that sits in a long calculation inside C code (a giant number, a runaway search pattern) cannot be reached. After 6 s the app offers to restart.
- Memory: Python may have a quarter of the device's memory (256 MB to 1.5 GB); then the plugin gets a `MemoryError`. Memory that packages take by themselves is not counted.
- `<data>/plugin_maker/running` says who has the word. If the app ends then, that plugin is off at the next start, with a note. Closed by hand within 8 s: it stays on.

## After an error
A plugin works on a step after the slicer counts it as done. If it fails, is stopped, or the slicing is canceled meanwhile, the slicing starts from the beginning the next time. (On the desktop the next slicing goes on without the plugin and says nothing.)

## Post-processing scripts
The setting `post_process` runs commands of the system on the finished print file. It can come with a project from anywhere, so the text is shown and has to be agreed to once (`scripts.rs`, `ask_about_scripts`), before saving, sending, or slicing for a Bambu printer. "Go on without it" holds until the app ends. The command gets the settings as `SLIC3R_...` for itself only, can be stopped, and an error stops saving and sending. On Android it runs with `/system/bin/sh`: small commands like `sed` work, programs of a computer do not exist there.

## Errors
Python's texts become plain sentences with the line in the plugin's file (`explain.rs`). Loading: in the list. Script: with the result. Slicing: in the slice event as `plugin`, the text names plugin and line. Print file: saving or sending stops with the sentence, nothing half done is sent.

## Tests
- `cargo test` in `work/orca/src/pluginkit`.
- `python3.14 app/tools/plugin_tests/boot_test.py`: the text Python runs at the start.
- `PluginsTest` in the module `ui`: every page on phone, tablet and Chromebook, typing, fixes, with the real Rust commands.
- `app/tools/plugin_tests/engine.py` with a debug build on the test device: examples, templates, every kind, and the bad ones. Part of a name picks tests.
- `LINUX=1 LIN=<project folder with a Linux build> engine.py`: the harmless ones against the Linux core, in the closed Debian system. Bad plugins run only on the test device, never on the computer of the person who tests.
- `screens.sh`: pictures on the test device.
- `TABLE=file engine.py table` writes the real table of functions; it belongs in `pluginkit/tests/data/api.json` when upstream changes the module.
