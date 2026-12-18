//! Requirements of SMPTE ST 2067-2 (Core Constraints), editions 2013,
//! 2016 and 2020 (clause per edition, in that order).

use super::ReqStrength::{Shall, ShallNot, Should, ShouldNot};
use super::{c, inc, na, nc, nm, nm_part, part, sum, x, Entry, Uncounted};
use super::{DEF, MEANING, PROCESS, READERS, SPECS};
use crate::diagnostics::rule::Spec;

const PRIMARY_LANGUAGE: &str =
    "which language is primary is the author's choice and is not recorded in the files";
/// TTML 1.0 validity of a SMPTE-TT document, as far as it is checked.
const SMPTE_TT_TTML: &str = "the encoding and that the document is well-formed XML are checked, and the following clauses are listed one by one; that the document is a valid TTML 1.0 Document Instance is checked against tables built from the TTML 1.0 text (ST 2052-1:2010 TTML rules): Namespaces in XML, the document element, the content model of each element after the pruning of TTML 1.0 §4, attributes an element does not define (a warning), required attributes, the value syntax of each attribute the element defines, xml:id syntax and uniqueness, and the style, region and agent references; not checked: xml:lang and URI values, and the constraints TTML 1.0 states only in its prose on processing; the requirements of ST 2052-1:2010 itself are its own list";
const HTTP_URI: &str = "concerns the delivery channel, not the files";
const CERT_PROFILE: &str = "what the certificates in KeyInfo show is checked: their fields, extensions, names and keys, each against its issuer's certificate (ST 430-2 §5, §6.2), and that serial numbers and subject names are unique among the certificates of the package's signatures; no validator can check the rest from the delivered files: uniqueness can't be checked beyond this package, and the validation context of ST 430-2 §6.1 (trusted roots, revoked certificates and keys, the time of validation) is not in them";
const ANY_NUMBER: &str = "allows any number, including none; nothing to check";

pub(crate) static ENTRIES: &[Entry] = &[
    // 4 Overall
    // The named schema rules of the Core Constraints schema
    // (catalogue/xsd_named.rs); CDPSequence is not in the 2013 schema.
    x(&["4.1", "", ""], Shall, "XML elements of this standard conform to its schema").checked_by(&[
        "StereoImageTrackFileResourceTypeElementMissing",
        "StereoImageTrackFileResourceTypeUnexpectedElement",
        "StereoImageTrackFileResourceTypeValueInvalid",
        "StereoImageTrackFileResourceTypeUnexpectedAttribute",
        "TimedTextResourceIDValueInvalid",
        "ApplicationIdentificationValueInvalid",
    ]),
    x(&["", "4.1", "4.1"], Shall, "XML elements of this standard conform to its schema").checked_by(&[
        "StereoImageTrackFileResourceTypeElementMissing",
        "StereoImageTrackFileResourceTypeUnexpectedElement",
        "StereoImageTrackFileResourceTypeValueInvalid",
        "StereoImageTrackFileResourceTypeUnexpectedAttribute",
        "TimedTextResourceIDValueInvalid",
        "ApplicationIdentificationValueInvalid",
        "CDPSequenceElementMissing",
        "CDPSequenceUnexpectedElement",
        "CDPSequenceValueInvalid",
        "CDPSequenceUnexpectedAttribute",
    ]),
    na(&["4.1", "4.1", "4.1"], Shall, "The prose takes precedence over the schema", DEF),
    na(&["4.1", "4.1", "4.1"], Shall, "The schema root element is as Table 1 gives it", "concerns the schema document itself"),
    nm_part(&["4.2", "4.2", "4.2"], Shall, "UUIDs are generated as RFC 4122 specifies", "the variant and version fields of the Ids are checked (Asset Map, Packing List and CPL Ids, asset Ids, a Packing List's GroupId in 2016 and 2020, EssenceDescriptor Ids, Segment, Sequence, Track and Resource Ids, TrackFileIds, KeyIds, the TimedTextResourceID of a timed text document and the descriptor's ResourceID it equals, the MCALinkIDs of the audio labels), and the name-based Ids of timed text images and fonts against their names (5.4.5, 5.4.6); how a time-based or random UUID was made (its clock, node or random source) leaves nothing in the files that software can check", &["UuidNotRfc4122"]),
    c(&["4.2", "4.2", "4.2"], Shall, "UUIDs that identify assets or keys are random (version 4)", &["UuidNotVersion4"]),
    c(&["4.3", "4.3", "4.3"], Shall, "XML documents are encoded in UTF-8", &["XmlDocumentNotUtf8", "TimedTextUCSEncodingNotUTF8", "ST429-9/AssetMapNotUtf8"]),
    // 5.1 Track Files
    inc(&["5.1.1", "5.1.1", "5.1.1"], Shall, "Track Files conform to ST 2067-5", Spec::St2067_5, &["2013", "2013", "2020"], &[]).checked_by(&["OperationalPatternNotOP1A"]),
    part(&["5.1.2", "5.1.2", "5.1.2"], Shall, "Track Files use the shim parameter values of Table 2", "partition spacing and index strategy are checked under 5.1.3 and 5.1.4, the audio and data values under 5.3 to 5.6; sys_item_tc only in part: a system item timecode without a timecode track in the file package is reported (ST 2067-5 §5.2.3), but the values are not compared with the track (see that requirement)", &["BodyPartitionSpacing", "IndexPartitionNotFollowing", "ST2067-5/SystemItemTimecodeNotInFilePackage"]),
    na(&["5.1.2", "5.1.2", "5.1.2"], Shall, "Applications define the shim parameters of Table 3", SPECS),
    c(&["5.1.3", "5.1.3", "5.1.3"], Shall, "Body partitions of a frame-wrapped Track File occur every 60 ± 6 s", &["BodyPartitionSpacing"]),
    c(&["5.1.4", "5.1.4", "5.1.4"], Shall, "At each partition point the index partition follows the essence partition it indexes", &["IndexPartitionNotFollowing"]),
    c(&["5.1.5", "5.1.5", "5.1.5"], Shall, "The Package UID is a basic UMID with a UUID material number", &["PackageUidForm"]),
    c(&["5.1.5", "5.1.5", "5.1.5"], Shall, "Byte 11 of the Package UID is 0Fh", &["PackageUidForm"]),
    c(&["5.1.5", "5.1.5", "5.1.5"], Shall, "Byte 12 of the Package UID is 20h", &["PackageUidForm"]),
    c(&["5.1.5", "5.1.5", "5.1.5"], Shall, "The instance number of the Package UID is zero", &["PackageUidForm"]),
    c(&["5.1.6", "5.1.6", "5.1.6"], Shall, "The media type of a Track File is application/mxf", &["TrackFileMediaType"]),
    c(&["", "5.1.7", "5.1.7"], Shall, "The Origin of every track of the top-level File Package is zero", &["TopLevelFilePackageOriginNotZero"]),
    c(&["", "5.1.8", "5.1.8"], ShallNot, "The top-level File Package references no Filler component", &["TopLevelFilePackageFiller"]),
    // 5.2 Image Track Files
    sum(&["5.2.1", "5.2.1", "5.2.1"], Shall, "An Image Track File conforms to 5.1 and 5.2", &["5.1", "5.2"]),
    c(&["", "5.2.4", "5.2.4"], Shall, "With ST 429-6 frame integrity: Cipher Algorithm ID is 'no cipher'", &["FrameIntegrityCipherAlgorithm"]),
    c(&["", "5.2.4", "5.2.4"], Shall, "With ST 429-6 frame integrity: MIC Algorithm ID is HMAC-SHA1", &["FrameIntegrityMicAlgorithm"]),
    c(&["", "5.2.4", "5.2.4"], Shall, "With ST 429-6 frame integrity: the MIC item is present", &["FrameIntegrityMicMissing"]),
    c(&["", "5.2.4", "5.2.4"], Shall, "With ST 429-6 frame integrity: Plaintext Offset equals Source Length", &["FrameIntegrityPlaintextOffset"]),
    c(&["", "5.2.4", "5.2.4"], Shall, "With ST 429-6 frame integrity: the Cryptographic Key ID is the fixed value", &["FrameIntegrityKeyId"]),
    c(&["", "5.2.4", "5.2.4"], Shall, "With ST 429-6 frame integrity: the Cipher Key is the fixed value", &["FrameIntegrityCipherKey"]),
    // 5.3 Audio Track Files
    sum(&["5.3.1", "5.3.1", "5.3.1"], Shall, "An Audio Track File conforms to 5.1 and 5.3", &["5.1", "5.3"]),
    nm_part(&["5.3.2.1", "5.3.2.1", "5.3.2.1"], Shall, "Audio essence is a regularly sampled waveform", "what the files can show is checked: the descriptor declares uncompressed PCM (5.3.3) with at least one channel, and the clip holds whole sample frames; any sequence of PCM sample values is a regularly sampled waveform, and whether the values are audio is not something software can tell", &["ChannelCountZero", "SoundEssenceCodingNotPcm", "WaveClipNotWholeSamples"]),
    c(&["5.3.2.2", "5.3.2.2", "5.3.2.2"], Shall, "The audio sampling rate is 48 000 Hz or 96 000 Hz", &["AudioSampleRateUnsupported", "AudioSampleRate"]),
    c(&["5.3.2.3", "5.3.2.3", "5.3.2.3"], Shall, "Audio samples are 24-bit signed integers", &["QuantizationBitsNot24"]),
    na(&["5.3.2.3", "5.3.2.3", "5.3.2.3"], Shall, "Audio of lower bit depth is padded in the least significant bits", PROCESS),
    nm_part(&["5.3.3", "5.3.3", "5.3.3"], Shall, "Audio is clip-wrapped as a Wave clip-wrapped element and packed as AES31-2", "the clip wrapping (the container label, and the key of every sound element: a Wave Clip-Wrapped Element, ST 382 §6.5.2), the 8-byte length of the clip-wrapped element (ST 382 §6.5.5), the coding the descriptor declares (ST 382 §7.2.1) and that the clip holds whole sample frames of Block Align bytes are checked; the order of the bytes within a sample and of the channels within a frame (ST 382 §6: little-endian, interleaved in channel order; 24-bit samples have no unused bits) cannot be told from the bytes: any byte sequence of that length decodes as valid samples", &["AudioNotClipWrapped", "AudioElementNotClipWrapped", "WaveClipLengthNotEightBytes", "SoundEssenceCodingNotPcm", "WaveClipNotWholeSamples"]),
    c(&["5.3.4.1", "5.3.4.1", "5.3.4.1"], Shall, "The top-level File Package references a Wave Audio Essence Descriptor", &["SoundDescriptorNotWAVEPCM", "ChannelCount", "WaveBlockAlign", "WaveAverageBytesPerSecond"]),
    c(&["", "", "5.3.4.1"], Shall, "Table 4: the descriptor's Sample Rate equals its audio sampling rate", &["SampleRateNotAudioSampleRate"]),
    na(&["5.3.4.1", "5.3.4.1", "5.3.4.1"], Shall, "Table 4 items marked 'shall be ignored' are ignored by readers", READERS),
    c(&["5.3.4.2", "5.3.4.2", "5.3.4.2"], Shall, "Channel Assignment is present and is the Table 5 label", &["ChannelAssignmentMissing", "ChannelAssignmentNotMCA"]),
    c(&["5.3.5", "5.3.5", "5.3.5"], Should, "Table 6: Reference Audio Alignment Level is present", &["ReferenceAudioAlignmentLevelMissing"]),
    c(&["5.3.5", "", ""], Shall, "Table 6: Reference Image Edit Rate is present and equals the Composition Edit Rate", &["ReferenceImageEditRateMissing", "ReferenceImageEditRateMismatch"]),
    c(&["", "5.3.5", "5.3.5"], Should, "Table 6: Reference Image Edit Rate is present", &["ReferenceImageEditRateMissing"]),
    // 2013 and 2016 cite "ST 377-4:2011", an edition that was never
    // published; per citation-map decision C17 it is read as the 2012
    // edition, the oldest published one, and its list applies.
    inc(&["5.3.6.1", "5.3.6.1", ""], Shall, "An Audio Track File conforms to ST 377-4 (the cited \"2011\" edition read as 2012)", Spec::St377_4, &["2012", "2012", ""], &[]).checked_by(&["MCATagSymbol"]),
    inc(&["", "", "5.3.6.1"], Shall, "An Audio Track File conforms to ST 377-4", Spec::St377_4, &["", "", "2012"], &[]).checked_by(&["MCATagSymbol"]),
    c(&["5.3.6.2", "5.3.6.2", "5.3.6.2"], Shall, "Each audio channel has exactly one channel label, and each label one channel", &["MCASubDescriptors", "ChannelLabelCountMismatch", "MCAChannelIDConflict"]),
    c(&["5.3.6.3", "5.3.6.3", "5.3.6.3"], Shall, "Exactly one soundfield group label, which every channel label references", &["SoundfieldGroup", "SoundFieldGroupLabelCount"]),
    c(&["5.3.6.4", "5.3.6.4", "5.3.6.4"], Shall, "At most one group-of-soundfield-groups label", &["GroupOfSoundfieldGroupsLabelCount"]),
    // Table 7
    c(&["5.3.6.5", "5.3.6.5", "5.3.6.5"], Shall, "Table 7: channel labels carry a SoundfieldGroupLinkID", &["SoundfieldGroupLinkIDMissing"]),
    na(&["5.3.6.5", "", ""], Shall, "Table 7: an absent MCA Channel ID is read as 1", DEF),
    c(&["", "5.3.6.5", "5.3.6.5"], Shall, "Table 7: channel labels carry an MCA Channel ID unless the channel ID is 1", &["MCAChannelIDMissing"]),
    c(&["5.3.6.5", "5.3.6.5", "5.3.6.5"], Shall, "Table 7: every label carries an MCA Tag Name", &["MCATagNameMissing"]),
    nm(&["5.3.6.5", "5.3.6.5", "5.3.6.5"], Shall, "Table 7: the soundfield group's spoken language is its primary spoken language", PRIMARY_LANGUAGE),
    nm_part(&["5.3.6.5", "5.3.6.5", "5.3.6.5"], Shall, "Table 7: the spoken language is absent only when the group has no primary spoken language", "which language is primary is the author's choice and is not recorded in the files; a missing tag is reported as a warning", &["RFC5646SpokenLanguageMissing"]),
    c(&["5.3.6.5", "5.3.6.5", "5.3.6.5"], Shall, "Table 7: soundfield group and group-of-groups labels carry MCA Audio Content Kind", &["SoundfieldGroupMissingMCAAudioContentKind", "GroupOfSoundfieldGroupsMissingMCAAudioContentKind"]),
    c(&["5.3.6.5", "5.3.6.5", "5.3.6.5"], Shall, "Table 7: soundfield group and group-of-groups labels carry MCA Audio Element Kind", &["SoundfieldGroupMissingMCAAudioElementKind", "GroupOfSoundfieldGroupsMissingMCAAudioElementKind"]),
    c(&["5.3.6.5", "5.3.6.5", "5.3.6.5"], Shall, "Table 7: soundfield group and group-of-groups labels carry MCA Title", &["SoundfieldGroupMissingMCATitle", "GroupOfSoundfieldGroupsMissingMCATitle"]),
    c(&["5.3.6.5", "5.3.6.5", "5.3.6.5"], Shall, "Table 7: soundfield group and group-of-groups labels carry MCA Title Version", &["SoundfieldGroupMissingMCATitleVersion", "GroupOfSoundfieldGroupsMissingMCATitleVersion"]),
    na(&["5.3.6.5", "5.3.6.5", "5.3.6.5"], Shall, "Table 7 items marked 'shall be ignored' are ignored by readers", READERS),
    nm(&["5.3.6.6", "5.3.6.6", "5.3.6.6"], Should, "Audio Track Files use the ST 2067-8 channels and groups where possible", "whether an ST 2067-8 label was possible depends on what the audio was made to be, which the files do not record"),
    c(&["5.3.6.6", "5.3.6.6", "5.3.6.6"], Shall, "Label Dictionary ID, Tag Symbol and Tag Name follow Table 8", &["MCALabelNotPerTable8"]),
    c(&["5.3.6.6", "5.3.6.6", "5.3.6.6"], Shall, "Only labels of channels of a soundfield group reference that group", &["SoundfieldChannelCount", "SoundfieldGroupChannelNotMember"]),
    // 5.4 Timed Text (2013, 2016: Data Essence) Track Files
    sum(&["5.4.1", "5.4.1", "5.4.1"], Shall, "A timed text Track File conforms to 5.1 and 5.4", &["5.1", "5.4"]),
    c(&["", "", "5.4.1"], ShallNot, "A Timed Text Track File carries no DataEssenceCoding item", &["TimedTextDataEssenceCodingPresent"]),
    inc(&["5.4.2", "5.4.2", ""], Shall, "Timed text Track Files conform to ST 429-5", Spec::St429_5, &["2009", "2009", ""], &[]).checked_by(&["TimedTextMappingKindNot0x13", "TimedTextSampleRate", "TimedTextNotSingleElement", "TimedTextIndexNotSingleEntry"]),
    // ST 429-5:2017 §11 concerns digital cinema Track Files only.
    inc(&["", "", "5.4.2"], Shall, "Timed text Track Files conform to ST 429-5", Spec::St429_5, &["", "", "2017"], &["11"]).checked_by(&["TimedTextMappingKindNot0x13", "TimedTextSampleRate", "TimedTextNotSingleElement", "TimedTextIndexNotSingleEntry"]),
    inc(&["5.4.2", "", ""], Shall, "The resource is one SMPTE-TT document (ST 2052-1:2010), so a valid TTML 1.0 Document Instance, UTF-8 encoded, meeting the following clauses", Spec::St2052_1, &["2010", "", ""], &[]).checked_by(&["TimedTextUCSEncodingNotUTF8", "XmlDocumentNotUtf8", "TimedTextDocumentNotWellFormed", "ST2052-1/TtmlNamespaceError", "ST2052-1/TtmlAttributeNotAllowed", "ST2052-1/TtmlContentModelViolation", "ST2052-1/TtmlAttributeMissing", "ST2052-1/TtmlAttributeValueInvalid", "ST2052-1/TtmlIdInvalid", "ST2052-1/TtmlReferenceInvalid"]).partly(SMPTE_TT_TTML),
    inc(&["", "5.4.2", "5.4.2"], Shall, "The resource is one document of the IMSC Text or Image profile (IMSC 1.0 in 2016, 1.1 in 2020)", Spec::Imsc1, &["", "1.0", "1.1"], &[]).checked_by(&["TimedTextImscProhibitedParameter", "TimedTextImscParameterMissing", "TimedTextImscImageProfileText"]),
    // 2016 accepts only the IMSC 1.0 designators, so the profile named is
    // an IMSC 1.0 profile and conformance to it is the IMSC 1.0 list.
    inc(&["", "5.4.2", ""], Shall, "The descriptor's namespace item is the designator of a profile the document conforms to", Spec::Imsc1, &["", "1.0", ""], &[]).checked_by(&["TimedTextNamespaceNotIMSC", "TimedTextImscImageProfileText"]),
    // 2020 also allows the designator of a profile other than IMSC 1.1's
    // (its Note), so conformance to the named profile is not the IMSC 1.1
    // list in every case.
    part(&["", "", "5.4.2"], Shall, "The descriptor's namespace item is the designator of a profile the document conforms to", "an empty value is reported, and under an IMSC Image Profile designator (1.0 or 1.1) a document that holds text; with an IMSC 1.1 designator, conformance of the document to that profile is what the row before (derived from the IMSC 1.1 list) checks; not checked: conformance to the IMSC 1.0 profile an IMSC 1.0 designator names (the IMSC rules check the document against IMSC 1.1, whose profiles are strict supersets of the IMSC 1.0 ones), and conformance to any other profile a designator names, which imferno does not know", &["TimedTextNamespaceNotIMSC", "TimedTextImscImageProfileText"]),
    c(&["5.4.3", "", ""], Shall, "The document head holds one TimedTextResourceID element", &["TimedTextResourceIdMissing"]),
    c(&["5.4.3", "5.4.3", "5.4.3"], Shall, "The document's resource ID equals the descriptor's Resource ID", &["TimedTextResourceIdMismatch"]),
    nm_part(&["5.4.3", "5.4.3", "5.4.3"], Shall, "With one primary language, xml:lang of the root names it", "checked when the Language Tag List has one tag; with several, which language is primary is the author's choice and is not recorded in the files", &["TimedTextRootLanguage"]),
    nm(&["5.4.3", "5.4.3", "5.4.3"], Shall, "With several languages, xml:lang of the root is empty and each part names its own", "whether a document has one primary language or several is the author's choice and is not recorded in the files"),
    nm_part(&["5.4.4", "5.4.4", "5.4.4"], Shall, "The RFC 5646 Language Tag List names the languages of the essence", "what the document records is compared with the list: empty tags, a language the content declares with xml:lang that the list does not name (the root, body, div and p; a span is reported as a warning, as whether a phrase makes its language one of the essence is contested), and a listed language that no text or image of the body is in, an image (an element with smpte:backgroundImage) taking its effective xml:lang (a warning, as whether a list may name more languages than the content uses is contested); und, zxx, mul and mis name no particular language, and xml:lang in the head describes the document rather than being its text; left is what the files cannot show: whether the text or image content really is in the language it declares", &["TimedTextEmptyLanguageTag", "TimedTextLanguageNotListed", "TimedTextSpanLanguageNotListed", "TimedTextListedLanguageUnused"]),
    na(&["5.4.4", "5.4.4", "5.4.4"], Shall, "An absent Language Tag List means no language", DEF),
    c(&["5.4.5", "5.4.5", "5.4.5"], Shall, "Each referenced image is carried as an Ancillary Resource of the same Track File", &["TimedTextImageResourceMissing"]),
    c(&["5.4.5", "5.4.5", ""], ShallNot, "No two images of one Track File have the same URI", &["TimedTextImageUriDuplicate"]),
    part(&["5.4.5", "5.4.5", ""], Shall, "Images are PNG as ST 2052-1 specifies", "the file is read whole up to 64 MiB (of a larger file only the first 64 MiB are checked: image data that does not end within them is not inflated, and the bytes after them are not read) and checked against ISO/IEC 15948: the signature, each chunk's length, type and CRC, IHDR first with valid fields, the chunk order and counts of Table 5.3, PLTE where the colour type asks for it or forbids it, no tRNS for colour types 4 and 6, IDAT present and consecutive, IEND last with nothing after it, and the image data inflated to exactly the size IHDR gives (Adam7 passes included) with a valid filter type on each scanline (image data that inflates to more than 1 GiB is not checked to its end), the field values of the ancillary chunks where PNG states them as a requirement or a limit (tRNS and bKGD sample values within the bit depth by §15.2.1; at most 16 MiB of iCCP, zTXt and iTXt data inflated per image), and, for an indexed-colour image with fewer palette entries than its bit depth can index or with a hIST chunk, each pixel's palette index after unfiltering (scanlines over 16 MiB are not unfiltered); not checked: the colour space of an embedded ICC profile, and the pixels themselves", &["TimedTextImageNotPng"]),
    part(&["", "", "5.4.5"], Shall, "Images are in the sRGB color space", "a PNG image resource whose cHRM or gAMA chunk declares another color space is reported, unless an sRGB or iCCP chunk precedes the image data; not checked: the ICC profile of an iCCP chunk (colour management uses it, and it is not read); the color space of an image that declares none is not recorded in the file", &["TimedTextImageNotSrgb"]),
    c(&["5.4.5", "5.4.5", "5.4.5"], Shall, "The MIME type of an image resource is image/png", &["TimedTextResourceMIMETypeUnsupported", "TimedTextImageResourceMissing"]),
    c(&["5.4.5", "5.4.5", "5.4.5"], Shall, "An image resource's AncillaryResourceID is a Type 5 UUID of its URI", &["TimedTextImageResourceMissing"]),
    c(&["5.4.6", "5.4.6", "5.4.6"], Shall, "Each referenced non-generic font family is carried as an Ancillary Resource", &["TimedTextFontResourceMissing"]),
    nc(&["5.4.6", "5.4.6", ""], Shall, "Font resources conform to ISO/IEC 14496-18", "would take ISO/IEC 14496-18, which is not available to imferno; it also covers compressed font data, so the OpenType header check of 2020 cannot stand in for it"),
    part(&["", "", "5.4.6"], Shall, "Font resources are OpenType files (ISO/IEC 14496-22)", "the sfnt version (or collection tag) at the start of each font Ancillary Resource is checked; the tables of the font are not read", &["TimedTextFontNotOpenType"]),
    c(&["5.4.6", "5.4.6", ""], Shall, "The MIME type of a font resource is application/x-font-opentype", &["TimedTextResourceMIMETypeUnsupported", "TimedTextFontResourceMissing"]),
    c(&["", "", "5.4.6"], Shall, "The MIME type of a font resource is font/otf or application/x-font-opentype", &["TimedTextResourceMIMETypeUnsupported", "TimedTextFontResourceMissing"]),
    c(&["", "", "5.4.6"], ShouldNot, "application/x-font-opentype is not used unless needed for older readers", &["FontMediaTypeLegacy"]),
    c(&["5.4.6", "5.4.6", "5.4.6"], Shall, "A font resource's AncillaryResourceID is a Type 5 UUID of the font family name", &["TimedTextFontResourceMissing"]),
    na(&["", "", "5.4.7"], Shall, "The root container region maps to the Display Rectangle of the Main Image", PROCESS),
    // 5.5, 5.6
    sum(&["5.5", "", ""], Shall, "An Ancillary Data Track File conforms to 5.1 and 5.5", &["5.1", "5.5"]),
    sum(&["", "5.5", "5.5"], Shall, "An Ancillary Data Track File conforms to 5.1", &["5.1"]),
    inc(&["5.5", "5.5", "5.5"], Shall, "An Ancillary Data Track File conforms to ST 436-1", Spec::St436_1, &["2013", "2013", "2013"], &[]).checked_by(&["AncillaryDataContainerLabel", "AncillaryElementMalformed"]),
    c(&["", "5.6", "5.6"], Shall, "A CDP Track File carries only CEA-708 caption data packets", &["CDPTrackFileNonCdpPacket"]),
    // 6 Composition
    c(&["6.1", "6.1", "6.1"], Shall, "ExtensionProperties holds exactly one ApplicationIdentification", &["ApplicationIdentificationMissing", "ApplicationIdentificationDuplicate"]),
    nc(&["6.1", "6.1", ""], Shall, "Each ApplicationIdentification value names an Application the Composition conforms to", "it says the Composition conforms to each Application it names, which is what that Application's own specification requires; for the Applications imferno implements that is checked under their own requirement lists, for any other the Application's specification is not known to imferno (reported as IMFERNO/ApplicationProfileNotValidated), so the requirement as a whole is not checked"),
    na(&["6.1", "6.1", "6.1"], Shall, "Each Application defines a unique Application identifier", SPECS),
    c(&["6.2.1", "6.2.1", "6.2.1"], Shall, "Audio quantization and sampling rate are the same throughout the Composition", &["AudioEssenceNotHomogeneous"]),
    c(&["6.3.1", "6.3.1", "6.3.1"], Shall, "A Composition has exactly one Main Image Virtual Track", &["MainImageVirtualTrackCount"]),
    c(&["6.3.1", "6.3.1", "6.3.1"], Shall, "The Main Image Virtual Track consists of MainImageSequence elements", &["ST2067-3/VirtualTrackSequenceKind"]),
    nm_part(&["6.3.1", "6.3.1", "6.3.1"], Shall, "Stereoscopic images use StereoImageTrackFileResourceType Resources", "reported: a Track File whose picture descriptor has a StereoscopicPictureSubDescriptor (both eyes in one file) played by a plain Resource; a MainImageSequence that mixes stereoscopic and plain Resources (ST 2067-3 §6.10); and, as a warning, a segment that plays only plain Resources in a Composition whose image is stereoscopic in another segment, the detail naming a plain Resource on a Track File that is an eye elsewhere (whether 'the underlying image essence' is the Composition's or each Resource's is contested); any other Track File records nowhere whether its pictures are one view of a stereoscopic pair, and software cannot tell that from the pictures", &["StereoscopicTrackFileInMonoscopicResource", "ST2067-3/ResourceTypeMixed", "MonoscopicResourceInStereoscopicComposition"]),
    c(&["6.3.1", "6.3.1", "6.3.1"], Shall, "Monoscopic MainImageSequence Resources reference Image Track Files of 5.2", &["MainImageResourceNotImageTrackFile"]).of(&["5.1", "5.2"]),
    c(&["6.3.1", "6.3.1", "6.3.1"], Shall, "Main Image Resource Edit Rate equals the image essence rate (the descriptor Sample Rate in 2020)", &["MainImageEditRateMismatch"]),
    c(&["6.3.2", "6.3.2", ""], Shall, "A Composition has at least one Audio Virtual Track", &["AudioVirtualTrackMissing"]),
    na(&["", "", "6.3.2"], Shall, "A Composition has zero or more Audio Virtual Tracks", ANY_NUMBER),
    c(&["6.3.2", "6.3.2", "6.3.2"], Shall, "An Audio Virtual Track consists of MainAudioSequence elements", &["ST2067-3/VirtualTrackSequenceKind"]),
    c(&["6.3.2", "6.3.2", "6.3.2"], Shall, "All Audio Track Files of a Virtual Track have the same label sets", &["AudioVirtualTrackLabelsDiffer"]),
    c(&["6.3.2", "6.3.2", "6.3.2"], Shall, "MainAudioSequence Resources reference Audio Track Files of 5.3", &["AudioResourceNotAudioTrackFile"]).of(&["5.1", "5.3"]),
    c(&["6.3.2", "6.3.2", "6.3.2"], Shall, "Audio Resource Edit Rate equals the audio sampling rate", &["AudioEditRateMismatch"]),
    na(&["6.3.3", "6.3.3", "6.3.3"], Shall, "A Composition has zero or more timed text Virtual Tracks", ANY_NUMBER),
    c(&["6.3.3", "6.3.3", "6.3.3"], Shall, "A timed text Virtual Track consists of one kind of Table 14 sequence", &["ST2067-3/VirtualTrackSequenceKind"]),
    nm(&["6.3.3", "6.3.3", ""], Should, "Each Table 14 sequence carries the kind of data essence of Table 15", "the kind of data essence (subtitles, captions, commentary) is what the text is for, which no software can tell from the files"),
    c(&["6.3.3", "6.3.3", "6.3.3"], Shall, "Timed text Resources are of TrackFileResourceType", &["TimedTextResourceNotTrackFile"]),
    c(&["6.3.3", "6.3.3", "6.3.3"], Shall, "Timed text Resources reference Track Files of 5.4", &["TimedTextResourceNotTimedTextTrackFile"]).of(&["5.1", "5.4"]),
    na(&["6.3.3", "6.3.3", "6.3.3"], Shall, "A timed text Resource's native start point is time 0 of the document", "defines the native start point of a timed text Resource (ST 2067-3 §6.11.5 leaves it to the defining specification); it is written in no file, so there is nothing to check"),
    part(&["6.3.3", "", ""], Shall, "A timed text Resource's native duration covers every active element", "the IntrinsicDuration is checked against the active intervals of the document under the timing model of TTML 1.0 (2010), the edition ST 2067-2:2013 cites (par and seq time containers, implicit and indefinite ends; an element that never ends is reported as such), in the media, clock and smpte time bases (smpte in continuous marker mode, the default of TTML 1.0). Not evaluated: a document of the smpte time base in discontinuous marker mode (its times are markers that the Related Media Object emits when it meets a time code, which the Track File does not carry), a dur of zero or a set element with neither end nor dur (TTML 1.0 leaves both to SMIL 2.1, which imferno does not read), a time expression or timing parameter imferno cannot read, a document over the size or depth limits (100 000 nodes including anonymous spans, 64 levels of elements), a document that is not UTF-8 or not TTML (all named in IMFERNO:Mxf/TimedTextTimingNotChecked), an encrypted document (IMFERNO:Package/EncryptedEssenceNotChecked), and a Resource whose Track File is not in the package (as in a supplemental package)", &["TimedTextResourceDurationShort", "TimedTextActiveWithoutEnd", "TimedTextNonMediaDurationShort"]),
    part(&["", "6.3.3", "6.3.3"], Shall, "A timed text Resource's native duration covers every active element", "the IntrinsicDuration is checked against the active intervals of the document under the TTML timing model of the edition (2016: TTML1 through IMSC 1.0; 2020: TTML2 through IMSC 1.1): par and seq time containers, implicit and indefinite ends; an element that never ends is reported as such. Not evaluated: a time expression or timing parameter imferno cannot read, a document over the size or depth limits (100 000 nodes including anonymous spans, 64 levels of elements), a document that is not UTF-8 or not TTML (all named in IMFERNO:Mxf/TimedTextTimingNotChecked), an encrypted document (IMFERNO:Package/EncryptedEssenceNotChecked), a document of the smpte or clock time base, which IMSC prohibits (TimedTextImscProhibitedParameter), and a Resource whose Track File is not in the package (as in a supplemental package)", &["TimedTextResourceDurationShort", "TimedTextActiveWithoutEnd"]),
    na(&["6.3.4", "6.3.4", "6.3.4"], Shall, "A Composition has zero or more Ancillary Data Virtual Tracks", ANY_NUMBER),
    c(&["6.3.4", "6.3.4", "6.3.4"], Shall, "An Ancillary Data Virtual Track consists of one kind of Table 16 sequence", &["ST2067-3/VirtualTrackSequenceKind"]),
    c(&["6.3.4", "6.3.4", "6.3.4"], Shall, "AncillaryDataSequence Resources reference Ancillary Data Track Files of 5.5", &["AncillaryResourceNotAncillaryTrackFile"]).of(&["5.1", "5.5"]),
    c(&["", "6.3.5", "6.3.5"], Shall, "At most one CDP Virtual Track per timed text Virtual Track with captions for the hearing impaired", &["CDPVirtualTrackCount"]),
    c(&["", "6.3.5", "6.3.5"], Shall, "A CDP Virtual Track consists of one kind of Table 17 sequence", &["ST2067-3/VirtualTrackSequenceKind"]),
    c(&["", "6.3.5", "6.3.5"], Shall, "CDPSequence Resources reference CDP Track Files of 5.6", &["CDPResourceNotAncillaryTrackFile"]).of(&["5.1", "5.5", "5.6"]),
    c(&["", "6.3.5", "6.3.5"], Shall, "ParentTrackId is the TrackId of the associated timed text Virtual Track", &["CDPParentTrackIdNotTimedText"]),
    c(&["", "6.3.6", "6.3.6"], Shall, "At most one Main Marker Virtual Track", &["MainMarkerVirtualTrackCount"]),
    c(&["", "6.3.6", "6.3.6"], Shall, "The Main Marker Virtual Track consists of MarkerSequence elements", &["ST2067-3/VirtualTrackSequenceKind"]),
    c(&["6.4", "6.4", "6.4"], Shall, "The Composition Edit Rate equals the Main Image edit rate", &["CompositionEditRateMismatch"]),
    c(&["6.5", "6.5", "6.5"], Shall, "TrackFileId equals the material number of the Track File's Package UID", &["TrackFileIdPackageUidMismatch"]),
    na(&["6.5", "6.5", "6.5"], Shall, "TrackFileId and the Package UID are treated as equivalent", DEF),
    c(&["6.6", "6.6", "6.6"], Shall, "A Segment lasts at least one image frame", &["SegmentShorterThanOneFrame"]),
    c(&["6.7", "6.7", ""], Shall, "A CPL holds at least one ContentVersion", &["ContentVersionMissing"]),
    c(&["6.8", "6.8", "6.8"], Shall, "The whole File Descriptor of each referenced Track File is mapped to one EssenceDescriptor", &["EssenceDescriptorList", "EssenceDescriptorContainerFormatMissing", "EssenceDescriptorSampleRateMissing", "EssenceDescriptorDiffersFromTrackFile"]),
    c(&["6.8", "6.8", "6.8"], Shall, "The listed audio, label, ancillary and timed text descriptors are among those mapped", &["EssenceDescriptorDiffersFromTrackFile"]),
    c(&["6.9", "6.9", "6.9"], Shall, "CPL signature: KeyInfo is present and holds the whole certificate chain", &["SignatureKeyInfoMissing", "SignatureChainIncomplete"]),
    c(&["6.9", "6.9", "6.9"], Shall, "CPL signature: no Object element; the Reference URI is empty (enveloped)", &["SignatureNotEnveloped"]),
    c(&["6.9", "6.9", "6.9"], Shall, "CPL signature: one DigestMethod, SHA-256", &["SignatureDigestMethod"]),
    c(&["6.9", "6.9", "6.9"], Shall, "CPL signature: one Transform, enveloped-signature", &["SignatureTransform"]),
    c(&["6.9", "6.9", "6.9"], Shall, "CPL signature: canonicalization is XML C14N 2001-03-15", &["SignatureCanonicalizationMethod"]),
    c(&["6.9", "6.9", "6.9"], Shall, "CPL signature: signature method is RSA-SHA256", &["SignatureMethod"]),
    c(&["6.9", "6.9", "6.9"], Shall, "With X.509, KeyInfo carries the whole chain as X509Data elements", &["SignatureX509Data", "SignatureChainIncomplete"]),
    c(&["6.9", "6.9", "6.9"], Shall, "Each X509Data holds one certificate, with X509IssuerSerial and X509Certificate", &["SignatureX509Data", "SignatureIssuerSerialMismatch"]),
    c(&["6.9", "6.9", "6.9"], Shall, "X509IssuerName values follow RFC 2253", &["SignatureIssuerName", "SignatureIssuerNameNotStrict"]),
    nm_part(&["6.10", "6.10", "6.10"], Shall, "The signing certificate of a CPL (2020: and of a Sidecar Composition Map) conforms to ST 430-2", CERT_PROFILE, &["ST430-2/CertificateNotVersion3", "ST430-2/CertificateSignatureAlgorithm", "ST430-2/CertificatePublicKey", "ST430-2/CertificateSerialNumber", "ST430-2/CertificateValidityEncoding", "ST430-2/CertificateRequiredExtensionMissing", "ST430-2/CertificateUnknownCriticalExtension", "ST430-2/CertificateBasicConstraints", "ST430-2/CertificateKeyUsage", "ST430-2/CertificateCaCrlSign", "ST430-2/CertificateSigningCertificateIsCa", "ST430-2/CertificateNameAttributes", "ST430-2/CertificateOrganizationNameMismatch", "ST430-2/CertificateCommonNameRoles", "ST430-2/CertificateDnQualifier", "ST430-2/CertificateAuthorityKeyIdentifier", "ST430-2/CertificateValidityNotNested", "ST430-2/CertificateNotUnique"]),
    // 7 Packaging
    c(&["7.1", "", ""], Shall, "An IMP is one Packing List and all the assets it references", &["NoPackingList", "FileNotFound", "PklUnknownNamespace"]),
    c(&["7.2", "", ""], Shall, "Each Packing List Asset Id identifies its asset and is unique in the Packing List", &["DuplicateUuid"]),
    c(&["", "7.3.1", "7.3.1"], ShallNot, "No two Assets of a Packing List have the same Id", &["DuplicateUuid"]),
    c(&["7.2", "", ""], Shall, "The Asset Id of a CPL or Track File is taken from the asset (Table 18)", &["CplIdAssetMapMismatch", "AssetIdPackageUidMismatch"]),
    c(&["", "7.3.1", "7.3.1"], Shall, "The Asset Id of a CPL, Track File, OPL (and SCM in 2020) is taken from the asset (Table 19)", &["CplIdAssetMapMismatch", "AssetIdPackageUidMismatch", "AssetIdDocumentIdMismatch"]),
    c(&["", "7.3.1", "7.3.1"], Shall, "Other assets have a Type 5 UUID made from the SHA-1 of the asset", &["AssetIdNotType5"]),
    nm_part(&["7.3", "7.3.2", "7.3.2"], Shall, "Certificates of a Packing List signer conform to ST 430-2", CERT_PROFILE, &["ST430-2/CertificateNotVersion3", "ST430-2/CertificateSignatureAlgorithm", "ST430-2/CertificatePublicKey", "ST430-2/CertificateSerialNumber", "ST430-2/CertificateValidityEncoding", "ST430-2/CertificateRequiredExtensionMissing", "ST430-2/CertificateUnknownCriticalExtension", "ST430-2/CertificateBasicConstraints", "ST430-2/CertificateKeyUsage", "ST430-2/CertificateCaCrlSign", "ST430-2/CertificateSigningCertificateIsCa", "ST430-2/CertificateNameAttributes", "ST430-2/CertificateOrganizationNameMismatch", "ST430-2/CertificateCommonNameRoles", "ST430-2/CertificateDnQualifier", "ST430-2/CertificateAuthorityKeyIdentifier", "ST430-2/CertificateValidityNotNested", "ST430-2/CertificateNotUnique"]),
    na(&["7.4", "", ""], Shall, "GroupId is ignored", READERS),
    c(&["", "7.3.3", "7.3.3"], ShouldNot, "The Packing List has no GroupId", &["PackingListGroupIdPresent"]),
    na(&["", "7.3.3", "7.3.3"], Shall, "GroupId is ignored", READERS),
    // 8 Delivery
    na(&["", "8.3", "8.3"], Should, "A Delivery is ingested with the Table 20 algorithm", PROCESS),
    nm(&["", "8.3", "8.3"], Should, "A Packing List holds only related assets meant to be ingested together", "whether assets are related and meant to be ingested together is intent, which the files do not record"),
    na(&["", "8.3", "8.3"], Should, "Assets not in both the Asset Map and a Packing List are ignored", READERS),
    c(&["", "8.3", "8.3"], Should, "Assets meant for ingest are in both the Packing List and the Asset Map", &["UnresolvedUuid"]),
    // Stereoscopic Resource (2013, 2016 Annex D; 2020 Annex C)
    nm_part(&["D", "D", "C"], Shall, "A stereoscopic Resource is two Track Files of monoscopic essence", "the eyes are checked to reference two Track Files, and an eye's Track File whose picture descriptor has a StereoscopicPictureSubDescriptor (both eyes in one file) is reported; any other Track File records nowhere whether its pictures hold both views, and software cannot tell that from the pictures", &["StereoEyesSameTrackFile", "StereoEyeNotMonoscopic"]),
    nm_part(&["D", "D", "C"], Shall, "LeftEye and RightEye reference the left and right eye views", "a Track File that is the LeftEye of one stereoscopic Resource and the RightEye of another (a swapped pair, or one Track File standing in for either eye) is reported; which eye a picture was made for is recorded in no file, and software cannot tell a left-eye view from a right-eye one", &["StereoTrackFileBothEyes"]),
    c(&["D", "", ""], Shall, "A stereoscopic Resource has the SourceDuration of its LeftEye and RightEye", &["StereoResourceTiming"]),
    c(&["", "D", "C"], Shall, "A stereoscopic Resource and its LeftEye and RightEye share SourceDuration and EditRate", &["StereoResourceTiming"]),
    c(&["", "D", "C"], Shall, "RepeatCount of LeftEye and RightEye is 1", &["StereoResourceTiming"]),
    // Sparse timed text (2013, 2016 Annex E; 2020 Annex D)
    part(&["E", "E", "D"], Should, "A Segment without timed text holds one Resource conveying empty essence", "a timed text Sequence of several Resources in a Segment is reported when none of them plays text or an image from its document. Not judged: a Sequence with a Resource whose Track File is not in the package (as in a supplemental package), or whose document's timing was not evaluated (a time expression or timing parameter imferno cannot read, a document over the size or depth limits of 100 000 nodes including anonymous spans and 64 levels of elements, a document that is not UTF-8 or not TTML: IMFERNO:Mxf/TimedTextTimingNotChecked; an encrypted document: IMFERNO:Package/EncryptedEssenceNotChecked; under 2013 the smpte time base in discontinuous marker mode; under 2016 and 2020 a time base other than media)", &["SparseTimedTextNotSingleResource"]),
    // Additional sound descriptor items (2013, 2016 Annex F; 2020 Annex E)
    na(&["F.1", "F.1.1", "E.1"], Shall, "The annex specifies items of the Generic Sound Essence Descriptor", DEF),
    nm(&["F.2", "F.1.2", "E.2"], Shall, "Reference Image Edit Rate is the edit rate of the picture the audio syncs to", MEANING),
    na(&["F.2", "F.1.2", "E.2"], Shall, "An absent Reference Image Edit Rate means unknown", DEF),
    nm(&["F.3", "F.1.3", "E.3"], Shall, "Reference Audio Alignment Level is the alignment level in dBFS", MEANING),
    na(&["F.3", "F.1.3", "E.3"], Shall, "An absent Reference Audio Alignment Level means unknown", DEF),
    // Alternative Center Cuts (2013, 2016 Annex G; 2020 Annex F)
    na(&["G", "G", "F"], Shall, "The annex table specifies the Alternative Center Cuts item", DEF),
    nm(&["G", "G", "F"], Shall, "An Alternative Center Cut is a UL of an aspect ratio covering the critical action", "the critical action of the picture is an editorial judgement, which no software can make from the files"),
    na(&["G", "G", "F"], ShallNot, "A center cut value does not mean a cut is needed", DEF),
    na(&["G", "G", "F"], Shall, "Several center cut values mean several cuts are possible", DEF),
    // Active Area Rectangle (2013, 2016 Annex H; 2020 Annex G)
    na(&["H", "H", "G"], Shall, "The annex table defines the Active Area Rectangle items", DEF),
    nm(&["H", "H", "G"], Shall, "The Active Area Rectangle is the region meant to be visible", MEANING),
    na(&["H", "H", "G"], Shall, "The Active Area Rectangle is given by width and height in pixels", DEF),
    na(&["H", "H", "G"], Shall, "Active width and height default to the display width and height", DEF),
    c(&["H", "H", "G"], Shall, "The active area with its offsets fits within the display size", &["ActiveAreaOutsideDisplay"]),
    na(&["H", "H", "G"], Shall, "Active X and Y offsets place the active area in the display rectangle", DEF),
    c(&["H", "H", "G"], ShallNot, "Active X and Y offsets are not negative", &["ActiveAreaOffsetNegative"]),
    // RFC 5646 Language Tag List (2013, 2016 Annex I; 2020 Annex H)
    na(&["I", "I", "H"], Shall, "The annex table defines the RFC 5646 Language Tag List item", DEF),
    c(&["I", "I", "H"], Shall, "The Language Tag List holds one or more RFC 5646 tags in the given syntax", &["TimedTextEmptyLanguageTag", "TimedTextMalformedLanguageTag"]),
    // IMF Packing List (2016 Annex K; 2020 Annex J)
    // The annex replaces the namespace name (ST 429-8 §4.1) and the SHA-1
    // Hash (§6.3: the algorithm is the one HashAlgorithm names); the rows
    // of the annex below cover each, and the Asset schema.
    // The named rules of the Packing List schema (catalogue/xsd_named.rs)
    // are reported as the 2016 edition's: the 2020 edition reuses the 2016
    // namespace and schema, so a Packing List does not tell them apart.
    inc(&["", "K", ""], Shall, "The IMF Packing List is an ST 429-8 Packing List with this annex's changes", Spec::St429_8, &["", "2007", ""], &["4.1", "6.3"]).checked_by(&[
        "SizeMismatch",
        "ChecksumMismatch",
        "PackingListTypeElementMissing",
        "PackingListTypeUnexpectedElement",
        "PackingListTypeValueInvalid",
        "PackingListTypeUnexpectedAttribute",
        "AssetListElementMissing",
        "AssetListUnexpectedElement",
        "AssetListUnexpectedAttribute",
        "UserTextUnexpectedElement",
        "UserTextValueInvalid",
        "UserTextUnexpectedAttribute",
    ]),
    inc(&["", "", "J"], Shall, "The IMF Packing List is an ST 429-8 Packing List with this annex's changes", Spec::St429_8, &["", "", "2007"], &["4.1", "6.3"]).checked_by(&["SizeMismatch", "ChecksumMismatch"]),
    c(&["", "K", "J"], Shall, "The Packing List namespace is the ST 2067-2 2016 PKL namespace", &["PklUnknownNamespace"]),
    x(&["", "K", ""], Shall, "The Asset element follows the schema of the annex table").checked_by(&[
        "AssetTypeElementMissing",
        "AssetTypeUnexpectedElement",
        "AssetTypeValueInvalid",
        "AssetTypeUnexpectedAttribute",
    ]),
    x(&["", "", "J"], Shall, "The Asset element follows the schema of the annex table"),
    c(&["", "K", "J"], Shall, "HashAlgorithm names the algorithm of the Hash value", &["ChecksumMismatch"]),
    na(&["", "K", "J"], Shall, "Implementations support the hash algorithms of the annex table", READERS),
    // IMF HTTP Map Profile (2016 Annex L; 2020 Annex K)
    na(&["", "L.2", "K.2"], Shall, "HTTP: the Asset Map URI scheme is http or https", HTTP_URI),
    na(&["", "L.2", "K.2"], Shall, "HTTP: the last path segment of the Asset Map URI is ASSETMAP.xml", HTTP_URI),
    c(&["", "L.2", "K.2"], Shall, "HTTP: the Asset Map is UTF-8", &["ST429-9/AssetMapNotUtf8"]),
    c(&["", "L.3", "K.3"], Shall, "HTTP: each Path is a relative-path reference", &["ST429-9/PathNotRelative"]),
    c(&["", "L.3", "K.3"], ShallNot, "HTTP: a Path has no query or fragment", &["ST429-9/PathNotRelative"]),
    na(&["", "L.3", "K.3"], Shall, "HTTP: an asset's URI is its Path resolved against the Asset Map URI", DEF),
    c(&["", "L.3", "K.3"], Shall, "HTTP: a resolved Path stays at or below the Asset Map's level", &["IMFERNO/PathTraversal"]),
    c(&["", "L.3", "K.3"], Shall, "HTTP: Path segments use only a-z, A-Z, 0-9, dash, underscore and period", &["ST429-9/PathCharacters"]),
    c(&["", "L.3", "K.3"], ShallNot, "HTTP: no segment is longer than 128 characters, no Path longer than 1024", &["ST429-9/PathTooLong"]),
    c(&["", "L.3", "K.3"], Shall, "HTTP: a Path has at most 10 segments", &["ST429-9/PathTooManySegments"]),
    c(&["", "L.3", "K.3"], ShallNot, "HTTP: no two Paths are equal ignoring case", &["ST429-9/PathDuplicate"]),
    na(&["", "L.4", "K.4"], Shall, "HTTP: resources are retrieved with GET", PROCESS),
];

/// Rules that check what an edition states without a "shall".
pub(crate) static UNCOUNTED: &[Uncounted] = &[
    Uncounted { rule: "NoCpls", why: "2016 §7.2.1 and 2020 §7.2 define an IMP; the finding says a package holds no Composition" },
    Uncounted { rule: "FileNotFound", why: "2016 §7.2.1 and 2020 §7.2 define an IMP as a Packing List and the assets it references (no shall)" },
    Uncounted { rule: "TrackFileNotInPackage", why: "reports a partial IMP (2016 §7.2.3, 2020 §7.2), which is allowed" },
    Uncounted { rule: "NotImfCompositionPlaylist", why: "stops validation of a CPL that is not an IMF CPL" },
    Uncounted { rule: "ApplicationCplMismatch", why: "reports an Application whose references lead to another CPL edition" },
    Uncounted { rule: "VirtualTrackEditRate", why: "the Resources of one Virtual Track share an edit rate, as §6.3 lays out the tracks; no single shall sentence" },
    Uncounted { rule: "SoundEssenceCodingPresent", why: "§5.3.3 packs audio as §7.2.1 of ST 382 specifies, whose 'should be absent' for uncompressed PCM this reports; ST 2067-2 has no sentence of its own for it (the ST 382 list counts it, at §7.2.1)" },
    Uncounted { rule: "PackingListsDisagreeOnAsset", why: "two Packing Lists of one delivery give one asset different sizes or hashes; no single shall sentence covers it" },
];
