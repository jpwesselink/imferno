> For AI agents: the complete documentation index is available at /imferno/pr-190/llms.txt, the full documentation bundle is available at /imferno/pr-190/llms-full.txt.

# imferno

[SMPTE ST 2067](https://www.smpte.org/standards/st2067)
for Rust and JavaScript.

Parse and validate IMF packages. CLI, Rust, Node.js, and WebAssembly for the browser.

[### Validates locally

The playground validates entirely in your browser. Nothing is uploaded, and the site has no analytics, cookies or trackers.

](/imferno/pr-190/guide/privacy)[### Strict, and yours to tune

Strict to the SMPTE text by default. Requirements differ per company, so every rule can be set per spec edition to `off`, `info`, `warn`, `error` or `critical`.

](/imferno/pr-190/guide/config)[### Typed output

Every result is typed — Rust, TypeScript, JSON Schema and SARIF. Build your own checks on top of the output without depending on imferno.

](/imferno/pr-190/reference/node)[### Findings you can act on

Each finding names the rule, the spec edition and the clause it was checked against — `ST2067-3:2016:7.2/SegmentDuration` — so you know exactly what to fix.

](/imferno/pr-190/guide/validation)

[$npxNo global install needed. Run the latest version directly.

`npx imferno@latest validate ./my-package`](/imferno/pr-190/reference/cli)[🦀RustInstall the native Rust binary. Offline, no runtime.

`cargo install imferno``imferno validate ./my-package`](/imferno/pr-190/reference/rust)[📦Node.jsNative bindings for server-side pipelines and automation.

`npm install @imferno/node`](/imferno/pr-190/reference/node)[🌐WASMESM module powered by WebAssembly. Use it in any browser or bundler.

`npm install @imferno/wasm`](/imferno/pr-190/reference/wasm)

## Try it in your browser

Validate an IMF package's XML right here — the validator runs entirely in WebAssembly. Nothing leaves your browser.

Loading WebAssembly module…

Or try an example, built in your browser

Choose one of 97 examples…App #2 2013: HD picture, stereo PCM, timed textApp #2 2016: HD picture, stereo PCM, timed textApp #2E 2014: HD picture, stereo PCM, timed textApp #2E 2016: RGB picture at 25 fpsApp #2E 2020: HD picture, stereo PCM, timed textApp #2E 2020: UHD 12-bit picture, 5.1 PCMApp #2E 2020: YCbCr picture at 59.94 fpsApp #2E 2023: HD picture, stereo PCM, timed textApp #2E 2023: UHD HTJ2K pictureApp #2E 2026: HD picture, stereo PCM, timed textApp #2E 2026: 12-bit HTJ2K picture, no timed textMain image edit rate mismatchReference audio alignment level missingReference image edit rate missingTimed text empty language tagApplication identification duplicateUUID not RFC4122Track file media typeDuplicate UUIDPacking list group id presentAudio edit rate mismatchComposition edit rate mismatchSample rate not audio sample rateXml document not utf8Main image virtual track countSegment shorter than one frameChannel countContent kind unknownContent title emptyContent version id duplicateUnique segment idUnique essence descriptor idTrack id not uniqueSegment durationResource durationLocale language tag invalidLocale region invalidContent maturity rating agency duplicateTimecode rate mismatchTimecode start address out of rangeHash algorithm missingSigner without signatureCPL media typeUnique resource idUnique sequence idContent version id invalidSegment duration integer edit unitsHash algorithm without hashMarker offset out of rangeMarker label unknownDangling essence descriptorVirtual track continuityVirtual track sequence kindMarker sequence resource typeVolume count not oneChunk offset not zeroChunk volume index not oneChunk length mismatchPKL id not in asset mapChunk count not onePacking list flag not PKLPath charactersPath too longPath too many segmentsAsset map not utf8Alpha transparencyTransfer characteristic unknownJ2C layout valueStored f2 offsetSampled widthSampled heightSampled x offsetSampled y offsetImage start offsetImage end offsetDisplay f2 offsetField dominanceFrame layoutFrame layout interlacedStored sizeComponent max refComponent min refComponent ref valuesAlpha max refAlpha min refScanning directionPalettePalette layoutColor systemColor primaries unknownMax CLL max FALLMastering display not allowedMastering display all or noneMastering display primaries orderColor primary valueSigner without signatureType not mime

Small test packages (MXF included), written in WebAssembly from a recipe; nothing is downloaded. One fault per rule: a valid package with one change that breaks one rule. Only faults the XML shows are listed, since the playground does not read MXF.

Or try a public package

Sol Levante2020UHD24 fpsDolby Vision2× JA audioApp #2E ST 2067-21:2016CPL ST 2067-3:2013PKL ST 2067-2:2016Asset Map ST 429-9OPL ST 2067-100:2014Load →Meridian2016UHD59.94 fps5.1 audioTimed textApp #2E ST 2067-21:2016CPL ST 2067-3:2013PKL ST 429-8:2007Asset Map ST 429-9OPL ST 2067-100:2014Macros ST 2067-101/-102/-103:2014Load →

XML manifests only (no MXF essence). © Netflix, CC BY 4.0, via [Netflix Open Content](https://opencontent.netflix.com/).

## Standards coverage

What imferno checks, per standard. The [Standards](/imferno/pr-190/reference/standards) pages say what is and is not checked.

Per edition: requirements covered of those that can be checked from the files. A line starting with + is a standard that edition makes apply, with its own score; the edition counts it as one requirement.

-  Covered
-  Not covered
-  Not machine-checkable (n/m*)

* n/m = not machine-checkable: requirements no software can check from the delivered files, such as what free text means or who the audience is. They are shown but not counted in the checkable total.

| Standard | Title | Editions | Coverage |
| --- | --- | --- | --- |
| [ST 2067-2](/imferno/pr-190/reference/requirements/st2067-2) | Core Constraints | [201365 / 95 +10 n/m*](/imferno/pr-190/reference/requirements/st2067-2#2013)+ ST 2067-5:2013 43 / 65[201689 / 123 +10 n/m*](/imferno/pr-190/reference/requirements/st2067-2#2016)+ ST 2067-5:2013 43 / 65[202089 / 121 +10 n/m*](/imferno/pr-190/reference/requirements/st2067-2#2020)+ ST 2067-5:2020 47 / 68 |
| [ST 2067-3](/imferno/pr-190/reference/requirements/st2067-3) | Composition Playlist | [201338 / 49 +21 n/m*](/imferno/pr-190/reference/requirements/st2067-3#2013)[201640 / 50 +21 n/m*](/imferno/pr-190/reference/requirements/st2067-3#2016)[202042 / 51 +22 n/m*](/imferno/pr-190/reference/requirements/st2067-3#2020) |
| [ST 2067-5](/imferno/pr-190/reference/requirements/st2067-5) | Essence Component | [201343 / 65 +2 n/m*](/imferno/pr-190/reference/requirements/st2067-5#2013)[202047 / 68 +2 n/m*](/imferno/pr-190/reference/requirements/st2067-5#2020) |
| [ST 2067-9](/imferno/pr-190/reference/requirements/st2067-9) | Sidecar Composition Map | [201813 / 14 +5 n/m*](/imferno/pr-190/reference/requirements/st2067-9#2018) |
| [ST 2067-20](/imferno/pr-190/reference/requirements/st2067-20) | Application #2 | [201343 / 62 +6 n/m*](/imferno/pr-190/reference/requirements/st2067-20#2013)+ ST 2067-2:2013 65 / 95[201644 / 62 +6 n/m*](/imferno/pr-190/reference/requirements/st2067-20#2016)+ ST 2067-2:2016 89 / 123 |
| [ST 2067-21](/imferno/pr-190/reference/requirements/st2067-21) | Application #2E | [20145 / 6](/imferno/pr-190/reference/requirements/st2067-21#2014)+ ST 2067-20:2013 42 / 61[201611 / 16 +5 n/m*](/imferno/pr-190/reference/requirements/st2067-21#2016)+ ST 2067-20:2016 42 / 59[202049 / 70 +11 n/m*](/imferno/pr-190/reference/requirements/st2067-21#2020)+ ST 2067-2:2020 89 / 121[202350 / 91 +11 n/m*](/imferno/pr-190/reference/requirements/st2067-21#2023)+ ST 2067-2:2020 89 / 121[202649 / 90 +11 n/m*](/imferno/pr-190/reference/requirements/st2067-21#2026)+ ST 2067-2:2020 89 / 121 |
| [ST 2067-50](/imferno/pr-190/reference/requirements/st2067-50) | Application #5 ACES | [201830 / 47 +7 n/m*](/imferno/pr-190/reference/requirements/st2067-50#2018)+ ST 2067-2:2016 89 / 123+ ST 2065-5:2016 31 / 45 |
| [ST 2067-201](/imferno/pr-190/reference/requirements/st2067-201) | Immersive Audio Bitstream Level 0 Plug-in | [201919 / 37 +3 n/m*](/imferno/pr-190/reference/requirements/st2067-201#2019)[202118 / 36 +3 n/m*](/imferno/pr-190/reference/requirements/st2067-201#2021)[202619 / 41 +3 n/m*](/imferno/pr-190/reference/requirements/st2067-201#2026) |
| [ST 2067-202](/imferno/pr-190/reference/requirements/st2067-202) | Isochronous Stream of XML Documents (ISXD) Plug-in | [202314 / 31](/imferno/pr-190/reference/requirements/st2067-202#2023) |
| [ST 2067-203](/imferno/pr-190/reference/requirements/st2067-203) | Audio with Frame-based S-ADM Metadata Plug-in | [202331 / 54 +2 n/m*](/imferno/pr-190/reference/requirements/st2067-203#2023) |
| [ST 2067-204](/imferno/pr-190/reference/requirements/st2067-204) | Audio with ADM Metadata Plug-in | [2026-0516 / 39 +2 n/m*](/imferno/pr-190/reference/requirements/st2067-204#2026-05) |
| [ST 2067-100](/imferno/pr-190/reference/requirements/st2067-100) | Output Profile List | 2014 | Partial |
| [ST 2067-101](/imferno/pr-190/reference/requirements/st2067-101) | Output Profile List — Common Image Definitions and Macros | 2014, 2018 | Partial |
| [ST 2067-102](/imferno/pr-190/reference/requirements/st2067-102) | Common Image Pixel Color Schemes | 2014, 2017, 2022 | Partial |
| [ST 2067-103](/imferno/pr-190/reference/requirements/st2067-103) | Output Profile List — Common Audio Definition and Macros | 2014, 2021 | Partial |
| [ST 429-9](/imferno/pr-190/reference/requirements/st429-9) | D-Cinema Packaging — Asset Mapping and File Segmentation | [201418 / 21](/imferno/pr-190/reference/requirements/st429-9#2014) |
| [ST 429-8](/imferno/pr-190/reference/requirements/st429-8) | D-Cinema Packaging — Packing List | [200726 / 26 +4 n/m*](/imferno/pr-190/reference/requirements/st429-8#2007) |
| [ST 430-2](/imferno/pr-190/reference/requirements/st430-2) | D-Cinema Operations — Digital Certificate | 2006, 2017 | Partial |
| [ST 429-6](/imferno/pr-190/reference/requirements/st429-6) | D-Cinema Packaging — MXF Track File Essence Encryption | 2006 | Partial |
| [ST 382](/imferno/pr-190/reference/requirements/st382) | Material Exchange Format — Mapping AES3 and Broadcast Wave Audio into the MXF Generic Container | 2007 | Partial |
| [ST 2067-8](/imferno/pr-190/reference/requirements/st2067-8) | Common Audio Labels | 2013 | Partial |
| [W3C IMSC1](/imferno/pr-190/reference/requirements/w3c-imsc1) | TTML Profiles for Internet Media Subtitles and Captions (1.0 for ST 2067-2:2016, 1.1 for 2020) | — | Partial |
| [ST 377-1](/imferno/pr-190/reference/requirements/st377-1) | Material Exchange Format (MXF) — File Format Specification | 2011, 2019 | Partial |
| [ST 377-4](/imferno/pr-190/reference/requirements/st377-4) | MXF Multichannel Audio Labeling Framework | 2012, 2021 | Partial |
| [ST 377-41](/imferno/pr-190/reference/requirements/st377-41) | MXF Multichannel Audio Controlled Vocabulary: Content Property Values | — | Not checked |
| [ST 379-2](/imferno/pr-190/reference/requirements/st379-2) | MXF Constrained Generic Container | — | Not checked |
| [ST 422](/imferno/pr-190/reference/requirements/st422) | Mapping JPEG 2000 Codestreams into the MXF Generic Container | — | Not checked |
| [ST 2065-5](/imferno/pr-190/reference/requirements/st2065-5) | Material Exchange Format — Mapping ACES Image Sequences into the MXF Generic Container | [201631 / 45](/imferno/pr-190/reference/requirements/st2065-5#2016) |

If imferno is useful to your workflow, consider [sponsoring the project](https://github.com/sponsors/jpwesselink).

