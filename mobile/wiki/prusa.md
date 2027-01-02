---
title: Prusa printers
short: Prusa
about: Print on Prusa MK4, MK3.9, MK3.5, MINI, XL and CORE One over your own network with PrusaLink, also with MMU3, INDX or several tools.
---
OneSlicer talks to Prusa printers with PrusaLink, which is part of their firmware. Everything stays in your network. No account and no cloud of the maker is used.

## Connect it {#connect}

1. On the printer open Settings, Network, PrusaLink and switch it on. The user name and the password are shown there.
2. In OneSlicer open **Device**, **Add printer**, and search for it or type its address.
3. Fill in the **Password**. The user name is usually `maker`.
4. Press **Add**.

A USB stick has to be in the printer: that is where the print file goes.

## What works {#works}

- sending a file and starting it,
- **Pause**, **Resume** and **Stop**,
- state, temperatures, progress and the time that is left.

PrusaLink sends nothing about the filaments in the printer and takes no choice of slots.

## With MMU3, INDX or several tools {#tools}

The printer takes the order from the print file: filament 1 comes from slot 1, or from tool 1. So put the filaments in the order your spools hang in, before you slice. [How to do that](filament-units.md#order)

At the start the printer compares the material and the nozzle of every filament with its slots. If all fit, it prints. If one doesn't, it shows its own list on the screen and waits. Check it there and tap Print. It doesn't compare colors.

An MMU3 is recognized by itself. A printer with INDX is, too, but you are asked how many tools it has.

## With a USB stick {#stick}

Without a network, [save the print file to the stick](card-and-usb.md). This works with every Prusa printer.

> [!IMPORTANT]
> No real Prusa printer was tried yet. What stands here comes from the description of PrusaLink and from the source code of the firmware, version 9.2. See [Not tested yet](not-tested.md#printers).
