---
title: Add a printer
about: Choose your printer's preset, add your own printer, and connect it over Wi-Fi so that OneSlicer can print, show its state and its loaded filaments.
---
A printer has two sides in OneSlicer. The *preset* knows the size of the plate, the nozzle and the limits. You always need it. The *connection* sends prints over the network. You can do without it and use a memory card.

## The preset {#preset}

At the first start OneSlicer asks for your printer. Later:

1. Press the name of the printer in the column at the left.
2. Take one from the list, or choose **Select/Remove printers (system presets)** for the list of all.
3. Type a few letters of the name, press the picture, then **Finish**.

There are presets for more than 450 printers. The number under the picture is the size of the nozzles.

### My printer isn't there {#own}

1. Look for a printer of the same make and size. Often only the name differs.
2. If there is none, press **Another printer…**, or **Create printer** in the list of printers.
3. Fill in the plate, the height and the nozzle.
4. Take a template that fits the firmware: Klipper, Marlin or RepRap.
5. Copy the start code from the program you use now, or from the maker's page, into [Machine start G-code](settings.md#machine_start_gcode).

> [!WARNING]
> The first print with an own printer needs special care. Wrong start code can drive the nozzle into the plate. Stay beside the printer with a finger on its switch.

### Values in your own code {#values}

Start code, end code and the code for a layer can hold values that the slicer fills in, such as `[layer_z]` for the height of the layer. You don't have to know their names:

1. In **Pro**, open the code under **Printer**.
2. *In the browser:* press **Values that the slicer fills in**. *On Android and Linux:* the list stands beside the text.
3. Search for a word, for example "temperature", and choose a value. Below it you read what it means.
4. Put it in. It lands where the cursor stands.

## The connection {#connection}

The printer has to be switched on and in the same network as your device.

1. Open **Device** and press **Add printer**.
2. Press **Search in the Wi-Fi**. If your printer isn't found, type the address that it shows in its network settings.
3. Fill in what is asked for. Which code that is depends on the make.
4. Press **Add**.

![The box Add printer with the button Search in the Wi-Fi and a field for the address](pictures/add-printer.webp "Nothing is sent into your network before you press the button.")

What you need:

| Printer | Needs | More |
|---|---|---|
| Bambu Lab | LAN Only Mode, Developer Mode, access code | [Bambu Lab](bambu-lab.md) |
| Creality K1, K2, Hi, Ender-3 V3 | only the address | [Creality](creality.md) |
| Klipper (Voron, Sovol, Qidi and others) | the address, sometimes a key | [Klipper and OctoPrint](klipper-octoprint.md) |
| Prusa with PrusaLink | user name and password | [Prusa](prusa.md) |
| OctoPrint and others | address and key, under **Other connection** | [Klipper and OctoPrint](klipper-octoprint.md#octoprint) |
| all others | a memory card or USB stick | [Card and USB](card-and-usb.md) |

No maker's cloud is used, and no account.

## What you see then {#state}

![The page Device with a connected K2 Plus: its state and temperatures, the filaments in the CFS, and the button to print the current plate](pictures/device.webp "A simulated printer. Of the real ones only a K2 Plus was connected so far.")

- state, temperatures, progress and the time that is left,
- the loaded filaments, how damp it is in the filament unit, and **Take over what is loaded**,
- **Pause**, **Resume** and **Stop**.

## Camera {#camera}

Press **Show the camera** on the page **Device**. It stays on for this printer until you press **Camera off**, and it only runs while you look at this page. Below the picture are the switch for the printer's light, **Save the picture** and **Whole screen**. Nothing is recorded, and the picture stays in your network.

| Camera | Android | Linux | OneSlicer Lite |
| --- | --- | --- | --- |
| Creality K2 series | yes | not yet | through a [print station](print-station.md#camera) |
| older Creality K1, Bambu Lab A1 and P1, most cameras of Klipper printers | yes | yes | no |
| other Bambu Lab printers | not yet | not yet | no |

Is the picture black? Most of these cameras see nothing without the printer's light.

> The camera of a real K2 Plus was seen with the same method, in a browser on a computer. All others were only tried with simulated printers.

## Control it by hand {#control}

Below the slots on the page **Device** stands **Control**. What you find there depends on the mode and on what your printer takes:

| Part | From | What you can do |
| --- | --- | --- |
| **Everything off** | Easy | switch off every heater. It is there while one is on and nothing is printed |
| **Load and unload** | Intermediate | feed a slot of the filament unit into the nozzle, take it out again, read the tag of a spool once more, and dry |
| **Move** | Intermediate | 0.1, 1 or 10 mm with one touch, and the homes |
| **Heat** | Intermediate | nozzle, plate and chamber |
| **Fans** | Intermediate | each fan that the printer lets others set |
| **Tune** | Pro | speed, flow and the height of the nozzle while it prints |
| **Console** | Pro | type a line of G-code, for Klipper and for printers on a USB cable |

OneSlicer takes care of these things:

- While something is printed, nothing moves and the heat stays as it was sliced. Fans, light, speed and the values under **Tune** can be changed.
- It also looks for prints that were started somewhere else: from the printer's own card, or by a program such as OctoPrint. If the printer can't tell, OneSlicer asks you whether nothing prints there. Look at the printer before you answer.
- Before the first move it asks whether the plate is empty. It asks again after every print, and when nothing was moved from here for five minutes.
- An order that had to wait for more than two seconds is left out, so that nothing moves when you don't expect it any more. Touch it again.
- Nozzle and plate only come closer when the printer knows its height. Before that, press **Home Z**. On some printers this warms the nozzle.
- Heat that you switch on here goes off again when nobody touches anything for 30 minutes. In Pro you can change that time. When you close the program on a computer, or remove the printer, the heat goes off right away. OneSlicer repeats the order until the printer says that it is off, and tells you when that doesn't help.
- Heat that somebody switched on at the printer, or with another program, is not switched off after that time. Under **Heat** it says so. **Everything off** switches it off.
- A filament is only loaded when the printer knows what it is, because it heats by that. Before you load another slot of a CFS, unload the one that is in. An AMS does that by itself.
- A filament unit warms all its spools at once. So the one that stands the least decides how warm it gets.
- A typed line that moves, heats or changes something is explained before it is sent.

> [!WARNING]
> OneSlicer can only switch the heat off while it is connected to the printer. The real safety is a limit in the printer itself. Klipper switches off after 10 minutes without work, unless somebody has changed that. Creality's K1, K2 and Hi have no such limit, as far as we know. Under **Heat** you read what OneSlicer knows about your printer. Don't leave a hot printer alone.

**Emergency stop** stands beside the title *Control* and stays in sight while you scroll there. It stops everything at once and needs two touches. It doesn't wait for anything the printer is doing. You read there whether the printer has confirmed it. If it says *No answer*, switch the printer off. Afterwards the printer has to be restarted. To end a print, take **Stop**.

Klipper and printers on a USB cable can be stopped like this. Creality, Bambu Lab and Prusa printers can't be stopped at once from here: switch them off at the printer. The same place says so.

| Printer | What it takes |
| --- | --- |
| Klipper | all but loading and unloading |
| Creality K1, K2, Hi, Ender-3 V3 | move, heat and fans, the speed of a print, and loading from a CFS |
| Bambu Lab in Developer Mode | move, heat and fans, the speed of a print, loading from an AMS, and drying in an AMS 2 Pro or AMS HT |
| on a USB cable | all but loading and unloading, where the board knows the order |
| Prusa with PrusaLink | nothing. Use its own screen |

> Moving by hand, the fans and the light were tried on a real K2 Plus. Everything else was only tried with simulated printers, the emergency stop, too.

## Files and prints {#files}

**Files and prints** shows what lies on the printer: its files, the prints it remembers, and the films of them, each with day, duration and size. It only looks. Starting or deleting something is done at the printer.

| Printer | Files | Prints | Films |
| --- | --- | --- | --- |
| Creality K2 series | yes | yes | yes |
| older Creality | names only | depends on the software | depends on the software |
| Klipper | yes | with the part `[history]` of Moonraker | with the plug-in moonraker-timelapse |
| others | not yet | not yet | not yet |

OneSlicer's own list of your prints is somewhere else: **Prints** in the menu.

## Print {#print}

1. Slice the plate.
2. Press the arrow beside **Export G-code file** and choose **Print**, or open **Device**.
3. Check which filament comes from which slot. [How to read and change the picture](filament-units.md#join)
4. Press **Print**. The program asks **Is the plate empty?** Look at the printer before you answer.

![The box Print the current plate with the slots of the CFS, leveling, and the buttons Print and Only send](pictures/print.webp "Only send puts the file on the printer without starting it.")

Nothing starts by itself, whatever you press before this question.

> [!IMPORTANT]
> The connections were only tested with simulated printers. The page [Not tested yet](not-tested.md) lists what that means. If you try one, tell us how it went.
