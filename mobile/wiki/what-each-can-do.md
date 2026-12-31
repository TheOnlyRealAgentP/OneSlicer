---
title: What each version can do
about: OneSlicer for Android, Linux and the browser compared line by line: tools, design, printers, files and plugins, and why some things are not possible.
---
Android, Linux and the browser are one program with one version number. A new feature comes to all three. Where something is missing, the platform mostly doesn't allow it.

| | Android | Linux | Browser |
|---|---|---|---|
| Easy, Intermediate, Pro, every setting | yes | yes | yes |
| Presets of all printers and filaments, a printer of your own | yes | yes | yes |
| Several plates, arrange, plate settings | yes | yes | yes |
| Move, turn, size, cut, dovetail, split | yes | yes | yes |
| Paint supports, seam, colors, fuzzy skin | yes | yes | yes |
| Text, SVG, measure, combine, simplify, brim ears | yes | yes | yes |
| Texture on a surface | yes | yes | not yet |
| Mixed filaments, table of all parts | yes | yes | yes, without the curve of a gradient |
| Design tool with lessons and drawing sheets | yes | yes | yes |
| Preview, pause and color change at a height | yes | yes | yes |
| Different layer heights | yes | yes | yes |
| What it costs | yes | yes | yes |
| Nine calibration prints | yes | yes | yes |
| Keyboard shortcuts | yes, and you can change them | yes, and you can change them | yes |
| Useful objects, guided examples | yes | yes | yes |
| Helper "What went wrong?" | yes | yes | no, but the [page here](print-problems.md) says the same |
| STL, 3MF, STEP, OBJ, AMF, SVG, DXF | yes | yes | yes |
| Model sites | inside the app | in your browser, downloads are found | beside the page |
| Print on Bambu Lab and Creality | yes | yes | through a [print station](print-station.md) |
| Print on Klipper and OctoPrint | yes | yes | through a station, or directly |
| Be a print station | yes | yes | no |
| Camera and state of the printer | yes | yes | the state of the running print |
| Save to a memory card | yes | yes | yes, you choose the folder |
| Python plugins | yes | yes | no |
| Works without a network | yes | yes | after the first visit |

## Why a web page can't do everything {#why}

- *Printers:* a browser only speaks the language of web pages. Bambu Lab and Creality printers speak another one. Even inside your own network the browser asks you first.
- *Model sites:* these sites forbid to be shown inside other pages.
- *Plugins:* they need Python and files on your device. A page may not have either.
- *Memory:* a browser gives a page less than a program gets. Very large models may not open there.

## iPhone and iPad {#apple}

There is no app. The page may work there, but nobody has tried it. Printing over the network isn't possible, because no browser on these devices allows it.

## Windows and Mac {#windows}

There is no program for them. Use the [version for the browser](which-version.md#browser).
