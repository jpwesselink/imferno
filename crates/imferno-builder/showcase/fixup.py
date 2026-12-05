"""Finish an encoder's JPEG 2000 codestream for the builder: drop the COM
marker segments of the main header (the builder writes its own), and
optionally set Rsiz (SIZ) or Ccap15 (CAP), where the encoder has no option
for the value.

usage: python3 -I fixup.py <in.j2c> <out.j2c> [rsiz=<hex>] [ccap15=<hex>]
"""

import struct
import sys

src, dst = sys.argv[1:3]
values = dict(arg.split("=", 1) for arg in sys.argv[3:])
assert set(values) <= {"rsiz", "ccap15"}, f"unknown option: {values}"
rsiz = int(values["rsiz"], 16) if "rsiz" in values else None
ccap15 = int(values["ccap15"], 16) if "ccap15" in values else None
data = open(src, "rb").read()
assert data[:2] == b"\xff\x4f", "no SOC"
out = bytearray(data[:2])
seen_cap = False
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
    if marker == 0xFF50 and ccap15 is not None:
        # Lcap, Pcap (32 bits), then one Ccap per Pcap bit set, from the
        # most significant bit (Pcap1) down: Ccap15 is the only one here.
        pcap = struct.unpack(">I", segment[4:8])[0]
        assert pcap == 1 << 17, f"Pcap {pcap:08x}: not Pcap15 only"
        assert length == 8, f"Lcap {length}"
        segment[8:10] = struct.pack(">H", ccap15)
        seen_cap = True
    if marker != 0xFF64:
        out += segment
    i += 2 + length
assert ccap15 is None or seen_cap, "no CAP marker"
open(dst, "wb").write(out)
