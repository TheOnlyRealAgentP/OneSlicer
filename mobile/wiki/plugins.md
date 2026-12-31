---
title: Use plugins
about: What plugins do in OneSlicer, how to install one from a file, what it may reach on your device, and how to stop or remove it.
---
A plugin teaches the program something new: a pause at a height, wavy walls, a page of its own. Plugins are small programs in Python. OneSlicer takes the same ones as OrcaSlicer 2.5.5.

They work on Android and Linux. A web page can't run them.

## Install one {#install}

1. Open the main menu, **Plugins**, **Install a file**.
2. Choose the file. It ends in `.py` or `.whl`.
3. Read what the program tells you: who made it, and what it can reach.
4. Press **Install and turn on**, or **No**.

> [!WARNING]
> A plugin is a real program and runs inside the slicer. The list of what it can reach comes from reading its text, and a program can hide what it does. Install only what comes from somebody you trust.

Your yes counts for exactly this file. When the file changes, the program asks again.

## Use it {#use}

It depends on the kind:

| Kind | How you use it |
|---|---|
| Starts with a button | press **Run** in the list of plugins |
| Changes the slicing | switch on **Use it when slicing**. This belongs to the process settings, like infill |
| A page of its own | it gets a page beside the others |
| Textures | its pictures appear in the tool **Texture displacement** |

After a run you see what it changed in your settings, and **Take the changes back** undoes it.

## What it may do {#allowed}

A plugin may read the files that come with the program and use its own folder. For everything else the program asks you the first time: other files, addresses in the network, starting programs. The page of the plugin lists what you allowed, and a cross takes it back.

Never allowed are the settings file of the program, keys and passwords.

This is a guard, not a wall. A plugin that wants to do harm can find ways around it.

## When one hangs {#stuck}

- After two seconds a line shows which plugin is working, with **Stop**.
- After a longer time the program asks whether it shall go on.
- If the program ends while a plugin is working, that plugin is off at the next start.

## Commands in a project {#post-processing}

Projects can also carry a command that works on the finished print file, a so-called post-processing script. It can do anything the program can do. So when you open a project from the internet that has one, the program shows it before it runs. Choose **Go on without it** unless you know what it is. Most of these scripts are made for a computer and don't work on Android.
