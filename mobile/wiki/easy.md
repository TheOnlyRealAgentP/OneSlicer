---
title: Easy: say what it is for
short: Easy
about: What Easy does for you: it asks what the part is for, says whether everything fits, puts right what does not, and keeps the rest folded.
---
Easy asks for the purpose, not for numbers. Everything it chooses can be changed afterwards, and everything can be taken back.

## What is it for? {#uses}

Press the line **What is it for?** and choose one. The strength, the extras and, for a test, the quality follow. Before you take it, the box says what it would choose and how your filament stands it.

{{uses}}

Changing the strength afterwards does not change what the part is for. **None of these** goes back to **Standard** without the extras that came with it.

No weight is named anywhere. What a part holds depends on its shape, the filament and the print, and only a test with a real load tells it. Do not let a person's safety hang on a printed part.

## Which way does it pull? {#pull}

For **Carries a load** one more question follows. A print is [weakest between its layers](strength-and-time.md#direction). Say whether the load pulls **Sideways**, **To the front** or **Up**, as the part lies on the plate now. When it pulls the layers apart, the program looks for a side on which the pull runs along the layers, and offers to lay the part on it.

## Everything fits {#fits}

This box looks at the plate after every change. It is one line when nothing is in the way of the print. Otherwise it names each thing and has a button that puts it right.

| It says | The buttons |
|---|---|
| too tall for the printer | lay it on another side, **Cut it in two, with pins**, or make it smaller |
| too large for the printer | **Make it fit** |
| **Not fully on the plate** | **Move it onto the plate** |
| **Part of it hangs in the air** | **Turn on supports**, or lay it on a side where nothing hangs |
| **It pulls the layers apart** | lay it so that the pull runs along the layers |
| the filament is a poor choice | take the best one you have: in another slot, or [among your spools](spools.md) |
| **It stands on very little** | **Add the edge** around the first layer |
| **The model is not closed** | nothing to press: look at the layers after slicing |

**Leave it** takes a hint away until the program starts again.

**Cut it in two, with pins** cuts in the middle, or a little beside it where there is more room for pins. The lower half gets up to two pins of 6 or 4 mm, the upper half the holes for them, 0.3 mm wider. Both stand on a flat side. Glue holds them for good. For a cut in another place there is the [tool **Cut**](cut.md).

## More for this part {#more}

What most prints do not need is folded. When your part needs something of it, or when something of it is on, it stands above the fold. When a value in it is not as usual, the closed line says so, for example "4 copies, seam at the back".

- **Copies**: how many of the part. **Fill it** puts as many on the plate as fit.
- **Ready by**: see below.
- **Seam**: each layer begins somewhere, and that leaves a fine line. **Back** puts it on the side away from you, **Corner** hides it in an edge. In the apps, **I show it** lets you paint where it goes.
- **Extras**: [smooth, exact, watertight, quiet, tall](strength-and-time.md#sets).
- **Supports where needed** and [how they come off](supports.md#come-off).
- **Hold on the plate**: an [edge around the first layer](adhesion.md).
- **What went wrong?**: a print failed. Say what it looks like, and the [helper](print-problems.md) names the causes.

## Ready by {#by}

Say when you need the part. The program slices it with each quality, the finest first, and stops at the first that is done in time. If none is, it says which one comes closest. The time counts from now, so start the print soon.

## Back {#back}

Above the choices stands the last thing you did, for example **Back: Outdoors**. One press takes back all that came with it. Press again for the step before. The arrows for undo in the title bar are for the parts on the plate.

## Which filament for what {#filament}

What the program says about a filament comes from these sources. Where nothing is known, it says nothing.

| | Outdoors | Where it gets hot |
|---|---|---|
| ASA | stands sun and heat: the first choice | up to about 93 °C |
| PETG | stands the heat, but loses strength in the sun over time | up to about 80 °C |
| ABS | sun turns it yellow and more brittle over time | more than PLA and PETG |
| PLA | not for outdoors: it goes soft from about 60 °C | from about 60 °C it goes soft |

- **For a load:** PETG and ABS are tough. PLA is stiff, but it breaks without warning.
- **For what moves:** nylon and TPU wear little, PETG is tough. Thin clips and hinges of PLA break.
- **For a tight fit:** PLA warps little. ABS shrinks by 1 to 2 % as it cools, so print a small test first.

Sources: the filament guides of Prusa for [PLA](https://help.prusa3d.com/article/pla_2062), [PETG](https://help.prusa3d.com/article/petg_2059), [ASA](https://help.prusa3d.com/article/asa_1809), [ABS](https://help.prusa3d.com/article/abs_2058), [PC](https://help.prusa3d.com/article/polycarbonate-pc_165812), [nylon](https://help.prusa3d.com/article/polyamide-nylon_167188) and [flexible filaments](https://help.prusa3d.com/article/flexible-materials_2057). About the sun: in a study of 2021, strong UV-B light took 5 % of the tensile strength of PLA and 36 % of that of PETG within 24 hours ([Polymers 13, 4132](https://doi.org/10.3390/polym13234132)). That is a lamp in a laboratory and not a summer, but PETG is not the better one there. The filament of your maker can differ: its data sheet counts.
