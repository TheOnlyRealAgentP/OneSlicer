# /// script
# requires-python = ">=3.12"
#
# [tool.orcaslicer.plugin]
# name = "Stamp the print file"
# description = "Writes your text, the date and the most important settings into every print file."
# author = ""
# version = "1.0.0"
# type = "slicing-pipeline"
# icon = "stamp"
# ///
"""Writes a few lines about the print into the print file.

They stand near the top of the file, with a ";" in front, so the printer skips them. Open the file later in any text
editor to see what you printed, when, and with which settings.

How to use it: "Try" slices the plate with it, "Keep using it" leaves it on.
"""
import datetime

import orca

TEXT = "Printed with care"  # your own line
WRITE_DATE = True  # also write the date and the time
WRITE_SETTINGS = True  # also write the most important settings
DISPLAY = ""  # show this on the printer's display when the print starts. Empty: nothing

# The settings to write: what to call them, and their name in the slicer.
SETTINGS = {
    "Layer height": "layer_height",
    "Walls": "wall_loops",
    "Infill": "sparse_infill_density",
    "Material": "filament_type",
    "Nozzle": "nozzle_temperature",
    "Printer": "printer_model",
}


class StampPrintFile(orca.slicing.SlicingPipelineCapabilityBase):
    def get_name(self):
        return "Stamp the print file"

    def execute(self, ctx):
        # The slicer calls this after every step of its work. Only the last one matters here: the finished print file.
        if ctx.step != orca.slicing.Step.psGCodePostProcess:
            return orca.ExecutionResult.success()

        stamp = [TEXT]
        if WRITE_DATE:
            stamp.append(f"{datetime.datetime.now():%Y-%m-%d %H:%M}")
        if WRITE_SETTINGS:
            for title, name in SETTINGS.items():
                stamp.append(f"{title}: {ctx.config_value(name)}")
        new = [f"; {line}\n" for line in stamp]
        if DISPLAY:
            new.append(f"M117 {DISPLAY}\n")

        with open(ctx.gcode_path, encoding="utf-8", errors="surrogateescape") as file:
            lines = file.readlines()

        # Some printers read the first lines of the file: stay behind them.
        place = 1
        for number, line in enumerate(lines[:2000]):
            if line.startswith("; HEADER_BLOCK_END"):
                place = number + 1
                break
        lines[place:place] = new

        with open(ctx.gcode_path, "w", encoding="utf-8", errors="surrogateescape") as file:
            file.writelines(lines)
        print("".join(new))
        return orca.ExecutionResult.success(f"{len(new)} lines written")


@orca.plugin
class Package(orca.base):
    def register_capabilities(self):
        orca.register_capability(StampPrintFile)
