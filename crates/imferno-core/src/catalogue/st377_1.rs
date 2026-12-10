//! Rule table: SMPTE ST 377-1 (MXF File Format).
//!
//! Every row checked against the text of its edition (C1/C4; 2019 rows C17).
//!
//! Which edition the documents imferno checks cite:
//!
//! - the 2011 edition with its Amendment 1:2012 and Amendment 2:2012
//!   (`2011-Am1-Am2`): ST 2067-2:2013, ST 2067-20:2013, ST 2065-5:2016 and
//!   ST 2067-101:2014;
//! - the 2011 edition without them: ST 2067-2:2016 and :2020, every
//!   edition of ST 2067-3, ST 2067-5:2013 and :2020, ST 2067-21:2020,
//!   :2023 and :2026, ST 2067-50:2018, ST 2067-101:2018, ST 2067-201:2019
//!   and ST 377-4:2021;
//! - the 2019 edition: ST 2067-201:2021 and :2026, ST 2067-202,
//!   ST 2067-203 and ST 2065-5:2023 (ST 2067-204 cites ST 377-1 undated,
//!   read as the 2019 edition, current at its publication).
//!
//! The amendments leave the sentences these rules check as they are, so
//! each rule's `2011-Am1-Am2` row is its 2011 row. The validator applies
//! the edition the ST 2067-2 edition of the file's CPLs cites
//! (`2011-Am1-Am2` under ST 2067-2:2013, 2011 under :2016 and :2020), or
//! the 2019 edition where a plug-in or ST 2067-201 edition cites it
//! (`validation::edition`).

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::{Shall, Should};
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 377-1 (MXF File Format) imferno knows.
    pub enum St377_1Edition for Spec::St377_1 {
        V2011 => "2011",
        /// The 2011 edition as Amendment 1:2012 and Amendment 2:2012
        /// change it.
        V2011Am1Am2 => "2011-Am1-Am2",
        V2019 => "2019",
    }
}

type E = St377_1Edition;

/// File is not a valid MXF container.
pub static NotMxf: Rule<E> = Rule {
    name: "NotMxf",
    category: Category::Asset,
    description: "File is not a valid MXF container.",
    example: Some("An asset declared in the PKL with MIME `application/mxf` whose header doesn't carry the MXF run-in / partition pack key."),
    editions: &[
        checked(E::V2011, "6.1.1", Shall).interpret(NOT_MXF, None),
        checked(E::V2011Am1Am2, "6.1.1", Shall).interpret(NOT_MXF, None),
        checked(E::V2019, "6.1.1", Shall).interpret(NOT_MXF, None),
    ],
};

const NOT_MXF: &str = "Reported when the file does not start with the key of a partition pack, after a Run-In of at most 65535 bytes (§6.5 of 2011, §6.6 after Amendment 2 and in 2019): it has no File Header with a Header Partition Pack at its start. A file that starts with the partition pack of another kind of partition has no File Header at its start either; that is the same fault seen from the order of the partitions, and is reported as NonHeaderFirstPartition (§6.2.5) instead. The partition packs and header metadata of a file that is not MXF are not read, so imferno does not also report that it could not read them; what stays is that the file was not checked against its IDs (TrackFileIdentityNotValidated).";

/// MXF file contains no essence containers.
pub static NoEssenceContainers: Rule<E> = Rule {
    name: "NoEssenceContainers",
    category: Category::Encoding,
    description: "MXF file contains no essence containers.",
    example: Some("An MXF file whose header metadata declares no EssenceContainer ULs — the body has no decodable essence."),
    editions: &[
        checked(E::V2011, "7.1", Shall).severity(Severity::Warning).reason("§7.1 relaxes completeness to should while the Partition is Open, and the check does not test the partition status or whether the file carries internal essence."),
        checked(E::V2011Am1Am2, "7.1", Shall).severity(Severity::Warning).reason("§7.1 relaxes completeness to should while the Partition is Open, and the check does not test the partition status or whether the file carries internal essence."),
        checked(E::V2019, "7.1", Shall).severity(Severity::Warning).reason("§7.1 relaxes completeness to should while the Partition is Open, and the check does not test the partition status or whether the file carries internal essence."),
    ],
};

/// The first partition in an MXF file must be the Header partition.
pub static NonHeaderFirstPartition: Rule<E> = Rule {
    name: "NonHeaderFirstPartition",
    category: Category::Container,
    description: "The first partition in an MXF file must be the Header partition.",
    example: Some("An authoring tool wrote a Body partition before the Header partition, violating ST 377-1 ordering."),
    editions: &[
        checked(E::V2011, "6.2.5", Shall).interpret(NON_HEADER_FIRST, None),
        checked(E::V2011Am1Am2, "6.2.5", Shall).interpret(NON_HEADER_FIRST, None),
        checked(E::V2019, "6.2.5", Shall).interpret(NON_HEADER_FIRST, None),
    ],
};

const NON_HEADER_FIRST: &str = "Checked on the first partition pack of the file (after any Run-In): reported when it is the pack of a body, Generic Stream or footer partition. Such a file also has no File Header at its start (§6.1.1: the File Header, which includes the Header Partition Pack, shall be present at the start of every MXF file); that is the same fault, reported here alone and not also as NotMxf, which is for a file that does not start with a partition pack at all.";

/// The header partition is Open and no Closed footer partition carries header metadata, so the MXF file is Open.
pub static HeaderPartitionOpen: Rule<E> = Rule {
    name: "HeaderPartitionOpen",
    category: Category::Container,
    description: "The header partition is Open and no Closed footer partition carries header metadata, so the MXF file is Open.",
    example: Some("A live-streaming export shipped an OpenIncomplete Header partition and no Closed Footer partition with header metadata."),
    editions: &[
        checked(E::V2011, "6.2.4", Shall).severity(Severity::Warning).reason("§6.2.4 lets a file be Open while it is being created or received, which a validator cannot tell from the file.").interpret("The header metadata is read from a Closed footer partition when the header is Open; only a file with neither is Open.", Some("https://github.com/cinecert/asdcplib/issues/158")),
        checked(E::V2011Am1Am2, "6.2.4", Shall).severity(Severity::Warning).reason("§6.2.4 lets a file be Open while it is being created or received, which a validator cannot tell from the file.").interpret("The header metadata is read from a Closed footer partition when the header is Open; only a file with neither is Open.", Some("https://github.com/cinecert/asdcplib/issues/158")),
        checked(E::V2019, "6.2.4", Shall).severity(Severity::Warning).reason("§6.2.4 lets a file be Open while it is being created or received, which a validator cannot tell from the file.").interpret("The header metadata is read from a Closed footer partition when the header is Open; only a file with neither is Open.", Some("https://github.com/cinecert/asdcplib/issues/158")),
    ],
};

/// The header partition must carry header metadata (HeaderByteCount > 0).
pub static MissingHeaderMetadata: Rule<E> = Rule {
    name: "MissingHeaderMetadata",
    category: Category::Container,
    description: "The header partition must carry header metadata (HeaderByteCount > 0).",
    example: Some("An MXF file whose Header partition advertises HeaderByteCount = 0 — no metadata sets follow the partition pack."),
    editions: &[
        checked(E::V2011, "6.1.1", Shall),
        checked(E::V2011Am1Am2, "6.1.1", Shall),
        checked(E::V2019, "6.1.1", Shall),
    ],
};

/// A Structural Component on a Timeline Track has no Duration; it is a Best Effort property there and shall be encoded (-1 when unknown).
pub static StructuralComponentDurationMissing: Rule<E> = Rule {
    name: "StructuralComponentDurationMissing",
    category: Category::Container,
    description: "A Structural Component on a Timeline Track has no Duration; it is a Best Effort property there and shall be encoded (-1 when unknown).",
    example: Some("A timed-text track file whose Source Clip on the Timeline Track carries no Duration item."),
    editions: &[
        checked(E::V2011, "B.8", Shall).interpret("Duration is a Best Effort property on a Timeline Track (encoders shall encode it, -1 when unknown); the editorial issue on its Opt marking is open.", Some("https://github.com/SMPTE/ST377-1-full-revision/issues/18")),
        checked(E::V2011Am1Am2, "B.8", Shall).interpret("Duration is a Best Effort property on a Timeline Track (encoders shall encode it, -1 when unknown); the editorial issue on its Opt marking is open.", Some("https://github.com/SMPTE/ST377-1-full-revision/issues/18")),
        checked(E::V2019, "B.8", Shall).interpret("Duration is a Best Effort property on a Timeline Track (encoders shall encode it, -1 when unknown); the editorial issue on its Opt marking is open.", Some("https://github.com/SMPTE/ST377-1-full-revision/issues/18")),
    ],
};

/// A Strong Reference names a set the file does not have (§4.1).
pub static StrongReferenceTargetMissing: Rule<E> = Rule {
    name: "StrongReferenceTargetMissing",
    category: Category::Container,
    description: "The targets of Strong References shall be contained within the same file (§4.1, Strong Reference): a Strong Reference names an InstanceUID that no header metadata set of the file has.",
    example: Some("A Source Package whose Descriptor item names a File Descriptor set that the header metadata does not hold."),
    editions: &[
        checked(E::V2011, "4.1", Shall).interpret(STRONG_REF, None),
        checked(E::V2011Am1Am2, "4.1", Shall).interpret(STRONG_REF, None),
        checked(E::V2019, "4.1", Shall).interpret(STRONG_REF, None),
    ],
};

const STRONG_REF: &str = "Checked on the header metadata of the header partition and, when it has one, of the footer partition: every property of a set whose class the registers know, typed as a Strong Reference or as a set or array of Strong References, names an InstanceUID that a set of the header metadata (of either partition) has. Sets the registers do not know (dark metadata, which §6.7 notes a decoder may not read) are not read for references, but count as targets. The InstanceUIDs of the targets are read from the raw items of every set with 2-byte local tags and lengths (local tag 3C.0A, or the tag the Primer Pack gives the InstanceUID), so a set whose local tags the Primer Pack does not list still counts. Not checked when the header metadata cannot be read, or when a set cannot be read for its InstanceUID (a set of another local set form, a set whose items run past its length before the InstanceUID, more sets than imferno reads).";

/// File Descriptor: the Essence Container item (ContainerFormat) shall be present (Annex F.2, Req).
pub static FileDescriptorEssenceContainerMissing: Rule<E> = Rule {
    name: "FileDescriptorEssenceContainerMissing",
    category: Category::Container,
    description: "File Descriptor: the Essence Container item (ContainerFormat) is a Required property and shall be present (Annex F.2, Req).",
    example: Some("An ISXD Track File whose ISXDDataEssenceDescriptor carries no ContainerFormat item."),
    editions: &[
        checked(E::V2011, "F.2", Shall).interpret("Annex F.2 marks Essence Container Req, which §4.4 Table 3 defines as \"Shall encode\". Checked on the ISXDDataEssenceDescriptor of ISXD Track Files.", None),
        checked(E::V2011Am1Am2, "F.2", Shall).interpret("Annex F.2 marks Essence Container Req, which §4.4 Table 3 defines as \"Shall encode\". Checked on the ISXDDataEssenceDescriptor of ISXD Track Files.", None),
        checked(E::V2019, "F.2", Shall).interpret("Annex F.2 marks Essence Container Req, which §4.4 Table 3 defines as \"Shall encode\". Checked on the ISXDDataEssenceDescriptor of ISXD Track Files.", None),
    ],
};

/// The Preface EssenceContainers batch shall contain the Essence Container value of every File Descriptor (Annex A.2).
pub static PrefaceEssenceContainersIncomplete: Rule<E> = Rule {
    name: "PrefaceEssenceContainersIncomplete",
    category: Category::Container,
    description: "The Preface EssenceContainers batch shall contain all values that appear in the Essence Container property of the File Descriptors of the Top-Level File Packages (Annex A.2).",
    example: Some("An ISXD Track File whose descriptor carries the Frame Wrapped ISXD Container UL but whose Preface EssenceContainers batch lists only another container UL."),
    editions: &[
        checked(E::V2011, "A.2", Shall).interpret(PREFACE_BATCH, None),
        checked(E::V2011Am1Am2, "A.2", Shall).interpret(PREFACE_BATCH, None),
        checked(E::V2019, "A.2", Shall).interpret(PREFACE_BATCH, None),
    ],
};

const PREFACE_BATCH: &str = "Checked on every Track File against the ContainerFormat of the File Descriptors of its Essence Description; ULs are compared ignoring the version byte (byte 8), as §6.3 notes ST 336 allows. A Preface without the batch contains none of the values. In a Track File whose essence holds Encrypted Triplets, the Encrypted Essence Container label stands in the batch for the label of the essence (ST 429-6 §4), and the batch is not compared. In an IMF Track File a batch of one label that leaves out the descriptor's also names another container than the one used, which ST 2067-5 §5.2.2 reports (EssenceContainerLabelMismatch).";

/// A Closed Partition Pack's EssenceContainers batch lacks the Essence Container of a File Descriptor (§7.1).
pub static PartitionEssenceContainersIncomplete: Rule<E> = Rule {
    name: "PartitionEssenceContainersIncomplete",
    category: Category::Container,
    description: "The EssenceContainers batch of a Closed Partition Pack shall contain all values that appear in the Essence Container property of the File Descriptors of the Top-Level File Packages that describe internal essence (§7.1).",
    example: Some("A Closed header partition whose batch lists the generic JPEG 2000 container while the RGBADescriptor's ContainerFormat is a different JPEG 2000 frame-wrapped UL."),
    editions: &[
        checked(E::V2011, "7.1", Shall).interpret(PARTITION_BATCH, None),
        checked(E::V2011Am1Am2, "7.1", Shall).interpret(PARTITION_BATCH, None),
        checked(E::V2019, "7.1", Shall).interpret(PARTITION_BATCH, None),
    ],
};

const PARTITION_BATCH: &str = "Checked on the header partition pack and, when found, the footer partition pack, against the ContainerFormat of the File Descriptors without Locators in the Top-Level File Packages (the Source Packages the Material Package's Source Clips reference). ULs are compared ignoring the version byte (byte 8), as §6.3 notes ST 336 allows. An empty batch is NoEssenceContainers. The batch is read as its item count of 16-byte ULs (Table 5: Batch of UL, 8+16n bytes); the item length in its header (§4.3: the length of each element) is not checked, so a batch that gives another item length is read as ULs all the same and not reported. In an IMF Track File a batch of one label that leaves out the descriptor's also names another container than the one used, which ST 2067-5 §5.2.2 reports (EssenceContainerLabelMismatch).";

/// An Open Partition Pack's EssenceContainers batch lacks the Essence Container of a File Descriptor (§7.1, should).
pub static OpenPartitionEssenceContainersIncomplete: Rule<E> = Rule {
    name: "OpenPartitionEssenceContainersIncomplete",
    category: Category::Container,
    description: "The EssenceContainers batch of an Open Partition Pack should be complete and correct; it lacks a value that appears in the Essence Container property of a File Descriptor of a Top-Level File Package (§7.1).",
    example: Some("An Open header partition whose batch is missing the descriptor's frame-wrapped container UL."),
    editions: &[
        checked(E::V2011, "7.1", Should).interpret(OPEN_PARTITION_BATCH, None),
        checked(E::V2011Am1Am2, "7.1", Should).interpret(OPEN_PARTITION_BATCH, None),
        checked(E::V2019, "7.1", Should).interpret(OPEN_PARTITION_BATCH, None),
    ],
};

const OPEN_PARTITION_BATCH: &str = "§7.1: \"If this Partition is Open, the values should be complete and correct.\" Same comparison as PartitionEssenceContainersIncomplete.";

/// The file has no Footer Partition although its Operational Pattern is a Generalized one (§6.2.7).
pub static FooterPartitionMissing: Rule<E> = Rule {
    name: "FooterPartitionMissing",
    category: Category::Container,
    description: "The MXF file has no Footer Partition; it shall be present unless a Specialized Operational Pattern requires it to be absent or makes it optional (§6.2.7).",
    example: Some("An OP1a track file whose header partition is followed by essence but whose footer partition and Random Index Pack were cut off in transfer."),
    editions: &[
        checked(E::V2011, "6.2.7", Shall).interpret(FOOTER, None),
        checked(E::V2011Am1Am2, "6.2.7", Shall).interpret(FOOTER, None),
        checked(E::V2019, "6.2.7", Shall).interpret(FOOTER, None),
    ],
};

const FOOTER: &str = "Checked when the Operational Pattern UL is a Generalized one (§8.3.3: bytes 13 and 14 in 01h-03h). The footer is looked up from the FooterPartition item and the Random Index Pack, else by walking the KLV items from the header partition to the end of the file; when that walk cannot finish, MxfFooterNotLocated is reported instead. ST 2067-5 §5.3 makes the same demand of every IMF track file that is not being written.";

/// A Run-In precedes the Header Partition of a file with a Generalized Operational Pattern (§6.2.1).
pub static RunInPresent: Rule<E> = Rule {
    name: "RunInPresent",
    category: Category::Container,
    description: "A Run-In precedes the Header Partition; a Run-In shall not be present in Generalized Operational Patterns (§6.2.1).",
    example: Some("An OP1a track file whose header partition pack starts at byte 512, after 512 bytes of run-in."),
    editions: &[
        checked(E::V2011, "6.2.1", Shall).interpret(RUN_IN, None),
        checked(E::V2011Am1Am2, "6.2.1", Shall).interpret(RUN_IN, None),
        checked(E::V2019, "6.2.1", Shall).interpret(RUN_IN, None),
    ],
};

const RUN_IN: &str = "Checked when the Operational Pattern UL is a Generalized one (§8.3.3). ST 2067-5 §5.3 also requires the header partition of every IMF track file to start at the first byte, with no run-in.";

/// Bit 0 (marker bit) of byte 15 of a Generalized Operational Pattern UL is not 1 (§8.3.3 Table 11).
pub static OperationalPatternMarkerBit: Rule<E> = Rule {
    name: "OperationalPatternMarkerBit",
    category: Category::Container,
    description: "Bit 0 of byte 15 (the qualifier byte) of a Generalized Operational Pattern UL is the marker bit and shall be 1 (§8.3.3 Table 11).",
    example: Some("Operational Pattern UL 060e2b34.04010102.0d010201.01010000: qualifier 00h clears the marker bit."),
    editions: &[
        checked(E::V2011, "8.3.3", Shall).interpret(MARKER, None),
        checked(E::V2011Am1Am2, "8.3.3", Shall).interpret(MARKER, None),
        checked(E::V2019, "8.3.3", Shall).interpret(MARKER, None),
    ],
};

const MARKER: &str = "§8.3.3: the values of byte 15 \"shall be defined according to the entries in\" Table 11, which sets bit 0 to 1. Checked on the header partition pack when the Operational Pattern is a Generalized one.";

/// A Sequence on a Timeline Track has a Duration other than the sum of its Structural Components' Durations (Annex B.9).
pub static SequenceDurationMismatch: Rule<E> = Rule {
    name: "SequenceDurationMismatch",
    category: Category::Container,
    description: "The Duration of a Sequence strongly referenced from a Timeline Track shall equal the sum of the Durations of all its Structural Components (Annex B.9).",
    example: Some("A Sequence with Duration 1000 on the essence Timeline Track holding a single Source Clip with Duration 999."),
    editions: &[
        checked(E::V2011, "B.9", Shall).interpret(SEQUENCE_SUM, None),
        checked(E::V2011Am1Am2, "B.9", Shall).interpret(SEQUENCE_SUM, None),
        checked(E::V2019, "B.9", Shall).interpret(SEQUENCE_SUM, None),
    ],
};

const SEQUENCE_SUM: &str = "Not checked when the Sequence or one of its Structural Components has no Duration, the distinguished value -1 (unknown, Annex B.8) or a value that does not parse.";

/// The Structural Component strongly referenced from a Static Track carries a Duration (Annex B.8).
pub static StaticTrackComponentDuration: Rule<E> = Rule {
    name: "StaticTrackComponentDuration",
    category: Category::Container,
    description: "If a Structural Component is strongly referenced from a Static Track, its Duration property shall be omitted (Annex B.8).",
    example: Some("A Static Track whose Sequence carries Duration 0."),
    editions: &[
        checked(E::V2011, "B.8", Shall).interpret(STATIC, None),
        checked(E::V2011Am1Am2, "B.8", Shall).interpret(STATIC, None),
        checked(E::V2019, "B.8", Shall).interpret(STATIC, None),
    ],
};

const STATIC: &str = "Applied to the Structural Component strongly referenced from the Static Track (its Sequence). The components inside that Sequence are not constrained by B.8; DM Segments and DM Source Clips there are covered by StaticTrackDmComponentDuration (Annex B.27).";

/// A DM Segment or DM Source Clip in a Static Track carries a Duration (Annex B.27).
pub static StaticTrackDmComponentDuration: Rule<E> = Rule {
    name: "StaticTrackDmComponentDuration",
    category: Category::Container,
    description: "DM Source Clips and DM Segments in a Static Track shall not have a Duration property (Annex B.27).",
    example: Some("A DM Segment with Duration 240 in the Sequence of a Static Track carrying Dolby audio metadata."),
    editions: &[
        checked(E::V2011, "B.27", Shall).interpret(STATIC_DM, None),
        checked(E::V2011Am1Am2, "B.27", Shall).interpret(STATIC_DM, None),
        checked(E::V2019, "B.27", Shall).interpret(STATIC_DM, None),
    ],
};

const STATIC_DM: &str = "Applied to DM Segments (DescriptiveMarker) and DM Source Clips (DescriptiveClip) inside the Sequence of a Static Track. One strongly referenced from the Static Track itself is reported as StaticTrackComponentDuration (Annex B.8).";

/// The header metadata does not start with the Primer Pack (§9.1).
pub static PrimerPackNotFirst: Rule<E> = Rule {
    name: "PrimerPackNotFirst",
    category: Category::Container,
    description: "The Header Metadata shall start with the Primer Pack; at most one KLV Fill item may separate it from the Partition Pack (§9.1).",
    example: Some("A header partition whose partition pack is followed directly by the Preface set, with no Primer Pack."),
    editions: &[
        checked(E::V2011, "9.1", Shall).interpret(PRIMER, None),
        checked(E::V2011Am1Am2, "9.1", Shall).interpret(PRIMER, None),
        checked(E::V2019, "9.1", Shall).interpret(PRIMER, None),
    ],
};

const PRIMER: &str = "Checked on the header partition and on the footer partition when it carries header metadata (HeaderByteCount above 0): after the partition pack and at most one KLV Fill item, the next KLV item has to be the Primer Pack.";

/// The first set after the Primer Pack is not the Preface, or there is more than one Preface (§9.5.1).
pub static PrefaceNotRoot: Rule<E> = Rule {
    name: "PrefaceNotRoot",
    category: Category::Container,
    description: "The first Header Metadata Set after the Primer Pack shall be the Preface Set, the root of the strong reference tree that references all other sets (§9.5.1).",
    example: Some("Header metadata whose first set after the Primer Pack is an Identification set, or that holds two Preface sets."),
    editions: &[
        checked(E::V2011, "9.5.1", Shall).interpret(PREFACE, None),
        checked(E::V2011Am1Am2, "9.5.1", Shall).interpret(PREFACE, None),
        checked(E::V2019, "9.5.1", Shall).interpret(PREFACE, None),
    ],
};

const PREFACE: &str = "Checked on the header metadata of the header partition and, when it has some, of the footer partition: the first local set after the Primer Pack (KLV Fill passed over) has to be a Preface set, and there has to be no other Preface set. A second Preface cannot be strongly referenced by the first, so it breaks the rule that the Preface references all other sets.";

/// The Preface has no Content Storage strong reference, or there is no Content Storage set (Annex A.2).
pub static ContentStorageMissing: Rule<E> = Rule {
    name: "ContentStorageMissing",
    category: Category::Container,
    description: "The Preface shall carry its Content Storage strong reference (Annex A.2, Req).",
    example: Some("A Preface without a Content Storage item, or header metadata without a Content Storage set."),
    editions: &[
        checked(E::V2011, "A.2", Shall).interpret(CONTENT_STORAGE_MISSING, None),
        checked(E::V2011Am1Am2, "A.2", Shall).interpret(CONTENT_STORAGE_MISSING, None),
        checked(E::V2019, "A.2", Shall).interpret(CONTENT_STORAGE_MISSING, None),
    ],
};

const CONTENT_STORAGE_MISSING: &str = "Checked on the header metadata of the header partition and, when it has some, of the footer partition. Reported when the Preface has no Content Storage item, or when the header metadata holds no Content Storage set for it to reference.";

/// The header metadata holds more than one Content Storage set (§9.5.1).
pub static ContentStorageNotSingle: Rule<E> = Rule {
    name: "ContentStorageNotSingle",
    category: Category::Container,
    description: "The Preface shall directly or indirectly strongly reference all other Header Metadata sets (§9.5.1); a second Content Storage set cannot be referenced.",
    example: Some("Header metadata with two Content Storage sets."),
    editions: &[
        checked(E::V2011, "9.5.1", Shall).interpret(CONTENT_STORAGE, None),
        checked(E::V2011Am1Am2, "9.5.1", Shall).interpret(CONTENT_STORAGE, None),
        checked(E::V2019, "9.5.1", Shall).interpret(CONTENT_STORAGE, None),
    ],
};

const CONTENT_STORAGE: &str = "Checked on the header metadata of the header partition and, when it has some, of the footer partition. Only the Preface's Content Storage item can strongly reference a Content Storage set, and it holds one reference, so a second Content Storage set is not referenced from the Preface. A missing Content Storage is ContentStorageMissing (Annex A.2).";

/// A Track has no Sequence (Annex B.6).
pub static TrackSequenceMissing: Rule<E> = Rule {
    name: "TrackSequenceMissing",
    category: Category::Container,
    description: "A Track shall carry its Sequence, the strong reference to its Sequence set (Annex B.6, Req).",
    example: Some("A Timeline Track of the material package without a Sequence item."),
    editions: &[
        checked(E::V2011, "B.6", Shall).interpret(TRACK_SEQUENCE, None),
        checked(E::V2011Am1Am2, "B.6", Shall).interpret(TRACK_SEQUENCE, None),
        checked(E::V2019, "B.6", Shall).interpret(TRACK_SEQUENCE, None),
    ],
};

const TRACK_SEQUENCE: &str = "Checked on every Timeline, Event and Static Track set of the header metadata of the header partition and, when it has some, of the footer partition. Annex B.6 marks Sequence Req, which §4.4 Table 3 defines as \"shall encode\"; §9.5.7 adds that every track of the material package has a Sequence.";

/// A Source Package has no Descriptor item (§9.5.4).
pub static SourcePackageDescriptorMissing: Rule<E> = Rule {
    name: "SourcePackageDescriptorMissing",
    category: Category::Container,
    description: "The Source Package shall have a strong reference to a Descriptor to describe Essence (§9.5.4): a Source Package set, File Package or Physical Package, has no Descriptor item.",
    example: Some("A File Package without a Descriptor item."),
    editions: &[
        checked(E::V2011, "9.5.4", Shall).interpret(SOURCE_PACKAGE_DESCRIPTOR, None),
        checked(E::V2011Am1Am2, "9.5.4", Shall).interpret(SOURCE_PACKAGE_DESCRIPTOR, None),
        checked(E::V2019, "9.5.4", Shall).interpret(SOURCE_PACKAGE_DESCRIPTOR, None),
    ],
};

const SOURCE_PACKAGE_DESCRIPTOR: &str = "Checked on every Source Package set of the header metadata of the header partition and, when it has some, of the footer partition, top-level or lower-level: it has to carry the Descriptor item. A Descriptor item that names a set the file does not have is StrongReferenceTargetMissing (§4.1). Source Package sets whose items cannot be read (a local tag the Primer Pack does not list) are not checked.";

/// ThisPartition of a partition pack is not the offset of the partition (§7.1).
pub static ThisPartitionOffset: Rule<E> = Rule {
    name: "ThisPartitionOffset",
    category: Category::Container,
    description: "ThisPartition shall specify the byte offset of the start of the partition relative to the start of the Header Partition; in the Header Partition it shall be zero (§7.1).",
    example: Some("A footer partition pack at byte 10 485 760 whose ThisPartition is 10 485 248."),
    editions: &[
        checked(E::V2011, "7.1", Shall).interpret(THIS_PARTITION, None),
        checked(E::V2011Am1Am2, "7.1", Shall).interpret(THIS_PARTITION, None),
        checked(E::V2019, "7.1", Shall).interpret(THIS_PARTITION, None),
    ],
};

const THIS_PARTITION: &str = "Checked on every partition pack found: through the Random Index Pack, else back from the footer partition along PreviousPartition. The offset is measured from the first byte of the header partition pack key, after any run-in.";

/// The PreviousPartition of the header partition pack is not zero (§7.2.2).
pub static HeaderPreviousPartitionNotZero: Rule<E> = Rule {
    name: "HeaderPreviousPartitionNotZero",
    category: Category::Container,
    description: "The value of the PreviousPartition property of the Header Partition Pack shall be zero (§7.2.2).",
    example: Some("A header partition pack whose PreviousPartition is 16384."),
    editions: &[
        checked(E::V2011, "7.2.2", Shall).interpret(HEADER_PREVIOUS, None),
        checked(E::V2011Am1Am2, "7.2.2", Shall).interpret(HEADER_PREVIOUS, None),
        checked(E::V2019, "7.2.2", Shall).interpret(HEADER_PREVIOUS, None),
    ],
};

const HEADER_PREVIOUS: &str = "Checked on the header partition pack when the partitions of the file can be found (through the Random Index Pack, else back from the footer partition along PreviousPartition).";

/// The Index Edit Rate of an index table segment is not the Edit Rate of the Essence Track (§11.2.3).
pub static IndexEditRateNotTrackEditRate: Rule<E> = Rule {
    name: "IndexEditRateNotTrackEditRate",
    category: Category::Container,
    description: "The Edit Rate of an Index Table Segment shall be that of every Track it indexes, and all segments of one IndexSID shall share it (§11.2.3, condition 7 under Table 26): a segment of the file gives another rate than the Essence Track of the top-level File Package.",
    example: Some("An index table segment with IndexEditRate 24/1 in a file whose Essence Track has EditRate 25/1."),
    editions: &[
        checked(E::V2011, "11.2.3", Shall).interpret(INDEX_RATE, None),
        checked(E::V2011Am1Am2, "11.2.3", Shall).interpret(INDEX_RATE, None),
        checked(E::V2019, "11.2.3", Shall).interpret(INDEX_RATE, None),
    ],
};

const INDEX_RATE: &str = "Condition 7 under Table 26 asks the Index Edit Rate of a segment to equal the Edit Rate of the tracks it indexes, and the segments of one IndexSID to share one rate. Checked on the distinct Index Edit Rates of all index table segments found, against the EditRate of the Essence Track of the top-level File Package (the Timeline Track the File Descriptor's LinkedTrackID names); the Timecode Track and the Material Package tracks are not compared, nor the segments with each other except through that rate. Not checked on IAB Track Files, which ST 2067-201's IndexEditRateMismatch checks instead, nor when the rates cannot be read.";

/// The PreviousPartition of a body or footer partition pack is not the
/// offset of the partition before it (§7.1; §7.3.2 and §7.4.2 ask for it
/// to be correctly completed).
pub static PreviousPartitionOffset: Rule<E> = Rule {
    name: "PreviousPartitionOffset",
    category: Category::Container,
    description: "PreviousPartition shall specify the byte offset of the start of the previous Partition relative to the start of the Header Partition (§7.1); Body and Footer Partition Packs shall give it correctly.",
    example: Some("A footer partition pack at byte 18 000 whose PreviousPartition is 18 000 (itself) instead of the body partition at byte 9 000."),
    editions: &[
        checked(E::V2011, "7.1", Shall).interpret(PREVIOUS_PARTITION, None),
        checked(E::V2011Am1Am2, "7.1", Shall).interpret(PREVIOUS_PARTITION, None),
        checked(E::V2019, "7.1", Shall).interpret(PREVIOUS_PARTITION, None),
    ],
};

const PREVIOUS_PARTITION: &str = "Checked on every partition pack after the first, when the partitions are found through the Random Index Pack: the previous partition is the one before it in file order. When the partitions are found by walking PreviousPartition back from the footer, the chain itself is what is read and is not checked against itself. A PreviousPartition that names a partition pack the Random Index Pack does not list is RandomIndexPackIncomplete.";

/// An entry of the Random Index Pack does not give the offset of a
/// partition pack (§12.2).
pub static RandomIndexPackOffset: Rule<E> = Rule {
    name: "RandomIndexPackOffset",
    category: Category::Container,
    description: "The structure of the Random Index Pack value shall be as given in Table 30 (§12.2): each pair relates the Byte Offset of the first byte of the Key of the Partition Pack of a Partition to the BodySID in that Partition, and every Partition shall be indexed if the Random Index Pack exists. A Byte Offset where no valid partition pack starts breaks both.",
    example: Some("A Random Index Pack whose second entry gives byte offset 7, inside the header partition pack, where no partition pack key starts."),
    editions: &[
        checked(E::V2011, "12.2", Shall).interpret(RIP_OFFSET, None),
        checked(E::V2011Am1Am2, "12.2", Shall).interpret(RIP_OFFSET, None),
        checked(E::V2019, "12.2", Shall).interpret(RIP_OFFSET, None),
    ],
};

const RIP_OFFSET: &str = "Checked when the Random Index Pack can be read: at each Byte Offset, counted from the first byte of the header partition pack key (after any run-in), a valid partition pack key and value shall start; an offset past the end of the file or into the middle of an item has none. The partitions are then found back from the footer along PreviousPartition, so the other partition checks still run.";

/// A partition the Random Index Pack does not list (§12.2).
pub static RandomIndexPackIncomplete: Rule<E> = Rule {
    name: "RandomIndexPackIncomplete",
    category: Category::Container,
    description: "If an MXF file contains N Partitions the RIP Table shall contain N pairs, and every Partition shall be indexed if the Random Index Pack exists (§12.2): a partition pack is missing from the Random Index Pack.",
    example: Some("A Random Index Pack listing the header and footer partitions of a file with a body partition at byte 9 000 between them."),
    editions: &[
        checked(E::V2011, "12.2", Shall).interpret(RIP_INCOMPLETE, None),
        checked(E::V2011Am1Am2, "12.2", Shall).interpret(RIP_INCOMPLETE, None),
        checked(E::V2019, "12.2", Shall).interpret(RIP_INCOMPLETE, None),
    ],
};

const RIP_INCOMPLETE: &str = "Checked when every entry of the Random Index Pack is a partition pack: a partition pack named by the PreviousPartition of a listed partition, between it and the listed partition before it, is a partition the Random Index Pack does not list. Reported instead of PreviousPartitionOffset for that partition. Partitions no PreviousPartition names are not looked for.";

/// An entry of the Random Index Pack gives another BodySID than the
/// partition pack it points at (§12.2).
pub static RandomIndexPackBodySid: Rule<E> = Rule {
    name: "RandomIndexPackBodySid",
    category: Category::Container,
    description: "Each pair of values of the Random Index Pack relates the Byte Offset of the first byte of the Key of the Partition Pack of a Partition to the BodySID in that Partition (§12.2): an entry gives another BodySID than the partition pack at its offset.",
    example: Some("A Random Index Pack whose entry for the essence partition gives BodySID 0 while that partition pack gives BodySID 1."),
    editions: &[
        checked(E::V2011, "12.2", Shall).interpret(RIP_BODY_SID, None),
        checked(E::V2011Am1Am2, "12.2", Shall).interpret(RIP_BODY_SID, None),
        checked(E::V2019, "12.2", Shall).interpret(RIP_BODY_SID, None),
    ],
};

const RIP_BODY_SID: &str = "Checked when the Random Index Pack can be read: for each entry whose Byte Offset is that of a partition pack (counted from the first byte of the header partition pack key), its BodySID is compared with the BodySID of that partition pack. An entry where no partition pack starts is RandomIndexPackOffset.";

/// A KLV item whose length runs past the next partition or the end of the
/// file (§6.3.1).
pub static KlvLengthOverrun: Rule<E> = Rule {
    name: "KlvLengthOverrun",
    category: Category::Container,
    description: "MXF files shall consist of a contiguous sequence of KLV coded data packets; all data within an MXF file (except for the optional Run-In) shall be KLV coded with no gaps (§6.3.1): a KLV item declares a length that runs past the partition pack of the next partition or the end of the file.",
    example: Some("A Primer Pack whose BER length says 2^63-1 bytes in a 20 KiB file."),
    editions: &[
        checked(E::V2011, "6.3.1", Shall).interpret(KLV_OVERRUN, None),
        checked(E::V2011Am1Am2, "6.3.1", Shall).interpret(KLV_OVERRUN, None),
        checked(E::V2019, "6.3.1", Shall).interpret(KLV_OVERRUN, None),
    ],
};

const KLV_OVERRUN: &str = "Checked when the partitions of the file can be found (through the Random Index Pack, else back from the footer along PreviousPartition): the KLV items of each partition are walked by their lengths from the end of the partition pack; an item that ends past the next partition pack (past the end of the file after the last) is reported. The walk of a partition stops at bytes that do not start with an SMPTE key (06.0E.2B.34) and at a length field it cannot read (a BER length over 9 bytes). Items that end short of the next partition, leaving a gap, are not reported. An item of the header metadata or of the index tables that runs into the next partition also leaves the HeaderByteCount or IndexByteCount of its partition pack (§7.1) short of the bytes the items declare, as the counts give the bytes written; imferno does not compare those counts with the items, so that is not reported on its own.";

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &NotMxf,
    &NoEssenceContainers,
    &NonHeaderFirstPartition,
    &HeaderPartitionOpen,
    &MissingHeaderMetadata,
    &StructuralComponentDurationMissing,
    &FileDescriptorEssenceContainerMissing,
    &PrefaceEssenceContainersIncomplete,
    &PartitionEssenceContainersIncomplete,
    &OpenPartitionEssenceContainersIncomplete,
    &FooterPartitionMissing,
    &RunInPresent,
    &OperationalPatternMarkerBit,
    &SequenceDurationMismatch,
    &StaticTrackComponentDuration,
    &StaticTrackDmComponentDuration,
    &PrimerPackNotFirst,
    &PrefaceNotRoot,
    &ContentStorageMissing,
    &ContentStorageNotSingle,
    &TrackSequenceMissing,
    &SourcePackageDescriptorMissing,
    &StrongReferenceTargetMissing,
    &ThisPartitionOffset,
    &HeaderPreviousPartitionNotZero,
    &IndexEditRateNotTrackEditRate,
    &PreviousPartitionOffset,
    &RandomIndexPackOffset,
    &RandomIndexPackIncomplete,
    &RandomIndexPackBodySid,
    &KlvLengthOverrun,
];
