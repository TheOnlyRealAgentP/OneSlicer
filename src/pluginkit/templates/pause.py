# /// script
# requires-python = ">=3.12"
#
# [tool.orcaslicer.plugin]
# name = "Pause at a height"
# description = "Stops the print at a height, to change the color or to put something in."
# author = ""
# version = "1.0.0"
# type = "slicing-pipeline"
# icon = "pause"
# ///
"""Stops the print at a height.

The slicer writes the print file and then calls "execute" below. The plugin looks for the first layer that is higher
than HEIGHT_MM and puts the command for a pause in front of it. The rest of the file stays as it is.

How to use it: "Try" slices the plate with it, "Keep using it" leaves it on. The pause is in the
exported print file. The preview does not show it.
"""
import orca

HEIGHT_MM = 10.0  # pause when the print is this high, in mm (0 to 500)
MESSAGE = "Time to change the color"  # shown on the printer's display
COMMAND = ""  # what makes the printer pause, for example M600 or PAUSE. Empty: the one from the printer's settings


class PauseAtHeight(orca.slicing.SlicingPipelineCapabilityBase):
    def get_name(self):
        return "Pause at a height"

    def execute(self, ctx):
        # The slicer calls this after every step of its work. Only the last one matters here: the finished print file.
        if ctx.step != orca.slicing.Step.psGCodePostProcess:
            return orca.ExecutionResult.success()

        with open(ctx.gcode_path, encoding="utf-8", errors="surrogateescape") as file:
            lines = file.readlines()

        # The command for a pause: from above, else from the printer's settings, else the common one.
        command = COMMAND or ctx.config_value("machine_pause_gcode") or "M0"
        command = command.replace("\\n", "\n").strip('"')

        start_of_layer = 0
        for number, line in enumerate(lines):
            if line.startswith((";LAYER_CHANGE", "; CHANGE_LAYER")):
                start_of_layer = number
            elif line.startswith((";Z:", "; Z_HEIGHT:")):
                height = float(line.split(":")[1])
                if height > HEIGHT_MM:
                    lines.insert(start_of_layer, f"; pause at {height:g} mm\nM117 {MESSAGE}\n{command}\n")
                    break
        else:
            print(f"No pause: the print is not higher than {HEIGHT_MM:g} mm.")
            return orca.ExecutionResult.skipped(f"No pause: the print is not higher than {HEIGHT_MM:g} mm")

        with open(ctx.gcode_path, "w", encoding="utf-8", errors="surrogateescape") as file:
            file.writelines(lines)
        print(f"Pause before the layer at {height:g} mm.")
        return orca.ExecutionResult.success(f"Pause before the layer at {height:g} mm")


@orca.plugin
class Package(orca.base):
    def register_capabilities(self):
        orca.register_capability(PauseAtHeight)
