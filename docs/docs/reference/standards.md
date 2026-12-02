---
title: Standards Coverage
description: Which SMPTE standards imferno checks, which editions, and what is not checked.
---

Each row lists the editions imferno validates against (taken from the rule
catalogue) and what is and is not checked. **Partial** means some
requirements of the standard are not checked; no standard is checked
completely. For the standards with a full list of requirements the Status
column gives, per edition, how many requirements are checked (see
[Requirement coverage](#requirement-coverage)). The rules themselves, per
edition and clause, are listed under [Validation Codes](/guide/codes).

| Standard | Title | Editions | Status | Checked and not checked |
|---|---|---|---|---|
| ST 2067-2 | Interoperable Master Format — Core Constraints | 2013, 2016, 2020 | 2013: 65 of 95 checkable covered · 10 not machine-checkable<br />2016: 86 of 123 checkable covered · 10 not machine-checkable<br />2020: 86 of 121 checkable covered · 10 not machine-checkable | Checked: UUIDs and XML character encoding (§4); Track Files: operational pattern, Package UID, body partition spacing and index placement, image frame integrity, audio, timed text and ancillary data descriptors and labels, the timed text document (§5.1–§5.5); Composition constraints (§6.1–§6.5, §6.7, §6.8); packaging, Packing List and ingest (§7, §8.3, the IMF Packing List annex), a supplemental package together with the package holding its Track Files (--with). The CPL signature is verified (§6.9): its form, the certificate chain in KeyInfo and each X509IssuerSerial; the signer's certificates are checked against the ST 430-2 profile (§6.10, §7.3). A verified signature shows that the document is unchanged and its certificates are consistent; it does not show that the signer is trusted. Not checked: the remaining shim parameters (§5.1.2), the ANC packets of Ancillary Data and CDP Track Files (§5.5, §5.6). Not machine-checkable: the parts of ST 430-2 that need more than the certificates in KeyInfo (§6.10, §7.3: trusted roots, revocation, uniqueness). Clause numbers of the 2020 edition. [All requirements](/reference/requirements/st2067-2). |
| ST 2067-3 | Interoperable Master Format — Composition Playlist | 2013, 2016, 2020 | 2013: 36 of 47 checkable covered · 21 not machine-checkable<br />2016: 38 of 48 checkable covered · 21 not machine-checkable<br />2020: 40 of 49 checkable covered · 22 not machine-checkable | Checked: the CPL document against its schema and the Clause 6 and 7 constraints: identifiers, Segments, Sequences and Resources, durations and entry points, Markers, ContentVersion, Locale, EssenceDescriptor references, Resource hashes; UTF-8 encoding (§5.2), the composition timecode rate and start address (§6.2, §6.3), the Signer form (§6.1.17), the digital signature (§6.1.17, §6.1.18: digest, RSA signature value, the Signer naming the signing certificate), KeyId for Track Files whose header declares encryption (§6.12.3). Not checked: which digest a 2013 Resource Hash should equal (the 2013 text names SHA-256 but a 160-bit result; only the length is checked). Not machine-checkable: what free text means. [All requirements](/reference/requirements/st2067-3). |
| ST 2067-5 | Interoperable Master Format — Essence Component | 2013, 2020 | Partial | Checked: operational pattern qualifier bits, essence container label and KAG size (§5.2), the Random Index Pack (§5.1.5) and the closed and complete status (§5.3). Not checked: the other constraints of Clause 5 and the Generic Shim (Clause 6). |
| ST 2067-9 | Interoperable Master Format — Sidecar Composition Map | 2018 | Partial | Checked: the SCM document against its schema, unique Ids, Signer and Signature together, references to CPLs and Packing List assets, sidecar assets not used by a Virtual Track (Clauses 5–8). Also checked: the digital signature (§7.2.4, §7.2.5: digest, RSA signature value, the Signer naming the signing certificate). |
| ST 2067-20 | Interoperable Master Format — Application #2 | 2013, 2016 | 2013: 43 of 62 checkable covered · 6 not machine-checkable (+ ST 2067-2:2013 via §4.1: 65 of 95)<br />2016: 44 of 62 checkable covered · 6 not machine-checkable (+ ST 2067-2:2016 via §4.1: 86 of 123) | Checked, on the image descriptor of the CPL: ApplicationIdentification (§7.1); the image characteristics of Table 2, stereoscopy included (§5.1.2); the descriptor items of Tables 7 and 9 to 13 and their values (§6.1.2); StoredWidth and StoredHeight against the image size of the JPEG 2000 sub-descriptor (§6.1.2.1.2); homogeneous image essence (§7.2.1); Segment duration (§7.4). Not checked: the JPEG 2000 codestream in the Image Track Files (one codestream per frame or field, component order, profile and level, sampling), the ST 422 wrapping and essence container, and the Generic Container. ST 2067-2 applies through §4.1. [All requirements](/reference/requirements/st2067-20). |
| ST 2067-21 | Interoperable Master Format — Application #2E | 2014, 2016, 2020, 2023, 2026 | 2014: 5 of 6 checkable covered (+ ST 2067-20:2013 via §4.1: 42 of 61)<br />2016: 11 of 16 checkable covered · 5 not machine-checkable (+ ST 2067-20:2016 via §4.1: 42 of 59)<br />2020: 49 of 70 checkable covered · 11 not machine-checkable (+ ST 2067-2:2020 via §4.1: 86 of 121)<br />2023: 50 of 91 checkable covered · 11 not machine-checkable (+ ST 2067-2:2020 via §4.1: 86 of 121)<br />2026: 49 of 90 checkable covered · 11 not machine-checkable (+ ST 2067-2:2020 via §5.1: 86 of 121) | Checked, on the image descriptor of the CPL: ApplicationIdentification; the image characteristics table, stereoscopy included (for 2014 and 2016, whose tables only list what implementations shall support: ST 2067-20 Table 2, through §4.1, and a frame that fits the edition's own table is not reported); the descriptor items and their values, StoredWidth and StoredHeight against the JPEG 2000 sub-descriptor, the mastering display items (all or none, only with the COLOR systems that allow them, three primaries of two UInt16 values, their order); the JPEG 2000 sub-descriptor items, and the HT-J2K constraints as far as the sub-descriptor carries them; homogeneous image essence, Segment duration, MaxCLL and MaxFALL. For 2014 and 2016, the ST 2067-20 edition they make apply (§4.1). Not checked: the JPEG 2000 codestream in the Image Track Files (codestream parameters only as the sub-descriptor carries them), the ST 422 wrapping and essence container, and how MaxCLL and MaxFALL were calculated. The 2020 row includes Amendment 1:2020; 2026 is the 2026-07 edition. [All requirements](/reference/requirements/st2067-21). |
| ST 2067-50 | Interoperable Master Format — Application #5 ACES | 2018 | Partial | Checked, on the CPL: ApplicationIdentification (§9.1); the image descriptor used by the Main Image Resources is RGBA (§8.2.1) and frame-wrapped ACES (§8.2.1); its items as ST 2065-5:2016 sets them (§5.2): picture coding, linear transfer, ACES primaries, items that shall not be present, Frame Layout, sampled area, Video Line Map, ScanningDirection, PixelLayout, ContainerConstraintsSubDescriptor; frame rate (§6.3.3); ACES Picture SubDescriptor mastering display items all or none (§8.2.4.1); Target Frame SubDescriptors: count, required items, version 5 Ancillary Resource ID, media type, index within the essence, ACES Picture SubDescriptor reference, viewing environment (§8.2.1, §8.2.5); homogeneous image essence (§9.2); Segment duration (§9.4). Not checked: the ACES images in the Track Files (ST 2065-4 layout, the ST 2065-5 homogeneity, element key and partition rules), the descriptor values derived from the ACES image headers (stored and display size, offsets, aspect ratio), the Target Frame files and partitions (Annexes B and C, the Ancillary Resource ID derivation), the syntax of the mastering display values, the Target Frame Transfer Characteristic and Color Primaries values (§8.2.5.7, §8.2.5.8), whether the descriptor references as many Target Frame SubDescriptors as there are Target Frame Ancillary Resources (§8.2.5.1), Segment duration against audio other than WAVE PCM and IAB (§9.4), the shim parameters (§5.3), and the Track File header metadata against the CPL. An Application #5 CPL is therefore reported as not fully validated (ApplicationNotFullyValidated). |
| ST 2067-201 | Interoperable Master Format — Immersive Audio Bitstream Level 0 Plug-in | 2019, 2021, 2026 | 2019: 19 of 37 checkable covered · 3 not machine-checkable<br />2021: 18 of 36 checkable covered · 3 not machine-checkable<br />2026: 19 of 41 checkable covered · 3 not machine-checkable | Checked: ConformsToSpecifications (§5.2); in the Track File, the Sound Essence Track and its Edit Rate (§5.4), a single IAB element (§5.5), the Index Edit Rate (§5.7) and, in 2026, the Stream Offset of the first edit unit (§5.7.2); the IAB Essence Descriptor and IAB Soundfield Label SubDescriptor with their recommended items and, in 2026, the MCA Content and MCA Use Class values (§5.9, §5.10, Annex C); IAB Virtual Track constraints (§6.2). Not checked: the immersive audio bitstream (§5.3, §5.6, ST 2098-2), so not whether the descriptor values match it. 2026 is the 2026-03 edition. [All requirements](/reference/requirements/st2067-201). |
| ST 2067-202 | Interoperable Master Format — Isochronous Stream of XML Documents (ISXD) Plug-in | 2023 | 2023: 14 of 31 checkable covered | Checked: ISXD Virtual Track (Clause 6), essence container label, ISXD Data Essence Descriptor and data essence coding (Clause 9); in the essence, the key of each data element and the XML documents: well-formed, one root element name and namespace, in the default namespace that NamespaceURI names (§5.3, §7.4, Clause 8). Not checked: the documents against the schema of the application and ST 429-17, and the Static XML Documents (§5.4). [All requirements](/reference/requirements/st2067-202). |
| ST 2067-203 | Interoperable Master Format — Audio with Frame-based S-ADM Metadata Plug-in | 2023 | 2023: 31 of 54 checkable covered · 2 not machine-checkable | Checked: in the CPL, Virtual Track Parameter Sets, Operational Mode, soundfield group selectors and Edit Rate (Clause 6, §7.1, §7.2.3); in the Track File header metadata, the MGA Sound Essence Descriptor, S-ADM metadata sections and soundfield group labels (§4.2, Clause 5); the index table and its Random Access flags (§5.2). Not checked: the S-ADM metadata (ITU-R BS.2076 / BS.2125), that the numbers of metadata sections and soundfield groups stay constant in the essence (§4.3) and MCAContent / MCAUseClass values against ST 377-41. A CPL with an MGASADMSignalSequence is reported as not fully validated. [All requirements](/reference/requirements/st2067-203). |
| ST 2067-204 | Interoperable Master Format — Audio with ADM Metadata Plug-in | 2026-05 | 2026-05: 16 of 39 checkable covered · 2 not machine-checkable | Checked: the CPL rules of ST 2067-203 for ADMAudioSequence (Clause 6, §7.1, §7.2.3); in the Track File, the ST 2131 Channel Assignment label, no plain MCA labels, Edit Rate and sampling rate (§5.1, §5.4.1, §6.3). Not checked: the ST 2131 SubDescriptors (the SMPTE registers imferno embeds do not define them yet) and the ADM metadata (ITU-R BS.2076). An ADMAudioSequence is reported as not fully validated. There is no 2023 edition. [All requirements](/reference/requirements/st2067-204). |
| ST 2067-100 | Interoperable Master Format — Output Profile List | 2014 | Partial | Checked: the OPL against its schema; unique Alias values and Macro names, Signer and Signature together (§5.2); macros listed after the macros whose output they use (Clause 7); Handles are relative paths and name a macro, a macro output, an alias or a virtual track of the CPL when the package holds it (Clause 8); a Preset Macro is the only macro (Annex B). Not checked: macros of other specifications, Handles of other forms, and the digital signature itself. Macros are not applied. |
| ST 2067-101 | Interoperable Master Format — Output Profile List — Common Image Definitions and Macros | 2014, 2018 | Partial | Checked: the elements of the Pixel Decoder, Pixel Encoder, Image Crop and Image Scale macros (Tables 2-6, the Lanczos type of Annex A), their input Handles and their images output; a ColorEncoding or FillColor in an ST 2067-102 namespace names a scheme of that edition. The edition follows from the macro's namespace. Not checked: other scaling algorithms and color schemes, and whether the macros fit the essence they are applied to. |
| ST 2067-102 | Interoperable Master Format — Common Image Pixel Color Schemes | 2014, 2017, 2022 | Partial | Checked: the schemes each edition defines, the range of a FillColor value of a scheme (§4.2) and, in 2022, the deprecated xvYCC schemes. The 2017 and 2022 editions share a namespace: a FillColor type in it is checked against 2017 in a crop of ST 2067-101:2014 and against 2022 in a crop of ST 2067-101:2018 (whose ColorEncodingType each derives from), and a 2014 type in a 2018 crop is reported; a ColorEncoding URI in it is checked against 2022 and that choice is reported, unless it names a scheme only 2022 defines. The mappings to and from the Reference Image are not checked. |
| ST 2067-103 | Interoperable Master Format — Output Profile List — Common Audio Definition and Macros | 2014, 2021 | Partial | Checked: the elements of the Audio Routing and Mixing macro and its Gain values (§6.2), unique output channel and input entity Handles (§6.2.1, §6.3.3), MCA Handles into the CPL's virtual tracks (Clause 5), and its outputs. Both editions share a namespace and differ only in the MCA dictionary Handle keyword, which tells them apart (in macros and Alias handles); when both keywords appear, 2021 is applied and the choice is reported. Not checked: that the audio channel an MCA Handle selects exists (it is in the Track File) and that the mixed channels match. |
| ST 429-9 | D-Cinema Packaging — Asset Mapping and File Segmentation | 2014 | 2014: 18 of 21 checkable covered | Checked: the Asset Map and Volume Index against the schema (Clause 11), Clauses 5–8, and the Basic Map Profile v2 that IMF delivery uses (Annex A: one volume, one chunk per asset, path rules including case, UTF-8), the namespace and one Asset Map per package folder. A package on more than one volume is reported against that profile; volume sets and file segmentation are not otherwise checked. [All requirements](/reference/requirements/st429-9). |
| ST 429-8 | D-Cinema Packaging — Packing List | 2007 | 2007: 25 of 26 checkable covered · 4 not machine-checkable | Packing Lists in the ST 429-8 namespace, as ST 2067-2:2013 uses them. Checked: the schema, well-formed XML (Clause 5), asset Hash and Size against the files (§6.3, §6.4). Packing Lists that give one asset Id different Hash or Size values are reported under ST 2067-2 (PackingListsDisagreeOnAsset). Also checked: Signer and Signature together and the form of the Signature (§5.9, §5.10: KeyInfo, enveloped reference, SHA-1 digest, transform, canonicalization, RSA-SHA256, X509Data), and asset Type as a MIME type (§6.5); these also for the IMF Packing List of ST 2067-2:2016 (Annex K) and 2020 (Annex J), an ST 429-8 Packing List with another namespace. GroupId (§5.7) does not apply: ST 2067-2:2013 §7.4 says it shall be ignored. Also checked: the digital signature itself (digest, RSA signature value, the Signer naming the signing certificate, each X509IssuerSerial and the certificate chain in KeyInfo). Not machine-checkable: whether the chain's root is trusted and whether a certificate was revoked, which the files cannot show. [All requirements](/reference/requirements/st429-8). |
| ST 430-2 | D-Cinema Operations — Digital Certificate | 2006, 2017 | Partial | The certificate profile ST 2067-2 requires of the certificates that sign a CPL, a Sidecar Composition Map (2020) and a Packing List (§6.10, §7.3): 2006 for ST 2067-2:2013 and 2016, 2017 for 2020. Checked, from the certificates in KeyInfo: X.509 version 3, sha256WithRSAEncryption, 2048-bit RSA keys with exponent 65537, serial numbers of at most 64 bits, the encoding of validity dates (§5.2), the required extensions, BasicConstraints and KeyUsage for each certificate's role (§5.2), the names: dnQualifier as the key's thumbprint, OrganizationName, OrganizationUnitName and CommonName with roles, no CountryName (§5.3), unknown critical extensions, the AuthorityKeyIdentifier naming the issuer and each validity period within the issuer's (§6.2). Not machine-checkable: whether the root is trusted, whether a certificate or key was revoked, validity at a given time and uniqueness of serial numbers and names, which the files do not show. A verified signature shows that the document is unchanged and its certificates are consistent; it does not show that the signer is trusted. |
| ST 377-1 | Material Exchange Format (MXF) — File Format Specification | 2011, 2019 | Partial | Checked: KLV structure, partition packs and the header and footer partitions (§6.1, §6.2, §7.1), the operational pattern UL (§8.3.3), header metadata read through the SMPTE registers (Annexes A, B, F). The presence of the Random Index Pack is checked under ST 2067-5 §5.1.5. Not checked: index tables, the content of the Random Index Pack (used only to find the footer), body and generic stream partitions, essence. |
| ST 377-4 | MXF Multichannel Audio Labeling Framework | 2012, 2021 | Partial | Checked: MCALinkID present and unique, SoundfieldGroupLinkID references, MCATagSymbol syntax, every soundfield group referenced by a channel (§5.1.2, §6.3, §6.4.1). Not checked: the other MCA label items of §6.3. ST 2067-2 and the audio plug-ins check the labels they require (see their rows). |
| ST 377-41 | MXF Multichannel Audio Controlled Vocabulary: Content Property Values | — | Not checked | MCAContent and MCAUseClass values are not checked against this vocabulary. |
| ST 379-2 | MXF Constrained Generic Container | — | Not checked | Only where another row says so: essence container labels and the ContainerConstraintsSubDescriptor of ST 2067-203 and ST 2067-50. |
| ST 422 | Mapping JPEG 2000 Codestreams into the MXF Generic Container | — | Not checked | Image Track Files are not read beyond their header metadata. |
| ST 2065-5 | Material Exchange Format — Mapping ACES Image Sequences into the MXF Generic Container | 2016 | Partial | Only as ST 2067-50:2018 applies it (see that row): the essence container and picture coding labels and the descriptor items of Tables 10 and 16, as the CPL copy of the descriptor carries them. The ACES images and their wrapping in the Track Files are not read. |

## Requirement coverage

For ST 2067-2, ST 2067-3, ST 2067-20, ST 2067-21, ST 429-8, ST 429-9, ST 2067-201, ST 2067-202, ST 2067-203 and ST 2067-204 every requirement of every
edition is listed, so the Status column gives a number per edition: the
"shall" requirements checked (by a rule, or by the XML schema imferno
validates against) of all the checkable ones, and how many cannot be checked
by software at all (not machine-checkable). The homepage shows the same
numbers per edition.

Each requirement has one of these statuses:

- **Covered** (checked): a rule reports it when it is not met, or the XML
  schema imferno validates against enforces it.
- **Not covered** (not checked yet): software could check it from the delivered files (if
  need be by decoding the essence or verifying a signature), but imferno
  does not yet, or only in part. A requirement checked only in part counts
  here.
- **Not machine-checkable**: no validator can check it from the delivered
  files: what free text means, intent or the intended audience, or keys
  that are not delivered with the package. A requirement whose
  checkable part is checked and whose rest is of this kind counts here.
- **Not applicable**: nothing in the files to check: a requirement on
  software that reads the files, on a process such as playback or ingest, on
  the delivery channel, or on other specifications, or a sentence that defines a term, a default or
  a calculation.

*Checkable* requirements are the checked and the not checked ones. A
requirement that only says something conforms to other clauses ("an Image
Track File conforms to 5.1 and 5.2") is checked only when every requirement
of those clauses is; its status is worked out from theirs, and it still
counts once. In the same way, a requirement that makes another standard
apply ("the normative provisions of SMPTE ST 2067-20 shall apply", "all
provisions of SMPTE ST 2067-2 shall apply") is checked only when every
requirement of that standard's edition is, leaving out the clauses the
edition replaces; it counts once, and the requirements it brings in are
counted under their own standard. The Status column shows their score next
to the edition's own, as in "2014: 5 of 6 checkable covered (+ ST
2067-20:2013 via §4.1: 42 of 61)": for ST 2067-21:2014 and :2016 nearly all
requirements come from ST 2067-20 that way. The two numbers are not added:
the edition's own count holds the requirement that makes ST 2067-20 apply
once, and the second number is what stands behind it: the score of that
ST 2067-20 edition without the clauses the edition specifies otherwise
(§7.1 for 2014), so with no exceptions it is that standard's own score.
The homepage shows it on a line starting with +.

How requirements are counted:

- One requirement is one normative sentence with "shall" or "shall not" in
  a normative clause (Clause 4 onwards) or a normative annex. Notes,
  footnotes, examples and informative annexes do not count.
- A list whose items each carry their own "shall" counts one per item; a
  sentence that only introduces the list does not count.
- A table whose rows each state a constraint ("Shall be present") counts one
  per row, and its "shall be ignored" entries once; a sentence that only
  says the table applies does not count. A table of values that one
  sentence refers to counts once, with that sentence.
- "Shall conform to" another standard counts once.
- "Should" and "should not" are counted separately.
- A requirement that is checked only in part counts as not checked (or not
  machine-checkable, as above).
- Not applicable requirements are left out of the count.

| Standard | Edition | Shall | Checked | By schema | Not checked | Not machine-checkable | Not applicable | Checked of checkable | Should: checked of checkable |
|---|---|---|---|---|---|---|---|---|---|
| [ST 2067-2](/reference/requirements/st2067-2) | 2013 | 129 | 64 | 1 | 30 | 10 | 24 | 65 of 95 | 1 of 2 |
| [ST 2067-2](/reference/requirements/st2067-2) | 2016 | 161 | 84 | 2 | 37 | 10 | 28 | 86 of 123 | 4 of 5 |
| [ST 2067-2](/reference/requirements/st2067-2) | 2020 | 161 | 84 | 2 | 35 | 10 | 30 | 86 of 121 | 5 of 6 |
| [ST 2067-3](/reference/requirements/st2067-3) | 2013 | 128 | 31 | 5 | 11 | 21 | 60 | 36 of 47 | 0 of 1 |
| [ST 2067-3](/reference/requirements/st2067-3) | 2016 | 127 | 33 | 5 | 10 | 21 | 58 | 38 of 48 | 0 of 1 |
| [ST 2067-3](/reference/requirements/st2067-3) | 2020 | 131 | 35 | 5 | 9 | 22 | 60 | 40 of 49 | 0 of 1 |
| [ST 2067-20](/reference/requirements/st2067-20) | 2013 | 80 | 43 | 0 | 19 | 6 | 12 | 43 of 62 | 0 of 0 |
| [ST 2067-20](/reference/requirements/st2067-20) | 2016 | 80 | 44 | 0 | 18 | 6 | 12 | 44 of 62 | 0 of 0 |
| [ST 2067-21](/reference/requirements/st2067-21) | 2014 | 9 | 5 | 0 | 1 | 0 | 3 | 5 of 6 | 0 of 0 |
| [ST 2067-21](/reference/requirements/st2067-21) | 2016 | 31 | 10 | 1 | 5 | 5 | 10 | 11 of 16 | 1 of 1 |
| [ST 2067-21](/reference/requirements/st2067-21) | 2020 | 96 | 48 | 1 | 21 | 11 | 15 | 49 of 70 | 1 of 1 |
| [ST 2067-21](/reference/requirements/st2067-21) | 2023 | 117 | 49 | 1 | 41 | 11 | 15 | 50 of 91 | 2 of 2 |
| [ST 2067-21](/reference/requirements/st2067-21) | 2026 | 116 | 48 | 1 | 41 | 11 | 15 | 49 of 90 | 2 of 3 |
| [ST 429-8](/reference/requirements/st429-8) | 2007 | 42 | 18 | 7 | 1 | 4 | 12 | 25 of 26 | 0 of 0 |
| [ST 429-9](/reference/requirements/st429-9) | 2014 | 33 | 18 | 0 | 3 | 0 | 12 | 18 of 21 | 1 of 1 |
| [ST 2067-201](/reference/requirements/st2067-201) | 2019 | 47 | 19 | 0 | 18 | 3 | 7 | 19 of 37 | 6 of 6 |
| [ST 2067-201](/reference/requirements/st2067-201) | 2021 | 47 | 18 | 0 | 18 | 3 | 8 | 18 of 36 | 6 of 6 |
| [ST 2067-201](/reference/requirements/st2067-201) | 2026 | 51 | 19 | 0 | 22 | 3 | 7 | 19 of 41 | 6 of 8 |
| [ST 2067-202](/reference/requirements/st2067-202) | 2023 | 36 | 14 | 0 | 17 | 0 | 5 | 14 of 31 | 0 of 0 |
| [ST 2067-203](/reference/requirements/st2067-203) | 2023 | 71 | 31 | 0 | 23 | 2 | 15 | 31 of 54 | 6 of 8 |
| [ST 2067-204](/reference/requirements/st2067-204) | 2026-05 | 56 | 16 | 0 | 23 | 2 | 15 | 16 of 39 | 0 of 6 |

A standard not in this table is not checked. A CPL of an Application
without a validator in imferno (for example Application #3, ST 2067-30,
or Application #4, ST 2067-40) is checked against the core constraints
only, and the report says that its Application was not validated.

## Test corpus

Tests run against a vendored IMF corpus covering: Application #2,
Application #2E (2020 and 2023 namespaces), Application #5 (ACES), IAB,
ISXD, JPEG 2000 High Throughput, timed text, OPL, SCM and the MERIDIAN
sample.

The ST 2067-203 (S-ADM) and ST 2067-204 (ADM) Track File rules are also
run against the Fraunhofer SMPTE working-group test corpus (10 MXF files,
CC BY-NC-ND 4.0, not vendored). Fetch it with
`scripts/fetch-fraunhofer-corpus.sh` and run the checks with
`cargo run --example fraunhofer_corpus_check -- test-data/Fraunhofer-SMPTE-ST2067-203-204`.
