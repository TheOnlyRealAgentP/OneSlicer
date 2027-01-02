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

## Put a spool into a slot of the printer {#printer}

A filament unit only knows by itself what is on a spool with the maker's own tag. For every other spool somebody has to enter it. OneSlicer can do that for you on Creality printers with a CFS:

1. Hang the spool in the slot.
2. Open the spool in **My spools** and press **Put into a slot**, or touch the slot on the page of the printer.
3. Choose the slot or the spool. The printer then shows the same filament and color.

A printer only takes what is in its own list. When your filament is not in there, OneSlicer shows the closest entry and asks first. Your project still uses your own filament settings, not those of the closest entry.

- It works when the printer is connected and not printing.
- **Put back what was there** undoes it.
- When the printer shows something else later, for example after it was switched off, the page of the printer says so. You can put the spool in again with one touch.
- When the printer has read a tag in the slot, OneSlicer asks before it changes anything.

In the browser this works through a [print station](print-station.md).

> OneSlicer has only tried this with simulated printers. The same order was sent once to a real K2 Plus by a small test program, and the printer took it. Look at the screen of the printer after the first time.

## Scan the tag of a spool {#scan}

Some spools have a small tag inside. An Android phone with NFC can read it: press **Scan** in **My spools**, or **Scan the spool** when you choose what hangs in a slot of the printer, and hold the tag against the back of the phone.

- Tags in an open format (*OpenPrintTag*, *OpenSpool*, *TigerTag*) say the brand, material, color and weight. OneSlicer shows what it found and asks whether that is right.
- Tags of Bambu Lab and Creality are locked by their makers. OneSlicer doesn't open them. You say once which spool it is, and OneSlicer knows it by the number of the tag from then on.

The second time nothing is asked. A spool can have several tags. The numbers stay on your device, and nothing is ever written to a tag.

Most tablets, and all computers and browsers, have no way to scan. That is no problem: the phone writes the slot of the printer itself. Connect the printer in OneSlicer on the phone, touch the slot, and scan. Every other device that is connected to the printer then sees what hangs there.

> Not tried with a real phone and a real tag yet.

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
