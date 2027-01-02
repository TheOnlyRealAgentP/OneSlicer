---
title: Change a downloaded model
about: Edit STL, 3MF and STEP files in OneSlicer: make holes wider, pull sides, add text, close holes, and what works with free shapes like figures.
---
An STL file is only a skin of triangles. It doesn't know what a hole is. The design tool looks for flat faces, round holes and edges when it opens such a file, so that you can change them as if you had made the part yourself.

## Open it {#open}

- *From the plate:* choose the part and press **Edit the shape**.
- *From a file:* **Open** in the design tool.
- *From a model site:* choose **Edit it first** when the program asks.

In Easy and Intermediate the preparation runs by itself. In Pro you can choose:

| Choice | What it does |
|---|---|
| **Prepare it automatically** | closes gaps, finds flat faces, round holes and edges |
| **Choose what is done** | you pick the steps |
| **Open it as it is** | keeps every triangle |

The model is in the picture as soon as the file is read. Closing gaps and finding faces goes on behind it, and **Cancel** stops that.

STEP files already know their faces and are exact. Take them when you have the choice.

## What you can change {#change}

| You want | Do this |
|---|---|
| a wider hole | touch the rim of the hole and type the diameter |
| no hole | touch it and press **Remove**. The part closes over it |
| a longer part | touch the side and pull the arrow |
| a new hole | **Hole**, then touch the face |
| a name on it | **Text**, then touch the face |
| a softer edge | **Round**, then touch the edge |
| something added | any shape with **Adds** |
| a piece cut off | a box with **Cuts** |
| a hollow inside | [**Hollow**](design-tools.md#hollow) |

**Show the changes** colors what was added and what was taken away. **Back to the original** brings the model as it came.

## Figures and other free shapes {#free}

A figure has no flat sides that could be pulled. You can still drill it, cut it, hollow it out, write on it and join it with shapes. To put a base under a figure, add a cylinder and let it overlap by a millimeter.

## What stays {#stays}

When the part came from the plate, its name, color, settings and place stay. Paint moves along with the surface. On faces you pull or take away, it goes, and the tool tells you before.

## Limits {#limits}

- Up to 4 million triangles were tried. On a laptop a model of that size took 25 seconds and 1.5 GB of memory. When your device has less, [simplify](measure-and-combine.md#simplify) the model first.
- A large part is drawn with fewer triangles while you turn it, when the device is too slow for all of them. As soon as the view stands still, all are there again. What you touch is always the exact part.
- Some models are so broken that a place can't be settled. The tool marks it and says so. Look at these places in the preview.
- The maker's license still counts. A model with "no changes" may be changed for yourself, but not passed on.
