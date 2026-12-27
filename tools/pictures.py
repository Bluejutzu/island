"""Puts the README's pictures together, from what `cargo test -- --ignored` drew.

    python tools/pictures.py pictures
    python tools/pictures.py pictures --store FOLDER

The second line makes the larger ones for the Microsoft Store. GitHub keeps such a folder
of pictures for every pull request. It needs Pillow and NumPy.
"""
import pathlib
import struct
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

FROM = pathlib.Path(sys.argv[1])
TO = pathlib.Path(__file__).resolve().parent.parent / "docs"
STORE = pathlib.Path(sys.argv[3]) if sys.argv[2:3] == ["--store"] else None


def save(picture, name):
    if STORE:
        STORE.mkdir(parents=True, exist_ok=True)
        picture.save(STORE / f"{name}.png")
    else:
        picture.save(TO / f"{name}.webp", quality=88, method=6)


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
    save(wall, to)


def window(to, name, wide=0, high=0):
    """A page of the settings, over the same sea."""
    page = Image.fromarray(load(f"panel-{name}").astype(np.uint8), "RGB")
    if wide:
        page = page.resize((page.width * 3 // 2, page.height * 3 // 2), Image.LANCZOS)
    wall = wallpaper(wide or page.width + 120, high or page.height + 120)
    x, y = (wall.width - page.width) // 2, (wall.height - page.height) // 2
    mask = Image.new("L", (page.width * 4, page.height * 4))
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, mask.width - 1, mask.height - 1), 48, 255)
    mask = mask.resize(page.size, Image.LANCZOS)
    shadow = Image.new("L", wall.size)
    shadow.paste(mask, (x, y + 12))
    wall.paste((20, 8, 30), mask=shadow.filter(ImageFilter.GaussianBlur(22)).point(lambda v: v // 2))
    wall.paste(page, (x, y), mask)
    save(wall, to)


def body(name):
    """Only the island itself, round on all sides."""
    drawn = np.array(cut(name))
    row = drawn[24, :, 3]  # below where it widens towards the edge
    middle = drawn.shape[1] // 2
    left = middle - np.argmax(row[middle::-1] < 250) + 1
    right = middle + np.argmax(row[middle:] < 250)
    bottom = np.argmax(drawn[:, middle, 3] < 250)
    return Image.fromarray(drawn[:bottom, left:right], "RGBA")


def card(picture, scale, radius=74):
    """With round corners and a rim that catches the light."""
    much = 2
    size = (round(picture.width * scale), round(picture.height * scale))
    picture = picture.convert("RGB").resize(size, Image.LANCZOS)
    big = (size[0] * much, size[1] * much)
    radius = min(radius * scale * much, big[1] / 2)
    mask, rim = Image.new("L", big), Image.new("L", big)
    around = (0, 0, big[0] - 1, big[1] - 1)
    ImageDraw.Draw(mask).rounded_rectangle(around, radius, 255)
    ImageDraw.Draw(rim).rounded_rectangle(around, radius, outline=255, width=3)
    light = np.linspace(0.42, 0.10, size[1])[:, None] * np.array(rim.resize(size, Image.LANCZOS))
    picture.paste((255, 226, 205), mask=Image.fromarray(light.astype(np.uint8)))
    picture.putalpha(mask.resize(size, Image.LANCZOS))
    return picture


def lean(picture, slope, room=90):
    """Leans it, with room around for its shadow."""
    wide, high = picture.width + 2 * room, picture.height + 2 * room
    up = round(abs(slope) * wide)
    loose = Image.new("RGBA", (wide, high + up))
    loose.paste(picture, (room, room + (up if slope < 0 else 0)))
    how = (1, 0, 0, -slope, 1, 0)
    return loose.transform(loose.size, Image.AFFINE, how, Image.BICUBIC)


def banner(wide=2000, high=900, slope=-0.13):
    """Pages of the island at different heights over the sea."""
    wall = wallpaper(wide, high).convert("RGBA")
    page = Image.fromarray(load("panel-apps").astype(np.uint8), "RGB")
    # what, how large, where its middle is, how far away and how high above the sea
    things = [
        (card(page, 1.12, 14), (1610, 250), 0.30, 14),
        (card(body("going"), 0.86), (905, 205), 0.34, 16),
        (card(body("turn-busy"), 0.92), (715, 335), 0.17, 22),
        (card(body("player"), 1.0), (500, 505), 0.0, 34),
        (card(body("asks-claude"), 0.88), (1420, 560), 0.0, 32),
        (card(body("chat-waiting"), 0.76), (872, 694), 0.0, 24),
        (card(body("song-timer"), 0.80), (330, 800), 0.0, 24),
        (card(body("note-caps"), 0.86), (705, 830), 0.0, 24),
        (card(body("note-headphones"), 0.86), (1150, 775), 0.0, 24),
        (card(body("timer"), 0.92), (1500, 795), 0.0, 24),
    ]
    haze = Image.new("RGBA", (1, 1), (150, 62, 106, 255))
    for picture, (x, y), far, above in things:
        leaning = lean(picture, slope)
        at = (x - leaning.width // 2, y - leaning.height // 2)
        solid = leaning.getchannel("A")
        # what's far away is in the evening air
        leaning = Image.blend(leaning, haze.resize(leaning.size), far * 0.75)
        leaning.putalpha(solid)
        shadow = solid.filter(ImageFilter.GaussianBlur(above)).point(lambda v: round(v * 0.62))
        wall.paste((24, 6, 34, 255), (at[0] + above // 3, at[1] + above), shadow)
        wall.paste(leaning, at, solid)
    save(wall.convert("RGB"), "hero")


if STORE:
    wide = {"wide": 1920, "high": 1080}
    banner(high=1125)
    for n, (to, name) in enumerate(
        [("music", "player"), ("going-on", "going"), ("question", "asks-claude"),
         ("shelf", "shelf"), ("controls", "controls")]
    ):
        scene(f"{n + 1}-{to}", name, **wide)
    window("6-apps", "apps", **wide)
    sys.exit()

banner()
scene("song-and-timer", "song-timer")
scene("big-player", "large", 1840, 960)
scene("calendar", "big-agenda-week", 1840, 960)
scene("changes", "big-inside-pull-both", 1840, 960)
scene("busy", "busy-windows-big", 1840, 960)
scene("chat", "big-turn-busy", 1840, 960)
scene("likes", "large-heart-on", 1840, 960)
scene("answers", "turn-offer")
scene("sums", "quick-money", high=480)
scene("preview", "peek")
scene("voice-notes", "voice-notes", high=600)
scene("overview", "home", high=420)
scene("going-on", "going")
scene("song-page", "stats-song")
scene("artist-page", "stats-artist")
scene("weather", "weather")
scene("question", "asks-claude")
scene("turn", "turn-busy")
scene("shelf", "shelf")
scene("clock", "clock")
scene("controls", "controls")
scene("first-start", "guide-5")
window("settings-apps", "apps")
window("settings-colours", "colours")
window("settings-hiding", "hiding")
window("notifications", "notifications-on")
