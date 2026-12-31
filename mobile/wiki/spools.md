---
title: My spools
about: Keep track of the filament you have at home in OneSlicer: how much is left on each spool, what it cost, and whether it is enough for the next print.
---
**My spools** is a list of the filament you have at home. It tells you before a print whether the spool still has enough, and the price of the spool counts on the page [What it costs](cost.md). The list stays on your device. Nothing is sent, unless you connect your own [Spoolman](spoolman.md).

## The first spool {#first}

1. Press the small button beside the filament. In the browser it is the button with the spool. You can also open the menu and choose **My spools**.
2. Press **Add it**, or **Add the loaded filament** on the empty page.
3. Choose the color. Check the price and the weight. Add several of the same at once when you bought more.

Everything else can wait: the note, the day you opened it, the weight of the empty spool.

Each spool gets a number. Write it on the real spool with a marker, so that you find the right one.

## Which spool is loaded {#slot}

The number beside a filament is the spool that is loaded there. Press it to choose another one. The filament and the color of your project follow the spool, so what you slice is what is loaded in the printer.

A spool belongs to a printer model. If you have two printers of the same model, they share their slots.

## How much is left {#left}

There are three ways to keep the number right:

- *After a print:* say in [Prints](prints.md) that it went well, and its grams are taken off. Slicing alone takes nothing.
- *With a scale:* put the whole spool on it and type the weight into **Weigh it with the filament on**. The program needs to know once how heavy the empty spool is. If you never weighed one, choose a typical one: cardboard or plastic. The number is then marked with "about".
- *By hand:* type it into **Filament left**.

Each change can be taken back once, with the arrow at the top.

## Not enough {#short}

If the loaded spool has less than the print needs, the program says so before the file is saved or sent, for example "Needs 212 g, 170 g left on spool 1". It also shows the spools of the same material and color that have enough. Choose one and go on, or go on with the first one.

## Running low {#low}

A filament is marked with **Running low** when all its spools of one color together have less than 150 g. **When it runs low** changes that number, for all materials or for one.

## Take it along {#export}

- **Save as a table (CSV)** writes a file for a spreadsheet.
- **Add from a table or a copy** reads such a file, a table of your own, or the export of Spoolman. The first line has to name the columns, for example: Brand, Material, Name, Color, New, Left, Price. Reading the same file twice adds nothing twice.
- In the browser, **Save a copy** saves spools and prints together. Do that now and then: when somebody clears the data of the browser, the list is gone. In the program it is called **Save a copy of spools and prints**.

The copy also carries the list from one device to another. What both devices know is joined: a print that stands in both lists takes its grams once.
