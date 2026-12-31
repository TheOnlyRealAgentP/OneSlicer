# Printers in the local network

The Rust crate `orca/src/printers` connects the app to 3D printers. This page says what each printer needs, where that knowledge comes from, and which commands and events the screens use.

**Certain** means: said by the maker's documentation or open source, or measured on a real printer by a public project. **Reported** means: said by others only. Nothing here has been tried by us on a real printer; `[ ]` marks what a real printer has to confirm.

Nothing is sent into the network before a person starts a search or adds a printer. No maker's cloud is used.

## Which connection for which printer

| Printer | Connection | Why |
|---|---|---|
| Creality K2 Plus, K2 Pro, K2, Hi, K1 family, Ender-3 V3, CR-10 SE | `creality` | shows and picks CFS slots, camera, no sign-in |
| The same K2, as a second way | `moonraker` | works on stock firmware, shows the CFS but cannot pick slots |
| Klipper printers (Voron, Sovol, QIDI, Snapmaker U1, opened K1) | `moonraker` | |
| Bambu Lab, with LAN Only Mode and Developer Mode | `bambu` | the way the maker leaves open for other programs |

Written but switched off (cargo feature `later`): OctoPrint, PrusaLink, Duet, Repetier-Server, Elegoo Centauri Carbon 1 and 2, Flashforge, MKS, ESP3D, old Creality Wi-Fi boxes.

## Creality, own interface (`creality`)

| | | |
|---|---|---|
| Search | mDNS: `_services._dns-sd._udp.local` answers with `_Creality-<id>._udp.local`; then `GET /info` for the model | certain [CP] |
| Doors | 80 web and files, 9999 WebSocket, 8000 WebRTC video, 8080 MJPEG video (older K1), 7125 Moonraker, 4408 Fluidd | certain [CP, HA] |
| Newest firmware | 443 instead of 80 and 9999, `/info` names `wssPort` and `videoPort`; own certificate | certain [CP], `[ ]` |
| Sign-in | none | certain [CP] |
| State | JSON over the WebSocket: everything once after `{"method":"get","params":{"ReqPrinterPara":1}}`, then only changes; numbers often as texts. `state` 0 idle, 1 printing, 2 done, 3 failed, 4 stopped, 5 paused, 6 pausing, 7 stopping, 8 resuming, 9 starting | certain [CP, HA recordings of a K1C] |
| Signs of life | both sides send `heart_beat`, the answer is `ok` | certain [CP] |
| Upload | `POST /upload/<name>`, form field `file`, answer contains `OK` | certain [CP, Orca] |
| Folder | K2: `/mnt/UDISK/printer_data/gcodes`, K1: `/usr/data/printer_data/gcodes`; taken from the printer's own list when it has one | certain [K2 config, Orca] |
| Start | `opGcodeFile: "printprt:<path>"` with `enableSelfTest` 0/1 | certain [CP, Orca] |
| Start with CFS | `colorMatch {path, list[{id, type, color, boxId, materialId}]}`, then `multiColorPrint {gcode, enableSelfTest}`. `id` is the filament of the file: T1A to T1D, then T2A | certain [CP, Orca], `[ ]` |
| Pause, go on, stop | `pause` 1/0, `stop` 1. Ignored while the printer checks itself; the app then says so | certain [CP], reported [HA] |
| Heat | `nozzleTempControl`, `bedTempControl {num, val}`, `boxTempControl` (K2 only) | certain [CP] |
| CFS | `boxsInfo.materialBoxs[]`, `type` 0 is a CFS, 1 the spool holder; asked every 30 s | certain [CP], `[ ]` |
| Free room | `spaceInfo` answers `canUseSize` in MB; K1 does not answer | certain [CP] |
| Camera | K2: WebRTC, `POST :8000/call/webrtc_local` with base64 JSON; older K1: MJPEG | certain [CP, HA], `[ ]` |

Traps: a K1C can report `materialStatus` 1 (no filament) for days although all is well, so it only counts in a pause. Progress says 100 during the last minute. K1 printers hang up right after the start order; some without a CFS hang up when asked for one. A print with several colors cannot mix the CFS and the spool holder.

## Moonraker (`moonraker`)

Documentation of Moonraker, all certain. Doors 7125, 4408 (Creality's Fluidd) and 80, tried in this order. Key in `X-Api-Key`, or user and password; most home networks need neither. State over the WebSocket (`printer.objects.subscribe`), upload with SHA-256 and `print=true` in one go, so a damaged file is refused. Search: `_moonraker._tcp.local`.

K2 on stock firmware: Moonraker and Fluidd are built in, certain [Creality FAQ]. The CFS is in the object `box` (`T1` to `T4`, each with `color_value`, `material_type`, `vender`, `remain_len`), the spool holder in `filament_rack`, reported by two projects [HX, BS] `[ ]`. The chamber is heated with `M141` [HX]; `heater_generic chamber_heater` is certain [K2 config]. Slots of other systems are read, too: `lane_data` (AFC), `mmu` (Happy Hare), QIDI Box, Snapmaker U1, all as OrcaSlicer reads them.

## Bambu Lab (`bambu`)

At the printer: Settings, network, LAN Only Mode on, then Developer Mode on. The access code (8 letters and digits) is shown there. Developer Mode cuts the printer off from the maker's cloud and app, and the maker gives no help with it [Bambu blog]. We never pose as Bambu Studio; the numbers of our orders stay out of its range.

| | | |
|---|---|---|
| Search | the printer calls out every 5 s on UDP 2021 (`NOTIFY`, model, serial number, name) | measured [OBN] |
| Doors | 8883 MQTT, 990 FTPS, 6000 pictures (A1, P1), 322 video (others), all TLS | certain [OBA, OBN] |
| Sign-in | user `bblp`, password is the access code | certain |
| Certificate | made by the printer, its name is the serial number; remembered at first use | certain |
| State | topic `device/<serial>/report`; A1 and P1 only send changes; everything after `pushall` | certain |
| Upload | FTPS, encrypted from the first byte; data connection must take up the TLS session | measured [OBN] |
| Start | `project_file` with `Metadata/plate_N.gcode`; needs a sliced `.gcode.3mf` | certain [OBN], address `file:///sdcard/` for A1, P1, X1 reported [HAB] `[ ]` |
| AMS | `ams_mapping`: per filament unit x 4 + slot, -1 for none or the spool holder | certain [Bambu Studio source] |
| Developer Mode off | newer models say so (`fun`, bit 29); the A1 refuses orders with "mqtt message verify failed" | measured [OBN] |

## Safety rules of the crate

Every wait has a limit, everything received has a size limit, unknown fields are skipped. Certificates are remembered at first use; a changed one stops everything until the person agrees to exactly the one shown. A Creality printer that was encrypted once is never spoken to in plain text again. Codes and keys are cut out of every event and error; the two places where a secret is meant to go out are marked (`"secret": true` for a video address).

## Interface

`include/printers.h`: `printers_new(config, event, picture, user)`, `printers_call(hub, command, args)`, `printers_free_text`, `printers_free`. A call returns at once with `{"ok": ...}` or `{"error": {"kind", "text", "hint", "detail", "extra"?}}`. Events come from many threads. `text` and `hint` are fixed English sentences, fit as keys for translation; show both. Config: `{"client": "Name/1.0", "trust_file": "/…/printers.json"}`.

| Command | Arguments | Answer, then events |
|---|---|---|
| `printers.families` | | list with `family`, `title`, `help`, `needs`, `may_need` (build the form from it) |
| `printers.scan` | `seconds`? | `{job}`; `printer_found {job, printer}` (again when more is known), `printer_scan {job, state}` |
| `printers.probe` | `address` | `{job}`; `printer_probe {job, printers}` or `{job, error}` |
| `printers.connect` | `id`, `family` or `host_type`, `address`, `code`?, `serial`?, `key`?, `user`?, `password`? | `{id}`; `printer_link`, `printer_status` |
| `printers.disconnect`, `.status` | `id` | |
| `printers.list` | | all with state |
| `printers.act` | `id`, `action`, … | `{job}`; `printer_reply {id, job, action, ok, error?}` |
| `printers.send` | `id`, `file`, `name`?, `start`, `options`? | `{job}`; `printer_send` |
| `printers.cancel` | `job` | `true` if it was still running |
| `printers.match` | `id`, `filaments: [{material, color, used}]` | `{slots: [id or null, …]}`: same material, nearest color, no slot twice |
| `printers.presets` | `id`, `presets: [{name, material}]` | for each loaded slot `{id, material, color, preset}`; the engine command `printers.take_slots {id}` puts them into the project |
| `printers.camera`, `.camera_stop` | `id`, `fps`? | `{job, id}`; pictures over the picture callback, `printer_camera {id, job, state}` |
| `printers.camera_greet` | `id`, `sdp` | `printer_camera {state: "answer", sdp}` (WebRTC) |
| `printers.trust` | `id`, `port`, `fingerprint` from `error.extra` | connects again |
| `printers.forget`, `.certificates` | `id` | |
| `printers.sleep`, `.wake` | `id`? | app goes to the back or comes to the front, network changed |

Actions: `pause`, `resume`, `stop`, `start {file, options}`, `nozzle {index, degrees}`, `bed {degrees}`, `chamber {degrees}`, `light {on}`, `speed {percent}`, `clear_problem`, `refresh`. Only offer what is in `status.can` (there `pause` includes going on).

Options for printing: `level_bed`, `timelapse`, `check_flow`, `check_vibration`, `check_first_layer`, `plate`, `plate_type`, and `filaments`, one entry for each filament of the project in its order: `{"material": "PLA", "color": "#FF0000", "slot": "1-0"}`; leave `slot` out for filaments the print does not use. `slot` is the `id` from `status.slots`.

```json
printers.connect {"id": "k2", "family": "creality", "address": "192.168.1.20"}
printer_link     {"id": "k2", "state": "online", "info": {"model": "K2 Plus", "name": "…", "serial": "…", "firmware": "…", "web": "…"}}
printer_status   {"id": "k2", "status": {"state": "printing", "stage": "", "job": {"name": "box", "file": "…", "percent": 45.0, "layer": 10, "layers": 100, "elapsed": 200, "left": 300},
                  "nozzles": [{"now": 219.9, "target": 220.0, "max": 350.0}], "bed": {…}, "chamber": {…}, "light": true, "speed": 100,
                  "slots": [{"id": "1-0", "label": "1A", "unit": "CFS", "filled": true, "material": "PLA", "name": "Hyper PLA", "brand": "Creality", "colors": ["#FF0000"], "percent": 80, "active": true, "external": false}],
                  "problems": [{"code": "208", "text": "…", "link": "", "mild": false}], "storage": {"free": 5242880000, "total": null, "missing": false},
                  "camera": "webrtc", "can": ["upload", "start", "pause", "stop", "nozzle", "bed", "slots", …]}}
printers.send    {"id": "k2", "file": "/data/…/box.gcode", "name": "Box.gcode", "start": true, "options": {"filaments": [{"slot": "1-0"}]}}
printer_send     {"id": "k2", "job": 7, "state": "sending", "percent": 12.5, "sent": 1000000, "total": 8000000}
printer_send     {"id": "k2", "job": 7, "state": "done", "file": "Box.gcode", "started": true}
```

Link states: `connecting`, `online`, `waiting` (tries again after `retry_ms`), `refused` (a person has to do something, see `error`), `asleep`. Printer states: `unknown idle preparing printing pausing paused resuming stopping finished stopped failed busy attention offline`. Send states: `connecting sending checking starting done error canceled`; from `starting` on it cannot be canceled. An error with `extra.sent` true means the file is on the printer and only the start is missing.

Error kinds: `unreachable timeout lost secret locked certificate wrong_printer busy full storage not_found refused unsupported protocol file canceled argument internal`.

Android: `INTERNET`, a `WifiManager.MulticastLock` during a search, and from target SDK 37 on the permission `ACCESS_LOCAL_NETWORK`: without it connections simply time out, so check it before showing `unreachable`. The app has to ask whether the bed is empty before `start`.

## In the Android app

`core/src/Printers.cpp` passes all commands above on without the engine lock (`Native.pure`), so they work while the engine slices. A failure comes back as `{"failed": {kind, text, hint, …}}`. Two commands need the engine:

| Command | Arguments | Answer |
|---|---|---|
| `printers.print_info` | `plate`? | `{plate, name, model, seconds, filaments: [{material, color, used, grams?}]}` of the sliced plate; an error if it is not sliced |
| `printers.print_file` | `plate`, `project` | `{file}`: a copy to send, `project: true` makes a `.gcode.3mf` (Bambu Lab). It is deleted when its `printer_send` ends |

`printers/Printers.kt` keeps the state and knows nothing of Android. `PrintersScreen.kt` is the page. `AndroidPrinters.kt` holds the list of printers (codes encrypted with a Keystore key) and the `MulticastLock`. `SendService.kt` is a foreground service of the type `connectedDevice` that runs only while a file is sent: without it Android cuts the network a few seconds after another app is in front. Without the permission `POST_NOTIFICATIONS` it works too, only its notification stays hidden.

`wrongModel` in `Printers.kt` warns when the plate was sliced for another model than the printer says it is. "The filament ran out" is only shown for a mark that came shortly before or in the pause: a K1C keeps it for days, and next to a CFS the spool holder is often empty.

## One-tap print

A download in the Models tab, or a tap on a site's own print button, ends in a panel that only waits for "Print". Nothing here ever starts a printer by itself.

- **Links** (`src/modelsites`, Rust; commands `sites.list`, `.take`, `.trusted`, `.name`, `.notes`): an address is read in one strict way, files come only from the sites' own servers. `sites.take {link}` answers `{do: stay|go|file|tell|ignore, url, text}`.
- **Print buttons** (`ModelPageScript.PRINT`): "EasyPrint" on Printables and "Cloud Slice" on Creality Cloud open the site's own slicer without naming the file. The button that downloads the same file stands beside them and is pressed instead. MakerWorld's "Open in Bambu Handy" cannot be taken over; the app says where "Download 3MF" is. Nothing else in the pages is touched.
- **Flow** (`printers/QuickPrint.kt`): `zip.list` and a choice of parts, `quick.open {paths, names, title}` (a project for this very printer and nozzle keeps its settings and places; everything else gets the present settings, is arranged with 6 mm between the parts, and keeps its colors), `quick.facts` and `sites.notes` (what to say, the worst first; `stop` means there is nothing to print), `slice.start`, `printers.prepare`.
- What becomes of a download ("Put on the plate" or "Get ready to print") is asked once and kept; a chip at the top of the Models page changes it.

## Print station: printing from the web page

A web page cannot speak MQTT over TLS or FTPS, so it does not reach a Bambu Lab printer; Creality's way is not published. A device in the same network takes the finished print file from the page and prints it with what is described above. Crate `src/station`; its page "Print from the web page" is in the main menu, on a phone behind the three dots, in "Find anything" and on the Device tab.

**Which browsers.** The page is `https`, the station `http` at a private address. Chrome allows that after a question to the person: for WebSockets from version 147 (blink-dev, "Local network access restrictions for WebSockets"), on computers and Android. Firefox still blocks it as mixed content (Mozilla bug 2081728, open), WebKit is building it. Tried: Chrome 159 on Linux.

**How it is protected**

| | |
|---|---|
| Off | until switched on, and again after a restart unless "Keep it on". While on: a notification on Android |
| Door | only private addresses, only its own address as `Host`, only our page as `Origin` (`APP_PAGE` in `core/src/AppName.h`), 10 conversations, 4 files at once |
| Pairing | six digits, five minutes, five tries, one web page. SPAKE2: whoever listens or sits in between learns nothing and gets one guess for each try |
| Later | Noise `NNpsk0` (X25519, ChaCha20-Poly1305, SHA-256) with the browser's own key: encrypted, no replay, no clock needed |
| Page sees | name, model, state and slots of the printers. No address, no serial number, no access code |
| File | at most 1 GB, looked at first (a print file? for this model?), deleted before the end is told |
| Start | after the tap on the page, and one on the station: at the first print of each web page, always, or never |
| Stop | only the browser that started a print may pause and stop it |

Keys of the browsers are kept like the printers' codes (`station` in the vault). The messages are in `wire.rs`, the commands `station.*` and their events in `server/mod.rs`; the core passes them on without the engine lock.

**Without a window.** `print-station` for a Raspberry Pi or a home server: `print-station --help`, a service in `src/station/extra`. Tested on x86_64. The arm64 program is built, but **not run yet** on any machine; the service was tried in most of its sandbox, not as a system service.

**Directly from the page** (`direct.rs`): Klipper, if our page is added to `cors_domains` in `moonraker.conf`, and OctoPrint with "Allow Cross Origin Resource Sharing". Neither allows it by itself. PrusaLink offers no such setting.

**Tests.** `cargo test --features "standins program"` in `src/station` (attacks included), `tests/chrome.sh` with a real Chrome in a network of its own, `try-station` and `try-page` to try app and page against each other.

## Stand-ins

`cargo run --features standins --bin standins creality-k2 47000` runs a printer made of code on this computer and prints the arguments for `printers.connect` (from the emulator use the address `10.0.2.2`). Names: `creality-k2 creality-new creality-k1c moonraker-k2 moonraker moonraker-key bambu-a1 bambu-p2s`.

Faults go after the port: `cut_file=N` (the connection breaks after N bytes of a file), `drip=MS` (slow upload), `refuse_start=1`. The program prints each order it gets. In the app the address may name other ports: `10.0.2.2#http=47001,ws=47000,webrtc=47002`. Never press Search on an emulator with a network: its packets can reach the real one. Cut it first (`cmd connectivity airplane-mode enable`).

## Sources

[CP] Creality Print, open source, AGPL-3.0. [Orca] OrcaSlicer, AGPL-3.0. [K2 config] github.com/CrealityOfficial/K2_Series_Klipper, `config/F008*`. [Creality FAQ] forum.creality.com/t/21698. [HA] github.com/3dg1luk43/ha_creality_ws, AGPL-3.0, with recordings of a real K1C. [HX] github.com/prestonbrown/helixscreen, notes on the K2. [BS] github.com/drak42/batch_slicer, MIT. [OBA] github.com/Doridian/OpenBambuAPI. [OBN] github.com/ClusterM/open-bamboo-networking, AGPL-3.0. [HAB] github.com/greghesp/ha-bambulab, MIT. Moonraker: moonraker.readthedocs.io. Android: developer.android.com/privacy-and-security/local-network-permission.
