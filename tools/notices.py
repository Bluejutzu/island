"""Writes THIRD-PARTY.txt: the licences of everything that ends up in the island.

    python tools/notices.py            after a dependency changed
    python tools/notices.py --check    whether it still lists the right ones
"""
import html
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
FILE = ROOT / "THIRD-PARTY.txt"
LINE = "=" * 78
# what Rust's own library brings along on Windows
INSIDE_STD = ["cfg-if", "foldhash", "hashbrown", "rustc-demangle"]


def run(*command):
    done = subprocess.run(command, cwd=ROOT, capture_output=True, encoding="utf-8", check=True)
    return done.stdout


def crates():
    """Name and version of what's linked in. Macros and build scripts aren't."""
    tree = run("cargo", "tree", "--locked", "--target", "x86_64-pc-windows-msvc",
               "-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}")
    found = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    return sorted((name, version.lstrip("v")) for name, version in found if name != "island")


def tidy(text):
    return "\n".join(line.rstrip() for line in text.strip("\r\n").splitlines())


def licence(folder):
    """The simplest one it offers."""
    files = {f.name.lower(): f for f in folder.iterdir() if f.is_file()}
    for name in ["license-mit", "license-mit0", "license", "license.md", "license.txt"]:
        if name in files:
            return tidy(files[name].read_text(encoding="utf-8"))
    sys.exit(f"{folder.name} comes without a licence")


def of_rust():
    """What Rust says about its own library."""
    docs = pathlib.Path(run("rustc", "--print", "sysroot").strip()) / "share/doc/rust"
    page = (docs / "COPYRIGHT-library.html").read_text(encoding="utf-8")
    found = []
    for part in page.split("<h3>")[1:]:
        name = re.search(r"([\w-]+)-\d+\.\d+[^<]*</h3>", part)
        if not name or name[1] not in INSIDE_STD:
            continue
        for file, text in re.findall(
            r"<summary><code>([^<]+)</code></summary>\s*<pre>(.*?)</pre>", part, re.S
        ):
            if file in ("LICENSE-MIT", "LICENSE"):
                one = (f"{name[1]}, in Rust's standard library", tidy(html.unescape(text)))
                # it lists some in several versions
                if one not in found:
                    found.append(one)
    if len(found) != len(INSIDE_STD):
        sys.exit(f"Rust lists its licences in another way now: found {[n for n, _ in found]}")
    mit = tidy((docs / "licenses/MIT.txt").read_text(encoding="utf-8"))
    mit = re.sub(r"Copyright \(c\) .*", "Copyright (c) The Rust Project Contributors", mit)
    unicode = tidy((docs / "licenses/Unicode-3.0.txt").read_text(encoding="utf-8"))
    return [("Rust's standard library", mit), *found,
            ("Unicode's tables, in Rust's standard library", unicode)]


def write():
    folders = {
        (p["name"], p["version"]): pathlib.Path(p["manifest_path"]).parent
        for p in json.loads(run("cargo", "metadata", "--locked", "--format-version", "1"))["packages"]
    }
    texts = {}
    for crate in crates():
        texts.setdefault(licence(folders[crate]), []).append(" ".join(crate))
    for name, text in of_rust():
        texts.setdefault(text, []).append(name)
    out = [(ROOT / "assets/notices.txt").read_text(encoding="utf-8").strip()]
    out += ["\n".join([LINE, *names, LINE, "", text]) for text, names in texts.items()]
    FILE.write_text("\n\n\n".join(out) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(texts)} licences in {FILE.name}")


def check():
    # the lines between two rules
    blocks = FILE.read_text(encoding="utf-8").split(LINE)[1::2]
    listed = {line for block in blocks for line in block.split("\n") if re.search(r" \d+\.\d", line)}
    wanted = {" ".join(c) for c in crates()}
    if listed != wanted:
        sys.exit(f"THIRD-PARTY.txt is out of date, run tools/notices.py: {sorted(listed ^ wanted)}")
    print(f"{len(wanted)} libraries, all listed")


check() if "--check" in sys.argv else write()
