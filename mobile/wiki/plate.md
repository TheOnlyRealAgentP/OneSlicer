---
title: The plate
short: Plate, several plates, arranging
about: Put models on the build plate, choose the right plate type, arrange parts, work with several plates, and give a plate settings of its own.
---
The plate you see is the one of your printer, in its real size. What stands on it is printed. What reaches over the edge is not.

## Put a model on it {#add}

Press **Add** (the plus), press <kbd>Ctrl</kbd> <kbd>I</kbd>, or drag a file onto the window. You can choose several files at once. Each new part gets a free place.

STL, 3MF, STEP, OBJ, AMF and ZIP files can be opened; the [list of formats](file-formats.md) says more.

A 3MF file can be a whole project with settings of its own. Then the program asks whether you want the settings too, or only the models.

Simple shapes are in the menu of the plate: right button or long press on an empty place, then **Add Primitive**. Test models are under **Add Handy models**.

## Choose the plate type {#type}

**Plate Type** is the surface that lies in your printer. Each surface has a temperature of its own in the filament's settings, so a wrong choice here means a wrong temperature.

| Plate type | What it looks like |
|---|---|
| **Textured PEI Plate** | rough, often gold or black |
| **Smooth High Temp Plate** | smooth, shiny or matte PEI |
| **Smooth Cool Plate**, **Textured Cool Plate** | for PLA at a low plate temperature |
| **Engineering Plate** | for materials that need a hot plate, like ABS and nylon |
| **Cool Plate (SuperTack)** | a cool plate of Bambu Lab that holds without glue |

Your printer's preset begins with the plate the printer is sold with. Printers that know only one kind of plate don't let you choose.

> [!NOTE]
> If the temperature of a plate type is 0 for your filament, the maker says that this filament is not for this plate. The program warns you then.

## Arrange {#arrange}

**Arrange all objects** in the row of tools gives every part a good place. You can set the **Gap between parts**, whether **Parts may be turned**, and **One plate per color**. With several plates you choose between **This plate** and **All plates**.

**Use a different spot each time** means less wear: small prints go where the plate has been used least. The program knows that from your [prints](prints.md) on this printer. It is off until you switch it on. Round plates, locked plates and plates with a purge tower are arranged as usual.

**Auto orient** turns parts so that they stand well and need few supports.

## Several plates {#several}

A project can have several plates. They are sliced one by one or all together, and each gives a print file of its own.

- *A new plate:* **Add plate** in the row of tools.
- *Go to a plate:* press its number.
- *Slice them all:* the arrow beside **Slice plate** offers **Slice all**.

The number of a plate, for example **Plate 1**, opens its menu:

![The menu of a plate with Plate Settings, Arrange, Auto orient and Lock](pictures/plate-menu.webp "A press on the number of the plate.")

| Entry | What it does |
|---|---|
| **Plate Settings** | name, plate type, print sequence and vase only for this plate |
| **Arrange** | arranges this plate |
| **Auto orient** | turns the parts of this plate |
| **Lock** | nothing on this plate is moved by arranging |
| **Order By** | sorts the parts of the list by name, filament, height or size |
| **Move the current plate to the front** | makes it the first one |
| **Delete Plate** | removes the plate; its parts stay beside the others |

## Part by part instead of layer by layer {#sequence}

Usually all parts of a plate grow together. With **Order of the parts** in Intermediate, under Special, they are printed one after the other. If something goes wrong, the finished parts are safe, and there are no threads between the parts.

It needs room: the head must be able to pass the finished parts. The program checks this and says when parts stand too close or are too tall.

## When a part reaches over the edge {#edge}

A notice says so and offers to move the part onto the plate. If it is too large, make it smaller under **Size**, or [cut it in two](cut.md).
