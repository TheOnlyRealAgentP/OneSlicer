---
title: What is new
about: The changes in each version of OneSlicer: 0.17 brings control of your printer, colors with a few touches, and a look at every print file before it is sent.
---
All versions with their files are on the [download page](https://github.com/TheOnlyRealAgentP/OneSlicer/releases).

## 0.17.0 {#v0-17-0}

Control your printer from OneSlicer, color a part with a few touches, and a look at every print file before it is sent. Control was tested with simulated printers; what a real one has done so far is in [Not tested yet](not-tested.md#printers).

### Your printer {#printers-0-17}

- [Control by hand](add-a-printer.md#control): move, heat, fans, and the emergency stop where the printer has one. Nothing moves or heats while something is printed, whoever started it, and heat that was switched on here goes off after 30 minutes without a touch
- Load and unload the slots of a Creality CFS or a Bambu Lab AMS, and dry where the unit can
- [Look at the files](add-a-printer.md#files), past prints and timelapses on a Creality K2 or a Klipper printer
- [Before a print is sent](preview.md#file), OneSlicer looks through the file, also through those of other programs. A good one goes on without a word

### Colors {#colors-0-17}

- [Colors](painting.md#colors): touch a section and it fills up to its edges, all letters of a sign, everything that looks alike, or all from a height up. It says beforehand how many filament changes that makes

### Faster {#faster-0-17}

- Large STEP files open in about half the time, very large ones in less, and with half the memory on Android and Linux. You see how far it is and can cancel. When the memory isn't enough, OneSlicer says so instead of closing
- The design tool shows a change in a part with 200 steps after less than 0.1 seconds on Android and Linux
- In the browser, large models have all of the memory they can get: on a device with 2 GB a model with 1.3 million triangles is sliced now, which mostly failed before
- In low windows, as on a Chromebook, you see the quality without scrolling

### Repaired {#fixed-0-17}

- After a print file was opened, the old file, a plate of another project, or the plate before the last change could be sent. An opened print file now stands for itself: everything comes from the file, and changing anything closes it
- On printers with Klipper or a USB cable, a print started by another program or from the memory card could be missed, and the head be moved into it
- On tablets and phones the field you type in stays above the keyboard
- Parts of a STEP file without a name of their own are called after their product

## 0.16.0 {#v0-16-0}

Several colors without the waste, filament units that are set up in a minute, and a program that looks the way you like. The print files were checked line by line, but nobody has printed one yet; see [Not tested yet](not-tested.md#paths).

### Several colors {#colors-0-16}

- [Filament units](filament-units.md): touch the picture of yours once, AMS, CFS, MMU3, INDX and others. **Take over what is loaded** fills in the spools, and before a print a picture shows which slot each color comes from
- [No purge tower](less-waste.md#inside): the old color goes inside the part, behind walls that hide it. A ball in four colors takes 180 g on a Bambu Lab P1S instead of 302 g
- **Old color**, below the filaments, says where it goes and how much is thrown away. **Compare these ways** slices the plate with a tower, without one, and with what the printer throws out itself
- [Creality K2 Plus](less-waste.md#by-file): the print file can decide how much is purged at each change
- [Put a spool into a slot](spools.md#printer) of a Creality CFS from **My spools**, and take it back with one touch
- [Scan the tag of a spool](spools.md#scan) with an Android phone that has NFC: OpenPrintTag, OpenSpool and TigerTag. Other spools are known by their number after you said once which one it is

### Easy asks what it is for {#easy-0-16}

- [What is it for?](easy.md#uses) chooses strength and extras, and says how your filament stands it
- [Everything fits](easy.md#fits) looks at the plate after every change, and has a button for each thing that is in the way: turn on supports, lay it on another side, cut it in two with pins
- [Ready by](easy.md#by): say when you need it, and it finds the finest quality that is done in time
- [Back](easy.md#back) takes back each choice by its name
- What most prints don't need is [folded](easy.md#more)

### Yours {#yours-0-16}

- [Looks](looks.md): 16 ready-made ones, light and dark, by day and by night. Or build your own beside the program and share it as a file
- [29 makers](makers.md) instead of seven: jigsaws from a photo, vases from a curve you draw, jars with a screw lid, hinges, dice, name signs and more. Make your own ones, and give them to others as a file
- The pictures of the [infill patterns](infill.md#pattern) show what is really printed
- [Insignia](filaments.md#insignia) filament has its presets

### Printers {#printers-0-16}

- [The camera](add-a-printer.md#camera) of most printers that have one, on Android and Linux. The Creality K2 series shows its picture on Android and, through a print station, in the browser; on Linux it follows later
- [Prusa](prusa.md) printers over PrusaLink, with or without MMU3 and INDX
- About 16 printers that could slice nothing at all do it now, among them Anycubic Kobra Max, Kobra Plus and Vyper. Others refused only some of their presets, and that is repaired too
- The purge tower stands on the plate with its skirt, also on round plates and beside places that are blocked

### Design tool {#design-0-16}

- A change shows at once on Android and Linux: in a part with 200 steps after 0.11 to 0.16 seconds instead of 1.1 to 1.4. In the browser it takes longer, mostly less than a second; where the browser can't work with several processors at once, 2 to 3 seconds
- A model is seen as soon as its file is read. Large ones turn smoothly also without a graphics chip
- [Look inside](design-tools.md#look-inside): cut the part open on the screen

### Also new {#also-0-16}

- On Android and Linux it [tells you about a new version](which-version.md#updates) at the start, from OneSlicer's own page on GitHub only. You can switch that off. Google Play looks after its own copies
- Android and Linux have what Lite got with [0.15.1](#v0-15-1)

### Known faults {#known-0-16}

Found after the release. They are repaired in 0.17.

- On Android and Linux: after you have opened a print file (.gcode), choose **File**, **New Project** before you do anything else: add a model or a plate, or choose another printer. Otherwise OneSlicer can send the old print file, a plate of the project before, or the plate as it was before your last change, and doesn't say when the file is for another printer. Before you print, look whether name and time on the print card are those of your plate
- On a printer with Klipper or on a USB cable: look at the printer before you move it by hand. A print that another program or the memory card has started can be missed, and the head would move into it. Here it also concerns the browser with a USB cable

### Repaired {#fixed-0-16}

- A project or preset file made for it could close the program
- A new project kept the color changes and pauses of the one before, so a print could stop for no reason
- A strength that you choose now counts for the useful objects too, and supports can be switched on for them. Before, they kept their own walls and infill, and nothing said so
- When a plate was sliced again while its print card was open, the card kept the old time, weight and slots, and **Add to queue** took the new plate under the old name
- In the browser: after a plate was sliced again, a printer on a USB cable could get the plate from before, although the box showed the new one. So could a print station while an earlier print was on its way or waited for its yes, and **Share** on a phone. Please load the page again if it is still open from an older version
- A drawing with four round corners: a size that was typed could end up at another corner

## 0.15.1 {#v0-15-1}

For OneSlicer Lite, the version in the browser. Android and Linux stay at 0.15.0 and get what concerns them with 0.16.

- After the first visit it opens in about a third of the time. On a laptop slowed down to the speed of a Chromebook it was ready after 3.5 seconds instead of 11, and on the first visit after 20 instead of 35. A real Chromebook has not been measured yet
- It needs less memory: only the presets that fit your printer are loaded. The others come when something needs them, such as a project for another printer
- An update fetches only what has changed, and the large files are packed smaller
- **How fast is this device?** in the box of the round **i** shows how long your device takes to start, slice, turn the preview and design a part. The numbers stay on your device
- The helper [What went wrong?](print-problems.md) is now in the browser, too: below the preview and in the box of the round **i**
- Fixed: half a number could be set when something else came to its end while you typed
- Fixed: after a [guided example](guided-examples.md) about supports, your own supports stayed off
- Fixed: in a window 1024 pixels wide, the button **Slice** was cut off
- Fixed: after the move to the new address, only who had a printer connected is asked to connect it again

## 0.15.0 {#v0-15-0}

How strong, how fast, how it comes off the supports. The print files were checked line by line; whether the prints get better, only real prints can tell. See [Not tested yet](not-tested.md#paths).

### New everywhere {#everywhere-0-15}

- [Five strengths](strength-and-time.md#profiles) in Easy and Intermediate: Light, Standard, Strong, Extra strong and Impact, each with its time and weight. The extras Smooth look, Exact fit, Watertight, Quiet, and Tall and thin can be added
- [How supports come off](supports.md#come-off): easy to remove, balanced, a smooth underside, or from a second filament. Tree supports can end in [thin tips](supports.md#tips), and [two kinds of support](supports.md#mixed) can stand in one part
- [Tall prints](print-problems.md#tall) slow down where they get thin and shaky
- [Lighter inside](infill.md#lighter): dense near the walls and under the top, light in the middle
- [Ironing](painting.md#ironing) only where you paint it, from a smallest area on, or every so many layers
- [A material's own speeds and walls](filaments.md#speeds), and [more fan where it is steep](temperature-and-drying.md#fan-steps)
- [Arcs in the air](supports.md#arcs) instead of supports, as a trial in Pro
- A [break test](strength-and-time.md#break-test) to find out which settings hold more on your printer
- [A simpler picture while the preview moves](preview.md#lighter), for Chromebooks and older computers
- [SVG drawings](text-and-svg.md) with tens of thousands of lines open in seconds, and long work can be stopped
- A tap on a number selects all of it
- Fixed: [Compare](compare.md) could close the program when two or more parts were on the plate
- Fixed: after a [guided example](guided-examples.md) about strength, some settings of the example stayed
- Fixed on Android and Linux: **Back to ...** on a filament's setting lets the printer or the print decide again

### New in the browser {#browser-0-15}

- The version for the browser is now called [OneSlicer Lite](which-version.md#browser). It still gets every new feature that a web page is able to have
- OneSlicer has its own address: [oneslicer3d.com](https://oneslicer3d.com/). The old one keeps working, and it can [hand your settings, presets and prints over](which-version.md#first-address) to the new one
- The [print station](print-station.md) lets in the pages at both addresses

## 0.14.0 {#v0-14-0}

What people ask for most in slicers. All of it was tried with simulated printers only; see [Not tested yet](not-tested.md).

### New everywhere {#everywhere-0-14}

- [My spools](spools.md): what is left on each one, what it cost, and a note when one runs low. [Spoolman](spoolman.md) can be used with it
- [Prints](prints.md): a history with pictures, how each print went, totals, hours for each nozzle, and reminders for maintenance
- [Compare](compare.md): time, filament and cost of different settings side by side
- [Make your own](makers.md): lithophane, relief, key tag or sign from a logo, stamp, cookie cutter, QR code, bins and base plates
- [While it prints](while-it-prints.md): a queue for each printer, a start at a set time if you allow it, and skipping a part that came loose. In the browser the queue needs a [print station](print-station.md)
- [USB cable](usb-cable.md) for printers with Marlin. In the browser this works in Chrome and Edge, on a computer or Chromebook
- [Bed level](klipper-octoprint.md#mesh) as a colored picture, for printers with Klipper
- [Settings from a print file](presets.md#print-file) of OrcaSlicer, Bambu Studio, PrusaSlicer or Cura
- [Arrange](plate.md#arrange) can put small prints where the plate has been used least
- Presets from a [printer or filament file](presets.md#several) can be changed and deleted like your own
- A project keeps its pictures, guides and designer when it is opened. A new project starts without the notes of the one before
- Fixed on Android and Linux: with a wide window, a touch on an empty place of the page [What it costs](cost.md) could change a setting behind it
- Fixed: a false warning that parts of an object made of several pieces hang in the air
- Weights in pounds from 16 ounces on, when inches are switched on

### New in the browser {#browser-0-14}

- [Notes and pictures](file-formats.md#notes) of a project
- [Several presets in one file](presets.md#several), and [your own keys](shortcuts.md#change) for shortcuts
- A [search for the placeholders](add-a-printer.md#values) of your own print code
- The [curve of a color](several-filaments.md#gradient) that fades into another, and [a color you don't have](several-filaments.md#from-others) mixed from others

## 0.13.1 {#v0-13-1}

- **Report issue** in Help > Troubleshoot Center, and **Report a mistake** in the browser: a form with the version already filled in
- A mixed color that fades over the height turns on the setting it needs. Before, it was printed half and half, and that was only said after slicing
- In the browser: mixed filaments and joining two materials, a table of all parts, and the useful objects in other sizes and with other words right on their cards
- In browsers that block storage, for example on some school devices, every question of the program can be answered now. **Vase**, projects opened onto a full plate and other things didn't work there before

## 0.13.0 {#v0-13-0}

Android, Linux and the browser now have the same version and nearly the same functions.

### New everywhere

- [What it costs](cost.md): filament by brand, electricity, wear, your time
- This wiki. Every "?" and every help link of the program leads into it
- **Add Pause** is only offered when the printer has a command for it
- Two colors on printers that turn the purge tower (Creality Hi, Prusa XL and others) could stop with "Prime tower is partially outside". That is fixed
- Pasted parts go to the nearest free place
- A project with a design can be added to another one, and both keep their steps
- On phones: **Tip over**, **Split** and **Mirror**

### New in the browser

- The [design tool](design-start.md) with its 16 lessons
- STEP files
- [Text and SVG](text-and-svg.md), [measure, combine, simplify](measure-and-combine.md), dovetail, [brim ears](adhesion.md#ears), painting fuzzy skin
- [Different layer heights](layer-heights.md), and [pause or another filament at a height](at-a-height.md)
- The nine [calibration prints](calibration.md)
- All ten [guided examples](guided-examples.md)
- Settings for each plate, more ways to arrange, saving as STL
- [Less waste](less-waste.md#clean) when the color changes, a [printer of your own](add-a-printer.md#own), and keyboard shortcuts
- A cut to look inside a part, on the plate and in the preview

## 0.12.3 {#v0-12-3}

The first version for Linux, and the first one for Android since 0.1.1.

- Easy, Intermediate and Pro, with drawings that show what a setting does, and several color schemes
- The [design tool](design-start.md): shapes, sketches, DXF, SVG and PDF, rounding, hollowing, threads, gears, drawing sheets, 16 lessons
- [81 useful objects](useful-objects.md) with sizes to set, and ten [guided examples](guided-examples.md)
- The real build plate of your printer in the picture
- Millimeters or inches with one press
- All filament brands, with Inland
- Printing over the network on Bambu Lab, Creality and Klipper printers
- [Print station](print-station.md) for the version in the browser
- [Plugins](plugins.md), with a maker for your own
- Based on OrcaSlicer 2.5.5

## 0.1.1 {#v0-1-1}

The first public version, for Android.
