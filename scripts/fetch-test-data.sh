#!/usr/bin/env bash
set -euo pipefail

# Fetch MXF test fixtures from GitHub Release assets.
# These are not stored in git — run this before `cargo test`.
#
# The archive is downloaded and unpacked once into a cache shared by every
# checkout and worktree (IMFERNO_TEST_DATA_CACHE, default
# ~/.cache/imferno). Each checkout gets hard links to the cached files
# (copies when the cache is on another file system), so a new worktree
# costs no download and no disk space. Not symbolic links: a sample
# package holding one would be reported as such (ST 429-9).

REPO="jpwesselink/imferno"
TAG="test-data-v1"
ARCHIVE="imferno-test-data-mxf.tar.gz"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

# Directories under test-data that hold files in git (outside a git
# checkout: files other than the fetched ones), with their parents.
tracked_files() {
    if git -C "$ROOT" rev-parse --is-inside-work-tree > /dev/null 2>&1; then
        git -C "$ROOT" ls-files test-data
    else
        (cd "$ROOT" && find test-data -type f ! -name '*.mxf' ! -name '.mxf-fetched')
    fi
}
tracked_dirs() {
    tracked_files | while IFS= read -r f; do
        d="$(dirname "$f")"
        while [ "$d" != "." ]; do
            echo "$d"
            d="$(dirname "$d")"
        done
    done | sort -u
}
TRACKED=$'\n'"$(tracked_dirs)"$'\n'

# The stamp records the archive and the directory layout the MXFs were
# placed into. Skip only when both match: after a sample package directory
# is renamed, a fetch from before the rename left its MXFs in the old
# directory, and the files must be placed again.
STAMP="$ROOT/test-data/.mxf-fetched"
LAYOUT="$TAG $(printf '%s' "$TRACKED" | cksum | tr -d ' ')"
if [ "${1:-}" != "--force" ] && [ -f "$STAMP" ] && [ "$(cat "$STAMP")" = "$LAYOUT" ]; then
    echo "MXF files already in place, skipping download."
    echo "To force re-download, run: $0 --force"
    exit 0
fi

CACHE="${IMFERNO_TEST_DATA_CACHE:-$HOME/.cache/imferno}/$TAG"
EXTRACT="$CACHE/extract"
if [ "${1:-}" = "--force" ] || [ ! -f "$CACHE/.complete" ]; then
    echo "Downloading test data from github.com/$REPO/releases/tag/$TAG ..."
    rm -rf "$CACHE"
    mkdir -p "$CACHE"
    TMPDIR="$(mktemp -d)"
    trap 'rm -rf "$TMPDIR"' EXIT
    gh release download "$TAG" -p "$ARCHIVE" -R "$REPO" -D "$TMPDIR"
    mkdir -p "$EXTRACT"
    tar xzf "$TMPDIR/$ARCHIVE" -C "$EXTRACT"
    # macOS AppleDouble files (._*) in the archive are metadata, not fixtures.
    find "$EXTRACT" -type f -name '._*' -delete
    touch "$CACHE/.complete"
else
    echo "Using cached test data in $CACHE"
fi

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

COUNT=$(find "$EXTRACT" -type f | wc -l | tr -d ' ')

# Archive directories missing from the checkout, listed before anything is
# moved (moving creates directories, which must not change the answer). A
# directory left on disk from before a rename, holding no file in git, is
# missing too: the MXFs go to the renamed directory.
MISSING=$'\n'
while IFS= read -r -d '' d; do
    rel="${d#"$EXTRACT"/}"
    [[ "$TRACKED" == *$'\n'"$rel"$'\n'* ]] || MISSING="$MISSING$rel"$'\n'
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
    ln -f "$f" "$ROOT/$dest/$base" 2> /dev/null || cp -f "$f" "$ROOT/$dest/$base"
done < <(find "$EXTRACT" -type f -print0)

echo "$LAYOUT" > "$STAMP"
echo "Linked $COUNT MXF files into test-data/"
