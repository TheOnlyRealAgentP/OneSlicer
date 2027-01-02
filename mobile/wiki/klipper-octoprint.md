---
title: Klipper, OctoPrint and other connections
short: Klipper and OctoPrint
about: Connect Klipper printers with Moonraker, Mainsail or Fluidd, and OctoPrint and other hosts to OneSlicer, also directly from the browser.
---

## Klipper with Moonraker {#klipper}

Mainsail and Fluidd are pages for Klipper printers. Behind both is a program called Moonraker, and OneSlicer talks to that.

1. Open **Device**, **Add printer**, **Search in the Wi-Fi**, or type the address you use for Mainsail or Fluidd.
2. Most home networks need nothing more. If it asks, enter the **API key** from the settings of Mainsail or Fluidd, or your user name and password.
3. Press **Add**.

The file is checked after it was sent, so that a damaged one is never printed.

Under **Move by hand** you move the head while nothing is printed. If another program, such as OctoPrint, is printing through the same Klipper, the printer shows as **Busy** here, and it can't be moved. If a heater is on that was not switched on from here, OneSlicer first asks you: *Is nothing printing right now?* Look at the printer before you answer.

## Bed level {#mesh}

A Klipper printer can measure its plate at many points and print the first layer along the bumps. OneSlicer shows what it measured.

1. Open **Device** and choose the printer. In the browser press **Print over the network** in the preview.
2. Press **Bed level**.

You see the plate from the front as a colored surface. Blue is too low, red is too high, gray is just right. The line above says by how much the highest and lowest points differ, and below the picture you read where they are. The slider **Turn** turns the picture. The bumps are drawn much larger than they are.

If the printer keeps several measurements, choose one below the picture. **All numbers** shows every point in millimeters.

The printer makes up for small differences while it prints. If it is more than a millimeter, look at the screws of the plate and at what lies under it.

Nothing is measured from here. Start that at the printer or in Mainsail or Fluidd, with a warm and empty plate.

## OctoPrint and others {#octoprint}

These are under **Other connection** on the page **Device**. It is the way OrcaSlicer does it: the connection is kept with the printer, and the printer's own page can be opened.

1. Press **Other connection**, or the Wi-Fi sign beside the printer in the column at the left.
2. Choose the kind of host.
3. Type the address and the key.
4. Press **Test**. When it works, press OK.

For OctoPrint, a key is made in OctoPrint under Settings, Application Keys, or in your [user settings](https://docs.octoprint.org/en/main/api/general.html).

What works here is sending the file, and starting it if the host allows that. State and temperatures are on the printer's own page.

## From the browser, without a station {#from-the-page}

OneSlicer Lite, the version for the browser, can reach Klipper and OctoPrint directly, when their owner allows this page once.

*Klipper.* Add the page to the file `moonraker.conf`, then restart Moonraker:

```ini
[authorization]
cors_domains:
    https://oneslicer3d.com
```

If you use the page at its first address, write `https://theonlyrealagentp.github.io` there instead. The page names the right one when a printer doesn't answer.

If there is an `[authorization]` part already, add only the line with the address. More is in the [documentation of Moonraker](https://moonraker.readthedocs.io/en/latest/configuration/).

*OctoPrint.* In the settings under API, tick "Allow Cross Origin Resource Sharing (CORS)". If it doesn't work right away, restart OctoPrint.

Then press **Print over the network** in the page, choose **Directly**, and type the address.

> [!WARNING]
> With this setting, every page at that address may talk to your printer. At the moment that is only this project. If you don't want it, use the [print station](print-station.md).

PrusaLink has no such setting, so it can't be reached from the browser.
