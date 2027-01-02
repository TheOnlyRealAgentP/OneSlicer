---
title: Read the preview
short: Preview
about: How to read the sliced layers in OneSlicer: line types, layer ruler, time and filament, speed, flow, and what to check before every print.
---
The preview shows the print as the printer will do it, line by line. It is the best place to find a mistake, because here it costs nothing.

## Check these five things {#check}

1. *The first layer.* Does all of it lie on the plate? Is anything missing?
2. *Lines on nothing.* Pull the ruler up slowly. Does a layer begin with nothing under it? Then you need [supports](supports.md).
3. *Thin places.* Are letters and ribs there, or did they disappear?
4. *Supports.* Are they where they can be taken off?
5. *Time and filament.* Is it about what you expected?

### What the program checks itself {#file}

After every slicing the program reads the finished print file, as the printer would. Two kinds of notes can appear over the preview:

- **Don't print this yet:** something can hurt the printer. The head would go farther than it can, the nozzle is cold while plastic is pushed through it, it gets far too hot, lines lie below the plate or above the height of the printer, or the file ends in the middle. Before you save, send or queue such a file you are asked once more. **Back** is the safe answer. In the browser you tick **Print it all the same** before it can go to a printer.
- **Worth a look before you print:** the print may still go well. For example the skirt lies beside the plate, or the material has to melt faster than it can.

A print file you open is read, too, also one of another program. What the file doesn't tell is named under **Not everything could be checked**, for example the size of the plate. The browser version doesn't open print files.

An opened print file stands for itself. What you see, print, send, save or put in the queue is exactly this file, with its own time and filament. If it doesn't say for which printer or filament it was made, the card under **Device** tells you so, and you choose the slot yourself. Changing the mode, the units or the look leaves it open. A model, another preset or a changed setting closes it: **The print file was closed.** It isn't a project, so it can't be saved as one, and it isn't there any more after the program was ended.

It can't see everything: not whether the plate is clean, whether the right filament is loaded, or whether supports are missing. It doesn't know either how far the head of your printer can really go. It takes the plate, the places the printer's own G-code uses, and a bit more.

## The ruler of the layers {#layers}

![The ruler of the layers at the right edge with the number of the layer and its height](pictures/ruler.webp "The upper mark shows the highest layer you see, the lower mark the lowest one.")

- Pull the upper mark down to look into the part.
- Pull the lower mark up to hide the layers below.
- The arrow keys go one layer up or down.
- Press and hold the upper mark, or click it with the right button, for a [pause or another filament at this height](at-a-height.md).

The ruler at the bottom goes through one layer, line by line. That is how you see in which order things are printed.

## The table {#table}

It lists each kind of line with its time, its share of the time, and its filament. The eye at the end hides a kind. Moves without printing are hidden at the start; switch on **Travel** to see where strings can come from.

| Line | What it is |
|---|---|
| Outer wall, Inner wall | the walls |
| Overhang wall | a wall that hangs over by a lot |
| Sparse infill | the infill |
| Internal solid infill | closed layers inside, below the top and above the bottom |
| Top surface, Bottom surface | what you see from above and below |
| Bridge, Internal Bridge | lines that span over air or over infill |
| Gap infill | thin lines that fill what is left between walls |
| Support, Support interface | supports, and their dense lid |
| Brim, Skirt | the edge around the first layer, and the line around everything |
| Prime tower | cleans the nozzle after a change of color |

At the end are the totals: filament for everything and for the model alone, and the time with and without getting ready. The line **Cost** opens the page [What it costs](cost.md).

## Other views {#views}

The list at the top of the table colors the lines by something else:

- **Speed**: how fast each line is really printed, after all limits.
- **Flow**: how much the nozzle melts. Large jumps between neighboring lines can be seen on the part.
- **Layer Height**: useful with layers of different heights.
- **Fan Speed** and **Temperature**: what the filament's settings make of the layers.
- **Filament**: which filament prints what.

## Simpler while it moves {#lighter}

A print has hundreds of thousands of lines. On a device that needs long to draw them all, the program draws a simpler picture while you turn the print or pull a ruler: only the lines you can see, a little straightened. When nothing moves for a moment, the full picture comes back. The layer the ruler is on is always complete.

The program measures whether your device needs that. To decide yourself, set **Lighter preview while it moves** to **Always** or **Never**. In the browser it is at the end of the table in Intermediate and Pro, in the app it is in **Preferences**.

A browser that has no driver for the graphics chip draws with the processor. There a large print keeps the simpler picture also when nothing moves.

## When something changed {#old}

A result belongs to the settings it was made with. When you change a setting or move a part, the program says that the picture is from before, and saving is switched off. Press **Slice again**.

> [!NOTE]
> The time is calculated. Printers with firmware of their own can need more or less. Compare it with the first few prints, then you know the difference.
