---
title: Less waste when the color changes
short: Less waste
about: How much filament color changes cost and how to purge less: Clean or Thrifty, order of the colors, flushing into infill, and fewer changes.
---
A print with several colors can throw away more filament than the part weighs. Most of it can be avoided.

## See how much it is {#see}

Slice the plate. The table of the preview has the totals: **Flushed** is what is thrown out, **Tower** is the purge tower. The page [What it costs](cost.md) shows both in money.

## 1. Fewer changes {#fewer}

What counts is not how many colors there are, but in how many layers they meet. A sign with raised letters in a second color needs one change. The same letters set flush into the front of a standing sign need one in every layer.

- Lay the part so that each color has its own layers.
- Print several copies at once. The number of changes stays the same, so each copy costs less.
- Print colors as separate parts and glue or press them together.

## 2. Clean or Thrifty {#clean}

How much is purged at each change is set with one factor. The button **Color changes** below the filaments opens this box:

![The box Color changes with the choices Clean and Thrifty](pictures/clean.webp "After slicing, the box tells grams and minutes for both.")

| Choice | What it does |
|---|---|
| **Clean** | each color comes out pure |
| **Thrifty** | purges 70 % less. New projects begin with it. A light color after a dark one may be tinted |

Look at your first print. If white after black is gray in places, take **Clean** or a factor in between.

## 3. Only where it is needed {#pairs}

From white to black needs little, from black to white a lot. **Flushing volumes** has a number for each pair of colors. The program works them out from the colors. You can raise only the pair that comes out tinted, and leave the others low.

## 4. Purge into the part {#into}

In Pro under Multimaterial, group Flush options, the old color can go where nobody sees it:

| Setting | Where the old color goes |
|---|---|
| [Flush into objects' infill](settings.md#flush_into_infill) | into the infill. With thin or transparent walls it can shine through |
| [Flush into objects' support](settings.md#flush_into_support) | into the supports, which you throw away anyway |
| [Flush into this object](settings.md#flush_into_objects) | into a part of its own, whose color doesn't matter |

All three work only with the purge tower switched on.

### No tower at all {#inside}

The button **Old color** below the filaments says where the old color goes now, and after slicing how much of it is thrown away. It is there in Easy, Intermediate and Pro for every project with more than one color. It opens the choice: **Into a tower**, **Into the part, no tower**, and on printers that can do it **Thrown out by the printer**.

**Compare these ways** slices the plate once for each way, beside your project. After that each way says what it throws away, how much filament it takes in all, and how long it prints. In the settings you also find it by words such as *tower*, *purge*, *waste* or *poop*.

With **Into the part, no tower** the old color goes inside without any tower. The program plans each layer: supports first, then infill, and only behind walls that hide the color. Where that isn't enough, it prints more lines into the infill, as many as it takes and no more. The walls of that color come after it. In Pro it is called [No tower: old color goes inside](settings.md#purge_inside).

What five test shapes need with two colors, black and white, worked out by the program, not printed:

| | Tower | Tower, and flush into infill | Inside | |
|---|---|---|---|---|
| Bambu P1S, shelf | 127 g, 6.3 h | 107 g, 6.0 h | 91 g, 5.4 h | 105 g if the printer throws it out |
| Bambu P1S, wheel | 87 g, 4.9 h | 71 g, 4.7 h | 62 g, 4.3 h | 70 g |
| K1 Max with CFS-C, shelf | 109 g, 9.0 h | 96 g, 8.6 h | 93 g, 8.0 h | |
| K1 Max with CFS-C, wheel | 74 g, 6.9 h | 64 g, 6.7 h | 64 g, 6.2 h | |

- *What finds no room:* the lowest and the topmost layers have no infill. There a printer that purges as much as it is told, such as those of Bambu Lab, throws the rest out. On others the walls of these few layers get a tint, and the program tells you where. Small or thin parts have little room inside; take the tower for them.
- *Light walls:* black infill shines through thin white walls. The program avoids that as far as it can, and tells you when it can't. One or two more walls help.
- *Printers that decide by themselves* how much they purge at every change, like the Kobra 3: nothing would be saved there, so the choice is off. The Creality K2 Plus is one of them too, until you [let the print file decide](#by-file).
- *Printers with a nozzle for each color* have no old color in the nozzle. Nothing is purged.

When room is short the program offers what helps: denser infill on just these layers, a smaller purge, or a small tower.

### Creality K2 Plus: the print file decides {#by-file}

A K2 Plus changes filament by itself and purges as much as it likes. With [The print file decides how much is purged](settings.md#purge_by_file) the whole change stands in the print file: cutting, pulling out, loading, and a purge as large as the table of the color changes says. Together with **Into the part, no tower** the printer throws away only what found no room inside.

- It needs firmware 1.1.4.8 or later. Older firmware doesn't know these commands.
- The steps, the places of the cutter and the chute, and the commands are those of [Creality Print](https://github.com/CrealityOfficial/CrealityPrint), Creality's own open source slicer.
- **Nobody has tried it on a printer with files from OneSlicer yet.** Begin with a small part in two colors, and stay beside the printer. The switch is on the printer's page in Pro, and off at first.


## 5. A smaller tower {#tower}

The [width of the tower](settings.md#prime_tower_width) and its walls can be made smaller. A tower that is too thin falls over in high prints, so do this last.
