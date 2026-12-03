> For AI agents: the complete documentation index is available at /imferno/pr-189/llms.txt, the full documentation bundle is available at /imferno/pr-189/llms-full.txt.

# How imferno is tested

imferno is tested in layers: every requirement of a standard is traced to the
rules that check it and to the tests that show those rules fire; small
packages are generated with one known fault each; hostile packages try to
make the validator crash or hang; and fuzzing feeds it random input every
night.

Every number on this page is computed from the repository by
`cargo xtask generate-docs`. CI regenerates the page and fails when it
differs from the committed copy, so the numbers cannot go stale.

## Requirements

Every requirement of every edition of a standard with a requirement list is
one row in a traceability matrix: standard, edition, clause, requirement, the
rules that check it, and the tests of those rules.

- 2177 requirement rows, for 26 editions of 14 standards.
- 955 requirements are checked by rules. For 828 of them, each of
  their rules has a test that asserts the rule fires. A test that only shows a
  rule stays silent does not count.
- 629 of the 679 rules have such a test. The rest are listed in
  `xtask/known-untested.txt`, which may only shrink.

The counts are per edition: a test that names a rule in another edition does
not count for this one. The standards' pages give the numbers per edition;
[How to verify](/imferno/pr-189/reference/standards.md#how-to-verify) explains what is counted.
The matrix itself: <a href="../traceability.json">traceability.json</a> and
<a href="../traceability.csv">traceability.csv</a>.

## XML schemas

The XML documents of a package are checked against the XML schema of their
standard and edition, where imferno has it. Schema findings have their own `XSD` codes, listed under
[imferno checks](/imferno/pr-189/reference/requirements/imferno-checks.md). imferno carries
22 schema files in `crates/imferno-core/specs`; a weekly job
compares them with the published copies.

The schemas checked, by the name their findings give: `AM-2014`, `CPL-2013`, `CPL-2016`, `CPL-2020`, `DCI-PKL-2007`, `OPL-2014`, `PKL-2016`, `SCM-2018`.

## Test packages

The builder (`crates/imferno-builder`) writes small, complete IMF packages:
Asset Map, Packing List, CPL and MXF Track Files. Each package comes from a
recipe, a short TOML file. The same recipe gives the same bytes every time,
and the recipe's hash is part of its case ID (`app2e2020-base-8b3dd26c`), so any case can be
rebuilt from its ID alone. The 175 recipes are committed under
`corpus/recipes/`; a test checks that they match what the builder writes.

**Presets.** 11 presets, one or more per application edition,
must validate without errors. 9 variants of them each change one
thing and must give exactly the findings expected.

| Preset                          | Package                                           | Expected             |
| ------------------------------- | ------------------------------------------------- | -------------------- |
| `app2v2013-base`                | App #2 2013: HD picture, stereo PCM, timed text   | no errors            |
| `app2v2016-base`                | App #2 2016: HD picture, stereo PCM, timed text   | no errors            |
| `app2e2014-base`                | App #2E 2014: HD picture, stereo PCM, timed text  | no errors            |
| `app2e2016-rgb-p25`             | App #2E 2016: RGB picture at 25 fps               | no errors            |
| `app2e2020-base`                | App #2E 2020: HD picture, stereo PCM, timed text  | no errors            |
| `app2e2020-uhd-b12-pcm51`       | App #2E 2020: UHD 12-bit picture, 5.1 PCM         | no errors            |
| `app2e2020-ycc-p5994`           | App #2E 2020: YCbCr picture at 59.94 fps          | no errors            |
| `app2e2023-base`                | App #2E 2023: HD picture, stereo PCM, timed text  | no errors            |
| `app2e2023-uhd-ht`              | App #2E 2023: UHD HTJ2K picture                   | no errors            |
| `app2e2026-base`                | App #2E 2026: HD picture, stereo PCM, timed text  | no errors            |
| `app2e2026-b12-ht-nott`         | App #2E 2026: 12-bit HTJ2K picture, no timed text | no errors            |
| `app2e2020-kag512`              | picture KAG size 512 instead of 1                 | exactly its findings |
| `app2e2020-idx-missing`         | picture without index table                       | exactly its findings |
| `app2e2020-idx-lead`            | picture index before the essence                  | exactly its findings |
| `app2e2020-idx-footer`          | picture index in the footer partition             | exactly its findings |
| `app2e2020-rip-missing`         | picture without Random Index Pack                 | exactly its findings |
| `app2e2020-header-open`         | picture header partition open and incomplete      | exactly its findings |
| `app2e2020-rate-mismatch`       | picture at 25 fps under a 24 fps CPL              | exactly its findings |
| `app2e2020-index-rate-mismatch` | picture index edit rate 25/1, track 24/1          | exactly its findings |
| `app2e2020-mcatitle-missing`    | audio soundfield group without MCA Title          | exactly its findings |

**One fault, one rule.** 154 rule cases each start from the
`app2e2020-base` preset and change exactly one thing. Each must raise exactly its
rule, with its severity, and nothing else. 154 of the 679
checks have such a sample package (154 of the 1436 rule codes,
counting each edition of a check separately). More are added with every
release: first the checks on CPL, Packing List and Asset Map XML, then the
MXF header metadata items, then the package kinds the builder cannot make yet.
The Rules section of each standard's page links the package, for example
[`frame-layout-interlaced-a1842920`](https://github.com/jpwesselink/imferno/blob/main/corpus/recipes/mutations/st2067-21-2020/frame-layout-interlaced-a1842920.toml).

| Standard                                                                                                        | Rules (per edition) | With a test package |
| --------------------------------------------------------------------------------------------------------------- | ------------------- | ------------------- |
| [SMPTE ST 377-1 — MXF File Format](/imferno/pr-189/reference/requirements/st377-1.md#rules)                     | 56                  | 18                  |
| [SMPTE ST 377-4 — MXF Multichannel Audio Labeling](/imferno/pr-189/reference/requirements/st377-4.md#rules)     | 12                  | 5                   |
| [SMPTE ST 429-8 — Packing List](/imferno/pr-189/reference/requirements/st429-8.md#rules)                        | 20                  | 2                   |
| [SMPTE ST 429-9 — Asset Mapping and File Segmentation](/imferno/pr-189/reference/requirements/st429-9.md#rules) | 24                  | 11                  |
| [SMPTE ST 2067-2 — Core Constraints](/imferno/pr-189/reference/requirements/st2067-2.md#rules)                  | 360                 | 41                  |
| [SMPTE ST 2067-3 — Composition Playlist](/imferno/pr-189/reference/requirements/st2067-3.md#rules)              | 144                 | 28                  |
| [SMPTE ST 2067-5 — Essence Component](/imferno/pr-189/reference/requirements/st2067-5.md#rules)                 | 90                  | 19                  |
| [SMPTE ST 2067-21 — Application #2E](/imferno/pr-189/reference/requirements/st2067-21.md#rules)                 | 241                 | 30                  |

## Hostile packages

45 packages are built to hurt a validator: lengths that point past the
end of a file, partition chains that loop, very large or deeply nested XML,
entity expansion, paths that climb out of the package, empty and very large
files. Each is validated in a separate process with a limit on CPU time and
memory. It must finish within the limits without crashing, and report an
error or say that it could not validate everything: never a clean pass.
2 of them are valid packages that are hostile only by their
size; those must pass cleanly.

34 run with every `cargo test`. 5 heavy ones run
every night in a release build. 6 cases that still fail are
listed in the test with the reason; they run every night as a report until
they are fixed.

| Case                          | What is hostile                                                                  | Runs               |
| ----------------------------- | -------------------------------------------------------------------------------- | ------------------ |
| `mxf-length-beyond-eof`       | a header set declares 4 times the file length                                    | every `cargo test` |
| `mxf-length-max-header`       | the Primer Pack declares 2^63-1 bytes                                            | every `cargo test` |
| `mxf-length-max-essence`      | an essence element declares 2^63-1 bytes                                         | every `cargo test` |
| `mxf-length-max-index`        | an index table segment declares 2^64-1 bytes                                     | every `cargo test` |
| `mxf-truncated-in-header`     | the file ends inside a header set                                                | every `cargo test` |
| `mxf-truncated-in-essence`    | the file ends inside an essence element                                          | every `cargo test` |
| `mxf-truncated-in-key`        | the file ends inside the Primer Pack key                                         | every `cargo test` |
| `mxf-partition-self-loop`     | the footer's PreviousPartition is itself                                         | every `cargo test` |
| `mxf-partition-cycle`         | body and footer name each other as previous; the header names the body as footer | every `cargo test` |
| `mxf-footer-beyond-eof`       | every FooterPartition points past the end                                        | every `cargo test` |
| `mxf-byte-counts-huge`        | HeaderByteCount and IndexByteCount 2^64-1                                        | nightly, known bug |
| `mxf-rip-to-nowhere`          | RIP offsets 2^64-1, 2^40 and 7                                                   | every `cargo test` |
| `mxf-rip-length-lies`         | the RIP's overall length is 2^32-1                                               | nightly, known bug |
| `mxf-duplicate-sets`          | every header metadata set twice                                                  | every `cargo test` |
| `mxf-remove-sets`             | every header set but the Preface removed                                         | every `cargo test` |
| `mxf-wrong-keys`              | the Primer Pack and the Preface under wrong keys                                 | every `cargo test` |
| `mxf-zero-length-values`      | Primer Pack, a set, an index segment and the footer pack empty                   | every `cargo test` |
| `mxf-ber-long`                | BER lengths of 9 and 127 length bytes                                            | nightly, known bug |
| `mxf-local-set-lies`          | local items of 65535 bytes, a Primer Pack of 2^32-1 entries                      | nightly, known bug |
| `mxf-zero-bytes`              | the picture Track File is empty                                                  | every `cargo test` |
| `mxf-not-mxf`                 | the picture Track File is 4 KiB of noise                                         | every `cargo test` |
| `cpl-32k-duplicate-resources` | one Resource repeated 32 000 times, every copy with the same Id                  | nightly            |
| `cpl-10k-segments`            | a CPL of 10 000 Segments (valid: must pass)                                      | nightly            |
| `cpl-100k-segments`           | a CPL of 100 000 Segments (valid: must pass)                                     | nightly, known bug |
| `cpl-deep-10k`                | elements nested 10 000 deep in the CPL                                           | every `cargo test` |
| `cpl-deep-1m`                 | elements nested 1 000 000 deep in the CPL                                        | nightly            |
| `assetmap-deep-10k`           | elements nested 10 000 deep in the Asset Map                                     | every `cargo test` |
| `cpl-huge-text`               | a 1 MiB ContentTitle text and attribute                                          | every `cargo test` |
| `cpl-huge-text-128m`          | a 128 MiB ContentTitle text and attribute                                        | nightly            |
| `cpl-many-attributes`         | 100 000 attributes on one element                                                | nightly, known bug |
| `path-dotdot`                 | an Asset Map path out of the package and back in                                 | every `cargo test` |
| `path-dotdot-deep`            | an Asset Map path 64 levels up to /etc/passwd                                    | every `cargo test` |
| `path-absolute`               | an absolute Asset Map path to the real file                                      | every `cargo test` |
| `path-nul`                    | Asset Map paths with a NUL byte and a NUL character reference                    | every `cargo test` |
| `path-long`                   | an Asset Map path of 100 000 characters                                          | every `cargo test` |
| `path-many-segments`          | an Asset Map path of 20 000 directories                                          | every `cargo test` |
| `duplicate-ids`               | two Asset Map and two Packing List assets of one Id                              | every `cargo test` |
| `pkl-lists-itself`            | the Packing List lists itself as an asset                                        | every `cargo test` |
| `asset-loops`                 | OPLs that play each other or themselves; a CPL that plays itself                 | every `cargo test` |
| `billion-laughs-cpl`          | an entity expansion bomb in the CPL                                              | every `cargo test` |
| `billion-laughs-assetmap`     | entity expansion bombs in the Asset Map and Packing List                         | every `cargo test` |
| `external-entity`             | an external entity to /etc/passwd in the CPL                                     | every `cargo test` |
| `zero-byte-asset`             | a 0-byte audio Track File                                                        | every `cargo test` |
| `declared-4gib`               | a few-KiB Track File declared as 4 GiB                                           | every `cargo test` |
| `sparse-4gib`                 | a 4 GiB sparse Track File                                                        | nightly            |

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
`ST2067-3:2016:7.2/SegmentDuration`. There are 1436 rule codes, one per
rule and edition; 1346 of them have been checked against that edition's
text (marked `✓` in the Rules sections).

Where a standard is unclear, or two clauses contradict each other, the rule
records an interpretation: what imferno does and why. It is shown as
"Interpretation" under the rule in the Rules section of the standard's page,
for example [ST 2067-2](/imferno/pr-189/reference/requirements/st2067-2.md#rules).
792 rule codes carry one. 0 clauses known or suspected to be
wrong are marked `†` until they are corrected.

## Reproduce

```sh
cargo xtask build-case --list                  # every case ID
cargo xtask build-case frame-layout-interlaced-a1842920 --validate # build one package into test-data/generated/ and validate it
cargo xtask build-case --all --validate        # every case
cargo test                                     # every test, with the light hostile packages
cargo test --release -p corpus-tests --test robustness -- --ignored hostile_cases_heavy
cargo xtask generate-docs                      # regenerate this page and the reference pages
```
