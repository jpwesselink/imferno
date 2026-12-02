//! Requirements of SMPTE ST 2067-5:2013 and ST 2067-5:2020 (IMF Essence
//! Component).
//!
//! ST 2067-2 §5.1.1 makes this standard apply to every Track File (the
//! 2013 and 2016 editions of ST 2067-2 reference the 2013 edition, the
//! 2020 edition the 2020 one); the requirements are counted here, not
//! again under ST 2067-2.

use super::ReqStrength::{Shall, ShallNot, Should, ShouldNot};
use super::{c, na, nc, nm, part, sum, Entry, Uncounted};
use super::{DEF, MEANING, PROCESS, READERS, SPECS};

/// The shim parameters.
const SHIM: &str = "defines a shim parameter that an application specification sets; nothing in the files names the shim";
/// Descriptive metadata.
const DM: &str = "the descriptive metadata and the tracks that carry it are not read";
/// Durations.
const DURATIONS: &str =
    "the durations of the header metadata are not compared with the essence or the index tables";

/// The Generic Container labels.
const GC: &str = "checked for the Generic Container labels and the labels IMF plug-ins prescribe for their Generic Container mappings; a label imferno does not know is reported as not checked (EssenceContainerNotRecognised)";
/// The shim parameters on VBI and ANC data in picture essence.
const ANC: &str = "depends on a shim parameter that each Application defines (ST 2067-2 Table 3); VBI and ANC data in the picture essence are not read";

pub(crate) static ENTRIES: &[Entry] = &[
    // 4.2 General IMF Essence Component and Shims
    na(&["4.2", "4.2"], Shall, "The general provisions apply to every IMF Essence Component and set the most a device has to handle", DEF),
    na(&["4.2", "4.2"], Shall, "Each shim narrows the variability the general provisions allow", SPECS),
    na(&["4.2", "4.2"], ShallNot, "Shims add no capability the general provisions do not require", SPECS),
    na(&["4.2", "4.2"], Shall, "Shims only limit the general provisions", SPECS),
    // 5.1.1 General
    c(&["5.1.1", "5.1.1"], Shall, "An IMF Essence Component holds one essence track of one essence type", &["EssenceTrackNotSingle"]),
    part(&["5.1.1", "5.1.1"], Shall, "Item 1: the essence is wrapped in the MXF Generic Container (ST 379-1 or ST 379-2)", GC, &["EssenceContainerNotGenericContainer"]),
    sum(&["5.1.1", "5.1.1"], Shall, "Item 2: the file is a mono-essence MXF file", &["5.1.3"]),
    c(&["5.1.1", "5.1.1"], Shall, "Item 3: picture essence is frame-wrapped", &["PictureNotFrameWrapped"]),
    part(&["5.1.1", "5.1.1"], Shall, "Item 4: audio essence is clip-wrapped", "checked for PCM audio (the Broadcast Wave and AES3 mappings); for other sound essence containers the wrapping is not checked", &["PcmAudioNotClipWrapped"]),
    nc(&["5.1.1", "5.1.1"], Shall, "Item 5: data essence is clip-wrapped or frame-wrapped", "the wrapping of data essence containers is not checked"),
    c(&["5.1.1", "5.1.1"], Shall, "Item 6: a frame-wrapped file is regularly partitioned", &["BodyPartitionsIrregular"]),
    c(&["5.1.1", "5.1.1"], Shall, "Item 7: each body partition holds only header metadata, index tables or essence", &["PartitionMixedContent"]),
    c(&["5.1.1", "5.1.1"], Shall, "Item 8: the header or footer partition says closed and complete", &["NotClosedComplete"]),
    part(&["5.1.1", "5.1.1"], Shall, "Item 9: the index tables are distributed and complete", "completeness is checked; distribution is checked for frame-wrapped variable bit rate essence (5.1.6) only", &["IndexTablesIncomplete", "IndexTablesNotDistributed"]),
    c(&["5.1.1", "5.1.1"], Shall, "Item 10: the operational pattern is OP1a", &["ST2067-2/OperationalPatternNotOP1A"]),
    c(&["5.1.1", "5.1.1"], ShouldNot, "Item 11: no system item", &["SystemItemPresent"]),
    c(&["5.1.1", "5.1.1"], Shall, "Item 12: the KAG size is 1", &["KagSizeNotOne"]),
    c(&["5.1.1", "5.1.1"], Shall, "Item 13: the primary package is the top-level file package", &["PrimaryPackageNotFilePackage"]),
    na(&["5.1.1", "5.1.1"], Shall, "Item 13: the UMID of the top-level file package identifies the essence component", DEF),
    nm(&["5.1.1", "5.1.1"], Shall, "Item 14: at creation, at least 8 KB of fill follows the header partition", "concerns the file as it was first written; extending the header metadata in place may have used the fill since"),
    sum(&["5.1.1", "5.1.1"], Shall, "Item 15: all sets follow the MXF Generation ID rules", &["5.3.1"]),
    // 5.1.2 Generic Container
    part(&["5.1.2", "5.1.2"], Shall, "The essence is wrapped in the MXF Generic Container", GC, &["EssenceContainerNotGenericContainer"]),
    na(&["5.1.2", "5.1.2"], Shall, "The Generic Container specification an application selects alone defines its use; the other is ignored", READERS),
    na(&["", "5.1.2"], Shall, "Track Files take the gc_type shim parameter of Table 2", SHIM),
    // 5.1.3 Mono Essence
    c(&["5.1.3", "5.1.3"], Shall, "The file package has one essence track", &["EssenceTrackNotSingle"]),
    nc(&["5.1.3", "5.1.3"], Shall, "The essence container holds one type of essence element", "the keys of all essence elements would have to be compared; imferno reads the first element of each partition"),
    c(&["5.1.3", "5.1.3"], Shall, "Audio with interleaved channels counts as mono-essence and is described by one track of the file package", &["EssenceTrackNotSingle"]),
    part(&["5.1.3", "5.1.3"], Shall, "The mono-essence flag of the OP1a header metadata is set", "ST 378 and ST 377-1 define no item of that name; the uni-track qualifier bit of the operational pattern is checked under 5.2.1", &["OperationalPatternQualifier"]),
    // 5.1.4 Interleaving
    c(&["5.1.4", "5.1.4"], ShallNot, "No interleaved Generic Containers", &["InterleavedEssenceContainers"]),
    // 5.1.5 Partitions
    c(&["5.1.5", "5.1.5"], Shall, "A partition holds only one of header metadata, essence, an index table or a generic stream", &["PartitionMixedContent"]),
    na(&["", "5.1.5"], Shall, "Track Files take the partition_spacing shim parameter of Table 3", SHIM),
    c(&["5.1.5", "5.1.5"], Shall, "Body partitions of a frame-wrapped file are regularly spaced in time", &["BodyPartitionsIrregular"]),
    c(&["5.1.5", "5.1.5"], Shall, "Regular: the spacing varies by less than 1 s and less than 10% of the spacing", &["BodyPartitionsIrregular"]),
    part(&["5.1.5", "5.1.5"], Shall, "A clip-wrapped file has a header partition, a body partition with the index table, one with the essence, and a footer partition", "the footer and the single essence partition are checked; a body partition with the index table is not required, as the index_strategy_clip shim parameter may put the index table in the footer", &["ClipWrappedPartitions"]),
    c(&["5.1.5", "5.1.5"], Shall, "A closed and complete file has a Random Index Pack", &["RandomIndexPackMissing"]),
    // 5.1.6 Index Tables
    c(&["5.1.6", "5.1.6"], Shall, "Frame-wrapped variable bit rate essence has distributed index tables", &["IndexTablesNotDistributed"]),
    na(&["", "5.1.6"], Shall, "Track Files take the index table shim parameters of Table 4", SHIM),
    nc(&["5.1.6", "5.1.6"], Shall, "At each partition point the index partition leads or follows the essence partition it indexes", "whether the index partitions of a file all lead or all follow is not checked (ST 2067-2 §5.1.4 requires follow and is checked there)"),
    na(&["5.1.6", "5.1.6"], Shall, "Each application specifies lead or follow", SPECS),
    // 5.1.7 Picture
    na(&["5.1.7", "5.1.7"], Should, "Shims define the variability allowed for picture essence", SPECS),
    na(&["", "5.1.7"], Shall, "Picture Track Files take the shim parameters of Table 5", SHIM),
    nc(&["5.1.7", "5.1.7"], Shall, "picture_custom_ANC true: VBI data is also carried in the picture essence", ANC),
    nc(&["5.1.7", "5.1.7"], Shall, "picture_render_ANC true: VBI data is coded as active video", ANC),
    part(&["5.1.7", "5.1.7"], Shall, "Picture files are frame-wrapped with complete index tables", "frame wrapping and complete index tables are checked; for clip-wrapped picture essence completeness is not checked separately", &["PictureNotFrameWrapped", "IndexTablesIncomplete"]),
    // 5.1.8 Audio
    c(&["5.1.8", "5.1.8"], Shall, "PCM audio files are clip-wrapped", &["PcmAudioNotClipWrapped"]),
    nc(&["5.1.8", "5.1.8"], Shall, "Encoded or compressed audio carried as data is clip-wrapped", "such data tracks are not told apart from other data essence"),
    na(&["", "5.1.8"], Shall, "Audio Track Files take the shim parameters of Table 6", SHIM),
    part(&["5.1.8", "5.1.8"], Shall, "Constant bit rate audio has a calculated index table", "checked for PCM audio; other constant bit rate audio codings are not recognised", &["AudioIndexNotCalculated"]),
    nc(&["5.1.8", "5.1.8"], Shall, "Variable bit rate audio has a variable bit rate index table", "variable bit rate audio is not recognised from the essence container label"),
    // 5.1.9 Data
    na(&["5.1.9", "5.1.9"], Shall, "Applications define the wrapping of data", SPECS),
    na(&["", "5.1.9"], Shall, "Data Track Files take the shim parameters of Table 7", SHIM),
    // 5.2 Header Metadata and Operational Pattern Constraints
    c(&["5.2.1", "5.2.1"], Shall, "The operational pattern is OP1a", &["ST2067-2/OperationalPatternNotOP1A"]),
    c(&["5.2.1", "5.2.1"], Shall, "The qualifier bits say internal essence, streamable and uni-track", &["OperationalPatternQualifier"]),
    c(&["5.2.2", "5.2.2"], Shall, "One essence container label, the one of the container used", &["EssenceContainerLabelNotSingle", "ST377-1/PartitionEssenceContainersIncomplete"]),
    c(&["5.2.3", "5.2.3"], ShouldNot, "No Generic Container system item", &["SystemItemPresent"]),
    nc(&["5.2.3", "5.2.3"], Should, "System item metadata IMF uses is copied to the header metadata or to ST 436 data tracks", "the content of a system item is not read"),
    na(&["", "5.2.3"], Shall, "sys_item_tc, when given, is as Table 8 defines it", SHIM),
    nc(&["5.2.3", "5.2.3"], Shall, "sys_item_tc true: system item timecode is copied to the file package", "applies under ST 2067-2, which sets sys_item_tc true; the timecode of a system item is not read nor compared with the timecode tracks of the file package"),
    c(&["5.2.5", "5.2.5"], Shall, "The KAG size is 1 unless the essence container specification conflicts", &["KagSizeNotOne"]),
    c(&["5.2.5", "5.2.5"], Shall, "In a conflict, the KAG size of the essence container specification is used", &["KagSizeNotOne"]),
    // 5.3 Header Metadata Parameters and Constraints
    c(&["5.3", "5.3"], Shall, "The header partition starts at the first byte of the file, with no run-in", &["HeaderPartitionNotAtStart", "ST377-1/RunInPresent"]),
    c(&["5.3", "5.3"], Shall, "The header partition holds header metadata", &["ST377-1/MissingHeaderMetadata"]),
    nc(&["5.3", "5.3"], Shall, "The file complies with ST 377-1", "imferno checks a part of ST 377-1 (see its rules); there is no requirement list for ST 377-1 yet"),
    c(&["5.3", "5.3"], Shall, "A footer with a copy of the header metadata is closed and complete", &["FooterNotClosedComplete"]),
    c(&["5.3", "5.3"], Shall, "There is a footer partition", &["FooterPartitionMissing", "ST377-1/FooterPartitionMissing"]),
    nc(&["5.3", ""], Shall, "Table: the primary package is the material package", "conflicts with item 13 of 5.1.1 of the same edition, which is checked (PrimaryPackageNotFilePackage); corrected to the top-level file package by Amendment 1:2016"),
    c(&["", "5.3"], Shall, "Table 9: the primary package is the top-level file package", &["PrimaryPackageNotFilePackage"]),
    na(&["5.3", "5.3"], Shall, "Table: each device that alters the file adds one Identification set", PROCESS),
    na(&["5.3", "5.3"], Shall, "Table: applications that edit a file keep the lower level source packages", PROCESS),
    c(&["5.3", "5.3"], Shall, "Table: BodySID and IndexSID of the Essence Container Data are present and differ", &["EssenceContainerDataStreamIds"]),
    c(&["5.3", "5.3"], Shall, "Table: the material package has one essence track", &["EssenceTrackNotSingle"]),
    c(&["5.3", "5.3"], Shall, "Table: one essence descriptor for the essence of the file package", &["MultipleDescriptorNotAllowed"]),
    c(&["5.3", "5.3"], Shall, "Table: the edit rate of a frame-wrapped track is the rate of the content packages", &["TrackEditRate"]),
    part(&["5.3", ""], Shall, "Table: clip-wrapped audio has the audio sampling rate as edit rate", "checked for clip-wrapped PCM audio; other clip-wrapped sound essence is left out", &["TrackEditRate"]),
    c(&["", "5.3"], Shall, "Table 9: clip-wrapped audio has the audio sampling rate as edit rate, unless an application says otherwise", &["TrackEditRate"]),
    nm(&["5.3", "5.3"], Shall, "Table: metadata on an event track lasts as long as it is valid", MEANING),
    nc(&["5.3", "5.3"], Should, "Table: static metadata goes on an event track lasting the whole file", DM),
    na(&["5.3", "5.3"], Should, "Table: applications editing files keep in mind that static metadata may change", READERS),
    nc(&["5.3", "5.3"], Shall, "Table: known durations are given exactly", DURATIONS),
    nc(&["5.3", "5.3"], Shall, "Table: durations are updated in the footer when writing ends", DURATIONS),
    nc(&["5.3", "5.3"], Shall, "Table: SourceClip durations follow the rule for Sequences", DURATIONS),
    nc(&["5.3", "5.3"], Shall, "Table: an MPEG descriptor carries the items listed", "the items of MPEG descriptors are not checked"),
    c(&["5.3", "5.3"], Shall, "Table: uncompressed PCM audio files have a Wave Audio Essence Descriptor", &["WaveDescriptorMissing"]),
    nc(&["5.3", "5.3"], Shall, "Table: VBI components have a VBI Data Descriptor", "VBI and ANC components are not recognised"),
    nc(&["5.3", "5.3"], Shall, "Table: ANC components have an ANC Data Descriptor", "VBI and ANC components are not recognised"),
    c(&["5.3", "5.3"], Shall, "Table: a Multiple Descriptor only in files with VBI and ANC data", &["MultipleDescriptorNotAllowed"]),
    c(&["5.3", "5.3"], ShouldNot, "Table: no Network Locator", &["LocatorPresent"]),
    c(&["5.3", "5.3"], ShouldNot, "Table: no Text Locator", &["LocatorPresent"]),
    na(&["5.3", "5.3"], Shall, "Table: ingest_TC says how file creation sets the timecode", PROCESS),
    na(&["5.3", "5.3"], Shall, "Table: lead_TC says which timecode track applications use", READERS),
    nc(&["5.3", "5.3"], Shall, "The header metadata of the file is always valid", "the header metadata is checked against a part of ST 377-1 only"),
    na(&["5.3", "5.3"], Shall, "Writers follow the process of Figure 2", PROCESS),
    c(&["5.3", "5.3"], Shall, "When writing ends, the header or footer is closed and complete", &["NotClosedComplete"]),
    c(&["5.3", "5.3"], Shall, "A footer copy of the header metadata is closed and complete", &["FooterNotClosedComplete"]),
    // 5.3.1 Package labeling
    nc(&["5.3.1", "5.3.1"], Shall, "Every set has a Generation ID that names an Identification set of the same file", "the GenerationUID of the sets is not compared with the Identification sets"),
    na(&["5.3.1", "5.3.1"], Shall, "Applications that modify a file add an Identification set and keep the others", PROCESS),
    // 5.4.1 Other descriptive metadata schemes
    nc(&["5.4.1", "5.4.1"], Shall, "Private and DMS-1 based descriptive metadata schemes are listed in the Preface", DM),
    // 6 Generic Shim
    na(&["6.1", "6.1"], Shall, "A shim identifier identifies the shim", SPECS),
    na(&["", "6.1"], Shall, "shim_id is as Table 10 defines it", SHIM),
    na(&["6.7", "6.7"], Shall, "Table 16 lists the header metadata shim parameters", SPECS),
];

pub(crate) static UNCOUNTED: &[Uncounted] = &[];
