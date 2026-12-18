//! Requirements of SMPTE ST 2067-204:2026-05 (Audio with ADM Metadata
//! Plug-in).

use super::ReqStrength::{Shall, ShallNot, Should};
use super::{c, na, nc, nm, part, sum, x, Entry, Uncounted};
use super::{DEF, READERS, SPECS};

/// The ST 2131 SubDescriptors.
const ST2131: &str = "needs the ST 2131 SubDescriptors of the header metadata, which the SMPTE registers imferno embeds do not define yet, so they are not read";
/// The ADM metadata.
const ADM: &str = "needs the ADM metadata (ITU-R BS.2076) of the <axml> chunk in the Track File to be read, which imferno does not do";
const PRIMARY_LANGUAGE: &str =
    "which language is primary is the author's choice and is not recorded in the files";
const ANY_NUMBER: &str = "allows any number, including none; nothing to check";
const SCHEMA_DOC: &str = "concerns the schema document itself";

pub(crate) static ENTRIES: &[Entry] = &[
    na(&["4"], Shall, "The terms of ST 2131 apply", DEF),
    // 5 ADM Audio Track File
    part(&["5.1"], Shall, "An ADM Audio Track File complies with ST 2067-2:2020 §5.1 and §5.3.2 to §5.3.5", "a Wave Audio Essence Descriptor is required; the ST 2067-2 rules imferno has for Track Files and Audio Track Files run on every Track File of the package, and not all requirements of those subclauses are checked (see ST 2067-2)", &["TrackFileNotWAVEPCM"]),
    c(&["5.1"], Shall, "Channel Assignment is the AudioLabelingFrameworkADMContent label", &["TrackFileChannelAssignment"]),
    nc(&["5.2"], Shall, "An ADM Audio Track File complies with ST 2131", ST2131),
    nc(&["5.2"], Shall, "Its Sound Track follows the Standard ADM Constraints configuration of ST 2131", ST2131),
    nc(&["5.2"], Shall, "The <axml> RIFFChunkDefinitionSubDescriptor comes with an ADMAudioMetadataSubDescriptor", ST2131),
    nc(&["5.3"], Should, "Table 1: ADMProfileLevelULBatch is present", ST2131),
    part(&["5.4.1"], Shall, "The Top-Level File Package uses the ST 2131 labeling framework for ADM content", "the Channel Assignment label is checked; the ST 2131 label SubDescriptors are not read", &["TrackFileChannelAssignment"]),
    nc(&["5.4.1"], Shall, "One ADMSoundfieldGroupLabelSubDescriptor for each soundfield group of the ADM metadata", ADM),
    c(&["5.4.1"], ShallNot, "No AudioChannel, SoundfieldGroup or GroupOfSoundfieldGroups label SubDescriptors", &["ForbiddenMCASubDescriptor"]),
    nc(&["5.4.2"], Shall, "Table 2: MCALabelDictionaryID is present and set as ST 2131 says", ST2131),
    nc(&["5.4.2"], Shall, "Table 2: MCATagSymbol is present and set as ST 2131 says", ST2131),
    nc(&["5.4.2"], Shall, "Table 2: MCATagName is present and set as ST 2131 says", ST2131),
    nm(&["5.4.2"], Shall, "Table 2: the spoken language is the soundfield group's primary spoken language", PRIMARY_LANGUAGE),
    nm(&["5.4.2"], Shall, "Table 2: the spoken language is absent only when the group has no primary spoken language", PRIMARY_LANGUAGE),
    nc(&["5.4.2"], Should, "Table 2: MCAContent is present", ST2131),
    nc(&["5.4.2"], Should, "Table 2: MCAUseClass is present", ST2131),
    nc(&["5.4.2"], Should, "Table 2: MCATitle is present", ST2131),
    nc(&["5.4.2"], Should, "Table 2: MCATitleVersion is present", ST2131),
    nc(&["5.4.2"], ShallNot, "Table 2: MCAChannelID is not present", ST2131),
    na(&["5.4.2"], Shall, "Implementations ignore the other label items", READERS),
    // 6 Composition
    na(&["6.1"], Shall, "A Composition has zero or more ADM Audio Virtual Tracks", ANY_NUMBER),
    na(&["6.3.1"], Shall, "The schema conforms to XML Schema Part 1", SCHEMA_DOC),
    // The named schema rules (catalogue/xsd_named.rs).
    x(&["6.3.1"], Shall, "The XML elements of this standard conform to its schema").checked_by(&[
        "ADMAudioVirtualTrackParameterSetElementMissing",
        "ADMAudioVirtualTrackParameterSetUnexpectedElement",
        "ADMAudioVirtualTrackParameterSetValueInvalid",
        "ADMAudioVirtualTrackParameterSetUnexpectedAttribute",
        "ADMSoundfieldGroupSelectorTypeElementMissing",
        "ADMSoundfieldGroupSelectorTypeUnexpectedElement",
        "ADMSoundfieldGroupSelectorTypeValueInvalid",
        "ADMSoundfieldGroupSelectorTypeUnexpectedAttribute",
    ]),
    na(&["6.3.1"], Shall, "The prose takes precedence over the schema", DEF),
    na(&["6.3.1"], Shall, "The schema root element is as Table 3 gives it", SCHEMA_DOC),
    na(&["6.3.2"], Shall, "An ADM Audio Virtual Track consists of ADMAudioSequence elements", DEF),
    na(&["6.3.2"], Shall, "ADMAudioSequence is of SequenceType", SCHEMA_DOC),
    c(&["6.3.2"], Shall, "Resources are Track File Resources that reference ADM Audio Track Files", &["SequenceResourceNotTrackFile", "TrackFileNotWAVEPCM"]),
    c(&["6.3.2"], Shall, "A Resource's EditRate equals the Edit Rate of the Essence Track of its Track File", &["ResourceEditRateNotTrackFile"]),
    c(&["6.3.3"], Shall, "Audio sampling rate and EditRate stay constant within a Virtual Track", &["EditRateNotHomogeneous", "AudioSampleRateNotHomogeneous"]),
    c(&["6.3.4.1"], Shall, "ExtensionProperties has exactly one ADMAudioVirtualTrackParameterSet per Virtual Track", &["VirtualTrackParameterSetMissing", "VirtualTrackParameterSetDuplicate"]),
    c(&["6.3.4.1"], Shall, "ADMAudioVirtualTrackParameterSet is as Table 5 defines it", &["ADMAudioVirtualTrackParameterSetElementMissing", "ADMAudioVirtualTrackParameterSetUnexpectedElement", "ADMAudioVirtualTrackParameterSetValueInvalid", "ADMAudioVirtualTrackParameterSetUnexpectedAttribute"]),
    sum(&["6.3.4.1"], Shall, "Its element values are as 6.3.4.2 to 6.3.4.6 say", &["6.3.4.2", "6.3.4.3", "6.3.4.4", "6.3.4.5"]),
    na(&["6.3.4.2"], Shall, "Id identifies the parameter set", DEF),
    c(&["6.3.4.2"], ShallNot, "No two parameter sets have the same Id", &["VirtualTrackParameterSetIdDuplicate"]),
    c(&["6.3.4.3"], Shall, "TrackId is that of the Virtual Track described", &["VirtualTrackParameterSetOrphaned"]),
    c(&["6.3.4.4"], Shall, "ADMOperationalMode is the URI of the Operational Mode of the Virtual Track", &["OperationalModeUnknown"]),
    c(&["6.3.4.5"], Shall, "ADMSoundfieldGroupSelector is of ADMSoundfieldGroupSelectorType", &["ADMSoundfieldGroupSelectorTypeElementMissing", "ADMSoundfieldGroupSelectorTypeUnexpectedElement", "ADMSoundfieldGroupSelectorTypeValueInvalid", "ADMSoundfieldGroupSelectorTypeUnexpectedAttribute"]),
    c(&["6.3.4.5"], Shall, "Zero or one selector per Resource of the Virtual Track", &["SoundfieldGroupSelectorDuplicate"]),
    c(&["6.3.4.5"], Shall, "A selector names its Resource with ResourceId", &["SoundfieldGroupSelectorResourceIdOrphaned"]),
    nc(&["6.3.4.5"], Shall, "Each ADMSoundfieldGroupLinkID is the MCALinkID of a label in the Resource's Track File", ST2131),
    c(&["6.3.4.5"], ShallNot, "No label is referenced twice in one selector", &["SoundfieldGroupLinkIdDuplicate"]),
    na(&["6.3.4.5"], Shall, "Without a selector all soundfield groups of the Resource are selected", DEF),
    na(&["6.3.4.5"], Shall, "With a selector only the referenced soundfield groups are selected", DEF),
    c(&["6.3.5.1"], Shall, "ADMSoundfieldGroupSelectorType is as Table 6 defines it", &["ADMSoundfieldGroupSelectorTypeElementMissing", "ADMSoundfieldGroupSelectorTypeUnexpectedElement", "ADMSoundfieldGroupSelectorTypeValueInvalid", "ADMSoundfieldGroupSelectorTypeUnexpectedAttribute"]),
    sum(&["6.3.5.1"], Shall, "Its element values are as 6.3.5.2 and 6.3.5.3 say", &["6.3.5.2", "6.3.5.3"]),
    c(&["6.3.5.2"], Shall, "ResourceId is the Id of the Resource selected from", &["SoundfieldGroupSelectorResourceIdOrphaned"]),
    nc(&["6.3.5.3"], Shall, "Each ADMSoundfieldGroupLinkID is the MCALinkID of a label in that Resource's Track File", ST2131),
    // 7 Operational Modes
    na(&["7.1"], Shall, "An Operational Mode defines a set of constraints", SPECS),
    na(&["7.1"], Shall, "Those constraints apply to a Virtual Track and its Track Files", DEF),
    na(&["7.1"], Shall, "Each Operational Mode is identified by a predefined URI", SPECS),
    part(&["7.1"], Shall, "An ADM Audio Virtual Track conforms to an Operational Mode", "the Operational Mode A constraints of §7.2.2 are not checked (they need the ADM metadata and the ST 2131 SubDescriptors); imferno does not know modes defined elsewhere and reports them as not checked", &["OperationalModeUnknown", "OperationalModeNotRecognized"]),
    nc(&["7.2.2"], Shall, "Mode A: the ADM metadata defines at least one audioProgramme", ADM),
    nc(&["7.2.2"], Shall, "Mode A: the Track File holds all audio samples its ADM entities need", ADM),
    nc(&["7.2.2"], Shall, "Mode A: exactly one label per audioProgramme of the ADM metadata", ADM),
    nc(&["7.2.2"], Shall, "Table 7: MCATitle is the first audioProgrammeLabel of the audioProgramme", ADM),
    nc(&["7.2.2"], Should, "Table 7: without an audioProgrammeLabel, MCATitle is the audioProgrammeName", ADM),
    nc(&["7.2.2"], Shall, "Table 7: ADMAudioProgrammeID_ST2131 is present", ST2131),
    nc(&["7.2.2"], ShallNot, "Table 7: ADMAudioContentID_ST2131 is not present", ST2131),
    nc(&["7.2.2"], ShallNot, "Table 7: ADMAudioObjectID_ST2131 is not present", ST2131),
    na(&["7.2.3"], Shall, "Operational Mode A is identified by its URI", DEF),
];

/// Rules that check what the edition states without a "shall".
pub(crate) static UNCOUNTED: &[Uncounted] = &[];
