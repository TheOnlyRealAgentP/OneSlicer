# /// script
# requires-python = ">=3.12"
#
# [tool.orcaslicer.plugin]
# name = "Wavy walls"
# description = "Bends straight walls into waves, or twists the whole part."
# author = ""
# version = "1.0.0"
# type = "slicing-pipeline"
# icon = "wave"
# ///
"""Bends straight walls into waves, or twists the whole part.

The slicer cuts the model into layers. Before it draws the walls, this plugin moves every layer a little to the side
and turns it a little further than the one below. The preview shows the result.

How to use it: "Try" slices the plate with it, "Keep using it" leaves it on.
"""
import math

import orca

WAVE_MM = 1.0  # how far the waves go to the side, in mm (0 to 10)
WAVE_HEIGHT_MM = 20.0  # how high one wave is, in mm (2 to 200)
TWIST_DEGREES = 0.0  # how far the top is turned against the bottom, in degrees (-720 to 720)
STRAIGHT_MM = 1.0  # the lowest part stays straight so that it holds well, in mm (0 to 50)


class WavyWalls(orca.slicing.SlicingPipelineCapabilityBase):
    def get_name(self):
        return "Wavy walls"

    def execute(self, ctx):
        # The slicer calls this after every step of its work. We want the moment when the layers are cut.
        if ctx.step != orca.slicing.Step.posSlice:
            return orca.ExecutionResult.success()

        layers = ctx.object.layers()
        if not layers:
            return orca.ExecutionResult.skipped("This part has no layers")

        # The slicer counts in very small steps. This is how many of them make one millimeter.
        one_mm = 1 / orca.slicing.unscale(1)
        left, front, right, back = ctx.object.bounding_box()
        middle = orca.host.Point((left + right) // 2, (front + back) // 2)
        whole = max(layers[-1].print_z - STRAIGHT_MM, 0.01)

        for layer in layers:
            if ctx.cancelled():
                return orca.ExecutionResult.skipped("Canceled")
            height = layer.print_z - STRAIGHT_MM
            if height <= 0:
                continue
            aside = math.sin(height / WAVE_HEIGHT_MM * 2 * math.pi) * WAVE_MM * one_mm
            angle = math.radians(TWIST_DEGREES) * height / whole
            for region in layer.regions():
                for surface in region.slices.surfaces:
                    surface.expolygon.rotate(angle, middle)
                    surface.expolygon.translate(aside, 0)
            # Tell the slicer that the outlines of this layer are new.
            layer.make_slices()

        print(f"{len(layers)} layers moved.")
        return orca.ExecutionResult.success(f"{len(layers)} layers moved")


@orca.plugin
class Package(orca.base):
    def register_capabilities(self):
        orca.register_capability(WavyWalls)
