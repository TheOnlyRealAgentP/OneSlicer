---
title: Problems with the print
about: 20 common 3D printing problems with likely causes and what to change in OneSlicer: strings, warping, gaps, weak layers, blobs, shifted layers and more.
---
Find what your print looks like. The causes are in the order in which they are likely. Change one thing at a time, or you won't know what helped.

The program has a helper for the most common ones: **What went wrong?** in the main menu, in Easy under **More for this part**, in the browser below the preview and in the box of the round **i**. It names the causes, and one press on **Apply** changes the setting by a sensible step. **Undo** takes it back.

![The helper What went wrong? with the common problems to choose from](pictures/doctor.webp "The helper knows the values of your filament and never goes beyond its limits.")

## The first layer {#first}

### It doesn't stick {#first-layer}

The trade word is bed adhesion.

1. *The plate is dirty.* Grease from a finger is enough. Wash it with warm water and dish soap.
2. *The nozzle is too far away.* The lines lie side by side like cords. Level the plate, or lower the nozzle a little at the printer (Z offset).
3. *The wrong* **Plate Type** *is chosen,* so the plate is too cold.
4. *Too fast.* Set **First layer** speed to 30 to 50 mm/s.
5. *The fan is on too early.* [Layers without fan](settings.md#close_fan_the_first_x_layers): 1 to 3.

### Corners lift {#warping}

Also called warping.

1. Clean the plate.
2. Give a [brim](adhesion.md#brim) of 5 mm, or [ears](adhesion.md#ears) on the corners.
3. Plate 5 °C warmer.
4. Less fan. For ABS and ASA a closed printer, too.
5. Turn the part, so that no long straight edge lies on the plate.

### The first layer is rough or scraped {#too-close}

The nozzle is too close. The lines are pressed so flat that filament swells up between them. Raise the nozzle a little at the printer. If it only happens in one corner, the plate isn't level.

### The part is wider at the bottom {#elephant-foot}

The first layers are pressed wide by the weight above. Raise [Edge of the first layer](settings.md#elefant_foot_compensation) to 0.1 or 0.2 mm, and lower the plate temperature by 5 °C.

## The surface {#surface}

### Strings between parts {#strings}

Also called stringing or oozing.

1. *Damp filament.* The most common cause. [Dry it](temperature-and-drying.md#dry).
2. *Too hot.* 5 °C less.
3. *Too little is pulled back.* Raise **Pull back before a move** by 0.2 mm.
4. *The head crosses open space.* Switch on [Avoid crossing walls](settings.md#reduce_crossing_wall).

Fine hairs can be removed with a lighter: pass by quickly.

### Blobs and pimples on the wall {#blobs}

1. *They stand in one line.* That is the seam. [Put it](layers.md#seam) at the back or into a corner.
2. *They are everywhere.* Damp filament, or 5 °C too hot.
3. *Corners bulge.* [Pressure advance](calibration-tests.md#pressure-advance) is too low.
4. *A little too much filament.* Lower **Amount of material** by 0.02.

### Gaps or a pattern on top {#gaps-on-top}

1. One or two more **Layers on top**.
2. More infill, at least 15 %.
3. The [flow ratio](calibration-tests.md#flow-ratio) is too low.
4. The top is printed too fast. Lower [Top surface](settings.md#top_surface_speed) speed.

### Ripples behind corners {#ringing}

Also called ringing or ghosting. The printer swings after each sharp turn.

1. Tighten the belts, and put the printer on something heavy and firm.
2. Lower the speed or the acceleration of the outer wall.
3. Test [input shaping](calibration-tests.md#input-shaping), if your printer has it.

### Bands with different shine {#bands}

Parts of the wall are printed at different speeds. Short layers are slowed down for cooling, and slow lines are shinier. Print a second part beside it, or lower the speed of the outer wall, so that all layers are equally fast.

### Layers that stand out in regular distances {#z-wobble}

Also called Z-wobble or Z-banding. This comes from the printer: a bent spindle, or a loose wheel. No setting helps. Clean and grease the spindles.

### Tall, thin parts get uneven near the top {#tall}

A tall, thin part bends a little each time the nozzle or the plate changes direction, and springs back. Near the top the walls get rough, or the part breaks loose.

- Choose **Tall prints** in Intermediate, [Slow down tall prints](settings.md#tall_slowdown) in Pro. **Slower where thin** works out for each layer how easily the part bends and slows down only there: a pencil gets slower early, a wide box never does. **Slower from a height** does it between two heights.
- On printers whose plate moves back and forth, everything on the layer slows down with the part that needs it, because the plate shakes all of them. On other printers only that part gets slower.
- Give it a wide [brim](adhesion.md#brim), and print several copies next to each other: they give each layer time to cool.

What is lowered: speed and acceleration of all lines, and of the moves to and over the part. Bridges, ironing and the purge tower keep their speed. Nothing goes below the lowest speed of the filament. In Pro you set where it begins, where it ends and how much is left.

The two heights and the 20 % of acceleration that are left come from Bambu Lab's own presets for its A2L, a large printer with a moving plate. The 70 % of speed and the limits for thin parts are our estimates.

### Undersides droop {#overhangs}

1. [Slow down for overhangs](settings.md#enable_overhang_speed) has to be on.
2. More fan for overhangs, except for ABS and ASA.
3. 5 °C cooler.
4. Thinner layers: each one reaches less far over the one below.
5. Flatter than 45 degrees needs [supports](supports.md).

### Bridges sag {#bridges}

1. More fan for bridges.
2. Slower: [Bridge](settings.md#bridge_speed) speed around 30 mm/s or less.
3. Turn the part so that the bridge gets shorter.

## Strength and size {#strength}

### The part breaks between layers {#weak}

1. 5 to 10 °C hotter, within the range of the filament.
2. Less fan.
3. [Turn the part](strength-and-time.md#direction), so that the load runs along the layers.
4. More walls.
5. Damp filament makes weak layers, too.

### Holes are too small {#holes}

That is normal. Raise [**Size of holes**](walls.md#fit) by 0.05 to 0.1 mm, or make the hole larger in the [design tool](design-models.md).

### Parts don't fit into each other {#fit}

1. Leave 0.2 mm on each side in the design.
2. The first layer is wider: see [above](#elephant-foot).
3. The flow ratio is too high.

### The whole part has the wrong size {#size}

If everything is off by the same share, the filament shrinks. ABS and nylon do it most. [Shrinkage](settings.md#filament_shrink) in the filament settings makes up for it. If a part is 25.4 times too small, it was drawn in [inches](move-turn-size.md#units).

## The print fails {#fails}

> [!TIP]
> Several parts on the plate, and only one went wrong? [Skip that part](while-it-prints.md#skip) and let the printer finish the others.

### Layers are shifted sideways {#shifted}

The trade word is layer shift.

1. A belt or a pulley is loose. Check with the power off.
2. The nozzle hit the part. Set a small [Z-hop](settings.md#z_hop), and look for corners that curl up.
3. Too sharp moves. Lower the acceleration and the speed of moves without printing.

### No filament comes out {#clog}

1. The spool is tangled, or the filament broke in the tube.
2. The nozzle is too cold for this filament.
3. The nozzle is clogged. Heat it 10 to 20 °C above the usual temperature and push by hand, or do the cold pull that the maker of the printer describes.
4. PLA in a closed, hot printer gets soft before it reaches the nozzle. Open the door.

### Lines get thin in the middle of the print {#under-extrusion}

Also called under-extrusion: too little filament comes out.

1. The nozzle can't melt that much. Lower **Most the nozzle melts** by a fifth.
2. The feeder grinds. Clean its wheel.
3. A partly clogged nozzle.

### A thin or tall part falls over {#tips}

1. A brim of 8 to 10 mm, or a raft.
2. [Tree supports](supports.md#kind) hold it at the side.
3. Lay it down, or [cut it](cut.md).
4. Slower moves without printing, and Z-hop.

### Supports can't be removed {#supports-stuck}

1. Raise **Gap to the part** by one step, for example from 0.2 to 0.25 mm.
2. Fewer **Dense layers under the part**.
3. Tree supports touch in fewer places.
4. Next time, let [another filament](supports.md#second) separate them.

### Something is missing in the print {#missing}

Look into the preview: if it is missing there, too, it isn't the printer.

1. The detail is thinner than one line. Take **Width that fits** under **Thin places**, or a smaller nozzle.
2. The model is broken. [Repair it](measure-and-combine.md#repair).
3. The part reaches over the edge of the plate.
