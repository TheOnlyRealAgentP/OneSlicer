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

Two walls more cost less than twice the infill, and they sit where the load is: at the outside and around the holes. That is why **Strong** in Easy adds walls and infill together.

## 3. Temperature and cooling {#heat}

Layers weld together only while they are hot. If a part splits along its layers:

- raise the nozzle temperature by 5 °C, within the range of your filament,
- lower the fan, most of all for ABS, ASA and PETG,
- take thinner layers: they are pressed more firmly onto each other.

## 4. The material {#material}

| Material | Strong in | Weak in |
|---|---|---|
| PLA | stiffness, easy to print | gets soft in a hot car, breaks without warning |
| PETG | tough, bends before it breaks | not very stiff, strings |
| ABS, ASA | heat; ASA also sunlight | warps, smells, needs a closed printer |
| TPU | can hardly be torn | soft, slow to print |

What each material can take is in the data sheet of its maker, and in the [material guide of Prusa](https://help.prusa3d.com/filament-material-guide).

## When it has to be quick {#quick}

What saves time, the most effective first:

1. Thicker layers: 0.24 mm instead of 0.20 mm saves about a seventh on the 3DBenchy (42 instead of 49 minutes).
2. No supports: [turn the part or cut it](supports.md#without).
3. Less infill: 10 % instead of 15 % saves little time, but some filament.
4. Several parts on one plate: heating up and leveling is done once.

Higher speeds bring less than you would think. A small part spends most of its time speeding up and slowing down, and the filament has to be melted too. The page on [speed](speed.md) explains it.

> [!NOTE]
> The times on this page are calculated by the program. They were not measured on a printer.
