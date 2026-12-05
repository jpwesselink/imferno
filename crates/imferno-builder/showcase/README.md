# Showcase title cards

The showcase presets (`corpus/recipes/showcase/`) play a title card you can
look at instead of dummy frames. The card is encoded once per set of coding
parameters and committed here as a JPEG 2000 codestream; the builder repeats
it for every frame (48 frames, two seconds at 24 fps) and swaps the
encoder's COM marker for its own provenance comment
(`src/showcase.rs`). Nothing is encoded at build time.

| File | Used by | Picture | Coding | Bytes |
|---|---|---|---|---|
| `bcst-hd-ycc422-b10.j2c` | `app2v2013-showcase` | 1920x1080, 10 bit, YCbCr 4:2:2 | Broadcast Contribution Single Tile Level 3 (Rsiz 0103h), CPRL, 5 levels | 25 863 |
| `imf2k-hd-ycc422-b10.j2c` | `app2e2020-ycc-showcase` | 1920x1080, 10 bit, YCbCr 4:2:2 | IMF 2K single tile lossy M6S3 (Rsiz 0436h), CPRL, 5 levels | 29 609 |
| `imf4k-uhd-rgb-b12.j2c` | `app2e2020-uhd-b12-pcm51-showcase` | 3840x2160, 12 bit, RGB | IMF 4K single tile lossy M6S3 (Rsiz 0536h), CPRL, 6 levels, colour transform | 177 885 |
| `ht-uhd-rgb-b10.j2c` | `app2e2023-uhd-ht-showcase` | 3840x2160, 10 bit, RGB | HTJ2K (Rsiz 4000h, CAP Pcap 00020000h, Ccap15 0023h), RPCL, 6 levels | 106 918 |

All four: one tile, one layer, 9/7 irreversible, 32x32 code-blocks, precincts
128x128 at the lowest resolution and 256x256 above, one guard bit, scalar
expounded quantization, a TLM marker: the coding parameters the builder
declares for these pictures. CPRL cards have one tile-part per component,
the RPCL (HTJ2K) card one per resolution. The step sizes (QCD) are the
encoder's; the builder writes the descriptor from the codestream's main
header, and a test (`descriptors_match_the_codestreams`) checks the two
agree. Compression is about 200:1 of the uncompressed picture (HTJ2K about
290:1).

## Constraints checked, and against what

- `ht-uhd-rgb-b10.j2c`: against ST 2067-21:2023 Annex I, Table I.1
  (APP2.HT.IRV): one tile at the origin, 3 components of the same Ssiz,
  one layer, 6 levels (UHD), 32x32 HT code-blocks (style 40h), 9/7,
  precincts 7 for the NLLL band and 8 above, RPCL with one tile-part per
  resolution (7), TLM present, no PPM or POC, Pcap15 only, Ccap15 HTIRV
  with bits 11-15 zero, and MAGB_P 3 for parameter B 11 of Table I.3
  (Ssiz 9, SGcod.C 1). OpenJPH writes MAGB_P 0, so `fixup.py` sets Ccap15.
  The step size (`-qstep 0.04`) keeps the largest QCD exponent at 11, so
  no sub-band has more than B magnitude bits (one guard bit). Parameter B
  bounds the HT cleanup magnitudes (ITU-T T.814 | ISO/IEC 15444-15 8.7.3,
  A.3.7): the card meets it both as a bound on the magnitude bits the QCD
  allows and on those used.
- `imf2k-hd-ycc422-b10.j2c` and `imf4k-uhd-rgb-b12.j2c`: the IMF profiles
  of ISO/IEC 15444-1 (Rsiz, levels, code-blocks, precincts, CPRL,
  tile-parts per component, TLM) as OpenJPEG's `-IMF` option applies and
  checks them; not checked here against the ISO/IEC 15444-1 text, which is
  not at hand.
- `bcst-hd-ycc422-b10.j2c`: ST 2067-20:2013 only names Broadcast
  Contribution Single Tile Profile Level 3 of ISO/IEC 15444-1 Amendment 3
  and has no codestream constraints of its own; the Amendment 3 text is not
  at hand, so the profile's constraints are not checked. The TLM marker and
  one tile-part per component match the IMF cards; nothing in ST
  2067-20:2013 rules them out.

imferno checks the HT-J2K constraints on the codestream of the first
frame of an App #2E 2023 or 2026 Image Track File (TLM, POC and PPM
markers, tile-parts, MAGB_P against Tables I.2, I.3 and H.2, and the rows
the sub-descriptor carries), and on every card the sub-descriptor against
the main header; the constraints of the ISO/IEC 15444-1 profiles (the
IMF and Broadcast Contribution cards) are not checked.

## The card

`card.html`: black background, two lines in JetBrains Mono
(`../fonts/JetBrainsMono-Regular.otf`, SIL Open Font License 1.1, see
`../fonts/OFL.txt`) on `#121212` boxes, "Imferno testing materials." in
`#f97316` and the rest in `#dfdfd6`, and a small third line naming the
variant, taken from the query string.

## Regenerate

```sh
crates/imferno-builder/showcase/make.sh
```

It renders the card with headless Chrome at the picture size, converts it
with ffmpeg, encodes it, and runs `fixup.py` (drop the COM marker; set Rsiz
or Ccap15 where the encoder has no option for it). `ppm.py` writes the
10-bit PPM OpenJPH reads. Output is deterministic with these versions:

- Google Chrome 158.0.8127.108 (headless), macOS
- ffmpeg 9.0.2 (Homebrew)
- OpenJPEG `opj_compress` 2.5.4 (Homebrew `openjpeg`)
- OpenJPH `ojph_compress` 0.33.0 (Homebrew `openjph`)

The encoder command lines, as in `make.sh`:

```sh
# bcst-hd-ycc422-b10.j2c (then fixup.py … rsiz=0103)
opj_compress -i a.rawl -o a.j2c -F 1920,1080,3,10,u@1x1:2x1:2x1 \
  -n 6 -b 32,32 -c "[256,256],[256,256],[256,256],[256,256],[256,256],[128,128]" \
  -p CPRL -TP C -TLM -I -mct 0 -GuardBits 1 -r 300

# imf2k-hd-ycc422-b10.j2c
opj_compress -i b.rawl -o b.j2c -F 1920,1080,3,10,u@1x1:2x1:2x1 \
  -IMF 2K,mainlevel=6,sublevel=3,framerate=24 -n 6 -I -mct 0 -GuardBits 1 -r 300

# imf4k-uhd-rgb-b12.j2c
opj_compress -i c.rawl -o c.j2c -F 3840,2160,3,12,u \
  -IMF 4K,mainlevel=6,sublevel=3,framerate=24 -n 7 -I -mct 1 -GuardBits 1 -r 300

# ht-uhd-rgb-b10.j2c (then fixup.py … ccap15=0023)
ojph_compress -i d.ppm -o d.j2c -num_decomps 6 -block_size '{32,32}' \
  -precincts '{128,128},{256,256}' -prog_order RPCL \
  -tileparts R -tlm_marker true -colour_trans true \
  -reversible false -qstep 0.04
```

The YCbCr pictures are converted with BT.709 coefficients to narrow range
(`scale=out_color_matrix=bt709:out_range=tv,format=yuv422p10le`).

A new set of coding parameters needs a new card here, a line in `make.sh`,
and an entry in `CARDS` in `src/showcase.rs`.
