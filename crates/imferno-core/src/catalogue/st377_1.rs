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
use crate::diagnostics::rule::{absent, checked, AnyRule, Rule, Spec};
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

/// A set is the target of more than one Strong Reference (§4.1).
pub static StrongReferenceTargetShared: Rule<E> = Rule {
    name: "StrongReferenceTargetShared",
    category: Category::Container,
    description: "Strong References indicate a one-to-one relationship (§4.1, Strong Reference; Table 2): the referencing set owns the set it references, so no set is the target of two Strong References.",
    example: Some("A Sequence whose StructuralComponents batch lists the same Source Clip twice."),
    editions: &[
        checked(E::V2011, "4.1", Shall).interpret(STRONG_REF_SHARED, None),
        checked(E::V2011Am1Am2, "4.1", Shall).interpret(STRONG_REF_SHARED, None),
        checked(E::V2019, "4.1", Shall).interpret(STRONG_REF_SHARED, None),
    ],
};

/// The Primary Package names a set the file does not have (§4.1).
pub static InFileWeakReferenceTargetMissing: Rule<E> = Rule {
    name: "InFileWeakReferenceTargetMissing",
    category: Category::Container,
    description: "The targets of In-File Weak References shall be contained within the same file (§4.1, In-File Weak Reference): the Preface's Primary Package, an In-file WeakRef (Package), names an InstanceUID that no header metadata set of the file has.",
    example: Some("A Preface whose PrimaryPackage names an InstanceUID that no Package of the file has."),
    editions: &[
        checked(E::V2011, "4.1", Shall).interpret(IN_FILE_WEAK_REF, None),
        checked(E::V2011Am1Am2, "4.1", Shall).interpret(IN_FILE_WEAK_REF, None),
        checked(E::V2019, "4.1", Shall).interpret(IN_FILE_WEAK_REF, None),
    ],
};

/// The Primary Package names a set that is not a Package (§4.1).
pub static InFileWeakReferenceTargetType: Rule<E> = Rule {
    name: "InFileWeakReferenceTargetType",
    category: Category::Container,
    description: "In-File Weak References shall be typed (§4.1, In-File Weak Reference): the Preface's Primary Package is an In-file WeakRef (Package), so the set it names is a Package.",
    example: Some("A Preface whose PrimaryPackage names the InstanceUID of a Track set."),
    editions: &[
        checked(E::V2011, "4.1", Shall).interpret(IN_FILE_WEAK_REF_TYPE, None),
        checked(E::V2011Am1Am2, "4.1", Shall).interpret(IN_FILE_WEAK_REF_TYPE, None),
        checked(E::V2019, "4.1", Shall).interpret(IN_FILE_WEAK_REF_TYPE, None),
    ],
};

const IN_FILE_WEAK_REF: &str = "Annex A.2 types the Preface's Primary Package as an In-file WeakRef (Package) whose value is the Instance UID of the Package; it is the one property of ST 377-1 typed as an In-file WeakRef. Checked on the Preface of the header metadata of the header partition and, when it has one, of the footer partition: the InstanceUID the Primary Package names is that of a set of the header metadata (of either partition). Not checked when a set of either copy cannot be read for its InstanceUID, as for StrongReferenceTargetMissing.";

const IN_FILE_WEAK_REF_TYPE: &str = "Annex A.2 types the Preface's Primary Package as an In-file WeakRef (Package). Checked on the Preface of the header metadata of the header partition and, when it has one, of the footer partition: the set with the InstanceUID the Primary Package names is a Material Package or a Source Package. A Primary Package that names no set is InFileWeakReferenceTargetMissing.";

/// A set of the header metadata is not reached from the Preface (§9.5.1).
pub static SetNotReachedFromPreface: Rule<E> = Rule {
    name: "SetNotReachedFromPreface",
    category: Category::Container,
    description: "The Preface Set shall directly or indirectly strongly reference all other Header Metadata Sets (§9.5.1): a set is not reached from the Preface by any chain of Strong References.",
    example: Some("An Identification set that the Preface's Identifications batch does not list."),
    editions: &[
        checked(E::V2011, "9.5.1", Shall).interpret(NOT_REACHED, None),
        checked(E::V2011Am1Am2, "9.5.1", Shall).interpret(NOT_REACHED, None),
        checked(E::V2019, "9.5.1", Shall).interpret(NOT_REACHED, None),
    ],
};

/// An item of a header metadata set is not as long as its type (§4.4 Len, §4.2, §4.3).
pub static ItemLengthMismatch: Rule<E> = Rule {
    name: "ItemLengthMismatch",
    category: Category::Container,
    description: "An item of a header metadata set is not as long as its type: the Len column of the set tables (§4.4, \"the length of the value in bytes where known\") gives every item of a type of fixed size its length: 2 bytes for a UInt16, 8 for a Rational, 16 for a UL, 32 for a Package ID.",
    example: Some("A Preface whose Version item (Version Type, 2 bytes) is written as 1 byte."),
    editions: &[
        checked(E::V2011, "4.4", Shall).interpret(ITEM_LENGTH, None),
        checked(E::V2011Am1Am2, "4.4", Shall).interpret(ITEM_LENGTH, None),
        checked(E::V2019, "4.4", Shall).interpret(ITEM_LENGTH, None),
    ],
};

/// An Array or Batch item does not have the 8-byte header its length and type ask (§4.3).
pub static ArrayLengthMismatch: Rule<E> = Rule {
    name: "ArrayLengthMismatch",
    category: Category::Container,
    description: "An Array or Batch is an 8-byte header (the number of elements and the length of each, UInt32) followed by the elements, of a fixed size (§4.3): an Array or Batch item whose header gives another element length than its type's, or whose elements do not fill its length.",
    example: Some("A Content Storage whose Packages batch says it holds 3 strong references of 16 bytes but is 40 bytes long."),
    editions: &[
        checked(E::V2011, "4.3", Shall).interpret(ARRAY_LENGTH, None),
        checked(E::V2011Am1Am2, "4.3", Shall).interpret(ARRAY_LENGTH, None),
        checked(E::V2019, "4.3", Shall).interpret(ARRAY_LENGTH, None),
    ],
};

/// The items ItemLengthMismatch and ArrayLengthMismatch read.
macro_rules! items_read {
    () => {
        "Read on the sets with 2-byte local tags and lengths of the header metadata of the header partition and, when it has one, of the footer partition (one finding when both copies have the same fault). The type of an item is the one the SMPTE registers give it. The items read are those of the set tables of the edition: items of a class of Table 17 or of a class it derives from (Interchange Object, Generic Package, Source Reference and so on), less the items the registers add to those classes that the edition's tables do not list (AAF properties, items of other specifications such as the mastering display items, and, in 2011 without its amendments, the items Amendments 1 and 2 add). Items and sets the registers do not know (dark metadata, §6.7) are not read, nor are items of the classes of other specifications."
    };
}

const ITEM_LENGTH: &str = concat!("No sentence says the value of an item is as long as its type; the Len column and the types of §4.2 and §4.3 say it together: a UInt16 is 2 bytes, a Boolean 1, a Rational 8, a Timestamp 8, a ProductVersion 10 (five UInt16, the Release value included, which the registers base on UInt8), a UL, UUID or reference 16, a Package ID 32. Only types of a fixed size are compared; strings and other values of variable length are not. ", items_read!());

const ARRAY_LENGTH: &str = concat!("The Len column gives an Array or Batch as 8+16n (StrongRef, UL) or 8+4n (UInt32, Int32). Reported when the value is shorter than the header, when the header's element length is not the size of the element type, or when 8 + count x element length is not the item's length. An empty Array or Batch (8 bytes, count 0) passes whatever element length its header gives (writers put 0 there). An array of bytes (a DataValue) has no header and is not read. ", items_read!());

const NOT_REACHED: &str = "Checked on the header metadata of the header partition and, when it has one, of the footer partition, each copy on its own: starting at the Preface, the Strong References read as for StrongReferenceTargetMissing are followed, and a set with an InstanceUID that none of them reaches is reported. A copy is not checked when one of its sets is of a class the registers do not know (dark metadata, whose references are not read, so what it reaches is not known), when a set cannot be read, or when it does not have one Preface (PrefaceNotRoot).";

const STRONG_REF_SHARED: &str = "§4.1 defines a Strong Reference as a one-to-one relationship in which the referencing object owns the referenced, and Table 2 lists it as One-to-One; §6.8 (informative) notes that every set is strongly referenced from the Preface. Checked on the header metadata of the header partition and of the footer partition, each copy on its own (the footer's copy repeats the header's): two Strong References in one copy, in one set or in two, that name the same InstanceUID. Read from the same Strong References as StrongReferenceTargetMissing: sets of classes the registers do not know are not read for their references. A file that breaks this is not converted to RegXML (the conversion would write the shared set once per reference).";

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

const PARTITION_BATCH: &str = "Checked on the header partition pack, the footer partition pack when found, and the body partition packs found through the Random Index Pack or back from the footer along PreviousPartition (Generic Stream partitions left out; of the body partition packs only the first that lacks a value is reported), against the ContainerFormat of the File Descriptors without Locators in the Top-Level File Packages (the Source Packages the Material Package's Source Clips reference). ULs are compared ignoring the version byte (byte 8), as §6.3 notes ST 336 allows. An empty batch is NoEssenceContainers. The batch is read as its item count of 16-byte ULs (Table 5: Batch of UL, 8+16n bytes); the item length in its header (§4.3: the length of each element) is not checked, so a batch that gives another item length is read as ULs all the same and not reported. In an IMF Track File a batch of one label that leaves out the descriptor's also names another container than the one used, which ST 2067-5 §5.2.2 reports (EssenceContainerLabelMismatch).";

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

const KLV_OVERRUN: &str = "Checked when the partitions of the file can be found (through the Random Index Pack, else back from the footer along PreviousPartition): the KLV items of each partition are walked by their lengths from the end of the partition pack; an item that ends past the next partition pack (past the end of the file after the last) is reported. The walk of a partition stops at bytes that do not start with an SMPTE key (06.0E.2B.34) and at a length field it cannot read (a BER length over 9 bytes). Bytes left after the last item that do not make up an item are KlvNotContiguous. An item of the header metadata or of the index tables that runs into the next partition also leaves the HeaderByteCount or IndexByteCount of its partition pack (§7.1) short of the bytes the items declare, as the counts give the bytes written; that is HeaderByteCountMismatch or IndexByteCountMismatch only when the walk reaches the partition's essence or end, which the overrun stops it from doing.";

/// A rule of the Container category checked at the same clause, with the
/// same reading, in every edition.
macro_rules! rule {
    ($(#[$m:meta])* $name:ident, $strength:ident, $clause:literal, $desc:literal,
     $example:literal, $interp:expr) => {
        $(#[$m])*
        pub static $name: Rule<E> = Rule {
            name: stringify!($name),
            category: Category::Container,
            description: $desc,
            example: Some($example),
            editions: &[
                checked(E::V2011, $clause, $strength).interpret($interp, None),
                checked(E::V2011Am1Am2, $clause, $strength).interpret($interp, None),
                checked(E::V2019, $clause, $strength).interpret($interp, None),
            ],
        };
    };
}

rule!(
    /// A second header partition pack (§6.2.5).
    HeaderPartitionNotSingle, Shall, "6.2.5",
    "An MXF file has one Header Partition only (§6.2.5): a partition after the first carries a header partition pack.",
    "A Track File whose third partition pack has the header partition key (byte 14 02h).",
    "Checked on the partition packs found through the Random Index Pack, else back from the footer along PreviousPartition, when the first of them is a header partition pack (a file that does not start with one is NonHeaderFirstPartition)."
);

rule!(
    /// A footer partition that is not the last partition, or a second
    /// footer partition (§6.2.7).
    FooterPartitionNotLast, Shall, "6.2.7",
    "The Footer Partition, when present, is the last Partition of the file, and a file has at most one (§6.2.7): a footer partition pack is followed by another partition pack.",
    "A Track File with a footer partition pack between two body partitions, or with two footer partition packs.",
    "Checked on the partition packs found through the Random Index Pack, else back from the footer along PreviousPartition: a footer partition pack that is not the last of them is reported, which also covers a second footer partition (the first is then not last). Items after the footer partition that are not partition packs are not looked for."
);

rule!(
    /// A partition pack key byte that Tables 4, 6, 7 and 8 do not allow
    /// (§7.1).
    PartitionPackKeyInvalid, Shall, "7.1",
    "The key of a Partition Pack has the value Table 4 gives, with the Partition Status Tables 6 to 8 allow for its kind (§7.1): a partition pack key has another Structure Designator, Partition Status or reserved byte.",
    "A footer partition pack whose key byte 15 is 03h (Open and Complete), which Table 8 does not allow; or a body partition pack whose reserved byte 16 is 01h.",
    PACK_KEY
);

const PACK_KEY: &str = "A partition pack is recognised by key bytes 1-6 and 9-13 and by byte 14 (02h-04h). Checked on each one found (through the Random Index Pack, else back from the footer): byte 7 (Structure Designator) is 01h, byte 16 (reserved) is 00h, and byte 15 (Partition Status) is 01h-04h for a header partition pack (Table 6) and 02h or 04h for a footer partition pack (Table 8: Open footers are not permitted). Byte 15 11h on a body partition pack marks a Generic Stream Partition (ST 410), which §7.1 lets other MXF standards define, and is accepted; any other value outside 01h-04h on a body partition pack may be one another MXF standard defines, and is PartitionStatusUnknown (a Warning) rather than this rule. An Open footer partition pack with header metadata is reported by ST 2067-5 FooterNotClosedComplete instead.";

/// A body partition pack key gives a Partition Status that is neither one
/// of Table 7 nor the Generic Stream Partition's (ST 410); a Warning, as
/// other MXF standards may define more values (§7.1).
pub static PartitionStatusUnknown: Rule<E> = Rule {
    name: "PartitionStatusUnknown",
    category: Category::Container,
    description: "Byte 15 of a Body Partition Pack key gives the Partition Status, 01h to 04h (§7.3.1 Table 7); by the text under Table 4, other MXF standards that define other types of partitions may define additional values: a body partition pack key gives a value that is neither, as far as imferno knows.",
    example: Some("A body partition pack whose key byte 15 is 05h."),
    editions: &[
        checked(E::V2011, "7.3.1", Shall).severity(Severity::Warning).reason(STATUS_UNKNOWN_REASON).interpret(STATUS_UNKNOWN, None),
        checked(E::V2011Am1Am2, "7.3.1", Shall).severity(Severity::Warning).reason(STATUS_UNKNOWN_REASON).interpret(STATUS_UNKNOWN, None),
        checked(E::V2019, "7.3.1", Shall).severity(Severity::Warning).reason(STATUS_UNKNOWN_REASON).interpret(STATUS_UNKNOWN, None),
    ],
};

const STATUS_UNKNOWN_REASON: &str = "§7.1 lets other MXF standards that define other types of partitions define additional values of byte 15, so the pack may belong to a partition type imferno does not know; it knows only the Generic Stream Partition of ST 410 (11h).";

const STATUS_UNKNOWN: &str = "Checked on the body partition packs found (through the Random Index Pack, else back from the footer) whose Structure Designator and reserved byte are right (else PartitionPackKeyInvalid reports the pack): byte 15 is 01h-04h, or 11h for a Generic Stream Partition (ST 410). The pack is otherwise read as a body partition pack. A header or footer partition pack with another value is PartitionPackKeyInvalid, as Tables 6 and 8 list the values of those kinds.";

rule!(
    /// The pairs of the Random Index Pack are not in ascending offset
    /// order (§12.2).
    RandomIndexPackOrder, Shall, "12.2",
    "The pairs of the Random Index Pack are stored in ascending Byte Offset order (§12.2): a pair gives an offset that is not above the one before it.",
    "A Random Index Pack listing the footer partition before the body partition.",
    "Checked when the Random Index Pack can be read: each Byte Offset has to be greater than the one before it, so a pair given twice is reported too. Whether each offset is that of a partition pack is RandomIndexPackOffset."
);

rule!(
    /// The partition packs of one file give different Major or Minor
    /// Versions (§7.1).
    PartitionVersionMismatch, Shall, "7.1",
    "Major Version and Minor Version are the same in every Partition Pack of a file (§7.1): a partition pack gives another version than the header partition pack.",
    "A Track File whose header and essence partition packs give version 1.3 and whose index partition pack gives 1.2.",
    "Checked on every partition pack found (through the Random Index Pack, else back from the footer), Generic Stream partition packs included, against the header partition pack. The value of the header partition pack itself is PartitionMajorVersion and PartitionMinorVersion."
);

rule!(
    /// Major Version is not 0001h (§7.1 Table 5).
    PartitionMajorVersion, Shall, "7.1",
    "The Major Version of a Partition Pack is set to 0001h (§7.1 Table 5): the header partition pack gives another value.",
    "A header partition pack whose Major Version is 0002h.",
    "Checked on the header partition pack; another partition pack that differs from it is PartitionVersionMismatch."
);

/// Minor Version is not 0003h (§7.1 Table 5); a Warning, as a rewritten
/// 2004 file may keep 0002h.
pub static PartitionMinorVersion: Rule<E> = Rule {
    name: "PartitionMinorVersion",
    category: Category::Container,
    description: "The Minor Version of a Partition Pack is set to 0003h (§7.1 Table 5): the header partition pack gives another value.",
    example: Some("A header partition pack whose Minor Version is 0002h, the value of SMPTE 377M-2004 files."),
    editions: &[
        checked(E::V2011, "7.1", Shall).severity(Severity::Warning).reason("§5.2.3 asks an encoder that rewrites a 2004 file to keep its 2004 version numbers unless it is sure the result conforms to this edition, so 0002h can be right for such a file; whether a file was rewritten is not recorded in it.").interpret(MINOR, None),
        checked(E::V2011Am1Am2, "7.1", Shall).severity(Severity::Warning).reason("§6.5 asks an encoder that rewrites a 2004 file to keep its 2004 version numbers unless it is sure the result conforms to this edition, so 0002h can be right for such a file; whether a file was rewritten is not recorded in it.").interpret(MINOR, None),
        checked(E::V2019, "7.1", Shall).severity(Severity::Warning).reason("§6.5 asks an encoder that rewrites a 2004 file to keep its 2004 version numbers unless it is sure the result conforms to this edition, so 0002h can be right for such a file; whether a file was rewritten is not recorded in it.").interpret(MINOR, None),
    ],
};

const MINOR: &str = "Checked on the header partition pack; another partition pack that differs from it is PartitionVersionMismatch.";

rule!(
    /// A partition pack names another Operational Pattern than the header
    /// partition pack (§7.1).
    PartitionOperationalPatternMismatch, Shall, "7.1",
    "The Operational Pattern item of a Partition Pack is the UL of the Operational Pattern of the file (§7.1): a body or footer partition pack names another one than the header partition pack.",
    "A footer partition pack whose Operational Pattern qualifier byte is 09h while the header partition pack's is 01h.",
    "Compared with the header partition pack, the version byte (byte 8) ignored. A partition pack whose UL is not OP1a, or a header partition pack that is not, is reported by ST 2067-2 OperationalPatternNotOP1A, which IMF Track Files are checked against, and not again here: what is left are differences in the bytes OP1a leaves open, the registry designator (byte 6), the qualifier (byte 15) and the reserved byte 16."
);

/// FooterPartition is not the offset of the footer partition (§7.1, with
/// the rules of §7.2.2, §7.3.2 and §7.4.2).
pub static FooterPartitionOffset: Rule<E> = Rule {
    name: "FooterPartitionOffset",
    category: Category::Container,
    description: "FooterPartition gives the byte offset of the Footer Partition from the start of the Header Partition, set by the rules for each kind of Partition Pack (§7.1): a partition pack gives another value.",
    example: Some("A footer partition pack at byte 9 000 whose FooterPartition is 8 000; or, in the 2011 text, a Closed body partition pack whose FooterPartition is 0."),
    editions: &[
        checked(E::V2011, "7.1", Shall).interpret(FOOTER_OFFSET_2011, None),
        checked(E::V2011Am1Am2, "7.1", Shall).interpret(FOOTER_OFFSET_AM2, None),
        checked(E::V2019, "7.1", Shall).interpret(FOOTER_OFFSET_AM2, None),
    ],
};

const FOOTER_OFFSET_2011: &str = "Checked when the partitions are found (through the Random Index Pack, else back from the footer) and the last of them is the only footer partition: the footer partition pack gives its own offset (§7.4.2); a Closed header or body partition pack gives the footer's offset (§7.2.2, §7.3.2, and §6.2.7: non-zero in any Closed partition pack); an Open one the footer's offset or 0. Generic Stream partition packs (ST 410) are not checked. A footer partition pack whose ThisPartition is wrong as well is also ThisPartitionOffset, for that other item. In a file without a footer partition, which FooterPartitionMissing reports, FooterPartition is not looked at.";

const FOOTER_OFFSET_AM2: &str = "Checked when the partitions are found (through the Random Index Pack, else back from the footer) and the last of them is the only footer partition: the footer partition pack gives its own offset (§7.4.2); a header or body partition pack, Open or Closed, gives the footer's offset or 0 (§7.2.2 and §7.3.2 as Amendment 2:2012 changed them). A Closed one that gives 0 is ClosedPartitionFooterPartitionZero (§6.2.7). Generic Stream partition packs (ST 410) are not checked. A footer partition pack whose ThisPartition is wrong as well is also ThisPartitionOffset, for that other item. In a file without a footer partition, which FooterPartitionMissing reports, FooterPartition is not looked at.";

/// A Closed header or body partition pack whose FooterPartition is 0
/// while the file has a footer (§6.2.7); in the 2011 text
/// FooterPartitionOffset reports it.
pub static ClosedPartitionFooterPartitionZero: Rule<E> = Rule {
    name: "ClosedPartitionFooterPartitionZero",
    category: Category::Container,
    description: "Any Closed Partition Pack indicates the presence and location of the Footer Partition by a non-zero FooterPartition (§6.2.7): a Closed header or body partition pack gives 0 although the file has a footer partition.",
    example: Some("A Closed Complete body partition pack whose FooterPartition is 0, in a file whose footer partition is at byte 79 481 686."),
    editions: &[
        absent(E::V2011).verified().interpret("In the 2011 text §7.2.2 and §7.3.2 also ask a Closed header or body partition pack for the footer's offset; FooterPartitionOffset reports that pack (an Error), so it is not reported twice.", None),
        checked(E::V2011Am1Am2, "6.2.7", Shall).severity(Severity::Warning).reason(CLOSED_ZERO_REASON).interpret(CLOSED_ZERO, None),
        checked(E::V2019, "6.2.7", Shall).severity(Severity::Warning).reason(CLOSED_ZERO_REASON).interpret(CLOSED_ZERO, None),
    ],
};

const CLOSED_ZERO_REASON: &str = "Contested: §6.2.7 asks any Closed partition pack for a non-zero FooterPartition, while §7.2.2 and §7.3.2, as Amendment 2:2012 changed them, let a Closed header or body partition pack give the footer's offset or zero.";

const CLOSED_ZERO: &str = "Checked when the partitions are found (through the Random Index Pack, else back from the footer) and the last of them is the only footer partition: a header or body partition pack whose status is Closed (key byte 15 02h or 04h) and whose FooterPartition is 0. Generic Stream partition packs are not checked. A non-zero value other than the footer's offset is FooterPartitionOffset.";

rule!(
    /// The footer partition pack gives a BodySID or BodyOffset (§7.4.2).
    FooterPartitionBodyNotZero, Shall, "7.4.2",
    "BodyOffset and BodySID of the Footer Partition Pack are zero, as a footer holds no Essence Container (§7.4.2): the footer partition pack gives another value.",
    "A footer partition pack with BodySID 1.",
    "Checked on every footer partition pack found (through the Random Index Pack, else back from the footer). A Random Index Pack entry that gives the footer BodySID 0 while its pack gives another value is not also reported as RandomIndexPackBodySid: the entry is the one that is right."
);

rule!(
    /// A partition pack gives a BodySID but no essence follows (§7.1).
    BodySidWithoutEssence, Shall, "7.1",
    "BodySID is zero when the Partition holds no Essence Container data (§7.1): a header or body partition pack gives a BodySID but no essence follows its header metadata and index table segments.",
    "A body partition holding only index table segments whose partition pack gives BodySID 1.",
    ESSENCE_SID
);

rule!(
    /// Essence follows a partition pack whose BodySID is zero (§7.1).
    EssenceWithoutBodySid, Shall, "7.1",
    "BodySID gives the Stream ID of the Essence Container in the Partition, non-zero when it holds Essence Container data (§7.1): essence follows a header or body partition pack whose BodySID is 0.",
    "A body partition holding frame-wrapped picture elements whose partition pack gives BodySID 0.",
    ESSENCE_SID
);

const ESSENCE_SID: &str = "Checked on the header and body partition packs found (through the Random Index Pack, else back from the footer), Generic Stream partitions left out. A partition holds essence when, between the end of its header metadata (HeaderByteCount taken as given) and the next partition pack, a KLV item occurs that is not KLV Fill, a partition pack, the Random Index Pack, or a header metadata, primer, index table or descriptive metadata set or pack (keys 060e2b34.xxxxxxxx.0d0101, 0d0102 and 0d0104). The items are walked by their lengths, so index table segments that IndexByteCount leaves out do not hide the essence after them. When the walk cannot tell (bytes that are not an SMPTE key, a length that cannot be read or that runs past the next partition pack), neither rule is reported for the partition, and the other partition rules take it as holding essence when it gives a BodySID. A Random Index Pack entry that gives the partition the BodySID its pack should give is not also reported as RandomIndexPackBodySid. The footer partition is FooterPartitionBodyNotZero.";

rule!(
    /// A partition pack's IndexSID is not that of its index table segments
    /// (§7.1).
    PartitionIndexSidMismatch, Shall, "7.1",
    "IndexSID gives the Stream ID of the Index Table Segments in the Partition and is zero when there are none, so the segments of one Partition share it (§7.1): a partition pack gives another IndexSID than its segments, or one without segments.",
    "A body partition holding index table segments of IndexSID 2 whose partition pack gives IndexSID 0.",
    "Checked on every partition pack found (through the Random Index Pack, else back from the footer) against the index table segments read from its IndexByteCount. A segment without an IndexSID item is IndexSegmentStreamIdMissing and is not compared."
);

rule!(
    /// An index table segment without IndexSID or BodySID (§11.2.1).
    IndexSegmentStreamIdMissing, Shall, "11.2.1",
    "Every Index Table Segment gives the IndexSID of the Index Table it is part of and the BodySID of the Essence Container it indexes (§11.2.1): a segment lacks one of the two items.",
    "An index table segment without a BodySID item (local tag 3F07).",
    "Checked on the index table segments of every partition found (through the Random Index Pack, else back from the footer). The items are found by their static local tags (3F06 IndexSID, 3F07 BodySID) with a 4-byte value."
);

rule!(
    /// The Essence Container Data set does not give the BodySID of the
    /// essence partitions (§9.4.3).
    EssenceContainerDataSidMismatch, Shall, "9.4.3",
    "Each EssenceContainerData set has a BodySID that identifies the Partitions holding its Essence Container (§9.4.3): an essence partition uses a BodySID no set gives, or a set's BodySID names no essence partition.",
    "A Track File whose essence partitions use BodySID 1 while the EssenceContainerData set gives BodySID 3.",
    "Checked when every EssenceContainerData set of the header metadata imferno reads gives a non-zero BodySID and another non-zero IndexSID (else ST 2067-5 EssenceContainerDataStreamIds reports the set), and the partitions that hold essence carry one BodySID (several are ST 2067-5 InterleavedEssenceContainers). Compared: the BodySID of the partitions that hold essence (see EssenceWithoutBodySid; Generic Stream partitions left out, and a partition whose items cannot be walked far enough to tell taken as holding essence) with the BodySIDs of the sets, both ways. The IndexSID of a set is not part of this rule: §9.4.3 says a set may have one; how it pairs with the index table segments is EssenceContainerDataIndexSidMismatch (§6.2.1)."
);

rule!(
    /// The Essence Container Data set does not link the IndexSID of the
    /// index table segments with their BodySID (§6.2.1).
    EssenceContainerDataIndexSidMismatch, Shall, "6.2.1",
    "The relationship between the Index Table and the Essence Container is defined in the EssenceContainerData set by linking the values of an IndexSID with a BodySID (§6.2.1): an index table segment gives an IndexSID and BodySID that no set links.",
    "A Track File whose index table segments give IndexSID 2 for BodySID 1 while the EssenceContainerData set links IndexSID 9 with BodySID 1.",
    "Checked under the same conditions as EssenceContainerDataSidMismatch (every set gives a non-zero BodySID and another non-zero IndexSID, and the essence partitions carry one BodySID). Compared: the (IndexSID, BodySID) pair of every index table segment that gives both items (IndexSegmentStreamIdMissing reports the others) with the pairs of the sets. A segment whose BodySID no set gives, in a file where EssenceContainerDataSidMismatch already reports the BodySID of the essence partitions, is left to that finding."
);

rule!(
    /// BodyOffset is not the offset of the partition's essence within its
    /// essence container (§7.1).
    BodyOffsetDiscontinuous, Shall, "7.1",
    "BodyOffset gives the byte offset of the Partition's Essence Container segment from the start of the Essence Container with its BodySID, KLV Fill of the container included (§7.1): a partition pack gives another offset than the bytes of that container in the partitions before it.",
    "A second essence partition whose BodyOffset is 0 after a first essence partition of 2 000 000 bytes.",
    BODY_OFFSET
);

const BODY_OFFSET: &str = "Checked on the header and body partitions found (through the Random Index Pack, else back from the footer) that hold essence (see EssenceWithoutBodySid), per BodySID in file order, Generic Stream partitions left out: the first has BodyOffset 0, and each next one the BodyOffset of the one before plus the bytes of its essence. The text does not settle whether KLV Fill after the last essence element of a partition, before the next partition pack, belongs to the container, so both counts are accepted: up to the next partition pack, or up to the end of the last item that is not KLV Fill. Not checked when the KLV items of a partition cannot be walked (bytes that are not an SMPTE key, a length that cannot be read or that runs past the next partition, the last being KlvLengthOverrun).";

rule!(
    /// An essence partition does not start on an edit unit boundary
    /// (§6.2.6).
    BodyPartitionNotOnEditUnit, Shall, "6.2.6",
    "Essence Container segments in Body Partitions start and end on the boundaries of Edit Units of the stored Essence (§6.2.6): the essence of a body partition starts at a stream offset where the index tables give no edit unit.",
    "A frame-wrapped Track File whose second essence partition has BodyOffset 1 000 000, inside its 20th edit unit.",
    "Checked on frame-wrapped essence whose index table segments carry Index Entries (variable bit rate): the BodyOffset of each body partition that holds essence (see EssenceWithoutBodySid) has to be the Stream Offset of an edit unit its index table segments give, or, past the last one, is not checked. The end of one essence partition is the start of the next of its BodySID, so this checks the ends too. Not checked when BodyOffsetDiscontinuous is reported for the file, or for constant bit rate index tables."
);

rule!(
    /// Container Duration is not the edit units the index tables give
    /// (§9.5.5).
    ContainerDurationMismatch, Shall, "9.5.5",
    "The Container Duration of a File Descriptor counts the Edit Units from the first to the last non-empty Essence Element its Essence Track describes (§9.5.5): the descriptor of the top-level File Package gives another count than the edit units the index tables index.",
    "A frame-wrapped picture Track File of 240 indexed edit units whose RGBADescriptor gives ContainerDuration 241.",
    CONTAINER_DURATION
);

const CONTAINER_DURATION: &str = "Checked on the File Descriptor of the top-level File Package when it carries ContainerDuration (an Opt item), against the edit units the index tables index (frame-wrapped essence, and clip-wrapped PCM audio by its constant EditUnitByteCount), when the index edit rate is the Edit Rate of the essence track. A count in units of the descriptor's Sample Rate, where that differs from the Edit Rate, is accepted too. When the Sequence Duration of the essence track gives the same value as ContainerDuration, the index tables disagree with both and ST 2067-5 DurationNotAccurate reports it, so this rule does not. Not checked for timed text, IAB and other essence whose index does not count the edit units of the timeline, nor for a Multiple Descriptor.";

/// Where the header metadata rules on tracks, packages and the Primer Pack
/// look.
const HM_BOTH: &str = "Checked on the header metadata of the header partition and, when it has some, of the footer partition, each copy on its own.";

rule!(
    /// A track without a Track ID item (Annex B.7).
    TrackIdMissing, Shall, "B.7",
    "The Track ID is always encoded, so that every track of a package can be referenced (Annex B.7): a Timeline, Event or Static Track set has no Track ID item.",
    "A timecode track of the Material Package written without its Track ID.",
    "Checked on every Track set of the header metadata of the header partition and, when it has some, of the footer partition, whether a package lists it or not. A track set whose items cannot be read (a local tag the Primer Pack does not list) is not checked."
);

rule!(
    /// A track with Track ID 0 (Annex B.7).
    TrackIdZero, Shall, "B.7",
    "Encoders do not write Track ID zero (Annex B.7), which is reserved for the end of a chain of source references: a Timeline, Event or Static Track set has Track ID 0.",
    "A Material Package picture track with Track ID 0.",
    "Checked on every Track set that carries a Track ID item, in the header metadata of the header partition and, when it has some, of the footer partition. A track without the item is TrackIdMissing."
);

rule!(
    /// Two tracks of one package share a Track ID (Annex B.7).
    PackageTrackIdNotUnique, Shall, "B.7",
    "The Track ID identifies a track uniquely within its package (Annex B.7): two tracks that one package lists have the same Track ID.",
    "A Material Package whose timecode track and picture track both have Track ID 1.",
    "Checked per Material or Source Package, on the tracks its Tracks item lists, in each copy of the header metadata read (header partition, and footer partition when it has some). The same Track ID in two packages is allowed: the scope of a Track ID is its package."
);

rule!(
    /// A Source Clip names a track its package does not have (§9.5.7).
    SourceClipTrackUnresolved, Shall, "9.5.7",
    "A Source Clip's SourceTrackID identifies the track, within the package its SourcePackageID names, that it references (§9.5.7): the package is in the file but has no track with that Track ID.",
    "A Material Package Source Clip whose SourceTrackID is 9 while the File Package it names has tracks 1 and 2.",
    "Checked on the Source Clips of the Sequence of every track of every package (or the Source Clip that is a track's segment), in each copy of the header metadata read (header partition, and footer partition when it has some), when the SourcePackageID is not zero and names a package of that copy. A SourcePackageID that names no package of the file is not this rule: for the Material Package it is ST 2067-5 ContentStoragePackages; for a Source Package it may name a lower-level package kept elsewhere, which ST 377-1 does not forbid. A SourceTrackID of 0 with a package of the file is reported here, as no track may have Track ID 0 (Annex B.7). Not checked when a set of the copy could not be read (a local tag the Primer Pack does not list, or a set of another form) or a track the package lists is not among the sets read: the track named may be that one. Against the amended 2011 edition and the 2019 edition, a Source Clip that carries Mono Source Track IDs is not checked, as Annex B.23.2 (added by Amendment 1:2012) has its SourceTrackID ignored."
);

rule!(
    /// A Material Package essence track links to a track that is not an
    /// essence track (§9.5.3).
    MaterialPackageClipNotEssence, Shall, "9.5.3",
    "The Source Clips of an essence track of the Material Package link to an essence track of a top-level Source Package (§9.5.3 item 4): the track the Source Clip names is a timecode, descriptive metadata or other track.",
    "A Material Package picture track whose Source Clip names the timecode track of the File Package.",
    "Checked on the Source Clips of the Material Package tracks whose Sequence has a picture, sound or data Data Definition, in each copy of the header metadata read (header partition, and footer partition when it has some): the track the clip names, in a package of the file, has to be a Timeline Track whose Sequence has a picture, sound or data Data Definition. A clip whose track is not found is SourceClipTrackUnresolved; one whose package is not in the file is ST 2067-5 ContentStoragePackages. Not judged when the Sequence of the track named could not be read (its kind is then not known), nor, against the amended 2011 edition and the 2019 edition, for a clip with Mono Source Track IDs (Annex B.23.2). When the track named is a Timeline Track of a package that has no essence track and ST 2067-5 EssenceTrackNotSingle is reported for the Track File, that rule already says the File Package lacks its essence track, and this is not reported."
);

rule!(
    /// A Source Clip ends its chain with one zero ID and not the other
    /// (§9.5.7).
    SourceClipChainEnd, Shall, "9.5.7",
    "The chain of source references ends with a Source Clip whose SourcePackageID and SourceTrackID are both zero (§9.5.7): a Source Clip has a zero SourcePackageID and a non-zero SourceTrackID, or SourceTrackID 0 with a SourcePackageID that no package of the file has.",
    "A File Package Source Clip with a zero SourcePackageID and SourceTrackID 1.",
    "Checked on the Source Clips of every track of every package, in each copy of the header metadata read (header partition, and footer partition when it has some). A SourceTrackID of 0 with a non-zero SourcePackageID is reported only when the package is not in the file (in the file, it is SourceClipTrackUnresolved), and not for the Material Package (whose package not in the file is ST 2067-5 ContentStoragePackages). The package is known to be absent only when every set of the copy was read. The Start Position, which the Annex B.7 note also names, is not part of the rule: §9.5.7 names only the two IDs. Against the amended 2011 edition and the 2019 edition, a Source Clip that carries Mono Source Track IDs is not checked, as Annex B.23.2 (added by Amendment 1:2012) has its SourceTrackID ignored."
);

rule!(
    /// A Material Package track with an Origin other than zero (§9.5.3).
    MaterialPackageOriginNotZero, Shall, "9.5.3",
    "The Origin of every essence and timecode track of the Material Package is zero (§9.5.3 item 7): a Material Package Timeline Track has another Origin.",
    "A Material Package picture track with Origin 10, which shifts the output timeline.",
    "Checked on the Timeline Tracks of every Material Package whose Sequence has a picture, sound, data or timecode Data Definition, in each copy of the header metadata read (header partition, and footer partition when it has some). The Origin of the top-level File Package tracks is ST 2067-2 TopLevelFilePackageOriginNotZero."
);

rule!(
    /// The Material Package has a Descriptor (§9.5.3).
    MaterialPackageDescriptor, Shall, "9.5.3",
    "The Material Package has no Descriptor set (§9.5.3 item 8): a Material Package set carries a Descriptor item.",
    "A Material Package set that strongly references the File Descriptor of the essence.",
    HM_BOTH
);

rule!(
    /// A track that should have Track Number 0 has another (Annex B.6).
    TrackNumberNotZero, Should, "B.6",
    "Track Number should be zero on the essence tracks of the Material Package and of lower-level Source Packages and on descriptive metadata tracks (Annex B.6): such a track has another Track Number.",
    "A Material Package picture track whose Track Number is the essence element number 15010501h of the File Package track.",
    "Checked in each copy of the header metadata read (header partition, and footer partition when it has some) on the picture, sound and data tracks of a Material Package, on those of Source Packages that no Material Package essence track references (lower-level packages; not judged when no Material Package essence track names a package, one it names is not in the file, or a set of the copy or a part of the Material Package could not be read), and on tracks with the descriptive metadata Data Definition in any package. The other tracks of a Material Package are MaterialPackageTrackNumberNotZero (Annex E.1). Annex B.6 adds that readers treat such a value as dark metadata, so this is a warning."
);

rule!(
    /// A Material Package track other than an essence or DM track with a
    /// Track Number other than 0 (Annex E.1).
    MaterialPackageTrackNumberNotZero, Should, "E.1",
    "Following Annex B.6, Annex E.1 has Track Number zero on every track of a Material Package: a timecode or other track of the Material Package has another Track Number.",
    "A Material Package timecode track with Track Number 2.",
    "Checked in each copy of the header metadata read (header partition, and footer partition when it has some) on the Material Package tracks that are not picture, sound, data or descriptive metadata tracks (those are TrackNumberNotZero, Annex B.6), when the track's Sequence could be read. Annex B.15 has exactly one of several timecode tracks of a package carry Track Number 1, a shall that comes before this should: Track Number 1 on a timecode track of a Material Package with more than one timecode track is not reported. A warning, as the text says should."
);

rule!(
    /// The essence elements do not match the Track Numbers of the
    /// top-level File Package tracks (§9.5.7).
    EssenceTrackNumberMismatch, Shall, "9.5.7",
    "File Package essence tracks have the Track Number the essence container specification defines (§9.5.7), and each essence element has a track of its kind; for the Generic Container that number is bytes 13 to 16 of the element key (ST 379-1 §7.3): an essence element has no top-level File Package track with its number or of its kind, or such a track's number is on no essence element.",
    "A picture Track File whose elements have key bytes 15.01.05.01 while the File Package picture track gives Track Number 15010601h.",
    "Checked on the essence elements of the MXF Generic Container (keys 060e2b34.0102010x.0d010301; System Item elements left out), the Source Key of an encrypted triplet read in its place, against the picture, sound and data Timeline Tracks of the top-level File Packages (those a Material Package essence track names), in each copy of the header metadata read (header partition, and footer partition when it has some). The kind of an element is its item type (key byte 13: 05h or 15h picture, 06h or 16h sound, 07h or 17h data; a compound element 18h takes any). The elements are read from the first 8 items of each of the first 64 partitions that hold essence, so an element that first appears later is not seen; a track whose number is on no element is reported only when every item of every partition holding essence was read (no partition had more items than that, and every item and Source Key could be read). Essence in keys of another form (outside the Generic Container) is not checked. Not checked when a set of the copy, or a track, Sequence or Source Clip of the Material Package or a top-level File Package, could not be read. When ST 2067-201 EssenceTrackNotSound is reported for the Track File, an element whose track is not a sound track is not reported again; when ST 2067-5 EssenceTrackNotSingle is, a track whose number is on no element is not reported for a File Package with more than one essence track."
);

rule!(
    /// A set uses a local tag the Primer Pack does not list (§9.2.1).
    LocalTagNotInPrimer, Shall, "9.2.1",
    "The Primer Pack contains every local tag used in the header metadata sets with 2-byte local tags of its partition (§9.2.1): a set uses a tag the Primer Pack does not list.",
    "A File Descriptor with an item of local tag FFE0h that the Primer Pack does not map to a UL.",
    "Checked on every header metadata set with 2-byte local tags and lengths (key byte 6 53h) of the header metadata of the header partition and, when it has some, of the footer partition, against the Primer Pack of the same partition. The items of a set are read up to the first whose length runs past the set. A Primer Pack that lists no tags, or whose Item Length is not 18, is read as the sets are (entries of a 2-byte tag and a 16-byte UL): every tag a set uses that it does not give is reported. Other checks pass over a set with an unlisted tag, as its items cannot be named."
);

rule!(
    /// A local tag is listed twice in the Primer Pack (§9.2).
    LocalTagListedTwice, Shall, "9.2",
    "There is one entry for each local tag in the Primer Pack (§9.2): the Primer Pack lists a local tag more than once.",
    "A Primer Pack that maps local tag FFFFh to two different ULs.",
    "Checked on the Primer Pack of the header partition and, when it has header metadata, of the footer partition, when its Item Length is 18 (as Table 15 gives). Two entries of one tag are reported whether they map to the same UL or not."
);

rule!(
    /// One UL has two dynamic local tags in the Primer Pack (§9.2).
    DynamicLocalTagNotSingle, Shall, "9.2",
    "For each AUID the Primer Pack lists, there is zero or one dynamically allocated local tag (§9.2): two dynamic tags (8000h and up, §9.2.2) map to the same UL or UUID.",
    "A Primer Pack whose tags FFFEh and FFFDh both map to the UL of the J2CLayout item.",
    "Checked on the Primer Pack of the header partition and, when it has header metadata, of the footer partition, when its Item Length is 18. AUIDs are compared on all 16 bytes. A static tag and a dynamic tag for the same AUID are not reported: the text limits only the dynamic ones."
);

rule!(
    /// Local tag 0000h is used (§9.2.2).
    LocalTagZero, Shall, "9.2.2",
    "Local tag 00.00h is not used (§9.2.2): the Primer Pack lists tag 0000h, or a header metadata set has an item with it.",
    "A Primer Pack entry of local tag 0000h.",
    "Checked on the Primer Pack and the header metadata sets with 2-byte local tags and lengths of the header partition and, when it has header metadata, of the footer partition. Every other value lies in one of the ranges of §9.2.2, so this is the one value the ranges exclude; whether a static tag is one that MXF assigns is StaticLocalTagUnknown."
);

rule!(
    /// A static local tag that Table H.1 does not list (Annex H).
    StaticLocalTagUnknown, Shall, "H",
    "Encoders use no static local tags (00.01h to 7F.FFh) other than those of Table H.1 (Annex H): the Primer Pack lists a static tag the table does not.",
    "A Primer Pack that maps local tag 7F00h to an item of a private set.",
    STATIC_TAGS
);

const STATIC_TAGS: &str = "Checked on the Primer Pack of the header partition and, when it has header metadata, of the footer partition, against Table H.1 of the edition checked: the 2011 edition without its amendments has 349 tags; Amendment 2:2012 adds 3F.11h, 3F.12h and 3F.13h, which the amended 2011 text and the 2019 edition have. A file checked against the 2011 edition that uses one of those three is reported. Only the tags a header metadata set uses are checked: Annex H is on the local tags of the items of sets, and §9.2.1 lets the Primer Pack list tags no set uses.";

rule!(
    /// A static local tag mapped to another UL than Table H.1 gives
    /// (Annex H).
    StaticLocalTagMismatch, Shall, "H",
    "A static local tag maps to the UL Table H.1 gives it (Annex H): the Primer Pack maps a tag of the table to another UL.",
    "A Primer Pack that maps local tag 3C.0Ah, the InstanceUID's, to the UL of another item.",
    "Checked on the Primer Pack of the header partition and, when it has header metadata, of the footer partition, against Table H.1 of the edition checked, for the tags a header metadata set uses (Annex H is on the local tags of the items of sets). The version byte of the UL (byte 8) is not compared: ST 336, as the note in §6.3 says, lets KLV parsers ignore it."
);

rule!(
    /// Bytes of a partition that are not KLV coded (§6.3.1).
    KlvNotContiguous, Shall, "6.3.1",
    "All data within an MXF file, except the optional Run-In, is KLV coded with no gaps (§6.3.1): bytes of a partition are not a KLV item.",
    "Zero bytes between the end of the last header metadata set and the next partition pack, left where a KLV Fill item was shortened.",
    "Checked as KlvLengthOverrun is: the walk of a partition stops at bytes that do not start with an SMPTE key (06.0E.2B.34), which are reported, as are fewer than 17 bytes (a key and a one-byte length) left before the next partition pack or the end of the file. An item that runs past the next partition is KlvLengthOverrun instead, and a length field of a form MXF does not allow is KlvLengthForm; the walk of that partition stops there, so bytes after it are not looked at. Bytes before the header partition pack are the Run-In (RunInPresent)."
);

rule!(
    /// A BER length of 80h or of a long form over 9 bytes (§6.3.4).
    KlvLengthForm, Shall, "6.3.4",
    "MXF encoders do not use a long-form BER length of more than 9 bytes, and do not use the BER length 80h, which means unspecified length (§6.3.4): a KLV item has such a length field.",
    "A KLV Fill item whose length field is 8Ah followed by ten bytes.",
    "Checked on every KLV item the walk of each partition reaches (see KlvNotContiguous): the first byte of the length field is 80h, or 89h or above (a long form of more than 8 length bytes after the first). The walk of the partition stops at that item, as its length cannot be read."
);

rule!(
    /// Two KLV Fill items next to each other (§6.3.3).
    KlvFillAdjacent, Should, "6.3.3",
    "KLV Fill items should not be placed adjacent to each other; contiguous KLV Fill items should be concatenated into one (§6.3.3): a KLV Fill item directly follows another.",
    "A header partition whose header metadata ends with two KLV Fill items in a row.",
    "Checked on every KLV item the walk of each partition reaches (see KlvNotContiguous). The fill key is recognised whatever its version byte (byte 8), as §6.3.3 asks of decoders. The single KLV Fill item §6.4 allows after the partition pack, the header metadata and each index table segment is a case of this, and is reported here only."
);

rule!(
    /// Items of a partition out of the order of §6.4.
    PartitionItemOrder, Shall, "6.4",
    "The items of a Partition follow the order of §6.4: the Partition Pack, header metadata, index table segments, then essence container data: an index table segment follows essence, or header metadata follows an index table segment or essence, in one partition.",
    "A body partition holding an index table segment after its essence elements.",
    "Checked on the items the walk of each partition reaches (see KlvNotContiguous). The header metadata is the items HeaderByteCount covers, counted from the first item after the partition pack (after any KLV Fill there); after it, an item is essence when it is not KLV Fill, a partition pack, the Random Index Pack, an index table segment or a set or pack of the MXF file structure, header metadata or descriptive metadata (060e2b34.xxxxxxxx.0d0101, 0d0102, 0d0104). Not reported for a partition whose byte counts and essence make ST 2067-5 PartitionMixedContent report it (two of header metadata, index table segments and essence in one partition), as the item out of order is what mixes it; header metadata that only runs past HeaderByteCount, with nothing between, is HeaderByteCountMismatch."
);

rule!(
    /// HeaderByteCount does not count the partition's header metadata
    /// (§7.1).
    HeaderByteCountMismatch, Shall, "7.1",
    "HeaderByteCount is the number of bytes of the header metadata of the Partition, from the first byte of the Primer Pack key to the end of the last header metadata set, a KLV Fill item right after it included, and zero without header metadata (§7.1): a partition pack gives another count.",
    "A header partition pack whose HeaderByteCount ends at the last header metadata set and leaves out the KLV Fill item right after it.",
    BYTE_COUNTS
);

rule!(
    /// IndexByteCount does not count the partition's index table segments
    /// (§7.1).
    IndexByteCountMismatch, Shall, "7.1",
    "IndexByteCount is the number of bytes of the index table segments of the Partition, from the first byte of the key of the first segment to the end of the last, a KLV Fill item right after it included, and zero without index table segments (§7.1): a partition pack gives another count.",
    "An index partition pack whose IndexByteCount is one byte more than its index table segment, so that it ends inside the footer partition pack.",
    BYTE_COUNTS
);

const BYTE_COUNTS: &str = "Checked on each partition found (through the Random Index Pack, else back from the footer along PreviousPartition) whose items the walk reaches up to its first essence item or its end (see KlvNotContiguous), in the order of §6.4 (else PartitionItemOrder). The header metadata starts at the Primer Pack, after any KLV Fill after the pack (a second one is KlvFillAdjacent); the count has to end where an item starts, take in only header metadata and KLV Fill (within the count, every item but an index table segment, a partition pack, the Random Index Pack and a Generic Container item, 0d0103, is header metadata: §9.1 lets dark items sit among the sets), and stop neither before a header metadata set nor between the last set and a KLV Fill item right after it. A non-zero HeaderByteCount without a Primer Pack after the pack is reported, unless a header metadata set is there (PrimerPackNotFirst). The index table segments start at the first one after the header metadata and any KLV Fill; IndexByteCount is checked in the same way against index table segments and KLV Fill. A partition whose IndexByteCount is reported is not also compared for PartitionIndexSidMismatch, which reads the segments IndexByteCount gives. HeaderByteCount and IndexByteCount are reported together for a partition only through the first: a wrong HeaderByteCount leaves where the index table segments start unknown.";

rule!(
    /// An index table segment lacks a required item of Table 26
    /// (§11.2.3).
    IndexSegmentItemMissing, Shall, "11.2.3",
    "The Index Table Segment is defined by Table 26, where Instance UID, Index Edit Rate, Index Start Position and Index Duration are required (§11.2.3): a segment lacks one of them.",
    "An index table segment written without its Instance UID (local tag 3C0A).",
    concat!("Checked on the index table segments (key 060e2b34.0253.0101.0d010201.0110) among the items the walk of each partition reaches (see KlvNotContiguous), whatever IndexByteCount says; a segment with BER local lengths (key byte 6 13h) is not read. ", "The items are found by their static local tags with a value of the size Table 26 gives (3C0A 16 bytes, 3F0B, 3F0C and 3F0D 8 bytes). IndexSID and BodySID are IndexSegmentStreamIdMissing (§11.2.1); the D/Req items (Edit Unit Byte Count, Slice Count, Index Entry Array, ExtStartOffset, VBEByteCount) are ones a decoder needs and an encoder may leave out, and are not reported.")
);

rule!(
    /// A variable bit rate index segment's Index Duration is zero or not
    /// its entry count (§11.2.3).
    IndexDurationMismatch, Shall, "11.2.3",
    "Where Edit Unit Byte Count is zero, Index Duration is the correct, non-zero value for the index table segment (§11.2.3, condition 2 under Table 26): a segment without an Edit Unit Byte Count gives Index Duration 0 or less, or another count than its index entries.",
    "An index table segment of three index entries, Edit Unit Byte Count 0, whose Index Duration is 0.",
    "Checked on every segment read (see IndexSegmentItemMissing) that carries Index Duration and no Edit Unit Byte Count, or 0: the duration is not above 0, or, when the segment's Index Entry Array holds the entry count it declares, it differs from that count. Each index entry is for one edit unit, the first for the Index Start Position (condition 8 under Table 26 and §11.1.4), so a segment of n entries indexes n edit units."
);

rule!(
    /// A constant bit rate index gives another duration than its essence
    /// (§11.1.9).
    CbrIndexDurationMismatch, Shall, "11.1.9",
    "Where every edit unit has one size and the Index Entry Array is left out, Edit Unit Byte Count is that size and Index Duration is 0 or the number of edit units in the essence container (§11.1.9): the Index Duration of such a segment is another number.",
    "A clip-wrapped PCM audio Track File of 6 000 edit units of 6 bytes whose index table segment gives Index Duration 5 999.",
    "Checked on uncompressed PCM audio Track Files (the ST 382 mappings, 060e2b34.0401010x.0d010301.0206), whose edit units have one size, on the segments of an index table that carry an Edit Unit Byte Count and no Index Entry Array, all with the same Edit Unit Byte Count, that start at edit unit 0 and give a non-zero Index Duration. The edit units of the container are the value of its one essence element divided by the Edit Unit Byte Count (clip wrapping), or, with more elements, all its essence bytes, KLV Fill included; not checked when that does not divide evenly (then the essence is not of that size: ST 2067-5 checks the audio), when the essence is encrypted, or when its items cannot be walked whole. Not checked either when another such segment of the index table starts past edit unit 0: §11.2.1 item 3 lets an index table be split into segments over several partitions, and whether the segment from edit unit 0 then gives the duration of the container or of its own part is not settled. Other essence is left to ST 2067-5 (AudioIndexNotVariable, DataNotClipOrFrameWrapped)."
);

rule!(
    /// Copies of a constant bit rate index table segment differ (§11.1.9).
    CbrIndexSegmentCopiesDiffer, Shall, "11.1.9",
    "Index table segments of a constant edit unit size may appear in any relevant partition, but each appearance has identical values (§11.1.9): two such segments of one index table and one Index Start Position give another Edit Unit Byte Count.",
    "A header partition index table segment with Edit Unit Byte Count 6 repeated in the footer partition with Edit Unit Byte Count 4.",
    "Checked on the segments read (see IndexSegmentItemMissing) that carry a non-zero Edit Unit Byte Count and no Index Entry Array: each is compared with the first earlier one of the same IndexSID and Index Start Position. Only the Edit Unit Byte Count, the size of an edit unit, is compared: §11.1.9 itself allows Index Duration 0 or the edit units of the container, so two copies may differ there, and the Index Edit Rate is IndexEditRateNotTrackEditRate or IndexEditRatesDiffer. Segments in an Open or Incomplete partition (partition status 01h to 03h), whose values may still change, are not compared."
);

rule!(
    /// Index entries set prediction flags for a coding without
    /// inter-frame prediction (§11.2.3).
    IndexPredictionFlags, Shall, "11.2.3",
    "The forward and backward prediction flags of an Index Entry are set to zero if the compression scheme of the indexed essence does not define inter-frame prediction (§11.2.3, condition vi under Table 28): an index entry of such essence has bit 5 or bit 4 of its Flags set.",
    "A JPEG 2000 picture Track File whose index entry for edit unit 0 gives Flags A0h (random access, forward prediction).",
    "Checked on the Index Entries of the segments read (see IndexSegmentItemMissing) when every essence container label of the header partition pack names a coding without inter-frame prediction: JPEG 2000 (ST 422, 0d010301.020c), ACES (0219), ProRes (021c), FFV1 (0223), uncompressed PCM audio (0206), IAB (021d) or timed text (0213). Other codings, and encrypted essence (whose label does not name the coding), are not checked."
);

rule!(
    /// Index table segments of one index table overlap within a partition
    /// (§11.2.1).
    IndexSegmentsOverlap, Shall, "11.2.1",
    "The Start Positions of consecutive Index Table Segments increase such that adjacent segments do not overlap, and a repetition of an Index Table starts in a new Partition (§11.2.1, items 5 and 6): in one partition, an index table segment starts before the one before it, of the same IndexSID, ends.",
    "An index partition holding the same index table segment twice.",
    "Checked on the segments read (see IndexSegmentItemMissing) that carry Index Start Position and a known extent: Index Duration above 0, or 0 with an Edit Unit Byte Count and no Index Entry Array (every edit unit from the start). Segments in different partitions may index the same edit units again: a repetition of the index table, which IndexRepeatBeforeComplete checks. Not reported when an index table segment of the file could not be read (BER local lengths, more than 256 MiB of segments, or unreadable): the segment between may be the one missing."
);

/// An index table is continued after a repetition of it began
/// (§11.2.1); a Warning, as whether one repeated segment starts a
/// repetition of the index table is not settled.
pub static IndexRepeatBeforeComplete: Rule<E> = Rule {
    name: "IndexRepeatBeforeComplete",
    category: Category::Container,
    description: "If an Index Table is repeated, the previous Index Table is completed before the repetition starts (§11.2.1, item 6): an index table segment indexes edit units no segment indexed before, after a segment that only repeats edit units already indexed.",
    example: Some("Index table segments for edit units 0-99 and 100-199, a repetition of 0-199 in the next partition, then a segment for 200-299."),
    editions: &[
        checked(E::V2011, "11.2.1", Shall).severity(Severity::Warning).reason(REPEAT_REASON).interpret(REPEAT, None),
        checked(E::V2011Am1Am2, "11.2.1", Shall).severity(Severity::Warning).reason(REPEAT_REASON).interpret(REPEAT, None),
        checked(E::V2019, "11.2.1", Shall).severity(Severity::Warning).reason(REPEAT_REASON).interpret(REPEAT, None),
    ],
};

const REPEAT_REASON: &str = "Contested: item 6 speaks of repeating the Index Table, while item 1 lets an Index Table Segment be repeated on its own; whether one segment repeated before the table is complete starts a repetition of the table is not settled.";

const REPEAT: &str = "Checked per IndexSID on the segments of IndexSegmentsOverlap, in file order. A segment whose edit units were all indexed before is a repetition; a segment that indexes edit units no earlier segment did after such a repetition shows that the table repeated was not complete. A segment that repeats earlier edit units and goes on past them is not a repetition: item 1 lets a repeated segment accumulate the segments before it. Nor are the segments of one partition that repeat earlier edit units and then go on: the partition accumulates the table (a footer completing an index table distributed over the body partitions). Reported once per repetition; not reported when an index table segment could not be read (see IndexSegmentsOverlap).";

rule!(
    /// A repeated edit unit gets two byte offsets (§11.2.1).
    IndexRepeatOffsetMismatch, Shall, "11.2.1",
    "MXF encoders ensure that, for each repeated edit unit offset within the file, the byte offset of each repeated indexed essence element is identical (§11.2.1, item 4): two index table segments of one IndexSID give one edit unit different Stream Offsets.",
    "A timed text index table segment repeated in the footer partition whose index entry for edit unit 0 gives Stream Offset 5 where the first gives 0.",
    "Checked on the Index Entries of the segments of IndexSegmentsOverlap: for each pair of segments of one IndexSID whose edit units overlap, the Stream Offsets of the edit units both give are compared, and the first that differs is reported per pair. Slice offsets and PosTable entries are not read. At most 20 000 000 entries, and pairs of segments, are compared per file."
);

rule!(
    /// Index table segments of one IndexSID give different Index Edit
    /// Rates (§11.2.3).
    IndexEditRatesDiffer, Shall, "11.2.3",
    "All Index Table Segments with the same IndexSID have the same Edit Rate (§11.2.3, condition 7 under Table 26): two segments of one IndexSID give different Index Edit Rates.",
    "Two index table segments of IndexSID 2, one with Index Edit Rate 24/1 and one with 25/1, in a Track File whose essence track gives no Edit Rate.",
    "Checked only when the Edit Rate of the Essence Track of the top-level File Package cannot be read: otherwise every segment is compared with it (IndexEditRateNotTrackEditRate, or ST 2067-201 IndexEditRateMismatch for IAB Track Files), which reports a segment of another rate, so this rule does not. Not checked on IAB Track Files."
);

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
    &StrongReferenceTargetShared,
    &InFileWeakReferenceTargetMissing,
    &InFileWeakReferenceTargetType,
    &SetNotReachedFromPreface,
    &ItemLengthMismatch,
    &ArrayLengthMismatch,
    &ThisPartitionOffset,
    &HeaderPreviousPartitionNotZero,
    &IndexEditRateNotTrackEditRate,
    &PreviousPartitionOffset,
    &RandomIndexPackOffset,
    &RandomIndexPackIncomplete,
    &RandomIndexPackBodySid,
    &KlvLengthOverrun,
    &HeaderPartitionNotSingle,
    &FooterPartitionNotLast,
    &PartitionPackKeyInvalid,
    &PartitionStatusUnknown,
    &RandomIndexPackOrder,
    &PartitionVersionMismatch,
    &PartitionMajorVersion,
    &PartitionMinorVersion,
    &PartitionOperationalPatternMismatch,
    &FooterPartitionOffset,
    &ClosedPartitionFooterPartitionZero,
    &FooterPartitionBodyNotZero,
    &BodySidWithoutEssence,
    &EssenceWithoutBodySid,
    &PartitionIndexSidMismatch,
    &IndexSegmentStreamIdMissing,
    &EssenceContainerDataSidMismatch,
    &EssenceContainerDataIndexSidMismatch,
    &BodyOffsetDiscontinuous,
    &BodyPartitionNotOnEditUnit,
    &ContainerDurationMismatch,
    &TrackIdMissing,
    &TrackIdZero,
    &PackageTrackIdNotUnique,
    &SourceClipTrackUnresolved,
    &MaterialPackageClipNotEssence,
    &SourceClipChainEnd,
    &MaterialPackageOriginNotZero,
    &MaterialPackageDescriptor,
    &TrackNumberNotZero,
    &MaterialPackageTrackNumberNotZero,
    &EssenceTrackNumberMismatch,
    &LocalTagNotInPrimer,
    &LocalTagListedTwice,
    &DynamicLocalTagNotSingle,
    &LocalTagZero,
    &StaticLocalTagUnknown,
    &StaticLocalTagMismatch,
    &KlvNotContiguous,
    &KlvLengthForm,
    &KlvFillAdjacent,
    &PartitionItemOrder,
    &HeaderByteCountMismatch,
    &IndexByteCountMismatch,
    &IndexSegmentItemMissing,
    &IndexDurationMismatch,
    &CbrIndexDurationMismatch,
    &CbrIndexSegmentCopiesDiffer,
    &IndexPredictionFlags,
    &IndexSegmentsOverlap,
    &IndexRepeatBeforeComplete,
    &IndexRepeatOffsetMismatch,
    &IndexEditRatesDiffer,
];
