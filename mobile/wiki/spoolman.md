---
title: Spoolman: one list of spools for all your programs
short: Spoolman
about: Connect OneSlicer to your own Spoolman: read your spools from there, and let each print take its filament off the right one, only once.
---
[Spoolman](https://github.com/Donkie/Spoolman) is a free program that keeps a list of your spools. It runs on a computer at home, often on the one beside the printer, and other programs use the same list. If you have one, [My spools](spools.md) can get your spools from there.

You don't need it for **My spools**. Without Spoolman the list is kept on your device.

## Connect it {#connect}

1. Open **My spools**, then **Spoolman** in its menu.
2. Type the address. It is what your browser shows when Spoolman is open, for example `192.168.1.10:7912`.
3. Press **Connect**.

Your spools appear in the list. The program only asks this one address, and only inside your own network. It never searches for one.

If a Klipper printer already reports to Spoolman, you can choose the printer instead. Then you don't need the address.

**Forget this address** ends the connection. The spools stay in your list, and nothing changes in Spoolman.

## In the browser {#browser}

A web page can't reach Spoolman by itself. It asks through one of these:

- *A [print station](print-station.md):* type the address once on the station, as above. For the station without a window: `print-station spoolman 192.168.1.10:7912`.
- *A Klipper printer that reports to Spoolman,* when the page is [connected to it directly](klipper-octoprint.md).

Then open **My spools**, press **Spoolman**, and **Get my spools**.

## What goes where {#rules}

- Brand, material, name, color and price come from Spoolman and are changed there. What is missing there you can fill in here.
- When a print went well, its grams are taken off in both lists. A print that failed takes only its part.
- When you weigh a spool here, Spoolman hears of it, too. If there is more on it than it ever had, Spoolman's weight of the full spool is raised.
- If Spoolman is switched off, nothing is lost. It is told later.
- A spool you delete in Spoolman stays in your list, as one of your own.
- If Spoolman doesn't know what a spool weighs, it can't say how much is left. Enter the weight there once.

## Nothing counts twice {#once}

Klipper printers can report to Spoolman by themselves. Then this program doesn't report that print, too.

Such a printer reports everything to one spool, the one that is chosen in it. So before a print from one filament the program tells the printer which spool hangs there, and shows it to you, for example "The printer reports this print to spool 3 of Spoolman". If your spool isn't in Spoolman, the printer reports nothing for this print, so that no other spool pays for it.

For a print with several filaments the printer's own choice stays. Klipper counts all of them on that one spool. Correct the others in Spoolman.

> [!NOTE]
> Tried with Spoolman 0.27.1 and simulated printers, not yet with a real printer. If a number looks wrong, tell us on the page of [the project](license-and-source.md).
