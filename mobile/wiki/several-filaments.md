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

The number is only the place in this list. Which slot of the printer it comes from is chosen when you print.

![Two filaments in the column at the left, with their numbers and colors](pictures/filaments.webp "Each filament of the project has a number, a color and a preset.")

### Take over what is in the printer {#take}

If your printer is [connected](add-a-printer.md), open **Device** and press **Use these filaments in the project**. The list then has the same filaments and colors as the slots of the printer.

## Give parts their filament {#assign}

- *A whole part:* choose it and press its number on the keyboard, or take **Change Filament** in its menu.
- *A part of an object:* the same in the list of parts. **Split**, **To Parts** separates a file into its bodies first.
- *Single faces:* [paint them](painting.md#colors).
- *Letters:* give the [text](text-and-svg.md) another number.
- *Only walls, infill or supports:* in Pro under Multimaterial, [Filament for Features](settings-multimaterial.md).

## The purge tower {#tower}

After each change there is still the old color in the nozzle. The purge tower cleans it. It stands beside your parts and is as high as the last change.

- Switch it on with **Purge tower** in Intermediate, under Special.
- Pull it to a free place on the plate.
- It needs the same layer height for all parts.

Bambu Lab printers throw most of the old color out at the back and wipe the rest on the tower. Printers with one nozzle for each color purge very little.

## Send it to the printer {#send}

When you print over the network, the program shows each filament of the project beside the slots of the printer and proposes the slot with the same material and the nearest color. Check it before you press **Print**.

> [!NOTE]
> On a Creality printer one print can't take filament from the CFS and from the spool holder at the same time.

With a memory card, printer and card have to find each other: Bambu Lab printers ask on their screen which slot holds what.

## Materials that go together {#materials}

Different materials in one part have to stick to each other, and they have to like the same plate temperature. PLA with PLA is easy, PETG with PETG too. PLA and PETG don't hold together. That makes them a good pair for [part and support](supports.md#second), and a bad one for two colors.
