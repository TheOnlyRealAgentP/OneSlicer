# /// script
# requires-python = ">=3.12"
#
# [tool.orcaslicer.plugin]
# name = "Tall parts"
# description = "Lists the parts that are much taller than they are wide."
# author = "Kim"
# version = "1.0"
# type = "script"
# icon = "list"
# ///
import orca

LIMIT = 3.0  # tell about parts that are this many times taller than wide (1 to 20)


class TallParts(orca.script.ScriptPluginCapabilityBase):
    def get_name(self):
        return "Tall parts"

    def execute(self):
        found = []
        for part in orca.host.model().objects():
            x, y, z = part.instance(0).bounding_box().size
            if z > LIMIT * min(x, y):
                found.append(f"{part.name}: {z:.0f} mm high, only {min(x, y):.0f} mm wide")

        if found:
            text = "\n".join(found) + "\nGive them a brim."
        else:
            text = "No part is that tall."
        orca.host.ui.message(text, "Tall parts")
        return orca.ExecutionResult.success(f"{len(found)} found")


@orca.plugin
class Package(orca.base):
    def register_capabilities(self):
        orca.register_capability(TallParts)
