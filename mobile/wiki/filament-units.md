---
title: Filament units
about: AMS, CFS, MMU3, INDX and other filament units in OneSlicer: choose yours once, take over the loaded spools, join colors with slots, and what is not possible.
---
A filament unit holds several spools and changes them while the printer prints. OneSlicer asks once which one you have. From then on it takes the right settings.

## Choose your unit {#choose}

The row **Filament unit** stands where you choose printer and filament. Press it and touch the picture of your unit. If you have several, say how many.

What comes with it:

- *The settings of the printer.* A Prusa with MMU3 or INDX and a K1 with CFS-C have settings of their own.
- *The number of filaments.* There is one for each slot. Take out what you don't need.
- *Where the old color goes.* Some units throw it out at the back, others need a tower beside the part.

If the printer is [connected](add-a-printer.md) and tells what it has, the program only asks whether to use it. An INDX doesn't say how many tools it has, so you are asked for that.

## Take over what is loaded {#take}

A connected printer with an AMS or a CFS knows its spools. **Take over what is loaded** makes the filaments of the project the same as those in the slots.

Look at the list before you say yes. For each slot it shows the setting the program has chosen. A slot the printer knows nothing about is marked: choose what is in it.

This is how it is at that moment. When somebody changes a spool later, the program says so and offers to take them over again.

## Before the print {#join}

The picture shows the filaments of the plate on the left and the slots of the printer on the right. A line joins each filament with the slot it comes from. The program begins with the same material, then takes the nearest color.

- *Change it:* drag a filament to another slot, or touch the filament and then the slot.
- *Another material:* the program says which one is in the slot, and only prints after you have switched on **Print it like this all the same**.
- *Not enough on the spool:* it says how much is needed, about how much is left, and which slot has the same.
- *An empty slot:* there is nothing to print with, so choose another one.
- *The spool holder:* most Bambu Lab printers can use it in the same print as the AMS. The A1, the A1 mini and Creality printers can't.

### When a spool runs out {#refill}

AMS and CFS can go on with another spool of the same filament. The switch is **Refill from the same filament**, below the picture. It is a setting of the printer and stays there. With the other units it is set at the printer.

## The order of the slots {#order}

Some printers can't be told which slot to use. They take the order from the print file: filament 1 comes from slot 1. All Prusa units work like this.

Below the filaments there is **Filaments and slots**, or **Filaments and tools**. Put them in the order your spools hang in. Everything that is printed from a filament moves along: parts, painted faces, supports. If the plate is sliced already, **Slice again with this order** does both.

When something still doesn't fit, a Prusa shows its own list on its screen and waits for you there.

## With a memory card {#card}

After saving for a card the program shows which spool belongs in which slot. An AMS or a CFS asks for the slots at the printer's screen, a Prusa takes them from the file.

## What each can do {#table}

{{units}}

*Tells us* means what a connected printer says about its slots. How much is left is only known for spools with a chip of the maker.

## What isn't possible, and why {#limits}

{{unit-notes}}

> [!IMPORTANT]
> Nobody has tried any of these units with OneSlicer yet. What stands here comes from source code and from the makers' pages. See [Not tested yet](not-tested.md#printers).
