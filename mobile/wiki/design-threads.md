---
title: Threads, bolts and gears
short: Threads and gears
about: Print threads that fit: cut threads into pins and holes, make matching nuts, screw caps and bolts, choose the gap, and design gears that run together.
---

## Cut a thread {#thread}

1. Press **Thread**.
2. Touch a round pin on the outside, or a hole on the inside. It works with downloaded models too.
3. The tool takes the usual size for that diameter. Change it if you like: M3 to M64, or UNC from #8 to 2 inches.
4. Set the gap.

If a pin is a little too thin or a hole too wide for the size, the tool changes it first and says so.

Jars and thin walls get a fine thread with a few turns at the rim, because a normal one would cut through.

## Make what fits {#mate}

After a thread, **Make what fits** offers the counterpart: a nut, a screw cap or a bolt. It stands beside the part and follows it: change one thread, and the other changes too.

## The gap {#gap}

Two printed threads need some air between them.

| Nozzle | Gap to begin with |
|---|---|
| 0.4 mm | 0.3 mm |
| 0.6 mm | a little more |

If it is too tight, take 0.1 mm more. Print the object "Bolt and nut" from the [shelf](useful-objects.md) first: it is small and shows what your printer needs.

## Which sizes can be printed? {#sizes}

What counts is the pitch, the distance from one turn to the next. With a 0.4 mm nozzle:

| Size | Prints |
|---|---|
| M8 and larger | well |
| M6 | just about. Take thin layers |
| smaller than M6 | badly. Put in a metal nut, or cut the thread with a tap |

- Print bolts standing, so that the thread gets round. A standing bolt breaks more easily, though. For a load, use a metal one.
- Threads with standard sizes also fit bought screws.
- No supports are needed.

A pocket for a metal nut is stronger than any printed thread. Make a hole with six sides, or a slot from the side, and [pause the print](at-a-height.md#insert) to put it in.

## Gears {#gears}

Press **Gear** and set:

| Size | What it means |
|---|---|
| Teeth | how many |
| Module | how large a tooth is. Two gears run together only with the same module |
| Height | how thick the gear is |
| Bore | the hole for the axle |
| Gap | the air between the teeth |

The distance between the two axles is: (teeth of one + teeth of the other) × module ÷ 2. For 20 and 40 teeth with module 1.5 that is 45 mm.

With a 0.4 mm nozzle a module of 1 or more prints well. Print gears lying flat, with four walls: then the teeth are solid.
