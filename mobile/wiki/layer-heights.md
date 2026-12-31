---
title: Layers of different heights
short: Variable layer height
about: Thin layers where a surface is nearly flat, thick ones where it stands upright: use variable layer height and save time without losing quality.
---
A round top needs thin layers. The straight wall below it doesn't. **Variable layer height** gives each part of the height what it needs.

## Let the program do it {#adaptive}

1. Choose the part. It has to be one whole part, not several at once.
2. Press **Variable layer height**.
3. Pull **Quality / Speed** to one side or the other and press **Adaptive**.
4. Press **Smooth** once or twice, so that the height doesn't jump from one layer to the next.
5. Press **Done** and slice.

![The box of Variable layer height with Adaptive and Smooth](pictures/heights.webp "The colored bar at the edge shows how thick each layer gets.")

In the preview choose **Layer Height** to see the result in color.

## Do it by hand {#by-hand}

The bar at the right edge is the height of the part. Press on it where you want to change something:

- **Add detail** makes the layers thinner there,
- **Remove detail** makes them thicker,
- **Reset to base** gives them the usual height back,
- **Smoothing** evens them out.

On a touch screen you choose first which of the four a touch does. With a mouse the left button adds detail and the right button removes it.

## By numbers {#ranges}

If you know the heights, a [range of heights](own-settings.md#height) is more exact. In the browser both ways are in one place: **By its shape** and **By height**.

## What it doesn't go with {#not-with}

- Tree supports of the usual style (Organic). Take normal supports, or another [style](settings.md#support_style) of tree in Pro.
- A purge tower needs the same layers for all parts on the plate. The program says so when they differ.
- When you change the shape or the height of the part, the layers are set back.
