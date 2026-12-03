#!/usr/bin/env bash
set -euo pipefail

# Fetch MXF test fixtures from GitHub Release assets.
# These are not stored in git — run this before `cargo test`.

REPO="jpwesselink/imferno"
TAG="test-data-v1"
ARCHIVE="imferno-test-data-mxf.tar.gz"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

# Skip if MXFs already present
if compgen -G "$ROOT/test-data/**/*.mxf" > /dev/null 2>&1; then
    echo "MXF files already present, skipping download."
    echo "To force re-download, run: find test-data -name '*.mxf' -delete"
    exit 0
fi

echo "Downloading test data from github.com/$REPO/releases/tag/$TAG ..."

TMPDIR="$(mktemp -d)"
trap 'rm -rf "$TMPDIR"' EXIT

gh release download "$TAG" -p "$ARCHIVE" -R "$REPO" -D "$TMPDIR"
EXTRACT="$TMPDIR/extract"
mkdir -p "$EXTRACT"
tar xzf "$TMPDIR/$ARCHIVE" -C "$EXTRACT"

# Some sample package directories were renamed after the archive was made.
# A file whose archive directory no longer exists goes to the sibling
# directory whose name is contained in the old one (letters in order),
# whose ASSETMAP.xml lists the file, and that the archive itself does not
# have; the longest such name wins.
is_subsequence() { # $1 within $2
    local a="$1" b="$2" i=0 j=0
    while [ "$i" -lt "${#a}" ] && [ "$j" -lt "${#b}" ]; do
        if [ "${a:i:1}" = "${b:j:1}" ]; then i=$((i + 1)); fi
        j=$((j + 1))
    done
    [ "$i" -eq "${#a}" ]
}

# macOS AppleDouble files (._*) in the archive are metadata, not fixtures.
find "$EXTRACT" -type f -name '._*' -delete

# Archive directories missing from the checkout, listed before anything is
# moved (moving creates directories, which must not change the answer).
MISSING=$'\n'
while IFS= read -r -d '' d; do
    rel="${d#"$EXTRACT"/}"
    [ -d "$ROOT/$rel" ] || MISSING="$MISSING$rel"$'\n'
done < <(find "$EXTRACT" -mindepth 1 -type d -print0)

while IFS= read -r -d '' f; do
    rel="${f#"$EXTRACT"/}"
    dir="$(dirname "$rel")"
    base="$(basename "$rel")"
    dest="$dir"
    if [[ "$MISSING" == *$'\n'"$dir"$'\n'* ]]; then
        parent="$(dirname "$dir")"
        old="$(basename "$dir")"
        best=""
        for cand in "$ROOT/$parent"/*/; do
            c="$(basename "$cand")"
            [ -e "$EXTRACT/$parent/$c" ] && continue
            is_subsequence "$c" "$old" || continue
            grep -qF "<Path>$base</Path>" "$cand/ASSETMAP.xml" 2>/dev/null || continue
            if [ "${#c}" -gt "${#best}" ]; then best="$c"; fi
        done
        if [ -n "$best" ]; then
            dest="$parent/$best"
        fi
    fi
    mkdir -p "$ROOT/$dest"
    mv "$f" "$ROOT/$dest/$base"
done < <(find "$EXTRACT" -type f -print0)

COUNT=$(find "$ROOT/test-data" -name '*.mxf' | wc -l | tr -d ' ')
echo "Extracted $COUNT MXF files into test-data/"
