# /// script
# requires-python = ">=3.12"
#
# [tool.orcaslicer.plugin]
# name = "My textures"
# description = "Draws its own patterns for the texture tool."
# author = ""
# version = "1.0.0"
# type = "resource-texture"
# icon = "grid"
# ///
"""Draws patterns for the texture tool, which presses them into the surface of a part.

A texture is a gray picture: white stands out, black stays flat. Every function below draws one: it gets a place (x and
y from 0 to 1) and says how bright it is there (0 to 1). Add your own function to PATTERNS, and it is in the texture
tool the next time the plugin is turned on.
"""
import math
import os
import struct
import zlib

import orca

SIZE = 256  # the pictures have this many dots on each side (32 to 1024)
REPEATS = 4  # how often a pattern is repeated in one picture (1 to 32)


def waves(x, y):
    return 0.5 + 0.5 * math.sin(2 * math.pi * (x + 0.15 * math.sin(2 * math.pi * y)))


def dots(x, y):
    return max(0.0, 1 - 3 * math.hypot(x - 0.5, y - 0.5))


def bricks(x, y):
    row = int(y * 2)
    x = (x + 0.5 * row) % 1
    return 0.0 if min(x, 1 - x) < 0.04 or (y * 2) % 1 < 0.12 else 1.0


def stripes(x, y):
    return 1.0 if (x + y) % 1 < 0.5 else 0.0


PATTERNS = {"Waves": waves, "Dots": dots, "Bricks": bricks, "Stripes": stripes}


def write_picture(path, pattern):
    """Writes a gray PNG picture. You do not need to change this."""
    rows = bytearray()
    for row in range(SIZE):
        rows.append(0)
        for column in range(SIZE):
            light = pattern(column * REPEATS / SIZE % 1, row * REPEATS / SIZE % 1)
            rows.append(round(255 * min(max(light, 0), 1)))

    def part(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

    with open(path, "wb") as file:
        file.write(b"\x89PNG\r\n\x1a\n")
        file.write(part(b"IHDR", struct.pack(">IIBBBBB", SIZE, SIZE, 8, 0, 0, 0, 0)))
        file.write(part(b"IDAT", zlib.compress(bytes(rows))))
        file.write(part(b"IEND", b""))


class MyTextures(orca.resource_texture.ResourceTexturePluginCapabilityBase):
    def get_name(self):
        return "My textures"

    def get_texture_dir(self):
        # The pictures must be in the plugin's own folder.
        folder = os.path.join(os.path.dirname(os.path.abspath(__file__)), "textures")
        os.makedirs(folder, exist_ok=True)
        for name, pattern in PATTERNS.items():
            write_picture(os.path.join(folder, name + ".png"), pattern)
        return folder


@orca.plugin
class Package(orca.base):
    def register_capabilities(self):
        orca.register_capability(MyTextures)
