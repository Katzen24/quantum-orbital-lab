from __future__ import annotations

import struct
import zlib

from web.views import PALETTES, View, build_scene, colouring


def png(pixels: bytes, size: int) -> bytes:
    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    stride = 3 * size
    rows = b"".join(b"\0" + pixels[start : start + stride] for start in range(0, len(pixels), stride))
    header = struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0)
    body = chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows, 6)) + chunk(b"IEND", b"")
    return b"\x89PNG\r\n\x1a\n" + body


def picture(view: View, size: int) -> bytes:
    colours = PALETTES[view.look["palette"]]
    cut = bool(view.values.get("cut", False))
    return png(build_scene(view).picture(*colours, colouring(view), size, cut), size)
