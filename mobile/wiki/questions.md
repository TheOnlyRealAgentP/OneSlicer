---
title: Questions
about: Short answers about OneSlicer: cost, accounts, printers, Chromebooks, OrcaSlicer, offline use, safety of the files, languages and what comes next.
---

## About the program {#program}

### What does it cost? {#price}

Nothing. There is no paid version, no ads and no account.

### Is it the same as OrcaSlicer? {#orca}

No. It is an independent, changed version of OrcaSlicer 2.5.5. The slicing engine is the same, with some fixes. The screens, the design tool, the way to printers, the page for the browser and some more are new. The people of OrcaSlicer neither make nor support it, so please don't report problems with OneSlicer there.

### Is it ready to use? {#ready}

It is a test version. Everything in it was tried on a screen, but [nobody has made a real print with it yet](not-tested.md).

### Which languages does it have? {#languages}

The new screens are in English. Many texts that come from OrcaSlicer are translated, and you can choose a language in **Preferences**.

### Who makes it? {#who}

It is a private project, not the product of a company. The [source](license-and-source.md) is open, so everybody can look.

## Devices and printers {#devices}

### Can I slice on a tablet or a phone? {#tablet}

Yes, on the device itself. No computer and no internet connection is needed. A small phone is slower, and large models need memory.

### Does it run on a school Chromebook? {#school}

The page needs no installation. Whether it is allowed is up to the school. Please ask there, and don't look for ways around its rules. There is a [page with facts for schools](for-schools.md) that you can hand over.

### Which printers does it know? {#printers}

More than 450 models of about 70 makers have presets, among them Creality, Bambu Lab, Prusa, Elegoo, Anycubic, Sovol, Qidi, Flashforge, Snapmaker, Voron and RatRig. [Your own](add-a-printer.md#own) can be added.

### Can it print on a Bambu Lab printer without the cloud? {#bambu}

Only without the cloud. The printer needs [LAN Only Mode and Developer Mode](bambu-lab.md), or you carry the file on a card.

### Can it slice for resin printers? {#resin}

No.

## Files {#files}

### Are my models uploaded? {#upload}

No, not even in the browser. Slicing happens on your device. See [privacy](privacy.md).

### Where are my settings? {#where}

On your device: in the app's own storage on Android, in `~/.local/share/oneslicer` on Linux, in the storage of the browser for the page. They don't travel between devices by themselves. [Save presets as a file](presets.md#take-along) to take them along.

### Can I open my projects from OrcaSlicer or Bambu Studio? {#projects}

Yes, 3MF projects open with parts, colors and settings.

## What comes next? {#next}

The list of changes is under [What is new](whats-new.md). Wishes and mistakes belong into the [issues on GitHub](https://github.com/TheOnlyRealAgentP/OneSlicer/issues).
