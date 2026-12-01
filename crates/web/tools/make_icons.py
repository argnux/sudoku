#!/usr/bin/env python3
"""Draws the app icon (a stylised sudoku board) as PNGs, using only the stdlib.

Usage: python3 tools/make_icons.py   (from crates/web; writes public/icons/*.png)

The icon is full-bleed with no transparency (iOS fills transparent pixels with
black) and keeps the board inside the central 80 %, so it also works as a
maskable icon on Android.
"""

import struct
import zlib
from pathlib import Path

BG = (47, 91, 211)  # --accent
PAPER = (255, 255, 255)
LINE = (47, 91, 211)
FILL = (159, 184, 247)  # --selected (light theme)

# Cells (row, col) shaded on the 9x9 board, for a hint of "digits".
SHADED = {(0, 0), (0, 4), (1, 7), (2, 2), (3, 5), (4, 1), (4, 4), (5, 8), (6, 3), (7, 6), (8, 0), (8, 4)}


def pixel(x: float, y: float) -> tuple[int, int, int]:
    """Colour at normalised coordinates (0..1)."""
    lo, hi = 0.17, 0.83  # board edges, inside the maskable safe zone
    if not (lo <= x < hi and lo <= y < hi):
        return BG
    u, v = (x - lo) / (hi - lo), (y - lo) / (hi - lo)
    cu, cv = u * 9, v * 9
    thick, thin = 0.10, 0.045  # line half-widths in cell units
    for c in (cu, cv):
        frac = c - round(c)
        k = round(c)
        width = thick if k % 3 == 0 else thin
        if abs(frac) < width:
            return LINE
    if (int(cv), int(cu)) in SHADED:
        return FILL
    return PAPER


def png(size: int) -> bytes:
    rows = []
    ss = 3  # supersampling for smooth lines
    for py in range(size):
        row = bytearray([0])
        for px in range(size):
            acc = [0, 0, 0]
            for sy in range(ss):
                for sx in range(ss):
                    r, g, b = pixel((px + (sx + 0.5) / ss) / size, (py + (sy + 0.5) / ss) / size)
                    acc[0] += r
                    acc[1] += g
                    acc[2] += b
            row += bytes(c // (ss * ss) for c in acc)
        rows.append(bytes(row))

    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    header = struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(b"".join(rows), 9))
        + chunk(b"IEND", b"")
    )


def main() -> None:
    out = Path(__file__).resolve().parent.parent / "public" / "icons"
    out.mkdir(parents=True, exist_ok=True)
    for size in (180, 192, 512):
        (out / f"icon-{size}.png").write_bytes(png(size))
        print(f"wrote {out / f'icon-{size}.png'}")


if __name__ == "__main__":
    main()
