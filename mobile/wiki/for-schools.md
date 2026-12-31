---
title: For schools
about: Facts about OneSlicer for teachers and school IT: what the page is, the address it needs, what it stores, which Chrome settings matter, and a letter to copy.
---
This page is for a student who wants to prepare 3D prints on a school Chromebook, and for the teacher or the IT department who decides about it. You can hand it over as it is, or print it.

> [!IMPORTANT]
> The school decides what runs on its devices. If OneSlicer is blocked, please ask, and accept the answer. Nobody should try to get around a block.

## In short {#short}

- OneSlicer turns a 3D model into a print file for a 3D printer. That is called slicing.
- It runs as a web page, without installing anything.
- It needs one address: `https://oneslicer3d.com`. The same page also stands at `https://theonlyrealagentp.github.io`, path `/OneSlicer/`. Either one is enough.
- No account, no ads, no tracking, no chat.
- Models are not uploaded. All the work is done on the Chromebook.
- It is free, and its source is open.

## For the IT department {#it}

### What it is {#what}

OneSlicer Lite is a 3D printing slicer that runs in the browser as WebAssembly. It is a changed version of [OrcaSlicer](https://github.com/OrcaSlicer/OrcaSlicer), under the GNU AGPL, version 3. The [complete source](https://github.com/TheOnlyRealAgentP/OneSlicer) is public. The files come from GitHub Pages.

### What it loads and sends {#network}

| | |
|---|---|
| Address needed | `https://oneslicer3d.com/`, or `https://theonlyrealagentp.github.io/OneSlicer/`. Either one is enough: each has everything and loads nothing from the other. The program is under `app/`, this wiki under `wiki/` |
| Other hosts | none. The page loads no scripts, fonts or pictures from elsewhere |
| First visit | about 9 MB. After that it also starts without a connection, when the page is allowed to store data |
| Sent out | nothing. Models, projects and print files stay on the device until the user saves them |
| Sign-in | none |
| Ads, tracking, chat | none |
| Content of other people | none inside the page |

As with every website, the web server (GitHub) sees the network address of the device that loads the page.

There is a page **Models** with buttons for five sites with 3D models: Printables, MakerWorld, Thingiverse, Thangs and Creality Cloud. They open in a tab of their own, and only when somebody presses them. These sites have content from their users, and some ask for an account. They can stay blocked. OneSlicer works without them and brings 81 objects of its own.

### What it keeps in the browser {#stored}

Settings, presets the user saved, the last plate, recently opened models, and the files of the page itself. All of it is in the browser's storage for the address that was used, and is gone when browsing data is cleared.

If somebody connects the page to a print station, the key for that is kept there too.

### Tested with restrictions {#tested}

In Chrome, on 30 December 2026:

| Restriction | Result |
|---|---|
| Cookies and site data blocked | starts, and slices more slowly. Nothing is kept |
| Pop-ups and downloads restricted | starts |
| No graphics acceleration | starts |
| JavaScript JIT switched off | doesn't start, and says why: the engine needs WebAssembly |

In all of these it contacted no other host. This was tested on a PC, not on a real Chromebook of a school.

### Settings in the Google Admin console {#admin}

These are the ones that can matter, with the name in the Admin console and the name of the policy. All of them are in Google's [help for Chrome policies](https://support.google.com/chrome/a/answer/2657289).

| Setting | Policy | What it means here |
|---|---|---|
| URL blocking | [URLBlocklist](https://chromeenterprise.google/policies/url-blocklist/), [URLAllowlist](https://chromeenterprise.google/policies/url-allowlist/) | If the address is blocked, `oneslicer3d.com` under "Blocked URL exceptions" opens it. The other one is `theonlyrealagentp.github.io/OneSlicer`, which opens only this page, not all of github.io. One of the two is enough |
| JavaScript JIT | [DefaultJavaScriptJitSetting](https://chromeenterprise.google/policies/default-java-script-jit-setting/), [JavaScriptJitAllowedForSites](https://chromeenterprise.google/policies/java-script-jit-allowed-for-sites/) | Without JIT, Chrome may also switch off WebAssembly. Then the page can't start. Single sites can be allowed. The default is on |
| External storage devices | [ExternalStorageDisabled](https://chromeenterprise.google/policies/external-storage-disabled/), [ExternalStorageReadOnly](https://chromeenterprise.google/policies/external-storage-read-only/) | Only needed to write the print file to a memory card. The page itself doesn't need it |
| Local Network Access restrictions | [LocalNetworkAccessBlockedForUrls](https://chromeenterprise.google/policies/local-network-access-blocked-for-urls/) | Only needed to print over the network. Can stay forbidden |
| Download restrictions | DownloadRestrictions | With "Block all downloads" the print file can't be saved |

We found no Chrome policy that is only about WebAssembly. A filter outside of Chrome, for example on the school's network, has settings of its own.

### Printing over the network {#lan}

It is off unless somebody connects it. It needs another device with OneSlicer in the same network, which has been set up for it and shows a code. Chrome asks the user before the page may reach that device. On a school network it can simply stay forbidden: a print file on a memory card does the same.

### What we don't claim {#not}

- No school authority has made, checked or approved OneSlicer.
- There is no contract, no support with guaranteed times, and no warranty.
- There is no certificate for FERPA, COPPA or similar rules. This page has facts about the program. Whether they are enough is for the school to judge.
- It is a [test version](not-tested.md). Nobody has made a real print with it yet.

Questions can be asked in public on [GitHub](https://github.com/TheOnlyRealAgentP/OneSlicer/issues). What the program stores and sends is also in the [privacy policy](../privacy.html).

## For teachers {#teachers}

What students can do with it:

- prepare a print from a finished model, step by step: [Your first print](first-print.md),
- set the size of [83 useful objects](useful-objects.md),
- design parts of their own with sizes in millimeters or inches, and make a [drawing sheet](design-paper.md) of them. There are [16 short lessons](design-lessons.md),
- see before printing how long a print takes, how much filament it needs, and [what it costs](cost.md).

A print can be prepared at school and printed elsewhere, or the other way round. The 3D printer doesn't have to be at the school.

## For you, the student {#student}

### Ask with this text {#letter}

Copy it, change what doesn't fit, and send it to your teacher or the IT department:

```text
Hello,

I would like to use OneSlicer on my school Chromebook. It is a free program
that prepares 3D models for a 3D printer. It runs in the browser, and nothing
has to be installed.

The only address it needs is:
https://oneslicer3d.com/
The same page is also here, and either address is enough:
https://theonlyrealagentp.github.io/OneSlicer/

It has no account, no ads, no tracking and no chat, and it does not upload
my models. The source is open.

Facts for the IT department, with the settings that matter, are here:
https://oneslicer3d.com/wiki/for-schools.html

Could you please check whether I may use it? If you decide against it,
that is fine.

Thank you
```

If the answer is no, you can use OneSlicer at home on a device of your own.

### From the Chromebook to a Bambu Lab A1 {#a1}

You don't need the network for this. The A1 reads a microSD card.

1. Open the page and choose the Bambu Lab A1 as your printer.
2. Open your model, choose the filament, and press **Slice plate**.
3. Look at the preview.
4. Put the microSD card into the Chromebook. Most need an adapter.
5. Press **Save print file** and choose the card. The file ends in `.gcode.3mf`.
6. In the Files app, eject the card.
7. Put it into the A1, choose **Print Files** on its screen, and then your file.

More about this is on the page [Memory card and USB](card-and-usb.md#bambu).

### When the school doesn't allow memory cards {#no-card}

Then Chrome OS says so when you put the card in. Don't try to change that. What you can do:

- Ask whether the school allows it for you, or whether a teacher can copy the file.
- Save the print file in Files or, if the school lets you, in your Google Drive. Copy it to the card at home, on a computer that is yours or your family's.
- Save the project instead (**Save the project (3MF)**). Open it at home in OneSlicer and slice it there. This way you can still change something.
