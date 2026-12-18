#!/usr/bin/env python3
"""Check vendored XSDs against the document elements SMPTE publishes.

Usage:
    python3 specs/comparisons/_tools/check_xsd_drift.py
        [--manifest specs/comparisons/_tools/manifest.json] [--strict]

Behaviour:
    Every vendored XSD is the document element SMPTE publishes with its
    standard on pub.smpte.org. For each manifest entry with an `element`
    (`zip`, `inner`, `member`), download
    `https://pub.smpte.org/doc/<zip>`, open the inner zip `inner` in it
    (or read from the outer zip when `inner` is null), read `member`, and
    compare its SHA-256 with the vendored file in
    `crates/imferno-core/specs/`. Prints a one-line status per file and a
    summary, and exits non-zero if any vendored XSD differs (drift).

    The zips are read in memory with `zipfile`; nothing in them is
    extracted or executed.

    Entries with `"element": null` have no published element (ST 429-8,
    ST 429-9; see crates/imferno-core/specs/README.md) and are skipped.
    Entries with `"location": "external"` are XSDs imferno does not use,
    so they are not in the repository. They are read from
    `$IMFERNO_EXTERNAL_XSD_DIR` (default `~/projects/specs/smpte-xsd`).
    When that copy is missing the entry is reported and skipped, or
    counted as drift with `--strict`.

    Designed for periodic CI runs — not on every PR — so a slow or
    unavailable pub.smpte.org does not gate the merge queue.

Exit codes:
    0   every vendored XSD byte-matches its published element
    1   one or more vendored XSDs differ (or, with --strict, a fetch failed)
    2   manifest missing / unreadable
"""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import os
import sys
import urllib.error
import urllib.request
import zipfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[3]
SPECS_DIR = REPO_ROOT / "crates" / "imferno-core" / "specs"
DEFAULT_MANIFEST = REPO_ROOT / "specs" / "comparisons" / "_tools" / "manifest.json"
EXTERNAL_XSD_DIR = Path(
    os.environ.get("IMFERNO_EXTERNAL_XSD_DIR")
    or Path.home() / "projects" / "specs" / "smpte-xsd"
)
PUB_BASE = "https://pub.smpte.org/doc/"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def fetch(url: str, cache: dict[str, bytes]) -> tuple[bytes | None, str | None]:
    if url in cache:
        return cache[url], None
    try:
        with urllib.request.urlopen(url, timeout=60) as resp:
            data = resp.read()
    except urllib.error.HTTPError as e:
        return None, f"HTTP {e.code} from {url}"
    except (urllib.error.URLError, TimeoutError) as e:
        return None, f"network error: {e}"
    cache[url] = data
    return data, None


def published_element(element: dict, cache: dict[str, bytes]) -> tuple[bytes | None, str | None]:
    url = PUB_BASE + element["zip"]
    outer, err = fetch(url, cache)
    if outer is None:
        return None, err
    try:
        with zipfile.ZipFile(io.BytesIO(outer)) as z:
            if element.get("inner"):
                inner = z.read(element["inner"])
                with zipfile.ZipFile(io.BytesIO(inner)) as zi:
                    return zi.read(element["member"]), None
            return z.read(element["member"]), None
    except (KeyError, zipfile.BadZipFile) as e:
        return None, f"{url}: {e}"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--manifest",
        default=str(DEFAULT_MANIFEST),
        help="Path to manifest.json (defaults to specs/comparisons/_tools/manifest.json)",
    )
    parser.add_argument(
        "--strict",
        action="store_true",
        help="Treat missing local copies and failed downloads as drift (default: skipped).",
    )
    args = parser.parse_args()

    manifest_path = Path(args.manifest)
    if not manifest_path.is_file():
        print(f"manifest not found: {manifest_path}", file=sys.stderr)
        return 2
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as e:
        print(f"manifest JSON parse error: {e}", file=sys.stderr)
        return 2

    cache: dict[str, bytes] = {}
    drift = skipped = matches = 0
    for basename, info in sorted(manifest.get("specs", {}).items()):
        element = info.get("element")
        if element is None:
            print(f"[skip] {basename}: no published element in the manifest")
            skipped += 1
            continue
        if info.get("location") == "external":
            local = EXTERNAL_XSD_DIR / basename
        else:
            local = SPECS_DIR / basename
        if not local.is_file():
            verdict = "drift" if args.strict else "skip"
            print(f"[{verdict}] {basename}: no local copy at {local}")
            if args.strict:
                drift += 1
            else:
                skipped += 1
            continue
        published, err = published_element(element, cache)
        if published is None:
            verdict = "drift" if args.strict else "skip"
            print(f"[{verdict}] {basename}: {err}")
            if args.strict:
                drift += 1
            else:
                skipped += 1
            continue
        local_hash = sha256_bytes(local.read_bytes())
        published_hash = sha256_bytes(published)
        if local_hash == published_hash:
            print(f"[ok]   {basename}")
            matches += 1
        else:
            print(
                f"[drift] {basename}: local={local_hash[:12]} published={published_hash[:12]} "
                f"({element['zip']})"
            )
            drift += 1

    print(f"\nSummary: {matches} match, {drift} drift, {skipped} skip", file=sys.stderr)
    return 1 if drift else 0


if __name__ == "__main__":
    sys.exit(main())
