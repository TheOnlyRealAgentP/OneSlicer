---
title: What is new
about: The changes in each version of OneSlicer: 0.15.1 opens sooner in the browser, 0.15.0 brings five strengths and supports that come off more easily.
---
All versions with their files are on the [download page](https://github.com/TheOnlyRealAgentP/OneSlicer/releases).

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
