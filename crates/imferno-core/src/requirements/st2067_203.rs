//! Requirements of SMPTE ST 2067-203:2023 (Audio with Frame-based S-ADM
//! Metadata Plug-in).

use super::ReqStrength::{Shall, ShallNot, Should};
use super::{c, na, nc, nm, part, sum, x, Entry, Uncounted};
use super::{DEF, READERS, SPECS};

/// The MGA frames.
const MGA: &str =
    "needs the MGA frames in the essence (ST 2127-1) to be read, which imferno does not do";
/// The S-ADM metadata.
const SADM: &str = "needs the S-ADM metadata in the essence (ITU-R BS.2125, BS.2076) to be read, which imferno does not do";
/// Checked on the header metadata only.
const HEADER: &str = "checked on the MGA Audio Metadata SubDescriptors of the header metadata, one per section (ST 2127-1:2022 §8.1); the MGA frames themselves are not read";
const PRIMARY_LANGUAGE: &str =
    "which language is primary is the author's choice and is not recorded in the files";
const ANY_NUMBER: &str = "allows any number, including none; nothing to check";
const SCHEMA_DOC: &str = "concerns the schema document itself";
const ST377_42: &str = "a label with the MGA Soundfield UL is checked; for a channel-based configuration with ST 377-42 values only the 'sg' prefix of the symbol is checked, not whether the values are in the ST 377-42 vocabulary";

pub(crate) static ENTRIES: &[Entry] = &[
    // 4 MGA S-ADM Signal
    nc(&["4.1"], Shall, "The MGA S-ADM Signal is a sequence of MGA Frames", MGA),
    sum(&["4.1"], Shall, "The MGA S-ADM Signal is constrained as Clause 4 says", &["4.2", "4.3"]),
    part(&["4.2"], Shall, "The signal has exactly one MGA Audio Metadata section with S-ADM metadata", HEADER, &["SADMSectionCount"]),
    part(&["4.2"], Shall, "The S-ADM section follows the MGA Audio Essence section", HEADER, &["SADMSectionNotFirst"]),
    part(&["4.2"], Shall, "The S-ADM section uses Identifier Value 0x02", HEADER, &["SADMSectionIdentifier"]),
    nc(&["4.2"], Shall, "The S-ADM section holds only S-ADM frames of type full and header", SADM),
    part(&["4.2"], ShallNot, "No MGA Audio Metadata section uses Identifier Value 0x01", HEADER, &["AudioMetadataPackUsed"]),
    nc(&["4.3"], Shall, "The numbers of metadata sections and of soundfield groups stay constant in the Essence Container", MGA),
    // 5 MGA S-ADM Track File
    sum(&["5.1"], Shall, "An MGA S-ADM Track File is constrained as Clause 5 says", &["5.2", "5.3", "5.4", "5.5", "5.6"]),
    c(&["5.2"], Shall, "The Index Table is present and every Edit Unit is a random access point", &["IndexTableRandomAccess"]),
    nc(&["5.3"], Shall, "The Essence Container holds a single MGA S-ADM Signal", MGA),
    part(&["5.4"], Shall, "The MGA S-ADM Signal is clip-wrapped", "the essence container label is checked; the layout of the essence is not", &["TrackFileNotClipWrapped"]),
    part(&["5.5.1"], Shall, "Table 1: AudioSampleRate is the sampling rate of the essence, 48000 or 96000", "the value 48000 or 96000 is checked; that it is the rate of the samples in the essence needs the MGA frames to be read, which imferno does not do", &["TrackFileAudioSampleRate"]),
    na(&["5.5.1"], Shall, "Table 1: Locked is ignored", READERS),
    na(&["5.5.1"], Shall, "Table 1: AudioReferenceLevel is ignored", READERS),
    c(&["5.5.1"], Shall, "Table 1: Electro-Spatial Formulation, when present, is 15", &["TrackFileElectrospatialFormulation"]),
    nc(&["5.5.1"], Shall, "Table 1: ChannelCount is the number of channels in the MGA Audio Essence section", MGA),
    c(&["5.5.1"], Shall, "Table 1: QuantizationBits is 24", &["TrackFileQuantizationBits"]),
    na(&["5.5.1"], Shall, "Table 1: DialNorm is ignored", READERS),
    c(&["5.5.1"], Shall, "Table 1: SoundCompression is as ST 2127-1 §6.2 says", &["TrackFileSoundCompression"]),
    c(&["5.5.1"], Should, "Table 1: Reference Audio Alignment Level is present", &["TrackFileReferenceItemMissing"]),
    c(&["5.5.1"], Should, "Table 1: Reference Image Edit Rate is present", &["TrackFileReferenceItemMissing"]),
    part(&["5.5.2"], Should, "SADMProfileLevelULBatch is present and names the profile and level of the S-ADM metadata", "presence is checked; which profile and level the S-ADM metadata complies with needs the S-ADM metadata to be read", &["SADMProfileLevelULBatchMissing"]),
    nc(&["5.6.1"], Shall, "One MGA Soundfield Group Label SubDescriptor for each soundfield group of the S-ADM section", SADM),
    c(&["5.6.1"], ShallNot, "No MGA Soundfield Group Label SubDescriptors for groups of supplemental sections", &["SoundfieldGroupLabelForSupplementalSection"]),
    c(&["5.6.1"], ShallNot, "No AudioChannel, SoundfieldGroup or GroupOfSoundfieldGroups label SubDescriptors", &["ForbiddenMCASubDescriptor"]),
    part(&["5.6.2"], Shall, "Table 3: MCALabelDictionaryID is the MGA Soundfield UL, or an ST 377-42 value for channel-based S-ADM", ST377_42, &["SoundfieldGroupLabelValue"]),
    part(&["5.6.2"], Shall, "Table 3: MCATagSymbol is 'MGASf', or an ST 377-42 value for channel-based S-ADM", ST377_42, &["SoundfieldGroupLabelValue"]),
    c(&["5.6.2"], Shall, "Table 3: an ST 377-42 symbol is prefixed with 'sg'", &["SoundfieldGroupLabelValue"]),
    c(&["5.6.2"], Shall, "Table 3: MCATagName is present", &["MCATagNameMissing"]),
    part(&["5.6.2"], Shall, "Table 3: MCATagName is 'MGA Soundfield', or an ST 377-42 value for channel-based S-ADM", ST377_42, &["SoundfieldGroupLabelValue"]),
    nm(&["5.6.2"], Shall, "Table 3: the spoken language is the soundfield's primary spoken language", PRIMARY_LANGUAGE),
    nm(&["5.6.2"], Shall, "Table 3: the spoken language is absent only when the soundfield has no primary spoken language", PRIMARY_LANGUAGE),
    c(&["5.6.2"], Should, "Table 3: MCAContent is present", &["SoundfieldGroupLabelItemMissing"]),
    c(&["5.6.2"], Should, "Table 3: MCAUseClass is present", &["SoundfieldGroupLabelItemMissing"]),
    c(&["5.6.2"], Should, "Table 3: MCATitle is present", &["SoundfieldGroupLabelItemMissing"]),
    c(&["5.6.2"], Should, "Table 3: MCATitleVersion is present", &["SoundfieldGroupLabelItemMissing"]),
    c(&["5.6.2"], ShallNot, "Table 3: MCAChannelID is not present", &["MCAChannelIDPresent"]),
    na(&["5.6.2"], Shall, "Implementations ignore the other label items", READERS),
    // 6 Composition
    na(&["6.1"], Shall, "A Composition has zero or more MGA S-ADM Virtual Tracks", ANY_NUMBER),
    na(&["6.3.1"], Shall, "The schema conforms to XML Schema Part 1", SCHEMA_DOC),
    // The named schema rules (catalogue/xsd_named.rs).
    x(&["6.3.1"], Shall, "The XML elements of this standard conform to its schema").checked_by(&[
        "MGASADMVirtualTrackParameterSetElementMissing",
        "MGASADMVirtualTrackParameterSetUnexpectedElement",
        "MGASADMVirtualTrackParameterSetValueInvalid",
        "MGASADMVirtualTrackParameterSetUnexpectedAttribute",
        "MGASADMSoundfieldGroupSelectorTypeElementMissing",
        "MGASADMSoundfieldGroupSelectorTypeUnexpectedElement",
        "MGASADMSoundfieldGroupSelectorTypeValueInvalid",
        "MGASADMSoundfieldGroupSelectorTypeUnexpectedAttribute",
    ]),
    na(&["6.3.1"], Shall, "The prose takes precedence over the schema", DEF),
    na(&["6.3.1"], Shall, "The schema root element is as Table 4 gives it", SCHEMA_DOC),
    na(&["6.3.2"], Shall, "An MGA S-ADM Virtual Track consists of MGASADMSignalSequence elements", DEF),
    na(&["6.3.2"], Shall, "MGASADMSignalSequence is of SequenceType", SCHEMA_DOC),
    c(&["6.3.2"], Shall, "Resources are Track File Resources that reference MGA S-ADM Track Files", &["SequenceResourceNotTrackFile", "TrackFileNotMGA"]),
    c(&["6.3.2"], Shall, "A Resource's EditRate equals the Edit Rate of the Essence Track of its Track File", &["ResourceEditRateNotTrackFile"]),
    c(&["6.3.2"], Shall, "The Edit Rate is an integer multiple of the Main Image Edit Rate", &["EditRateNotMultipleOfMainImage"]),
    c(&["6.3.3"], Shall, "Audio sampling rate and EditRate stay constant within a Virtual Track", &["EditRateNotHomogeneous", "AudioSampleRateNotHomogeneous"]),
    c(&["6.3.4.1"], Shall, "ExtensionProperties has exactly one MGASADMVirtualTrackParameterSet per Virtual Track", &["VirtualTrackParameterSetMissing", "VirtualTrackParameterSetDuplicate"]),
    c(&["6.3.4.1"], Shall, "MGASADMVirtualTrackParameterSet is as Table 6 defines it", &["MGASADMVirtualTrackParameterSetElementMissing", "MGASADMVirtualTrackParameterSetUnexpectedElement", "MGASADMVirtualTrackParameterSetValueInvalid", "MGASADMVirtualTrackParameterSetUnexpectedAttribute"]),
    sum(&["6.3.4.1"], Shall, "Its element values are as 6.3.4.2 to 6.3.4.6 say", &["6.3.4.2", "6.3.4.3", "6.3.4.4", "6.3.4.5"]),
    na(&["6.3.4.2"], Shall, "Id identifies the parameter set", DEF),
    c(&["6.3.4.2"], ShallNot, "No two parameter sets have the same Id", &["VirtualTrackParameterSetIdDuplicate"]),
    c(&["6.3.4.3"], Shall, "TrackId is that of the Virtual Track described", &["VirtualTrackParameterSetOrphaned"]),
    c(&["6.3.4.4"], Shall, "MGASADMOperationalMode is the URI of the Operational Mode of the Virtual Track", &["OperationalModeUnknown"]),
    c(&["6.3.4.5"], Shall, "MGASADMSoundfieldGroupSelector is of MGASADMSoundfieldGroupSelectorType", &["MGASADMSoundfieldGroupSelectorTypeElementMissing", "MGASADMSoundfieldGroupSelectorTypeUnexpectedElement", "MGASADMSoundfieldGroupSelectorTypeValueInvalid", "MGASADMSoundfieldGroupSelectorTypeUnexpectedAttribute"]),
    c(&["6.3.4.5"], Shall, "Zero or one selector per Resource of the Virtual Track", &["SoundfieldGroupSelectorDuplicate"]),
    c(&["6.3.4.5"], Shall, "A selector names its Resource with ResourceId", &["SoundfieldGroupSelectorResourceIdOrphaned"]),
    c(&["6.3.4.5"], Shall, "Each MGASoundfieldGroupLinkID is the MCALinkID of a label in the Resource's Track File", &["SoundfieldGroupLinkIdNotInTrackFile"]),
    c(&["6.3.4.5"], ShallNot, "No label is referenced twice in one selector", &["SoundfieldGroupLinkIdDuplicate"]),
    na(&["6.3.4.5"], Shall, "Without a selector all soundfield groups of the Resource are selected", DEF),
    na(&["6.3.4.5"], Shall, "With a selector only the referenced soundfield groups are selected", DEF),
    c(&["6.3.5.1"], Shall, "MGASADMSoundfieldGroupSelectorType is as Table 7 defines it", &["MGASADMSoundfieldGroupSelectorTypeElementMissing", "MGASADMSoundfieldGroupSelectorTypeUnexpectedElement", "MGASADMSoundfieldGroupSelectorTypeValueInvalid", "MGASADMSoundfieldGroupSelectorTypeUnexpectedAttribute"]),
    sum(&["6.3.5.1"], Shall, "Its element values are as 6.3.5.2 and 6.3.5.3 say", &["6.3.5.2", "6.3.5.3"]),
    c(&["6.3.5.2"], Shall, "ResourceId is the Id of the Resource selected from", &["SoundfieldGroupSelectorResourceIdOrphaned"]),
    c(&["6.3.5.3"], Shall, "Each MGASoundfieldGroupLinkID is the MCALinkID of a label in that Resource's Track File", &["SoundfieldGroupLinkIdNotInTrackFile"]),
    // 7 Operational Modes
    part(&["7.1"], Shall, "An MGA S-ADM Virtual Track conforms to an Operational Mode", "Operational Mode A is checked as far as §7.2.2 is; imferno does not know modes defined elsewhere and reports them as not checked", &["OperationalModeUnknown", "OperationalModeNotRecognized"]),
    na(&["7.1"], Shall, "Each Operational Mode is identified by a predefined URI", SPECS),
    nc(&["7.2.2"], Shall, "Mode A: the S-ADM metadata defines at least one audioProgramme", SADM),
    nc(&["7.2.2"], Shall, "Mode A: the Track File holds all audio samples its ADM entities need", SADM),
    nc(&["7.2.2"], Shall, "Mode A: exactly one label per audioProgramme of the S-ADM metadata", SADM),
    nc(&["7.2.2"], Shall, "Table 8: MCATitle is the first audioProgrammeLabel of the audioProgramme", SADM),
    nc(&["7.2.2"], Should, "Table 8: without an audioProgrammeLabel, MCATitle is the audioProgrammeName", SADM),
    c(&["7.2.2"], Shall, "Table 8: ADMAudioProgrammeID is present", &["OperationalModeALabelItems"]),
    c(&["7.2.2"], ShallNot, "Table 8: ADMAudioContentID is not present", &["OperationalModeALabelItems"]),
    c(&["7.2.2"], ShallNot, "Table 8: ADMAudioObjectID is not present", &["OperationalModeALabelItems"]),
    na(&["7.2.3"], Shall, "Operational Mode A is identified by its URI", DEF),
];

/// Rules that check what the edition states without a "shall".
pub(crate) static UNCOUNTED: &[Uncounted] = &[
    Uncounted {
        rule: "ContainerConstraintsSubDescriptorMissing",
        why: "§5.1 makes the Track File one according to ST 2127-10 without a shall; the rule checks the ST 379-2 requirement that follows from it",
    },
    Uncounted {
        rule: "SADMSubDescriptorMismatch",
        why: "§5.1 makes the Track File one according to ST 2127-10 without a shall; the rule checks the ST 2127-10 requirement that follows from it",
    },
];
