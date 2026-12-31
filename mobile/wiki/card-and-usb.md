---
title: Print with a memory card or USB stick
short: Memory card and USB
about: Save the print file to a microSD card or USB stick with OneSlicer on Android, Linux or in the browser, and start the print at the printer.
---
This way works with nearly every printer and needs no network.

## Save it {#save}

1. Slice the plate.
2. Put the card or the stick into your device. A tablet needs an adapter.
3. Press **Save to card or stick**. The program finds the card and saves the file.
4. It says when the card can be taken out.

If there are several, it asks which one.

In the browser press **Save print file**. Chrome and Edge ask for the folder, so you can choose the card there. Other browsers put the file into the folder for downloads; copy it to the card yourself.

## Start it at the printer {#start}

Put the card into the printer and choose the file on its screen. The name has the material and the time in it, for example `benchy_PLA_48m30s`.

### Bambu Lab {#bambu}

Bambu Lab printers want a sliced project: a file that ends in `.gcode.3mf`. The program makes it by itself when a Bambu Lab printer is chosen.

1. Save it to the card. It can lie at the top, outside of all folders.
2. On the printer choose **Print Files**, then the file.
3. For several colors the printer asks which slot of the AMS holds which.

### Creality, Prusa, Elegoo, Anycubic and others {#others}

They read `.gcode` files. Older printers show only the first letters of a name and don't like special letters, so keep names short.

## When the printer doesn't show the file {#not-shown}

- Format the card with FAT32. Many printers can't read exFAT or NTFS.
- Try a smaller card. Older printers often have trouble with large ones.
- The file was sliced for another kind of printer. Look at the ending.
- The card was taken out before everything was written. Save again and wait for the message.
