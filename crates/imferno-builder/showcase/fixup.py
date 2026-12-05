"""Finish an encoder's JPEG 2000 codestream for the builder: drop the COM
marker segments of the main header (the builder writes its own), and
optionally set Rsiz.

usage: python3 -I fixup.py <in.j2c> <out.j2c> [rsiz-hex]
"""

import struct
import sys

src, dst = sys.argv[1:3]
rsiz = int(sys.argv[3], 16) if len(sys.argv) > 3 else None
data = open(src, "rb").read()
assert data[:2] == b"\xff\x4f", "no SOC"
out = bytearray(data[:2])
i = 2
while True:
    marker = struct.unpack(">H", data[i:i + 2])[0]
    if marker == 0xFF90:  # SOT: the main header ends here
        out += data[i:]
        break
    length = struct.unpack(">H", data[i + 2:i + 4])[0]
    segment = bytearray(data[i:i + 2 + length])
    if marker == 0xFF51 and rsiz is not None:
        segment[4:6] = struct.pack(">H", rsiz)
    if marker != 0xFF64:
        out += segment
    i += 2 + length
open(dst, "wb").write(out)
