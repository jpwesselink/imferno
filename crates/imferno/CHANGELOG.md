# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [4.0.0](https://github.com/jpwesselink/imferno/compare/imferno-v3.0.1...imferno-v4.0.0) - 2026-12-19

### Added

- *(validation)* one pin for everything — --core-spec pins the editions it cites
- *(validation)* [**breaking**] ST 2067-3:2020 as its own edition, chosen and announced per CPL
- SARIF 2.1.0 output (core, CLI --format sarif, NAPI/WASM toSarif)
- *(core)* [**breaking**] report every finding from the rule tables, per edition
- *(validation)* validate each ST 2067-21 edition against its own text

### Fixed

- *(validation)* edition pins narrow each other, app pins keep plug-ins, per-track-file editions (review theme 11) ([#124](https://github.com/jpwesselink/imferno/pull/124))
- *(validation)* edit rates and Track File identity (review theme 9)
- *(cpl)* CplUnparseable clears is_fully_validated; hostile ExtensionProperties tests
- review follow-ups for CLI settings (load hint, null options, EPIPE)
- *(cli)* exit 2 only for invalid invocation; consistent load-failure output
- [**breaking**] CLI settings, exit codes and API options do what they say (review theme 3)
- *(validation)* [**breaking**] resolve the IAB plug-in edition like every other edition
- *(catalogue)* ContentKindUnknown is an Error in every edition
- package edition, 2013 delivery rules, verified rows, rule warnings, SARIF paths
- *(validation)* audit P2 batch — 9 spec-conformance findings across audio MCA, IAB, ISXD

### Other

- Check OPL macros against the schemas of ST 2067-101, 102 and 103
- Vendor the official SMPTE schema elements and validate plug-in sequences
- Check a 1.0 conformance claim as IMSC 1.0, resolve region styles after the head
- Accept a region extent from a style under IMSC 1.1, check lone 1.0 designators as 1.1
- Ship the third-party notices with the CLI crate too
- Ship licence notices for the third-party files imferno compiles in
- Validate a TTML timed text document on its own
- Check audio labels, Wave audio, JPEG 2000 Track Files and encryption labels
- Validate one document on its own, and one validate API across CLI, Rust and JS
- Give every test package a README.md listed in its Packing List
- Address review: say why the files were not read, prove each notice alone
- Report a validation without the MXF files as not fully validated
- Rename keys for JS only at the boundary; keep the CLI's JSON fixed
- named rule profiles in the CLI rules config format
- Neutral interpretation notes; drop external issue links
- ST 2067-2 §6.8: compare SubDescriptors both ways, UL values without panicking
- ST 2067-5: report a missing Generation UID as a Warning
- Refuse partition and primer packs that claim more items than they hold
- Report Packing Lists that disagree on an asset, resolve dependency track files through their Packing List
- Validate supplemental packages together with their original package
- Correct the public docs and generate one standards table
- Check growth, not wall-clock time, in hostile-input tests ([#131](https://github.com/jpwesselink/imferno/pull/131))
- Validate Application #2 (ST 2067-20) and apply it under App #2E 2014/2016 ([#128](https://github.com/jpwesselink/imferno/pull/128))
- Merge branch 'main' into fix/review-editrate-identity
- Address PR #115 second review: SequenceType by namespace, parse failures not validated, recovered references only suppress
- Address PR #115 review: unreadable Extension Sequences, suppressed notices, --require-full-validation
- Merge branch 'main' into fix/review-cli-settings
- Read MCA labels per sub-descriptor set (review theme 1)
- *(validation)* one function per edition choice, taking Option<CorePin>
- *(deps)* uppsala 0.12, inline dcml types into primary schemas

### Added

- `imferno validate <file>` validates one XML document on its own (Asset Map, Packing List, CPL, Volume Index, Output Profile List or Sidecar Composition Map), its type told from its root element. `--as package|assetmap|pkl|cpl|volindex|opl|scm` names what the path is. The report carries `IMFERNO:Package/PackageChecksNotRun` and is not fully validated, so `--require-full-validation` exits 4. With `--as`, a file is validated as that type also when its root element is another (an `IMFERNO:Package/DocumentTypeMismatch` error says what it is). Without `--as` a file of no known type, and a file that is not UTF-8 XML, `--as <document>` on a directory, `--as package` on a file, a URI that names a file and `--with` with a document exit 2. A directory is validated as a package, as before.

## [2.4.0](https://github.com/jpwesselink/imferno/compare/imferno-v2.3.0...imferno-v2.4.0) - 2026-05-11

### Added

- hash verification on by default, per-file output, CPL location enrichment

### Other

- fix outdated CLI flags, API tables, and import paths
- Merge pull request #46 from jpwesselink/feat/cli-hash-default-and-cpl-location
- rustfmt

## [2.1.0](https://github.com/jpwesselink/imferno/compare/imferno-v2.0.0...imferno-v2.1.0) - 2026-04-29

### Added

- *(storage)* introduce Storage trait and unified read() entry point ([#35](https://github.com/jpwesselink/imferno/pull/35))
- add --rule CLI flag for inline severity overrides
- glow animates right-to-left (toward the leading edge)
- switch to subtle glow_effect for progress bars
- cycle_effect for smooth sliding gradient, 3x speed, 80ms ticker
- chromakopia glow animation on progress bars, plain label
- neon glow animation on [hashing] label via chromakopia glow_effect
- animated fire gradient glow on hashing progress bars
- sort smallest files first, add --hash-concurrency flag
- fixed-width filename column with per-file progress bar alongside
- multi-line per-file progress display for parallel hash verification
- live fire gradient progress bar during parallel hash verification
- parallel file hashing with tokio (8 concurrent files)
- streaming hash with per-MB progress — no more frozen progress bar
- fire gradient animation on hash verification progress bar 🔥
- progress indicator with chromakopia gradient for hash verification
- format_validation_result with text, markdown, and CSV output
- rename --xml-only to --skip-disk-checks
- remove export and report commands from CLI
- CLI validate uses validate() API, deprecate export/report

### Fixed

- review fixes ([#32](https://github.com/jpwesselink/imferno/pull/32))
- same text color for queued and hashing files
- use fixed-width status labels [matched] [hashing] [queued] [mismatch]
- remove redundant size after progress bar
- middle-truncate filenames, bar on right, no bar when done
- use ANSI clear-line escape to properly wipe progress bar
- plain 'hashing' label, no flame emoji or gradient
- widen progress line clear to 120 chars
- smooth fire gradient on progress bar — no more color blocks
- remove bin field from platform packages to fix npx resolution

### Other

- split top nav into Guide + Reference ([#37](https://github.com/jpwesselink/imferno/pull/37))
- rustfmt

## [2.0.0](https://github.com/jpwesselink/imferno/compare/imferno-v1.1.0...imferno-v2.0.0) - 2026-03-04

### Added

- [**breaking**] update CLI doc comments for v2 API ([#14](https://github.com/jpwesselink/imferno/pull/14))
- unified buildReport API, timeline sequences, and docs playground overhaul

### Fixed

- update WASM tests and wrapper for buildReport API ([#9](https://github.com/jpwesselink/imferno/pull/9))

## [1.0.1](https://github.com/jpwesselink/imferno/compare/imferno-v1.0.0...imferno-v1.0.1) - 2026-03-02

### Fixed

- update CLI help test to match renamed about text and export subcommand

### Other

- update documentation and fix consistency issues

## [1.0.0] - 2026-02-28

### Added

- `--rules-config` flag for ESLint-style severity overrides
- `--xml-only` flag for skipping disk checks
- `--exit-zero` flag for CI pipelines

### Changed

- stable release matching imferno-core v1.0.0

## [0.1.5](https://github.com/jpwesselink/imferno/compare/imferno-v0.1.4...imferno-v0.1.5) - 2026-02-27

### Fixed

- resolve all clippy warnings across workspace

## [0.1.4](https://github.com/jpwesselink/imferno/compare/imferno-v0.1.3...imferno-v0.1.4) - 2026-02-27

### Other

- update README and docs for @imferno npm ecosystem

## [0.1.3](https://github.com/jpwesselink/imferno/compare/imferno-v0.1.2...imferno-v0.1.3) - 2026-02-27

### Added

- migrate npm packages to @imferno scope
- rename `report` subcommand to `export`

### Other

- add READMEs to platform binary packages pointing to imferno

## [0.1.2](https://github.com/jpwesselink/imferno/compare/imferno-v0.1.1...imferno-v0.1.2) - 2026-02-27

### Fixed

- move npm binary scaffolds into crates/imferno/

## [0.1.1](https://github.com/jpwesselink/imferno/compare/imferno-v0.1.0...imferno-v0.1.1) - 2026-02-27

### Fixed

- add readme to crates, fix npm publish trigger

## [0.1.0](https://github.com/jpwesselink/imferno/releases/tag/imferno-v0.1.0) - 2026-02-27

### Added

- initial release of imferno-core, imferno, and imferno-wasm
