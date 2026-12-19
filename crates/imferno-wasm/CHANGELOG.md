# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [4.0.0](https://github.com/jpwesselink/imferno/compare/imferno-wasm-v3.0.1...imferno-wasm-v4.0.0) - 2026-12-19

### Added

- [**breaking**] camelCase field names in the Node and WASM packages
- *(report)* say when content was not validated (H8); tolerate vendor ExtensionSequence
- *(diagnostics)* IMFERNO:Package/EditionPinned announces every pinned edition
- *(validation)* one pin for everything — --core-spec pins the editions it cites
- *(diagnostics)* IMFERNO:Package/EditionConflict for namespace-vs-evidence contradictions
- *(validation)* [**breaking**] bounce CPLs that are not IMF Composition Playlists
- *(validation)* [**breaking**] ST 2067-3:2020 as its own edition, chosen and announced per CPL
- SARIF 2.1.0 output (core, CLI --format sarif, NAPI/WASM toSarif)
- *(package)* require the Asset Map file to be named ASSETMAP.xml
- *(package)* report a CPL whose Id differs from its AssetMap asset Id
- *(bindings)* formatReport accepts the ValidationResult from validate()
- *(validation)* report CPLs whose application profile was not validated
- *(assetmap)* check ST 429-9:2014 Annex A.2 path rules on disk
- *(mxf)* require Duration on Timeline Track structural components
- *(validation)* check APP2.HT.IRV parameter B limits (ST 2067-21:2026)
- *(validation)* validate each ST 2067-21 edition against its own text
- *(validation)* audit P3 batch — IAB §5.10.2/Annex C.2/§6.2 and ISXD §6/§9.3 gap rules, font/otf (AUDIT-18, AUDIT-21, AUDIT-13 partial)

### Fixed

- *(validation)* edit rates and Track File identity (review theme 9)
- *(isxd,iab)* cite the SHALL each Essence Container finding enforces
- *(cpl)* review follow-up for PR #121 (CplUnparseable Warning, order-tolerant ExtensionProperties, non-IMF roots)
- *(cpl)* an unreadable CPL fails the package; IAB ESF symbols; ST 2067-2 §6.1 ApplicationIdentification (review theme 8)
- *(iab, isxd)* container UL, ConformsToSpecifications, homogeneous essence (review theme 12)
- *(package)* review follow-up for PR #120 (FIFO, containment re-check, edition gating)
- *(package)* load and check Asset Map documents (H12-H17, H19, M25, M28)
- *(cpl)* check SourceEncoding and TrackFileId per eye of a stereo resource
- review follow-ups for CLI settings (load hint, null options, EPIPE)
- *(xsd)* label XSD findings with the resolved CPL edition and the schema clause (L7, A7-10)
- say when disk checks cannot run; null is "not set" for every option
- *(app2e)* check the remaining App #2E image SHALLs (H7, H40-H45, L5)
- *(cpl)* keep Extension Sequences; cover ISXD and Marker sequences per kind
- [**breaking**] CLI settings, exit codes and API options do what they say (review theme 3)
- *(validation)* a Core Constraints URI in ApplicationIdentification is evidence; pin sources named
- *(validation)* [**breaking**] resolve the IAB plug-in edition like every other edition
- *(catalogue)* remove IMFERNO/IntrinsicDurationZero and CompositionTimecodeRateMismatch
- *(catalogue)* correct three strengths found in review
- *(validation)* re-emit ResourceList, ContentTitle and required-track rules
- *(mxf)* check the OP1a qualifier bits per ST 2067-5 §5.2.1
- *(catalogue)* verify ST 2067-2 clauses and strength per edition
- *(catalogue)* verify ST 377-1 clauses and strength
- *(catalogue)* verify ST 2067-3 clauses and strength per edition
- 2013 Packing List Size/Hash under ST 429-8; announce the ST 429-9 edition
- package edition, 2013 delivery rules, verified rows, rule warnings, SARIF paths
- *(validation)* edition-exact CplIdAssetMapMismatch codes
- *(validation)* one DigitalSignature notice per package, signed CPLs only
- *(validation)* allow SourceDuration 0 on a Resource
- *(types)* clean rustdoc artefacts out of the generated JSDoc
- *(wasm)* declare the functions index.js actually exports, with generated types
- *(package)* report CPL track files outside the package as info
- *(validation)* drop non-ST 2067-21 rules from the App #2E 2023 code set
- *(validation)* accept the 8K JPEG 2000 IMF profiles under ST 2067-21:2026
- *(validation)* audit P2 batch — 9 spec-conformance findings across audio MCA, IAB, ISXD
- *(validation)* audit P1 batch — invented IAB rule, timed-text UL byte, ADM-gated Mode A

### Other

- Check OPL macros against the schemas of ST 2067-101, 102 and 103
- Merge pull request #334 from jpwesselink/feat/official-xsds
- Vendor the official SMPTE schema elements and validate plug-in sequences
- Report ST 377-1 header metadata items whose length does not fit their type
- Merge pull request #330 from jpwesselink/feat/xsd-named-rules
- Move the docs site content from docs/docs to docs/content
- Report schema errors as named rules of the schema's standard
- Report ST 377-1 in-file weak references and sets the Preface does not reach
- Report a JPEG 2000 Part 1 label over an HT-J2K codestream before 2020
- Name the new Sequence lists in the d.ts key map and the package viewer
- Model VisuallyImpairedText, Commentary and Karaoke Sequences
- the symbols of ST 2067-2 Table 8, matched exactly
- ForcedNarrativeSequence only in the 2020 namespace; empty Agency
- Outline and finding places of header metadata the RegXML refuses
- Move to regxmllib 0.2.2; report a set two Strong References name
- Move to regxmllib 0.2.1, drop the uuid js workaround
- give uuid a randomness source
- getVersion() reports the npm package version, not the crate version
- Accept a region extent from a style under IMSC 1.1, check lone 1.0 designators as 1.1
- Ship licence notices for the third-party files imferno compiles in
- Check SMPTE-TT timed text under ST 2067-2:2013
- Check drop-frame start addresses and find encryption from the essence
- Bring the binding type tests up to date with timed text documents
- Validate a TTML timed text document on its own
- Check the SCM Signer's X509Data and the Asset Map folder name on Windows
- Ship no Unicode or CLDR data: imferno-core is MIT only again
- Check that IMSC timed text documents are valid TTML
- Run the IMSC1 Hypothetical Render Model and check the Annex B character sets
- Build IMSC1 intermediate synchronic documents
- Work out IMSC1 computed styles and region geometry
- Check the IMSC1 vocabulary: Image Profile features, profile signalling, altText, image
- Check ACES PNG Target Frames as whole PNG files
- Evaluate timed text timing as TTML active intervals
- Warn when a System Item timecode has no File Package timecode track
- Check ST 429-5 Generic Stream partitions and ST 436-1 ANC data
- Check audio labels, Wave audio, JPEG 2000 Track Files and encryption labels
- Check IMSC 1.0 and 1.1 attributes, units and profile limits
- Check MXF KLV items and index tables against ST 377-1
- Check MXF header metadata against ST 377-1
- Report timed text that is not well-formed XML, and check its PNG images
- Requirement lists for ST 429-6, ST 430-2 and IMSC 1
- Requirement lists for ST 2067-8, ST 382 and ST 377-4
- Validate one document on its own, and one validate API across CLI, Rust and JS
- Merge remote-tracking branch 'origin/main' into worktree-agent-a314fd928abe6742a
- Read the header of every IA frame of an IAB Track File
- ST 429-9: a sample package or a reason for every open rule
- JPEG 2000 profile checks on the codestream (ISO/IEC 15444-1)
- Codestream checks: name what was not read, fix parser edge cases
- Encrypted essence: the package is not fully validated
- Review fixes: VBI case, MPEG PES label, strong reference targets, two new rules
- ST 2067-5 cases break one rule only; check the clauses they also broke
- Merge main into feat/passing-volume-cases
- Volume cases that pass: no split, three volumes, one volume with chunk fields
- Merge main into feat/st2067-2-requirements
- ST 2067-2 review fixes: honest coverage, new checks, fewer false positives
- Name cases by their recipe path, not by name and hash
- Check more of ST 2067-2: ST 428-12 labels, ANC and CDP packets, languages, sRGB
- Volume sets: VolumeCount decides, left-out folders are reported, per-chunk Length
- Multi-volume cases, hostile volume cases, docs and playground
- Merge branch 'main' into feat/mxf-finding-offsets
- Find MXF finding offsets in the partition the conversion read
- Playground examples: check every fault against its own base, fix titles and picker
- Give MXF findings the byte offset of what they are about
- offer every committed recipe as an example
- Regenerate the TS declarations for AudioSubDescriptors
- Merge branch 'main' into feat/st2067-2-complete
- MXF outline: keep numbers in range, say why parts were not read
- list the MXF files and show their outline
- Report Track Files of stereoscopic essence played as one picture
- Check that timed text images are PNG and fonts OpenType
- Merge pull request #205 from jpwesselink/feat/partial-without-mxf
- Report a validation without the MXF files as not fully validated
- Derive the MIC key the common way; warn on other readings of ST 429-6 7.10
- Address review: per-track crypto static-track exemption, ESV padding rule, encrypted label needs triplets
- Docs site: an XML-only validator for the page, the MXF one for the worker
- Merge remote-tracking branch 'origin/main' into feat/browser-mxf
- Merge pull request #195 from jpwesselink/feat/js-camelcase
- Rename keys for JS only at the boundary; keep the CLI's JSON fixed
- validatePackageFiles validates a package folder through random access
- Read package files by random access, so the MXF checks run where there is no disk
- Keep the full path of PackingListFlagNotPkl; regenerate .d.ts; examples test timeout
- Merge main; regenerate docs
- MXF rule cases: sample packages for 56 descriptor and structure rules
- Findings say where: file, line and element path
- Merge pull request #173 from jpwesselink/feat/playground-examples
- named rule profiles in the CLI rules config format
- Merge remote-tracking branch 'origin/main' into feat/playground-examples
- ST 2067-202: report an ISXD Track File without a ContainerConstraintsSubDescriptor (§7.1, ST 379-2)
- try an example built in the browser
- Neutral interpretation notes; drop external issue links
- Review fixes: RIP and KLV length checks, hostile case expectations, recipe folders
- Check PreviousPartition and the RIP offsets; linear nested Asset Map search
- Builder review fixes; check the index edit rate of every Track File
- Regenerate the requirement, code and standards pages
- Encryption checks: soften descriptive ST 429-6 rows, avoid a false missing-context error
- Regenerate the requirement, code and standards pages
- ST 2067-2: check the track files of image, audio and timed text Resources
- Refine the MXF header structure checks
- ST 2067-5 and ST 377-1: check the OP1a header metadata structure
- ST 2067-5: honest coverage, Generation ID and DMS-1 extension checks, clearer requirement pages
- ST 2067-5: descriptive metadata schemes, audio and data wrapping, VBR audio index
- Check more of ST 2067-5: element types, index placement, durations, MPEG, VBI and ANC descriptors, Generation IDs, static tracks
- Recognise the ISXD essence container label; narrow what the ACES notice says was not read
- Regenerate the type declarations for the ST 2065-5 spec id
- Check ST 2067-5 partitions, index tables and header metadata, ACES image sizes and Target Frames
- Merge remote-tracking branch 'origin/main' into feat/coverage-plugins
- Merge remote-tracking branch 'origin/main' into feat/xmldsig-verify
- Requirement lists for the IAB, ISXD, S-ADM and ADM plug-ins, with new Track File checks
- Choose certificate rules by CA bit; check certificate uniqueness in the package
- Show what ST 2067-21:2014 and :2016 take from ST 2067-20, check their image frames against ST 2067-20 Table 2, report mastering display items with COLOR.3 under the 2020 edition
- Merge remote-tracking branch 'origin/main' into feat/coverage-app2
- Merge remote-tracking branch 'origin/main' into feat/xmldsig-verify
- Check signer certificates against ST 430-2; read signatures by namespace
- List the ST 2067-20 and ST 2067-21 requirements and check the mastering display items, stored size and stereoscopy
- Check RFC 4122 UUID layout and the language tag list syntax, scope UTF-8 to IMF documents, show coverage per edition
- Verify the signatures of CPLs, Packing Lists and SCMs
- Split not checked from not machine-checkable, derive summary requirements, check ancillary data track files
- Merge the ST 2067-2, ST 2067-3, ST 429-8 and ST 429-9 coverage checks
- Bound the signature reader, apply the ST 429-8 checks to every IMF Packing List and narrow several checks to what the texts state
- Check more ST 2067-2 requirements: audio items, tracks, stereo, partitions, timed text documents
- Check more of ST 2067-3, ST 429-8 and ST 429-9
- Merge main into feat/supplemental-packages
- Report Packing Lists that disagree on an asset, resolve dependency track files through their Packing List
- Validate Output Profile Lists beyond the schema
- Validate supplemental packages together with their original package
- Validate Application #5 (ACES) CPLs against ST 2067-50:2018
- Correct the public docs and generate one standards table
- Report an Application whose CPL format differs, and use it for the package edition when the CPL's format does not fit ([#130](https://github.com/jpwesselink/imferno/pull/130))
- Check MXF structure and timed text track files ([#126](https://github.com/jpwesselink/imferno/pull/126))
- Validate Application #2 (ST 2067-20) and apply it under App #2E 2014/2016 ([#128](https://github.com/jpwesselink/imferno/pull/128))
- Check the MXF track files of S-ADM and ADM audio ([#127](https://github.com/jpwesselink/imferno/pull/127))
- Check S-ADM and ADM audio in the CPL (ST 2067-203, ST 2067-204) ([#77](https://github.com/jpwesselink/imferno/pull/77))
- Make validation findings readable: short message first, details after ([#125](https://github.com/jpwesselink/imferno/pull/125))
- Merge branch 'main' into fix/review-editrate-identity
- Merge origin/main into fix/review-editrate-identity
- Merge branch 'main' into fix/review-cpl-parse-appid
- Merge origin/main into fix/review-cpl-parse-appid
- Merge branch 'main' into fix/review-iab-isxd
- Address PR #115 second review: SequenceType by namespace, parse failures not validated, recovered references only suppress
- Merge remote-tracking branch 'origin/main' into fix/review-iab-isxd
- Merge remote-tracking branch 'origin/main' into fix/review-cpl-parse-appid
- Merge origin/main ([#120](https://github.com/jpwesselink/imferno/pull/120)) into fix/review-extension-sequences
- Address PR #115 review: unreadable Extension Sequences, suppressed notices, --require-full-validation
- Merge origin/main into fix/review-package-loading
- Merge origin/main ([#119](https://github.com/jpwesselink/imferno/pull/119)) into fix/review-extension-sequences
- Merge origin/main into fix/review-extension-sequences
- Merge origin/main into fix/review-cpl-core
- Merge origin/main into fix/review-cpl-core
- Merge branch 'main' into fix/review-xsd-xmldsig
- Check the remaining ST 2067-3 CPL SHALLs (review theme 7)
- Merge branch 'main' into fix/review-cli-settings
- Merge remote-tracking branch 'origin/main' into fix/review-xsd-xmldsig
- Merge pull request #116 from jpwesselink/fix/review-app2e-image
- Read MCA labels per sub-descriptor set (review theme 1)
- *(deps)* replace unmaintained chrono with jiff (RUSTSEC-2026-0543)
- *(wasm)* restore pnpm-lock.yaml
- regenerate catalogue artefacts and docs
- regenerate catalogue artefacts from the rule tables
- *(types)* regenerate types.d.ts for Location.segment_id
- Merge remote-tracking branch 'origin/main' into fix/real-world-findings
- *(types)* regenerate types.d.ts after merging main
- Merge remote-tracking branch 'origin/main' into fix/napi-typescript-types
- *(wasm)* delete stale demo/scratch files and unused docs WASM artifacts
- contract for the WASM declarations; reachable-any and export checks
- *(wasm)* drop the raw wasm export and the Tsify declarations
- guard that binding outputs match their declared TypeScript types
- regenerate validation code reference and JS code maps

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
