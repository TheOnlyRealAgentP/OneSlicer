---
title: While it prints: skip a part, queue the next one
short: While it prints
about: Skip a loose part of a running print, put the next prints into a queue, print on several printers, and start at a set time with OneSlicer.
---
On the page **Device** you see how far the print is, how long it still takes, and the temperatures. The web page shows the same for a print it started.

## Pause and stop {#pause}

**Pause** keeps the plate warm and the print where it is. **Resume** goes on. After **Stop** a print can't go on.

## Skip a part {#skip}

One of ten parts came loose, and the printer now pulls threads through the air. You don't have to stop everything:

1. Press **Skip a part**, beside **Pause**.
2. You see the plate from above, with the front edge at the bottom. Tap the part that went wrong. Its name is marked below, too.
3. Press **Skip it** and say yes.

The printer leaves that part as it is and goes on with the others. This can't be undone in the same print. At least one part always stays: to end everything, stop the print.

A part is only shown as skipped when the printer has said so itself.

> [!TIP]
> Take the loose part off the plate if you can reach it safely. Pause the print first, and mind the hot nozzle.

## Where it works {#where}

| Printer | |
|---|---|
| Klipper | needs the section `[exclude_object]` in `printer.cfg`. |
| Creality K1, K2, Hi, Ender-3 V3 | depends on the printer's firmware. The newest says by itself that it can. With any other, press **Ask the printer**. It doesn't work for the part that is being printed at that very moment |
| Bambu Lab | when the printer's software offers it, with at most 64 parts on the plate |
| OctoPrint and other connections | no |

The print file has to name its parts. For Bambu Lab this is always so. For Klipper and Creality printers it is the setting [Exclude objects](settings.md#exclude_object) under Others. Most printers have it on from the start. If it is off, switch it on before you slice the next plate; the print file grows by about one to three percent.

The newest software of Creality printers also wants a picture of the plate inside the file. OneSlicer puts it in when it sends the file to such a printer. A file from a memory card or from another program may not have it. Then use the printer's own screen.

## The queue {#queue}

A print can wait until its printer is free. In the panel where you choose the filaments, press **Add to queue**. The queue keeps a copy of the print file. So you can go on working on the plate, and it is still there after a restart.

Under **Queue** you see everything that waits. The arrows change the order, **Remove** takes one away.

When a printer is free, the page shows **Next in the queue** for it. Press **Start the next one**, check the slots, and say that the plate is empty. No print starts by itself just because it is the next one: somebody has to take off the last one first.

The [web page](print-station.md) has the same queue, on the station. There you can change what you have put in from that browser.

## On several printers {#several}

Press **On several printers** and tick the ones you mean. Each gets the file and its own question whether the plate is empty. Printers that are busy or off keep theirs in the queue.

All of them get the same print file, so this is for printers of the same model. For another model, slice again.

## At a set time {#time}

You want a print to begin at six in the morning. This is off until you allow it: tick **Allow starts at a set time** under the queue. Then open the print in the queue, press **At a set time**, and choose when.

> [!WARNING]
> A printer that runs alone can fail, and in rare cases burn. Only do this if somebody is in the house, a smoke alarm is near, and you know this print.

The program has to stay open until then. A tablet stays awake for it, so plug it in.

You say that the plate is empty when you set the time. The print only starts if nothing has changed since. If somebody printed something, if other filament is in the slot, or if the printer was away for more than ten minutes, it doesn't start. The queue then says why.
