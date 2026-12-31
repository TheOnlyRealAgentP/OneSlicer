---
title: Klipper, OctoPrint and other connections
short: Klipper and OctoPrint
about: Connect Klipper printers with Moonraker, Mainsail or Fluidd, and OctoPrint, PrusaLink and other hosts to OneSlicer, also directly from the browser.
---

## Klipper with Moonraker {#klipper}

Mainsail and Fluidd are pages for Klipper printers. Behind both is a program called Moonraker, and OneSlicer talks to that.

1. Open **Device**, **Add printer**, **Search in the Wi-Fi**, or type the address you use for Mainsail or Fluidd.
2. Most home networks need nothing more. If it asks, enter the **API key** from the settings of Mainsail or Fluidd, or your user name and password.
3. Press **Add**.

The file is checked after it was sent, so that a damaged one is never printed.

## OctoPrint, PrusaLink and others {#octoprint}

These are under **Other connection** on the page **Device**. It is the way OrcaSlicer does it: the connection is kept with the printer, and the printer's own page can be opened.

1. Press **Other connection**, or the Wi-Fi sign beside the printer in the column at the left.
2. Choose the kind of host.
3. Type the address and the key.
4. Press **Test**. When it works, press OK.

For OctoPrint, a key is made in OctoPrint under Settings, Application Keys, or in your [user settings](https://docs.octoprint.org/en/main/api/general.html).

What works here is sending the file, and starting it if the host allows that. State and temperatures are on the printer's own page.

## From the browser, without a station {#from-the-page}

The version for the browser can reach Klipper and OctoPrint directly, when their owner allows this page once.

*Klipper.* Add the page to the file `moonraker.conf`, then restart Moonraker:

```ini
[authorization]
cors_domains:
    https://theonlyrealagentp.github.io
```

If there is an `[authorization]` part already, add only the line with the address. More is in the [documentation of Moonraker](https://moonraker.readthedocs.io/en/latest/configuration/).

*OctoPrint.* In the settings under API, tick "Allow Cross Origin Resource Sharing (CORS)". If it doesn't work right away, restart OctoPrint.

Then press **Print over the network** in the page, choose **Directly**, and type the address.

> [!WARNING]
> With this setting, every page at that address may talk to your printer. At the moment that is only this project. If you don't want it, use the [print station](print-station.md).

PrusaLink has no such setting, so it can't be reached from the browser.
