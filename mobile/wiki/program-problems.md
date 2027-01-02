---
title: Problems with the program
about: What to do when OneSlicer won't install, slice, save, find a printer or open a file: causes and solutions for Android, Linux and the browser.
---

## Starting {#starting}

### Android won't install the file {#install}

- *"App not installed":* the file is for the other kind of processor. Tablets and phones need `arm64`, Intel and AMD Chromebooks `x86_64`.
- *Android asks about unknown apps:* allow it for your browser, for this one installation.
- *Your device is older than Android 9:* use [OneSlicer Lite](which-version.md#browser), if the browser there is new enough.

### The AppImage doesn't start {#appimage}

- Make it executable: `chmod +x OneSlicer-*.AppImage`
- If a message names FUSE, start it with `APPIMAGE_EXTRACT_AND_RUN=1` in front.
- It needs Debian 12, Ubuntu 24.04, Fedora 37, or something newer (glibc 2.36). Ubuntu 22.04 is too old.

### The page says "This browser is too old" {#old-browser}

It needs Chrome or Edge 105, Firefox 121, Safari 17, or newer ones. On a Chromebook, a system update brings a new browser.

### The page stays at "Starting" {#page-hangs}

1. Reload it once.
2. The first visit fetches about 9 MB. With a slow line that takes a minute.
3. On a computer of a school or company, WebAssembly or the site may be blocked. Ask the people who look after it.
4. Close other tabs, if the device has little memory.

## Opening files {#files}

### The file can't be opened {#cant-open}

- Look at the ending. [File formats](file-formats.md) has the list.
- Formats of CAD programs, such as SLDPRT, IPT or F3D, are closed. Save the part as STEP there.
- A download that stopped halfway is damaged. Load it again.

### A large STEP file takes long {#large-step}

Files of CAD programs with many parts can take half a minute or more. The bar shows how far it is. **Cancel** stops reading within a few seconds, and the plate stays as it was.

- *"This file needs about 3 GB of memory":* the program says so before the memory runs out. Close other programs, or open the file with a coarser mesh: in the question that comes before, a larger number at **Linear Deflection**, for example 0.01.
- Do you need only a few of the parts? Save those alone in the program the file comes from.

In the browser it takes much longer: a minute or more for 20 MB, several minutes and 3 GB of memory for 100 MB. Large parts are shown coarser there, and the page says by how much. Use the app for such files.

### The part is tiny or huge {#scale}

The file has another unit. See [too small or too large](move-turn-size.md#units).

### "The object is too small" or nothing to see {#invisible}

Press the button that shows everything, at the lower left of the plate. If the part lies beside the plate, press **Arrange all objects**.

### The model is marked with a warning {#broken}

It has holes or turned faces. [Repair it](measure-and-combine.md#repair) before you slice.

### A project looks different than on the site {#project}

The project was made for another printer or filament. The program keeps your printer and takes over what fits. Look at supports, layer height and walls, and compare with the description.

## Slicing {#slicing}

### "Nothing to slice" {#nothing}

No part lies completely on this plate. Move it onto the plate, make it smaller, or choose the plate it lies on.

### Slicing takes very long {#slow}

- The model has too many triangles. [Simplify it](measure-and-combine.md#simplify).
- Layers of 0.08 mm on a large part give thousands of layers.
- Tree supports and gyroid infill take the most time to calculate.

### The program ends or the page says that memory ran out {#memory}

Large models need much memory: about 1 GB for 300,000 triangles on a tablet.

1. Simplify the model.
2. Close other apps and tabs.
3. Slice one plate at a time.
4. Use a computer for this one.

After the program was ended, it offers to bring the project back.

### Parts can't be printed one after the other {#sequence}

They stand too close, or one is taller than the space under the head. Arrange with a larger gap, or print layer by layer.

### The purge tower gives an error {#tower}

All parts on the plate need the same layer heights. Take away [different layer heights](layer-heights.md), or put these parts on a plate of their own.

### Saving is grayed out {#old-result}

Something was changed after slicing. Press **Slice again**.

### A setting is gray {#gray}

Another setting makes it useless. For example, brim width is only used when there is a brim. Read the entry of the setting in the [reference](settings.md).

## Printing {#printing}

### The printer isn't found {#not-found}

1. Is it switched on, and in the same network? A guest network is another one.
2. Type its address by hand. The printer shows it in its network settings.
3. Bambu Lab: LAN Only Mode and Developer Mode [have to be on](bambu-lab.md).
4. On Android: allow OneSlicer to find devices in the network, when it asks.
5. A VPN on the device hides your own network. Switch it off for a try.

### The certificate has changed {#certificate}

After a reset or an update a printer can make a new one. If you did that, say yes. If nothing changed at the printer, be careful: another device may pretend to be your printer.

### Sending stops {#sending}

Wi-Fi was lost for a moment. Send again. If the file has arrived and only the start is missing, choose it on the printer. For large files the card is safer.

### The printer says the file is for another model {#wrong-model}

Choose your printer in the column at the left, slice again, and send that.

### The card isn't found {#card}

- Linux: open the card once in the file manager, then press **Try again**.
- Android: some adapters need a switch in the settings (OTG).
- See also [when the printer doesn't show the file](card-and-usb.md#not-shown).

### The web page can't reach the station {#station}

See [the table there](print-station.md#problems).

## Something else {#else}

### My settings are gone {#lost-settings}

- In the browser: the browser was told to clear its data, or it was a private window. Presets saved as a file can be opened again.
- On Android: they are removed when the app is uninstalled. Installing over it keeps them.

### I changed something and don't know what {#undo}

Undo is the arrow at the top. For settings, Easy shows with **Show** what differs from the preset, and puts it back.

### I found a mistake {#report}

Write an [issue on GitHub](https://github.com/TheOnlyRealAgentP/OneSlicer/issues): what you did, what you expected, what happened, and your version. In the app, Help > Troubleshoot Center has **Report issue**, in the browser it is **Report a mistake** in the About box: both open a form with the version already filled in. Nothing is sent before you press the button there. A picture or the project file helps. Leave out access codes and serial numbers.
