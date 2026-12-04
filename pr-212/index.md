> For AI agents: the complete documentation index is available at /imferno/pr-212/llms.txt, the full documentation bundle is available at /imferno/pr-212/llms-full.txt.

# imferno

[SMPTE ST-2067](https://www.smpte.org/standards/st2067)
for Rust and JavaScript.

Parse, validate, and inspect IMF packages with native Node.js bindings and a WebAssembly target for the browser.

[### IMF core + applications

Parse AssetMaps, PKLs, and CPLs per SMPTE ST 2067-2, ST 2067-3, and Application profiles including ST 2067-21 and ST 2067-201 (through the 2026 IAB revision).

](/imferno/pr-212/reference/standards)[### Flexible strictness

Over 650 validation rules across the SMPTE IMF standards, per edition. Tune each rule individually: set any code to `off`, `info`, `warn`, `error`, or `critical` to match your workflow.

](/imferno/pr-212/guide/config)[### Rust, Node.js & WASM

Use the native Rust library or CLI directly, `@imferno/node` bindings for server-side pipelines, or the WebAssembly build for the browser.

](/imferno/pr-212/guide/quick-start)[### Tested on real packages

Checked against public sample packages, and against packages imferno builds with one known fault each.

](/imferno/pr-212/guide/testing)

[$npxNo global install needed. Run the latest version directly.

`npx imferno@latest validate ./my-package`](/imferno/pr-212/reference/cli)[🦀RustInstall the native Rust binary. Offline, no runtime.

`cargo install imferno``imferno validate ./my-package`](/imferno/pr-212/reference/rust)[📦Node.jsNative bindings for server-side pipelines and automation.

`npm install @imferno/node`](/imferno/pr-212/reference/node)[🌐WASMESM module powered by WebAssembly. Use it in any browser or bundler.

`npm install @imferno/wasm`](/imferno/pr-212/reference/wasm)

Loading the checker…

## Try a sample package

See what a check looks like, with nothing to upload.

Sol Levante2020UHD · 24 fps · Dolby Vision · 2× JA audioCheck →Meridian2016UHD · 59.94 fps · 5.1 audio · Timed textCheck →

XML manifests only (no MXF essence). © Netflix, CC BY 4.0, via [Netflix Open Content](https://opencontent.netflix.com/).

More examples: packages built with one known fault

Choose one of 355 examples…App #2 2013: HD picture, stereo PCM, timed textApp #2 2016: HD picture, stereo PCM, timed textApp #2E 2014: HD picture, stereo PCM, timed textApp #2E 2016: RGB picture at 25 fpsApp #2E 2020: HD picture, stereo PCM, timed textApp #2E 2020: UHD 12-bit picture, 5.1 PCMApp #2E 2020: YCbCr picture at 59.94 fpsApp #2E 2023: HD picture, stereo PCM, timed textApp #2E 2023: UHD HTJ2K pictureApp #2E 2026: HD picture, stereo PCM, timed textApp #2E 2026: 12-bit HTJ2K picture, no timed textApp #2E 2020: Sidecar Composition Map with one sidecar assetApp #2E 2020: ISXD Track File of XML documents (ST 2067-202)App #2E 2020: the CPL signed (TEST-ONLY keys and certificates)App #2E 2020: the Packing List signed (TEST-ONLY keys and certificates)App #2E 2020: the CPL and the Packing List signed (TEST-ONLY keys and certificates)App #2E 2020: a signed Sidecar Composition Map (TEST-ONLY keys and certificates)App #2E 2020: the picture encrypted (ST 429-6, AES-128 with a TEST-ONLY key)App #2E 2020: the picture with frame integrity MICs (ST 2067-2 §5.2.4)App #2E 2020: an ISXD Virtual Track of two ISXD Track FilesApp #2E 2020: a Main Image Virtual Track of two picture Track FilesApp #2 2016: a Main Image Virtual Track of two picture Track FilesApp #2E 2020: a stereoscopic Main Image (ST 2067-2 Annex C)App #2E 2020: an audio Virtual Track of two audio Track FilesApp #2E 2020: two audio Virtual TracksApp #2E 2020: the soundfield group in a Main Program group of soundfield groupsApp #2E 2020: the timed text document uses a font the Track File carriesMain image edit rate mismatchReference audio alignment level missingReference image edit rate missingTimed text empty language tagApplication identification duplicateUUID not RFC4122Track file media typeDuplicate UUIDPacking list group id presentAudio edit rate mismatchComposition edit rate mismatchSample rate not audio sample rateXml document not utf8Main image virtual track countSegment shorter than one frameChannel countTimed text malformed language tagEssence descriptor container format missingSignature not envelopedSignature digest methodSignature transformSignature canonicalization methodSignature methodSignature x509 dataSignature chain incompleteSignature issuer serial mismatchSignature issuer nameUnresolved UUIDCPL id asset map mismatchUUID not version4Asset id not type5Asset id document id mismatchTimed text resource not track fileStereo eyes same track fileStereo resource timingCDP parent track id not timed textCDP virtual track countSoundfield channel countContent kind unknownContent title emptyContent version id duplicateUnique segment idUnique essence descriptor idTrack id not uniqueSegment durationResource durationLocale language tag invalidLocale region invalidContent maturity rating agency duplicateTimecode rate mismatchTimecode start address out of rangeHash algorithm missingSigner without signatureCPL media typeUnique resource idUnique sequence idContent version id invalidSegment duration integer edit unitsHash algorithm without hashMarker offset out of rangeMarker label unknownDangling essence descriptorVirtual track continuityVirtual track sequence kindMarker sequence resource typeSignature digest mismatchSignature value invalidSigner not signing certificateSignature without signerSigner x509 dataVolume count not oneChunk offset not zeroChunk volume index not oneChunk length mismatchPKL id not in asset mapChunk count not onePacking list flag not PKLPath charactersPath too longPath too many segmentsAsset map not utf8Alpha transparencyTransfer characteristic unknownJ2C layout valueStored f2 offsetSampled widthSampled heightSampled x offsetSampled y offsetImage start offsetImage end offsetDisplay f2 offsetField dominanceFrame layoutFrame layout interlacedStored sizeComponent max refComponent min refComponent ref valuesAlpha max refAlpha min refScanning directionPalettePalette layoutColor systemColor primaries unknownMax CLL max FALLMastering display not allowedMastering display all or noneMastering display primaries orderColor primary valueImage alignment offsetRequired picture compressionRequired frame layoutRequired stored widthRequired stored heightPicture essence codingJ2K requiredJ2K profile not allowedJ2K4K resolutionJ2K ht not allowedCoding styleJ2C layoutJpeg2000 sub descriptorCoding equations missingCoding equations unknownBlack ref levelWhite ref levelColor rangeRef level missingColor sitingHorizontal subsamplingVertical subsamplingPadding bitsReversed byte orderAlpha sample depthHomogeneous image essenceSigner without signatureType not mimeAsset id not from assetSignature not envelopedSignature digest methodSignature transformSignature canonicalization methodSignature methodSignature x509 dataSignature chain incompleteSignature issuer serial mismatchSignature digest mismatchSignature value invalidSigner not signing certificateSignature without signerSigner x509 dataReference image edit rate mismatchResource hash lengthAudio virtual track missingContent version missingStored f2 offsetSampled widthSampled heightSampled x offsetSampled y offsetImage start offsetImage end offsetImage alignment offsetDisplay f2 offsetField dominanceAlpha transparencyTransfer characteristic missingColor primaries missingCoding equations missingRequired picture compressionFrame layoutStored sizeTransfer characteristicColor primariesCoding equationsPicture essence codingJ2K requiredComponent depthHorizontal subsamplingVertical subsamplingColor sitingReversed byte orderPadding bitsAlpha sample depthRef level missingBlack ref levelWhite ref levelColor rangeCoding styleJ2C layoutJ2C layout valueJpeg2000 sub descriptorImage characteristicsComponent max refComponent min refComponent ref valuesAlpha max refAlpha min refScanning directionPalettePalette layoutHomogeneous image essenceDisplay f2 offset progressiveJ2K extended capabilitiesHt codestream constraintsJ2K8K resolutionHt irv parameter b maxHt irv parameter b recommendedDuplicate aliasDuplicate macro nameSigner without signatureSignature without signerMacro orderHandle not relative pathHandle unresolvedPreset not alonePixel decoder structurePixel encoder structureImage crop structureImage scale structureColor encoding unknownFill color unknownPixel value out of rangeDeprecated color schemeAudio routing structureDuplicate output channel handleDuplicate input entity handleSidecar asset referenced by virtual trackDuplicate asset idSigner without signatureSidecar asset not foundCPL not foundDuplicate CPL idSignature digest mismatchSignature value invalidSigner not signing certificateSignature without signerNamespace uri missingData essence coding missingData essence coding invalidEssence container invalidEdit rate mismatchNamespace uri mismatchCodec forbiddenElectrospatial formulation invalidQuantization bits missingQuantization bits invalidContainer format missingEssence container invalidAudio sampling rate missingAudio sampling rate invalidSound compression missingSound compression invalidSub descriptor missingMCA tag symbol missingMCA tag symbol invalidMCA tag name missingMCA tag name invalidMCA label dictionary ID missingMCA label dictionary ID invalidEdit rate not integer multipleResource edit rate not sample rateEssence not homogeneousChannel count not zeroSequence resource not track fileVirtual track parameter set missingVirtual track parameter set duplicateVirtual track parameter set id duplicateVirtual track parameter set orphanedVirtual track parameter set invalidOperational mode unknownOperational mode not recognizedSoundfield group selector duplicateSoundfield group selector resource id orphanedSoundfield group link id duplicateEdit rate not homogeneousEdit rate not multiple of main imageSequence resource not track fileVirtual track parameter set missingVirtual track parameter set duplicateVirtual track parameter set id duplicateVirtual track parameter set orphanedVirtual track parameter set invalidOperational mode unknownOperational mode not recognizedSoundfield group selector duplicateSoundfield group selector resource id orphanedSoundfield group link id duplicateCertificate not version3Certificate signature algorithmCertificate public keyCertificate serial numberCertificate validity encodingCertificate required extension missingCertificate unknown critical extensionCertificate basic constraintsCertificate key usageCertificate signing certificate is caCertificate name attributesCertificate organization name mismatchCertificate common name rolesCertificate dn qualifierCertificate authority key identifierCertificate validity not nestedCertificate ca crl signCertificate not uniqueImage descriptor not rgbaEssence containerPicture essence codingTransfer characteristicColor primariesDescriptor item not allowedFrame layoutSampled areaVideo line mapScanning directionPixel layoutContainer constraints sub descriptor missingHomogeneous image essenceMastering display itemsTarget frame countTarget frame items missingTarget frame ancillary resource idTarget frame indexTarget frame aces referenceTarget frame viewing environment

Built in your browser from a recipe: valid packages, and packages with one fault each. Checked here with their MXF files, as the command line tool checks a package folder, except that hashes are only verified when you turn on "Verify hashes".

## Check your own package

Checks the XML and the MXF header metadata in your browser. Hashes: optional (reads the whole files). Nothing is uploaded. The scans of the essence of an MXF file over 64 MiB are left to the [command line tool](/imferno/pr-212/reference/cli); the report says when.

Choose package folderor drop the folder here

Choose filesif your device cannot pick a folder

[ ] Verify hashesreads every file whole; can take a while for a large package

Needs ASSETMAP.xml, the Packing List and the CPLs, with their original names. XML files up to 2 MiB (without an Asset Map); MXF files of any size, as only the parts the checks need are read.

## Standards coverage

Requirements covered per standard and edition. The [standards pages](/imferno/pr-212/reference/standards) list what is and is not checked.

Per edition: shall and should requirements covered, of those that can be checked from the files. A line starting with + is a standard that edition makes apply, with its own score; the edition counts it as one requirement.

-  Covered
-  Not covered
-  Not machine-checkable (n/m*)

* n/m = not machine-checkable: requirements no software can check from the delivered files, such as what free text means or who the audience is. They are shown but not counted in the checkable total.

| Standard | Title | Editions | Shall (covered / checkable) | Should (covered / checkable) | Not checkable (n/m*) |
| --- | --- | --- | --- | --- | --- |
| [ST 2067-2](/imferno/pr-212/reference/requirements/st2067-2) | Core Constraints | [2013](/imferno/pr-212/reference/requirements/st2067-2#2013) | 65 / 95+ ST 2067-5:2013 43 / 65 | 1 / 2 | 12 |
| [2016](/imferno/pr-212/reference/requirements/st2067-2#2016) | 89 / 123+ ST 2067-5:2013 43 / 65 | 4 / 5 | 13 |
| [2020](/imferno/pr-212/reference/requirements/st2067-2#2020) | 89 / 121+ ST 2067-5:2020 47 / 68 | 5 / 6 | 12 |
| [ST 2067-3](/imferno/pr-212/reference/requirements/st2067-3) | Composition Playlist | [2013](/imferno/pr-212/reference/requirements/st2067-3#2013) | 38 / 49 | 0 / 1 | 21 |
| [2016](/imferno/pr-212/reference/requirements/st2067-3#2016) | 40 / 50 | 0 / 1 | 21 |
| [2020](/imferno/pr-212/reference/requirements/st2067-3#2020) | 42 / 51 | 0 / 1 | 22 |
| [ST 2067-5](/imferno/pr-212/reference/requirements/st2067-5) | Essence Component | [2013](/imferno/pr-212/reference/requirements/st2067-5#2013) | 43 / 65 | 5 / 5 | 3 |
| [2020](/imferno/pr-212/reference/requirements/st2067-5#2020) | 47 / 68 | 5 / 5 | 3 |
| [ST 2067-9](/imferno/pr-212/reference/requirements/st2067-9) | Sidecar Composition Map | [2018](/imferno/pr-212/reference/requirements/st2067-9#2018) | 13 / 14 | — | 7 |
| [ST 2067-20](/imferno/pr-212/reference/requirements/st2067-20) | Application #2 | [2013](/imferno/pr-212/reference/requirements/st2067-20#2013) | 43 / 62+ ST 2067-2:2013 65 / 95 | — | 6 |
| [2016](/imferno/pr-212/reference/requirements/st2067-20#2016) | 44 / 62+ ST 2067-2:2016 89 / 123 | — | 6 |
| [ST 2067-21](/imferno/pr-212/reference/requirements/st2067-21) | Application #2E | [2014](/imferno/pr-212/reference/requirements/st2067-21#2014) | 5 / 6+ ST 2067-20:2013 42 / 61 | — | 0 |
| [2016](/imferno/pr-212/reference/requirements/st2067-21#2016) | 11 / 16+ ST 2067-20:2016 42 / 59 | 1 / 1 | 6 |
| [2020](/imferno/pr-212/reference/requirements/st2067-21#2020) | 49 / 70+ ST 2067-2:2020 89 / 121 | 1 / 1 | 12 |
| [2023](/imferno/pr-212/reference/requirements/st2067-21#2023) | 50 / 91+ ST 2067-2:2020 89 / 121 | 2 / 2 | 12 |
| [2026](/imferno/pr-212/reference/requirements/st2067-21#2026) | 49 / 90+ ST 2067-2:2020 89 / 121 | 2 / 3 | 12 |
| [ST 2067-50](/imferno/pr-212/reference/requirements/st2067-50) | Application #5 ACES | [2018](/imferno/pr-212/reference/requirements/st2067-50#2018) | 30 / 47+ ST 2067-2:2016 89 / 123+ ST 2065-5:2016 31 / 45 | — | 7 |
| [ST 2067-201](/imferno/pr-212/reference/requirements/st2067-201) | Immersive Audio Bitstream Level 0 Plug-in | [2019](/imferno/pr-212/reference/requirements/st2067-201#2019) | 19 / 37 | 6 / 6 | 3 |
| [2021](/imferno/pr-212/reference/requirements/st2067-201#2021) | 18 / 36 | 6 / 6 | 3 |
| [2026](/imferno/pr-212/reference/requirements/st2067-201#2026) | 19 / 41 | 6 / 8 | 3 |
| [ST 2067-202](/imferno/pr-212/reference/requirements/st2067-202) | Isochronous Stream of XML Documents (ISXD) Plug-in | [2023](/imferno/pr-212/reference/requirements/st2067-202#2023) | 14 / 31 | — | 0 |
| [ST 2067-203](/imferno/pr-212/reference/requirements/st2067-203) | Audio with Frame-based S-ADM Metadata Plug-in | [2023](/imferno/pr-212/reference/requirements/st2067-203#2023) | 31 / 54 | 6 / 8 | 2 |
| [ST 2067-204](/imferno/pr-212/reference/requirements/st2067-204) | Audio with ADM Metadata Plug-in | [2026-05](/imferno/pr-212/reference/requirements/st2067-204#2026-05) | 16 / 39 | 0 / 6 | 2 |
| [ST 2067-100](/imferno/pr-212/reference/requirements/st2067-100) | Output Profile List | 2014 | Partial |
| [ST 2067-101](/imferno/pr-212/reference/requirements/st2067-101) | Output Profile List — Common Image Definitions and Macros | 2014, 2018 | Partial |
| [ST 2067-102](/imferno/pr-212/reference/requirements/st2067-102) | Common Image Pixel Color Schemes | 2014, 2017, 2022 | Partial |
| [ST 2067-103](/imferno/pr-212/reference/requirements/st2067-103) | Output Profile List — Common Audio Definition and Macros | 2014, 2021 | Partial |
| [ST 429-9](/imferno/pr-212/reference/requirements/st429-9) | D-Cinema Packaging — Asset Mapping and File Segmentation | [2014](/imferno/pr-212/reference/requirements/st429-9#2014) | 18 / 21 | 1 / 1 | 0 |
| [ST 429-8](/imferno/pr-212/reference/requirements/st429-8) | D-Cinema Packaging — Packing List | [2007](/imferno/pr-212/reference/requirements/st429-8#2007) | 26 / 26 | — | 4 |
| [ST 430-2](/imferno/pr-212/reference/requirements/st430-2) | D-Cinema Operations — Digital Certificate | 2006, 2017 | Partial |
| [ST 429-6](/imferno/pr-212/reference/requirements/st429-6) | D-Cinema Packaging — MXF Track File Essence Encryption | 2006 | Partial |
| [ST 382](/imferno/pr-212/reference/requirements/st382) | Material Exchange Format — Mapping AES3 and Broadcast Wave Audio into the MXF Generic Container | 2007 | Partial |
| [ST 2067-8](/imferno/pr-212/reference/requirements/st2067-8) | Common Audio Labels | 2013 | Partial |
| [W3C IMSC1](/imferno/pr-212/reference/requirements/w3c-imsc1) | TTML Profiles for Internet Media Subtitles and Captions (1.0 for ST 2067-2:2016, 1.1 for 2020) | — | Partial |
| [ST 377-1](/imferno/pr-212/reference/requirements/st377-1) | Material Exchange Format (MXF) — File Format Specification | 2011, 2019 | Partial |
| [ST 377-4](/imferno/pr-212/reference/requirements/st377-4) | MXF Multichannel Audio Labeling Framework | 2012, 2021 | Partial |
| [ST 377-41](/imferno/pr-212/reference/requirements/st377-41) | MXF Multichannel Audio Controlled Vocabulary: Content Property Values | — | Not checked |
| [ST 379-2](/imferno/pr-212/reference/requirements/st379-2) | MXF Constrained Generic Container | — | Not checked |
| [ST 422](/imferno/pr-212/reference/requirements/st422) | Mapping JPEG 2000 Codestreams into the MXF Generic Container | — | Not checked |
| [ST 2065-5](/imferno/pr-212/reference/requirements/st2065-5) | Material Exchange Format — Mapping ACES Image Sequences into the MXF Generic Container | [2016](/imferno/pr-212/reference/requirements/st2065-5#2016) | 31 / 45 | — | 0 |

If imferno is useful to your workflow, consider [sponsoring the project](https://github.com/sponsors/jpwesselink).

