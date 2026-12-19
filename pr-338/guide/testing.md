> For AI agents: the complete documentation index is available at /imferno/pr-338/llms.txt, the full documentation bundle is available at /imferno/pr-338/llms-full.txt.

# How imferno is tested

imferno is tested in layers: every requirement of a standard is traced to the
rules that check it and to the tests that show those rules fire; small
packages are generated with one known fault each; hostile packages try to
make the validator crash or hang; and fuzzing feeds it random input every
night.

Every number on this page is computed from the repository by
`cargo xtask generate-docs`, which the docs build runs first, so the numbers
cannot go stale.

## Requirements

Every requirement of every edition of a standard with a requirement list is
one row in a traceability matrix: standard, edition, clause, requirement, the
rules that check it, and the tests of those rules.

- 6385 requirement rows, for 52 editions of 28 standards.
- 1312 requirements are checked by rules. For 1176 of them, each of
  their rules has a test that asserts the rule fires. A test that only shows a
  rule stays silent does not count.
- 1341 of the 1390 rules have such a test. The rest are listed in
  `xtask/known-untested.txt`, which may only shrink.

The counts are per edition: a test that names a rule in another edition does
not count for this one. The standards' pages give the numbers per edition;
[How to verify](/imferno/pr-338/reference/standards.md#how-to-verify) explains what is counted.
The matrix itself: [traceability.json](../traceability.json) and
[traceability.csv](../traceability.csv).

## XML schemas

The XML documents of a package are checked against the XML schema of their
standard and edition, where imferno has it. Schema findings have their own `XSD` codes, listed under
[imferno checks](/imferno/pr-338/reference/requirements/imferno-checks.md). imferno carries
37 schema files in `crates/imferno-core/specs`; a weekly job
compares them with the published copies.

The schemas checked, by the name their findings give: `AM-2014`, `CPL-2013`, `CPL-2016`, `CPL-2020`, `DCI-PKL-2007`, `OPL-2014`, `PKL-2016`, `SCM-2018`.

## Test packages

The builder (`crates/imferno-builder`) writes small, complete IMF packages:
Asset Map, Packing List, CPL and MXF Track Files. Each package comes from a
recipe, a short TOML file. A case is named by the path of its recipe under
`corpus/recipes/`, without `.toml`, for example `presets/app2e2020-base`;
the recipe states that name in its `case` field.
`cargo xtask build-case <name>` rebuilds it into the folder of the same name
under `test-data/generated/`; the last part of the name is enough when no
other case ends the same way. The package's README and CPL Annotation carry the
case name, the recipe hash and the builder format, so they say which recipe
made the bytes. The same recipe and builder format give the same bytes: the
962 recipes are committed with the SHA-256 of each
package's files, and a test fails when those bytes change while the recipe
and the builder format did not.

Each package carries a `README.md`, listed in its Packing List as an asset
of type `text/markdown` and in its Asset Map. ST 2067-2:2016 and 2020
§7.3.1 and ST 2067-2:2013 §7.2 let the Packing List reference assets not
listed in Table 19 (2013: Table 18). It says what the package is and, for a
fault case, what was changed and which rule and clause that breaks; it also
gives the case name, the recipe hash, the Core Constraints and Application
editions, the expected result, the command that rebuilds the package, and
where the recipe and the license are.

**Presets.** 50 presets, one or more per application edition,
must validate without errors. 9 variants of them each change one
thing and must give exactly the findings expected.

| Preset | Package | Expected |
| --- | --- | --- |
| `app2v2013-base` |  | no errors |
| `app2v2016-base` |  | no errors |
| `app2v2016-rgb` |  | no errors |
| `app2e2014-base` |  | no errors |
| `app2e2016-rgb-p25` |  | no errors |
| `app2e2020-base` |  | no errors |
| `app2e2020-uhd-b12-pcm51` |  | no errors |
| `app2e2020-ycc-p5994` |  | no errors |
| `app2e2023-base` |  | no errors |
| `app2e2023-uhd-ht` |  | no errors |
| `app2e2026-base` |  | no errors |
| `app2e2026-b12-ht-nott` |  | no errors |
| `app2e2020-opl` |  | no errors |
| `app2e2020-scm` |  | no errors |
| `app2v2013-opl` |  | no errors |
| `app2e2020-isxd` |  | no errors |
| `app2e2020-iab` |  | no errors |
| `app2e2016-iab` |  | no errors |
| `app2e2020-sadm` |  | no errors |
| `app2e2020-sadm-sadm2` |  | no errors |
| `app2e2026-adm` |  | no errors |
| `app2e2026-adm-adm2` |  | no errors |
| `app5v2018-base` |  | no errors |
| `app5v2018-picture2` |  | no errors |
| `app2e2020-signed-cpl` |  | no errors |
| `app2e2020-signed-pkl` |  | no errors |
| `app2e2020-signed-cpl-signed-pkl` |  | no errors |
| `app2e2020-scm-signed-scm` |  | no errors |
| `app2e2020-encrypted` |  | no errors |
| `app2e2020-integrity` |  | no errors |
| `app2e2020-isxd-isxd2` |  | no errors |
| `app2e2020-iab-iab2` |  | no errors |
| `app2e2020-isxd-encrypted` |  | no errors |
| `app2e2020-picture2` |  | no errors |
| `app2v2016-picture2` |  | no errors |
| `app2e2020-stereo` |  | no errors |
| `app2e2020-ycc-p25-stereo` |  | no errors |
| `app2e2020-ycc-i25` |  | no errors |
| `app2e2020-anc` |  | no errors |
| `app2e2020-cdp` |  | no errors |
| `app2e2020-audio2` |  | no errors |
| `app2e2020-audiob` |  | no errors |
| `app2e2020-gosg` |  | no errors |
| `app2e2020-unplayed` |  | no errors |
| `app2e2020-ttfont` |  | no errors |
| `app2e2020-noaudio-nott` |  | no errors |
| `app2e2020-unplayed-anc` |  | no errors |
| `app2v2013-unplayed-anc` |  | no errors |
| `app2e2020-unplayed-mpeg` |  | no errors |
| `app2v2013-unplayed-mpeg` |  | no errors |
| `app2e2020-kag512` |  | exactly its findings |
| `app2e2020-idx-missing` |  | exactly its findings |
| `app2e2020-idx-lead` |  | exactly its findings |
| `app2e2020-idx-footer` |  | exactly its findings |
| `app2e2020-rip-missing` |  | exactly its findings |
| `app2e2020-header-open` |  | exactly its findings |
| `app2e2020-rate-mismatch` |  | exactly its findings |
| `app2e2020-index-rate-mismatch` |  | exactly its findings |
| `app2e2020-mcatitle-missing` |  | exactly its findings |



**One fault, one rule.** 887 rule cases each start from the
`app2e2020-base` preset and change exactly one thing. Each must raise exactly its
rule, with its severity, and nothing else. 790 of the 1390
checks have such a sample package (867 of the 2845 rule codes,
counting each edition of a check separately). More are added with every
release: first the checks on CPL, Packing List and Asset Map XML, then the
MXF header metadata items, then the package kinds the builder cannot make yet.
The Rules section of each standard's page links the package, for example
[`mutations/imsc1-1-0/document-not-well-formed`](https://github.com/jpwesselink/imferno/blob/main/corpus/recipes/mutations/imsc1-1-0/document-not-well-formed.toml).

| Standard | Rules (per edition) | With a test package |
| --- | --- | --- |
| [SMPTE ST 377-1 — MXF File Format](/imferno/pr-338/reference/requirements/st377-1#rules) | 269 | 85 |
| [SMPTE ST 377-4 — MXF Multichannel Audio Labeling](/imferno/pr-338/reference/requirements/st377-4#rules) | 24 | 16 |
| [SMPTE ST 382 — AES3 and Broadcast Wave Audio in MXF](/imferno/pr-338/reference/requirements/st382#rules) | 8 | 3 |
| [SMPTE ST 429-5 — Timed Text Track File](/imferno/pr-338/reference/requirements/st429-5#rules) | 19 | 1 |
| [SMPTE ST 429-6 — MXF Track File Essence Encryption](/imferno/pr-338/reference/requirements/st429-6#rules) | 19 | 18 |
| [SMPTE ST 429-8 — Packing List](/imferno/pr-338/reference/requirements/st429-8#rules) | 34 | 18 |
| [SMPTE ST 429-9 — Asset Mapping and File Segmentation](/imferno/pr-338/reference/requirements/st429-9#rules) | 49 | 18 |
| [SMPTE ST 430-2 — Digital Certificate](/imferno/pr-338/reference/requirements/st430-2#rules) | 36 | 18 |
| [SMPTE ST 436-1 — VI Lines and Ancillary Data in MXF](/imferno/pr-338/reference/requirements/st436-1#rules) | 3 | 3 |
| [SMPTE ST 2052-1 — Timed Text Format (SMPTE-TT)](/imferno/pr-338/reference/requirements/st2052-1#rules) | 16 | 16 |
| [SMPTE ST 2065-5 — ACES in the MXF Generic Container](/imferno/pr-338/reference/requirements/st2065-5#rules) | 2 | 2 |
| [SMPTE ST 2067-2 — Core Constraints](/imferno/pr-338/reference/requirements/st2067-2#rules) | 467 | 132 |
| [SMPTE ST 2067-3 — Composition Playlist](/imferno/pr-338/reference/requirements/st2067-3#rules) | 402 | 42 |
| [SMPTE ST 2067-5 — Essence Component](/imferno/pr-338/reference/requirements/st2067-5#rules) | 94 | 50 |
| [SMPTE ST 2067-9 — Sidecar Composition Map](/imferno/pr-338/reference/requirements/st2067-9#rules) | 34 | 11 |
| [SMPTE ST 2067-20 — Application #2](/imferno/pr-338/reference/requirements/st2067-20#rules) | 127 | 63 |
| [SMPTE ST 2067-21 — Application #2E](/imferno/pr-338/reference/requirements/st2067-21#rules) | 325 | 91 |
| [SMPTE ST 2067-50 — Application #5 ACES](/imferno/pr-338/reference/requirements/st2067-50#rules) | 31 | 27 |
| [SMPTE ST 2067-201 — IAB Level 0 Plug-in](/imferno/pr-338/reference/requirements/st2067-201#rules) | 166 | 71 |
| [SMPTE ST 2067-202 — ISXD Plug-in](/imferno/pr-338/reference/requirements/st2067-202#rules) | 15 | 12 |
| [SMPTE ST 2067-203 — MGA S-ADM Audio Plug-in](/imferno/pr-338/reference/requirements/st2067-203#rules) | 45 | 37 |
| [SMPTE ST 2067-204 — Audio with ADM Metadata Plug-in](/imferno/pr-338/reference/requirements/st2067-204#rules) | 24 | 14 |
| [SMPTE ST 2067-100 — Output Profile List](/imferno/pr-338/reference/requirements/st2067-100#rules) | 34 | 8 |
| [SMPTE ST 2067-101 — OPL Common Image Definitions and Macros](/imferno/pr-338/reference/requirements/st2067-101#rules) | 110 | 6 |
| [SMPTE ST 2067-102 — Common Image Pixel Color Schemes](/imferno/pr-338/reference/requirements/st2067-102#rules) | 247 | 2 |
| [SMPTE ST 2067-103 — OPL Common Audio Definition and Macros](/imferno/pr-338/reference/requirements/st2067-103#rules) | 40 | 3 |
| [W3C IMSC1 — TTML Profiles for Internet Media Subtitles and Captions](/imferno/pr-338/reference/requirements/w3c-imsc1#rules) | 100 | 100 |



## Hostile packages

60 packages are built to hurt a validator: lengths that point past the
end of a file, partition chains that loop, very large or deeply nested XML,
entity expansion, paths that climb out of the package, empty and very large
files. Each is validated in a separate process with a limit on CPU time and
memory. It must finish within the limits without crashing, and report an
error or say that it could not validate everything: never a clean pass.
2 of them are valid packages that are hostile only by their
size; those must pass cleanly.

47 run with every `cargo test`. 7 heavy ones run
every night in a release build. 6 cases that still fail are
listed in the test with the reason; they run every night as a report until
they are fixed.

| Case | What is hostile | Runs |
| --- | --- | --- |
| `mxf-length-beyond-eof` |  |  |
| `mxf-length-max-header` |  |  |
| `mxf-length-max-essence` |  |  |
| `mxf-length-max-index` |  |  |
| `mxf-truncated-in-header` |  |  |
| `mxf-truncated-in-essence` |  |  |
| `mxf-truncated-in-key` |  |  |
| `mxf-partition-self-loop` |  |  |
| `mxf-partition-cycle` |  |  |
| `mxf-footer-beyond-eof` |  |  |
| `mxf-byte-counts-huge` |  |  |
| `mxf-rip-to-nowhere` |  |  |
| `mxf-rip-length-lies` |  |  |
| `mxf-duplicate-sets` |  |  |
| `mxf-remove-sets` |  |  |
| `mxf-wrong-keys` |  |  |
| `mxf-zero-length-values` |  |  |
| `mxf-ber-long` |  |  |
| `mxf-local-set-lies` |  |  |
| `mxf-zero-bytes` |  |  |
| `mxf-not-mxf` |  |  |
| `cpl-32k-duplicate-resources` |  |  |
| `cpl-10k-segments` |  |  |
| `cpl-100k-segments` |  |  |
| `cpl-deep-10k` |  |  |
| `cpl-deep-1m` |  |  |
| `assetmap-deep-10k` |  |  |
| `cpl-huge-text` |  |  |
| `cpl-huge-text-128m` |  |  |
| `cpl-many-attributes` |  |  |
| `path-dotdot` |  |  |
| `path-dotdot-deep` |  |  |
| `path-absolute` |  |  |
| `path-nul` |  |  |
| `path-long` |  |  |
| `path-many-segments` |  |  |
| `duplicate-ids` |  |  |
| `pkl-lists-itself` |  |  |
| `asset-loops` |  |  |
| `billion-laughs-cpl` |  |  |
| `billion-laughs-assetmap` |  |  |
| `external-entity` |  |  |
| `zero-byte-asset` |  |  |
| `declared-4gib` |  |  |
| `sparse-4gib` |  |  |
| `descriptor-20k-sub-descriptors` |  |  |
| `volumes-index-conflict` |  |  |
| `volumes-index-contested` |  |  |
| `volumes-5k-chunks` |  |  |
| `volumes-100k-chunks` |  |  |
| `volumes-index-outside` |  |  |
| `volumes-index-missing` |  |  |
| `volumes-assetmap-differs` |  |  |
| `volumes-chunk-volume-outside` |  |  |
| `volumes-chunk-offset-huge` |  |  |
| `volumes-chunks-overlap` |  |  |
| `volumes-chunk-length-beyond` |  |  |
| `volumes-count-huge` |  |  |
| `volumes-count-zero` |  |  |
| `volumes-many-folders` |  |  |



## Fuzzing

There are 4 fuzz targets in `fuzz/`: `parse_xml`, `validate_package`, `mxf_header`, `signature`. Every night,
3 of them (`parse_xml`, `validate_package`, `mxf_header`) run against a corpus that grows from
run to run, seeded with packages, Track Files and XML documents from the
builder. A pull request that changes the validator replays the committed
seeds of those targets once. An input that made a target crash is kept as a
seed once the crash is fixed, so every such pull request checks it again.

## Editions and interpretations

Rules are edition-exact. Each rule lists, per edition of its standard, the
clause it comes from, or that the edition does not contain it. A finding's
code names the edition that was applied, for example
`ST2067-3:2016:7.2/SegmentDuration`. There are 2845 rule codes, one per
rule and edition; 1951 of them have been checked against that edition's
text (marked `✓` in the Rules sections).

Where a standard is unclear, or two clauses contradict each other, the rule
records an interpretation: what imferno does and why. It is shown as
"Interpretation" under the rule in the Rules section of the standard's page,
for example [ST 2067-2](/imferno/pr-338/reference/requirements/st2067-2.md#rules).
1400 rule codes carry one. 0 clauses known or suspected to be
wrong are marked `†` until they are corrected.

## Reproduce

Any case name from the list, such as `mutations/imsc1-1-0/document-not-well-formed`, builds one package.

```sh
cargo xtask build-case --list                  # every case name
cargo xtask build-case <case-name> --validate  # build one package into test-data/generated/ and validate it
cargo xtask build-case --all --validate        # empty test-data/generated/, build every case and validate it
cargo test                                     # every test, with the light hostile packages
cargo test --release -p corpus-tests --test robustness -- --ignored hostile_cases_heavy
cargo xtask generate-docs                      # regenerate the numbers of this page and the reference pages
```
