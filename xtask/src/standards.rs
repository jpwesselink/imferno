//! Generates `docs/docs/reference/standards.md`, the one standards table,
//! and one page per standard: what is and is not checked, and its
//! requirement list where there is one.
//!
//! The editions of a spec with a rule catalogue come from that catalogue,
//! so the table cannot name an edition imferno does not know. Titles are
//! the titles on the cover of each document; the status and the line on
//! what is and is not checked are kept here, next to each other.

use std::collections::{BTreeMap, BTreeSet};

use imferno_core::catalogue;
use imferno_core::diagnostics::rule::Spec;
use imferno_core::requirements::{self, Counts, Coverage, Req};

use crate::test_scan::Scan;
use crate::traceability;

struct Row {
    /// Document number as SMPTE writes it (`ST 2067-2`).
    doc: &'static str,
    /// The spec's rule catalogue; its editions fill the Editions column.
    spec: Option<Spec>,
    /// Editions for a document without a catalogue.
    editions: &'static str,
    /// Title on the cover of the document.
    title: &'static str,
    status: &'static str,
    /// What is checked and what is not.
    note: &'static str,
}

const ROWS: &[Row] = &[
    Row {
        doc: "ST 2067-2",
        spec: Some(Spec::St2067_2),
        editions: "",
        title: "Interoperable Master Format — Core Constraints",
        status: "Partial",
        note: "Checked: UUIDs and XML character encoding (§4); Track Files: operational pattern, Package UID, body partition spacing and index placement, image frame integrity (its MIC verified with the fixed key), audio (the ST 382 descriptor items and the ST 2067-8 labels), timed text and ancillary data descriptors and labels, the timed text document with the IMSC parameters (§5.1–§5.5); encrypted Track Files against ST 429-6; Composition constraints (§6.1–§6.5, §6.7, §6.8); packaging, Packing List and ingest (§7, §8.3, the IMF Packing List annex), a supplemental package together with the package holding its Track Files (--with). The CPL signature is verified (§6.9): its form, the certificate chain in KeyInfo and each X509IssuerSerial; the signer's certificates are checked against the ST 430-2 profile (§6.10, §7.3). A verified signature shows that the document is unchanged and its certificates are consistent; it does not show that the signer is trusted. Not checked: the remaining shim parameters (§5.1.2), the ANC packets of Ancillary Data and CDP Track Files (§5.5, §5.6). Not machine-checkable: the parts of ST 430-2 that need more than the certificates in KeyInfo (§6.10, §7.3: trusted roots, revocation, uniqueness). Clause numbers of the 2020 edition.",
    },
    Row {
        doc: "ST 2067-3",
        spec: Some(Spec::St2067_3),
        editions: "",
        title: "Interoperable Master Format — Composition Playlist",
        status: "Partial",
        note: "Checked: the CPL document against its schema and the Clause 6 and 7 constraints: identifiers, Segments, Sequences and Resources, durations and entry points, Markers, ContentVersion, Locale, EssenceDescriptor references, Resource hashes; UTF-8 encoding (§5.2), the composition timecode rate and start address (§6.2, §6.3), the Signer form (§6.1.17), the digital signature (§6.1.17, §6.1.18: digest, RSA signature value, the Signer naming the signing certificate), KeyId for Track Files whose header declares encryption (§6.12.3). Not checked: which digest a 2013 Resource Hash should equal (the 2013 text names SHA-256 but a 160-bit result; only the length is checked). Not machine-checkable: what free text means.",
    },
    Row {
        doc: "ST 2067-5",
        spec: Some(Spec::St2067_5),
        editions: "",
        title: "Interoperable Master Format — Essence Component",
        status: "Partial",
        note: "Checked, on each Track File: the Generic Container and one essence container label, one essence track, OP1a and its qualifier bits, KAG size 1, no interleaved containers (§5.1–§5.2); the partitions: one kind of data each, regular spacing, the clip-wrapped layout, the Random Index Pack (§5.1.5); complete index tables, distributed for frame-wrapped variable bit rate essence, calculated for PCM audio (§5.1.6–§5.1.8); picture frame-wrapped and PCM audio clip-wrapped; no system item (§5.2.3); the header metadata of §5.3: no run-in, a footer partition, closed and complete status, the primary package, BodySID and IndexSID, the edit rate of the essence track, the Wave descriptor for PCM, the MPEG descriptor items, the VBI and ANC descriptors, no Multiple Descriptor, no Network or Text Locator, no static tracks, track durations against the index tables and no unknown durations; one type of essence element (§5.1.3); index partitions next to the essence they index (§5.1.6); Generation IDs (§5.3.1). Not checked: data essence wrapping, the durations of essence whose edit units are not known without reading it, variable bit rate audio, the descriptive metadata schemes of the Preface (§5.4.1). Not machine-checkable: the 8 KB fill left at creation, which Generic Container specification a file follows, VBI data inside the picture essence.",
    },
    Row {
        doc: "ST 2067-9",
        spec: Some(Spec::St2067_9),
        editions: "",
        title: "Interoperable Master Format — Sidecar Composition Map",
        status: "Partial",
        note: "Checked: the SCM document against its schema, UTF-8, unique Ids, Signer and Signature together, references to CPLs and Packing List assets, sidecar assets not used by a Virtual Track (Clauses 5–8); the digital signature (§7.2.4, §7.2.5: digest, RSA signature value, the Signer naming the signing certificate). Not checked: that the Signer holds exactly one X509Data. Not machine-checkable: what a Sidecar Asset carries and what free text means; a CPLId whose CPL is not in the package is reported as a warning, as it may be delivered elsewhere.",
    },
    Row {
        doc: "ST 2067-20",
        spec: Some(Spec::St2067_20),
        editions: "",
        title: "Interoperable Master Format — Application #2",
        status: "Partial",
        note: "Checked, on the image descriptor of the CPL: ApplicationIdentification (§7.1); the image characteristics of Table 2, stereoscopy included (§5.1.2); the descriptor items of Tables 7 and 9 to 13 and their values (§6.1.2); StoredWidth and StoredHeight against the image size of the JPEG 2000 sub-descriptor (§6.1.2.1.2); homogeneous image essence (§7.2.1); Segment duration (§7.4). Not checked: the JPEG 2000 codestream in the Image Track Files (one codestream per frame or field, component order, profile and level, sampling), the ST 422 wrapping and essence container, and the Generic Container. ST 2067-2 applies through §4.1.",
    },
    Row {
        doc: "ST 2067-21",
        spec: Some(Spec::St2067_21),
        editions: "",
        title: "Interoperable Master Format — Application #2E",
        status: "Partial",
        note: "Checked, on the image descriptor of the CPL: ApplicationIdentification; the image characteristics table, stereoscopy included (for 2014 and 2016, whose tables only list what implementations shall support: ST 2067-20 Table 2, through §4.1, and a frame that fits the edition's own table is not reported); the descriptor items and their values, StoredWidth and StoredHeight against the JPEG 2000 sub-descriptor, the mastering display items (all or none, only with the COLOR systems that allow them, three primaries of two UInt16 values, their order); the JPEG 2000 sub-descriptor items, and the HT-J2K constraints as far as the sub-descriptor carries them; homogeneous image essence, Segment duration, MaxCLL and MaxFALL. For 2014 and 2016, the ST 2067-20 edition they make apply (§4.1). Not checked: the JPEG 2000 codestream in the Image Track Files (codestream parameters only as the sub-descriptor carries them), the ST 422 wrapping and essence container, and how MaxCLL and MaxFALL were calculated. The 2020 row includes Amendment 1:2020; 2026 is the 2026-07 edition.",
    },
    Row {
        doc: "ST 2067-50",
        spec: Some(Spec::St2067_50),
        editions: "",
        title: "Interoperable Master Format — Application #5 ACES",
        status: "Partial",
        note: "Checked, on the CPL: ApplicationIdentification (§9.1); the image descriptor of the Main Image Resources is RGBA and frame-wrapped ACES (§8.2.1); frame rate (§6.3.3); ACES Picture SubDescriptor mastering display items all or none (§8.2.4.1); Target Frame SubDescriptors: count, required items, version 5 Ancillary Resource ID, media type, index within the essence, ACES Picture SubDescriptor reference, viewing environment (§8.2.1, §8.2.5); homogeneous image essence (§9.2); Segment duration (§9.4). On the Track File: each Target Frame in a Generic Stream partition of its own, one SubDescriptor per Target Frame, TIFF or PNG of the Media Type, the PNG chunks of Annex B and the TIFF header and fields of Annex C. ST 2067-2:2016 and ST 2065-5:2016 apply through §5.1 and §5.2. Not checked: the ACES images (ST 2065-4), the ST 429-5 wrapping of the Target Frames, the set keys of the SubDescriptors, and the Track File header metadata against the CPL; an Application #5 CPL is therefore reported as not fully validated (ApplicationNotFullyValidated).",
    },
    Row {
        doc: "ST 2067-201",
        spec: Some(Spec::St2067_201),
        editions: "",
        title: "Interoperable Master Format — Immersive Audio Bitstream Level 0 Plug-in",
        status: "Partial",
        note: "Checked: ConformsToSpecifications (§5.2); in the Track File, the Sound Essence Track and its Edit Rate (§5.4), a single IAB element (§5.5), the Index Edit Rate (§5.7) and, in 2026, the Stream Offset of the first edit unit (§5.7.2); the IAB Essence Descriptor and IAB Soundfield Label SubDescriptor with their recommended items and, in 2026, the MCA Content and MCA Use Class values (§5.9, §5.10, Annex C); IAB Virtual Track constraints (§6.2). Not checked: the immersive audio bitstream (§5.3, §5.6, ST 2098-2), so not whether the descriptor values match it. 2026 is the 2026-03 edition.",
    },
    Row {
        doc: "ST 2067-202",
        spec: Some(Spec::St2067_202),
        editions: "",
        title: "Interoperable Master Format — Isochronous Stream of XML Documents (ISXD) Plug-in",
        status: "Partial",
        note: "Checked: ISXD Virtual Track (Clause 6), essence container label, ISXD Data Essence Descriptor and data essence coding (Clause 9); in the essence, the key of each data element and the XML documents: well-formed, one root element name and namespace, in the default namespace that NamespaceURI names (§5.3, §7.4, Clause 8). Not checked: the documents against the schema of the application and ST 429-17, and the Static XML Documents (§5.4).",
    },
    Row {
        doc: "ST 2067-203",
        spec: Some(Spec::St2067_203),
        editions: "",
        title: "Interoperable Master Format — Audio with Frame-based S-ADM Metadata Plug-in",
        status: "Partial",
        note: "Checked: in the CPL, Virtual Track Parameter Sets, Operational Mode, soundfield group selectors and Edit Rate (Clause 6, §7.1, §7.2.3); in the Track File header metadata, the MGA Sound Essence Descriptor, S-ADM metadata sections and soundfield group labels (§4.2, Clause 5); the index table and its Random Access flags (§5.2). Not checked: the S-ADM metadata (ITU-R BS.2076 / BS.2125), that the numbers of metadata sections and soundfield groups stay constant in the essence (§4.3) and MCAContent / MCAUseClass values against ST 377-41. A CPL with an MGASADMSignalSequence is reported as not fully validated.",
    },
    Row {
        doc: "ST 2067-204",
        spec: Some(Spec::St2067_204),
        editions: "",
        title: "Interoperable Master Format — Audio with ADM Metadata Plug-in",
        status: "Partial",
        note: "Checked: the CPL rules of ST 2067-203 for ADMAudioSequence (Clause 6, §7.1, §7.2.3); in the Track File, the ST 2131 Channel Assignment label, no plain MCA labels, Edit Rate and sampling rate (§5.1, §5.4.1, §6.3). Not checked: the ST 2131 SubDescriptors (the SMPTE registers imferno embeds do not define them yet) and the ADM metadata (ITU-R BS.2076). An ADMAudioSequence is reported as not fully validated. There is no 2023 edition.",
    },
    Row {
        doc: "ST 2067-100",
        spec: Some(Spec::St2067_100),
        editions: "",
        title: "Interoperable Master Format — Output Profile List",
        status: "Partial",
        note: "Checked: the OPL against its schema; unique Alias values and Macro names, Signer and Signature together (§5.2); macros listed after the macros whose output they use (Clause 7); Handles are relative paths and name a macro, a macro output, an alias or a virtual track of the CPL when the package holds it (Clause 8); a Preset Macro is the only macro (Annex B). Not checked: macros of other specifications, Handles of other forms, and the digital signature itself. Macros are not applied.",
    },
    Row {
        doc: "ST 2067-101",
        spec: Some(Spec::St2067_101),
        editions: "",
        title: "Interoperable Master Format — Output Profile List — Common Image Definitions and Macros",
        status: "Partial",
        note: "Checked: the elements of the Pixel Decoder, Pixel Encoder, Image Crop and Image Scale macros (Tables 2-6, the Lanczos type of Annex A), their input Handles and their images output; a ColorEncoding or FillColor in an ST 2067-102 namespace names a scheme of that edition. The edition follows from the macro's namespace. Not checked: other scaling algorithms and color schemes, and whether the macros fit the essence they are applied to.",
    },
    Row {
        doc: "ST 2067-102",
        spec: Some(Spec::St2067_102),
        editions: "",
        title: "Interoperable Master Format — Common Image Pixel Color Schemes",
        status: "Partial",
        note: "Checked: the schemes each edition defines, the range of a FillColor value of a scheme (§4.2) and, in 2022, the deprecated xvYCC schemes. The 2017 and 2022 editions share a namespace: a FillColor type in it is checked against 2017 in a crop of ST 2067-101:2014 and against 2022 in a crop of ST 2067-101:2018 (whose ColorEncodingType each derives from), and a 2014 type in a 2018 crop is reported; a ColorEncoding URI in it is checked against 2022 and that choice is reported, unless it names a scheme only 2022 defines. The mappings to and from the Reference Image are not checked.",
    },
    Row {
        doc: "ST 2067-103",
        spec: Some(Spec::St2067_103),
        editions: "",
        title: "Interoperable Master Format — Output Profile List — Common Audio Definition and Macros",
        status: "Partial",
        note: "Checked: the elements of the Audio Routing and Mixing macro and its Gain values (§6.2), unique output channel and input entity Handles (§6.2.1, §6.3.3), MCA Handles into the CPL's virtual tracks (Clause 5), and its outputs. Both editions share a namespace and differ only in the MCA dictionary Handle keyword, which tells them apart (in macros and Alias handles); when both keywords appear, 2021 is applied and the choice is reported. Not checked: that the audio channel an MCA Handle selects exists (it is in the Track File) and that the mixed channels match.",
    },
    Row {
        doc: "ST 429-9",
        spec: Some(Spec::St429_9),
        editions: "",
        title: "D-Cinema Packaging — Asset Mapping and File Segmentation",
        status: "Partial",
        note: "Checked: the Asset Map and Volume Index against the schema (Clause 11), Clauses 5–8, and the Basic Map Profile v2 that IMF delivery uses (Annex A: one volume, one chunk per asset, path rules including case, UTF-8), the namespace and one Asset Map per package folder. A package on more than one volume is reported against that profile; volume sets and file segmentation are not otherwise checked.",
    },
    Row {
        doc: "ST 429-8",
        spec: Some(Spec::St429_8),
        editions: "",
        title: "D-Cinema Packaging — Packing List",
        status: "Partial",
        note: "Packing Lists in the ST 429-8 namespace, as ST 2067-2:2013 uses them. Checked: the schema, well-formed XML (Clause 5), asset Hash and Size against the files (§6.3, §6.4). Packing Lists that give one asset Id different Hash or Size values are reported under ST 2067-2 (PackingListsDisagreeOnAsset). Also checked: Signer and Signature together and the form of the Signature (§5.9, §5.10: KeyInfo, enveloped reference, SHA-1 digest, transform, canonicalization, RSA-SHA256, X509Data), and asset Type as a MIME type (§6.5); these also for the IMF Packing List of ST 2067-2:2016 (Annex K) and 2020 (Annex J), an ST 429-8 Packing List with another namespace. GroupId (§5.7) does not apply: ST 2067-2:2013 §7.4 says it shall be ignored. Also checked: the digital signature itself (digest, RSA signature value, the Signer naming the signing certificate, each X509IssuerSerial and the certificate chain in KeyInfo). Not machine-checkable: whether the chain's root is trusted and whether a certificate was revoked, which the files cannot show.",
    },
    Row {
        doc: "ST 430-2",
        spec: Some(Spec::St430_2),
        editions: "",
        title: "D-Cinema Operations — Digital Certificate",
        status: "Partial",
        note: "The certificate profile ST 2067-2 requires of the certificates that sign a CPL, a Sidecar Composition Map (2020) and a Packing List (§6.10, §7.3): 2006 for ST 2067-2:2013 and 2016, 2017 for 2020. Checked, from the certificates in KeyInfo: X.509 version 3, sha256WithRSAEncryption, 2048-bit RSA keys with exponent 65537, serial numbers of at most 64 bits, the encoding of validity dates (§5.2), the required extensions, BasicConstraints and KeyUsage for each certificate's role (§5.2), the names: dnQualifier as the key's thumbprint, OrganizationName, OrganizationUnitName and CommonName with roles, no CountryName (§5.3), unknown critical extensions, the AuthorityKeyIdentifier naming the issuer and each validity period within the issuer's (§6.2). Not machine-checkable: whether the root is trusted, whether a certificate or key was revoked, validity at a given time and uniqueness of serial numbers and names, which the files do not show. A verified signature shows that the document is unchanged and its certificates are consistent; it does not show that the signer is trusted.",
    },
    Row {
        doc: "ST 429-6",
        spec: Some(Spec::St429_6),
        editions: "",
        title: "D-Cinema Packaging — MXF Track File Essence Encryption",
        status: "Partial",
        note: "The 2006 edition, which ST 2067-2:2016 and 2020 reference; ST 2067-2:2013 references none, so Track Files checked against it are not checked here. Checked without the key, on Track Files with encrypted triplets: the Encrypted Essence Container label in the Preface and partition packs and the plaintext label in the File Descriptor (§4), the Cryptographic Framework label and a Cryptographic Context in the header metadata (§5), its cipher and MIC algorithms (§6.5, §6.6), and in the first 8 encrypted triplets: the context link, one context per track, Plaintext Offset at most Source Length, a Source Key of a Generic Container element, the Track File ID, Sequence Number and MIC items (§7.3 to §7.10, §8.1). The MIC of each triplet is verified only for frame integrity under ST 2067-2 §5.2.4, whose key is fixed. Not checked: the Cryptographic Framework DM Track (§8.2), index tables of encrypted essence, padding, the Check Value and the IV, which need the key or the plaintext.",
    },
    Row {
        doc: "ST 382",
        spec: None,
        editions: "2007",
        title: "Material Exchange Format — Mapping AES3 and Broadcast Wave Audio into the MXF Generic Container",
        status: "Partial",
        note: "As ST 2067-2 §5.3.3 and §5.3.4.1 require it for Audio Track Files (the 2007 edition; for ST 2067-2:2013 with its amendments 1 and 2, which do not change these clauses), reported under ST 2067-2: clip wrapping and the 8-byte length of the clip-wrapped element (§6.5.5), Block Align and Average Bytes Per Second against the channel count, quantization and sampling rate (§7.2), and Sound Essence Coding (§7.2.1). Not checked: the audio samples, and their packing as AES31-2 specifies, which imferno does not have.",
    },
    Row {
        doc: "ST 2067-8",
        spec: None,
        editions: "2013",
        title: "Interoperable Master Format — Common Audio Labels",
        status: "Partial",
        note: "The 2013 edition, as ST 2067-2 §5.3.6.6 (Table 8) requires it, reported under ST 2067-2: the labels whose UL is in this standard's own range (Tables 1 to 6): UL, MCA Tag Symbol and MCA Tag Name, and that channels of these tables reference only a soundfield group of Table 3 they belong to. Not checked: the labels this standard takes from ST 428-12, which imferno does not have.",
    },
    Row {
        doc: "W3C IMSC1",
        spec: None,
        editions: "—",
        title: "TTML Profiles for Internet Media Subtitles and Captions (1.0 for ST 2067-2:2016, 1.1 for 2020)",
        status: "Partial",
        note: "As ST 2067-2 §5.4.2 requires it, reported under ST 2067-2: the parameter attributes these profiles prohibit (clock mode, drop mode, marker mode, pixel aspect ratio, sub-frame rate, a time base other than media), ttp:frameRate, ttp:tickRate and the root tts:extent where the document needs them, and no text in a document whose descriptor names an Image Profile. Not checked: the other features and their values, the layout and the Hypothetical Render Model, which need a full IMSC validator.",
    },
    Row {
        doc: "ST 377-1",
        spec: Some(Spec::St377_1),
        editions: "",
        title: "Material Exchange Format (MXF) — File Format Specification",
        status: "Partial",
        note: "Checked: KLV structure, partition packs and the header and footer partitions (§6.1, §6.2, §7.1), the operational pattern UL (§8.3.3), header metadata read through the SMPTE registers (Annexes A, B, F). The presence of the Random Index Pack is checked under ST 2067-5 §5.1.5. Not checked: index tables, the content of the Random Index Pack (used only to find the footer), body and generic stream partitions, essence.",
    },
    Row {
        doc: "ST 377-4",
        spec: Some(Spec::St377_4),
        editions: "",
        title: "MXF Multichannel Audio Labeling Framework",
        status: "Partial",
        note: "Checked: MCALinkID present and unique, SoundfieldGroupLinkID references, MCATagSymbol syntax, every soundfield group referenced by a channel (§5.1.2, §6.3, §6.4.1). Not checked: the other MCA label items of §6.3. ST 2067-2 and the audio plug-ins check the labels they require (see their rows).",
    },
    Row {
        doc: "ST 377-41",
        spec: None,
        editions: "—",
        title: "MXF Multichannel Audio Controlled Vocabulary: Content Property Values",
        status: "Not checked",
        note: "MCAContent and MCAUseClass values are not checked against this vocabulary.",
    },
    Row {
        doc: "ST 379-2",
        spec: None,
        editions: "—",
        title: "MXF Constrained Generic Container",
        status: "Not checked",
        note: "Only where another row says so: essence container labels and the ContainerConstraintsSubDescriptor of ST 2067-203 and ST 2067-50.",
    },
    Row {
        doc: "ST 422",
        spec: None,
        editions: "—",
        title: "Mapping JPEG 2000 Codestreams into the MXF Generic Container",
        status: "Not checked",
        note: "Image Track Files are not read beyond their header metadata.",
    },
    Row {
        doc: "ST 2065-5",
        spec: Some(Spec::St2065_5),
        editions: "",
        title: "Material Exchange Format — Mapping ACES Image Sequences into the MXF Generic Container",
        status: "Partial",
        note: "As ST 2067-50:2018 applies it. Checked: the picture element key and the size of the ACES images in the essence partitions of frame-wrapped Track Files (§6, §7.1); the essence container and picture coding labels and the descriptor items of Tables 10 and 16, on the CPL copy of the descriptor. Not checked: the ACES images themselves (§6 header attributes, §7.2, the descriptor values derived from the image headers in §10.2.2–§10.2.4) and the Sample Rate against the edit rate.",
    },
];

const INTRO: &str = r#"---
title: Standards
description: Which SMPTE standards imferno checks, which editions, and how much of each.
---

The SMPTE standards imferno checks and the editions it validates against.
Each standard has its own page that says what imferno checks and what it
does not, followed by the list of its requirements.

A requirement is one "shall" or "shall not" sentence in the standard's
text. **Covered** means imferno checks it; **Not covered** means software
could check it from the delivered files, but imferno does not yet;
**not machine-checkable** (n/m\*) means it cannot be decided
from the files at all, so it is not counted. Coverage gives, per edition,
the requirements covered of those that can be checked. A standard marked —
has no requirement list yet; its page says what is checked. No standard is
checked completely.

How requirements are counted is under
[Requirement coverage](#requirement-coverage); the rules themselves, per
edition, are on each standard's page, and [Rule codes](/reference/codes) finds a code. The
traceability matrix behind the numbers can be downloaded as
<a href="../traceability.json">JSON</a> or
<a href="../traceability.csv">CSV</a> (see [How to verify](#how-to-verify)).

"#;

const OUTRO: &str = r#"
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
"#;

fn editions(row: &Row) -> String {
    let Some(spec) = row.spec else {
        return row.editions.to_string();
    };
    let (_, rules) = catalogue::tables()
        .into_iter()
        .find(|(s, _)| *s == spec)
        .unwrap_or_else(|| panic!("{} has no rule catalogue", row.doc));
    let first = rules
        .first()
        .unwrap_or_else(|| panic!("{} has no rules", row.doc));
    first.edition_labels().join(", ")
}

fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

pub fn page(scan: &Scan) -> String {
    let mut s = String::from(INTRO);
    s.push_str("| Standard | Editions | Coverage |\n");
    s.push_str("|---|---|---|\n");
    for row in ROWS {
        let link = page_link(row);
        let (editions, coverage) = match covered(row) {
            Some(spec) => {
                let eds = requirements::editions(spec);
                (
                    eds.iter()
                        .map(|ed| format!("[{ed}]({link}#{ed})"))
                        .collect::<Vec<_>>()
                        .join("<br />"),
                    eds.iter()
                        .map(|ed| {
                            let c = shall_counts(spec, ed);
                            format!("{}/{}", c.covered(), c.checkable())
                        })
                        .collect::<Vec<_>>()
                        .join("<br />"),
                )
            }
            None => (editions(row), "—".to_string()),
        };
        s.push_str(&format!(
            "| [{}]({link}) | {editions} | {coverage} |\n",
            page_title(row)
        ));
    }
    s.push_str(&coverage_section());
    s.push_str(&verify_section(scan));
    s.push_str(OUTRO);
    s
}

/// File name of a standard's page (`st2067-2`, `w3c-imsc1`).
fn slug(row: &Row) -> String {
    row.doc
        .to_lowercase()
        .replacen("st ", "st", 1)
        .replace(' ', "-")
}

/// A standard's page (`/reference/requirements/st2067-2`). The path is
/// kept from when only the requirement lists had pages, so old links
/// still work.
fn page_link(row: &Row) -> String {
    format!("/reference/requirements/{}", slug(row))
}

/// Number and short name (`ST 2067-2 Core Constraints`): the page title
/// and the sidebar label.
fn page_title(row: &Row) -> String {
    match sidebar_label(row) {
        "" => row.doc.to_string(),
        label => format!("{} {label}", row.doc),
    }
}

/// The title without the series prefix (`Core Constraints`).
fn short_title(row: &Row) -> &'static str {
    [
        "Interoperable Master Format — ",
        "D-Cinema Packaging — ",
        "D-Cinema Operations — ",
    ]
    .iter()
    .find_map(|p| row.title.strip_prefix(p))
    .unwrap_or(row.title)
}

/// The top of a standard's page: its full title, the coverage of each
/// edition and what is and is not checked.
fn standard_intro(row: &Row) -> String {
    let mut s = format!("{}.\n\n", row.title);
    match covered(row) {
        Some(spec) => {
            for ed in requirements::editions(spec) {
                let c = shall_counts(spec, ed);
                s.push_str(&format!(
                    "- [{ed}](#{ed}): {}{}\n",
                    coverage_line(&c),
                    incorporated_line(spec, ed)
                ));
            }
            s.push_str(&format!("\n{}\n", row.note));
        }
        None => {
            let editions = editions(row);
            if editions != "—" {
                s.push_str(&format!("Editions: {editions}. "));
            }
            s.push_str(&format!(
                "**{}.** {}\n\n\
                 There is no requirement list for this standard yet, so its \
                 requirements are not counted.\n",
                row.status, row.note
            ));
        }
    }
    s
}

/// The page of a standard without a requirement list: what is and is
/// not checked.
fn standard_page(row: &Row) -> String {
    let title = page_title(row);
    let rules = match row.spec {
        Some(spec) => rules_section(spec, &covers()),
        None => String::new(),
    };
    format!(
        "---\ntitle: {title}\ndescription: What imferno checks of {doc}.\npageType: doc-wide\noutline: false\n---\n\n# {title}\n\n{}{rules}",
        standard_intro(row),
        doc = row.doc,
    )
}

/// The standards' pages for the sidebar, in groups and in reading order:
/// the core standards, the Applications, the plug-ins, then the others
/// in table order. `docs/rspress.config.ts` puts them under the overview
/// page, so a new standard shows up in the sidebar when the docs are
/// regenerated.
pub fn sidebar_json() -> String {
    const GROUPS: &[(&str, &[&str])] = &[
        (
            "Core",
            &[
                "ST 2067-2",
                "ST 2067-3",
                "ST 2067-5",
                "ST 429-8",
                "ST 429-9",
                "ST 430-2",
                "ST 429-6",
            ],
        ),
        ("Applications", &["ST 2067-20", "ST 2067-21", "ST 2067-50"]),
        (
            "Plug-ins",
            &["ST 2067-201", "ST 2067-202", "ST 2067-203", "ST 2067-204"],
        ),
    ];
    let grouped: Vec<&str> = GROUPS
        .iter()
        .flat_map(|(_, docs)| docs.iter().copied())
        .collect();
    let others: Vec<&str> = ROWS
        .iter()
        .map(|r| r.doc)
        .filter(|d| !grouped.contains(d))
        .collect();
    let generated: std::collections::HashMap<String, String> =
        requirement_pages(&Scan::default()).into_iter().collect();
    let items: Vec<serde_json::Value> = GROUPS
        .iter()
        .copied()
        .chain([("Other", others.as_slice())])
        .map(|(group, docs)| {
            let mut pages: Vec<serde_json::Value> = docs
                .iter()
                .map(|doc| {
                    let row = ROWS
                        .iter()
                        .find(|r| r.doc == *doc)
                        .unwrap_or_else(|| panic!("{doc} has no row"));
                    page_item(page_title(row), page_link(row), &generated)
                })
                .collect();
            if group == "Other" {
                pages.push(page_item(
                    OWN_CHECKS_TITLE.to_string(),
                    format!("/reference/requirements/{OWN_CHECKS}"),
                    &generated,
                ));
            }
            serde_json::json!({
                "text": group,
                "collapsible": true,
                "collapsed": false,
                "items": pages,
            })
        })
        .collect();
    serde_json::to_string_pretty(&items).expect("serialise standards-sidebar.json") + "\n"
}

/// A standard's sidebar item, with its editions as sub-items: the
/// "## <edition>" sections of the page, or, on a page without a
/// requirement list, its "### <edition> rules" sections.
fn page_item(
    text: String,
    link: String,
    pages: &std::collections::HashMap<String, String>,
) -> serde_json::Value {
    let stem = link.rsplit('/').next().unwrap_or_default();
    let is_edition = |t: &str| {
        let b = t.as_bytes();
        b.len() >= 4 && b[..4].iter().all(u8::is_ascii_digit)
    };
    let mut editions: Vec<(String, String)> = Vec::new();
    if let Some(page) = pages.get(stem) {
        for line in page.lines() {
            if let Some(t) = line.strip_prefix("## ").filter(|t| is_edition(t)) {
                editions.push((t.to_string(), t.to_lowercase().replace(' ', "-")));
            }
        }
        if editions.is_empty() {
            for line in page.lines() {
                if let Some(t) = line
                    .strip_prefix("### ")
                    .filter(|t| is_edition(t) && t.ends_with(" rules"))
                {
                    let ed = t.trim_end_matches(" rules").to_string();
                    editions.push((ed, t.to_lowercase().replace(' ', "-")));
                }
            }
        }
    }
    if editions.is_empty() {
        return serde_json::json!({ "text": text, "link": link });
    }
    let items: Vec<serde_json::Value> = editions
        .into_iter()
        .map(|(ed, anchor)| serde_json::json!({ "text": ed, "link": format!("{link}#{anchor}") }))
        .collect();
    serde_json::json!({
        "text": text,
        "link": link,
        "collapsible": true,
        "collapsed": true,
        "items": items,
    })
}

/// Short name of a standard, where the full title does not fit; empty
/// when the number says it all.
fn sidebar_label(row: &Row) -> &'static str {
    match row.doc {
        "ST 2067-201" => "IAB",
        "ST 2067-202" => "ISXD",
        "ST 2067-203" => "S-ADM",
        "ST 2067-204" => "ADM",
        "ST 2067-100" => "Output Profile List",
        "ST 2067-101" => "OPL Image Macros",
        "ST 2067-102" => "Pixel Color Schemes",
        "ST 2067-103" => "OPL Audio Macros",
        "ST 2065-5" => "ACES in MXF",
        "ST 429-9" => "Asset Map",
        "ST 429-6" => "Track File Encryption",
        "ST 382" => "AES3 and BWF in MXF",
        "ST 377-1" => "MXF File Format",
        "ST 377-4" => "MXF Audio Labeling",
        "ST 377-41" => "MXF Audio Label Vocabulary",
        "ST 379-2" => "Constrained Generic Container",
        "ST 422" => "JPEG 2000 in MXF",
        "W3C IMSC1" => "",
        _ => short_title(row),
    }
}

/// How to check the numbers: the traceability matrix and how to rebuild
/// it.
fn verify_section(scan: &Scan) -> String {
    let rows = traceability::rows(scan);
    let t = traceability::totals(scan, &rows);
    format!(
        r#"
## How to verify

Each number on these pages can be traced and rerun. The traceability matrix
lists, for every requirement of every edition (the not-applicable ones
included), the chain standard → edition → clause → requirement → rules →
tests, with a link to the edition on pub.smpte.org:
<a href="../traceability.json">traceability.json</a> and
<a href="../traceability.csv">traceability.csv</a>. The requirement pages
give the number of tests per requirement and list the tests once per rule.

What is measured, and what is not:

- **Tests** are the test functions of the workspace ({tests} found). The
  scan in `xtask/src/test_scan.rs` reads their source; it does not run
  them. A test refers to a rule by its id or code in a string, by its
  name in a string passed to an assertion or filter call, by a path to
  the rule in the catalogue, or in a `covers:` comment. A `covers:`
  comment only counts in a test that contains an assertion.
- **Positive or negative.** The scan reads the statement around each
  reference. A test that asserts the rule is reported is a positive
  test; one that asserts it is not reported (`!has(..)`, `.is_empty()`,
  `== 0`, a list of codes that must not occur) is a negative test. A
  reference that switches a rule off or builds a finding from it counts
  as neither. Only a positive test makes a rule tested.
- **Helpers.** A reference inside a helper function counts for the tests
  that call that helper, and takes the sense of the call: a helper
  called inside `assert!(!..)` gives a negative test.
- **Rules** are the checks in the rule catalogue: {rules} in all. {tested}
  have at least one positive test. The other {untested} are listed in
  `xtask/known-untested.txt`, which may only shrink. A rule whose tests
  are all negative counts as untested ({negative_only} such rules now).
- **Requirements**: of the {checked} requirements checked by rules,
  {checked_tested} have a positive test for each of their rules. A test
  that names a rule without an edition counts for every edition of that
  rule. In {checked_explicit} of them each rule's test names the edition:
  the rule's code in that edition, or its id when the rule exists in one
  edition only.

To reproduce:

```sh
cargo xtask generate-docs   # regenerates these pages and the matrix
cargo test                  # runs the tests the matrix names
cargo test -p xtask         # fails if a test names a rule that does not
                            # exist, or a rule without a test is not listed
```
"#,
        rules = t.rules,
        tested = t.rules_tested,
        untested = t.rules - t.rules_tested,
        negative_only = t.rules_negative_only,
        tests = t.tests,
        checked = t.checked,
        checked_tested = t.checked_tested,
        checked_explicit = t.checked_explicit,
    )
}

/// The row's spec, when it has a requirement list.
fn covered(row: &Row) -> Option<Spec> {
    row.spec.filter(|s| requirements::SPECS_COVERED.contains(s))
}

/// `68 of 112 checkable covered · 18 not machine-checkable`.
fn coverage_line(c: &Counts) -> String {
    let mut s = format!("{} of {} checkable covered", c.covered(), c.checkable());
    if c.not_machine_checkable > 0 {
        s.push_str(&format!(
            " · {} not machine-checkable",
            c.not_machine_checkable
        ));
    }
    s
}

/// A standard an edition makes apply (`ST 2067-20:2013` via §4.1), with
/// the score of that edition's requirements without the clauses the
/// incorporating edition specifies otherwise (so with no exceptions it is
/// that edition's own score). The incorporating edition's count holds the
/// requirement that makes it apply once; this is what stands behind it.
struct Brought {
    doc: String,
    clause: &'static str,
    counts: Counts,
}

fn incorporated(spec: Spec, edition: &str) -> Vec<Brought> {
    reqs(spec, edition)
        .iter()
        .filter(|r| r.strength.is_shall())
        .filter_map(|r| {
            let inc = r.inc?;
            Some(Brought {
                doc: inc.label(),
                clause: r.clause,
                counts: brought_counts(&inc),
            })
        })
        .collect()
}

/// ` (+ ST 2067-20:2013 via §4.1: 42 of 61)` for each standard the edition
/// makes apply; empty when there is none.
fn incorporated_line(spec: Spec, edition: &str) -> String {
    incorporated(spec, edition)
        .iter()
        .map(|b| {
            format!(
                " (+ {} via §{}: {} of {})",
                b.doc,
                b.clause,
                b.counts.covered(),
                b.counts.checkable()
            )
        })
        .collect()
}

/// Shall and shall-not requirements of one edition.
fn shall_counts(spec: Spec, edition: &str) -> Counts {
    Counts::shall(&reqs(spec, edition))
}

fn reqs(spec: Spec, edition: &str) -> Vec<Req> {
    requirements::requirements(spec, edition).expect("edition with requirements")
}

/// File name of a spec's requirements page (`st2067-2`).
fn requirements_slug(spec: Spec) -> String {
    spec.id().to_lowercase()
}

fn requirements_link(spec: Spec) -> String {
    format!("/reference/requirements/{}", requirements_slug(spec))
}

fn doc_of(spec: Spec) -> &'static str {
    ROWS.iter()
        .find(|r| r.spec == Some(spec))
        .map(|r| r.doc)
        .expect("spec has a row")
}

const CONVENTION: &str = r#"
## Requirement coverage

For {SPECS} every requirement of every
edition is listed, so the Coverage column gives a number per edition: the
"shall" requirements covered (by a rule, or by the XML schema imferno
validates against) of all the checkable ones, and how many cannot be checked
by software at all (not machine-checkable). The homepage shows the same
numbers per edition.

Each requirement has one of these statuses:

- **Covered**: a rule reports it when it is not met. **Covered (schema)**:
  the XML schema imferno validates against enforces it.
- **Not covered**: software could check it from the delivered files (if
  need be by decoding the essence or verifying a signature), but imferno
  does not yet, or only in part. A requirement covered only in part counts
  here.
- **Not machine-checkable (n/m\*)**: no validator can check it from the delivered
  files: what free text means, intent or the intended audience, or keys
  that are not delivered with the package. A requirement whose
  checkable part is checked and whose rest is of this kind counts here.
- **Not applicable**: sentences that define a term or a value, or that are
  requirements on software, processes or other specifications: nothing in
  the files to check. They are not listed on the requirement pages and not
  counted.

*Checkable* requirements are the covered and the not covered ones. A
requirement that only says something conforms to other clauses ("an Image
Track File conforms to 5.1 and 5.2") is covered only when every requirement
of those clauses is; its status is worked out from theirs, and it still
counts once. In the same way, a requirement that makes another standard
apply ("the normative provisions of SMPTE ST 2067-20 shall apply", "all
provisions of SMPTE ST 2067-2 shall apply") is covered only when every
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
- A requirement that is covered only in part counts as not covered (or not
  machine-checkable, as above).

"#;

fn coverage_section() -> String {
    let specs: Vec<&str> = requirements::SPECS_COVERED
        .iter()
        .map(|&spec| doc_of(spec))
        .collect();
    let specs = match specs.as_slice() {
        [init @ .., last] if !init.is_empty() => format!("{} and {last}", init.join(", ")),
        _ => specs.join(""),
    };
    let mut s = CONVENTION.replace("{SPECS}", &specs);
    s.push_str("| Standard | Edition | Shall | Covered | Covered (schema) | Not covered | Not machine-checkable (n/m\\*) | Covered of checkable | Should: covered of checkable |\n");
    s.push_str("|---|---|---|---|---|---|---|---|---|\n");
    for &spec in requirements::SPECS_COVERED {
        for ed in requirements::editions(spec) {
            let r = reqs(spec, ed);
            let c = Counts::shall(&r);
            let w = Counts::should(&r);
            s.push_str(&format!(
                "| [{}]({}) | {ed} | {} | {} | {} | {} | {} | {} of {} | {} of {} |\n",
                doc_of(spec),
                requirements_link(spec),
                c.applicable(),
                c.checked,
                c.xsd,
                c.not_checked,
                c.not_machine_checkable,
                c.covered(),
                c.checkable(),
                w.covered(),
                w.checkable(),
            ));
        }
    }
    s
}

/// Status label and the rules or reason, for one requirement.
fn status_text(r: &Req, spec: Spec, edition: &'static str) -> (&'static str, String) {
    let codes: Vec<String> = traceability::rule_refs(r, spec, edition)
        .iter()
        .map(|x| chip(spec, x, &x.code))
        .collect();
    let mut detail = match r.status {
        Coverage::Checked if codes.is_empty() => String::new(),
        Coverage::Checked => codes.join(", "),
        Coverage::Xsd if codes.is_empty() => "The XML schema".to_string(),
        Coverage::Xsd => format!("The XML schema; also {}", codes.join(", ")),
        Coverage::NotChecked(reason) | Coverage::NotMachineCheckable(reason)
            if !codes.is_empty() =>
        {
            format!("{}; in part: {}", capitalise(reason), codes.join(", "))
        }
        Coverage::NotChecked(reason)
        | Coverage::NotMachineCheckable(reason)
        | Coverage::NotApplicable(reason) => capitalise(reason),
    };
    if let Some(inc) = r.inc {
        let label = inc.label();
        let except = if inc.except.is_empty() {
            String::new()
        } else {
            format!(
                " (except {}, which this edition specifies otherwise)",
                inc.except
                    .iter()
                    .map(|c| format!("§{c}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        let derived = format!(
            "Brings in {label}{except}, whose requirements are counted on its own page: {}",
            brought_summary(&inc)
        );
        detail = derived_with_own(r, &codes, detail, derived);
    }
    if !r.of.is_empty() {
        let all = reqs(spec, edition);
        let parts = requirements::named(&all, r);
        let derived = parts_text(r, &parts, spec, edition);
        detail = derived_with_own(r, &codes, detail, derived);
    }
    (status_label(r.status), detail)
}

/// The Status column: the label, with the n/m* the legend explains.
fn status_label(c: Coverage) -> &'static str {
    match c {
        Coverage::NotMachineCheckable(_) => "Not machine-checkable (n/m\\*)",
        _ => c.label(),
    }
}

/// `` [`text`](#code) ``: a rule named in a requirement table of `page`,
/// linked to the rule on the page of its standard.
fn chip(page: Spec, x: &traceability::RuleRef, text: &str) -> String {
    let link = if x.spec == page {
        format!("#{}", x.code)
    } else {
        rule_link(x.spec, &x.code)
    };
    format!("[`{text}`]({link})")
}

/// The detail of a derived requirement: what it adds of its own (its own
/// reason or rules), then `derived`.
fn derived_with_own(r: &Req, codes: &[String], detail: String, derived: String) -> String {
    match r.status {
        // The derived reason only repeats what `derived` says.
        Coverage::NotChecked(reason) | Coverage::NotMachineCheckable(reason)
            if reason.starts_with("derived from") || reason.starts_with("worked out") =>
        {
            if codes.is_empty() {
                derived
            } else {
                format!("{derived} Its own part: {}", codes.join(", "))
            }
        }
        _ if detail.is_empty() => derived,
        _ => format!("{detail}. {derived}"),
    }
}

/// Rule names as the requirement pages show them in a derived row, each
/// linked to the rule.
fn rule_names(spec: Spec, edition: &'static str, rules: &[&str]) -> String {
    rules
        .iter()
        .map(|n| chip(spec, &traceability::rule_ref(spec, edition, n), n))
        .collect::<Vec<_>>()
        .join(", ")
}

/// What a requirement that names other clauses (`of`) is made of: the
/// rules of its parts that are checked, then each part that is not
/// checked or only in part, with its reason.
fn parts_text(r: &Req, parts: &[&Req], spec: Spec, edition: &'static str) -> String {
    let of =
        r.of.iter()
            .map(|c| format!("§{c}"))
            .collect::<Vec<_>>()
            .join(", ");
    // Rule names, and the schema.
    let mut checked: Vec<&str> = Vec::new();
    let mut open: Vec<String> = Vec::new();
    for q in parts {
        match q.status {
            Coverage::Checked => {
                for n in q.rules {
                    if !checked.contains(n) {
                        checked.push(n);
                    }
                }
            }
            Coverage::Xsd => {
                if !checked.contains(&"the XML schema") {
                    checked.push("the XML schema");
                }
            }
            Coverage::NotChecked(reason) | Coverage::NotMachineCheckable(reason) => {
                let how = match (q.status, q.rules.is_empty()) {
                    (Coverage::NotMachineCheckable(_), true) => "not machine-checkable".to_string(),
                    (Coverage::NotMachineCheckable(_), false) => format!(
                        "in part by {}, the rest not machine-checkable",
                        rule_names(spec, edition, q.rules)
                    ),
                    (_, true) => "not covered".to_string(),
                    (_, false) => format!("in part by {}", rule_names(spec, edition, q.rules)),
                };
                let reason = match q.inc {
                    // Its own row says what it brings in.
                    Some(inc) => format!("brings in {}, see that row", inc.label()),
                    None => reason.to_string(),
                };
                open.push(format!("§{} #{} {how}: {reason}", q.clause, q.n));
            }
            Coverage::NotApplicable(_) => {}
        }
    }
    let names = checked
        .iter()
        .map(|n| {
            if *n == "the XML schema" {
                n.to_string()
            } else {
                chip(spec, &traceability::rule_ref(spec, edition, n), n)
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    match (checked.is_empty(), open.is_empty()) {
        (_, true) => format!("Covered through {of} ({names})."),
        (true, false) => format!("Through {of}, which is open: {}.", open.join("; ")),
        (false, false) => format!(
            "Covered through {of} ({names}), except {}.",
            open.join("; ")
        ),
    }
}

/// How much of an incorporated edition's requirements is covered: the
/// shall and shall-not numbers of that edition's own page (without the
/// clauses the incorporating edition specifies otherwise), with the
/// clauses that are open.
fn brought_summary(inc: &requirements::Incorporated) -> String {
    let theirs = reqs(inc.spec, inc.edition);
    let keep = |q: &Req| {
        q.strength.is_shall() && !inc.except.iter().any(|c| requirements::within(q.clause, c))
    };
    let c = brought_counts(inc);
    let clauses = |pick: &dyn Fn(&Req) -> bool| {
        let mut out: Vec<String> = Vec::new();
        for q in theirs.iter().filter(|q| keep(q) && pick(q)) {
            let c = format!("§{}", q.clause);
            if !out.contains(&c) {
                out.push(c);
            }
        }
        out.join(", ")
    };
    let mut s = format!(
        "shall and shall not, {}",
        coverage_line(&c).replace(" · ", ", ")
    );
    let part = clauses(&|q| matches!(q.status, Coverage::NotChecked(_)) && !q.rules.is_empty());
    let none = clauses(&|q| matches!(q.status, Coverage::NotChecked(_)) && q.rules.is_empty());
    let nmc = clauses(&|q| matches!(q.status, Coverage::NotMachineCheckable(_)));
    for (what, list) in [
        ("covered in part", part),
        ("not covered", none),
        ("not machine-checkable", nmc),
    ] {
        if !list.is_empty() {
            s.push_str(&format!("; {what}: {list}"));
        }
    }
    s.push('.');
    s
}

/// The shall and shall-not counts of an incorporated edition, without
/// the clauses the incorporating edition specifies otherwise: with no
/// exceptions, the numbers of that edition's own page.
fn brought_counts(inc: &requirements::Incorporated) -> Counts {
    Counts::of(&reqs(inc.spec, inc.edition), |q| {
        q.strength.is_shall() && !inc.except.iter().any(|c| requirements::within(q.clause, c))
    })
}

/// The line under an edition's table for the not-applicable sentences.
fn not_listed(n: usize) -> String {
    if n == 1 {
        "Not listed: 1 sentence that defines a term or a value, or that is a requirement \
         on software, processes or other specifications. It is not counted."
            .to_string()
    } else {
        format!(
            "Not listed: {n} sentences that define a term or a value, or that are \
             requirements on software, processes or other specifications. They are not counted."
        )
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// One page per spec with a requirement list: every requirement of every
/// edition, newest edition first. Returns `(file stem, page)`.
pub fn requirement_pages(scan: &Scan) -> Vec<(String, String)> {
    let rows = traceability::rows(scan);
    ROWS.iter()
        .map(|row| {
            let page = match covered(row) {
                Some(spec) => requirement_page(spec, row, scan, &rows),
                None => standard_page(row),
            };
            (slug(row), page)
        })
        .chain([(OWN_CHECKS.to_string(), own_checks_page())])
        .collect()
}

/// The Tests cell of a requirement: how many tests assert its rules
/// fire, `None` for a requirement with rules but no such test, empty
/// without rules. The tests themselves are listed once per rule, under
/// "Tests per rule".
fn tests_cell(scan: &Scan, row: &traceability::Row) -> String {
    if row.rules.is_empty() {
        return String::new();
    }
    let n = row.tests.len();
    if n == 0 {
        return "None".to_string();
    }
    let tests = if n == 1 {
        "1 test".to_string()
    } else {
        format!("{n} tests")
    };
    if !traceability::fully_tested(scan, row) {
        format!("{tests}, not for every rule")
    } else if !traceability::edition_explicit(scan, row) {
        format!("{tests}, edition not named")
    } else {
        tests
    }
}

/// The tests of each rule the page names, once per rule.
fn tests_per_rule(scan: &Scan, rows: &[&traceability::Row], page: Spec) -> String {
    let ids: BTreeSet<&str> = rows
        .iter()
        .flat_map(|row| row.rules.iter().map(|r| r.id.as_str()))
        .collect();
    let mut s = String::from(
        "\n## Tests per rule\n\n\
         The tests that assert each rule named above fires, in any edition. \
         Which edition a test names is in \
         <a href=\"../../traceability.json\">traceability.json</a>.\n\n\
         <div className=\"req-tests\">\n\n",
    );
    for id in ids {
        // A rule of this page links to it; one of another standard is
        // linked from the requirement rows.
        let name = if catalogue::find(id).expect("rule exists").spec() == page {
            format!("<a href=\"#{id}\"><code>{id}</code></a>")
        } else {
            format!("<code>{id}</code>")
        };
        let tests = scan.tests_of(id, None);
        if tests.is_empty() {
            s.push_str(&format!("<p>{name}: no test</p>\n"));
            continue;
        }
        s.push_str(&format!(
            "<details><summary>{name}: {} {}</summary>{}</details>\n",
            tests.len(),
            if tests.len() == 1 { "test" } else { "tests" },
            tests
                .iter()
                .map(|t| format!("<code>{t}</code>"))
                .collect::<Vec<_>>()
                .join("<br />")
        ));
    }
    s.push_str("\n</div>\n");
    s
}

fn requirement_page(spec: Spec, row: &Row, scan: &Scan, all_rows: &[traceability::Row]) -> String {
    let doc = row.doc;
    let title = page_title(row);
    let mut s = format!(
        "---\ntitle: {title}\ndescription: What imferno checks of {doc}, and every requirement of each edition.\npageType: doc-wide\noutline: false\n---\n\n\
         # {title}\n\n\
         {}\n\
         Below, every requirement of each edition of {doc}, counted as described under\n\
         [Requirement coverage](/reference/standards#requirement-coverage), and how\n\
         imferno covers it. The descriptions are imferno's own short summaries;\n\
         the standard is the authority. The Tests line under the rules counts the tests that\n\
         assert the requirement's rules fire, naming that edition or no edition;\n\
         [Tests per rule](#tests-per-rule) lists them (see\n\
         [How to verify](/reference/standards#how-to-verify)). n/m\\* = not machine-checkable:\n\
         no software can check it from the delivered files, so it is not counted as checkable.\n\
         Each rule a requirement names links to the rule under [Rules](#rules).\n",
        standard_intro(row)
    );
    for ed in requirements::editions(spec).into_iter().rev() {
        let r = reqs(spec, ed);
        let c = Counts::shall(&r);
        let w = Counts::should(&r);
        s.push_str(&format!(
            "\n## {ed}\n\n\
             Shall and shall not: {} of {} checkable requirements covered ({} by rules, {} by the schema), \
             {} not covered, {} not machine-checkable.\n\
             Should and should not: {} of {} checkable covered, {} not covered, {} not machine-checkable.\n",
            c.covered(),
            c.checkable(),
            c.checked,
            c.xsd,
            c.not_checked,
            c.not_machine_checkable,
            w.covered(),
            w.checkable(),
            w.not_checked,
            w.not_machine_checkable,
        ));
        let rows: Vec<&traceability::Row> = all_rows
            .iter()
            .filter(|row| row.spec == spec && row.edition == ed)
            .collect();
        let checked: Vec<&&traceability::Row> = rows
            .iter()
            .filter(|row| row.req.status == Coverage::Checked && !row.rules.is_empty())
            .collect();
        s.push_str(&format!(
            "Tests: {} of {} requirements checked by rules have a test that asserts each of \
             their rules fires; in {} of them the tests name this edition.\n",
            checked
                .iter()
                .filter(|row| traceability::fully_tested(scan, row))
                .count(),
            checked.len(),
            checked
                .iter()
                .filter(|row| {
                    traceability::fully_tested(scan, row)
                        && traceability::edition_explicit(scan, row)
                })
                .count(),
        ));
        if let Some(url) = traceability::document_url(spec, ed) {
            s.push_str(&format!(
                "The document: [{doc}:{ed} on pub.smpte.org]({url}).\n"
            ));
        }
        s.push('\n');
        // Clause, number and strength share the first column, and the
        // test count goes under the rules, so that the requirement and
        // its rules or reason get the width.
        s.push_str("| Clause | Requirement | Status | Rules or reason |\n");
        s.push_str("|---|---|---|---|\n");
        // Definitions and requirements on software, processes or other
        // specifications stay in the lists (the comparison with the spec
        // texts needs them) but are not shown, only counted in one line.
        for row in rows
            .iter()
            .filter(|row| !matches!(row.req.status, Coverage::NotApplicable(_)))
        {
            let q = &row.req;
            let (status, detail) = status_text(q, spec, ed);
            let tests = tests_cell(scan, row);
            let tests = if tests.is_empty() {
                String::new()
            } else {
                format!(
                    "<br/><span className=\"req-tests-count\">Tests: [{tests}](#tests-per-rule)</span>"
                )
            };
            s.push_str(&format!(
                "| <span id=\"{}\" className=\"req-clause\">{}&nbsp;#{}</span><br/><span className=\"req-strength\">{}</span> | {} | {} | {}{} |\n",
                req_anchor(ed, q.clause, q.n),
                q.clause,
                q.n,
                q.strength.label(),
                cell(q.summary),
                status,
                cell(&detail),
                tests
            ));
        }
        let na = c.not_applicable + w.not_applicable;
        if na > 0 {
            s.push_str(&format!(
                "\n<p className=\"req-not-listed\">{}</p>\n",
                not_listed(na)
            ));
        }
    }
    let uncounted = requirements::uncounted(spec);
    if !uncounted.is_empty() {
        s.push_str(
            "\n## Rules without a requirement\n\n\
             These rules check something the standard states without a \"shall\" in some \
             edition, so no requirement of that edition names them.\n\n\
             | Rule | Why |\n|---|---|\n",
        );
        for u in uncounted {
            let id = format!("{}/{}", spec.id(), u.rule);
            s.push_str(&format!(
                "| [`{id}`](#{id}) | {} |\n",
                cell(&capitalise(u.why))
            ));
        }
    }
    let shown: Vec<&traceability::Row> = all_rows
        .iter()
        .filter(|row| row.spec == spec && !matches!(row.req.status, Coverage::NotApplicable(_)))
        .collect();
    s.push_str(&rules_section(spec, &covers()));
    s.push_str(&tests_per_rule(scan, &shown, spec));
    s
}

/// File name of the page for the rules that belong to no SMPTE standard:
/// imferno's own checks and the XML schema validation.
const OWN_CHECKS: &str = "imferno-checks";

/// File name of the page that lists the rules of `spec`.
fn rules_slug(spec: Spec) -> String {
    match spec {
        Spec::Imferno | Spec::Xsd => OWN_CHECKS.to_string(),
        _ => slug(
            ROWS.iter()
                .find(|r| r.spec == Some(spec))
                .expect("spec has a row"),
        ),
    }
}

/// Where a rule's code (or id) is listed: `anchor` on the page of its
/// standard. The anchor is the code itself.
pub fn rule_link(spec: Spec, anchor: &str) -> String {
    format!("/reference/requirements/{}#{anchor}", rules_slug(spec))
}

/// Anchor of a requirement row (`req-2020-5.3.4.2-1`).
fn req_anchor(edition: &str, clause: &str, n: u16) -> String {
    let clause: String = clause
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("req-{edition}-{clause}-{n}")
}

/// Default severity as the rule tables show it.
pub fn severity_short(s: imferno_core::Severity) -> &'static str {
    match s {
        imferno_core::Severity::Critical => "critical",
        imferno_core::Severity::Error => "error",
        imferno_core::Severity::Warning => "warning",
        imferno_core::Severity::Info => "info",
    }
}

/// Catalogue text in a table cell: no table breaks, and no characters
/// MDX would read as markup.
fn text_cell(s: &str) -> String {
    cell(s)
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('{', "&#123;")
        .replace('}', "&#125;")
}

/// The interpretation note of a rule's edition, without the sentences
/// that name other implementations or open questions to third parties:
/// those stay in the catalogue.
fn interpretation(text: &str) -> String {
    const LEAVE_OUT: &[&str] = &["other validator", "imf ug", "user group"];
    let mut out: Vec<&str> = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest.find(". ").map(|i| i + 1).unwrap_or(rest.len());
        let (sentence, tail) = rest.split_at(end);
        let lower = sentence.to_lowercase();
        if !LEAVE_OUT.iter().any(|w| lower.contains(w)) {
            out.push(sentence.trim());
        }
        rest = tail.trim_start();
    }
    out.join(" ")
}

/// A requirement row a rule is named in.
struct Cover {
    spec: Spec,
    edition: &'static str,
    clause: &'static str,
    n: u16,
    /// The rule's edition, for a rule of the requirement's own spec.
    rule_edition: Option<&'static str>,
}

/// The requirement rows that name each rule (by rule id). Only the rows
/// the pages show: not the not-applicable ones.
fn covers() -> BTreeMap<String, Vec<Cover>> {
    let mut out: BTreeMap<String, Vec<Cover>> = BTreeMap::new();
    for &spec in requirements::SPECS_COVERED {
        for edition in requirements::editions(spec) {
            for q in reqs(spec, edition) {
                if matches!(q.status, Coverage::NotApplicable(_)) {
                    continue;
                }
                for x in traceability::rule_refs(&q, spec, edition) {
                    out.entry(x.id).or_default().push(Cover {
                        spec,
                        edition,
                        clause: q.clause,
                        n: q.n,
                        rule_edition: x.edition,
                    });
                }
            }
        }
    }
    out
}

/// The requirements a rule of `page` checks in `edition`, linked to
/// their rows: those of the same edition of its own standard, and those
/// of other standards that name it.
fn covers_cell(page: Spec, edition: &str, covers: &[Cover]) -> String {
    let links: Vec<String> = covers
        .iter()
        .filter_map(|c| {
            let anchor = req_anchor(c.edition, c.clause, c.n);
            if c.spec == page {
                (c.rule_edition == Some(edition))
                    .then(|| format!("[§{}&nbsp;#{}](#{anchor})", c.clause, c.n))
            } else {
                Some(format!(
                    "[{}:{} §{}&nbsp;#{}](/reference/requirements/{}#{anchor})",
                    doc_of(c.spec),
                    c.edition,
                    c.clause,
                    c.n,
                    requirements_slug(c.spec)
                ))
            }
        })
        .collect();
    if links.is_empty() {
        "—".to_string()
    } else {
        links.join(", ")
    }
}

/// Every rule of `spec`, per edition, newest first: its code (the
/// anchor requirement tables and the Rule Codes page link to), default
/// severity, what it reports with the interpretation note, and the
/// requirement rows it checks. The rule's id is an anchor too, on its
/// first row, for links that do not name an edition.
fn rules_tables(spec: Spec, covers: &BTreeMap<String, Vec<Cover>>, heading: &str) -> String {
    let (_, rules) = catalogue::tables()
        .into_iter()
        .find(|(s, _)| *s == spec)
        .expect("spec has a rule catalogue");
    let Some(first) = rules.first() else {
        return String::new();
    };
    let labels = first.edition_labels();
    let mut s = crate::testing::package_line(spec);
    let packages = crate::testing::test_packages();
    let mut anchored: BTreeSet<String> = BTreeSet::new();
    for label in labels.iter().rev() {
        let mut rows = String::new();
        for r in rules.iter() {
            let Some(e) = r.edition_rows().into_iter().find(|e| e.edition == *label) else {
                continue;
            };
            let Some(code) = e.code else { continue };
            let id = r.id().0;
            let mut anchors = format!("<span id=\"{code}\"></span>");
            if anchored.insert(id.clone()) {
                anchors.push_str(&format!("<span id=\"{id}\"></span>"));
            }
            let mark = if e.suspect {
                "&nbsp;†"
            } else if e.verified {
                "&nbsp;✓"
            } else {
                ""
            };
            let mut what = text_cell(r.description());
            if let Some(i) = e.interpretation {
                let note = interpretation(&i.text);
                if !note.is_empty() {
                    what.push_str(&format!(
                        "<br/><span className=\"rule-note\">Interpretation: {}</span>",
                        text_cell(&note)
                    ));
                }
            }
            let own = covers.get(&id).map(Vec::as_slice).unwrap_or_default();
            let package = match packages.get(&code) {
                Some(p) => format!("[`{}`]({})", p.id, p.url()),
                None => match crate::rule_status::reason(&id) {
                    Some(why) => format!(
                        "—<br/><span className=\"rule-note\">{}</span>",
                        text_cell(why)
                    ),
                    None => "—".to_string(),
                },
            };
            rows.push_str(&format!(
                "| {anchors}`{code}`{mark} | {} | {what} | {} | {package} |\n",
                severity_short(e.default_severity),
                covers_cell(spec, label, own),
            ));
        }
        if rows.is_empty() {
            continue;
        }
        if !label.is_empty() {
            s.push_str(&format!("\n{heading} {label} rules\n\n"));
        } else {
            s.push('\n');
        }
        s.push_str(
            "| Rule | Severity | Reports | Requirements | Test package |\n|---|---|---|---|---|\n",
        );
        s.push_str(&rows);
    }
    s
}

const RULES_INTRO: &str = "Every rule imferno reports for this standard, per edition: its code, \
     the severity it has unless [configured](/guide/config) otherwise, what it reports, and \
     the requirements above that it checks (or of the other standards that name it), and \
     its test package: the recipe of a generated package with exactly that fault (see \
     [How imferno is tested](/guide/testing#test-packages)), or why it has none. `✓` marks a rule checked against that edition's text; `†` a clause known or suspected \
     to be wrong. [Rule Codes](/reference/codes) lists every code of every standard.\n";

/// The Rules section of a standard's page.
fn rules_section(spec: Spec, covers: &BTreeMap<String, Vec<Cover>>) -> String {
    format!(
        "\n## Rules\n\n{RULES_INTRO}{}",
        rules_tables(spec, covers, "###")
    )
}

/// The page for the rules that belong to no SMPTE standard.
fn own_checks_page() -> String {
    let covers = covers();
    format!(
        "---\ntitle: {OWN_CHECKS_TITLE}\ndescription: The checks imferno reports that come from no SMPTE standard, and the XML schema validation.\npageType: doc-wide\noutline: false\n---\n\n\
         # {OWN_CHECKS_TITLE}\n\n\
         Rules that belong to no single SMPTE standard. imferno's own checks (`IMFERNO` \
         codes) say what it could not validate, or which edition it applied and why. The \
         schema rules (`XSD` codes) report a document that does not conform to the XML \
         schema of its standard; the code names the schema. Each rule has the severity it \
         has unless [configured](/guide/config) otherwise. [Rule Codes](/reference/codes) \
         lists every code of every standard.\n\n\
         ## {}\n{}\n## {}\n{}",
        Spec::Imferno.title(),
        rules_tables(Spec::Imferno, &covers, "###"),
        Spec::Xsd.title(),
        rules_tables(Spec::Xsd, &covers, "###"),
    )
}

/// Sidebar label and page title of the page for imferno's own checks.
const OWN_CHECKS_TITLE: &str = "imferno checks";

/// The same rows, without the notes, for the table on the docs homepage.
pub fn json() -> String {
    let rows: Vec<serde_json::Value> = ROWS
        .iter()
        .map(|r| {
            let mut v = serde_json::json!({
                "doc": r.doc,
                "title": r.title,
                "editions": editions(r),
                "status": r.status,
                // Relative to the site base: the homepage prefixes it.
                "link": page_link(r).trim_start_matches('/'),
            });
            if let Some(spec) = covered(r) {
                let link = page_link(r);
                let link = link.trim_start_matches('/');
                v["coverage"] = requirements::editions(spec)
                    .into_iter()
                    .map(|ed| {
                        let c = shall_counts(spec, ed);
                        let mut e = serde_json::json!({
                            "edition": ed,
                            "checked": c.covered(),
                            "checkable": c.checkable(),
                            "notChecked": c.not_checked,
                            "notMachineCheckable": c.not_machine_checkable,
                            "notApplicable": c.not_applicable,
                            "link": format!("{link}#{ed}"),
                        });
                        let inc: Vec<serde_json::Value> = incorporated(spec, ed)
                            .into_iter()
                            .map(|i| {
                                serde_json::json!({
                                    "doc": i.doc,
                                    "clause": i.clause,
                                    "checked": i.counts.covered(),
                                    "checkable": i.counts.checkable(),
                                })
                            })
                            .collect();
                        if !inc.is_empty() {
                            e["incorporated"] = inc.into();
                        }
                        e
                    })
                    .collect::<Vec<_>>()
                    .into();
            }
            v
        })
        .collect();
    serde_json::to_string_pretty(&rows).expect("serialise standards.json") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The specs with a requirement list get a number on the homepage and
    /// a requirements page; the others keep their status.
    #[test]
    fn covered_specs_get_a_number_and_a_page() {
        let rows: Vec<serde_json::Value> = serde_json::from_str(&json()).unwrap();
        for row in &rows {
            let spec = ROWS.iter().find(|r| r.doc == row["doc"]).unwrap();
            assert_eq!(
                row.get("coverage").is_some(),
                covered(spec).is_some(),
                "{}",
                spec.doc
            );
        }
        let scan = crate::test_scan::scan();
        let pages = requirement_pages(&scan);
        assert_eq!(pages.len(), ROWS.len() + 1);
        for (row, (stem, page)) in ROWS.iter().zip(&pages) {
            assert_eq!(
                page.contains("| Clause |"),
                covered(row).is_some(),
                "{stem}"
            );
            assert!(page_links_to(stem), "{stem}");
            if let Some(spec) = covered(row) {
                assert_eq!(*stem, requirements_slug(spec));
            }
        }
    }

    /// The overview is the table and how it is counted: what is and is
    /// not checked of each standard is on that standard's page, and every
    /// standard in the table links to its page.
    #[test]
    fn overview_has_no_per_standard_text_and_every_standard_a_page() {
        let overview = page(&crate::test_scan::Scan::default());
        let pages = requirement_pages(&crate::test_scan::Scan::default());
        assert!(!overview.contains("## Per standard"));
        for row in ROWS {
            assert!(
                !overview.contains(row.note),
                "{}: its note is on the overview",
                row.doc
            );
            let line = format!("| [{}]({}) |", page_title(row), page_link(row));
            assert!(overview.contains(&line), "{}: not in the table", row.doc);
            let (_, page) = pages
                .iter()
                .find(|(stem, _)| *stem == slug(row))
                .unwrap_or_else(|| panic!("{}: no page", row.doc));
            assert!(page.contains(row.note), "{}: note not on its page", row.doc);
            if covered(row).is_none() {
                assert!(page.contains("no requirement list"), "{}", row.doc);
                assert!(line_of(&overview, &line).ends_with("| — |"), "{}", row.doc);
            }
        }
    }

    fn line_of<'a>(page: &'a str, start: &str) -> &'a str {
        page.lines()
            .find(|l| l.starts_with(start))
            .unwrap_or_default()
    }

    fn page_links_to(stem: &str) -> bool {
        page(&crate::test_scan::Scan::default())
            .contains(&format!("/reference/requirements/{stem})"))
    }

    /// Every spec with a rule catalogue has a row.
    #[test]
    fn every_catalogued_spec_has_a_row() {
        for (spec, _) in catalogue::tables() {
            if matches!(spec, Spec::Xsd | Spec::Imferno) {
                continue;
            }
            assert!(
                ROWS.iter().any(|r| r.spec == Some(spec)),
                "{spec} has no row in the standards table"
            );
        }
    }

    /// The numbers above each edition's table are the counts of its rows:
    /// shall and shall-not rows for the first line, should and should-not
    /// rows for the second, and the not-applicable sentences in the "Not
    /// listed" line.
    #[test]
    fn summary_numbers_match_the_rows_shown() {
        let nums = |line: &str| -> Vec<usize> {
            line.split(|c: char| !c.is_ascii_digit())
                .filter_map(|w| w.parse().ok())
                .collect()
        };
        let scan = crate::test_scan::Scan::default();
        for (stem, page) in requirement_pages(&scan) {
            for section in page.split("\n## ").skip(1) {
                let ed = section.lines().next().unwrap_or_default();
                if !section.contains("| Clause |") {
                    continue;
                }
                let line = |prefix: &str| {
                    section
                        .lines()
                        .find(|l| l.starts_with(prefix))
                        .map(nums)
                        .unwrap_or_else(|| panic!("{stem} {ed}: no {prefix} line"))
                };
                // covered, checkable, by rules, by schema, not covered, nmc
                let shall = line("Shall and shall not:");
                // covered, checkable, not covered, nmc
                let should = line("Should and should not:");
                let mut rows: [[usize; 4]; 2] = [[0; 4]; 2];
                for l in section.lines().filter(|l| l.starts_with("| <span")) {
                    let cells: Vec<&str> = l.split(" | ").collect();
                    let g = usize::from(cells[0].contains("req-strength\">should"));
                    let k = match cells[2] {
                        "Covered" => 0,
                        "Covered (schema)" => 1,
                        "Not covered" => 2,
                        "Not machine-checkable (n/m\\*)" => 3,
                        other => panic!("{stem} {ed}: status {other}"),
                    };
                    rows[g][k] += 1;
                }
                let [r, w] = rows;
                assert_eq!(
                    shall,
                    [r[0] + r[1], r[0] + r[1] + r[2], r[0], r[1], r[2], r[3]],
                    "{stem} {ed}: shall line against its rows"
                );
                assert_eq!(
                    should,
                    [w[0] + w[1], w[0] + w[1] + w[2], w[2], w[3]],
                    "{stem} {ed}: should line against its rows"
                );
                let reqs = requirements::requirements(
                    requirements::SPECS_COVERED
                        .iter()
                        .copied()
                        .find(|s| requirements_slug(*s) == stem)
                        .expect("spec of the page"),
                    ed,
                )
                .expect("edition");
                let na = reqs
                    .iter()
                    .filter(|q| matches!(q.status, Coverage::NotApplicable(_)))
                    .count();
                let listed = section
                    .lines()
                    .find(|l| l.contains("Not listed:"))
                    .map(nums)
                    .and_then(|n| n.first().copied())
                    .unwrap_or(0);
                assert_eq!(listed, na, "{stem} {ed}: not-listed line");
            }
        }
    }

    fn nums(line: &str) -> Vec<usize> {
        line.split(|c: char| !c.is_ascii_digit())
            .filter_map(|w| w.parse().ok())
            .collect()
    }

    /// Covered, checkable and not machine-checkable shall requirements of
    /// one edition, as the summary above its table on the standard's page
    /// gives them.
    fn page_summary(pages: &[(String, String)], spec: Spec, ed: &str) -> [usize; 3] {
        let stem = requirements_slug(spec);
        let (_, page) = pages.iter().find(|(s, _)| *s == stem).expect("page");
        let section = page
            .split("\n## ")
            .find(|s| s.lines().next() == Some(ed))
            .unwrap_or_else(|| panic!("{stem}: no {ed} section"));
        let n = section
            .lines()
            .find(|l| l.starts_with("Shall and shall not:"))
            .map(nums)
            .unwrap_or_else(|| panic!("{stem} {ed}: no summary"));
        [n[0], n[1], n[5]]
    }

    /// Every place that gives a coverage number gives the one of the
    /// summary on the standard's own page, for every standard and
    /// edition: the standards table, the counting table, the top of the
    /// standard's page, the homepage data, the traceability matrix, and
    /// what an incorporating edition says of the standard it brings in.
    #[test]
    fn coverage_numbers_agree_everywhere() {
        let scan = crate::test_scan::Scan::default();
        let pages = requirement_pages(&scan);
        let overview = page(&scan);
        let homepage: Vec<serde_json::Value> = serde_json::from_str(&json()).unwrap();
        let matrix: serde_json::Value = serde_json::from_str(&traceability::json(&scan)).unwrap();
        for &spec in requirements::SPECS_COVERED {
            let row = ROWS.iter().find(|r| r.spec == Some(spec)).unwrap();
            let doc = row.doc;
            let eds = requirements::editions(spec);
            let table = line_of(
                &overview,
                &format!("| [{}]({}) |", page_title(row), page_link(row)),
            );
            let cells: Vec<&str> = table.split(" | ").collect();
            let per_ed: Vec<&str> = cells[2].trim_end_matches(" |").split("<br />").collect();
            let (_, own) = pages
                .iter()
                .find(|(s, _)| *s == requirements_slug(spec))
                .unwrap();
            for (i, ed) in eds.iter().enumerate() {
                let want = page_summary(&pages, spec, ed);
                let [covered, checkable, nmc] = want;
                assert_eq!(
                    per_ed[i],
                    format!("{covered}/{checkable}"),
                    "{doc} {ed}: standards table"
                );
                let counting = line_of(
                    &overview,
                    &format!("| [{doc}]({}) | {ed} |", requirements_link(spec)),
                );
                // standard, edition, shall, covered, schema, not covered,
                // nmc, covered of checkable, should
                let c: Vec<&str> = counting.split(" | ").collect();
                let n = nums(c[7]);
                assert_eq!(
                    [n[0], n[1], nums(c[6])[0]],
                    want,
                    "{doc} {ed}: counting table"
                );
                let intro = line_of(own, &format!("- [{ed}](#{ed}):"));
                let n = nums(intro.split("):").nth(1).unwrap());
                assert_eq!(n[0..2], want[0..2], "{doc} {ed}: top of page");
                if nmc > 0 {
                    assert_eq!(n[2], nmc, "{doc} {ed}: top of page");
                }
                let h = homepage
                    .iter()
                    .find(|r| r["doc"] == doc)
                    .and_then(|r| r["coverage"].as_array())
                    .and_then(|c| c.iter().find(|e| e["edition"] == *ed))
                    .unwrap_or_else(|| panic!("{doc} {ed}: not in standards.json"));
                let got = ["checked", "checkable", "notMachineCheckable"]
                    .map(|k| h[k].as_u64().unwrap() as usize);
                assert_eq!(got, want, "{doc} {ed}: standards.json");
                let mut m = [0usize; 3];
                for q in matrix["requirements"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|q| {
                        q["spec"] == traceability::doc_label(spec)
                            && q["edition"] == *ed
                            && q["strength"].as_str().unwrap().starts_with("shall")
                    })
                {
                    match q["status"].as_str().unwrap() {
                        "Covered" | "Covered (schema)" => {
                            m[0] += 1;
                            m[1] += 1;
                        }
                        "Not covered" => m[1] += 1,
                        "Not machine-checkable" => m[2] += 1,
                        _ => {}
                    }
                }
                assert_eq!(m, want, "{doc} {ed}: traceability.json");
                // What this edition says of the standards it brings in.
                for r in reqs(spec, ed) {
                    let Some(inc) = r.inc else { continue };
                    let c = brought_counts(&inc);
                    let got = [c.covered(), c.checkable(), c.not_machine_checkable];
                    if inc.except.is_empty() {
                        assert_eq!(
                            got,
                            page_summary(&pages, inc.spec, inc.edition),
                            "{doc} {ed}: {} brought in",
                            inc.label()
                        );
                    }
                    let text = format!(
                        "whose requirements are counted on its own page: shall and shall not, {} of {} checkable covered",
                        got[0], got[1]
                    );
                    assert!(
                        own.contains(&text),
                        "{doc} {ed}: {} row: {text}",
                        inc.label()
                    );
                    let line = format!(
                        "(+ {} via §{}: {} of {})",
                        inc.label(),
                        r.clause,
                        got[0],
                        got[1]
                    );
                    assert!(intro.contains(&line), "{doc} {ed}: {line}");
                    let e = h["incorporated"]
                        .as_array()
                        .and_then(|a| a.iter().find(|i| i["doc"] == inc.label().as_str()))
                        .unwrap_or_else(|| {
                            panic!("{doc} {ed}: {} not in standards.json", inc.label())
                        });
                    assert_eq!(
                        [
                            e["checked"].as_u64().unwrap() as usize,
                            e["checkable"].as_u64().unwrap() as usize
                        ],
                        got[0..2],
                        "{doc} {ed}: standards.json incorporated"
                    );
                }
            }
        }
    }

    /// Links into the standards' pages and their anchors: every link from
    /// a standard's page or the Rule Codes page to an anchor on a
    /// standard's page finds it, and no page has an anchor twice.
    #[test]
    fn every_rule_link_resolves_to_an_anchor() {
        let pages = requirement_pages(&crate::test_scan::Scan::default());
        let anchors: BTreeMap<&str, BTreeSet<&str>> = pages
            .iter()
            .map(|(stem, page)| {
                let mut ids = BTreeSet::new();
                for id in page
                    .split(" id=\"")
                    .skip(1)
                    .filter_map(|s| s.split('"').next())
                {
                    assert!(ids.insert(id), "{stem}: anchor {id} twice");
                }
                (stem.as_str(), ids)
            })
            .collect();
        let codes = crate::generate_docs::codes_page();
        let mut checked = 0;
        for (stem, page) in pages
            .iter()
            .map(|(s, p)| (s.as_str(), p.as_str()))
            .chain([("codes", codes.as_str())])
        {
            let links = page
                .split("](")
                .skip(1)
                .chain(page.split("href=\"").skip(1))
                .filter_map(|s| s.split([')', '"']).next());
            for link in links {
                let (path, anchor) = match link.split_once('#') {
                    Some((path, anchor)) => (path, anchor),
                    None => continue,
                };
                let target = match path {
                    "" => stem,
                    p => match p.strip_prefix("/reference/requirements/") {
                        Some(t) => t,
                        None => continue,
                    },
                };
                // Edition headings and the page's own sections.
                // Headings: editions and the page's own sections.
                if !anchor.starts_with("req-") && !anchor.contains('/') {
                    continue;
                }
                let ids = anchors
                    .get(target)
                    .unwrap_or_else(|| panic!("{stem}: link to {target}, no such page"));
                assert!(ids.contains(anchor), "{stem}: {link} has no anchor");
                checked += 1;
            }
        }
        assert!(checked > 1000, "only {checked} links checked");
    }

    /// Every rule of the catalogue is on exactly one page, with each of
    /// its codes as an anchor there.
    #[test]
    fn every_rule_is_on_one_page() {
        let pages = requirement_pages(&crate::test_scan::Scan::default());
        for r in catalogue::all() {
            let id = r.id().0;
            let on: Vec<&str> = pages
                .iter()
                .filter(|(_, p)| p.contains(&format!("<span id=\"{id}\">")))
                .map(|(s, _)| s.as_str())
                .collect();
            assert_eq!(on.len(), 1, "{id} on {on:?}");
            let (_, page) = pages.iter().find(|(s, _)| s == on[0]).unwrap();
            let codes: Vec<String> = r
                .edition_rows()
                .into_iter()
                .filter_map(|e| e.code)
                .collect();
            assert!(!codes.is_empty(), "{id} has no code");
            for code in codes {
                assert!(page.contains(&format!("<span id=\"{code}\">")), "{code}");
                assert_eq!(
                    rule_link(r.spec(), &code),
                    format!("/reference/requirements/{}#{code}", on[0])
                );
            }
        }
    }

    /// The pages name no other implementation and no third party's open
    /// questions: interpretation notes that do stay in the catalogue.
    #[test]
    fn pages_leave_out_third_party_names() {
        for (stem, page) in requirement_pages(&crate::test_scan::Scan::default()) {
            let lower = page.to_lowercase();
            let lower = lower.replace(crate::testing::REPO_BLOB, "");
            for w in ["imf ug", "user group", "github.com"] {
                assert!(!lower.contains(w), "{stem}: {w}");
            }
        }
    }

    /// The sidebar lists every standard's page once, in groups.
    #[test]
    fn sidebar_lists_every_standard_page_once() {
        let groups: Vec<serde_json::Value> = serde_json::from_str(&sidebar_json()).unwrap();
        let names: Vec<&str> = groups.iter().filter_map(|g| g["text"].as_str()).collect();
        assert_eq!(names, ["Core", "Applications", "Plug-ins", "Other"]);
        let links: Vec<&str> = groups
            .iter()
            .flat_map(|g| g["items"].as_array().unwrap())
            .filter_map(|i| i["link"].as_str())
            .collect();
        assert_eq!(links.len(), ROWS.len() + 1);
        assert!(links.contains(&"/reference/requirements/imferno-checks"));
        for row in ROWS {
            let link = page_link(row);
            assert_eq!(links.iter().filter(|l| **l == link).count(), 1, "{link}");
        }
        assert_eq!(links[0], "/reference/requirements/st2067-2");
    }
}
