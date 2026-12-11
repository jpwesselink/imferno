//! Rule table: SMPTE ST 2067-5 (IMF Essence Component).
//!
//! ST 2067-2 §5.1.1 requires Track Files to conform to ST 2067-5: the
//! 2013 and 2016 editions of ST 2067-2 reference ST 2067-5:2013, the 2020
//! edition references ST 2067-5:2020.
//!
//! Every row checked against the text of its edition (C1/C4).

#![allow(non_upper_case_globals)]

use crate::catalogue::st2067_2::St2067_2Edition;
use crate::diagnostics::rule::Strength::{Shall, Should};
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2067-5 (Essence Component) imferno knows.
    pub enum St2067_5Edition for Spec::St2067_5 {
        V2013 => "2013",
        V2020 => "2020",
    }
}

impl St2067_5Edition {
    /// The ST 2067-5 edition an ST 2067-2 edition normatively references.
    pub const fn for_core(core: St2067_2Edition) -> Self {
        match core {
            St2067_2Edition::V2013 | St2067_2Edition::V2016 => Self::V2013,
            St2067_2Edition::V2020 => Self::V2020,
        }
    }
}

type E = St2067_5Edition;

/// The Operational Pattern qualifier bits are not those of an IMF Essence
/// Component (internal essence, stream file, uni-track).
pub static OperationalPatternQualifier: Rule<E> = Rule {
    name: "OperationalPatternQualifier",
    category: Category::Container,
    description: "Operational Pattern UL byte 15 qualifier bits 1-3 shall be 0 (internal essence, stream file, uni-track).",
    example: Some("Operational Pattern UL 060e2b34.04010102.0d010201.01010900: qualifier 0x09 sets bit 3 (multi-track)"),
    editions: &[
        checked(E::V2013, "5.2.1", Shall).interpret(QUALIFIER, None),
        checked(E::V2020, "5.2.1", Shall).interpret(QUALIFIER, None),
    ],
};

const QUALIFIER: &str = "Only bits 1-3 are checked here. The marker bit 0 is an ST 377-1 §8.3.3 requirement (OperationalPatternMarkerBit); bits 4-7 are reserved (ST 377-1 Table 11) and not checked.";

/// The KAG size of an IMF Essence Component is not 1.
pub static KagSizeNotOne: Rule<E> = Rule {
    name: "KagSizeNotOne",
    category: Category::Container,
    description: "IMF Essence Components shall have a KAG size of 1, unless this requirement conflicts with the underlying essence container specification (§5.2.5).",
    example: Some("A track file whose header partition pack carries KAGSize 512."),
    editions: &[
        checked(E::V2013, "5.2.5", Shall).interpret(KAG, None),
        checked(E::V2020, "5.2.5", Shall).interpret(KAG, None),
    ],
};

const KAG: &str = "Checked on the KAGSize of the header partition pack and, when found, the footer partition pack. None of the essence container specifications IMF track files use is known to set another KAG size, so the §5.2.5 exception is not applied; §5.1.1 item 12 states the requirement without it.";

/// An IMF Essence Component specifies more than one essence container label.
pub static EssenceContainerLabelNotSingle: Rule<E> = Rule {
    name: "EssenceContainerLabelNotSingle",
    category: Category::Container,
    description: "IMF Essence Components shall each specify one essence container label that corresponds to the essence container used in the file (§5.2.2).",
    example: Some("A track file whose header partition pack batch lists both the WAVE clip-wrapped and the JPEG 2000 frame-wrapped container labels."),
    editions: &[
        checked(E::V2013, "5.2.2", Shall).interpret(LABEL, None),
        checked(E::V2020, "5.2.2", Shall).interpret(LABEL, None),
    ],
};

const LABEL: &str = "Checked on the EssenceContainers batch of every partition pack and of the Preface: each has to list one label, so an empty batch is reported too. The Generic Container multiple-wrappings label (060e2b34.0401010x.0d010301.027f01xx) that some writers add next to the specific label is not counted, as it names no essence container of its own. Whether the label corresponds to the container used is EssenceContainerLabelMismatch (against the File Descriptor and the essence elements). Reported once for the partition packs of a file (the header partition pack, else the others) and once for the Preface; an empty header partition pack batch is not also reported as ST 377-1 NoEssenceContainers.";

/// A closed and complete IMF Essence Component has no Random Index Pack.
pub static RandomIndexPackMissing: Rule<E> = Rule {
    name: "RandomIndexPackMissing",
    category: Category::Container,
    description: "All IMF Essence Components, when closed and complete, shall contain a Random Index Pack (RIP) as per SMPTE ST 377-1 (§5.1.5).",
    example: Some("A track file with a Closed Complete footer partition that ends without a Random Index Pack"),
    editions: &[
        checked(E::V2013, "5.1.5", Shall).interpret(RIP, None),
        checked(E::V2020, "5.1.5", Shall).interpret(RIP, None),
    ],
};

const RIP: &str = "A file is taken as closed and complete when its header or footer partition pack says Closed Complete. The RIP is looked for at the end of the file, through the overall length in its last four bytes; a RIP whose key, length or entries do not match ST 377-1 §12 is not found. Not checked when the footer partition could not be located.";

/// Neither the header nor the footer partition of an IMF Essence Component
/// is marked closed and complete.
pub static NotClosedComplete: Rule<E> = Rule {
    name: "NotClosedComplete",
    category: Category::Container,
    description: "When the writing operation is finished, the header or footer shall be marked closed and complete (§5.3).",
    example: Some("A track file whose header and footer partition packs both say Closed Incomplete"),
    editions: &[
        checked(E::V2013, "5.3", Shall).interpret(CLOSED, None),
        checked(E::V2020, "5.3", Shall).interpret(CLOSED, None),
    ],
};

const CLOSED: &str = "A Track File in a package is taken as finished. The status of the header partition pack and, when found, the footer partition pack are read; neither being Closed Complete is reported. Not checked when the footer partition could not be located. Whether the header metadata of an Open header partition is repeated in the footer is ST 377-1 §6.2.4 (HeaderPartitionOpen).";

/// A rule cited at the same clause in both editions (they number their
/// clauses the same way), with how imferno reads it.
macro_rules! rule {
    ($(#[$m:meta])* $name:ident, $cat:ident, $strength:ident, $clause:literal,
     $desc:literal, $example:literal, $interp:literal) => {
        $(#[$m])*
        pub static $name: Rule<E> = Rule {
            name: stringify!($name),
            category: Category::$cat,
            description: $desc,
            example: Some($example),
            editions: &[
                checked(E::V2013, $clause, $strength).interpret($interp, None),
                checked(E::V2020, $clause, $strength).interpret($interp, None),
            ],
        };
    };
}

rule!(
    /// The essence container label is not a Generic Container mapping.
    EssenceContainerNotGenericContainer, Container, Shall, "5.1.2",
    "IMF Essence Component files shall use the MXF Generic Container to wrap essence (§5.1.2).",
    "A track file whose header partition pack lists the essence container label 060e2b34.04010101.0d010301.03010100 (container kind 03h).",
    "Checked on the EssenceContainers batch of the header partition pack, the multiple-wrappings label left out. Taken as Generic Container mappings: the labels of ST 379-2 Table 4 (060e2b34.0401010x.0d010301.02...) and the essence container labels IMF plug-in specifications prescribe for their Generic Container mappings (ST 2067-202 §9.1, ISXD: 060e2b34.0401010x.0e090607.01010103). Reported: a label under the SMPTE essence container node (060e2b34.0401010x.0d010301) with a container kind (byte 13) other than 02h. Any other label is not known to imferno and is reported as EssenceContainerNotRecognised (a Warning) instead. Whether the essence follows ST 379-1 or ST 379-2 needs the essence to be read and is not checked."
);

rule!(
    /// The essence container label does not correspond to the essence elements the file holds.
    EssenceContainerLabelMismatch, Container, Shall, "5.2.2",
    "IMF Essence Components shall each specify one essence container label that shall correspond to the essence container used in that file (§5.2.2): the label names another container than the one the essence elements are in, or than the one the File Descriptor names.",
    "A track file whose label is the MXF-GC JPEG 2000 mapping (060e2b34.0401010d.0d010301.020c0100) while its essence elements are Generic Container sound elements (060e2b34.01020101.0d010301.16......).",
    "Compared with the Essence Container of the File Descriptor (ContainerFormat, ST 377-1 Annex F.2), which names the essence container used: the one label of the header and footer partition packs and of the Preface EssenceContainers (the multiple-wrappings label left out) has to be one of the Essence Container values of the File Descriptors of the Top-Level File Package, the version byte (byte 8) ignored; the partition packs are reported once per file, the Preface once. In a Track File whose essence holds Encrypted Triplets, the partition packs and the Preface carry the Encrypted Essence Container label in place of the label of the essence, which the File Descriptor keeps (ST 429-6 §4); that label is not compared. Such a label also leaves the descriptor's container out of the batch, which ST 377-1 reports too (PartitionEssenceContainersIncomplete, OpenPartitionEssenceContainersIncomplete §7.1; PrefaceEssenceContainersIncomplete Annex A.2). Compared with the essence elements when the header partition pack lists one label (the multiple-wrappings label left out) and the essence elements of the essence partitions can be read (fill items and system items left out; an encrypted triplet counts as the element its Source Key names). Reported: a label of another container than the Generic Container (container kind, byte 13, other than 02h) over Generic Container elements (060e2b34.01xxxxxx.0d010301.05 to 08 or 15 to 18); and a Generic Container label of a mapping whose elements are of one kind, over elements of another: JPEG 2000 (020c) and ACES (0219) picture elements, Broadcast Wave and AES3 audio (0206, ST 382) sound elements, timed text (0213) data elements, and the ST 436-1 VBI and ANC mappings (020d, 020e) data elements whose key gives the Essence Element Type of the mapping (byte 15: 01h Frame-Wrapped VI Element, 02h Frame-Wrapped ANC Element). For JPEG 2000 the wrapping is compared too (ST 422:2013 and ST 422:2014 §6.1.2, ST 422:2019 and ST 422:2022 §6.1.1.2, Essence element type): under the clip-wrapped label (Content Kind, byte 15, 02h \"Cn\") the elements are Clip-wrapped JPEG 2000 Picture Elements (key byte 15 09h), under the frame and field wrappings (01h \"FU\", 03h \"I1\", 04h \"I2\", 05h \"F1\", 06h \"P1\") Not Clip-wrapped ones (08h). The labels of other mappings, such as MPEG PES (0207, ST 381), are not compared with the elements. A header partition pack label found not to match the File Descriptor is not also reported against the elements."
);

rule!(
    /// The file package or the material package has more than one essence track.
    EssenceTrackNotSingle, Container, Shall, "5.1.3",
    "Only one essence track shall exist in the file package (§5.1.3); the header metadata constraints add that the material package shall contain only a single essence track.",
    "A top-level file package with a picture track and a sound track.",
    "An essence track is a Timeline Track whose Sequence has a picture, sound or data data definition (060e2b34.0401010x.01030202.xx); timecode and descriptive metadata tracks are not counted. Checked on the material package and on the top-level file package (the source package the material package references); a package with no essence track is reported too, since §5.1.1 asks each IMF Essence Component to contain a single essence track."
);

rule!(
    /// A partition holds more than one kind of data.
    PartitionMixedContent, Container, Shall, "5.1.5",
    "A partition in an IMF Essence Component shall only have one of header metadata, essence, index table or ST 410 generic stream (§5.1.5).",
    "A body partition whose partition pack has an IndexByteCount and a BodySID, followed by both an index table segment and essence.",
    "Read from the partition packs (HeaderByteCount, IndexByteCount, BodySID) and the KLV items of the partition: a partition with a non-zero BodySID holds essence when, between the end of its header metadata and the next partition pack, an item occurs that is not KLV Fill, an index table segment, or another set or pack of the MXF file structure, header metadata or descriptive metadata (as for ST 377-1 BodySidWithoutEssence). A partition whose items cannot be walked far enough to tell is not reported. A Generic Stream partition counts as one kind. Not checked when the partitions cannot be found without walking the essence."
);

rule!(
    /// A clip-wrapped file does not have the partition structure of Figure 1.
    ClipWrappedPartitions, Container, Shall, "5.1.5",
    "Clip wrapped files shall have a header partition, one body partition with an index table, one body partition with clip wrapped essence and a footer partition (§5.1.5, Figure 1).",
    "A clip-wrapped audio track file whose essence is spread over two body partitions.",
    "Checked: a footer partition, the essence in exactly one body partition, the index table in a body partition of its own (an index table only in the footer partition is reported), and no more than one other body partition. A copy of the index table in the footer partition is allowed, and a timed text file has one: ST 429-5 (2009 §7.2, 2017 §11.6, 2023) requires the Index Table Segment in the Footer Partition, so an IMF timed text file carries its index table in a body partition and in the footer. Whether the index body partition comes before or after the essence follows the index_strategy_clip shim parameter, which the application sets (ST 2067-2 has the index follow the essence: IndexPartitionNotFollowing). A clip-wrapped file is one whose essence container label names a clip-wrapped mapping, told per mapping as the SMPTE Labels register names it (for most mappings byte 15 02h; the IMF IAB label 021d0101 is clip-wrapped although its byte 15 is 01h), or a timed text file (mapping 0213), which ST 429-5 has clip-wrapped. A file without index table is IndexTablesIncomplete."
);

rule!(
    /// The body partitions of a frame-wrapped file are not regularly spaced.
    BodyPartitionsIrregular, Container, Shall, "5.1.5",
    "Body partitions in a frame wrapped file shall occur at regular temporal spacing; the variation shall be less than the smaller of 1 second or 10% of partition_spacing (§5.1.5).",
    "A frame-wrapped track file whose body partitions last 60 s, 58 s and 61 s.",
    "The duration of each body partition but the last is taken from the index tables (edit units between the first edit units of consecutive essence partitions, at the index edit rate). Without the shim value, the period is taken as the longest of these durations; the variation (longest minus shortest) has to be less than the smaller of 1 s and 10% of it. The value ST 2067-2 sets (60 s) is checked under ST 2067-2 §5.1.3 (BodyPartitionSpacing); when that finding is reported for a file, this one is not, as the same body partitions are the cause."
);

rule!(
    /// The index tables do not index every edit unit.
    IndexTablesIncomplete, Container, Shall, "5.1.1",
    "An IMF Essence Component shall have distributed and complete index tables (§5.1.1 item 9).",
    "A frame-wrapped track file whose index table segments index edit units 0-1439 and 2880-4319 but not 1440-2879.",
    "The index table segments of all partitions are read. Reported: essence without any index table segment, and edit units between 0 and the last indexed edit unit that no segment indexes. A segment with an EditUnitByteCount (a constant bit rate index) indexes the whole essence. Whether the last indexed edit unit is the last edit unit of the essence is not checked. Distribution is IndexTablesNotDistributed."
);

rule!(
    /// The index tables of a frame-wrapped variable bit rate file are all in one partition.
    IndexTablesNotDistributed, Container, Shall, "5.1.6",
    "Frame wrapped, variable bit-rate essence shall have distributed index tables (§5.1.6).",
    "A frame-wrapped track file with ten essence partitions and one index table, in the footer partition.",
    "A file is taken as frame-wrapped variable bit rate when its essence container label names a frame-wrapped mapping, told per mapping as the SMPTE Labels register names it (for JPEG 2000 the FU, I1, I2 and P1 labels, byte 15 01h, 03h, 04h and 06h), and its index table segments carry index entries (no EditUnitByteCount). With more than one essence partition, the index table segments have to be in more than one partition."
);

rule!(
    /// The index table of a PCM audio file is not a calculated (constant bit rate) index table.
    AudioIndexNotCalculated, Audio, Shall, "5.1.8",
    "Constant bitrate audio files shall have a calculated index table (§5.1.8).",
    "A clip-wrapped WAVE audio track file whose index table segment lists an index entry per edit unit and has an EditUnitByteCount of 0.",
    "Uncompressed PCM audio (the Broadcast Wave and AES3 Generic Container mappings of ST 382, 060e2b34.0401010x.0d010301.0206; 0207 is the MPEG PES mapping) is constant bit rate. Its index table segments have to give an EditUnitByteCount above 0 and carry no index entries."
);

rule!(
    /// Picture essence is not frame wrapped.
    PictureNotFrameWrapped, Video, Shall, "5.1.7",
    "Picture files shall be frame wrapped with complete index tables (§5.1.7).",
    "A JPEG 2000 track file with the clip-wrapped essence container label 060e2b34.04010107.0d010301.020c0200.",
    "A picture file is one whose essence track has the picture data definition. The Essence Container of its File Descriptor must not name a clip-wrapped mapping (told per mapping as the SMPTE Labels register names it); labels that do not give the wrapping (encrypted, multiple wrappings, mappings imferno does not classify) are not checked."
);

rule!(
    /// The essence container has a system item.
    SystemItemPresent, Container, Should, "5.2.3",
    "The Generic Container system item may be present but should not be used by IMF Essence Components (§5.2.3).",
    "A track file whose essence partition starts with a Generic Container system item (060e2b34.02530101.0d010301.04010100).",
    "Checked on the first item of each essence partition: a content package starts with its system item when it has one (ST 379-1)."
);

/// What SystemItemTimecodeNotInFilePackage reads, in both editions.
macro_rules! sys_item_tc_reading {
    () => {
        "No document ST 2067-5 cites normatively defines the layout of the system item's metadata; it is known only from documents cited informatively, along two paths. ST 377-1:2011 lists ST 385:2004 in its bibliography. ST 2067-2 (all editions) and ST 2067-5:2020 cite ST 436-1:2013 normatively, and its bibliography lists ST 385:2012 and ST 331:2011. ST 379-1:2009, which ST 2067-5 cites for the system item, refers to SMPTE 326M for the item type only informatively (Table 1). ST 385:2004 and ST 385:2012 agree on everything read here: the key, the bitmap and the places of the time stamps in the System Metadata Pack (§5.2). Only the System Metadata Pack of a CP-compatible system item (key 060e2b34.02xx0101.0d010301.04010100) is read, in the first content package of each essence partition: its bitmap says whether a creation (b5) or user (b4) date/time stamp is present, and a stamp counts as a timecode when its type byte is 81h, which ST 331:2011 §9.2 defines as an ST 12-1 timecode. Type 82h, an ST 309 date and time of day (ST 331:2011 §9.3), is not source timecode and is not counted. Reported when such a pack is found and no track of the top-level File Package has a timecode data definition (060e2b34.0401010x.01030201.01 to 03). The timecode values are not compared with the track and discontinuities are not looked for, since that would mean decoding the system item of every content package. Timecode in a GC-compatible system item (ST 394, ST 405) is not read."
    };
}

/// A system item carries a timecode, but the top-level File Package has no
/// timecode track to copy it to.
pub static SystemItemTimecodeNotInFilePackage: Rule<E> = Rule {
    name: "SystemItemTimecodeNotInFilePackage",
    category: Category::Container,
    description: "With sys_item_tc true (ST 2067-2 Table 2), a timecode carried in a system item belongs in the file package as well, so that the source timecode is kept, breaks and all (§5.2.3). Reported when a system item carries a timecode and the top-level File Package has no timecode track.",
    example: Some("A track file whose System Metadata Pack has the creation date/time stamp bit set and a stamp of type 81h (timecode), and whose File Package has only its picture track."),
    editions: &[
        checked(E::V2013, "5.2.3", Should)
            .interpret(concat!("ST 2067-5:2013 lists sys_item_tc among recommendations a shim may apply, so it is read as a recommendation, though its definition uses shall. ", sys_item_tc_reading!()), None),
        checked(E::V2020, "5.2.3", Shall)
            .severity(Severity::Warning)
            .reason(SYS_ITEM_TC_CONTESTED)
            .interpret(concat!("ST 2067-5:2020 requires the sys_item_tc value, where present, to be as Table 8 defines it. ", sys_item_tc_reading!()), None),
    ],
};

/// Why SystemItemTimecodeNotInFilePackage is a Warning under ST 2067-5:2020.
const SYS_ITEM_TC_CONTESTED: &str = "Contested: ST 2067-2 Table 2, which sets sys_item_tc true for IMF, only notes that System Item metadata can be copied or moved to header metadata, while Table 8 requires the copy; §5.2.3 recommends that IMF Essence Components not use the system item at all; and where the timecode sits in the system item is known only from documents cited informatively (ST 385 through the bibliographies of ST 377-1:2011 and ST 436-1:2013, and ST 331:2011 through that of ST 436-1:2013).";

rule!(
    /// The footer partition carries header metadata but is not closed and complete.
    FooterNotClosedComplete, Container, Shall, "5.3",
    "The footer of an essence component file may contain a copy of the header metadata and, when present, it shall be marked closed and complete (§5.3).",
    "A track file whose footer partition pack has a HeaderByteCount and the status Open Complete.",
    "Checked on the footer partition pack when it has a HeaderByteCount above 0; not checked when the footer partition could not be located."
);

rule!(
    /// The header partition does not start at the first byte of the file.
    HeaderPartitionNotAtStart, Container, Shall, "5.3",
    "The header partition of an essence component file shall start at the first byte of the file, with no run-in (§5.3).",
    "A track file with 100 bytes before its header partition pack.",
    "Reported only when the operational pattern is not a Generalized one: for a Generalized operational pattern (OP1a among them) ST 377-1 §6.2.1 forbids a run-in as well, and RunInPresent of ST 377-1 reports it."
);

rule!(
    /// The track file has no footer partition.
    FooterPartitionMissing, Container, Shall, "5.3",
    "All files shall have a footer partition unless the file is being written or the essence container specification forbids a footer (§5.3).",
    "A track file that ends after its last body partition, with no footer partition and no Random Index Pack.",
    "A Track File in a package is taken as finished, and none of the essence container specifications IMF uses forbids a footer. The footer is looked for through the FooterPartition item, the Random Index Pack and a walk of the KLV items to the end of the file; when it cannot be located reliably nothing is reported here. Reported only when the operational pattern is not a Generalized one: for a Generalized operational pattern (OP1a among them) FooterPartitionMissing of ST 377-1 (§6.2.7) reports it."
);

rule!(
    /// The essence partitions belong to more than one essence container.
    InterleavedEssenceContainers, Container, Shall, "5.1.4",
    "IMF Essence Components shall not contain interleaved Generic Containers (§5.1.4).",
    "A track file whose body partitions carry essence with BodySID 1 and BodySID 2.",
    "Checked on the partition packs: the partitions that carry essence (not Generic Stream partitions) all have to have the same BodySID. Not checked when the partitions cannot be found through the Random Index Pack or the footer."
);

rule!(
    /// PCM audio is not clip-wrapped.
    PcmAudioNotClipWrapped, Audio, Shall, "5.1.8",
    "PCM audio files shall be clip-wrapped (§5.1.8).",
    "A WAVE audio track file whose essence container label is the frame-wrapped Broadcast Wave mapping 060e2b34.04010101.0d010301.02060100.",
    "Checked on the essence container labels of the header partition pack: a Broadcast Wave or AES3 mapping label (0206) has to name a clip-wrapped mapping (byte 15 02h for Broadcast Wave, 04h for AES3). Sound essence in more than one essence element, whatever its label, is AudioEssenceNotClipWrapped."
);

rule!(
    /// The primary package is not the top-level file package.
    PrimaryPackageNotFilePackage, Metadata, Shall, "5.1.1",
    "An IMF Essence Component shall have its primary package identifier set to the identity of the top-level file package (§5.1.1 item 13).",
    "A Preface whose PrimaryPackage is the PackageID of the material package.",
    "Checked on the Preface PrimaryPackage of the header metadata imferno reads: it has to be present and equal the PackageID of the top-level file package (the source package the material package references). The 2020 header metadata table (§5.3 Table 9) says the same; the 2013 table names the material package, an error Amendment 1:2016 to the 2013 edition corrects."
);

rule!(
    /// The Essence Container Data set does not give BodySID and IndexSID, or gives the same value.
    EssenceContainerDataStreamIds, Container, Shall, "5.3",
    "Essence Container Data: BodySID and IndexSID shall be present and shall be different (§5.3, header metadata constraints).",
    "An EssenceContainerData set with IndexSID 1 and BodySID 1.",
    "Checked on each Essence Container Data set (EssenceStreamID and IndexStreamID in RegXML): both present, not 0 and not equal."
);

rule!(
    /// The edit rate of the essence track is not the rate of the essence.
    TrackEditRate, Container, Shall, "5.3",
    "The Edit Rate of a track for frame wrapped material shall equal the rate of content packages in the essence; clip wrapped audio shall have the edit rate set to the audio sampling rate (§5.3, header metadata constraints).",
    "A clip-wrapped WAVE track file whose file package sound track has EditRate 24/1 and AudioSampleRate 48000/1.",
    "The rate of content packages is taken from the File Descriptor's Sample Rate. Checked on the essence tracks of the top-level file package and of the material package (the table speaks of the EditRate of a track, any package's), against the descriptor of the top-level file package: essence whose Essence Container label names a frame-wrapped mapping (told per mapping as the SMPTE Labels register names it) against Sample Rate (for an interlaced picture, FrameLayout SeparateFields, a Sample Rate of twice the edit rate is accepted too: each content package holds two fields, and ST 377-1 G.2.2 and ST 422 Table A.1 give the field rate as the Sample Rate of I1 and I2 wrapping), and clip-wrapped uncompressed PCM audio (the Broadcast Wave and AES3 mappings, byte 15 02h and 04h) against the descriptor's Audio Sampling Rate. Other clip-wrapped sound essence is left out: the plug-ins that define it set its edit rate themselves (ST 2067-203 sets it to an integer multiple of the edit rate of the Main Image Virtual Track), which the 2020 edition allows (\"except as otherwise defined by a specific application\") and the 2013 text does not foresee."
);

rule!(
    /// A Multiple Descriptor is used in a file without both VBI and ANC data.
    MultipleDescriptorNotAllowed, Container, Shall, "5.3",
    "A Multiple Descriptor shall be present only for component files that have VBI and ANC data present, otherwise it shall not be used (§5.3, header metadata constraints).",
    "A JPEG 2000 track file whose top-level file package descriptor is a MultipleDescriptor holding one CDCI descriptor.",
    "Reported when the header metadata has a MultipleDescriptor and not both a VBI Data Descriptor and an ANC Data Descriptor."
);

rule!(
    /// A Network Locator or Text Locator is present.
    LocatorPresent, Container, Should, "5.3",
    "Network Locator and Text Locator should not be present in essence component files (§5.3, header metadata constraints).",
    "A File Descriptor with a Locators item holding a NetworkLocator.",
    "Reported when the header metadata has a NetworkLocator or a TextLocator set."
);

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &OperationalPatternQualifier,
    &KagSizeNotOne,
    &EssenceContainerLabelNotSingle,
    &RandomIndexPackMissing,
    &NotClosedComplete,
    &EssenceContainerNotGenericContainer,
    &EssenceContainerLabelMismatch,
    &EssenceTrackNotSingle,
    &PartitionMixedContent,
    &ClipWrappedPartitions,
    &BodyPartitionsIrregular,
    &IndexTablesIncomplete,
    &IndexTablesNotDistributed,
    &AudioIndexNotCalculated,
    &PictureNotFrameWrapped,
    &SystemItemPresent,
    &SystemItemTimecodeNotInFilePackage,
    &FooterNotClosedComplete,
    &PrimaryPackageNotFilePackage,
    &EssenceContainerDataStreamIds,
    &TrackEditRate,
    &MultipleDescriptorNotAllowed,
    &LocatorPresent,
    &HeaderPartitionNotAtStart,
    &FooterPartitionMissing,
    &InterleavedEssenceContainers,
    &PcmAudioNotClipWrapped,
    &WaveDescriptorMissing,
    &EssenceElementTypesMixed,
    &IndexPartitionNotAdjacent,
    &DurationNotAccurate,
    &DurationUnknown,
    &MpegDescriptorItemMissing,
    &VbiDescriptorMissing,
    &AncDescriptorMissing,
    &GenerationIdNotResolved,
    &StaticTrackMetadata,
    &DescriptiveSchemeNotListed,
    &AudioEssenceNotClipWrapped,
    &DataNotClipOrFrameWrapped,
    &AudioIndexNotVariable,
    &GenerationIdMissing,
    &ContentStoragePackages,
    &EssenceContainerDataNotSingle,
    &MaterialPackageSourceClipNotSingle,
    &MaterialPackageDurationMismatch,
    &EssenceDescriptorMissing,
];

rule!(
    /// Uncompressed PCM audio without a Wave Audio Essence Descriptor.
    WaveDescriptorMissing, Audio, Shall, "5.3",
    "A Wave Audio Essence Descriptor shall be present for all uncompressed PCM audio component files (§5.3, header metadata constraints).",
    "A track file with the Broadcast Wave clip-wrapped essence container label whose file package descriptor is a Generic Sound Essence Descriptor.",
    "Checked on the header metadata: when the file package descriptor names the Broadcast Wave and AES3 mapping of ST 382 (0206) as its essence container, the descriptor has to be a Wave Audio Essence Descriptor or the AES3 Audio Essence Descriptor (its subclass)."
);

rule!(
    /// The essence container holds essence elements of more than one type.
    EssenceElementTypesMixed, Container, Shall, "5.1.3",
    "Only one type of essence element shall be present (i.e. data, audio, picture or compound) in the essence container (§5.1.3).",
    "A track file whose essence partition holds GC Picture elements (060e2b34.01020101.0d010301.15...) and GC Sound elements (060e2b34.01020101.0d010301.16...).",
    "The keys of all essence elements in the essence partitions are read (not their values). The type is byte 13 of a Generic Container element key (060e2b34.01xxxxxx.0d010301.tt): 05h and 15h picture, 06h and 16h sound, 07h and 17h data, 18h compound. For an encrypted triplet (ST 429-6) the Source Key it carries, the key of the plaintext element, is read. System items, fill and keys of other forms (plug-in element keys) are not counted."
);

rule!(
    /// An index partition neither leads nor follows the essence partition it indexes.
    IndexPartitionNotAdjacent, Container, Shall, "5.1.6",
    "At each partition point, the index partition shall either lead (precede) the essence partition that it indexes or follow it (§5.1.6, index_strategy_frame and index_strategy_clip).",
    "A frame-wrapped track file whose index table segment for the edit units of the first essence partition is in the footer, after nine other essence partitions.",
    "Each index table segment is matched to the essence partition holding the first edit unit it indexes (through the BodyOffset of the essence partitions). It has to be in the partition just before or just after that one; Generic Stream partitions in between are passed over, as they hold neither essence nor index tables of the essence container. A segment repeated elsewhere (ST 377-1 allows repeating index table segments, e.g. in the footer) is not reported when one copy is in place. Which of lead and follow an application requires is its own rule: ST 2067-2 requires follow (IndexPartitionNotFollowing)."
);

rule!(
    /// The duration of the essence track differs from the essence the index tables index.
    DurationNotAccurate, Container, Shall, "5.3",
    "Known duration values shall be accurately signaled; SourceClip durations use the same rule as Sequences (§5.3, header metadata constraints).",
    "A frame-wrapped JPEG 2000 track file whose file package picture Sequence has Duration 1440 while its index tables index 1438 edit units.",
    "The Durations of the Sequences on the Timeline Tracks of the top-level file package (essence and timecode tracks) are compared with the edit units the index tables give, for the tracks whose edit rate is the index edit rate: for frame-wrapped essence with index entries, the edit units indexed (Index Start Position plus the number of index entries, the highest over the segments); for frame-wrapped essence with a constant EditUnitByteCount, the number of essence elements when each is EditUnitByteCount bytes long; for clip-wrapped uncompressed PCM audio (the Broadcast Wave and AES3 mappings) with a constant EditUnitByteCount, the length of the essence element divided by it (essence in more than one element is not one clip and is not compared: AudioEssenceNotClipWrapped). Frame wrapping is told from the essence container label per mapping, as the SMPTE Labels register names it (for JPEG 2000 the FU, I1, I2 and P1 labels). Other essence is not compared: a clip-wrapped timed text or data element is indexed as one edit unit, and the timed text mapping (0213) does not give the wrapping in byte 15. The material package is not compared, as it may play a part of the file package. The Durations of the SourceClips of a Sequence are tied to it by ST 377-1 Annex B.9 (SequenceDurationMismatch). A Duration of -1 is DurationUnknown."
);

rule!(
    /// A finished track file still gives an unknown duration.
    DurationUnknown, Container, Shall, "5.3",
    "Unknown duration may be flagged as -1 in the header during writing; duration values shall be updated in footer (and optionally header) partitions when a file writing operation finishes (§5.3, header metadata constraints).",
    "A track file whose footer header metadata gives the picture Sequence Duration -1.",
    "A Track File in a package is taken as finished. Checked on the header metadata imferno reads (the copy in the footer partition when there is one, otherwise the one in the header partition): the Sequences and SourceClips on the Timeline Tracks of every package shall not have the Duration -1."
);

rule!(
    /// An MPEG video descriptor lacks an item ST 2067-5 lists.
    MpegDescriptorItemMissing, Video, Shall, "5.3",
    "When present for MPEG video component files, the MPEG Descriptor shall include picture essence coding, display width and height, aspect ratio, constant B frames, MaxGOP, B picture count, bit rate, ProfileAndLevel and vertical subsampling (§5.3, header metadata constraints).",
    "An MPEG Video Descriptor without a MaxGOP item.",
    "Checked on each MPEG Video Descriptor of the header metadata of an MPEG video component file: one whose essence container label is an MPEG mapping of video, an MPEG elementary stream with a video stream ID (ST 381-1: 060e2b34.0401010x.0d010301.0204, byte 15 60h to 6Fh) or AVC (ST 381-3: 020f, 0210); an MPEG Video Descriptor over other essence is not one of these files. The items are read as Picture Essence Coding (PictureCompression in RegXML), Display Width, Display Height, Aspect Ratio (ImageAspectRatio), Constant B Frames (ConstantBPictureCount), Max GOP, B Picture Count (MaxBPictureCount), Bit Rate, Profile And Level and Vertical Subsampling."
);

rule!(
    /// A VBI component has no VBI Data Descriptor.
    VbiDescriptorMissing, Container, Shall, "5.3",
    "A VBI Data Descriptor shall be present for all VBI components (§5.3, header metadata constraints; ST 436).",
    "A track file whose essence container label is the ST 436 VBI mapping (060e2b34.04010109.0d010301.020d0000) and whose file package descriptor is a Data Essence Descriptor.",
    "A VBI component is a file whose header metadata names the ST 436 VBI Line mapping (060e2b34.0401010x.0d010301.020d...) as an essence container (the Preface EssenceContainers or a File Descriptor's Essence Container). It has to carry a VBI Data Descriptor."
);

rule!(
    /// An ANC component has no ANC Data Descriptor.
    AncDescriptorMissing, Container, Shall, "5.3",
    "An ANC Data Descriptor shall be present for all ANC components (§5.3, header metadata constraints; ST 436).",
    "A track file whose essence container label is the ST 436 ANC mapping (060e2b34.04010109.0d010301.020e0000) and whose file package descriptor is a Data Essence Descriptor.",
    "An ANC component is a file whose header metadata names the ST 436 ANC Packet mapping (060e2b34.0401010x.0d010301.020e...) as an essence container (the Preface EssenceContainers or a File Descriptor's Essence Container). It has to carry an ANC Data Descriptor."
);

rule!(
    /// A set's Generation ID names no Identification set of the file.
    GenerationIdNotResolved, Metadata, Shall, "5.3.1",
    "All data sets shall include a generation ID that references an identification set within the same file (§5.3.1).",
    "A Source Clip whose GenerationUID is a UUID that no Identification set of the header metadata has as its ThisGenerationUID.",
    "Checked on the header metadata imferno reads: every Generation UID (LinkedGenerationID in RegXML) has to equal the This Generation UID (GenerationID) of an Identification set, and the header metadata has to have an Identification set. A set without a Generation UID is GenerationIdMissing."
);

/// A set of the header metadata has no Generation ID.
pub static GenerationIdMissing: Rule<E> = Rule {
    name: "GenerationIdMissing",
    category: Category::Metadata,
    description: "All data sets shall include a generation ID that references an identification set within the same file (§5.3.1).",
    example: Some("A Source Clip set of the header metadata without a GenerationUID item."),
    editions: &[
        checked(E::V2013, "5.3.1", Shall).severity(Severity::Warning).reason(GENERATION_ID_REASON).interpret(GENERATION_ID, None),
        checked(E::V2020, "5.3.1", Shall).severity(Severity::Warning).reason(GENERATION_ID_REASON).interpret(GENERATION_ID, None),
    ],
};

const GENERATION_ID_REASON: &str = "The text contradicts itself: §5.1.1 item 15 defers to the MXF rules, which let an unchanged set leave the Generation UID out, while §5.3.1 asks it of all data sets.";

const GENERATION_ID: &str = "Checked on the local sets of the header metadata imferno reads (the copy in the footer partition when there is one, otherwise the one in the header partition): every set has to carry a Generation UID item. Identification sets are left out: ST 377-1 says the Generation UID shall not be encoded in them. The two sentences of ST 2067-5 disagree. §5.1.1 item 15 says \"All data sets shall follow MXF generation ID rules\", and ST 377-1 §7.5.2 lets a set that is unchanged since the file was created leave the Generation UID out (it is then taken to belong to the first Identification set). §5.3.1 says \"All data sets shall include a generation ID\". A file following the MXF rules can fail §5.3.1, so a missing Generation UID is a Warning rather than an Error. Whether the Identification set a Generation UID names describes the set's last change is not recorded in the file.";

rule!(
    /// Metadata is placed on a static track.
    StaticTrackMetadata, Metadata, Should, "5.3",
    "Metadata may be present on a static track, but this is discouraged: static metadata should be placed on an event track with the duration of the file (§5.3, header metadata constraints).",
    "A top-level file package with a Static Track whose Sequence holds a DM Segment.",
    "Reported for each package with a Static Track. Not reported in ISXD Track Files: ST 2067-202 places the Text-Based frameworks of their static XML documents on a Static Track."
);

rule!(
    /// A private or application-defined descriptive metadata scheme is not listed in the Preface.
    DescriptiveSchemeNotListed, Metadata, Shall, "5.4.1",
    "When present, private, application-defined metadata schemes, and extensions to SMPTE ST 380 DMS-1-based schemes, shall be identified in the preface (§5.4.1).",
    "A DM Segment whose DM Framework is a set of a private scheme, in a file whose Preface DescriptiveSchemes batch is empty.",
    "Checked on the DM Framework of every DM Segment of the header metadata. A framework is taken as one of a private or application-defined scheme when its set is not in the SMPTE registers imferno reads the header metadata with, or is registered for a scheme other than DMS-1 (ST 380), the cryptographic framework (ST 429-6), the text-based framework (RP 2057) and the EIDR framework. The Preface DescriptiveSchemes batch then has to hold a label other than those of these public schemes (060e2b34.0401010x.0d010401.01, .02, .04 and .05). Which label names which private scheme cannot be told. A DMS-1 framework is taken as extended when one of its sets (a set of the DMS-1 classes, 060e2b34.027f0101.0d010401.01) carries an item that the SMPTE Groups register does not list for its class, or strong-references a set of a class the registers do not know; ST 380 has one edition (2004), so anything else in a DMS-1 framework is an extension. Such a file also needs a label other than those of the public schemes. Sets of an extension that are only referenced from other extension sets are not followed."
);

rule!(
    /// Audio essence is not clip-wrapped.
    AudioEssenceNotClipWrapped, Audio, Shall, "5.1.1",
    "An IMF Essence Component shall be clip wrapped for audio essence, per the designated GC (§5.1.1 item 4).",
    "An IAB track file whose essence partition holds one GC Sound element per frame.",
    "Read from the essence: a clip-wrapped file holds all of its essence in one essence element. Reported when the essence elements are Generic Container sound elements (key byte 13 06h or 16h, including inside an encrypted triplet) and there is more than one of them. PCM audio whose essence container label names a frame-wrapped mapping is PcmAudioNotClipWrapped instead."
);

rule!(
    /// Data essence is neither clip-wrapped nor frame-wrapped.
    DataNotClipOrFrameWrapped, Container, Shall, "5.1.1",
    "An IMF Essence Component shall be clip wrapped or frame wrapped for data essence, per the designated GC (§5.1.1 item 5).",
    "A data track file with 2 400 GC Data elements whose index tables index 1 200 edit units.",
    "Read from the essence: clip-wrapped data is one essence element; frame-wrapped data is one essence element per edit unit. Reported when the essence elements are Generic Container data elements (key byte 13 07h or 17h, including inside an encrypted triplet), there is more than one of them, and their number differs from the edit units the index tables index (the index entries of a variable bit rate index; for a constant bit rate index, every element has to be EditUnitByteCount bytes long, key and length included). Not checked without an index table."
);

rule!(
    /// Variable bit rate audio has a constant bit rate index table.
    AudioIndexNotVariable, Audio, Shall, "5.1.8",
    "Variable bitrate audio files shall have a variable bitrate (VBR) index table (§5.1.8).",
    "A clip-wrapped IAB track file whose index table gives an EditUnitByteCount of 2000 for 240 edit units while its essence element is 431 655 bytes long.",
    "Audio is taken as variable bit rate when an index table that claims a constant bit rate (an EditUnitByteCount above 0, no index entries) does not fit the essence: for clip-wrapped audio (one essence element), the element is not EditUnitByteCount times the edit units the index table segments give (when they give their duration) or not a multiple of it; for frame-wrapped audio, an element is not EditUnitByteCount bytes long, key and length included. Uncompressed PCM audio is constant bit rate and is left out (AudioIndexNotCalculated). Audio whose index table carries index entries has a variable bit rate index table."
);

rule!(
    /// The Content Storage does not hold one material package and one top-level file package.
    ContentStoragePackages, Metadata, Shall, "5.3",
    "The Content Storage shall hold 1 material package and 1 top-level file package (§5.3, header metadata constraints).",
    "A track file whose material package Source Clips reference two different file packages.",
    "Checked on the header metadata imferno reads (the copy in the footer partition when there is one, otherwise the one in the header partition). The material packages counted are those in the Content Storage and the Material Package sets of the header metadata (ST 377-1 §9.5.7: the Content Storage references every package of the file). A top-level file package is a file package of the file that a material package references directly (ST 377-1 §3, Top-Level File Package): the distinct Source Package IDs of the material package's Source Clips, leaving out the zero value, each matched with a Source Package in the Content Storage. A Source Package ID that names no package of the file counts as a top-level file package that is not there."
);

rule!(
    /// The Content Storage does not hold one Essence Container Data entry for the top-level file package.
    EssenceContainerDataNotSingle, Metadata, Shall, "5.3",
    "The Essence Container Data shall be one single entry corresponding to the single Generic Container (§5.3, header metadata constraints).",
    "A track file whose Content Storage references two Essence Container Data sets.",
    "Checked on the header metadata imferno reads: the Essence Container Data sets the Content Storage references and the Essence Container Data sets of the header metadata have to be one. The entry corresponds to the Generic Container of the file when its Linked Package UID is the top-level file package, the package that describes that container (ST 377-1 §9.5.8: each Essence Container Data set defines the stream IDs for one top-level file package)."
);

rule!(
    /// A material package essence track does not hold exactly one Source Clip.
    MaterialPackageSourceClipNotSingle, Metadata, Shall, "5.3",
    "The material package shall be compliant with OP1a (§5.3, header metadata constraints): a single item, so one Source Clip on its essence track.",
    "A material package picture track whose Sequence holds two Source Clips.",
    "OP1a is Single Item and Single Package; ST 377-1 §8.3.1 defines Single Item as \"a single Material Package Source Clip which is the same duration as the Top-Level File Package(s)\". The Sequence of each essence Timeline Track (picture, sound or data data definition) of the material package has to hold exactly one Source Clip. Timecode and descriptive metadata tracks are left out."
);

rule!(
    /// The material package Source Clip does not last as long as the top-level file package.
    MaterialPackageDurationMismatch, Metadata, Shall, "5.3",
    "The material package shall be compliant with OP1a (§5.3, header metadata constraints): its single Source Clip has the same duration as the top-level file package.",
    "A material package picture Source Clip with Duration 1438 at 24/1 while the file package picture Sequence has Duration 1440 at 24/1.",
    "ST 377-1 §8.3.1 defines Single Item as \"a single Material Package Source Clip which is the same duration as the Top-Level File Package(s)\". The Duration of the Source Clip on each essence track of the material package is compared, as time, with the Duration of the Sequence on the essence track of the top-level file package; the two may use different edit rates, and a difference smaller than one edit unit of the material package track is not reported. Durations that are absent, -1 (unknown, DurationUnknown) or do not parse are not compared."
);

rule!(
    /// The top-level file package has no essence descriptor.
    EssenceDescriptorMissing, Metadata, Shall, "5.3",
    "There shall be a single essence descriptor for the essence of the source package (§5.3, header metadata constraints).",
    "A top-level file package without a Descriptor item.",
    "Checked on the top-level file package of the header metadata imferno reads: it has to carry a descriptor (EssenceDescription in RegXML). More than one is MultipleDescriptorNotAllowed."
);
