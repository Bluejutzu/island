"""Puts the README's pictures together, from what `cargo test -- --ignored` drew.

    python tools/pictures.py pictures

GitHub keeps such a folder for every push. It needs Pillow and NumPy.
"""
import pathlib
import struct
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

FROM = pathlib.Path(sys.argv[1])
TO = pathlib.Path(__file__).resolve().parent.parent / "docs"


def load(name):
    data = (FROM / f"{name}.bmp").read_bytes()
    wide, high = struct.unpack("<ii", data[18:26])
    pixels = np.frombuffer(data[54:], np.uint8).reshape(abs(high), wide, 4)
    return pixels[..., 2::-1].astype(float)


def cut(name):
    """The island and its shadow, without the plain wall they were drawn on."""
    p = load(f"view-{name}")
    part = p / p[-1, 0]
    mean = part.mean(-1)
    # a shadow darkens all colours of the wall alike
    even = part.max(-1) - part.min(-1) < 0.05
    mask = Image.fromarray(((even & (mean > 0.12)) * 100).astype(np.uint8)).copy()
    for at in [(0, mask.height - 1), (0, 0), (mask.width - 1, 0)]:
        if mask.getpixel(at) == 100:
            ImageDraw.floodfill(mask, at, 200)
    outside = np.array(mask) == 200
    near = Image.fromarray((outside * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(5))
    edge = (np.array(near) > 0) & ~outside & even & (mean < 0.6)
    alpha = np.ones(mean.shape)
    alpha[outside | edge] = 1 - np.clip(mean[outside | edge], 0, 1)
    rgb = np.where((outside | edge)[..., None], 0, p)
    # its own black, where the edge is soft
    return Image.fromarray(np.dstack([rgb, alpha * 255]).round().astype(np.uint8), "RGBA")


def wallpaper(wide, high):
    """The sea after sunset."""
    x, y = np.meshgrid(np.linspace(0, 1, wide), np.linspace(0, 1, high))
    stops = [0, 0.3, 0.55, 0.75, 1]
    sky = [(38, 26, 74), (122, 52, 112), (226, 92, 96), (255, 158, 108), (255, 204, 150)]
    out = np.dstack([np.interp(y, stops, [c[i] for c in sky]) for i in range(3)])
    glow = np.exp(-(((x - 0.72) * wide / high) ** 2 + (y - 0.66) ** 2) / 0.07)[..., None]
    out += glow * (np.array([255, 226, 178]) - out) * 0.75
    waves = [(0.70, 0.030, 1.3, 0.4, (176, 62, 98)), (0.79, 0.026, 1.7, 2.2, (118, 42, 96)),
             (0.88, 0.022, 2.1, 4.1, (66, 28, 78))]
    for level, by, often, shift, colour in waves:
        top = level + by * np.sin(x * often * 2 * np.pi + shift) + by * 0.4 * np.sin(x * 9 + shift)
        cover = np.clip((y - top) * high, 0, 1)[..., None]
        shade = np.array(colour) * (1.15 - 0.4 * np.clip((y - top) * 4, 0, 1))[..., None]
        out = out * (1 - cover) + shade * cover
    noise = np.random.default_rng(1).normal(0, 1.2, (high, wide, 1))  # against bands
    return Image.fromarray(np.clip(out + noise, 0, 255).astype(np.uint8), "RGB")


def scene(to, name, wide=1120, high=700):
    """The island in the middle of the top edge."""
    wall = wallpaper(wide, high)
    island = cut(name)
    left, _, right, _ = island.getbbox()
    wall.paste(island, ((wide - left - right) // 2, 0), island)
    wall.save(TO / f"{to}.webp", quality=88, method=6)


def window(to, name):
    """A page of the settings, over the same sea."""
    page = Image.fromarray(load(f"panel-{name}").astype(np.uint8), "RGB")
    wall = wallpaper(page.width + 120, page.height + 120)
    mask = Image.new("L", (page.width * 4, page.height * 4))
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, mask.width - 1, mask.height - 1), 48, 255)
    mask = mask.resize(page.size, Image.LANCZOS)
    shadow = Image.new("L", wall.size)
    shadow.paste(mask, (60, 72))
    wall.paste((20, 8, 30), mask=shadow.filter(ImageFilter.GaussianBlur(22)).point(lambda v: v // 2))
    wall.paste(page, (60, 60), mask)
    wall.save(TO / f"{to}.webp", quality=88, method=6)


scene("hero", "player", 1800, 840)
scene("song-and-timer", "song-timer")
scene("going-on", "going")
scene("question", "asks-claude")
scene("turn", "turn-busy")
scene("shelf", "shelf")
scene("clock", "clock")
scene("controls", "controls")
scene("first-start", "guide-5")
window("settings-apps", "apps")
window("settings-colours", "colours")
window("settings-hiding", "hiding")
