---
title: Which version is for me?
short: Which version, and installing it
about: OneSlicer for Android, Chromebook, Linux or the browser: which version fits your device, how to install it, and what your device needs.
---
There are three versions of OneSlicer: for Android, for Linux, and for the browser. They have the same engine, the same printers and the same settings. Pick by the device you want to use.

| Your device | Best choice | Also possible |
|---|---|---|
| Android tablet or phone | Android app (arm64) | Browser |
| Chromebook that runs Android apps | Android app (x86_64 for Intel and AMD, arm64 for ARM) | Browser |
| Chromebook without Android apps, for example from a school | Browser | |
| Linux PC | AppImage or deb package | Browser |
| Windows PC or Mac | Browser | |
| iPhone or iPad | Browser, not tried yet | |

To try OneSlicer without installing anything, [open it in the browser](../app/).

## In the browser {#browser}

1. Open <https://theonlyrealagentp.github.io/OneSlicer/app/>. The first visit fetches about 9 MB. Later visits start from your device, also without a network.
2. Choose your printer. The page asks this once.
3. Open a model.

Your models stay on your device. The page does the slicing itself and uploads nothing.

You need Chrome or Edge 105, Firefox 121, Safari 17, or a newer one. Printing over the network from the page needs Chrome or Edge 147 or newer; see [printing from the web page](print-station.md).

> [!TIP]
> Chrome and Edge can install the page as an app: open the menu of the browser and choose to install the page. It then has a window and an icon of its own.

> [!NOTE]
> The browser keeps your settings and your last plate until you clear its data. Save what you want to keep as a project file.

## On Android {#android}

You need Android 9 or later.

1. On the device, open the [download page](https://github.com/TheOnlyRealAgentP/OneSlicer/releases).
2. Take the file that ends in `arm64.apk`. For a Chromebook with an Intel or AMD processor take `x86_64.apk`.
3. Open the downloaded file. Android asks whether your browser may install apps. Allow it.
4. Start OneSlicer and choose your printer.

A newer version installs over the old one. Your settings and presets stay.

## On a Chromebook {#chromebook}

The version for the browser needs no installation, so begin with that. If your Chromebook can run Android apps, you can install the Android app instead. Both were tried with simulated Chromebook screens, not on a real Chromebook yet.

On a Chromebook that belongs to a school or a company, the people who look after it decide what is allowed. If a page or an app is blocked there, ask them. For schools there is a [page with the facts](for-schools.md), which you can hand to a teacher or the IT department.

## On Linux {#linux}

There are two files on the [download page](https://github.com/TheOnlyRealAgentP/OneSlicer/releases). Both are for 64-bit Intel and AMD processors.

The AppImage runs on most distributions without being installed:

1. Download the file that ends in `.AppImage`.
2. Make it executable. In most file managers: right click, properties, allow running it as a program. In a terminal: `chmod +x OneSlicer-*.AppImage`
3. Start it with a double click.

If it does not start because FUSE is missing, start it in a terminal like this:

```bash
APPIMAGE_EXTRACT_AND_RUN=1 ./OneSlicer-*.AppImage
```

The deb package is for Debian 12, Ubuntu 24.04, their relatives, and newer versions:

```bash
sudo apt install ./oneslicer_*_amd64.deb
```

Your settings and presets are in `~/.local/share/oneslicer`.

## What the versions can't do

Not everything is possible everywhere. A web page can't run Python plugins, for example. The [table of all three](what-each-can-do.md) has the rest.
