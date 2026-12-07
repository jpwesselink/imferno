# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `validateDocument(xml, options?)` validates one document on its own, its type told from its root element; `validateAssetMap`, `validatePkl`, `validateCpl`, `validateVolIndex`, `validateOpl` and `validateScm` take one type (a document whose root element is another is validated as that type, with an `IMFERNO:Package/DocumentTypeMismatch` error). The result is a `ValidationResult` whose package holds just that document, with `document` naming it, and an `IMFERNO:Package/PackageChecksNotRun` notice (`isFullyValidated` is false). The same functions are in @imferno/node, which also takes `{ path }`.

### Changed

- [**breaking**] @imferno/wasm: `validate(files, options)` is now `validatePackage(xml, null, options)`, and `validatePackageFiles(xml, files, options)` is `validatePackage(xml, files, options)`. No aliases.
- [**breaking**] @imferno/node: `validate`, `validatePath` and `validateUri` are now one `validatePackage(input, options?)`, where `input` is the XML files (`Record<string, string>`), `{ path }` or `{ uri }`; `validatePathAsync` and `validateUriAsync` are `validatePackageAsync`. No aliases.
- [**breaking**] `formatReport` takes a `ValidationResult` only.

### Removed

- [**breaking**] `buildReport` (@imferno/wasm) and `buildReport`, `buildReportFromPath`, `buildReportFromUri` and their `…Async` variants (@imferno/node), and the `ImfReport` type, deprecated since 2.3.0. Use `validatePackage`.

- [**breaking**] (v4) @imferno/wasm and @imferno/node return camelCase field names throughout: `isCompliant`, `isPlayable`, `isFullyValidated`, `ruleWarnings`, `additionalInstances`, an issue's `location` (`cplId`, `cplFilename`, `cplTitle`, `sequenceId`, `resourceId`) and `context` (`assetUuid`, `suppressedBy`), and the parsed package (`contentTitle`, `segmentList`, essence descriptor fields such as `activeWidth`). @imferno/node now also uses the camelCase CPL names @imferno/wasm had (`essenceDescriptorList.essenceDescriptors`, `segmentList.segments`). Map keys, rule codes and enum values are unchanged. `formatReport` and `toSarif` take the result as returned. The CLI's `--format json` keeps the Rust field names. No aliases for the old names. The context key `st2067_2_edition` (on signature profile findings) is now `core_constraints_edition` everywhere, `coreConstraintsEdition` in JS.

## [3.0.1](https://github.com/jpwesselink/imferno/compare/imferno-wasm-v3.0.0...imferno-wasm-v3.0.1) - 2026-06-19

### Added

- *(napi)* listRules() exposes the full validation rule catalogue
- *(napi)* [**breaking**] explicit S3 credentials option for validateUri
- add validate() as primary API — returns { package, validation }
- expose full Imferno struct through WASM and NAPI
- [**breaking**] document v2 API entry points ([#13](https://github.com/jpwesselink/imferno/pull/13))
- unified buildReport API, timeline sequences, and docs playground overhaul
- typed validation code constants for Rust and TypeScript
- [**breaking**] v1.0.0 — unified validate() API, remove SourceAsset/delivery
- migrate npm packages to @imferno scope
- initial release of imferno-core, imferno, and imferno-wasm

### Fixed

- *(core)* gate uppsala element_path access behind `uppsala-patched` feature
- *(ci)* rustfmt, wasm temp_dir panic, CLI test fixture override
- *(napi)* platform packages now ship their .node binary ([#43](https://github.com/jpwesselink/imferno/pull/43))
- *(napi)* align imferno-napi Cargo.toml version with workspace (2.1.1) ([#41](https://github.com/jpwesselink/imferno/pull/41))
- type safety, deduplication and encapsulation fixes
- update WASM tests and wrapper for buildReport API ([#9](https://github.com/jpwesselink/imferno/pull/9))
- update docs to use imferno_wasm module and fix property name casing
- adjust ASSETMAP null check in test to handle undefined
- serialize validate() result as plain JS objects, not Maps
- resolve all clippy warnings across workspace
- update imferno-wasm README with correct API and usage
- ship prebuilt wasm binary in npm package
- update wasm package name and imports to imferno
- remove stale st2067-3 reference from wasm build script
- add version to imferno-core path dependencies

### Other

- *(wasm)* sample corpus smoke validation under wasm bundle
- *(release)* bump imferno-core, imferno-napi, imferno, imferno-wasm to 3.0.0
- expose aggregateRepeats option
- migrate ST 2067-2 XSD-line-range codes to structural ids
- re-tag ISXD, disambiguate §6.2.1 presence-vs-validity codes
- release v2.4.1
- release v2.4.0
- deprecate ImfReport, build_report(), and format_report()
- release v2.1.0
- rebuild WASM with CplSequence.language field
- update all documentation for v2 API
- release
- bump version references to 1.1.0
- bump all crates to v1.1.0
- release
- update documentation and fix consistency issues
- release
- *(imferno-wasm)* release v0.1.3
- update README and docs for @imferno npm ecosystem
- bump imferno-wasm to 0.1.3 for @imferno/wasm publish
- release
- release ([#2](https://github.com/jpwesselink/imferno/pull/2))
- add vitest suite for imferno-wasm and wire into CI
- bump imferno-wasm to 0.1.2
- bump imferno-wasm to 0.1.1
- release v0.1.0

## [2.4.1](https://github.com/jpwesselink/imferno/compare/imferno-wasm-v2.4.0...imferno-wasm-v2.4.1) - 2026-05-18

### Added

- *(napi)* listRules() exposes the full validation rule catalogue
- *(napi)* [**breaking**] explicit S3 credentials option for validateUri
- add validate() as primary API — returns { package, validation }
- expose full Imferno struct through WASM and NAPI
- [**breaking**] document v2 API entry points ([#13](https://github.com/jpwesselink/imferno/pull/13))
- unified buildReport API, timeline sequences, and docs playground overhaul
- typed validation code constants for Rust and TypeScript
- [**breaking**] v1.0.0 — unified validate() API, remove SourceAsset/delivery
- migrate npm packages to @imferno scope
- initial release of imferno-core, imferno, and imferno-wasm

### Fixed

- *(napi)* platform packages now ship their .node binary ([#43](https://github.com/jpwesselink/imferno/pull/43))
- *(napi)* align imferno-napi Cargo.toml version with workspace (2.1.1) ([#41](https://github.com/jpwesselink/imferno/pull/41))
- type safety, deduplication and encapsulation fixes
- update WASM tests and wrapper for buildReport API ([#9](https://github.com/jpwesselink/imferno/pull/9))
- update docs to use imferno_wasm module and fix property name casing
- adjust ASSETMAP null check in test to handle undefined
- serialize validate() result as plain JS objects, not Maps
- resolve all clippy warnings across workspace
- update imferno-wasm README with correct API and usage
- ship prebuilt wasm binary in npm package
- update wasm package name and imports to imferno
- remove stale st2067-3 reference from wasm build script
- add version to imferno-core path dependencies

### Other

- release v2.4.0
- deprecate ImfReport, build_report(), and format_report()
- release v2.1.0
- rebuild WASM with CplSequence.language field
- update all documentation for v2 API
- release
- bump version references to 1.1.0
- bump all crates to v1.1.0
- release
- update documentation and fix consistency issues
- release
- *(imferno-wasm)* release v0.1.3
- update README and docs for @imferno npm ecosystem
- bump imferno-wasm to 0.1.3 for @imferno/wasm publish
- release
- release ([#2](https://github.com/jpwesselink/imferno/pull/2))
- add vitest suite for imferno-wasm and wire into CI
- bump imferno-wasm to 0.1.2
- bump imferno-wasm to 0.1.1
- release v0.1.0

## [2.4.0](https://github.com/jpwesselink/imferno/compare/imferno-wasm-v2.1.2...imferno-wasm-v2.4.0) - 2026-05-11

### Added

- *(napi)* listRules() exposes the full validation rule catalogue
- *(napi)* [**breaking**] explicit S3 credentials option for validateUri
- add validate() as primary API — returns { package, validation }
- expose full Imferno struct through WASM and NAPI
- [**breaking**] document v2 API entry points ([#13](https://github.com/jpwesselink/imferno/pull/13))
- unified buildReport API, timeline sequences, and docs playground overhaul
- typed validation code constants for Rust and TypeScript
- [**breaking**] v1.0.0 — unified validate() API, remove SourceAsset/delivery
- migrate npm packages to @imferno scope
- initial release of imferno-core, imferno, and imferno-wasm

### Fixed

- *(napi)* platform packages now ship their .node binary ([#43](https://github.com/jpwesselink/imferno/pull/43))
- *(napi)* align imferno-napi Cargo.toml version with workspace (2.1.1) ([#41](https://github.com/jpwesselink/imferno/pull/41))
- type safety, deduplication and encapsulation fixes
- update WASM tests and wrapper for buildReport API ([#9](https://github.com/jpwesselink/imferno/pull/9))
- update docs to use imferno_wasm module and fix property name casing
- adjust ASSETMAP null check in test to handle undefined
- serialize validate() result as plain JS objects, not Maps
- resolve all clippy warnings across workspace
- update imferno-wasm README with correct API and usage
- ship prebuilt wasm binary in npm package
- update wasm package name and imports to imferno
- remove stale st2067-3 reference from wasm build script
- add version to imferno-core path dependencies

### Other

- deprecate ImfReport, build_report(), and format_report()
- release v2.1.0
- rebuild WASM with CplSequence.language field
- update all documentation for v2 API
- release
- bump version references to 1.1.0
- bump all crates to v1.1.0
- release
- update documentation and fix consistency issues
- release
- *(imferno-wasm)* release v0.1.3
- update README and docs for @imferno npm ecosystem
- bump imferno-wasm to 0.1.3 for @imferno/wasm publish
- release
- release ([#2](https://github.com/jpwesselink/imferno/pull/2))
- add vitest suite for imferno-wasm and wire into CI
- bump imferno-wasm to 0.1.2
- bump imferno-wasm to 0.1.1
- release v0.1.0

## [2.1.0](https://github.com/jpwesselink/imferno/compare/imferno-wasm-v2.0.0...imferno-wasm-v2.1.0) - 2026-04-29

### Added

- add validate() as primary API — returns { package, validation }
- expose full Imferno struct through WASM and NAPI
- [**breaking**] document v2 API entry points ([#13](https://github.com/jpwesselink/imferno/pull/13))
- unified buildReport API, timeline sequences, and docs playground overhaul
- typed validation code constants for Rust and TypeScript
- [**breaking**] v1.0.0 — unified validate() API, remove SourceAsset/delivery
- migrate npm packages to @imferno scope
- initial release of imferno-core, imferno, and imferno-wasm

### Fixed

- type safety, deduplication and encapsulation fixes
- update WASM tests and wrapper for buildReport API ([#9](https://github.com/jpwesselink/imferno/pull/9))
- update docs to use imferno_wasm module and fix property name casing
- adjust ASSETMAP null check in test to handle undefined
- serialize validate() result as plain JS objects, not Maps
- resolve all clippy warnings across workspace
- update imferno-wasm README with correct API and usage
- ship prebuilt wasm binary in npm package
- update wasm package name and imports to imferno
- remove stale st2067-3 reference from wasm build script
- add version to imferno-core path dependencies

### Other

- rebuild WASM with CplSequence.language field
- update all documentation for v2 API
- release
- bump version references to 1.1.0
- bump all crates to v1.1.0
- release
- update documentation and fix consistency issues
- release
- *(imferno-wasm)* release v0.1.3
- update README and docs for @imferno npm ecosystem
- bump imferno-wasm to 0.1.3 for @imferno/wasm publish
- release
- release ([#2](https://github.com/jpwesselink/imferno/pull/2))
- add vitest suite for imferno-wasm and wire into CI
- bump imferno-wasm to 0.1.2
- bump imferno-wasm to 0.1.1
- release v0.1.0

## [2.0.0](https://github.com/jpwesselink/imferno/compare/imferno-wasm-v1.1.0...imferno-wasm-v2.0.0) - 2026-03-04

### Added

- [**breaking**] document v2 API entry points ([#13](https://github.com/jpwesselink/imferno/pull/13))
- unified buildReport API, timeline sequences, and docs playground overhaul
- typed validation code constants for Rust and TypeScript
- [**breaking**] v1.0.0 — unified validate() API, remove SourceAsset/delivery
- migrate npm packages to @imferno scope
- initial release of imferno-core, imferno, and imferno-wasm

### Fixed

- update WASM tests and wrapper for buildReport API ([#9](https://github.com/jpwesselink/imferno/pull/9))
- update docs to use imferno_wasm module and fix property name casing
- adjust ASSETMAP null check in test to handle undefined
- serialize validate() result as plain JS objects, not Maps
- resolve all clippy warnings across workspace
- update imferno-wasm README with correct API and usage
- ship prebuilt wasm binary in npm package
- update wasm package name and imports to imferno
- remove stale st2067-3 reference from wasm build script
- add version to imferno-core path dependencies

### Other

- bump version references to 1.1.0
- bump all crates to v1.1.0
- release
- update documentation and fix consistency issues
- release
- *(imferno-wasm)* release v0.1.3
- update README and docs for @imferno npm ecosystem
- bump imferno-wasm to 0.1.3 for @imferno/wasm publish
- release
- release ([#2](https://github.com/jpwesselink/imferno/pull/2))
- add vitest suite for imferno-wasm and wire into CI
- bump imferno-wasm to 0.1.2
- bump imferno-wasm to 0.1.1
- release v0.1.0

## [1.0.0] - 2026-02-28

### Added

- unified `validate(files, options?)` API replacing individual validator functions
- spec version selection via `coreSpec` and `app2eSpec` options
- ESLint-style rules config for severity overrides

### Removed

- `extractSourceAsset`, `compareDelivery` — removed in favor of unified validate API
- `validateCpl`, `validateCplWithSpecSelection` — replaced by `validate()`

## [0.1.3](https://github.com/jpwesselink/imferno/releases/tag/imferno-wasm-v0.1.3) - 2026-02-27

### Added

- migrate npm packages to @imferno scope
- initial release of imferno-core, imferno, and imferno-wasm

### Fixed

- update imferno-wasm README with correct API and usage
- ship prebuilt wasm binary in npm package
- update wasm package name and imports to imferno
- remove stale st2067-3 reference from wasm build script
- add version to imferno-core path dependencies

### Other

- update README and docs for @imferno npm ecosystem
- bump imferno-wasm to 0.1.3 for @imferno/wasm publish
- release
- release ([#2](https://github.com/jpwesselink/imferno/pull/2))
- add vitest suite for imferno-wasm and wire into CI
- bump imferno-wasm to 0.1.2
- bump imferno-wasm to 0.1.1
- release v0.1.0

## [0.1.2](https://github.com/jpwesselink/imferno/releases/tag/imferno-wasm-v0.1.2) - 2026-02-27

### Added

- initial release of imferno-core, imferno, and imferno-wasm

### Fixed

- update imferno-wasm README with correct API and usage
- ship prebuilt wasm binary in npm package
- update wasm package name and imports to imferno
- remove stale st2067-3 reference from wasm build script
- add version to imferno-core path dependencies

### Other

- add vitest suite for imferno-wasm and wire into CI
- bump imferno-wasm to 0.1.2
- bump imferno-wasm to 0.1.1
- release v0.1.0

## [0.1.0](https://github.com/jpwesselink/imferno/releases/tag/imferno-wasm-v0.1.0) - 2026-02-27

### Added

- initial release of imferno-core, imferno, and imferno-wasm
