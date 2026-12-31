---
title: Less waste when the color changes
short: Less waste
about: How much filament color changes cost and how to purge less: Clean or Thrifty, order of the colors, flushing into infill, and fewer changes.
---
A print with several colors can throw away more filament than the part weighs. Most of it can be avoided.

## See how much it is {#see}

Slice the plate. The table of the preview has the totals: **Flushed** is what is thrown out, **Tower** is the purge tower. The page [What it costs](cost.md) shows both in money.

## 1. Fewer changes {#fewer}

What counts is not how many colors there are, but in how many layers they meet. A sign with raised letters in a second color needs one change. The same letters set flush into the front of a standing sign need one in every layer.

- Lay the part so that each color has its own layers.
- Print several copies at once. The number of changes stays the same, so each copy costs less.
- Print colors as separate parts and glue or press them together.

## 2. Clean or Thrifty {#clean}

How much is purged at each change is set with one factor. The button **Color changes** below the filaments opens this box:

![The box Color changes with the choices Clean and Thrifty](pictures/clean.webp "After slicing, the box tells grams and minutes for both.")

| Choice | What it does |
|---|---|
| **Clean** | each color comes out pure |
| **Thrifty** | purges 70 % less. New projects begin with it. A light color after a dark one may be tinted |

Look at your first print. If white after black is gray in places, take **Clean** or a factor in between.

## 3. Only where it is needed {#pairs}

From white to black needs little, from black to white a lot. **Flushing volumes** has a number for each pair of colors. The program works them out from the colors. You can raise only the pair that comes out tinted, and leave the others low.

## 4. Purge into the part {#into}

In Pro under Multimaterial, group Flush options, the old color can go where nobody sees it:

| Setting | Where the old color goes |
|---|---|
| [Flush into objects' infill](settings.md#flush_into_infill) | into the infill. With thin or transparent walls it can shine through |
| [Flush into objects' support](settings.md#flush_into_support) | into the supports, which you throw away anyway |
| [Flush into this object](settings.md#flush_into_objects) | into a part of its own, whose color doesn't matter |

All three work only with the purge tower switched on.

## 5. A smaller tower {#tower}

The [width of the tower](settings.md#prime_tower_width) and its walls can be made smaller. A tower that is too thin falls over in high prints, so do this last.
