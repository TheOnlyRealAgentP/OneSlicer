---
title: Your first print
about: From a model file to a print file in ten minutes: choose the printer, open a model, pick quality and strength, slice, look at the preview, print.
---
This page takes you from a model file to a finished print file. Stay in **Easy** for it. You need a model, for example an STL file, and the name of your printer.

## 1. Choose your printer {#printer}

When you start OneSlicer for the first time, it asks for your printer.

1. Type the name, for example `k1c` or `a1`.
2. Press the picture of your printer.
3. Press **Finish**.

![The window "Printer Selection" with "k1c" typed into the search: two printers are found, Creality K1C and Creality K1C_CFS-C](pictures/first-printer.webp "Search by name. The sizes under the picture are the nozzles there are presets for.")

You now see the build plate of your printer. If your printer is not in the list, press **Another printer…**.

## 2. Open a model {#model}

Press the plus at the left end of the row of tools, or drag the file onto the window. The model lands on a free place of the plate.

No model at hand? The page **Models** has a [guided example](guided-examples.md) for your first print, and [83 useful objects](useful-objects.md).

## 3. Check printer, plate and filament {#check}

The column at the left has them from top to bottom:

1. The printer, and its nozzle.
2. **Plate Type**: the surface that lies in your printer. It decides how hot the plate gets, so it has to be the right one.
3. The filament. If your brand is not in the list, take the plain one for your material, for example **Generic PLA**.

## 4. Choose quality and strength {#choose}

![OneSlicer in Easy: printer and filament at the left, below them pictures for quality and strength, and the plate at the right](pictures/easy.webp "Easy has only the choices that matter for most prints.")

| Choice | Take | When |
|---|---|---|
| Quality | **Standard** | almost always |
| | **Fine** | small parts, round tops, figures |
| | **Fast** | large parts that nobody looks at closely |
| Strength | **Standard** | almost always |
| | **Light** | decoration, models to look at |
| | **Strong** | hooks, brackets, tools |
| | **Extra strong** | heavy loads |
| | **Impact** | things that get knocked or dropped, best in PETG, ASA or TPU |

Switch on **Supports where needed** when the program says that something hangs in the air.

## 5. Slice {#slice}

Press **Slice plate**. After a few seconds the preview opens by itself.

![The preview of a sliced boat: a table with the time and the filament of each kind of line, and a ruler with the layers at the right](pictures/preview.webp "The preview. At the lower end of the table: how much filament, how long.")

## 6. Look before you print {#look}

- Pull the yellow mark of the ruler at the right down and up again. You see each layer as it will be printed.
- Does the first layer touch the plate everywhere it should?
- Does anything begin in the air? Then you need supports.

> [!WARNING]
> This is a test version, and nobody has made a real print with it yet. Always do this step, and stay with the printer while it prints the first layers.

## 7. To the printer {#to-the-printer}

- *With a memory card or a USB stick:* put it into your device and press **Save to card or stick**. The program looks for the card, saves the print file on it and tells you when you can take it out. [More on cards](card-and-usb.md)
- *As a file:* press **Export G-code file** and choose a folder.
- *Over the network:* [set up your printer](add-a-printer.md) once, then choose **Print** in the menu beside the button.

## And then? {#then}

- Something went wrong: [problems with the print](print-problems.md)
- Stronger, nicer, quicker: [layers](layers.md), [walls](walls.md), [strength against time](strength-and-time.md)
- More guided examples: [ten of them](guided-examples.md) are built in
