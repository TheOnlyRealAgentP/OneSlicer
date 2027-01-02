---
title: Color a model
short: Colors
about: Give a part several colors with a few touches: a section up to its edges, all that look alike, or all from a height up. And what the changes cost.
---
For this you need two filaments at least, and a printer that can change them: with a filament unit like AMS or CFS, several heads, or by hand at a pause.

## Begin {#begin}

1. Choose the part.
2. In Easy press **Color it** under **More for this part**. In the other modes press the tool **Colors**.
3. Choose a filament at the top: the one with the frame is what the next touch gives. The plus adds one more.

## Touch a section {#section}

The program has cut the part into sections, at its edges. Put a finger or the mouse on the part: what lights up is the section, and with the touch it takes the color. To turn the view, move the finger on; nothing is colored then.

**Edge angle** says which edges count. A color stops where the part bends by more than this angle; 30° fits most parts. With a smaller angle it stops at soft edges too, and the sections get smaller. With a larger one only sharp edges stop it. While you move the slider, the section you touched last stays lit and changes with it. What is painted already stays as it is.

After a touch the program looks for what belongs to it and offers that:

- letters: touch one raised or engraved letter, and it takes all that stand out of the same ground, with their sides,
- a hole with its steps and its floor,
- what lies level with it: the ground inside of the letters A and R belongs to the ground around them,
- what looks like it: the same kind and size somewhere else, for example every tooth of a gear.

In Intermediate and Pro there is also **Only what looks up**. Then only the faces that one sees from above take the color. The filament changes in the few closed layers below them, and not in every layer down the sides. That is about one change for each closed layer on top, usually 4 or 5.

## All sections in a list {#list}

**Show all sections** lists them with their sizes, the largest first. Choose several, press **All that look alike** if you want, and color them together. The program says "Tube, 10 mm" or "Flat, 60 × 31 mm". It does not know that the tube is a chimney.

## From a height up {#height}

**Height** colors all of the part from a height up. Touch the part where the color begins, or move the slider; the part shows at once how it would look. The print then changes its filament once, at that height. It is the cheapest way for signs with raised letters. When you painted letters one by one and a height would do the same, the program says **One change is enough** and has a button for it.

## What it costs {#cost}

At the bottom stands how often the filament changes, and about how many grams and minutes that adds. It is an estimate out of the layers in which each color is, the purge amounts of your filaments and the loading times of your printer. Supports are not in it. On a boat with 1, 158 and 200 changes the slicer came to almost the same number of changes, to within 2 g, and to up to a fifth more time. Some printers purge as much as they like and say nothing of it in the print file; then it says so. After slicing you see the real numbers.

Every change throws filament away. Fewer changes:

- color by height where you can,
- turn the part so that the colors lie above each other and not side by side,
- print parts of different colors one by one and glue them.

[Where the old color goes](less-waste.md) decides how much of it is lost.

## Back {#back}

The arrow takes back one step after the other. **Take the color off** removes all paint from the part. For single spots and soft borders there is the [brush](painting.md).
