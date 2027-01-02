---
title: Print over a USB cable
short: USB cable
about: Connect an older 3D printer with Marlin to your computer, tablet or Chromebook with a USB cable and print on it from OneSlicer, without a network.
---
Many printers have no network, but a USB socket: the Ender-3, the Prusa MK3 and lots of others with *Marlin* inside. OneSlicer can print on them over the cable.

> [!IMPORTANT]
> New: not yet tried with a real printer, only with a simulated one, also over a cable that loses and breaks bytes. Stay with it while it prints.

The print comes from your device, line by line, until it is done. So the device has to stay on and connected all the time. For a long print a [memory card](card-and-usb.md) is the safer way: then the printer needs nobody.

## Connect it {#connect}

1. Switch the printer on and plug it into your device. The cable has to be one for data. Some only charge.
2. Open **Device** and press **Add printer**.
3. Under **Plugged into this device:** touch your printer, then press **Add**.

On a tablet or phone you need an adapter to USB (OTG), and Android asks whether the app may use the printer. Allow it.

Most printers restart when a program connects. That is normal, but don't connect while the printer works on a print from its card: it would be lost. So OneSlicer never connects a cable by itself. After a restart of the program press **Connect**.

Connecting only asks the printer for its name, its temperatures and whether it prints from its card. Nothing heats or moves before you press something.

## In the browser {#browser}

It works in Chrome and Edge on a computer or Chromebook, not on phones and tablets.

1. Slice the plate and press **Print over the network** in the preview.
2. Choose **USB cable**, then press **Connect**. The browser shows a list: choose the printer.
3. Press **Print**, and say that the plate is empty.

Leave the page open until the print is done. The browser asks before you close it.

## While it prints {#while}

**Pause** lifts the nozzle and keeps everything warm. **Resume**, in the browser **Go on**, continues at the same place. **Stop** ends the print and switches the heaters off.

The device doesn't fall asleep during the print, but it needs power. Plug in a laptop, and don't close its lid. A tablet with only one socket can't charge at the same time, unless the adapter has a second one.

> [!WARNING]
> If the cable comes loose, the print is lost. The printer stands still, and nozzle and plate can stay hot. Go there and switch the heaters off by hand: in the printer's own menu, often called *Cooldown*, or with its power switch.

## Move by hand {#move}

While nothing is printed, you can move the head. In the program it is under **Control**, part [**Move**](add-a-printer.md#control), in the browser below the temperatures. Keep your hands away from the printer. After switching it on, let it find its start first: **Home X and Y**, then **Home Z**, in the browser just **Home**. Else the head can run into the end.

The browser's **Warm up** goes off again after 30 minutes when you press nothing, as long as the page stays open. It also goes off when you disconnect.

Before every move the printer is asked whether it prints from its own card. If it does, nothing is moved or heated, and OneSlicer says so. Some printers can't answer that, or only say that a file is open. Others have a heater on that was not switched on from here, which can be a paused print or a second screen with a card of its own. Then OneSlicer asks you: *Is nothing printing right now?* Look at the printer first. Your answer holds for two minutes after the last move, as long as no other heater goes on.

## If it doesn't work {#problems}

| What you see | What helps |
|---|---|
| The printer isn't in the list | Another cable, another socket. Is the printer on? On Linux you can also type the name of the port, such as `/dev/ttyS0`, instead of an address |
| This user may not use the cable | Linux: add your user to the group for serial ports, as the message says, then log in again |
| Another program uses the cable | Close OctoPrint, Cura or whatever else is connected |
| The board does not answer | It has to run Marlin. A board with Klipper only talks to its own computer: [connect to that one](klipper-octoprint.md) over the network |
| The cable delivers broken data | A shorter cable, away from motors and power supplies |
