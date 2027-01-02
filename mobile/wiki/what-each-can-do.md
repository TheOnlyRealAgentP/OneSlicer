---
title: What each version can do
about: OneSlicer for Android, Linux and the browser compared line by line: tools, design, printers, files and plugins, and why some things are not possible.
---
Android and Linux have the full version, the browser has **OneSlicer Lite**. They are one program with one version number, and a new feature comes to all three. Where Lite lacks something, a web page mostly isn't allowed to do it.

| | Android | Linux | Lite, in the browser |
|---|---|---|---|
| Easy, Intermediate, Pro, every setting | yes | yes | yes |
| Presets of all printers and filaments, a printer of your own | yes | yes | yes |
| Several plates, arrange, plate settings | yes | yes | yes |
| Move, turn, size, cut, dovetail, split | yes | yes | yes |
| Paint supports, seam, colors, fuzzy skin | yes | yes | yes |
| Text, SVG, measure, combine, simplify, brim ears | yes | yes | yes |
| [Texture on a surface](textures.md) | yes | yes | yes, without the pictures of plugins |
| Mixed filaments, table of all parts | yes | yes | yes |
| Design tool with lessons and drawing sheets | yes | yes | yes |
| Preview, pause and color change at a height | yes | yes | yes |
| Different layer heights | yes | yes | yes |
| What it costs | yes | yes | yes |
| [My spools](spools.md), [prints](prints.md), [compare settings](compare.md) | yes | yes | yes |
| [Makers](makers.md), and makers of your own | yes | yes | yes |
| Nine calibration prints | yes | yes | yes |
| Keyboard shortcuts, and other keys for them | yes | yes | yes |
| Several presets in one file | yes | yes | yes |
| Notes and pictures in a project | yes | yes | yes |
| Useful objects, guided examples | yes | yes | yes |
| [What is it for?](easy.md), everything fits, cut in two, ready by | yes | yes | yes |
| Helper "What went wrong?" | yes | yes | yes |
| STL, 3MF, STEP, OBJ, AMF, SVG, DXF | yes | yes | yes |
| Model sites | inside the app | in your browser, downloads are found | beside the page |
| Print on Bambu Lab and Creality | yes | yes | through a [print station](print-station.md) |
| Print on Klipper and OctoPrint | yes | yes | through a station, or directly |
| Skip a part while it prints | yes | yes | for prints it started |
| [Queue](while-it-prints.md#queue), start at a set time | yes | yes | through a station |
| Spools from [Spoolman](spoolman.md) | yes | yes | through a print station or a Klipper printer |
| Print over a [USB cable](usb-cable.md). New: not yet tried with a real printer | yes | yes | Chrome and Edge on a computer or Chromebook |
| [Bed level](klipper-octoprint.md#mesh), Klipper | yes | yes | through a station, or directly |
| [Settings from a print file](presets.md#print-file) | yes | yes | yes |
| Be a print station | yes | yes | no |
| State of the printer, filaments in it | yes | yes | through a station, or directly with Klipper |
| [Put a spool into a slot of the printer](spools.md#printer) | Creality with a CFS | Creality with a CFS | the same, through a station |
| [Scan the tag of a spool](spools.md#scan) | phones with NFC | no | no |
| [Camera of the printer](add-a-printer.md#camera) | yes, for most | yes, but not the K2 series yet | the K2 series, through a station |
| Save to a memory card | yes | yes | yes, you choose the folder |
| Python plugins | yes | yes | no |
| [Tells you about a new version](which-version.md#updates) | yes | yes | not needed, the page is always the newest |
| Works without a network | yes | yes | after the first visit |

## Why a web page can't do everything {#why}

- *Printers:* a browser only speaks the language of web pages. Bambu Lab and Creality printers speak another one. Even inside your own network the browser asks you first.
- *Model sites:* these sites forbid to be shown inside other pages.
- *Plugins:* they need Python and files on your device. A page may not have either.
- *Memory:* a browser gives a page less than a program gets. Very large models may not open there.

## iPhone and iPad {#apple}

There is no app. The page may work there, but nobody has tried it. Printing over the network isn't possible, because no browser on these devices allows it.

## Windows and Mac {#windows}

There is no program for them. Use [OneSlicer Lite](which-version.md#browser).
