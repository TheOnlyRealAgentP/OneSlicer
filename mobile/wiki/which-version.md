---
title: Which version is for me?
short: Which version, and installing it
about: OneSlicer for Android, Chromebook, Linux or the browser: which version fits your device, how to install it, and what your device needs.
---
The full version of OneSlicer is an app for Android and Linux. **OneSlicer Lite** runs in the browser, with nothing to install. All of them have the same engine, the same printers and the same settings. Pick by the device you want to use.

| Your device | Best choice | Also possible |
|---|---|---|
| Android tablet or phone | Android app (arm64) | Lite, in the browser |
| Chromebook that runs Android apps | Android app (x86_64 for Intel and AMD, arm64 for ARM) | Lite, in the browser |
| Chromebook without Android apps, for example from a school | Lite, in the browser | |
| Linux PC | AppImage or deb package | Lite, in the browser |
| Windows PC or Mac | Lite, in the browser | |
| iPhone or iPad | Lite, not tried yet | |

To try OneSlicer without installing anything, [open OneSlicer Lite](../app/).

## OneSlicer Lite in the browser {#browser}

1. Open <https://oneslicer3d.com/app/>. The first visit fetches about 9 MB. Later visits start from your device, also without a network.
2. Choose your printer. The page asks this once.
3. Open a model.

Your models stay on your device. The page does the slicing itself and uploads nothing.

You need Chrome or Edge 105, Firefox 121, Safari 17, or a newer one. Printing over the network from the page needs Chrome or Edge 147 or newer; see [printing from the web page](print-station.md).

### How fast is your device? {#speed}

Press **About this page** (the i at the top) and then **How fast is this device?**. A new window starts OneSlicer Lite as at a visit, slices a 3DBenchy, turns the preview, makes a small design, and says how long each of it took. It takes a minute or two. The window changes nothing of yours and sends nothing. With **Copy the numbers** you can show them to somebody.

### The first address {#first-address}

The page began at <https://theonlyrealagentp.github.io/OneSlicer/app/>. It stays there with the same content, so nothing you saved is lost. A browser keeps your presets, spools and recent models for each address on its own. To take them along, press **Take my things along** in the page at the first address. It opens the new one and moves them. Where the browser opens no window, it makes a file that you open at the new address. Nothing is deleted at the first address. The connection to a printer has a key in it, so it only comes along when you tick it.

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

OneSlicer Lite needs no installation, so begin with that. If your Chromebook can run Android apps, you can install the Android app instead. Both were tried with simulated Chromebook screens, not on a real Chromebook yet.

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

## New versions {#updates}

On Android and Linux, OneSlicer looks for a newer version when it starts. If there is one, a card at the top says what is new. It never stops you:

- **Download** opens your browser with the one file that fits your device. Install it over the old one. Your settings and presets stay.
- **What's new** opens the page of that version.
- **Skip this version** stays quiet until the next one comes.

To look at any time, open the menu and choose **Help**, then **Check for Updates**.

To switch it off, take away the tick at the bottom of the card, or open **Preferences**, **Online**, and switch off **Look for a new version at every start**.

It looks in one place only: the [OneSlicer page on GitHub](https://github.com/TheOnlyRealAgentP/OneSlicer/releases). It never offers versions of OrcaSlicer or other programs, and it never installs anything by itself.

*From Google Play:* Google Play keeps the app up to date, so OneSlicer doesn't look itself.

OneSlicer Lite is always the newest version when you load the page.

## What the versions can't do

Not everything is possible everywhere. A web page can't run Python plugins, for example. The [table of all three](what-each-can-do.md) has the rest.
