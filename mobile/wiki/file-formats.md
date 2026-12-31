---
title: File formats
about: Which files OneSlicer opens and saves on Android, Linux and in the browser: STL, 3MF, STEP, OBJ, AMF, SVG, DXF, G-code, and what each one is good for.
---

## Models it opens {#open}

| Ending | What it is | Good to know |
|---|---|---|
| `.stl` | triangles only | no unit, no color, no maker |
| `.3mf` | model or whole project | can hold colors, settings, several plates, maker and license |
| `.step`, `.stp` | exact shapes from CAD programs | the best choice when a part shall be changed. In the browser the part that reads it is fetched the first time |
| `.obj` | triangles, sometimes with colors | |
| `.amf` | older relative of 3MF | |
| `.drc` | packed triangles (Draco) | very small files |
| `.svg` | flat drawing | becomes a shape with a thickness, or a drawing in the design tool |
| `.dxf` | flat drawing from CAD | opens in the design tool |
| `.zip` | several files | the program shows the list and you choose |

A STEP file is made into triangles when it is opened. How fine, is asked on Android and Linux: a smaller number means rounder curves and more triangles.

## Files it saves {#save}

| Ending | What it is | Where |
|---|---|---|
| `.gcode` | the print file for most printers | **Export G-code file** |
| `.gcode.3mf` | the print file for Bambu Lab printers | the same button, when such a printer is chosen |
| `.3mf` | your project with everything | **Save Project** |
| `.stl`, `.drc` | only the shape | **File**, **Export**, or the menu of a part |
| `.dxf`, `.svg`, `.pdf` | drawings | the design tool |
| `.csv` | what a print costs | the page [What it costs](cost.md#export) |

## Which one shall I keep? {#keep}

Keep the project (3MF). It holds the parts, their places, colors, paint, settings and designs. A print file can't be changed afterwards, and it only fits one kind of printer.

Projects from OrcaSlicer and Bambu Studio can be opened. A project from OneSlicer opens in OrcaSlicer, too, but its designs from the design tool can only be changed here.

## Not possible {#not}

- *DWG, SLDPRT, IPT, F3D and other closed formats:* save as STEP or DXF in the program they come from.
- *A print file back into a model:* G-code has only lines, no shape. It can be looked at in the preview.
- *Print files for resin printers.*
