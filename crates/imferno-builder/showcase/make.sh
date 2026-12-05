#!/usr/bin/env bash
# Regenerate the showcase codestreams (*.j2c) in this folder: render the
# title card (card.html) with headless Chrome at each picture size, convert
# it with ffmpeg, encode it with OpenJPEG (opj_compress) or, for HTJ2K,
# OpenJPH (ojph_compress), then drop the encoder's COM marker and, where
# the encoder cannot write it, set Rsiz or Ccap15 (fixup.py). See README.md
# for the versions used.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
chrome="${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# render <width> <height> <variant line> <out.png>
render() {
    local variant
    variant="$(python3 -I -c 'import sys, urllib.parse; print(urllib.parse.quote(sys.argv[1]))' "$3")"
    "$chrome" --headless=new --disable-gpu --hide-scrollbars \
        --force-device-scale-factor=1 --window-size="$1,$2" \
        --allow-file-access-from-files --virtual-time-budget=2000 \
        --screenshot="$4" "file://$here/card.html?variant=$variant" >/dev/null 2>&1
}

# YCbCr 4:2:2 10-bit, BT.709 narrow range, planar 16-bit little-endian.
ycc422() {
    ffmpeg -v error -y -i "$1" \
        -vf "scale=out_color_matrix=bt709:out_range=tv,format=yuv422p10le" \
        -f rawvideo "$2"
}

# RGB of <bits> bits, planar 16-bit little-endian in R, G, B order.
rgb() {
    ffmpeg -v error -y -i "$1" \
        -vf "format=gbrp$3le,shuffleplanes=2:0:1,format=gbrp$3le" \
        -f rawvideo "$2"
}

# App #2 2013: HD 10-bit YCbCr 4:2:2, Broadcast Contribution Single Tile
# Level 3 (Rsiz 0103h, which opj_compress has no option for), one tile-part
# per component and a TLM marker, as the IMF cards.
render 1920 1080 "App #2 2013 · HD · 10 bit · YCbCr 4:2:2" "$work/a.png"
ycc422 "$work/a.png" "$work/a.rawl"
opj_compress -i "$work/a.rawl" -o "$work/a.j2c" \
    -F 1920,1080,3,10,u@1x1:2x1:2x1 \
    -n 6 -b 32,32 -c "[256,256],[256,256],[256,256],[256,256],[256,256],[128,128]" \
    -p CPRL -TP C -TLM -I -mct 0 -GuardBits 1 -r 300 >/dev/null
python3 -I "$here/fixup.py" "$work/a.j2c" "$here/bcst-hd-ycc422-b10.j2c" rsiz=0103

# App #2E 2020: HD 10-bit YCbCr 4:2:2, IMF 2K single tile lossy M6S3.
render 1920 1080 "App #2E 2020 · HD · 10 bit · YCbCr 4:2:2" "$work/b.png"
ycc422 "$work/b.png" "$work/b.rawl"
opj_compress -i "$work/b.rawl" -o "$work/b.j2c" \
    -F 1920,1080,3,10,u@1x1:2x1:2x1 \
    -IMF 2K,mainlevel=6,sublevel=3,framerate=24 -n 6 \
    -I -mct 0 -GuardBits 1 -r 300 >/dev/null
python3 -I "$here/fixup.py" "$work/b.j2c" "$here/imf2k-hd-ycc422-b10.j2c"

# App #2E 2020: UHD 12-bit RGB, IMF 4K single tile lossy M6S3.
render 3840 2160 "App #2E 2020 · UHD · 12 bit · RGB" "$work/c.png"
rgb "$work/c.png" "$work/c.rawl" 12
opj_compress -i "$work/c.rawl" -o "$work/c.j2c" \
    -F 3840,2160,3,12,u \
    -IMF 4K,mainlevel=6,sublevel=3,framerate=24 -n 7 \
    -I -mct 1 -GuardBits 1 -r 300 >/dev/null
python3 -I "$here/fixup.py" "$work/c.j2c" "$here/imf4k-uhd-rgb-b12.j2c"

# App #2E 2023: UHD 10-bit RGB, HTJ2K (Rsiz 4000h, CAP), 9/7 irreversible,
# one tile-part per resolution and a TLM marker (RPCL, ST 2067-21:2023
# Table I.1). Ccap15 0023h: HTIRV and MAGB_P 3, for parameter B 11 of
# Table I.3 (10 bit, colour transform); ojph_compress writes MAGB_P 0. The
# step size keeps the largest exponent of the QCD at 11, so that no
# sub-band has more than 11 magnitude bits (one guard bit).
render 3840 2160 "App #2E 2023 · UHD · 10 bit · RGB · HTJ2K" "$work/d.png"
rgb "$work/d.png" "$work/d.rawl" 10
python3 -I "$here/ppm.py" "$work/d.rawl" "$work/d.ppm" 3840 2160 10
ojph_compress -i "$work/d.ppm" -o "$work/d.j2c" \
    -num_decomps 6 -block_size '{32,32}' -precincts '{128,128},{256,256}' \
    -prog_order RPCL -tileparts R -tlm_marker true \
    -colour_trans true -reversible false -qstep 0.04 >/dev/null
python3 -I "$here/fixup.py" "$work/d.j2c" "$here/ht-uhd-rgb-b10.j2c" ccap15=0023

ls -l "$here"/*.j2c
