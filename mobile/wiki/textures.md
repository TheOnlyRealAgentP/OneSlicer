---
title: A texture on a surface
short: Textures
about: Give a surface the look of wood, bricks or a picture of your own. Paint where it goes, choose how deep it is, see the relief, and bake it into the part.
---
The tool **Texture displacement** presses a picture into a surface: bright places stand out, dark ones stay where they are. The result is real shape, so it prints with any filament and any printer.

## How it goes {#steps}

1. Choose a part and open **Texture displacement**. In the browser the button is called **Texture**.
2. Press the picture of the layer and choose a texture. There are 43 in the program.
3. Paint where it shall be: with **Brush**, one triangle at a time with **Face**, or a whole side with **Connected area**. **Select whole model** paints everything.
4. Set **Depth** and **Tile size**. The view shows the relief as it will be.
5. Press **Bake**. Now the relief is part of the model. Undo takes it back.

Until you press **Bake** nothing is changed: slicing prints the smooth part.

![A cube with a brick texture and the box of the tool with depth, tile size and rotation](pictures/texture.webp "The view shows the relief before it is baked.")

## How deep, how large {#size}

| Setting | What it does |
|---|---|
| **Depth** | how far the brightest places stand out. Two or three line widths are easy to see and easy to print: 0.4 to 1 mm |
| **Tile size** | how much of the surface one picture covers before it repeats |
| **Rotation** | turns the picture |
| **Midlevel** | which brightness stays at the surface. Above 0 the dark places go into the part |
| **Smoothing** | takes away fine grain |
| **Edge fade** | lets the relief run out before the edge of the paint |
| **Invert** | dark stands out instead of bright |
| **Tile** | off: the picture is there once. **Mirrored repeat** hides the seams of a picture that doesn't fit together |

Details smaller than the line width don't print. On the top of a part the relief has steps as high as the layers, so thin layers help there. On the sides it comes out best.

## A picture of your own {#own}

In the list of textures press the plus sign, or "Add a picture" in the browser. PNG, JPG and BMP work. The picture stays on your device, also in the browser. The gear beside a layer opens **Adjust image** with brightness, contrast, sharpness and blur.

A picture in color can bring its colors along. Turn on **Colors**. The program picks the nearest filaments from your list, and with **Mix filaments** it also mixes two of them.

## How the picture is laid on {#mapping}

| **Mapping** | Good for |
|---|---|
| **Triplanar (blended)** | nearly everything. The picture comes from six sides and blends at the edges |
| **Cylindrical** | vases, cups, handles |
| **Spherical** | balls and heads |
| **Unwrap (LSCM)** | surfaces where you want to place the picture yourself |
| **From view** | a logo on one side, seen from where you look now |
| **Model UV** | models that bring their own picture coordinates, mostly from games |

**Adjust placement** shows handles in the view to move, turn and size the picture on the part.

## Unwrap a surface {#unwrap}

With **Unwrap (LSCM)** the painted surface is cut open and laid flat like the paper of a box. **Open UV editor** shows the pieces over the picture. Drag a piece to move it. A press with the right button, or a long press with a finger, turns it. Two fingers move and enlarge the view.

- **Seam angle** says at which edges the surface is cut. **Mark seams** lets you choose edges on the model.
- **Average scale** makes the picture equally large on all pieces.
- **Checker** and **Distortion** show where the picture is stretched.

## From view {#view}

Turn the part until you see the side you want and press **Capture current view**. For one picture in one place turn on **Projection frame**: a window with the picture lies over the view. Move it, pull its corner, then press **Apply projection frame**.

## Several layers {#layers}

Up to eight textures can lie on one part, each with its own paint. **Blend** says what a layer does with those before it: add, subtract, multiply, or replace.

## Pro {#pro}

The switch **Pro** in the tool shows how the mesh is prepared. Most parts don't need it. **Budget** is how many triangles the result may have. More show finer detail and slice slower.

## When the memory is short {#memory}

The relief is worked out with up to several million small triangles. That can take more memory than a phone or a browser has. Then the program makes it with longer edges and says so in the tool. On a large part, paint only what you see later, or make the picture larger.

Pictures from [plugins](plugins.md) are there on Android and Linux. The browser has no plugins.
