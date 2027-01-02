---
title: Print from the web page through a print station
short: Print station for the browser
about: Print from OneSlicer Lite in the browser on Bambu Lab, Creality and Klipper printers: set up a print station on a tablet, phone or computer, step by step.
---
A web page can't talk to most printers: browsers don't allow it. So OneSlicer Lite uses a helper, the print station. That is the full OneSlicer on another device in your network which already knows your printers.

The way of a print: *web page* → *print station* → *printer*. All of it stays inside your network.

## What you need {#need}

- The Android app or the Linux program, on a device in the same network as the printer. It can be a phone.
- A printer that is [set up](add-a-printer.md#connection) there.
- Chrome or Edge, version 147 or newer, for the web page, on a computer, a Chromebook or Android. Firefox, Safari and every browser on an iPhone or iPad don't allow it yet.

## 1. Switch the station on {#switch-on}

On the device with the app:

1. Open **Device** and press **Print from the web page**.
2. Switch on **Print station**.
3. Press **Connect the web page**. You see an address and a code of six digits, and the same as a picture code.

![The page of the print station: its switch, when it asks before a print, and what it needs](pictures/station.webp "The station is off until you switch it on.")

The code is good for five minutes and for one web page.

## 2. Connect the web page {#connect}

On the device with the browser:

1. Slice your plate.
2. Press **Print over the network** in the preview.
3. Choose **Through a print station**, type the address and the code, and press **Connect**.
4. The browser asks whether this page may use devices in your network. Allow it.

With a phone you can point the camera at the picture code instead of typing.

You do this once for each browser. After that the page finds the station by itself.

## 3. Print {#print}

1. Choose the printer and a slot for each filament.
2. Press **Print**. The page asks whether the plate is empty.
3. At the first print of each browser, the station asks too: **Print** or **No**. So nobody else in your network can start your printer.

The page shows the progress. You can close it; the print goes on. Only the browser that started a print can pause or stop it, or [skip a part](while-it-prints.md#skip) that came loose. The printer's own buttons always work.

## Camera {#camera}

On the station, switch on **Show the camera**. It is off at first. Then the page has a button **Camera** for printers of Creality's K2 series. The picture goes straight from the printer to your browser, not through the station, and stays in your network. Every web page connected to this station can then see it, and switch the printer's light.

The cameras of other printers can only be seen [in the app](add-a-printer.md#camera).

## Settings of the station {#settings}

| Setting | What it does |
|---|---|
| **At the first print of each web page** | asks once for each connected browser. The default |
| **Always** | asks before every print |
| **Never** | prints without asking on this device |
| **Keep it on: switch it on by itself when this program starts** | the station is there after every start |
| **Show the camera** | connected web pages can [see the cameras](#camera) and switch the light. Off at first |
| **Control the printer** | connected web pages can [move, heat and tune](add-a-printer.md#control) your printers, load filament, and see the names of the [files and prints](add-a-printer.md#files) on them. Off at first. The station names the web pages that you let in. Heat from a web page goes off after 30 minutes without a touch, also when the page was closed. Nobody can type G-code from a web page |
| **Remove** beside a web page | this browser can't print here any more |

On Android a notification shows while the station is on. The app may be in the background. If Android ends it after some time, take OneSlicer out of the battery saver.

## How safe is it? {#safety}

- The station only listens inside your network, and only to the page of this project.
- The code is never sent as it is. After five wrong tries it is worth nothing.
- The connection is encrypted.
- The page gets names, models and slots of your printers. It doesn't get addresses, serial numbers or access codes.
- There is one exception: while it shows a [camera](#camera), the browser knows the address of that printer, because the picture comes from there.
- A print file is deleted from the station when it is on the printer.

One part of the encryption is a library that has not been checked by independent experts, as far as we know.

## If it doesn't connect {#problems}

| What you see | What to do |
|---|---|
| The browser doesn't ask, and nothing happens | Is it Chrome or Edge 147 or newer? |
| The page may not use devices in your network | Press the sign before the address, allow **Local network**, try again |
| No answer | Are both devices in the same network? Guest networks often keep devices apart |
| The code is wrong | It is older than five minutes. Make a new one |
| It worked yesterday | The router gave the station a new address. Press **New address** and type it |
| On a computer of a school or company | It may be forbidden there. Save the file instead |

## A station without a screen {#raspberry}

For a home server or a Raspberry Pi there is a small program without a window, `print-station`. It is part of the [source](license-and-source.md#build) and has to be built. It was tested on a PC. The version for the Raspberry Pi was built, but never run.
