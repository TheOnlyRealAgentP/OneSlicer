# /// script
# requires-python = ">=3.12"
#
# [tool.orcaslicer.plugin]
# name = "Notebook"
# description = "A page of its own for your notes about materials and settings."
# author = ""
# version = "1.0.0"
# type = "pages"
# icon = "page"
# ///
"""A page of its own next to the other tabs, for notes that stay.

The page is a small web page (PAGE below). When you type, it sends the text to "on_message", and the plugin keeps it in
a file in its own folder. When the page opens, it asks for the text and gets it back.
"""
import os

import orca

TITLE = "My notes"  # stands at the top of the page
HINT = "Which settings worked? What stuck to the plate?"  # shown while there are no notes yet

PAGE = """
<style>
  body { font-family: sans-serif; margin: 24px; }
  textarea { width: 100%; height: 70vh; font-size: 16px; padding: 12px; box-sizing: border-box; }
  #state { opacity: 0.6; margin-left: 12px; font-size: 14px; }
</style>
<h2>TITLE_HERE<span id="state"></span></h2>
<textarea id="notes" placeholder="HINT_HERE"></textarea>
<script>
  const notes = document.getElementById("notes");
  const state = document.getElementById("state");
  let timer;
  notes.oninput = () => {
    state.textContent = "...";
    clearTimeout(timer);
    // send it when nothing was typed for a moment
    timer = setTimeout(() => window.orca.postMessage({ save: notes.value }), 500);
  };
  window.orca.onMessage((message) => {
    if (message.notes !== undefined) notes.value = message.notes;
    if (message.saved) state.textContent = "saved";
  });
  window.orca.postMessage({ load: true });
</script>
"""


class Notebook(orca.pages.PagesPluginCapabilityBase):
    def get_name(self):
        return "Notebook"

    def get_ui(self):
        # The page as one long text.
        return PAGE.replace("TITLE_HERE", TITLE).replace("HINT_HERE", HINT)

    def file(self):
        # Every plugin has a folder where it may keep things.
        return os.path.join(orca.host.plugin.storage(), "notes.txt")

    def on_message(self, message):
        # The page sent something.
        if "save" in message:
            with open(self.file(), "w", encoding="utf-8") as file:
                file.write(message["save"])
            self.post_message({"saved": True})
        elif "load" in message and os.path.exists(self.file()):
            with open(self.file(), encoding="utf-8") as file:
                self.post_message({"notes": file.read()})


@orca.plugin
class Package(orca.base):
    def register_capabilities(self):
        orca.register_capability(Notebook)
