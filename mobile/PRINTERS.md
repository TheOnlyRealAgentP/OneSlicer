# Printers in the local network

The Rust crate `orca/src/printers` connects the app to 3D printers. This page says what each printer needs, where that knowledge comes from, and which commands and events the screens use.

**Certain** means: said by the maker's documentation or open source, or measured on a real printer by a public project. **Reported** means: said by others only. **Seen** means: seen by us on a real printer; so far that is one K2 Plus with one CFS, firmware 1.1.8.2, on 2027-01-01, see "A real K2 Plus". Everything else has not been tried by us on a real printer; `[ ]` marks what one has to confirm.

Nothing is sent into the network before a person starts a search or adds a printer. No maker's cloud is used.

## Which connection for which printer

| Printer | Connection | Why |
|---|---|---|
| Creality K2 Plus, K2 Pro, K2, Hi, K1 family, Ender-3 V3, CR-10 SE | `creality` | shows and picks CFS slots, camera, no sign-in |
| The same K2, as a second way | `moonraker` | works on stock firmware, shows the CFS but cannot pick slots |
| Klipper printers (Voron, Sovol, QIDI, Snapmaker U1, opened K1) | `moonraker` | |
| Bambu Lab, with LAN Only Mode and Developer Mode | `bambu` | the way the maker leaves open for other programs |
| Prusa MK4, MK3.9, MK3.5, MINI, XL, CORE One | `prusalink` | part of the firmware, described by the maker; nothing about slots |

Written but switched off (cargo feature `later`): OctoPrint, Duet, Repetier-Server, Elegoo Centauri Carbon 1 and 2, Flashforge, MKS, ESP3D, old Creality Wi-Fi boxes.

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
| CFS | `boxsInfo.materialBoxs[]`, `type` 0 is a CFS, 1 the spool holder; asked every 30 s | certain [CP], seen |
| Free room | `spaceInfo` answers `canUseSize` in MB; K1 does not answer, a K2 Plus neither | certain [CP], seen |
| Skip a part | `{"method":"get","params":{"reqPrintObjects":1}}` answers `objects` (Klipper's list as text: `name`, `center`, `polygon`), `excluded_objects`, `current_object`; `set {"excludeObjects": [name]}`. Not the part that is being printed at that moment, and not the last one. Newest software: next line | certain [CP, its device page], `[ ]` |
| Skip, newest software | `features` has `printInfo.objectExclusionInfoFromImage`: `reqExcludeObjectImages` answers `exclude_object_pick_image` (a path; the picture is at `/downloads/pickview/NAME`, 300 x 300, each part's number as color, red the lowest byte), `exclude_object_names`, `excluded_object_ids`, `current_object_id`; `set {"excludeObjectIds": [n]}`. The picture comes out of the print file: `src/marks.rs` puts it in on the way to such a printer | certain [CP, device page and `GCode/Thumbnails.hpp`, `GCodeProcessor.cpp`], `[ ]` |
| Camera | K2: WebRTC, `POST :8000/call/webrtc_local` with base64 JSON; older K1: MJPEG | certain [CP, HA], K2 seen |

Traps: a K1C can report `materialStatus` 1 (no filament) for days although all is well, so it only counts in a pause. Progress says 100 during the last minute. K1 printers hang up right after the start order; some without a CFS hang up when asked for one. A print with several colors cannot mix the CFS and the spool holder.

### A real K2 Plus

Firmware 1.1.8.2, one CFS with four spools that a person had set. Nothing was printed, sent, heated or fed. Its answers, with other names and numbers, are the stand-in `creality-real`.

| | |
|---|---|
| Found | by the search, with its model; `/info` names `wssPort` and `videoPort` 443, and the plain doors 80, 9999 and 8000 are open all the same |
| State, slots, humidity, temperature | right, without an error |
| Free room | `spaceInfo` is never answered; nobody waits for it any more |
| How much is on a spool | says `percent` 100 for spools set by hand (`state` 1). Its Moonraker says `remain_len` 0 and `vender` unknown for the same ones. So percent counts only with `state` 2, as Creality's own page does it `[ ]` (no spool with a chip was there) |
| Writing a slot | `modifyMaterial` for 1D, color and then "Panchroma PLA Matte" (`P1003`), each put back. It tells all slots by itself after 0.11 to 0.19 s, then `materialState` for this one, then all slots once more after 0.7 to 0.8 s. Nothing else changed: 103 fields of its own interface and 165 of its Moonraker were the same afterwards. After a restart, during a print, over a tag, and for the spool holder: not tried `[ ]` |
| Spool holder | `state` 1 without a material when nobody has set it: unknown |
| `boxConfig` | `autoRefill`, `cAutoFeed`, `cAutoUpdateFilament`, `cSelfTest`: all go back as they came. Switching it was not tried `[ ]` |
| Light, timelapse (`videoElapse`) | confirmed after less than 0.2 s |
| Fans | `gcodeCmd: "M106 P0 S77"` (part), `P1` (case), `P2` (side), shown in `modelFanPct`, `caseFanPct`, `auxiliaryFanPct` after less than half a second |
| Home | `autohome: "X Y"`, 11 s, `deviceState` 7 meanwhile; the position it tells during that is nonsense. Z was not tried: its configuration has `g28_ext_temp` 140, so it may heat `[ ]` |
| Move | `setPosition: "X-10 F3000"`, `"Z10 F600"`: by so many millimeters, not to a place; Z up means the plate goes away from the nozzle. Two orders are done one after the other. For a moment it tells 0/0/0 |
| Stop without a print | not sent: its configuration runs the macro for the end of a print |
| Camera | `POST :8000/call/webrtc_local`, answer after 0.2 s, first picture 1 s after the greeting, H.264, 1920 x 1080, 16 pictures a second. It needs the light |
| Also told | Z offset, pressure advance, flow, limits of speed and acceleration, files, history, timelapse videos |
| Moonraker on 7125 | open without a key; macros, bed mesh, configuration, `box` with a `map` of the slots. Only read |

**How much it flushes at a change of filament** comes from the print file: after a print, its Moonraker tells the `flush_volumes_matrix` and `flush_multiplier` of that file, and the maker's public `metadata.py` reads both out of it. How that becomes a length happens in a closed module, `[ ]`. The macro `M8200` has one step for each letter (P, C, R, L with `I<slot>`, W, F, O); `L I0` becomes `TNN=T1A`.

Open: whether the slots chosen at the start (`colorMatch`) also count for `M8200 L I0`. The printer keeps a `map` (`T1A` to `T1A` and so on, in the object `box`), which speaks for it, but nobody has tried it. Until then, for such a file: filament 1 in slot 1A, filament 2 in 1B.

The program for this is `src/bin/one-printer.rs`: it can only send what is on its list, and never starts, sends, stops or deletes anything. Slots: only 1D, only two filaments and two colors, each time with `--may slot-1d`, and it does not end before the slot is as it was.

## Moonraker (`moonraker`)

Documentation of Moonraker, all certain. Doors 7125, 4408 (Creality's Fluidd) and 80, tried in this order. Key in `X-Api-Key`, or user and password; most home networks need neither. State over the WebSocket (`printer.objects.subscribe`), upload with SHA-256 and `print=true` in one go, so a damaged file is refused. Search: `_moonraker._tcp.local`.

K2 on stock firmware: Moonraker and Fluidd are built in, certain [Creality FAQ]. The CFS is in the object `box` (`T1` to `T4`, each with `color_value`, `material_type`, `vender`, `remain_len`), the spool holder in `filament_rack`, reported by two projects [HX, BS] `[ ]`. The chamber is heated with `M141` [HX]; `heater_generic chamber_heater` is certain [K2 config]. **Skip a part**: Klipper's `exclude_object` with `objects`, `excluded_objects`, `current_object`, order `EXCLUDE_OBJECT NAME=...`, certain [Klipper, `docs/Exclude_Object.md`]; needs the section `[exclude_object]` in printer.cfg.

**Prints of other programs** (0.17): Klipper only calls its own files prints. What OctoPrint or another program sends it line by line shows as `idle_timeout.state` "Printing" while `print_stats.state` is "standby", "complete", "cancelled" or "error" [Klipper, `idle_timeout.py`]. That is `busy` here: no move, no new print. Our own moves say the same for their time and half a second more. They are told apart by `gcode_move.gcode_position`: after each order from here Klipper names the place where it ends, and as long as nobody else orders a move it stays that, also on an axis that is slower than it was told to. `toolhead.print_time` minus `estimated_print_time` says how long it still moves. While it only heats, Klipper says nothing: then a target that is not from here leads to the question `{"ask": "nothing_prints"}`. `tests/alone.rs`.

Slots of other systems are read, too: `lane_data` (AFC), `mmu` (Happy Hare), QIDI Box, Snapmaker U1, all as OrcaSlicer reads them.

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
| Skip a part | `print.skip_objects {"obj_list": [numbers]}`, skipped ones in `s_obj`. Only when bit 49 of `fun` is set, at most 64 parts, `label_object_enabled` in the file | certain [BS2, OBA] `[ ]` |
| Developer Mode off | newer models say so (`fun`, bit 29); the A1 refuses orders with "mqtt message verify failed" | measured [OBN] |

## What each printer lets a program do {#controls}

For the page "Device". Only what works inside the home network: no maker's cloud, nothing that gets around a maker's lock.

**S** seen by us on a real K2 Plus (1.1.8.2). **D** documented by the maker or the project. **O** known from open source (Creality Print's page, OrcaSlicer, elegoo-link). **G** a line of G-code, if the firmware knows it. **have** the crate does it. **–** no order found. **?** not checked. Only S was tried on a real printer.

| | Creality, own | Klipper (Moonraker) | Bambu Lab, Developer Mode | PrusaLink | OctoPrint | Repetier-Server | Marlin on a cable |
|---|---|---|---|---|---|---|---|
| Camera | S have (K2: WebRTC), O have (K1: pictures) | D have, one of several | O have (A1, P1: pictures; others RTSP, not shown) | D, only with a small computer | D have | D have | – |
| Light | S have | D, named differently by each printer | O have | – | G | G | G |
| Home X/Y, move | S | D have | O | – | D | G | G have |
| Home Z | O, may heat | D have | O | – | D | G | G have |
| Nozzle, bed, chamber | O have | D have | O have | – | D have | D have | G have, no chamber |
| Fans by name | S | D | O | – | G | D | G |
| Load, unload | O | D, by macro | O | – | D (extrude) | G | G |
| Speed | O have | D have | O have, four steps | – | D have | D have | G have |
| Flow | told S, no order | D | – | – | D | D | G |
| Z offset while printing | told S, no order | D | – | – | G | D | G |
| Pressure advance | told S, no order | D | O, per filament | – | G | G | G |
| Limits of speed and acceleration | told S, no order | D | – | – | G | G | G |
| Retraction | – | D, if set up | – | – | G | G | G |
| Skip a part | O have | D have | O have | – | – | – | – |
| Files on the printer | S (read) | D | O | D | D | D | G |
| Print again | O | D | O | D | D | D | G |
| Macros, console | O (one line) | D | O (one line) | – | D | D | G |
| Bed mesh | by its Moonraker | D have | – | – | G | G | G |
| Own calibration | O | D | O | – | G | G | G |
| Unit: load, unload, dry, read again | O | O | O | – | – | – | – |
| Say what hangs in a slot | S have | O, Happy Hare and AFC | O | – | – | – | – |
| Refill | O have | O | O have | – | – | – | – |
| Timelapse | S | ? | O have | – | D | ? | – |
| Sounds | – | D, by macro | O | – | G | G | G |
| Power off | – | D | – | – | by plug-in | D | G |
| Version | S have | D have | O have | D have | G | ? | G have |

Elegoo Centauri Carbon 1 (SDCP **D**, elegoo-link **O**): camera and timelapse, files, history D; move, home, heat, chamber, three fans, speed O; light ?. Centauri Carbon 2 (elegoo-link, LAN Only Mode): move, home, heat, fans, speed, refill, Canvas O. Flashforge: upload and start O, the rest as our crate has it, `[ ]`. Duet: everything by G, its own description was not read again. MKS and ESP3D: the same lines as Marlin.

A K2's Moonraker answers without a key; what the maker's own interface only tells (flow, Z offset, pressure advance, limits) may be set there. Not tried.

## By hand {#hands}

`hands.rs` has the rules, the same for every printer, and `session.rs` applies them before any order goes out. The families only know the words.

- **One switch:** `BY_HAND` in `hands.rs`. `false` takes moving, heating, feeding, tuning, typing and the emergency stop out of the app and the web page; fans, light, files and "Move by hand" as it was in 0.16 stay. `status.by_hand` says it.
- **Emergency stop:** past the queue and the connection that is busy, `Session::emergency`. The button is part of the title line of "Control" (`Title` in `Hands.kt`, `.desk > .stop` on the page), which stays at the top of the screen while there is something of "Control" to see; nothing that has scrolled under that line can be pressed through it. Klipper: `POST /printer/emergency_stop` on a connection of its own. Cable: `M112` before the next word, at most 20 ms later. It is sent again every 0.2 s until the printer has confirmed it, for a minute at most. `printer_stop {id, job, state}`: `sent`, `stopped` (the printer has said so), `silent` (5 s without an answer). Whatever was ordered before it and still waits is thrown away. A typed `M112` takes the same way. No order for it is known for Creality, Bambu Lab and PrusaLink: `printers.desk` has `no_stop`, a sentence that stands there from the beginning.
- What moves, heats or feeds and had to wait for more than 2 s behind another order is refused (`STALE`). From a web page: what comes more than 3 s later than usual (`Mail::on_time`); the page tells its two clocks with each order, and one of them may stand still or be set.
- Nothing goes out while somebody else uses the printer, also when it can't be told for sure: see "Moonraker" and "Marlin on a USB cable". The answer to `{"ask": "nothing_prints"}` is the same order with `"nothing_prints": true`.
- A heater gets no more than the printer says it stands, else 400, 150 and 100 °C for nozzle, bed and chamber.
- Nothing moves while the printer works, pauses, homes or is not known to be free. A print keeps the heat it was sliced with, also while it is paused.
- Nozzle and plate come closer only when the printer has found its height (Z is homed), and never below 0. A printer that does not tell its height is only trusted when it stops at its own ends (Bambu Lab, with `M211` in the order).
- Away from each other is always allowed, at most 50 mm at once: after a print that went wrong that comes first.
- The smaller room counts: what the printer tells, and what the slicer knows of it (`own`).
- The height of a running print changes by 0.1 mm at most, by 0.5 mm in all towards the plate and by 2 mm away from it. Without a print it is not changed.
- Klipper gets the place where a step ends, not the step: two devices that touch at the same moment want the same place. Creality only knows steps (`setPosition`); there two touches on two devices within the same moment would add up.
- Heat that was switched on from here goes off again after 30 minutes without a touch (`warm.rs`, `printers.heat_off {minutes}`, 0: never). Each heater is watched by itself, from before the order goes out, so an answer that comes late or never doesn't matter (a clear no ends it, without an answer it is waited for 3 minutes). It is ours as long as its target is the one that was ordered here. Heat that somebody set at the printer or from another device, and that of a print, is left alone. When the time is over the order to cool is repeated every 6 s until the printer says that it is off, but never while it works: then it waits. After three tries, or when the printer can't be reached for a minute, a person is told. The time goes on while the device sleeps. It only works while the connection is there, so `printers.sleep` leaves such a printer connected until it is off; `status.warm` has the seconds that are left, `status.heat_off` the minutes. The time runs in the hub, so for a web page it runs at the station: a closed page leaves nothing hot.
- `printers.leave` when the program is closed, and the same before a printer is removed or gets another address: every heater that was switched on from here goes off, in 5 seconds at most. `{hot: [id]}` names the printers that did not answer.
- The real safety is what the printer does by itself, `status.own_off` (`own_off.rs`): seconds, 0: it does not, `null`: it does not say. Klipper: `idle_timeout`, 600 s unless changed, and only when its G-code really switches the heaters off. Marlin: `M85`; `M86` does not count, because a hot plate alone stays on with it. **Creality K1, K2 and Hi: never.** Their published `printer.cfg` has 99999999 seconds, and so had a real K2 Plus. Bambu Lab: not known.
- A typed line is looked at first (`effects`): whatever moves, heats, changes how the printer counts its place (`G92`, `G20`, `SET_GCODE_OFFSET`), saves, prints, stops or is not known is named, and goes out only with `yes: true`. Without it the error has `extra: {"ask": true}` and the sentence for the question. While something is printed only a short list of harmless words goes out, and those that pause or end the print. `M104 S0` is not harmless then.
- The app and the web page ask whether the plate is empty, and again after every print (`printers.desk`: `in_use`, also for one from the card or of another program) and five minutes after the last move from here, by two clocks: a print may have come and gone while the device slept. They ask once before heating without a print.
- A light on a Klipper printer is known by whole words (`lamp`): `caselight`, `led_strip`, not `psu_enabled` or `flight_mode`.
- A web page may do all this only when "Control the printer" is switched on at the print station (`station.hands`). The pages hear of that at once. `station.state` has `let_in`, a sentence that names the connected web pages. Typed lines never come from a web page.

### Filament by hand

`feed.rs` has the rules. Nothing is fed while the printer works. What is loaded has to be known, because the printer heats by it: an unknown filament and one without temperatures are refused. Two filaments never meet: a CFS has to be unloaded first, an AMS changes by itself. The spool holder is loaded at the printer. Each of the orders is asked about every time. They heat, so the 30 minutes count for them, too.

| | Creality, own (CFS) | Bambu Lab (AMS) |
|---|---|---|
| Load, unload | `feedInOrOut {boxId, materialId, isFeed}`; `feedState` 1, 2, 4, 101–107 loads, 11–13, 111–113 unloads: **O** | `ams_change_filament`, unloading with `slot_id` and `target` 255: **O** |
| Read the tag | `refreshBox {boxId, materialId}`: **O** | `ams_get_rfid {ams_id, slot_id}`: **O** |
| Dry | – (a CFS 2 can, `dryBox`; how its two halves are meant is not clear) | `ams_filament_drying`, AMS 2 Pro and AMS HT: **O** |

**None of these was ever sent to a real printer.** `dry.rs` has the temperatures, taken from OrcaSlicer's filament profiles. The most sensitive spool in a unit decides, and an unknown one counts as PLA. Printers with two nozzles get no loading, because nobody has looked at which unit feeds which nozzle. Klipper with Happy Hare or AFC, and Marlin: not yet.

| | Creality, own | Klipper | Bambu Lab | Marlin on a cable |
|---|---|---|---|---|
| Move, home | `setPosition`, `autohome`: **S** | `G1` between `SAVE_GCODE_STATE` and `RESTORE`, `G28`: **D** | `gcode_line` with its ends on, or `xyz_ctrl` and `back_to_center` where bits 38 and 32 of `fun` say so: **O** | `G1`, `G28`, then `M114` |
| Fans | `M106 P0` to `P2`: **S** | `M106`, `SET_FAN_SPEED`; Creality's pins `M106 P0` to `P2` | `M106 P1` to `P3`, or `set_fan`: **O** | `M106` |
| Light | have | an `output_pin` or `led` that is called like one | have | – |
| Flow, height, pressure advance, limits | told, no order known | `M221`, `SET_GCODE_OFFSET Z_ADJUST`, `SET_PRESSURE_ADVANCE`, `SET_VELOCITY_LIMIT`: **D** | – | `M221`, `M290` where the board says so |
| Emergency stop | no order found | `/printer/emergency_stop`, never as a line: it would wait its turn | no order found | `M112` without a number |
| Console | not tried | have | – | have |

Only Creality's own way was tried on a real printer. `desk.rs` has the groups of the page "Device" and their words, for the app and the web page.

| Command | Arguments | Answer |
|---|---|---|
| `printers.desk` | `id`, `mode`: `easy`, `intermediate`, `pro` | `{groups: [{id, title, line, open, off, note}], missing, no_stop, in_use, cool, ask_heat, ask_feed: {load, unload, reread}, dry: [{unit, on, line, ask, off}]}` |
| `printers.cool` | `id` | `{job}`, then `printer_heat {id, job, off, error}`: every heater off. `later: true, text`: it works right now, and goes off as soon as it stands still. With `due: true` from the clock: `off: true` when the printer says that it is off (`wanted`: a person had asked for it), `off: false` with an `error` when it doesn't. With `removed: true`: a printer that was removed may still be hot |
| `printers.touch` | `id` | somebody is there: the time begins anew |
| `printers.heat_off` | `minutes`? | `{minutes}` |
| `printers.leave` | | `{hot: [id]}`; waits up to 5 s |
| `printers.records` | `id` | `{job}`, then `printer_records {files, prints, films, more, error}`: each a list, the newest first, at most 300, or `null` when the printer keeps none. An entry has `name`, `path`, `when`, `bytes`, `seconds`, `millimeters`, `grams`, `finished`. Only read |

New actions: `fan {fan, percent}`, `flow {percent}`, `offset {mm}`, `advance {value}`, `limits {acceleration?, velocity?}`, `emergency`, `line {text, yes?}`, `load {slot}`, `unload`, `reread {slot}`, `dry {unit, on}`; `move` takes `own: [[low, high], …]` for the three axes. New in the status: `axes {at, homed, range, home_heats}`, `fans`, `tune`, `warm`, `heat_off`, `own_off`.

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
| `printers.presets` | `id`, `presets: [{name, material}]`, `hidden`?: those the person has not switched on; taken when one is called like the spool, or when there is no other of the material | for each slot that is not empty `{id, label, filled, material, name, color, preset}`; the engine commands `printers.loaded_slots {id}` and `printers.take_slots {id, slots}` show them and put them into the project |
| `printers.units` | `model`, `current` | what this printer can have (`offers`), what its presets say (`has`), and what the connected printer of these presets has told (`id`, `seen` with the question for the person) |
| `printers.unit_plan` | `model`, `with: "cfs*1"` | what the choice brings with it: `trouble`, `model` of the presets, `slots`, `labels`, `order`, `why`, `settings` |
| `printers.unit_check` | `id` or `places`, `filaments`, `chosen`, `rest` | for each filament the words about its slot, with a weight: `note`, `care`, `ask` (only after a yes), `stop` |
| `printers.unit_changed` | `id`, `before` | what hangs in the slots now instead of what was taken over |
| `printers.camera`, `.camera_stop` | `id`, `fps`? | `{job, id}`; pictures over the picture callback, `printer_camera {id, job, state}` |
| `printers.camera_greet` | `id`, `sdp` | `printer_camera {state: "answer", sdp}` (WebRTC) |
| `printers.parts` | `id` | `{job}`, then `printer_parts {id, job, parts: [{id, name, outlines}], area, now}` or `error` |
| `printers.queue` | | `{kept, timed, waiting: [{id, name, printer, facts, options, at, trouble, job, from}], next: {printer: id}}`; the event `queue` has the same |
| `printers.queue_add` | `file`, `name`, `printers`: ids, `options`?, `about`?, `from`? | the new ids; the file is copied |
| `printers.queue_start` | `id`, `empty: true`, `printer`?, `options`? | `{job}`; `printer_send` with `queue: id` |
| `printers.queue_move`, `_remove`, `_change` | `id`; `to`; `printer`?, `options`? | |
| `printers.queue_times` | `on` | allows starts at a set time |
| `printers.queue_time` | `id`, `at` (seconds since 1970) and `empty: true`; without `at` it is taken back | |
| `printers.journal`, `_told` | `mark`, `change` | prints the app has not written down yet; the event `print` tells each change |
| `printers.spoolman` | | `{address, printer, version}` of the person's Spoolman |
| `printers.spoolman_set` | `address` or `printer`: id; neither: forget it | `{job}`; `spoolman {job, state: "set", …}` or `"error"`; only kept when a Spoolman answers |
| `printers.spoolman_sync` | `owed: [{spool, spoolman, grams, set?, registered?}]`, `fresh`?, `who`? | `{job}`; `spoolman {job, who, state}` with `told {spool, grams}`, `gone {spool, grams}`, `refused {spool, error}`, then `done {spools, currency, version}` or `error` |
| `printers.spoolman_heard` | `spool`, `grams`, `who`? | what was `told` is written down in "My spools" |
| `printers.fill` | `id`, `slot`, `spool: {id, brand, name, material, color, preset}`, `yes`?: the `number` of the question | `{job}`; `printer_fill {id, job, slot, state}` with `ask {lines, number, name}` (nothing was written), `done {text, back}` or `error` |
| `printers.tag` | `message` or `memory`, base64 | what stands on the tag: `{format, brand, material, name, colors, temps, bed, full, left, empty, density, diameter, gtin}`, or null |
| `printers.setting` | `spool: {brand, name, material}`, `presets`, `hidden` | `{preset, fresh, exact}`; the engine command `printers.setting_for {brand, name, material}` asks it with the presets of the chosen printer |
| `printers.fill_back`, `.fill_again` | `id`, `slot` | the same: what the printer said before; the same spool once more after the printer has forgotten it |
| `printers.fill_forget` | `id`, `slot` | `true`; it stays as the printer says |
| `printers.trust` | `id`, `port`, `fingerprint` from `error.extra` | connects again |
| `printers.forget`, `.certificates` | `id` | |
| `printers.sleep`, `.wake` | `id`? | app goes to the back or comes to the front, network changed |

Actions: `pause`, `resume`, `stop`, `start {file, options}`, `nozzle {index, degrees}`, `bed {degrees}`, `chamber {degrees}`, `light {on}`, `speed {percent}`, `clear_problem`, `skip {parts: [ids]}`, `spool {spool: number or null}`, `refresh`. Only offer what is in `status.can` (there `pause` includes going on).

Options for printing: `level_bed`, `timelapse`, `check_flow`, `check_vibration`, `check_first_layer`, `plate`, `plate_type`, and `filaments`, one entry for each filament of the project in its order: `{"material": "PLA", "color": "#FF0000", "slot": "1-0"}`; leave `slot` out for filaments the print does not use. `slot` is the `id` from `status.slots`. `spool`: see Spoolman.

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

## Skip a part

A part came loose: the person taps it in a picture of the plate, says yes, and the printer goes on with the rest. `src/objects.rs` (also taken into the page and the station), `src/parts.rs`, `SkipDialog.kt`, `web/pagekit/src/skipping.rs`.

- **The right one.** What is tapped goes back with the printer's own name or number, never with ours. Klipper and Creality tell names and outlines. Bambu Lab only knows numbers: names and a picture in which each part has its number as color are in the print file. It is read when we send it, else fetched from the printer (at the top or in `cache/`). A file counts only if its number of layers is that of the running print and its two lists of numbers agree. Two different files of one name, or several plates and no word which one prints: then nothing is offered, and that is said. Measured on real slices (two copies, two plates): each number prints where the picture shows it.
- **Never the last one.** Checked in the picture, in the station and once more right before the order.
- **Without names** ("Exclude objects" is off, or sliced elsewhere) there is a sentence instead of a picture. Of 3104 pairs of a Klipper printer and a process in the program's presets 2431 have it on; Bambu Lab files always have it.
- **Creality depends on the firmware.** The orders are certain [CP, its device page], but not which firmware knows them, and nothing was tried on a real K2 Plus. Only the newest says it by itself (`features`). With any other `can` has `may_skip` instead of `skip`: a sentence that it depends on the firmware, and a button "Ask the printer". It is asked only then, because old software may not know the question. No answer: neither is offered for this print.
- A part is out only when the printer says so.
- `status.parts` is `{count, skipped, now}`; `count` is null as long as only the file would know. `can` has `skip` while there is something to choose from.
- Page: through the station only for the print of that browser; directly for Klipper. OctoPrint has it only with a plugin: not offered.

## Queue, set times, journal

`src/queue.rs`, `QueuePanel.kt`, `web/pagekit/src/queueing.rs`.

- A print in the queue has its own copy of the file, in `prints/queue` of the data folder: at most 100 prints and 4 GB. It waits for one printer or for any that takes such a file. "On several printers" makes one for each and asks about each.
- **Nothing starts without the word that the plate is empty**, said for exactly this print and printer: `queue_start` and `queue_time` refuse without `empty: true`.
- **At a set time** only after somebody has allowed it (off from the start), at most seven days ahead, one print for each printer. The time is taken back, with the reason, as soon as the plate may not be empty any more: something was printed, another print is shown, the filament in a needed slot is another one, the printer was away for more than ten minutes, or the program was closed. More than 15 minutes late: not started. The person's word is worth only what was true when it was said.
- For that time the program has to live: on Android `SendService` stays in front with a notification and keeps the device awake; on Linux closing the window asks first.
- Through the station a browser sees everything that waits and changes only what it has put there. While the station still asks before its prints, it can't set a time. Directly on Klipper and OctoPrint the page has no queue.

**Journal** (`src/journal.rs`, `prints/journal.json`): every print that starts from here is written down first, with a mark of 32 random hex digits (also in `printer_send`), what the file says about itself (`src/facts.rs`: time, layers, parts, filaments with grams), how far it was, which parts were skipped, and how it ended. A print of a web page also has `from`, and the page asks the station for its own (`Prints`). The app takes it into its history and says so. An entry goes when the print is over and the app has it, at the latest after 31 days; never more than 200. No address, no code, no key is in it. After a time without a connection the printer decides: the same file shown as finished or stopped counts, anything else is "unknown".

## Spoolman

The person's own server for spools. `src/spoolman.rs` (what is asked and what the answers mean; also taken into the page and the station), `src/hub/spools.rs`, `Spoolman.kt`, `SpoolmanDialog.kt`, `web/pagekit/src/spoolman_box.rs`. What it means for "My spools": `lookkit/src/spoolman.rs`.

**Where.** The address is typed in by the person and never searched for; a name counts only if it leads to an address inside a network (`is_home`, checked at each connection). Or through a connected Klipper printer whose Moonraker has `[spoolman]` (`server.spoolman.proxy`, second form of the answer, the first is understood). There is no way for a Spoolman behind a password. The address is kept in `prints/spoolman.json`; nothing secret is in it.

**What is asked.** `GET /api/v1/info`, `/spool/ID`, `/spool?allow_archived=true&sort=id:asc&limit=200&offset=N`, `/setting/currency`; `PUT /spool/ID/use {"use_weight"}`; `PATCH /spool/ID {"initial_weight"}`. Only reports and the weight of a full spool are written, never anything else.

**Tried with the real program**: Spoolman 0.27.1 (MIT, github.com/Donkie/Spoolman, commit ff8efd5, checksum of the release checked), on this computer, cut off from every network. `tests/spoolman.rs` runs the same tests against the stand-in and, with `SPOOLMAN_REAL=http://127.0.0.1:7912`, against the real one; so the stand-in counts like it. Certain from that:

| Case | What Spoolman does | What we do |
|---|---|---|
| Used is always told as a difference (`use`), also less than nothing | adds or takes it off | so other programs can report at the same time |
| More is given back than was ever used | stops at 0 used, says nothing about the rest | when somebody weighed the spool (`set`), `initial_weight` is raised, as Spoolman's own weighing (`measure`) does it; in two steps, each told by itself |
| Used beyond the end: 1200 of 1000 | shows 0 left; 200 given back is still 0 left | after weighing the goal is worked out from what it shows. After a failed print it is not: what comes back was never there |
| A spool without a weight | `use` works, there is no "left", `measure` is refused (400) | used grams are told; a weight by hand has no place there and is not owed for ever |
| A spool was put away | is only in the list with `allow_archived=true`; `use` works | the list is asked for with them |
| A spool was deleted | 404, and **the next new spool gets the same number** when it was the highest one (SQLite without AUTOINCREMENT) | `registered` goes along with each number. Another date is another spool: nothing is told to it, and the old one is `gone` |
| A web page asks | no CORS headers unless `SPOOLMAN_CORS_ORIGIN` is set | the page asks through the station or Moonraker |

**Nothing counts twice.** Every change is written down before it goes out, with the number as it was before. If the answer gets lost, the spool is read first: is the number nearer to the one before or to the one after? What has arrived is kept until the app says `spoolman_heard`; until then the same asker gets `busy`, because what it owes was worked out before. After a restart (`fresh`) it is told again, not reported again. If the file cannot be written, nothing goes out.

**Who reports a print:** the device that runs it, or the printer. `status.spool` is `{id, connected}` when Moonraker reports by itself; the print then has `reported_by: "moonraker"` in the journal if a spool was chosen at its start. Before a print with one filament the option `spool` says which one (number, or null for one that Spoolman does not know, so that the one before does not pay for it); it is set before the file is sent and shown in the dialog. Moonraker counts all filaments of a print on its one spool. A print for a web page is reported by the station's app (`reported_by: "station"`), or by the page when the station has no list of spools (`print-station`).

The page: `Spools`, `Heard` and `Prints` in `wire.rs`; the station passes on trimmed spools, without the person's own fields. Directly on Klipper the page keeps its open changes in its own storage.

Not there: OctoPrint's plugin for Spoolman, the length instead of the weight, new spools written into Spoolman from here.

## Filament units: AMS, CFS, MMU3 and the others

`units.rs` is the one table: slots, how many go together at which printer, presets, what is told and what can be chosen. `joining.rs` has the words about a filament and its slot, `pick.rs` the proposal. The three files need nothing else, so the station, the page and the wiki take them in (`#[path]`, `wiki/build/build.rs`). The wiki page "Filament units" shows the table.

**Which spool hangs in a slot** (`fill.rs`, `hub/fill.rs`). The printer has a list of its own (`reqMaterials`, 101 filaments on a K2 Plus, nearly half a megabyte, asked for once when it is needed). `closest` finds the entry for a spool by its words, whatever their order: the same one is written without a question; else the likeliest of the brand or the plain one of the material is shown, and a person has to agree to exactly that number. Not while the printer works, not into an empty slot, and over a tag only after a question. Only what the printer shows afterwards counts as done. `slots.json` in the folder of the hub keeps what was told and what was there before: with it the slot in the status has `mine` (the preset of the spool is used, also when the printer only knows "Generic PLA") or `lost` (the printer says something else by now).

**The tag of a spool** (`tag.rs`, command `printers.tag {message | memory}`: base64 of the NDEF message, or of the memory from the first page for users). Read: OpenPrintTag (CBOR, MIT, its own examples are the test), OpenSpool (JSON), TigerTag (fixed places; brands, materials and looks in `tag/tigertag.txt` out of its CC0 lists). Not read: Bambu Lab and Creality, whose tags are encrypted with keys they have not published; those of Anycubic, Elegoo, QIDI and Snapmaker `[ ]`. The number of the chip (UID) is shown by every tag without a key: "My spools" keeps it with the spool, and the second scan asks nothing. `printers.setting_for` finds our own setting for what the tag says. Android only (`AndroidTags.kt`, reader mode while the box is open, nothing is ever written). Not tried with a real tag `[ ]`.

**How a printer learns the slot of a filament**

| | How | Source |
|---|---|---|
| AMS, AMS lite, AMS 2 Pro, AMS HT | `ams_mapping`, `ams_mapping2` with the start | certain [BS2] |
| CFS and its relatives | `colorMatch` before `multiColorPrint` | certain [CP] |
| Happy Hare | `MMU_TTG_MAP MAP=…` before the start, read back from `mmu.ttg_map` | certain [its source, v3.4 and main] |
| QIDI Box | `SAVE_VARIABLE` of `value_tN` and `enable_box`, read back | certain [Orca, `QidiPrinterAgent.cpp`] |
| AFC | the number of the tool in the file. `lane_data` is already in that order | certain [its source, `send_lane_data`] |
| Prusa MMU3, INDX, XL | the number of the tool in the file. PrusaLink has no field for it | certain [PrusaLink description, firmware 9.2] |
| Snapmaker U1, Anycubic, Elegoo, Flashforge | at the printer | |

Happy Hare and QIDI keep the choice for the next print, as they do when it is made on their own screens. When the printer does not show the right slots after the order, nothing is started.

**Prusa.** A start over PrusaLink skips the questions "if able" (`PreviewSkipIfAble::all`). With several filaments that means: every filament fits the slot of the same number by material and nozzle. If not, the printer waits at its list and PrusaLink says `ATTENTION`. Colors are not compared. The number in `/api/version` (`printer`: "7.10.0") is the model; INDX printers have their own. How many tools they have is not told.

**Refilling** is a setting of the printer: `print_option` with `auto_switch_filament` (bit 18 of `cfg`, bit 10 of the older `home_flag`), and `boxConfig.autoRefill`. A CFS takes all of its settings at once, so the others go back as they were read. Only the person switches it.

**Drying** is shown, and can be started and stopped in an AMS 2 Pro and an AMS HT ("Filament by hand"). Nobody has tried that on a real one.

**The order of the filaments** (`filaments.order` in `core/src/Filaments.cpp`): a copy at the end and "Merge with" move the paint. All other numbers are written down before and set again, because that command leaves some of them wrong: settings of parts, a second change to the same filament at a height, the order on the first layer.

**Tests.** `tests/units.rs` with eight more stand-ins, `core/tests/scripts/units.steps` and `filament_order.steps`. No real unit was tried.

## Marlin on a USB cable

Family `usb`. `src/marlin.rs` (the conversation, without cable and clock; the page takes it, too), `src/cable/` (serial port of Linux, USB device of Android, the chips), `src/family/usb.rs` (the print from this device), `UsbCables.kt`, `web/pagekit/src/cable.rs`.

- `printers.ports` (Linux): `[{address, name}]`, out of the system's lists; nothing is opened. `printers.connect {"family": "usb", "address": "/dev/serial/by-id/…"}`. On Android the address is `usb:1a86:7523` (`/2` for a second one of the same sort); before each connection the app hands over the open device with `printers.give_cable {address, fd}`; Rust uses a copy of the descriptor.
- Speed: found by asking, 115200 first, then 250000 and others; the one that worked comes first the next time. Opening the port restarts most boards, as on every computer.
- **Certain, from Marlin's source** (2.1.2.5, `queue.cpp`): `N5 G1 X1*83`; the checksum is XOR over everything before the last `*`; a wrong one gets `Error:…, Last Line: 4`, `Resend: 5`, `ok`, and what is on its way is thrown away. The last line or the one before it once more is dropped **without any answer**. So a line whose `ok` never came is not sent again: `M105` goes out with the next number, and the board's answer tells what is missing.
- **Nothing beside a print from the card** (0.17): the board is asked with `M27` every 5 s, before every order that moves, heats or cools, and before the first line of a print; before an order with number and checksum. "SD printing byte 2134/815234" with a place that moves, and "SD print paused": `busy`, orders are refused. **Marlin 1.0 says "SD printing byte" as long as a card is in, whether or not it prints** [`getStatus()` in `cardreader.cpp`, branch 1.0.x, found by the second reading]: 0/0 is free; the same place for 4 s is free when it is the end and everything is cold, else a question. "Not SD printing": they go out, except when a heater has a target that is not from here. No word for it ("Unknown command", or only `ok`, three times): refused with `extra: {"ask": "nothing_prints"}`. The person says yes: the same order with `"nothing_prints": true`; good for two minutes after the last order, until the board restarts or a heater gets a target that was not there when the person looked, and never against a clear "it prints". The temperatures are asked for (`M105`) right before each such order. A print from here that fails is always switched off; else only what was heated from here. An order that can't go out for 5 s is dropped (a print: 30 s). `M27` in older versions says "Not SD printing" of a **paused** card print; its heaters are on then, so the person is asked. `tests/marlin.rs`, `tests/cable.rs::by_hand_beside_a_print_from_the_card`.
- **Connecting only asks**: `M105`, `M115` and `M27`, without numbers, because somebody else's print may run from the card. `M110`, `M155` and everything that sets, heats or moves begins with the first press of a person (`printers.act`, `printers.send`); the test `connecting_only_asks` looks at every byte. An error before that switches no heater off either, because it is not ours. After `M110 N0` the first numbered line is `M105` once more: if the `M110` got lost and the board stands at 1 or 2, it would drop our first lines without a word.
- **Opened only by a person**: opening the port restarts most boards. So a cable is not connected at the start of the program, not when it is plugged in, and not again after an error (`refused` instead of `waiting`).
- One line at a time: the next one goes out after the `ok`. At 115200 that should be enough for about 200 short moves a second (reckoned, not measured); very fine curves at high speed can make the head wait.
- `tests/marlin.rs`: a simulated board and a cable that loses and breaks bytes in both directions. With at most one fault in a line every line is carried out exactly once, in order and unchanged (thousands of random cases). Two faults in one line can cancel each other out in Marlin's checksum; no host can notice that.
- `tests/cable.rs`: the whole way of the app over a pseudo terminal: other speed, bad cable, pause, stop, pulled cable.
- Pause: `M400`, 1 mm of filament back, 5 mm up, heaters stay on; going on restores height, filament and how moves are meant. Stop: `M108` and `M410` without a number, because a board that heats only reads those, then heaters off and 5 mm up.
- Cable pulled: the print is `failed` with a sentence that the nozzle may stay hot. It cannot go on: most boards restart when the cable comes back.
- While it prints the connection is not put to sleep with the app, `SendService` keeps Android awake, the desktop window and the page ask before they close. The page answers each `ok` at once; only its clocks are slowed down in the background.
- **Reported, not tried on hardware**: the orders to CH340, CP210x and FTDI, from usb-serial-for-android (MIT). CDC-ACM is from the USB specification.
- Not possible: a board with Klipper's own firmware; it only talks to the computer that runs Klipper. That is said when nothing answers.
- `move {axis, mm}` and `home {axes}` also work with Moonraker, while nothing is printed.

## Bed mesh of Klipper

`src/mesh.rs` (measurement and picture, no other parts of the crate; station and page take it, too), `MeshDialog.kt`, `web/pagekit/src/mesh_box.rs`.

- `printers.mesh {id, name?}` asks Moonraker once and answers with the event `printer_mesh {id, job, mesh, area}`. `mesh`: `{name, loaded, min, max, rows, fine, saved}`; `rows` are the measured points from the front to the back, `fine` what Klipper made between them. Without a measurement the error `not_found` says so. The name of a saved one shows that instead; it is not loaded into the printer.
- `printers.mesh_view {mesh, area, turn}` makes the picture: `faces: [[points], level]` from the back to the front, `level` -1 to 1, `scale` in mm for level 1 (at least 0.05, so that a good plate does not look bad), marks for the lowest and highest point. The app and the page only fill the polygons.
- Colors: blue below, red above, gray for 0, for the light and the dark screen each; checked with the usual three sorts of color blindness, and the numbers stand beside it.
- **Certain**, from Klipper's documentation (`Status_Reference.md`, `bed_mesh`) and `klippy/extras/bed_mesh.py`: `profile_name`, `mesh_min`, `mesh_max`, `probed_matrix`, `mesh_matrix`, `profiles`; the first row is the front one; an empty name means that none is used.
- Tested with the stand-in `moonraker`. Not tried with a real printer. Creality's own interface and Bambu Lab tell no heights.
- Nothing is measured from here: the head would drive over the plate, and nobody knows from here whether it is empty.

## Settings from a print file

`src/settings.rs` (reads, only `serde_json`), `src/settings_file.rs` (the file: text, ZIP, Prusa's binary one), `core/src/SettingsFile.cpp` (what it would change here, and the presets), `SettingsFile.kt`, `web/pagekit/src/takeover.rs`. By hand: `cargo run --bin printers settings FILE`.

- `printers.settings {file}`: `{program, printer, process, filament, print, material, partly, left}`; `print` and `material` have the keys and the writing of our own presets, `left` names what was not taken.
- `settings.from_file {print, material, name?, take?}`: without `take` only `{print: {base, changes: [{key, label, now, new}]}, filament: {…}, refused}`. With `take: ["print", "filament"]` they are saved as presets of the person's own and chosen. A word this version does not know is refused and listed; the value here stays.
- **Never taken**: `post_process` and everything with print code. They run programs, or stand in every later print. The printer's own values stay, too.
- OrcaSlicer and Bambu Studio: the block `CONFIG_BLOCK_START`, or `Metadata/project_settings.config` in a `.3mf`. Same names, taken as they are.
- PrusaSlicer: the lines after `prusaslicer_config = begin`, `Metadata/Slic3r_PE.config`, or the block of settings in a binary file (its text plain or packed with deflate; heatshrink is only used for the print code). Names and units are translated by the tables at the end of `settings.rs`, read in PrusaSlicer 2.9.2 `PrintConfig.cpp`. What is a share of something else there is reckoned out, when that something is in the file.
- Cura: `;SETTING_3` lines, joined, JSON with INI inside. Only what was changed from Cura's profile, so `partly` is true. Read in Cura 5.10 `GCodeWriter.py` and `fdmprinter.def.json`.
- **Tried** with real files of OrcaSlicer (K2 Plus, Voron), Bambu Studio (P1S) and PrusaSlicer 2.6 (`.gcode`, `.bgcode`, the test files of libbgcode). **Reported**: Cura, from its source only.
- Print files may be very large: only the first and the last megabytes are read, and of a ZIP only the piece with the settings.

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
| Door | only private addresses, only its own address as `Host`, only our page as `Origin`, at its two addresses (`APP_PAGE` and `APP_PAGE_BEFORE` in `core/src/AppName.h`), 10 conversations, 4 files at once |
| Pairing | six digits, five minutes, five tries, one web page. SPAKE2: whoever listens or sits in between learns nothing and gets one guess for each try |
| Later | Noise `NNpsk0` (X25519, ChaCha20-Poly1305, SHA-256) with the browser's own key: encrypted, no replay, no clock needed |
| Page sees | name, model, state and slots of the printers. No address, no serial number, no access code |
| File | at most 1 GB, looked at first (a print file? for this model?), deleted before the end is told |
| Start | after the tap on the page, and one on the station: at the first print of each web page, always, or never |
| Stop | only the browser that started a print may pause and stop it |

**Two addresses.** The page stands at `https://oneslicer3d.com/app/` and at its older GitHub address. The station compares the whole origin, letter for letter; there are no patterns. The answer names only the origin that asked (`Vary: Origin`). A browser keeps its key for each address, so a page paired at one address has to pair at the other by itself. OneSlicer up to 0.14.0 lets in only the older address. A browser does not tell a page whether nobody answered or somebody refused, so at the new address the page says both and links to the older one, with the station's address and code already in the link.

Keys of the browsers are kept like the printers' codes (`station` in the vault). The messages are in `wire.rs`, the commands `station.*` and their events in `server/mod.rs`; the core passes them on without the engine lock.

**Without a window.** `print-station` for a Raspberry Pi or a home server: `print-station --help`, a service in `src/station/extra`. `src/station/extra/build.sh "PAGE [PAGE...]" OUT` builds it with the page's addresses in it, the main one first; `--page` replaces them and may be given more than once. Tested on x86_64. The arm64 program is built, but **not run yet** on any machine; the service was tried in most of its sandbox, not as a system service.

**Directly from the page** (`direct.rs`): Klipper, if our page is added to `cors_domains` in `moonraker.conf`, and OctoPrint with "Allow Cross Origin Resource Sharing". Neither allows it by itself. PrusaLink offers no such setting.

**Tests.** `cargo test --features "standins program"` in `src/station` (attacks included), `tests/chrome.sh` with a real Chrome in a network of its own, `try-station` and `try-page` to try app and page against each other.

## Stand-ins

`cargo run --features standins --bin standins creality-k2 47000` runs a printer made of code on this computer and prints the arguments for `printers.connect` (from the emulator use the address `10.0.2.2`). Names: `creality-k2 creality-new creality-k1c moonraker-k2 moonraker moonraker-key bambu-a1 bambu-p2s prusalink`, with other filament units `bambu-h2s creality-two happy-hare qidi-box afc snapmaker-u1 prusa-mmu3 prusa-indx`, `spoolman` and `cable` (a board on a pseudo terminal; it prints the address).

Faults go after the port: `cut_file=N` (the connection breaks after N bytes of a file), `drip=MS` (slow upload), `refuse_start=1`. The program prints each order it gets. In the app the address may name other ports: `10.0.2.2#http=47001,ws=47000,webrtc=47002`. Never press Search on an emulator with a network: its packets can reach the real one. Cut it first (`cmd connectivity airplane-mode enable`).

## Sources

[CP] Creality Print, open source, AGPL-3.0. [BS2] Bambu Studio, open source, AGPL-3.0: `DeviceManager.cpp`, `PartSkipDialog.cpp`. [Klipper] github.com/Klipper3d/klipper, GPL-3.0. [Orca] OrcaSlicer, AGPL-3.0. [K2 config] github.com/CrealityOfficial/K2_Series_Klipper, `config/F008*`. [Creality FAQ] forum.creality.com/t/21698. [HA] github.com/3dg1luk43/ha_creality_ws, AGPL-3.0, with recordings of a real K1C. [HX] github.com/prestonbrown/helixscreen, notes on the K2. [BS] github.com/drak42/batch_slicer, MIT. [OBA] github.com/Doridian/OpenBambuAPI. [OBN] github.com/ClusterM/open-bamboo-networking, AGPL-3.0. [HAB] github.com/greghesp/ha-bambulab, MIT. Spoolman: github.com/Donkie/Spoolman, MIT; `spoolman/database/spool.py` for how it counts. Marlin: github.com/MarlinFirmware/Marlin, GPL-3.0, read, not copied. usb-serial-for-android: github.com/mik3y/usb-serial-for-android, MIT. `nusb` and `rustix`: MIT or Apache-2.0. PrusaSlicer: github.com/prusa3d/PrusaSlicer, AGPL-3.0. libbgcode: github.com/prusa3d/libbgcode, `doc/specifications.md`. Cura: github.com/Ultimaker/Cura, LGPL-3.0, and its `fdmprinter.def.json`, read, not copied. Moonraker's part of it: `moonraker/components/spoolman.py`, GPL-3.0, and moonraker.readthedocs.io (Integrations). Moonraker: moonraker.readthedocs.io. Android: developer.android.com/privacy-and-security/local-network-permission.
