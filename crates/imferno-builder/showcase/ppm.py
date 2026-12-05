"""Planar 16-bit little-endian R, G, B samples (from ffmpeg) to a binary PPM
of maxval 2^bits - 1, which ojph_compress reads as `bits`-bit RGB.

usage: python3 -I ppm.py <in.raw> <out.ppm> <width> <height> <bits>
"""

import sys
from array import array

src, dst, width, height, bits = sys.argv[1:6]
width, height, bits = int(width), int(height), int(bits)
n = width * height
planes = array("H")
with open(src, "rb") as f:
    planes.frombytes(f.read())
if sys.byteorder != "little":
    planes.byteswap()
assert len(planes) == 3 * n, f"{len(planes)} samples, expected {3 * n}"
out = array("H", bytes(2 * 3 * n))
for c in range(3):
    out[c::3] = planes[c * n:(c + 1) * n]
if sys.byteorder == "little":
    out.byteswap()  # PPM samples are big-endian
with open(dst, "wb") as f:
    f.write(f"P6\n{width} {height}\n{(1 << bits) - 1}\n".encode("ascii"))
    f.write(out.tobytes())
