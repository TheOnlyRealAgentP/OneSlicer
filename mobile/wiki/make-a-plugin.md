---
title: Make a plugin
about: Make your own OneSlicer plugin in Python: start from a template, change values without programming, and a complete example that was run and works.
---
You don't have to know programming to begin. Nine templates work as they are, and their values can be changed in a form.

## From a template {#template}

1. Open the main menu, **Plugins**, **Make a plugin**.
2. Choose one:

| Template | What it does | You need |
|---|---|---|
| Pause at a height | stops the print to change the color or put something in | only values |
| Wavy or twisted walls | bends straight walls into waves or twists the part | only values |
| Stamp the print file | writes your text, date and settings into every print file | only values |
| Count and report | counts the parts, tells size, weight and price | a little text |
| Look before you print | warns about parts that may fall over or have holes | a little text |
| A page for notes | a page that keeps what you write | a little text |
| A page that calculates | works out what a print costs | a little text |
| Your own textures | draws waves, dots and bricks for the texture tool | some Python |
| Almost empty | a button that says hello | Python |

![The nine templates of the plugin maker](pictures/maker.webp "Each template works as it is.")

3. Change the fields under **Values**.
4. Press **Try**. The program shows what the plugin did. For plugins that change the slicing it compares time, filament and layers with and without it.
5. Press **Keep using it**, or **Take it back**.

Every save is kept as a version, so you can always go back. **Share as a file** gives the plugin to others.

## A complete example {#example}

This plugin lists parts that are much taller than wide, because those need a brim. It was run with the engine of this version, with a cube and with a thin post.

{{file examples/tall_parts.py}}

What the pieces mean:

- *The head* between `# /// script` and `# ///` says what it is called and who made it. `name` has to be there.
- *`LIMIT`* at the top is a value people can change. Because of the note behind it, the program shows it as a field, and allows 1 to 20.
- *`orca.script.ScriptPluginCapabilityBase`* makes it a plugin that starts with a button.
- *`execute`* does the work. `orca.host` gives it the parts on the plate, `orca.host.ui.message` shows a box.
- *`@orca.plugin`* tells the program what is in the file.

To try it: **Make a plugin**, take "Almost empty", put this text in place of the old one under **Code**, and press **Try**.

## Help while you write {#help}

- **Check** looks for mistakes before anything runs, and a tap goes to the line.
- **Help** has a search over all functions, with what they take and give. One tap puts them into the text.
- When something goes wrong, the message says in plain words what it was and in which line.

## The kinds {#kinds}

| `type` | When it runs | What it gets |
|---|---|---|
| `script` | when you press **Run** | model, plates and settings; it can show boxes |
| `slicing-pipeline` | after each step of slicing, and once on the finished print file | the layers, and it can change them |
| `pages` | when its page is opened | a page of its own in HTML |
| `resource-texture` | when it is turned on | up to 64 pictures from its own folder |

Plugins for printer connections load, but nothing in OneSlicer asks them yet.

## Packages from others {#packages}

A plugin can ask for Python packages, for example `numpy`, in its head under `dependencies`. They are fetched once and then work offline. Only packages that come ready-made for your device can be used.

Plugins made for OrcaSlicer usually work without a change. What is different: a few events for projects and plates don't come, and commands of a computer don't exist on Android.
