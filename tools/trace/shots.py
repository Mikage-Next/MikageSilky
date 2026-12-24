#!/usr/bin/env python3
"""Compares two folders of screenshots with the same names, such as the
agent's (`original.sh --shots`) and the runtime's (`silky-run play --shots`).

    shots.py ORIGINAL OURS [NAME...] [--sheet OUT.png]

For each pair it prints the mean difference, how many pixels are clearly
different, and the box around those. NAME picks the shots that begin with
it. --sheet writes the pairs that differ side by side, with a third picture
that marks where. Needs Pillow and NumPy.
"""

import argparse
import sys
from pathlib import Path

import numpy as np
from PIL import Image

# A smaller difference is the edge of a letter drawn by another rasterizer,
# or a picture scaled by another one.
CLEAR = 48


def load(path):
    with Image.open(path) as im:
        return np.asarray(im.convert("RGB"))


def difference(a, b):
    """The largest difference of the three colours, for each pixel."""
    return np.where(a > b, a - b, b - a).max(axis=2)


def row(a, b, clear, box):
    """Both shots and the marked one, cut to the box and some space."""
    h, w = clear.shape
    x0, y0, x1, y1 = box
    x0, y0, x1, y1 = max(x0 - 40, 0), max(y0 - 40, 0), min(x1 + 40, w), min(y1 + 40, h)
    marked = a[y0:y1, x0:x1] // 3
    marked[clear[y0:y1, x0:x1]] = (255, 0, 0)
    pictures = [a[y0:y1, x0:x1], b[y0:y1, x0:x1], marked]
    gap = np.full((y1 - y0, 6, 3), 255, np.uint8)
    return np.hstack([pictures[0], gap, pictures[1], gap, pictures[2]])


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("original", type=Path)
    p.add_argument("ours", type=Path)
    p.add_argument("names", nargs="*")
    p.add_argument("--sheet", type=Path)
    p.add_argument("--allow", type=int, default=0, help="clearly different pixels that still pass")
    args = p.parse_args()

    def shots(folder):
        files = [f for f in folder.iterdir() if f.suffix.lower() in (".bmp", ".png")]
        return {f.stem: f for f in files if not args.names or f.stem.startswith(tuple(args.names))}

    theirs, ours = shots(args.original), shots(args.ours)
    rows, failed = [], 0
    for name in sorted(theirs.keys() | ours.keys()):
        if name not in theirs or name not in ours:
            print(f"{name}: only in {args.original if name in theirs else args.ours}")
            failed += 1
            continue
        a, b = load(theirs[name]), load(ours[name])
        if a.shape != b.shape:
            print(f"{name}: {a.shape[1]}x{a.shape[0]} against {b.shape[1]}x{b.shape[0]}")
            failed += 1
            continue
        d = difference(a, b)
        clear = d > CLEAR
        line = f"{name}: mean {d.mean():.2f}, {clear.sum()} clearly different"
        if clear.any():
            ys, xs = np.nonzero(clear)
            box = (int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1)
            line += f" in {box[0]},{box[1]} to {box[2]},{box[3]}"
            if clear.sum() > args.allow:
                failed += 1
                rows.append(row(a, b, clear, box))
        print(line)
    if args.sheet and rows:
        width = max(r.shape[1] for r in rows)
        sheet = [np.pad(r, ((0, 12), (0, width - r.shape[1]), (0, 0)), constant_values=255) for r in rows]
        Image.fromarray(np.vstack(sheet)).save(args.sheet)
    if not theirs and not ours:
        print("no shots to compare")
        return 2
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
