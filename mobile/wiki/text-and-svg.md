---
title: Text and drawings on a part
short: Text and SVG
about: Put raised or sunken text on a model, choose font and size, and add logos and line drawings from SVG files in OneSlicer.
---
Names, numbers and logos can go onto any part, also onto a downloaded one.

## Text {#text}

1. Choose the part and press **Text shape** (key <kbd>T</kbd>).
2. Type the text into the box.
3. Pull the text to its place on the part. It follows the surface.
4. Set **Height** and **Depth**.
5. Under **Operation** choose **Join** for raised letters, **Cut** for sunken ones, or **Modifier** to change only settings, such as the filament.

![The box for text with style, font, height, depth and the choice between Join and Cut](pictures/text.webp "The text can be changed at any time: choose it and press Text shape again.")

| Setting | What it does |
|---|---|
| **Use surface** | the letters bend with a round surface |
| **Per glyph** | each letter stands straight on the surface by itself |
| **Keep up** | the text stays upright while you pull it around |
| **Char gap**, **Line gap** | room between letters and lines |
| **Boldness**, **Skew ratio** | thicker or slanted letters |

Without a part, the text becomes an object of its own.

A look you like can be kept with **Save as** under **Style**.

### Letters that print well {#print}

- Take a plain, bold font without fine lines. A line of the letters should be at least as wide as two lines of the nozzle: about 0.9 mm with a 0.4 mm nozzle.
- For raised letters, 0.6 to 1 mm are enough: three to five layers of 0.2 mm.
- Sunken letters 0.6 mm deep can't break off.
- Letters on the upper side come out cleaner than letters on the lower side.

To print raised letters in another color you don't need a second nozzle or a filament changer: [change the filament at that height](at-a-height.md).

## Drawings from SVG files {#svg}

Open an SVG file like a model, or choose **SVG** in the menu of a part. The outlines become a flat shape that you place like text. **Size** and **Depth** are in the box, and again **Join**, **Cut** or **Modifier**.

- Filled shapes and lines with a width are read. Color gradients are not.
- Text in the file has to be turned into paths first. Most drawing programs can do that (in Inkscape: Path, Object to Path).
- **Reload SVG file from disk.** takes over what you changed in the file meanwhile.

To build a part from a drawing instead, open it in the [design tool](design-sketches.md). It reads DXF files as well.
