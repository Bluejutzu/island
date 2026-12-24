"""Puts assets/island.ico together from pictures of the two drawings beside it.

    python tools/icon.py FOLDER

The folder holds i16.png, i20.png and so on: up to 32 from island-small.svg, and
the larger ones from island.svg. It needs Pillow.
"""
import pathlib
import sys

from PIL import Image

SIZES = [256, 128, 64, 48, 40, 32, 24, 20, 16]
drawn = [Image.open(pathlib.Path(sys.argv[1]) / f"i{s}.png").convert("RGBA") for s in SIZES]
to = pathlib.Path(__file__).resolve().parent.parent / "assets/island.ico"
drawn[0].save(to, sizes=[(s, s) for s in SIZES], append_images=drawn[1:])
