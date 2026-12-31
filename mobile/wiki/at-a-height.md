---
title: Pause, new color or own code at a height
short: Something at a height
about: Change the filament at a layer, pause the print to put in a magnet or a nut, or add print code at a height in OneSlicer.
---
Something can happen at a certain layer: another color, a pause, or a line of print code of your own. It works with every printer that has a command for it, also without a filament changer.

## Do it {#how}

1. Slice the plate. The preview opens.
2. Pull the upper mark of the layer ruler down, until the layer where it shall happen is the top one you see.
3. Press and hold the mark, or click it with the right button.
4. Choose:

| Entry | What happens before this layer |
|---|---|
| **Add Pause** | the printer stops and waits for you |
| **Change Filament** | everything from here on up is printed with another filament |
| **Add Custom G-code** | your own print code |
| **Add Custom Template** | the code that your printer's settings keep for this |

5. The plate is sliced again with it. If it isn't, press **Slice plate**. The mark stays on the ruler, and you can press it to change it or take it away.

In the browser, press the plus beside the upper mark of the ruler.

## Letters in a second color with one nozzle {#two-colors}

A sign with raised letters needs no filament changer:

1. Slice the sign.
2. Pull the ruler down until only the letters are left above. The layer you want is the first one of the letters.
3. Choose **Add Pause**, or **Change Filament** if your printer does that.
4. When the printer stops, take out the old filament, put in the new one, and push until its color comes out clean.
5. Let it go on.

The [guided example "Two colors"](guided-examples.md) does this with you.

## Put something in {#insert}

For a magnet or a nut:

1. In the design, make a pocket a little deeper than the part you put in: about one layer more.
2. Add the pause at the first layer that closes the pocket.
3. When the printer stops, put the part in. It must not stick out, or the nozzle hits it.

> [!WARNING]
> The nozzle and the plate stay hot during a pause. Keep your fingers away from both.

## When there is no pause {#no-pause}

If **Add Pause** can't be chosen, the settings of your printer have no command for it. If you know the command, for example from the manual, put it into [Pause G-code](settings.md#machine_pause_gcode) in the printer settings.

Two more cases in which it doesn't work:

- When parts are printed one after the other, they share no height. Set the order of the parts to layer by layer.
- With **Vase** the wall is one long line, so there is no change of filament.
