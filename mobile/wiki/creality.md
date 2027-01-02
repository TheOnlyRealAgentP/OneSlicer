---
title: Creality printers
short: Creality
about: Connect Creality K1, K1C, K1 Max, K2, K2 Plus, Hi and Ender-3 V3 over your network, print with the CFS, and what older models need.
---
Newer Creality printers have an interface in your own network that needs no code. OneSlicer uses it to send prints, show the state, and choose the slots of the CFS.

| Printer | Way |
|---|---|
| K2 Plus, K2 Pro, K2, Hi, K1, K1C, K1 Max, K1 SE, Ender-3 V3, CR-10 SE | this page |
| K1 series with root access, Mainsail or Fluidd | this page, or [Klipper](klipper-octoprint.md) |
| Ender-3, Ender-5, CR-10 and other models without a network | [memory card](card-and-usb.md) |

## Connect {#connect}

1. Switch the printer on and connect it to your Wi-Fi.
2. In OneSlicer open **Device**, **Add printer**, **Search in the Wi-Fi**.
3. Choose the printer and press **Add**. No code is needed.

If it isn't found, read the address in the network settings of the printer and type it.

> [!NOTE]
> Because no code is needed, everybody in your network can reach the printer. This is so with every program. Keep it out of networks you share with strangers.

## CFS {#cfs}

The slots show up as 1A to 1D, a second box as 2A and so on, beside the **Spool holder**. Press **Take over what is loaded** to take over materials and colors.

One print can't mix the CFS and the spool holder.

If the project has a filament you have no preset for, the program says which one and lets you choose by hand.

The K2 Plus decides by itself how much it purges at a change of color. [The print file can decide instead](less-waste.md#by-file); that is new and not tried on a printer yet.

## A few habits of these printers {#habits}

- After the start the printer checks itself and heats up. **Pause** and **Stop** don't work during that time.
- In the last minute the progress already says 100 %.
- With printers of the K1 series the connection drops for a moment right after the start. The program connects again by itself.

## A part came loose {#skip}

While it prints you can [skip a single part](while-it-prints.md#skip) and finish the others, if the printer's firmware allows it. The newest one says so by itself. With any other there is a button **Ask the printer** instead. Nobody has tried it with a real K2 Plus yet. It doesn't work for the part that is being printed at that moment. Wait until the printer is at the next one.

## Calibration {#calibration}

K1 and K2 run with Klipper. So all nine [test prints](calibration-tests.md) are offered, input shaping too. The printer's own leveling before each print is the switch **Level the bed first**.
