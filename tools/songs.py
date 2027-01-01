"""Gets songs ready for the music page of the site. Needs ffmpeg.

    python tools/songs.py night-owl.mp3 enthusiast.mp3

Each one is made smaller and as loud as the others, and goes to site/public/songs. How high the
bars are goes beside it, so they can move to a song nobody has to download. Who made a song goes
into site/src/tracks.ts.
"""

import cmath
import math
import re
import subprocess
import sys
from array import array
from pathlib import Path

# the same as in site/src/tracks.ts
BARS = 22
A_SECOND = 15

RATE = 22050
SIZE = 2048
LOUD = -18
TO = Path(__file__).parent.parent / "site/public/songs"


def ffmpeg(*args):
    return subprocess.run(["ffmpeg", "-hide_banner", "-nostdin", *map(str, args)], capture_output=True, check=True)


def fft(x):
    n = len(x)
    if n == 1:
        return x
    even, odd = fft(x[::2]), fft(x[1::2])
    turned = [t * o for t, o in zip(TURNS[n], odd)]
    return [e + t for e, t in zip(even, turned)] + [e - t for e, t in zip(even, turned)]


TURNS = {2**p: [cmath.exp(-2j * math.pi * k / 2**p) for k in range(2**p // 2)] for p in range(1, 12)}
WINDOW = [0.5 - 0.5 * math.cos(2 * math.pi * i / SIZE) for i in range(SIZE)]
# from low to high, each the same step up for the ear
EDGES = [50 * (9000 / 50) ** (i / BARS) * SIZE / RATE for i in range(BARS + 1)]


def heights(song):
    sound = array("h", ffmpeg("-i", song, "-ac", 1, "-ar", RATE, "-f", "s16le", "-").stdout)
    sound.extend([0] * SIZE)
    rows = []
    for at in range(0, len(sound) - SIZE, RATE // A_SECOND):
        parts = fft([s * w for s, w in zip(sound[at : at + SIZE], WINDOW)])
        row = []
        for low, high in zip(EDGES, EDGES[1:]):
            first = int(low)
            some = parts[first : max(first + 1, int(high))]
            row.append(10 * math.log10(1 + sum(abs(p) ** 2 for p in some) / len(some)))
        rows.append(row)
    # high notes are always quieter, so each bar is measured against itself
    spans = []
    for bar in zip(*rows):
        bar = sorted(bar)
        top = bar[int(len(bar) * 0.985)]
        spans.append((max(bar[int(len(bar) * 0.1)], top - 36), top))
    return bytes(
        round(255 * min(1, max(0, (v - low) / max(1, high - low)))) for row in rows for v, (low, high) in zip(row, spans)
    )


TO.mkdir(exist_ok=True)
for song in map(Path, sys.argv[1:]):
    said = ffmpeg("-i", song, "-map", "0:a", "-af", "ebur128", "-f", "null", "-").stderr.decode("utf8", "replace")
    loud = float(re.findall(r"I:\s+(-?[\d.]+) LUFS", said)[-1])
    small = TO / f"{song.stem}.mp3"
    ffmpeg("-y", "-i", song, "-map", "0:a", "-af", f"volume={min(0, LOUD - loud)}dB", "-b:a", "128k", small)
    bars = heights(small)
    (TO / f"{song.stem}.bars").write_bytes(bars)
    print(f"{song.stem}: was {loud} LUFS, {small.stat().st_size // 1024} KB, bars {len(bars) // 1024} KB")
