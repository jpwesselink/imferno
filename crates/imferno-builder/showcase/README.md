# Showcase title cards

The showcase presets (`corpus/recipes/showcase/`) play a title card you can
look at instead of dummy frames. The card is encoded once per set of coding
parameters and committed here as a JPEG 2000 codestream; the builder repeats
it for every frame (48 frames, two seconds at 24 fps) and swaps the
encoder's COM marker for its own provenance comment
(`src/showcase.rs`). Nothing is encoded at build time.

| File | Used by | Picture | Coding | Bytes |
|---|---|---|---|---|
| `bcst-hd-ycc422-b10.j2c` | `app2v2013-showcase` | 1920x1080, 10 bit, YCbCr 4:2:2 | Broadcast Contribution Single Tile Level 3 (Rsiz 0103h), CPRL, 5 levels | 25 886 |
| `imf2k-hd-ycc422-b10.j2c` | `app2e2020-ycc-showcase` | 1920x1080, 10 bit, YCbCr 4:2:2 | IMF 2K single tile lossy M6S3 (Rsiz 0436h), CPRL, 5 levels | 29 609 |
| `imf4k-uhd-rgb-b12.j2c` | `app2e2020-uhd-b12-pcm51-showcase` | 3840x2160, 12 bit, RGB | IMF 4K single tile lossy M6S3 (Rsiz 0536h), CPRL, 6 levels, colour transform | 177 885 |
| `ht-uhd-rgb-b10.j2c` | `app2e2023-uhd-ht-showcase` | 3840x2160, 10 bit, RGB | HTJ2K (Rsiz 4000h, CAP Pcap 00020000h, Ccap15 0020h), RPCL, 6 levels | 178 261 |

All four: one tile, one layer, 9/7 irreversible, 32x32 code-blocks, precincts
128x128 at the lowest resolution and 256x256 above, one guard bit, scalar
expounded quantization: the coding parameters the builder declares for these
pictures. The step sizes (QCD) and, for HTJ2K, MAGB_P are the encoder's; the
builder writes the descriptor from the codestream's main header, and a test
(`descriptors_match_the_codestreams`) checks the two agree. Compression is
about 200:1 of the uncompressed picture.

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
where the encoder has no option for it). `ppm.py` writes the 10-bit PPM
OpenJPH reads. Output is deterministic with these versions:

- Google Chrome (headless), macOS
- ffmpeg 9.0.2 (Homebrew)
- OpenJPEG `opj_compress` 2.5.4 (Homebrew `openjpeg`)
- OpenJPH `ojph_compress` 0.33.0 (Homebrew `openjph`)

The encoder command lines, as in `make.sh`:

```sh
# bcst-hd-ycc422-b10.j2c (then fixup.py … 0103)
opj_compress -i a.rawl -o a.j2c -F 1920,1080,3,10,u@1x1:2x1:2x1 \
  -n 6 -b 32,32 -c "[256,256],[256,256],[256,256],[256,256],[256,256],[128,128]" \
  -p CPRL -I -mct 0 -GuardBits 1 -r 300

# imf2k-hd-ycc422-b10.j2c
opj_compress -i b.rawl -o b.j2c -F 1920,1080,3,10,u@1x1:2x1:2x1 \
  -IMF 2K,mainlevel=6,sublevel=3,framerate=24 -n 6 -I -mct 0 -GuardBits 1 -r 300

# imf4k-uhd-rgb-b12.j2c
opj_compress -i c.rawl -o c.j2c -F 3840,2160,3,12,u \
  -IMF 4K,mainlevel=6,sublevel=3,framerate=24 -n 7 -I -mct 1 -GuardBits 1 -r 300

# ht-uhd-rgb-b10.j2c
ojph_compress -i d.ppm -o d.j2c -num_decomps 6 -block_size '{32,32}' \
  -precincts '{128,128},{256,256}' -prog_order RPCL -colour_trans true \
  -reversible false -qstep 0.014
```

The YCbCr pictures are converted with BT.709 coefficients to narrow range
(`scale=out_color_matrix=bt709:out_range=tv,format=yuv422p10le`).

A new set of coding parameters needs a new card here, a line in `make.sh`,
and an entry in `CARDS` in `src/showcase.rs`.
