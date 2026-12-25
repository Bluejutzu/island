"""Makes data/towns.bin, the list the island finds towns in without asking anyone.

    pip download --no-deps geonamescache && unzip geonamescache-*.whl -d towns
    python tools/towns.py towns/geonamescache/data

The towns are those of GeoNames (https://www.geonames.org), CC BY 4.0, with 5000 people
or more. First come the names of countries and American states with a tab between them,
then a line break, then each town, the largest first: latitude and longitude in
hundredths of a degree, the number of its country, how many people live there as eighths
of a power of 2, its name, and what else a large one is called.
"""

import json
import math
import pathlib
import re
import struct
import sys
import unicodedata

FROM = pathlib.Path(sys.argv[1])
TO = pathlib.Path(__file__).resolve().parent.parent / "data" / "towns.bin"


def read(name):
    return json.loads((FROM / f"{name}.json").read_text(encoding="utf-8"))


def plain(name):
    parts = unicodedata.normalize("NFKD", name.casefold())
    return "".join(c for c in parts if c.isalnum())


def others(town):
    """What else it's called, unless that's found by its name already."""
    if town["population"] < 100_000:
        return []
    seen, out = plain(town["name"])[:4], []
    for name in town["alternatenames"]:
        short = plain(name)
        usual = re.fullmatch(r"[A-Z][a-z]{3,}( [A-Z][a-z]{2,})?", name)
        if usual and not short.startswith(seen) and short not in map(plain, out):
            out.append(name)
    return out


countries = {code: c["name"] for code, c in read("countries").items()}
states = {code: s["name"] for code, s in read("us_states").items()}
places = sorted({*countries.values(), *states.values()})
towns = sorted(read("cities5000").values(), key=lambda t: (-t["population"], t["geonameid"]))
data = bytearray("\t".join(places).encode() + b"\n")
for t in towns:
    if not t["population"]:
        continue
    land = t["countrycode"]
    place = states.get(t["admin1code"]) if land == "US" else None
    place = place or countries.get(land, places[0])
    name, more = t["name"].encode()[:255], "|".join(others(t)).encode()
    more = more[:255].rpartition(b"|")[0] if len(more) > 255 else more
    data += struct.pack(
        "<hhHBB",
        round(t["latitude"] * 100),
        round(t["longitude"] * 100),
        places.index(place),
        round(math.log2(t["population"]) * 8),
        len(name),
    )
    data += name + bytes([len(more)]) + more
TO.write_bytes(data)
print(len(towns), "towns,", len(data), "bytes")
