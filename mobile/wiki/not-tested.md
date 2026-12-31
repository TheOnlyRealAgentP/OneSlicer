---
title: Not tested yet
about: An honest list of what nobody has tried with OneSlicer yet: real prints, real printers, iPhones, Raspberry Pi, and how you can help.
---
OneSlicer is a test version. This page says what is known to work and what isn't, so that you can decide for yourself.

## No real print yet {#no-print}

Nobody has made a real print with OneSlicer yet. The print files come from the engine of OrcaSlicer, which many people use every day, with the presets of the printer makers. But this program has changed parts of it. So:

- look at the preview before every print,
- begin with something small,
- stay with the printer for the first layers of your first prints.

## Printers over the network {#printers}

The connections were built from the documentation and open source of the makers and tested with *simulated* printers: a K2 Plus with CFS, a K1C, Klipper with and without a key, a Bambu Lab A1 and a P2S.

With a real printer nobody has tried yet:

- finding the printer in the network,
- sending and starting a print,
- choosing the slots of AMS and CFS,
- [skipping a part](while-it-prints.md#skip) while it prints,
- [starting at a set time](while-it-prints.md#time),
- a Klipper printer that reports to [Spoolman](spoolman.md) while it prints; Spoolman itself was tried,
- the picture of the [bed level](klipper-octoprint.md#mesh),
- the camera,
- Creality's newest firmware with encrypted connections,
- a printer on a [USB cable](usb-cable.md): only a simulated one,
- all hosts under **Other connection**, such as OctoPrint and PrusaLink.

## Devices {#devices}

| Works, tried | Not tried yet |
|---|---|
| An Android tablet with ARM processor | Chromebooks: only simulated ones |
| Android phones: simulated | iPhone and iPad, Safari, Firefox |
| Linux on a PC with Intel processor | Linux on ARM |
| Chrome on Linux | writing to a real memory card on Android |

## What else is not sure {#else}

- Times and weights are calculated, not measured.
- [Settings from a print file](presets.md#print-file) were tried with files of OrcaSlicer, Bambu Studio and PrusaSlicer. For Cura it was built from its source code.
- The watts on the [cost page](cost.md#watts) are an estimate.
- Large models: 300,000 triangles were fine on a tablet with 12 GB of memory. With less memory, less is possible.

## You can help {#help}

If you print something, write down the printer, the filament and what happened, also when all went well, and [open an issue on GitHub](https://github.com/TheOnlyRealAgentP/OneSlicer/issues). A picture helps. Leave out serial numbers and access codes.
