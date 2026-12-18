#!/usr/bin/env python3
"""Writes the license notices of the code and data of others that the cinnaclip binary contains.

  scripts/third-party.py > FILE      (run by `make deb`)

The crates come from Cargo.lock and their notices from each crate's own files; what isn't a crate is
in packaging/licenses. Fails if a crate has no license file, so that none is left out unnoticed.
"""
import json
import re
import subprocess
import sys
from pathlib import Path

TARGET = "x86_64-unknown-linux-gnu"
ROOT = Path(__file__).resolve().parent.parent
OTHERS = [
    ("emojibase (emoji names and search terms)", "MIT", "https://emojibase.dev", "emojibase.txt"),
    ("Unicode Character Database and CLDR (character and emoji names)", "Unicode-DFS-2016",
     "https://www.unicode.org", "unicode.txt"),
    ("Rust standard library", "MIT OR Apache-2.0", "https://www.rust-lang.org", "rust-std.txt"),
]


def cargo(*args):
    return subprocess.run(["cargo", *args, "--locked"], cwd=ROOT, check=True, stdout=subprocess.PIPE,
                          text=True).stdout


def notices(folder, license):
    """License files that apply: with a choice of licenses, the MIT one."""
    files = sorted(f for f in folder.iterdir()
                   if f.is_file() and re.match(r"licen[sc]e|copying|copyright|notice|unlicense", f.name, re.I))
    if any(f.name == "LICENSE-MIT" for f in files) and re.search(r"\bOR\b|/", license):
        files = [f for f in files if not re.search(r"apache|bsd|unlicense|copying", f.name, re.I)]
    return [f.read_text(encoding="utf-8", errors="replace").strip() for f in files]


def main():
    # What ends up in the binary: neither macros, nor build or test dependencies.
    tree = cargo("tree", "-e", "normal,no-proc-macro", "--target", TARGET, "--prefix", "none", "-f", "{p}")
    used = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    packages = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", TARGET))["packages"]
    groups, missing = {}, []
    for p in sorted(packages, key=lambda p: (p["name"], p["version"])):
        if p["name"] == "cinnaclip" or (p["name"], "v" + p["version"]) not in used:
            continue
        url = p["repository"] or f"https://crates.io/crates/{p['name']}"
        texts = notices(Path(p["manifest_path"]).parent, p["license"] or "")
        if not texts:
            missing.append(p["name"])
        groups.setdefault("\n\n".join(texts), []).append(f"{p['name']} {p['version']} ({p['license']}) {url}")
    if missing:
        sys.exit(f"third-party.py: no license file in: {', '.join(missing)}")
    for name, license, url, file in OTHERS:
        text = (ROOT / "packaging/licenses" / file).read_text(encoding="utf-8").strip()
        groups.setdefault(text, []).append(f"{name} ({license}) {url}")

    print("CinnaClip is under the MIT license (see the copyright file in this folder).\n\n"
          "It includes the software and data listed here, each under its own license. The source code of\n"
          "each one is at the address next to it; the libraries are used unmodified. SQLite, which is\n"
          "also included, is in the public domain (https://sqlite.org/copyright.html).")
    for text, names in sorted(groups.items(), key=lambda g: g[1][0].lower()):
        print("\n" + "=" * 80)
        print("\n".join(names))
        print("-" * 80 + "\n" + text)


main()
