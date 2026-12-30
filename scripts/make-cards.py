#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Dennis Walter Godowsky
"""Writes crates/drivers-core/src/cards.tsv: every NVIDIA card and what drives it.

Reads NVIDIA's own supported-gpus.json, which comes with each driver (zlib-style licence,
see LICENSING.md), out of three packages:

    current  nvidia-x11-drv         from ELRepo
    older    nvidia-x11-drv-580xx   from ELRepo
    newest   nvidia-driver          from NVIDIA, only to know cards that ELRepo can't drive yet

    python3 scripts/make-cards.py CURRENT.json OLDER.json NEWEST.json

Kinds: `both` the current driver or 580; `open` the current one only; `580` only 580;
`new` a newer driver than ELRepo has; anything else is the old branch it needed.
"""
import json
import re
import sys
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "crates/drivers-core/src/cards.tsv"


def chips(path):
    d = {}
    for c in json.load(open(path))["chips"]:
        i = c["devid"][2:].lower()
        # The entry without a maker's number is the card's plain name.
        if i not in d or ("subdevid" in d[i] and "subdevid" not in c):
            d[i] = c
    return d


def name(c):
    n = re.sub(r"^NVIDIA ", "", c["name"]).strip()
    return n.replace("\t", " ")


def main():
    current, older, newest = (chips(p) for p in sys.argv[1:4])
    lines = []
    for i in sorted(set(current) | set(newest)):
        if i in current:
            c = current[i]
            old = c.get("legacybranch")
            if old:
                kind = old.replace(".xx", "")
            else:
                kind = "both" if i in older and "gsp_proprietary_supported" in c["features"] else "open"
        else:
            c, kind = newest[i], "new"
        lines.append(f"{i}\t{kind}\t{name(c)}")
    OUT.write_text("# Made by scripts/make-cards.py from NVIDIA's supported-gpus.json (595.112.13, 580.196.11, 620.70.10).\n"
                   "# Changed and shortened; not NVIDIA's own file. (c) 2020 NVIDIA Corporation, see LICENSING.md.\n" + "\n".join(lines) + "\n")
    print(len(lines), "cards")


if __name__ == "__main__":
    main()
