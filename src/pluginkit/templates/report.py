# /// script
# requires-python = ">=3.12"
#
# [tool.orcaslicer.plugin]
# name = "What is on the plate"
# description = "Counts the parts on the plate and tells their size, weight and price."
# author = ""
# version = "1.0.0"
# type = "script"
# icon = "list"
# ///
"""Counts the parts and tells their size, weight and price.

This is a "script": it does its work once, when you press Run. It only looks at the model and changes nothing.
"""
import orca

PRICE_PER_KG = 20.0  # what one kilogram of your material costs (0 to 1000)
FILLED_PERCENT = 40  # how much of a part is really plastic: walls and infill together, in percent (1 to 100)
DENSITY = 1.24  # how much one cubic centimeter weighs, in gram. PLA 1.24, PETG 1.27, TPU 1.21 (0.5 to 10)


class PlateReport(orca.script.ScriptPluginCapabilityBase):
    def get_name(self):
        return "What is on the plate"

    def execute(self):
        report = []
        parts = 0
        whole_weight = 0.0

        for thing in orca.host.model().objects():
            copies = thing.instance_count()
            parts += copies

            # The volume of all solid pieces of this part, in cubic millimeters, made larger or smaller like on the plate.
            volume = 0.0
            for piece in thing.volumes():
                if piece.is_model_part():
                    x, y, z = piece.scaling_factor()
                    volume += piece.volume() * x * y * z
            x, y, z = thing.instance(0).scaling_factor()
            volume *= x * y * z

            weight = volume / 1000 * DENSITY * FILLED_PERCENT / 100 * copies
            whole_weight += weight
            wide, deep, high = thing.instance(0).bounding_box().size
            report.append(f"{copies} x {thing.name}: {wide:.1f} x {deep:.1f} x {high:.1f} mm, about {weight:.0f} g")

        if parts == 0:
            orca.host.ui.message("There is nothing on the plate yet.", "What is on the plate")
            return orca.ExecutionResult.skipped("The plate is empty")

        price = whole_weight / 1000 * PRICE_PER_KG
        report.append("")
        number = "1 part" if parts == 1 else f"{parts} parts"
        report.append(f"Together: {number}, about {whole_weight:.0f} g, {price:.2f} for the material")
        text = "\n".join(report)
        print(text)
        orca.host.ui.message(text, "What is on the plate")
        return orca.ExecutionResult.success(f"{number}, about {whole_weight:.0f} g")


@orca.plugin
class Package(orca.base):
    def register_capabilities(self):
        orca.register_capability(PlateReport)
