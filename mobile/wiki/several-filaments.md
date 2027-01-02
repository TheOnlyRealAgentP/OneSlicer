---
title: Print with several filaments
short: Several colors and materials
about: Use AMS, CFS or several nozzles in OneSlicer: add filaments, give parts and faces their color, take over the loaded spools, and set the purge tower.
---
With an AMS, a CFS or several nozzles one print can have several colors or materials. Without them, you can still [change the filament at a height](at-a-height.md#two-colors).

## The list of filaments {#list}

The column at the left has the filaments of your project, each with a number and a color.

- *One more:* the plus beside **Project Filaments**.
- *Another color or material:* press the color or the name.
- *Its settings:* the pencil. With several filaments it is in the menu behind the three dots, as **Edit**.

The number is the place in this list. With most printers the slot is chosen when you print. A Prusa takes filament 1 from slot 1: see [the order of the slots](filament-units.md#order).

![Two filaments in the column at the left, with their numbers and colors](pictures/filaments.webp "Each filament of the project has a number, a color and a preset.")

### Take over what is in the printer {#take}

If your printer is [connected](add-a-printer.md) and tells what is in it, press **Take over what is loaded** below the filaments. The list then has the same filaments and colors as the slots. [More about it](filament-units.md#take)

## Give parts their filament {#assign}

- *A whole part:* choose it and press its number on the keyboard, or take **Change Filament** in its menu.
- *A part of an object:* the same in the list of parts. **Split**, **To Parts** separates a file into its bodies first.
- *Single faces:* [paint them](painting.md#colors).
- *Letters:* give the [text](text-and-svg.md) another number.
- *Only walls, infill or supports:* in Pro under Multimaterial, [Filament for Features](settings-multimaterial.md).

## Mixed colors {#mixed}

Two or three filaments of the same material can print thin layers in turn. From a distance they look like one new color. This takes a change of filament in nearly every layer, so it is for printers that change by themselves and don't waste much.

Press **Mix a color** in the browser, **Add Mixed Filament** on Android and Linux. The new color stands below your filaments, with a number of its own.

### From one color to the other {#gradient}

Two filaments can also change over the height: one at the bottom, the other at the top. The switch is **From one to the other over the height** in the browser, **Gradient Effect** on Android and Linux. A line shows how much of the first filament is printed at which height:

- Pull a point to move it.
- Pull the line between two points to make a new one.
- *In the browser:* choose a point to type its numbers or take it out. **Evenly again** makes the line straight.
- *On Android and Linux:* a long press takes a point out.

Every layer is split in two for this. The program turns on the setting it needs.

### A color you don't have {#from-others}

Choose the color you would like for a filament. Then press **Make this color from others** in the box of the filament in the browser, or **Decompose Color** in its menu on Android and Linux. The program looks for the mixture that comes nearest, from your filaments or from the basic colors of the maker, and shows both colors side by side. Basic colors that are missing are added to the list.

## The purge tower {#tower}

After each change there is still the old color in the nozzle. The purge tower cleans it. It stands beside your parts and is as high as the last change.

- Switch it on with **Purge tower** in Intermediate, under Special.
- Pull it to a free place on the plate.
- It needs the same layer height for all parts.

Bambu Lab printers throw most of the old color out at the back and wipe the rest on the tower. Printers with one nozzle for each color purge very little.

## Send it to the printer {#send}

When you print over the network, a picture joins the filaments of the plate with the slots of the printer: the same material first, then the nearest color. It says in words what is wrong. [How to read and change it](filament-units.md#join)

> [!NOTE]
> On a Creality printer one print can't take filament from the CFS and from the spool holder at the same time.

With a memory card, printer and card have to find each other: Bambu Lab printers ask on their screen which slot holds what.

## Materials that go together {#materials}

Different materials in one part have to stick to each other, and they have to like the same plate temperature. PLA with PLA is easy, PETG with PETG too. PLA and PETG don't hold together. That makes them a good pair for [part and support](supports.md#second), and a bad one for two colors.
