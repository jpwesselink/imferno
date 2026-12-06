//! Requirements of SMPTE ST 2067-201 (IAB Level 0 Plug-in), editions
//! 2019, 2021 and 2026 (clause per edition, in that order).

use super::ReqStrength::{Shall, ShallNot, Should};
use super::{c, na, nc, nm, part, Entry, Uncounted};
use super::{DEF, MEANING, READERS};

/// The Immersive Audio Bitstream.
const IAB: &str = "needs the Immersive Audio Bitstream (ST 2098-2) in the essence to be decoded, which imferno does not do";
const PRIMARY_LANGUAGE: &str =
    "which language is primary is the author's choice and is not recorded in the files";
const ANY_NUMBER: &str = "allows any number, including none; nothing to check";
const INTRO: &str = "only introduces the subclauses that follow; counted through them";

/// §5.10.1 under ST 377-4:2012 (2019, 2021): the IAB Soundfield Label as
/// an MCA label sub-descriptor (Annex C), and the ST 377-4 §6.3 item rules
/// that can be checked on it.
const LABEL_FRAMEWORK_2012: &[&str] = &[
    "SubDescriptorMissing",
    "SubDescriptorDuplicate",
    "MCALabelDictionaryIDMissing",
    "MCALabelDictionaryIDInvalid",
    "MCATagSymbolMissing",
    "MCAChannelIDForbidden",
    "ST377-4/MCALinkIDMissing",
    "ST377-4/MCALinkIDNotUnique",
    "ST377-4/MCATagSymbolSyntax",
    "ST377-4/RFC5646SpokenLanguageSyntax",
];
/// §5.10.1 under ST 377-4:2021 (2026): as for 2012, and the items of
/// §6.3.12 to §6.3.21 that go together.
const LABEL_FRAMEWORK_2021: &[&str] = &[
    "SubDescriptorMissing",
    "SubDescriptorDuplicate",
    "MCALabelDictionaryIDMissing",
    "MCALabelDictionaryIDInvalid",
    "MCATagSymbolMissing",
    "MCAChannelIDForbidden",
    "ST377-4/MCALinkIDMissing",
    "ST377-4/MCALinkIDNotUnique",
    "ST377-4/MCATagSymbolSyntax",
    "ST377-4/RFC5646SpokenLanguageSyntax",
    "ST377-4/MCAPartitionNumberKindUnpaired",
    "ST377-4/MCAContentWithoutUseClass",
    "ST377-4/MCAUseClassWithoutContent",
    "ST377-4/SpokenLanguageAttributeWithoutLanguage",
    "ST377-4/AdditionalSpokenLanguagesWithoutLanguage",
    "ST377-4/AdditionalSpokenLanguagesSyntax",
    "ST377-4/AdditionalLanguageAttributesWithoutLanguages",
    "ST377-4/AdditionalLanguageAttributesCount",
];

pub(crate) static ENTRIES: &[Entry] = &[
    // 5 IAB Track File
    c(&["5.2", "5.2", "5.2"], Shall, "ConformsToSpecifications is present and holds the IMF IAB Track File Level 0 label once", &["ConformsToSpecificationsMissing", "ConformsToSpecificationsInvalid"]),
    nc(&["5.3", "5.3", "5.3"], Shall, "The Essence Track references an Essence Container with a single Immersive Audio Bitstream", IAB),
    c(&["5.4", "5.4", "5.4"], Shall, "The Essence Track is a Sound Essence Track", &["EssenceTrackNotSound"]),
    c(&["5.4", "5.4", "5.4"], Shall, "The Edit Rate of the Essence Track equals the Sample Rate of the IAB Essence Descriptor", &["EssenceTrackEditRateNotSampleRate"]),
    nc(&["5.4", "5.4", "5.4"], Shall, "An Edit Unit is one complete frame of the bitstream", IAB),
    c(&["5.5", "5.5", "5.5"], Shall, "The bitstream is one Sound Element with the IAB Essence Element Key", &["EssenceElementInvalid"]),
    nc(&["5.6", "5.6", "5.6.1"], Shall, "BitDepth, FrameRate and SampleRate of the bitstream stay constant in the Essence Container", IAB),
    nc(&["5.6.1", "5.6.1", "5.6.2"], Shall, "The bit depth of the bitstream is 24 bits", IAB),
    nc(&["5.6.1", "5.6.1", "5.6.2"], Shall, "All AudioData elements are AudioDataPCM elements", IAB),
    nc(&["5.6.1", "5.6.1", "5.6.2"], ShallNot, "No AudioDataDLC elements are present", IAB),
    na(&["5.6.2", "5.6.2", ""], Shall, "Bed elements and their fields stay fixed as the subclauses that follow say", INTRO),
    nc(&["5.6.2.1", "5.6.2.1", "5.6.3.2"], Shall, "All IAFrames have the same number of BedDefinition elements", IAB),
    nc(&["5.6.2.1", "5.6.2.1", "5.6.3.2"], Shall, "Each BedDefinition has exactly one BedDefinition with the same MetaID in every other IAFrame", IAB),
    nc(&["5.6.2.1", "5.6.2.1", "5.6.3.2"], Shall, "BedDefinitions with the same MetaID have the same conditional flag, use case, channel count and channel IDs (2026: and audio description)", IAB),
    nc(&["5.6.2.1", "5.6.2.1", "5.6.3.2"], ShallNot, "No child element of an ObjectDefinition or BedDefinition is used", IAB),
    nc(&["5.6.2.2", "5.6.2.2", "5.6.3.3"], ShallNot, "No BedRemap elements are present", IAB),
    nc(&["5.6.2.3", "5.6.2.3", "5.6.3.4"], ShallNot, "No conditional bed or object is used unless its UseCase is Always Use", IAB),
    nc(&["", "", "5.6.3.5"], Shall, "ObjectDefinitions with the same MetaID have the same conditional flag, use case and audio description", IAB),
    c(&["5.7", "5.7", "5.7.1"], Shall, "The Index Edit Rate equals the Edit Rate of the Essence Track", &["IndexEditRateMismatch"]),
    part(&["", "", "5.7.2"], Shall, "Each Index Entry marks the start of an Edit Unit, counting the key and length of the essence element", "edit unit 0 is checked; where the later edit units start needs the frames of the bitstream, which imferno does not decode", &["IndexStreamOffsetWithoutKL"]),
    nc(&["", "", "5.8.2"], Shall, "Max Object Count, when present, is the most Object Definitions in any IAFrame", IAB),
    c(&["5.9", "5.9", "5.9"], Shall, "A single IAB Essence Descriptor is associated with the Essence Track", &["DescriptorNotSingle"]),
    nc(&["5.9", "5.9", "5.9"], Shall, "Sample Rate is the frame rate of the first FrameRate in the bitstream", IAB),
    c(&["5.9", "5.9", "5.9"], Shall, "The Essence Container label is IMF Clip-Wrapped IAB Essence Container", &["ContainerFormatMissing", "EssenceContainerInvalid"]),
    c(&["5.9", "5.9", "5.9"], ShallNot, "Codec is not present", &["CodecForbidden"]),
    c(&["5.9", "5.9", "5.9"], Shall, "Sound Essence Coding is the Immersive Audio Coding label", &["SoundCompressionMissing", "SoundCompressionInvalid"]),
    part(&["5.9", "5.9", "5.9"], Shall, "Audio Sampling Rate is present and is the sampling frequency of the first SampleRate in the bitstream", "presence and a value of 48 or 96 kHz are checked; that it is the bitstream's needs the bitstream to be decoded, which imferno does not do", &["AudioSamplingRateMissing", "AudioSamplingRateInvalid"]),
    na(&["5.9", "5.9", "5.9"], Shall, "Locked/Unlocked is ignored", READERS),
    na(&["5.9", "5.9", "5.9"], Shall, "Audio Ref Level is ignored", READERS),
    c(&["5.9", "5.9", "5.9"], Shall, "Electro-Spatial Formulation, when present, is 15", &["ElectrospatialFormulationInvalid"]),
    c(&["5.9", "", ""], Shall, "ChannelCount is 0", &["ChannelCountNotZero"]),
    na(&["", "5.9", "5.9"], Shall, "ChannelCount is ignored", READERS),
    part(&["5.9", "5.9", "5.9"], Shall, "Quantization Bits is the bit depth of the first BitDepth in the bitstream", "a value of 24 (the bit depth §5.6 requires) is checked; that it is the bitstream's needs the bitstream to be decoded, which imferno does not do", &["QuantizationBitsMissing", "QuantizationBitsInvalid"]),
    na(&["5.9", "5.9", "5.9"], Shall, "Dial Norm is ignored", READERS),
    c(&["5.9", "5.9", "5.9"], Should, "Reference Image Edit Rate is present", &["ReferenceItemMissing"]),
    c(&["5.9", "5.9", "5.9"], Should, "Reference Audio Alignment Level is present", &["ReferenceItemMissing"]),
    c(&["5.10.1", "5.10.1", ""], Shall, "An IAB Track File uses the MCA Label framework of ST 377-4 as Annex C extends it", LABEL_FRAMEWORK_2012),
    part(&["", "", "5.10.1"], Shall, "An IAB Track File uses the MCA Label framework of ST 377-4 as Annex C extends it", "the ST 377-4:2021 item rules run when the edition is pinned or the CPL's IAB descriptor shows ST 2067-201:2026 (IABMaxObjectCount or an IABChannelSubDescriptor); under an assumed :2026 the labels are checked against ST 377-4:2012", LABEL_FRAMEWORK_2021),
    c(&["5.10.2", "5.10.2", "5.10.2"], Shall, "An IAB Track File has exactly one IAB Soundfield Label SubDescriptor", &["SubDescriptorMissing", "SubDescriptorDuplicate"]),
    part(&["", "", "5.10.2"], Should, "An IAB Track File has an IAB Channel SubDescriptor for each channel of each BedDefinition", "whether there are IAB Channel SubDescriptors is reported; which channels the BedDefinitions have needs the bitstream to be decoded, which imferno does not do", &["IabChannelSubDescriptorRecommended"]),
    c(&["5.10.2", "5.10.2", "5.10.2"], ShallNot, "No AudioChannel, SoundfieldGroup or GroupOfSoundfieldGroups label SubDescriptors", &["ForbiddenMCASubDescriptor"]),
    c(&["5.10.3", "5.10.3", "5.10.3"], Shall, "Table of item constraints: MCA Tag Name is present", &["MCATagNameMissing"]),
    nm(&["5.10.3", "5.10.3", "5.10.3"], Shall, "Table of item constraints: the spoken language is the soundfield's primary spoken language", PRIMARY_LANGUAGE),
    nm(&["5.10.3", "5.10.3", "5.10.3"], Shall, "Table of item constraints: the spoken language is absent only when the soundfield has no primary spoken language", PRIMARY_LANGUAGE),
    c(&["5.10.3", "5.10.3", ""], Should, "Table 4.7: MCA Audio Content Kind is present", &["SoundfieldLabelItemMissing"]),
    c(&["5.10.3", "5.10.3", ""], Should, "Table 4.7: MCA Audio Element Kind is present", &["SoundfieldLabelItemMissing"]),
    c(&["5.10.3", "5.10.3", "5.10.3"], Should, "Table of item constraints: MCA Title is present", &["SoundfieldLabelItemMissing"]),
    c(&["5.10.3", "5.10.3", "5.10.3"], Should, "Table of item constraints: MCA Title Version is present", &["SoundfieldLabelItemMissing"]),
    c(&["", "", "5.10.3"], Should, "Table 7: MCA Content is present", &["SoundfieldLabelItemMissing"]),
    c(&["", "", "5.10.3"], Shall, "Table 7: MCA Content, when present, is a value of ST 377-41:2023 §5.4", &["MCAContentInvalid"]),
    c(&["", "", "5.10.3"], Should, "Table 7: MCA Use Class is present", &["SoundfieldLabelItemMissing"]),
    c(&["", "", "5.10.3"], Shall, "Table 7: MCA Use Class, when present, is set as ST 377-41:2023 §5.5 says", &["MCAUseClassInvalid", "MCAUseClassNotForContent"]),
    c(&["5.10.4", "5.10.4", "5.10.4"], Shall, "MCA Label Dictionary ID, MCA Tag Symbol and MCA Tag Name have the IAB values", &["MCALabelDictionaryIDMissing", "MCALabelDictionaryIDInvalid", "MCATagSymbolMissing", "MCATagSymbolInvalid", "MCATagNameInvalid"]),
    // 6 Composition
    na(&["6.1", "6.1", "6.1"], Shall, "A Composition has zero or more IAB Virtual Tracks", ANY_NUMBER),
    c(&["6.2", "6.2", "6.2.1"], Shall, "IABSequence Resources are Track File Resources that reference IAB Track Files", &["IABSequenceNoResources", "IABSequenceSourceEncodingInvalid"]),
    c(&["6.2", "6.2", "6.2.1"], Shall, "The IAB Track File's Edit Rate is an integer multiple of the Main Image Edit Rate", &["EditRateNotIntegerMultiple"]),
    c(&["6.2", "6.2", "6.2.1"], Shall, "A Resource's EditRate equals the Edit Rate of the Essence Track of its Track File", &["ResourceEditRateNotSampleRate"]),
    part(&["6.2.1", "6.2.1", "6.2.2"], Shall, "BitDepth, FrameRate and SampleRate stay constant across the IAB Track Files of a Virtual Track", "compared on the IAB Essence Descriptors of the CPL; the bitstreams themselves need to be decoded, which imferno does not do", &["EssenceNotHomogeneous"]),
    // Annexes
    c(&["B", "B", "B"], Shall, "The Preface holds at most one ConformsToSpecifications item", &["ConformsToSpecificationsRepeated"]),
    nm(&["B", "B", "B"], Shall, "Each UL of ConformsToSpecifications names a specification the file conforms to in its entirety", MEANING),
    c(&["C.2", "C.2", "C.2"], ShallNot, "MCA Channel ID is not present in the IAB Soundfield Label SubDescriptor", &["MCAChannelIDForbidden"]),
    na(&["D.2", "D.2", "D.2"], Shall, "The MXF-GC Immersive Audio label is defined as Table D.1 gives it", DEF),
    na(&["D.3", "D.3", "D.3"], Shall, "The MXF-GC IAB Audio label is defined as Table D.2 gives it", DEF),
    nc(&["", "", "E.1"], Should, "The channel metadata of the bitstream's BedDefinitions is repeated in IAB Channel SubDescriptors", IAB),
];

/// Rules that check what the edition states without a "shall".
pub(crate) static UNCOUNTED: &[Uncounted] = &[];
