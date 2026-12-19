# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [4.0.0](https://github.com/jpwesselink/imferno/compare/imferno-core-v3.0.1...imferno-core-v4.0.0) - 2026-12-19

### Added

- [**breaking**] camelCase field names in the Node and WASM packages
- *(napi)* hash in parallel like the CLI; async variants of the disk entry points
- *(report)* say when content was not validated (H8); tolerate vendor ExtensionSequence
- *(diagnostics)* IMFERNO:Package/EditionPinned announces every pinned edition
- *(validation)* one pin for everything — --core-spec pins the editions it cites
- *(diagnostics)* IMFERNO:Package/EditionConflict for namespace-vs-evidence contradictions
- *(validation)* [**breaking**] bounce CPLs that are not IMF Composition Playlists
- *(mxf)* [**breaking**] ST 377-1:2019 and ST 377-4:2021 editions, chosen from the dated references
- *(validation)* [**breaking**] ST 2067-3:2020 as its own edition, chosen and announced per CPL
- SARIF 2.1.0 output (core, CLI --format sarif, NAPI/WASM toSarif)
- *(core)* [**breaking**] report every finding from the rule tables, per edition
- *(core)* per-edition rule model and rule tables
- *(validation)* give SegmentDuration mismatches in edit units
- *(validation)* name the Segment by Id in SegmentDuration findings
- *(package)* require the Asset Map file to be named ASSETMAP.xml
- *(package)* report a CPL whose Id differs from its AssetMap asset Id
- *(bindings)* formatReport accepts the ValidationResult from validate()
- *(core)* JSON Schema for the full parsed package and ValidationResult
- *(validation)* report CPLs whose application profile was not validated
- *(assetmap)* check ST 429-9:2014 Annex A.2 path rules on disk
- *(mxf)* require Duration on Timeline Track structural components
- *(validation)* check APP2.HT.IRV parameter B limits (ST 2067-21:2026)
- *(validation)* validate each ST 2067-21 edition against its own text
- *(validation)* audit P3 batch — IAB §5.10.2/Annex C.2/§6.2 and ISXD §6/§9.3 gap rules, font/otf (AUDIT-18, AUDIT-21, AUDIT-13 partial)
- *(xsd)* emit Info notice when the schema pre-pass is skipped + e2e PatternInvalid pin

### Fixed

- *(cpl)* don't crash on a zero Edit Rate in the segment duration check
- *(validation)* edition pins narrow each other, app pins keep plug-ins, per-track-file editions (review theme 11) ([#124](https://github.com/jpwesselink/imferno/pull/124))
- *(validation)* edit rates and Track File identity (review theme 9)
- *(cpl)* CplUnparseable clears is_fully_validated; hostile ExtensionProperties tests
- *(isxd,iab)* cite the SHALL each Essence Container finding enforces
- *(cpl)* review follow-up for PR #121 (CplUnparseable Warning, order-tolerant ExtensionProperties, non-IMF roots)
- *(cpl)* an unreadable CPL fails the package; IAB ESF symbols; ST 2067-2 §6.1 ApplicationIdentification (review theme 8)
- *(iab, isxd)* container UL, ConformsToSpecifications, homogeneous essence (review theme 12)
- *(package)* gate AssetMapFileName for 2013; MXF single open; no-follow top-level reads
- *(package)* review follow-up for PR #120 (FIFO, containment re-check, edition gating)
- *(package)* never follow a symbolic link out of the package root
- *(package)* load and check Asset Map documents (H12-H17, H19, M25, M28)
- *(scm)* apply ST 2067-9 §5 only to the associated Compositions (M17)
- *(scm)* check sidecar assets against the IMP's Packing List (K9)
- *(package)* compare multi-PKL hashes only within one HashAlgorithm (K8)
- *(cpl)* check SourceEncoding and TrackFileId per eye of a stereo resource
- *(xsd)* validate islands in linear time with original positions (PR #118 review)
- review follow-ups for CLI settings (load hint, null options, EPIPE)
- *(app2e)* fold in review nits on the App #2E image checks
- *(xsd)* label XSD findings with the resolved CPL edition and the schema clause (L7, A7-10)
- *(xsd)* accept xs:anyURI values that contain a space (H46, A7-2)
- *(cpl)* report a TrackFileResource without SourceEncoding (H31, A2-7)
- *(xsd)* check Core Constraints sequences and App #2E MaxCLL/MaxFALL (H11 A7-8, M4 A4b-6)
- say when disk checks cannot run; null is "not set" for every option
- *(package)* hold the Asset Map and Volume Index against ST 429-9 §11 (H10, A7-5)
- *(package)* run the PKL, SCM and OPL schemas on every loaded document (H9)
- *(xsd)* resolve xmldsig components so signed documents validate (K12, A7-1)
- *(app2e)* check the remaining App #2E image SHALLs (H7, H40-H45, L5)
- *(cpl)* keep Extension Sequences; cover ISXD and Marker sequences per kind
- [**breaking**] CLI settings, exit codes and API options do what they say (review theme 3)
- *(app2e)* absent VerticalSubsampling is not an error (K11, A4a-2)
- *(app2e)* accept interlaced SampleRate at the field rate (K10, A4a-1)
- *(parsers)* a UL with a multi-byte character is invalid, not a panic
- *(diagnostics)* PinNotApplied once per package, for Core Constraints app URIs; assumed IAB on MXF
- *(validation)* a Core Constraints URI in ApplicationIdentification is evidence; pin sources named
- *(validation)* a core validator's own edition is evidence, not a pin; review follow-ups
- *(diagnostics)* edition notices and ContentKindUnknown lead with one plain sentence
- *(validation)* canonical raw Resource form resolves namespaces, CDATA and references
- *(catalogue)* NotImfCompositionPlaylist rests on the shall sentences
- *(validation)* the IAB validator from get_validator chooses its edition per CPL
- *(mxf)* assumed ST 2067-2 editions are not evidence for the MXF editions
- *(validation)* an edition fixed by the namespace stays determined when evidence contradicts it
- *(validation)* the IAB edition follows the dated ST 2067-2 references
- *(mxf)* MXF editions from the referencing CPLs; MXF checks take their edition
- *(validation)* judge 2020 'identical' Resources on their raw XML
- *(package)* only Packing List namespaces name the package edition
- *(catalogue)* [**breaking**] MarkerLabelUnknown is shall/Error in every ST 2067-3 edition
- *(mxf)* read the "ST 377-4:2011" citation of ST 2067-2:2013/2016 as ST 377-4:2012
- *(validation)* the ST 2067-3 edition follows the dated ST 2067-2 and ST 2067-201 references
- *(validation)* [**breaking**] resolve the IAB plug-in edition like every other edition
- *(validation)* announce evidence that contradicts the namespace's edition
- *(validation)* [**breaking**] one edition resolution for the package and every CPL
- *(validation)* resolve the ApplicationIdentification namespace with a namespace-aware parser
- *(catalogue)* EssenceDescriptorList description cites §6.8, not §6.4.2
- *(catalogue)* ST 2067-2:2016 UnresolvedUuid cites only 2016 §8.3
- *(validation)* use the same core-edition choice in the configurable registry
- *(catalogue)* ground TimedTextMappingKindNot0x13 in ST 429-5 Annex A
- *(validation)* require the EssenceDescriptorList for ST 2067-2:2013 too
- *(validation)* allow EntryPoint == IntrinsicDuration
- *(catalogue)* remove IMFERNO/IntrinsicDurationZero and CompositionTimecodeRateMismatch
- *(catalogue)* ContentKindUnknown is an Error in every edition
- *(timed-text)* accept superset profile designators under ST 2067-2:2020
- *(catalogue)* describe the Table H.3 should-limit on HtIrvParameterBRecommended
- *(catalogue)* correct three strengths found in review
- *(validation)* re-emit ResourceList, ContentTitle and required-track rules
- *(mxf)* check the OP1a qualifier bits per ST 2067-5 §5.2.1
- *(catalogue)* verify ST 2067-21 clauses and strength per edition
- *(catalogue)* verify ST 2067-2 clauses and strength per edition
- *(catalogue)* verify ST 2067-201 clauses and strength per edition
- *(catalogue)* verify ST 2067-202 clauses and strength
- *(catalogue)* verify ST 2067-9 clauses and strength
- *(catalogue)* verify ST 377-4 clauses and strength
- *(catalogue)* verify ST 377-1 clauses and strength
- *(catalogue)* verify ST 429-9 clauses and strength
- *(catalogue)* verify ST 429-8 clauses and strength
- *(catalogue)* verify ST 2067-3 clauses and strength per edition
- 2013 Packing List Size/Hash under ST 429-8; announce the ST 429-9 edition
- package edition, 2013 delivery rules, verified rows, rule warnings, SARIF paths
- *(validation)* edition-exact CplIdAssetMapMismatch codes
- *(validation)* one DigitalSignature notice per package, signed CPLs only
- *(package)* report unlisted files also with --skip-disk-checks, as Info
- *(validation)* allow SourceDuration 0 on a Resource
- *(core)* drop the Tsify derive merged in from main
- *(package)* allow ".." in AssetMap paths that stay inside the package
- *(validation)* warn when ApplicationIdentification lists only plug-ins
- *(package)* no TrackFileNotInPackage for track files listed in a PKL
- *(validation)* require canonical URN form for ISXD DataEssenceCoding
- *(assetmap)* run ST 429-9 Annex A.2 path rules for every input
- *(assetmap)* name every offending path character once per path
- *(package)* report CPL track files outside the package as info
- *(validation)* compute App #2E segment duration per ST 2067-3
- *(validation)* ignore the UL version byte for ISXD DataEssenceCoding
- *(validation)* pin HT MAGB_P mapping to ITU-T T.814 Table 4
- *(validation)* describe J2KExtendedCapabilities as required for HTJ2K
- *(validation)* drop non-ST 2067-21 rules from the App #2E 2023 code set
- *(validation)* accept the 8K JPEG 2000 IMF profiles under ST 2067-21:2026
- *(validation)* stop the IAB and ISXD plug-ins from running App #2E 2023 rules
- *(cpl)* compare ContentKind text exactly, without trimming whitespace
- *(mxf)* reject partition pack lengths that run past end of file before reading
- *(mxf)* use the ST 377-1 Table 29 RIP key and parse the RIP locally
- *(mxf)* check the RIP key and bound its length before reading it
- *(mxf)* apply the partition pack size cap only to untrusted offsets
- *(validation)* reject COLOR.8 under the App2E 2020 validator
- *(mxf)* check the partition pack key before reading a value at a footer offset
- *(cpl)* do not flag an absent ContentKind
- *(validation)* cap Y'C'BC'R image frames at 3840x2160 in App2E
- *(validation)* flag missing ApplicationIdentification when ExtensionProperties is absent
- *(mxf)* locate the footer reliably before flagging an open header partition
- *(cpl)* match ContentKind against Table 3 / Table 4 case-sensitively
- *(validation)* align App2E frame rates with Table 3
- *(validation)* check App2E image frame size against Table 3 ranges
- *(validation)* enforce the Table 3 interlaced column for SeparateFields in App2E
- *(validation)* derive App2E image frame height from StoredHeight per Table 9
- *(validation)* accept ApplicationIdentification lists that include the App2E URI (ST 2067-21 §7.1)
- *(scm)* lower CplNotFound to a warning (ST 2067-9:2018 §8)
- *(iab)* drop ChannelCountNotZero from the ST 2067-201:2021 catalogue
- *(mxf)* only flag an open header partition when the MXF file is open (ST 377-1 §6.2.4)
- *(validation)* lower NoCpls default severity to info (ST 2067-2:2020 §7.1)
- *(validation)* skip timed text tracks in VirtualTrackEditRate (ST 2067-2:2020 §6.3.3)
- *(validation)* allow partial soundfield groups in audio track files (ST 2067-2 §5.3.6.6)
- *(cpl)* bound marker Offset by IntrinsicDuration (ST 2067-3 §6.13)
- *(cpl)* check ContentKind against ST 2067-3 §6.1.8 Table 3 / Table 4
- *(cpl)* check marker labels against ST 2067-3 Table 19 / Table 21
- *(validation)* require 24-bit audio quantization in App2E (ST 2067-2:2020 §5.3.2.3)
- *(validation)* accept 96 kHz audio in App2E (ST 2067-2:2020 §5.3.2.2)
- *(validation)* allow interlaced FrameLayout in App2E (ST 2067-21:2023 §6.2.1.3)
- *(clippy)* apply question-mark suggestion in video_info_from_descriptor
- *(mxf)* cfg-gate iab_labeling for wasm32
- *(validation)* audit P2 batch — 9 spec-conformance findings across audio MCA, IAB, ISXD
- *(validation)* audit P1 batch — invented IAB rule, timed-text UL byte, ADM-gated Mode A
- *(audio)* skip §5.3 WAVE-PCM rules on ST 2067-201 IAB essence (AUDIT-1)
- *(validation)* register IAB/ISXD plug-ins in validator dispatch
- *(audio)* Mode A channel labeling + footer→header partition fallback

### Other

- Check the OPL macro schemas as written with the patched uppsala
- Check OPL macros against the schemas of ST 2067-101, 102 and 103
- Merge pull request #334 from jpwesselink/feat/official-xsds
- Vendor the official SMPTE schema elements and validate plug-in sequences
- Report ST 377-1 header metadata items whose length does not fit their type
- Merge pull request #330 from jpwesselink/feat/xsd-named-rules
- Report PKL and App #2E schema rules in the package's edition
- Move the docs site content from docs/docs to docs/content
- Report schema errors as named rules of the schema's standard
- Check ST 2067-21:2016 codestreams against Table 5 and Amd 7
- Use regxmllib-rs 0.3.0
- Report ST 377-1 in-file weak references and sets the Preface does not reach
- Use regxmllib-rs 0.2.3
- Report a JPEG 2000 Part 1 label over an HT-J2K codestream before 2020
- Model VisuallyImpairedText, Commentary and Karaoke Sequences
- the symbols of ST 2067-2 Table 8, matched exactly
- Keep xs:string values as written: Marker Label, MCATagSymbol, OPL macros
- RegXML text scans: linear, and names in text values are not elements
- Keep PinNotApplied from an injected CPL validator, once
- ForcedNarrativeSequence only in the 2020 namespace; empty Agency
- Merge pull request #314 from jpwesselink/fix/app2-ht-not-jpeg2000
- HT-J2K label under App #2 and App #2E 2014/2016: J2KRequired
- VOLINDEX.xml not well-formed: Info, not a warning
- TrackFileNotInPackage at its Sequence and Resource
- a case variant next to the listed file is a file of its own
- Exact edit unit counts; one finding for one fault
- Merge pull request #308 from jpwesselink/fix/timing-message-length
- Shorter TimedTextTimingNotChecked message
- Outline and finding places of header metadata the RegXML refuses
- Move to regxmllib 0.2.2; report a set two Strong References name
- Move to regxmllib 0.2.1, drop the uuid js workaround
- parse the RIP with smpte-mxf
- Move to regxmllib 0.2.0
- Check a 1.0 conformance claim as IMSC 1.0, resolve region styles after the head
- Accept a region extent from a style under IMSC 1.1, check lone 1.0 designators as 1.1
- Merge pull request #289 from jpwesselink/chore/third-party-notices
- Ship the third-party notices with the CLI crate too
- Ship licence notices for the third-party files imferno compiles in
- Derive the IMF PKL row from ST 429-8, check drop-frame under 2013/2016
- Check SMPTE-TT timed text under ST 2067-2:2013
- Derive the IMSC rows of ST 2067-2, check PNG chunk fields, read 2013 timing by TTML 1.0
- Check drop-frame start addresses and find encryption from the essence
- Validate a TTML timed text document on its own
- Check the SCM Signer's X509Data and the Asset Map folder name on Windows
- Ship no Unicode or CLDR data: imferno-core is MIT only again
- Check that IMSC timed text documents are valid TTML
- Read the timed text document once and add a TTML document model
- Run the IMSC1 Hypothetical Render Model and check the Annex B character sets
- Build IMSC1 intermediate synchronic documents
- Work out IMSC1 computed styles and region geometry
- Check the IMSC1 vocabulary: Image Profile features, profile signalling, altText, image
- Check ACES PNG Target Frames as whole PNG files
- Evaluate timed text timing as TTML active intervals
- Check timed text images as whole PNG files
- Warn when a System Item timecode has no File Package timecode track
- Check ST 429-5 Generic Stream partitions and ST 436-1 ANC data
- Keep the IAB Virtual Track message short; file names go in the detail
- Check audio labels, Wave audio, JPEG 2000 Track Files and encryption labels
- Check IMSC 1.0 and 1.1 attributes, units and profile limits
- Group the standards table and show partly checked requirements
- Check MXF KLV items and index tables against ST 377-1
- Check MXF header metadata against ST 377-1
- Check the partition packs of MXF files against ST 377-1
- Report timed text that is not well-formed XML, and check its PNG images
- Requirement list for ST 377-1, edition-exact amended 2011
- Requirement lists for ST 429-6, ST 430-2 and IMSC 1
- Requirement lists for ST 2067-8, ST 382 and ST 377-4
- Validate one document on its own, and one validate API across CLI, Rust and JS
- OPL lists: Handle uniqueness is partly checked, Image Scale takes reference images
- Requirement lists for the OPL standards ST 2067-100 to ST 2067-103
- Read the fields of every IAB bed and object definition
- Check the sub-elements of every IAB frame
- Check IAB frames against the index, the duration and the Virtual Track
- Read the ST 2067-201:2019 bitstream references as 2021 corrected them
- Readable encrypted IAB files are checked; warnings not called recommendations
- Check MXF files against the ST 377 editions their specs cite
- Merge remote-tracking branch 'origin/main' into worktree-agent-a314fd928abe6742a
- Read the header of every IA frame of an IAB Track File
- Merge pull request #246 from jpwesselink/feat/st2067-201-label-framework
- ST 2067-201:2026 5.10.1 is partly covered
- ST 2067-201 label rules, MCA Use Class pairing, one ConformsToSpecifications
- Merge pull request #245 from jpwesselink/feat/st2067-2-document-warnings
- Issuer name form per edition; images count as used languages
- ST 2067-2 document Warnings; derived requirements follow chains
- MaxCLL repeats on the Main Image; no rate check without FrameLayout
- ST 2067-21 operating levels, odd interlaced lines, repeated MaxCLL
- Playground card: the browser reads JPEG 2000 frame headers
- Merge remote-tracking branch 'origin/main' into worktree-agent-a1f448a1144d112b6
- Check the picture descriptor class; bound what frame reading keeps
- Read the JPEG 2000 codestream of every frame
- Shorter messages and an accurate playground card
- P1 and I1 wrapping are partly covered
- ST 2067-21 header and sampling checks
- Interlaced pictures carry the field rate as Sample Rate
- Essence container label against the File Descriptor
- Review follow-ups: ST 377-1 cases fire alone, JPEG 2000 wrapping
- Merge remote-tracking branch 'origin/main' into feat/open-rules-st377-1
- ST 377-1: a sample package or a reason for every open rule
- Review follow-ups: requirement and rule texts, package-edit names
- ST 429-9: a sample package or a reason for every open rule
- Rsiz bit 14 per edition, components counted from one
- JPEG 2000 profile checks on the codestream (ISO/IEC 15444-1)
- Merge pull request #232 from jpwesselink/chore/neutral-open-questions
- Name open interpretation questions as such in rule texts and comments
- Codestream checks: name what was not read, fix parser edge cases
- JPEG 2000 codestream checks for App #2 and #2E
- Report order: codec lists sorted, docs name the composition step and the caller
- Deterministic report order
- Merge pull request #229 from jpwesselink/fix/local-core-tests
- imferno-core tests pass locally, and MXF-based tests fail in CI when their file is missing
- Encrypted essence notice: stable order, a short message
- Encrypted essence: the package is not fully validated
- Drop the encrypted IAB preset; note the Source Key on DataItemNotSingleElement
- Encrypted IAB and ISXD Track Files: check the element the triplet holds
- ST 2067-201:2026: one IAB Sound Element in the file, as in 2019 and 2021
- Review fixes: VBI case, MPEG PES label, strong reference targets, two new rules
- ST 2067-5 cases break one rule only; check the clauses they also broke
- ST 2067-5: a sample package for every rule that can break alone
- Never skip a Track File silently: listed without a file, Asset Map only, timed text duration, read limits
- Version file with its original: compare descriptors across packages; no silent skips
- Merge main into feat/st2067-2-requirements
- ST 2067-2 review fixes: honest coverage, new checks, fewer false positives
- Check more of ST 2067-2: ST 428-12 labels, ANC and CDP packets, languages, sRGB
- Volume sets: VolumeCount decides, left-out folders are reported, per-chunk Length
- Multi-volume cases, hostile volume cases, docs and playground
- Read packages that span several volumes
- decide MXF or XML from the file, not the listed type
- Give every test package a README.md listed in its Packing List
- Find MXF finding offsets in the partition the conversion read
- Give MXF findings the byte offset of what they are about
- Merge branch 'main' into feat/st2067-2-complete
- Fix review findings on the ST 2067-2 batch
- MXF outline: keep numbers in range, say why parts were not read
- list the MXF files and show their outline
- Report Track Files of stereoscopic essence played as one picture
- Compare the CPL's audio descriptors only for Track Files outside the package
- Check that timed text images are PNG and fonts OpenType
- Fix findings the new ST 2067-2 sample packages exposed
- Merge pull request #206 from jpwesselink/fix/descriptor-compare-st2001
- Descriptor comparison: stricter notations, weak references by name, ObjectClass
- Merge pull request #205 from jpwesselink/feat/partial-without-mxf
- Address review: say why the files were not read, prove each notice alone
- Report a validation without the MXF files as not fully validated
- Derive the MIC key the common way; warn on other readings of ST 429-6 7.10
- Compare EssenceDescriptor notations the way ST 2001-1 allows them
- Address review: per-track crypto static-track exemption, ESV padding rule, encrypted label needs triplets
- Verify SCM signatures and accept encrypted container labels
- Builder writes S-ADM, ADM and App #5 ACES packages
- Merge branch 'main' into feat/builder-isxd-iab
- Build the descriptor comparison for WebAssembly too
- Builder writes ISXD and IAB Track Files
- Sidecar Composition Map findings name their element
- Compare CPL and Track File descriptors in linear time
- Merge remote-tracking branch 'origin/main' into feat/descriptor-compare
- Merge pull request #197 from jpwesselink/feat/builder-opl-scm
- Merge main
- ST 2067-2 §6.8: compare the whole File Descriptor structure, not a fixed item list
- Builder writes Output Profile Lists and Sidecar Composition Maps
- Docs site: an XML-only validator for the page, the MXF one for the worker
- Merge remote-tracking branch 'origin/main' into feat/browser-mxf
- A file read past its read limits reports only that it was not fully checked
- Merge pull request #195 from jpwesselink/feat/js-camelcase
- Rename keys for JS only at the boundary; keep the CLI's JSON fixed
- Read package files by random access, so the MXF checks run where there is no disk
- Keep the full path of PackingListFlagNotPkl; regenerate .d.ts; examples test timeout
- Findings point at their place; read ImageAlignmentFactor from RegXML
- outline of the rule codes page, notes per standard in Markdown, links to the beta site
- page text in MDX, generated data no longer committed
- Merge main; regenerate docs
- Read the header's FooterPartition without parsing its batch
- Merge main; regenerate docs
- MXF rule cases: sample packages for 56 descriptor and structure rules
- Finding locations: fast on big CPLs, and at the right element
- Sample packages and reasons for the open XML rules
- Findings say where: file, line and element path
- named rule profiles in the CLI rules config format
- Duplicate Id messages say which element came first
- ST 2067-202: report an ISXD Track File without a ContainerConstraintsSubDescriptor (§7.1, ST 379-2)
- Neutral interpretation notes; drop external issue links
- Review fixes: RIP and KLV length checks, hostile case expectations, recipe folders
- Merge remote-tracking branch 'origin/main' into feat/corpus-generator
- Check PreviousPartition and the RIP offsets; linear nested Asset Map search
- rules on each standard's page, shared coverage numbers, status wording
- Builder review fixes; check the index edit rate of every Track File
- Merge remote-tracking branch 'origin/main' into feat/imp-builder
- Add imferno-builder: write small IMF Track Files and packages from recipes
- Apply review fixes: SCM asset Ids per edition, whitespace before XSD patterns, package root
- ST 2067-3, ST 429-8, ST 429-9: edit rate of zero, unknown marker scopes, asset Ids, Asset Map folder name
- Encryption checks: soften descriptive ST 429-6 rows, avoid a false missing-context error
- ST 2067-2 §5.2.4, §5.3.3, §5.3.4.1, §5.3.6.6, §5.4.2 and ST 429-6: checks from the referenced texts
- ST 2067-2 §6.8: compare SubDescriptors both ways, UL values without panicking
- ST 2067-2: check the track files of image, audio and timed text Resources
- Refine the MXF header structure checks
- ST 2067-5 and ST 377-1: check the OP1a header metadata structure
- Check MXF partition and primer pack counts before the RegXML conversion
- ST 2067-5: report a missing Generation UID as a Warning
- Refuse partition and primer packs that claim more items than they hold
- ST 2067-5: honest coverage, Generation ID and DMS-1 extension checks, clearer requirement pages
- ST 2067-5: descriptive metadata schemes, audio and data wrapping, VBR audio index
- Merge remote-tracking branch 'origin/main' into feat/core-st2067-5
- Tell frame and clip wrapping per mapping; refine ST 2067-5 requirement statuses
- sidebar groups, rule codes under reference, standards page that fits a phone
- Assert the new ST 2067-5 rules fire under the 2013 edition too
- Merge remote-tracking branch 'origin/main' into feat/core-st2067-5
- Count the shim identifier as a requirement on shim documents
- Check more of ST 2067-5: element types, index placement, durations, MPEG, VBI and ANC descriptors, Generation IDs, static tracks
- Add tests that assert ten rules fire
- Add a traceability matrix: requirement to rule to test
- Recognise the ISXD essence container label; narrow what the ACES notice says was not read
- Requirement lists for ST 2067-5, ST 2067-9, ST 2067-50 and ST 2065-5; leave definitions off the requirement pages
- Check ST 2067-5 partitions, index tables and header metadata, ACES image sizes and Target Frames
- Review fixes for the plug-in checks of ST 2067-201 and ST 2067-202
- count only an element count above 1 as several elements; keep URIs out of the message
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
- Add canonical XML and XML signature verification
- expect the Path case finding on case-sensitive file systems too
- Merge the ST 2067-2, ST 2067-3, ST 429-8 and ST 429-9 coverage checks
- Bound partition and index reads, accept repeated index segments, pair timed text resources per sub-descriptor
- Bound the signature reader, apply the ST 429-8 checks to every IMF Packing List and narrow several checks to what the texts state
- Check more ST 2067-2 requirements: audio items, tracks, stereo, partitions, timed text documents
- Check more of ST 2067-3, ST 429-8 and ST 429-9
- Count the requirements of ST 2067-2, ST 2067-3, ST 429-8 and ST 429-9 and show coverage per edition
- Merge main into feat/supplemental-packages
- Report Packing Lists that disagree on an asset, resolve dependency track files through their Packing List
- Tie FillColor schemes to the crop's ST 2067-101 edition, tighten OPL handle checks
- Validate Output Profile Lists beyond the schema
- Validate supplemental packages together with their original package
- Merge branch 'main' into feat/app5-aces
- Application #5: clearer findings and notes after review
- Validate Application #5 (ACES) CPLs against ST 2067-50:2018
- Correct the public docs and generate one standards table
- Check growth, not wall-clock time, in hostile-input tests ([#131](https://github.com/jpwesselink/imferno/pull/131))
- Report an Application whose CPL format differs, and use it for the package edition when the CPL's format does not fit ([#130](https://github.com/jpwesselink/imferno/pull/130))
- Say plainly what was skipped and why in not-checked notices ([#129](https://github.com/jpwesselink/imferno/pull/129))
- Check MXF structure and timed text track files ([#126](https://github.com/jpwesselink/imferno/pull/126))
- Validate Application #2 (ST 2067-20) and apply it under App #2E 2014/2016 ([#128](https://github.com/jpwesselink/imferno/pull/128))
- Check the MXF track files of S-ADM and ADM audio ([#127](https://github.com/jpwesselink/imferno/pull/127))
- Check S-ADM and ADM audio in the CPL (ST 2067-203, ST 2067-204) ([#77](https://github.com/jpwesselink/imferno/pull/77))
- Make validation findings readable: short message first, details after ([#125](https://github.com/jpwesselink/imferno/pull/125))
- Merge branch 'main' into fix/review-editrate-identity
- Address PR #123 review: lenient ReferenceImageEditRate, no PKL Id check
- Merge origin/main into fix/review-editrate-identity
- Merge branch 'main' into fix/review-cpl-parse-appid
- Merge origin/main into fix/review-cpl-parse-appid
- Merge branch 'main' into fix/review-iab-isxd
- Address PR #115 third review: linear-time Sequence scan, byte columns for XSD offsets
- Address PR #115 second review: SequenceType by namespace, parse failures not validated, recovered references only suppress
- Merge remote-tracking branch 'origin/main' into fix/review-iab-isxd
- Merge remote-tracking branch 'origin/main' into fix/review-cpl-parse-appid
- Merge origin/main ([#120](https://github.com/jpwesselink/imferno/pull/120)) into fix/review-extension-sequences
- Address PR #115 review: unreadable Extension Sequences, suppressed notices, --require-full-validation
- Merge origin/main into fix/review-package-loading
- Merge origin/main ([#119](https://github.com/jpwesselink/imferno/pull/119)) into fix/review-extension-sequences
- Merge origin/main into fix/review-extension-sequences
- Address PR #119 review: Resource Hash digests per algorithm, one report per cause
- Merge origin/main into fix/review-cpl-core
- Merge origin/main into fix/review-cpl-core
- Merge branch 'main' into fix/review-xsd-xmldsig
- Check the CPL Resource Hash against the track file (review M10)
- Check the remaining ST 2067-3 CPL SHALLs (review theme 7)
- Count RepeatCount in SegmentDurationIntegerEditUnits (review K7)
- Merge branch 'main' into fix/review-cli-settings
- Merge remote-tracking branch 'origin/main' into fix/review-xsd-xmldsig
- Merge pull request #116 from jpwesselink/fix/review-app2e-image
- Ignore UL version byte when comparing MCA labels across reels
- Read MCA labels per sub-descriptor set (review theme 1)
- Merge branch 'main' into fix/fuzz-parse-xml-crash
- *(deps)* replace unmaintained chrono with jiff (RUSTSEC-2026-0543)
- *(validation)* one function per edition choice, taking Option<CorePin>
- *(catalogue)* fix the SoundfieldChannelCount example
- regenerate catalogue artefacts from the rule tables
- Merge remote-tracking branch 'origin/main' into fix/real-world-findings
- *(validation)* pin DanglingEssenceDescriptor for zero-length resources
- Merge remote-tracking branch 'origin/main' into fix/napi-typescript-types
- *(core)* cargo fmt
- *(wasm)* drop the raw wasm export and the Tsify declarations
- *(assetmap)* pin that empty path segments are not flagged
- *(assetmap)* cite the ST 2067-2 HTTP Map Profile per edition
- *(validation)* record HTREV parameter B as not checked
- *(validation)* hand-check App #2E segment duration cases
- *(validation)* note open SMPTE issues on affected rules
- *(validation)* drop redundant rebinding in interlaced FrameLayout test
- *(validation)* pin J2K-HT-Not-Allowed to the App2E 2020 validator
- Merge pull request #94 from jpwesselink/chore/uppsala-0.12
- *(deps)* uppsala 0.12, inline dcml types into primary schemas
- *(deps)* bump thiserror 2, strum 0.28, quick-xml 0.42, sha1/sha2 0.11, criterion 0.8
- remove Astro leftovers and internal notes, fix codes page generator
- Merge branch 'main' into feat/fraunhofer-corpus-end-to-end
- Merge branch 'main' into feat/fraunhofer-corpus-end-to-end
- Merge branch 'main' into fix/register-iab-isxd-plugins
- *(deps)* quick-xml 0.31 → 0.41 (RUSTSEC-2026-0194/-0195)
- refresh stale "MXF header partition only" claim

### Added

- Validate one document on its own: `validate_document(xml, options)` tells an Asset Map, Packing List, CPL, Volume Index, Output Profile List or Sidecar Composition Map from its root element; `validate_assetmap`, `validate_pkl`, `validate_cpl`, `validate_volindex`, `validate_opl` and `validate_scm` take one type, and `validate_document_named` takes a file name and an optional type. The result is a `ValidationResult` whose package holds just that document, with `document` naming its kind and file. Its schema and its own rules are checked; the checks that need the rest of the package are not. A document of no known type is a `ParseError` finding; a document of another type than the one asked for is validated as that type, with an `IMFERNO:Package/DocumentTypeMismatch` error.
- `IMFERNO:Package/PackageChecksNotRun` (info): one document was validated on its own. It clears `is_fully_validated`, also when switched off.

### Changed

- [**breaking**] `package::validate` is now `validate_package`, `package::validate_parallel` is now `validate_package_parallel`. No aliases.

### Removed

- [**breaking**] `build_report`, `build_report_parallel`, `format_report` and the `ImfReport` type (deprecated since 2.3.0), with `CplReport`, `PackageSummary` and the other types only it used. Use `validate_package` and `format_validation_result`. `format_json_report` takes a `ValidationResult` only.

## [3.0.1](https://github.com/jpwesselink/imferno/compare/imferno-core-v3.0.0...imferno-core-v3.0.1) - 2026-06-19

### Fixed

- *(audio)* skip ST 2067-2 §5.3 WAVE-PCM rules on ST 2067-203 SADM/MGA tracks

## [2.4.1](https://github.com/jpwesselink/imferno/compare/imferno-core-v2.4.0...imferno-core-v2.4.1) - 2026-05-18

### Fixed

- *(core)* add migration example to ImfReport deprecation docs

## [2.4.0](https://github.com/jpwesselink/imferno/compare/imferno-core-v2.3.0...imferno-core-v2.4.0) - 2026-05-11

### Added

- hash verification on by default, per-file output, CPL location enrichment

### Fixed

- allow(deprecated) on test using build_report

### Other

- deprecate ImfReport, build_report(), and format_report()
- Merge pull request #46 from jpwesselink/feat/cli-hash-default-and-cpl-location
- rustfmt

## [2.1.0](https://github.com/jpwesselink/imferno/compare/imferno-core-v2.0.0...imferno-core-v2.1.0) - 2026-04-29

### Added

- *(storage)* introduce Storage trait and unified read() entry point ([#35](https://github.com/jpwesselink/imferno/pull/35))
- inline media info on track lines, show resource IDs
- show video/audio media info in CLI summary output
- add --rule CLI flag for inline severity overrides
- add read_s3() behind aws-s3 feature flag
- consistent camelCase serde naming for all public structs
- sort smallest files first, add --hash-concurrency flag
- multi-line per-file progress display for parallel hash verification
- live fire gradient progress bar during parallel hash verification
- parallel file hashing with tokio (8 concurrent files)
- streaming hash with per-MB progress — no more frozen progress bar
- progress indicator with chromakopia gradient for hash verification
- format_validation_result with text, markdown, and CSV output
- add validate() as primary API — returns { package, validation }
- expose full Imferno struct through WASM and NAPI
- add channel count and soundfield info to sequences
- add language tags to sequence report output
- barrel re-export validation codes and add usage docs ([#16](https://github.com/jpwesselink/imferno/pull/16))

### Fixed

- UnlistedEssence now detects all unlisted files, not just MXF
- replace unreachable!() in Imferno::empty() with direct struct construction
- review fixes ([#32](https://github.com/jpwesselink/imferno/pull/32))
- remove debug dump test that triggered clippy in CI
- plural serde renames + Tailwind CSS + contentTitle parsing
- use plural names for Vec fields in WASM serde output
- clippy — use &Path instead of &PathBuf in serialize_path
- pass language field through playground mapping + add test
- type safety, deduplication and encapsulation fixes

### Other

- *(clippy)* silence rust-1.95 lints surfaced after CI toolchain bump ([#36](https://github.com/jpwesselink/imferno/pull/36))
- rustfmt
- cargo fmt
- apply cargo fmt
- update all documentation for v2 API
- apply cargo fmt
- add tests for security fixes, new APIs, and serde round-trips

### Security

- fix path traversal and integer overflow vulnerabilities

### Added

- `storage` module exposing a `Storage` trait that abstracts package I/O.
- `FsStorage` (always available) and `S3Storage` (behind `aws-s3` feature) implementations.
- `StorageUri` parser supporting `file://`, `s3://`, and bare-path inputs.
- `package::read(uri, &dyn Storage)` as the unified trait-based entry point.
- `package::read_xml_files` (canonical name; `read` is the public alias).
- New CLI input forms: `imferno validate file://path`, `imferno validate /path`, and (with `--features aws-s3`) `imferno validate s3://bucket/prefix/`.
- New NAPI exports: `validateUri` and `buildReportFromUri`.

### Changed

- `package::read_dir` now delegates to `FsStorage` internally. Public signature and behavior unchanged.
- `package::read_s3` now delegates to `S3Storage` internally. Public signature and behavior unchanged.

## [2.0.0](https://github.com/jpwesselink/imferno/compare/imferno-core-v1.1.0...imferno-core-v2.0.0) - 2026-03-04

### Added

- [**breaking**] document v2 API entry points ([#13](https://github.com/jpwesselink/imferno/pull/13))
- unified buildReport API, timeline sequences, and docs playground overhaul
- typed validation code constants for Rust and TypeScript

### Fixed

- update WASM tests and wrapper for buildReport API ([#9](https://github.com/jpwesselink/imferno/pull/9))

### Other

- bump version references to 1.1.0

## [1.0.1](https://github.com/jpwesselink/imferno/compare/imferno-core-v1.0.0...imferno-core-v1.0.1) - 2026-03-02

### Other

- severity values, export subcommand and test data instructions
- update documentation and fix consistency issues

## [1.0.0] - 2026-02-28

### Added

- unified `validate()` API for full IMF package validation
- `ValidationOptions.core_spec` and `app_specs` for spec version selection
- `ValidationOptions.skip_disk_checks` for XML-only validation
- `@imferno/node` native Node.js bindings via napi-rs
- `@imferno/schema` JSON Schema package for all IMF types
- ST 2067-202:2022 ISXD Plug-in support

### Changed

- stable release of all parsing and validation APIs

## [0.1.4](https://github.com/jpwesselink/imferno/compare/imferno-core-v0.1.3...imferno-core-v0.1.4) - 2026-02-27

### Fixed

- resolve all clippy warnings across workspace

### Other

- add validation code snapshot and stability tests

## [0.1.3](https://github.com/jpwesselink/imferno/compare/imferno-core-v0.1.2...imferno-core-v0.1.3) - 2026-02-27

### Other

- update README and docs for @imferno npm ecosystem

## [0.1.2](https://github.com/jpwesselink/imferno/compare/imferno-core-v0.1.1...imferno-core-v0.1.2) - 2026-02-27

### Added

- add @imferno/schema npm package with JSON Schema generation
- add JSON Schema support via schemars for all IMF types

## [0.1.1](https://github.com/jpwesselink/imferno/compare/imferno-core-v0.1.0...imferno-core-v0.1.1) - 2026-02-27

### Fixed

- add readme to crates, fix npm publish trigger

## [0.1.0](https://github.com/jpwesselink/imferno/releases/tag/imferno-core-v0.1.0) - 2026-02-27

### Added

- initial release of imferno-core, imferno, and imferno-wasm
