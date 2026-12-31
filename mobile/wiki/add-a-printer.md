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
| OctoPrint and others | address and key, under **Other connection** | [Klipper and OctoPrint](klipper-octoprint.md#octoprint) |
| all others | a memory card or USB stick | [Card and USB](card-and-usb.md) |

No maker's cloud is used, and no account.

## What you see then {#state}

![The page Device with a connected K2 Plus: its state and temperatures, the filaments in the CFS, and the button to print the current plate](pictures/device.webp "A simulated printer. Real ones look the same, but were not tried yet.")

- state, temperatures, progress and the time that is left,
- the loaded filaments, with **Use these filaments in the project**,
- the camera, where the printer has one that can be read,
- **Pause**, **Resume** and **Stop**.

## Print {#print}

1. Slice the plate.
2. Press the arrow beside **Export G-code file** and choose **Print**, or open **Device**.
3. Choose a slot for each filament.
4. Press **Print**. The program asks **Is the plate empty?** Look at the printer before you answer.

![The box Print the current plate with the slots of the CFS, leveling, and the buttons Print and Only send](pictures/print.webp "Only send puts the file on the printer without starting it.")

Nothing starts by itself, whatever you press before this question.

> [!IMPORTANT]
> The connections were only tested with simulated printers. The page [Not tested yet](not-tested.md) lists what that means. If you try one, tell us how it went.
