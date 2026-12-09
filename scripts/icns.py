#!/usr/bin/env python3
"""Pack PNGs into a macOS .icns file, so the Mac icon can be made on any
system (Apple's iconutil exists only on a Mac). An .icns is a short header
then one entry per size; since macOS 10.7 each entry may simply hold a PNG.

    scripts/icns.py OUT.icns 32=a.png 64=b.png 128=c.png ...

The number is the PNG's width in pixels; each goes under the entry types
Apple reads for that pixel size (a 256 px PNG serves as 256 and 128@2x).
"""

import struct
import sys
from pathlib import Path

# Pixel width -> the entry types it fills (Apple's names, @2x ones too).
TYPES = {
    32: [b"ic11"],  # 16@2x
    64: [b"ic12"],  # 32@2x
    128: [b"ic07"],  # 128
    256: [b"ic08", b"ic13"],  # 256, 128@2x
    512: [b"ic09", b"ic14"],  # 512, 256@2x
    1024: [b"ic10"],  # 512@2x
}


def main() -> None:
    out, pairs = sys.argv[1], sys.argv[2:]
    body = b""
    for pair in pairs:
        size, png = pair.split("=", 1)
        data = Path(png).read_bytes()
        for kind in TYPES[int(size)]:
            # Each entry: its type, its length including these 8 bytes, the PNG.
            body += kind + struct.pack(">I", 8 + len(data)) + data
    Path(out).write_bytes(b"icns" + struct.pack(">I", 8 + len(body)) + body)


if __name__ == "__main__":
    main()
