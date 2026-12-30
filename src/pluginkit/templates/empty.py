# /// script
# requires-python = ">=3.12"
#
# [tool.orcaslicer.plugin]
# name = "New plugin"
# description = "A button that says hello."
# author = ""
# version = "0.1.0"
# type = "script"
# icon = "plugin"
# ///
"""Almost nothing: a button that says hello. For people who know Python."""
import orca

WHO = "world"  # who is greeted


class Hello(orca.script.ScriptPluginCapabilityBase):
    def get_name(self):
        return "New plugin"

    def execute(self):
        print("Hello", WHO)
        return orca.ExecutionResult.success("Done")


@orca.plugin
class Package(orca.base):
    def register_capabilities(self):
        orca.register_capability(Hello)
