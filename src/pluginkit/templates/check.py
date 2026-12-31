# /// script
# requires-python = ">=3.12"
#
# [tool.orcaslicer.plugin]
# name = "Look before you print"
# description = "Looks for parts that may fall over, have the wrong size or holes in them."
# author = ""
# version = "1.0.0"
# type = "script"
# icon = "eye"
# ///
"""Looks at every part and warns about the usual troubles, before you waste an evening.

This is a "script": it does its work once, when you press Run. Add your own rules in "look_at".
"""
import orca

TOO_THIN = 5.0  # warn when a part is this many times higher than it is wide (2 to 20)
TOO_SMALL_MM = 3.0  # warn when a part is smaller than this: is it in inches? in mm (0 to 50)
TOO_HEAVY = 500000  # warn when a part has more triangles than this (1000 to 10000000)


def look_at(thing):
    """Gives a list of warnings for one part."""
    warnings = []
    wide, deep, high = thing.instance(0).bounding_box().size
    if high > TOO_THIN * min(wide, deep):
        warnings.append("is high and thin and may fall over: turn on a brim")
    if max(wide, deep, high) < TOO_SMALL_MM:
        warnings.append(f"is only {max(wide, deep, high):.2f} mm large: was it made in inches?")
    if thing.mesh_errors_count() > 0:
        warnings.append(f"has {thing.mesh_errors_count()} mistakes in its surface: repair it")
    if thing.facets_count() > TOO_HEAVY:
        warnings.append(f"has {thing.facets_count()} triangles: slicing will take long")
    if thing.min_z() > 0.01:
        warnings.append(f"floats {thing.min_z():.2f} mm above the plate")
    return warnings


class LookBeforePrint(orca.script.ScriptPluginCapabilityBase):
    def get_name(self):
        return "Look before you print"

    def execute(self):
        things = orca.host.model().objects()
        found = [f"“{thing.name}” {warning}." for thing in things for warning in look_at(thing)]
        for line in found:
            print(line)

        if not things:
            text = "There is nothing on the plate yet."
        elif found:
            text = "\n\n".join(found)
        else:
            text = f"All fine: {len(things)} parts looked at."
        orca.host.ui.message(text, "Look before you print", icon="warning" if found else "info")
        return orca.ExecutionResult.success(f"{len(found)} warnings")


@orca.plugin
class Package(orca.base):
    def register_capabilities(self):
        orca.register_capability(LookBeforePrint)
