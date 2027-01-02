---
title: Strength against time
short: Strength and time
about: What makes a print stronger and what it costs in time and filament: direction, walls, infill, temperature and material, in the order that pays.
---
A strong part doesn't need 100 % infill. It needs the right things, in this order.

## 1. The direction on the plate {#direction}

It costs nothing and does the most. A printed part is weakest between its layers. Turn it so that the load pulls along the layers and doesn't try to peel them apart.

A wall hook that is printed standing breaks at the bend, because the layers lie across it. The same hook lying on its side has lines that run through the bend from one end to the other.

## 2. Walls {#walls}

Next come walls. Compare two ways to make the same bracket stronger, both calculated for a Creality K1C:

| | Time | Filament |
|---|---|---|
| Standard: 2 walls, 15 % infill | 30 min | 14.5 g |
| 2 more walls | 33 min | 16.5 g |
| Twice the infill | 34 min | 18.6 g |
| Everything solid | 53 min | 38.2 g |

Two walls more cost less than twice the infill, and they sit where the load is: at the outside and around the holes. That is why **Strong** adds walls and infill together. For all five strengths see [below](#profiles).

## 3. Temperature and cooling {#heat}

Layers weld together only while they are hot. If a part splits along its layers:

- raise the nozzle temperature by 5 to 10 °C if it is below the best one for the material: about 230 °C for PLA, 245 °C for PETG ([source](#sources)). Hotter than that, layers hold worse again,
- lower the fan, most of all for ABS, ASA and PETG,
- take thinner layers: they are pressed more firmly onto each other.

## 4. The material {#material}

| Material | Strong in | Weak in |
|---|---|---|
| PLA | stiffness, easy to print | goes soft from about 60 °C, breaks without warning |
| PETG | tough, bends before it breaks | not very stiff, strings |
| ABS, ASA | heat; ASA also sunlight | warps, smells, needs a closed printer |
| TPU | can hardly be torn | soft, slow to print |

What each material can take is in the data sheet of its maker, and in the [material guide of Prusa](https://help.prusa3d.com/filament-material-guide).

## The five strengths and the extras {#profiles}

In Easy they are cards, in Intermediate one line above the groups. **What changes** lists every setting they touch, with the value of the preset and the new one.

A part can bring its own walls and infill: most of the [useful objects](useful-objects.md) do. Then none of the five is marked, and a line below them says what the part has. It stays like that until you choose a strength. What you choose takes its place, and **Back** brings it back. Supports work the same way: the objects are made to print without, and when you turn supports on they get them.

They are worked out from the preset of your printer's maker, so they fit a slow printer as well as a fast one. Nothing gets weaker than the preset, except with **Light**. The same bracket on a Creality K1C with PLA, calculated:

| Strength | For | Walls, infill | Time | Filament |
|---|---|---|---|---|
| **Light** | display and drafts | 2, 10 % | 28 min | 13.0 g |
| **Standard** | everyday things: the preset itself | 2, 15 % | 30 min | 14.5 g |
| **Strong** | hooks and brackets | 4, 30 % | 38 min | 20.3 g |
| **Extra strong** | heavy loads | 6, 40 % | 45 min | 25.7 g |
| **Impact** | knocks and drops | 4, 60 % | 1 h 15 min | 27.8 g |

The same piece of a part with each of them, seen from above, as large in all five:

{{strengths}}

When the plate is sliced, its time and weight stand on the card. **Compare** beside the cards slices [all five](compare.md).

> [!IMPORTANT]
> Nobody has broken a printed part of ours. These profiles come from studies and from the presets of the makers, and some numbers are our own guess. Below it says which.

### What each one sets {#sets}

| | Setting | Where the number comes from |
|---|---|---|
| **Strong** | 2 walls more than the preset, at least 4; twice the infill, 30 to 60 % | guess, unchanged since the first version |
| **Extra strong** | 4 walls more than the preset, at least 6 | source: [the makers](#sources) have 6 |
| | infill at least 40 % | guess: the makers have 20 to 30 % with 6 walls |
| | outer wall at half the speed, inner walls at two thirds | source: the makers; PLA held better when printed slowly |
| | 1 closed layer more on top, 2 more at the bottom | guess, close to the preset of Elegoo |
| **Impact** | infill at least 50 %, 60 % for most presets | source for "much": parts with 60 % took more energy than parts with 30 %. The number itself is a guess |
| | walls as in Strong, not more | source: in a study with PLA, more walls made parts more brittle |
| | the pattern Gyroid | guess: a knock can come from any side |
| | nozzle up to 10 °C hotter, never past the best measured temperature | source for PLA, PETG and ABS; no change for other materials |
| | half the fan on long layers for PETG, ABS and ASA. Overhangs, bridges and short layers keep theirs | guess |
| **Smooth look** | slow outer wall, slower top, top at least 1 mm thick, seam at the back | source: the presets "High Quality" of Bambu Lab and Creality |
| **Exact fit** | **Precise wall**, slow outer wall; a preset without a correction for the first layer gets 0.1 mm | source for the speed, guess for the 0.1 mm |
| **Watertight** | at least 4 walls and 5 layers at the bottom, more overlap of infill and walls, seams inside not above each other, nozzle up to 5 °C hotter | source: Prusa's leak test |
| **Quiet** | half the speed, moves at 40 %, gentle acceleration, half the side fan for PLA | guess |
| **Tall and thin** | [slower where a thin part would swing](speed.md) | guess |

When two of them want different things, the stronger, slower or hotter value counts. So Watertight keeps its four walls beside Light, and only the infill gets less.

### Your own values {#own}

Change one of these settings by hand, and the choice stays: it then says "changed". In Intermediate each line can be typed over, or switched off to go back to the preset. If you press the card again, OneSlicer asks before it replaces your value. The project remembers the choice.

If two filaments are used, each gets what fits it. A part with [settings of its own](own-settings.md) keeps them.

### Sources {#sources}

- The presets of the makers that come with [OrcaSlicer](https://github.com/OrcaSlicer/OrcaSlicer): "Strength" of Bambu Lab, Creality, Elegoo and Snapmaker has 6 walls, 15 to 30 % infill and an outer wall of 60 to 120 mm/s.
- [CNC Kitchen](https://www.cnckitchen.com/blog/the-influence-of-extrusion-temperature-on-layer-adhesion) pulled standing samples apart: PLA held best at 230 °C, PETG at 245 °C, and both held less when printed hotter.
- [A review of many studies](https://www.mdpi.com/2073-4360/19/1/35) (Polymers): more walls make PLA and ABS stronger, PLA printed standing loses 15 to 22 % from 20 to 80 mm/s and gains 10 to 12 % without a fan, and ABS printed standing held best near 231 °C.
- [A study of four materials](https://doi.org/10.3390/polym18161998) (Polymers): at 60 % infill ABS took about half as much energy again as at 30 %, PLA about twice as much, and PLA still took the least by far.
- [A study of PLA](https://www.mdpi.com/2076-3417/16/4/1871) (Applied Sciences): at 40 % infill, parts with many walls took less from a knock.
- [A study of PLA](https://doi.org/10.3390/polym17131797) (Polymers): from one to three walls the parts held 51 % more when pulled.
- [Prusa's leak test](https://blog.prusa3d.com/watertight-3d-printing-pt1-vases-cups-and-other-open-models_48949/): PLA and PETG needed 4 walls to hold water, ABS and ASA 2. It leaked at the seams and where closed layers meet the walls.

## When it has to be quick {#quick}

What saves time, the most effective first:

1. Thicker layers: 0.24 mm instead of 0.20 mm saves about a seventh on the 3DBenchy (42 instead of 49 minutes).
2. No supports: [turn the part or cut it](supports.md#without).
3. Less infill: 10 % instead of 15 % saves little time, but some filament.
4. Several parts on one plate: heating up and leveling is done once.

Higher speeds bring less than you would think. A small part spends most of its time speeding up and slowing down, and the filament has to be melted too. The page on [speed](speed.md) explains it.

## Find out by breaking {#break-test}

How much more a setting holds with your filament on your printer, only breaking can tell. The [useful object](useful-objects.md) "Break test" is made for that, with Standard on a Creality K1C 47 minutes and 14 g:

- a hook that is printed lying: the load runs along its layers. It shows what walls and infill do.
- the same hook printed standing: the load pulls its layers apart. It shows most of all how well they are welded together.
- a bar with a notch, for knocks.

> [!WARNING]
> Plastic breaks without warning, and pieces fly. Wear safety glasses, keep your face and your feet away from the bucket, and let it hang only a hand's width above the floor. Best outside or over a bathtub.

1. Print one set for each setting, each with its own letter. Filament, color and everything else stay the same.
2. Tie a strong cord through the hole of a hook and hang it up, on a ladder for example. The handle of an empty bucket goes into the hook, right in front of the tip.
3. Pour in water, half a liter at a time, and wait ten seconds after each. When the hook breaks, weigh the bucket with the water.
4. Lay the bar over two books that are 6 cm apart, with the notch down. Drop a full half-liter bottle on its middle, first from 5 cm, then always 2 cm higher. Write down the height that breaks it.

Break at least three pieces of each. Two that were printed alike never break at the same weight. Only when all pieces of one setting hold more than all of the other is it the setting that did it.

If a full bucket doesn't break the hook, print it with a smaller **Thickness**. Tough filaments like PETG may bend until the bucket stands on the floor: then write down that weight.

What to expect: going by the cross-section alone, a lying hook made with **Strong** should hold about a third more than one made with **Standard**. **Light** and **Standard** are too much alike to be told apart this way.

This is no standard test. The numbers can be compared with each other, but not with those in a data sheet. What the hooks hold was only estimated so far, a few kilograms, the standing one less: nobody has broken one yet.

> [!NOTE]
> The times on this page are calculated by the program. They were not measured on a printer.
