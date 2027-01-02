---
title: Bambu Lab printers
short: Bambu Lab
about: Print on Bambu Lab A1, P1, X1, H2 and other models over your own network with LAN Only Mode and Developer Mode, and what you give up for it.
---
OneSlicer talks to Bambu Lab printers inside your network, without Bambu's cloud. For that the printer needs two switches: LAN Only Mode and Developer Mode. This is the way the maker leaves open for other programs.

## What you give up {#give-up}

> [!IMPORTANT]
> With these modes on, the printer is no longer connected to Bambu's cloud. The phone app Bambu Handy and printing from far away stop working. Bambu Lab gives no support for Developer Mode. You can switch both off again at any time.

Bambu Lab explains this in its [announcement](https://blog.bambulab.com/updates-and-third-party-integration-with-bambu-connect) and on the wiki page [Enable Developer Mode](https://wiki.bambulab.com/en/knowledge-sharing/enable-developer-mode).

If you don't want that, save the print file to the [memory card](card-and-usb.md#bambu). This works with every Bambu Lab printer that has a card slot, and changes nothing on the printer.

## On the printer {#on-the-printer}

1. Open the network settings on the screen of the printer.
2. Switch on LAN Only Mode.
3. Switch on Developer Mode. It only shows up when LAN Only Mode is on.
4. Write down the access code, 8 letters and digits, and the address of the printer.

Names and places of these entries differ from model to model. If there is no Developer Mode, the printer needs newer firmware.

## In OneSlicer {#in-the-program}

1. Open **Device**, **Add printer**, **Search in the Wi-Fi**. The printer calls out every few seconds, so give the search a moment.
2. Choose the printer and type the **Access code**.
3. Press **Add**.

![Adding a Bambu Lab A1: a sentence on LAN Only Mode and Developer Mode, a field for a name and one for the access code](pictures/add-bambu.webp "The program says where the code is.")

At the first connection the program remembers the certificate of the printer. If it changes later, for example after a reset of the printer, the program asks you before it goes on.

## AMS {#ams}

The slots of the AMS are shown with material and color, and how damp it is in there. AMS, AMS lite, AMS 2 Pro and AMS HT are told apart by themselves. When you print, each filament of the project gets a slot: see [Filament units](filament-units.md).

## When it doesn't work {#problems}

| What you see | Why, and what to do |
|---|---|
| The printer is not found | It is in another network, for example the guest network. Type the address by hand |
| The code is refused | It changes when LAN Only Mode is switched off and on. Read it again |
| It connects, but refuses to print | Developer Mode is off. Some models only say this when an order comes |
| The print file is refused | It was sliced for another model. Choose the right printer and slice again |

## Calibration {#calibration}

Bambu Lab printers measure their input shaping themselves, so the two tests for it are not offered. Start the calibration on the printer. Temperature, flow and pressure advance can be [tested](calibration-tests.md) as with other printers.
