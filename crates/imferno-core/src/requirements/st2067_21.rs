//! Requirements of SMPTE ST 2067-21 (Application #2E), editions 2014,
//! 2016, 2020 (with Amendment 1:2020, which changes requirements but adds
//! none), 2023 and 2026 (clause per edition, in that order).
//!
//! The 2014 and 2016 editions make ST 2067-20 (2013 and 2016) apply
//! "unless specified otherwise" (§4.1); that is one requirement here,
//! derived from the ST 2067-20 list without the clauses these editions
//! replace. From 2020 on the edition carries the image constraints itself
//! and makes ST 2067-2 apply.

use super::st2067_20::{FIRST_FRAME, GC, INTEGER, J2K, SCAN, SHIM, STEREO_TIME};
use super::ReqStrength::{Shall, ShallNot, Should, ShouldNot};
use super::{c, inc, na, nc, nm, part, sum, x, Entry, Uncounted};
use super::{DEF, MEANING, READERS};
use crate::diagnostics::rule::Spec;

const MASTERING: &str =
    "says what display the values describe; the mastering display is not recorded in the files";
const MAX_CLL: &str = "needs the decoded image essence, which imferno does not decode";
const UNKNOWN: &str = "whether the value is known is not recorded in the files";
const ONE_EACH: &str = "a repeated MaxCLL or MaxFALL stops the CPL from being read; it is not reported under this clause";
const PEC: &str = "a JPEG 2000 label that names no profile or level is reported, and the label of the Track File's descriptor is compared with the Rsiz of the codestream of its first frame; the other frames are not read";
/// ST 2067-21:2016 cites ISO/IEC 15444-1:2004/Amd 7 for its profiles.
const PEC_AMD7: &str = "a JPEG 2000 label that names no profile or level is reported; whether the label matches the codestream's Rsiz needs ISO/IEC 15444-1 Amd 7 text (ISO/IEC 15444-1:2004/Amd 7, which this edition cites and imferno does not have)";
const PROFILES: &str = "the Picture Essence Coding label and frame size of the CPL's descriptor, and the profile, level, sublevel and frame size the first frame's codestream gives, are checked against the table, and that codestream against the restrictions of its ISO/IEC 15444-1 profile that its main header and tile-part headers show; not checked: the maximum sampling rate and bit rate of the operating levels (they need the frame rate and the size of every frame), and the other frames";
/// ST 2067-21:2016 §5.3, read as the 2020 and later tables are.
const PROFILES_AMD7: &str = "needs ISO/IEC 15444-1 Amd 7 text: which profile, level and sublevel a codestream's Rsiz names, and the codestream constraints of the profiles, are those of ISO/IEC 15444-1:2004/Amd 7, which this edition cites and imferno does not have";
const DEPTH: &str = "presence is checked, and the value of the Track File's descriptor against the bit depth of its first frame's codestream; the other frames are not read";
/// P1/I1 wrapping: the label and one key are read, not the essence elements.
const WRAP: &str = "the wrapping mode is read from the essence container label of the Track File's descriptor (and, for I1, from the element count in the key of the first picture element); the essence elements themselves are not read";
const ST422: &str = "the Picture Essence Coding is checked to be JPEG 2000, the wrapping mode the essence container label names against the frame structure, and the JPEG 2000 sub-descriptor of the Track File against the main header of its first frame's codestream; the essence elements are not checked against ST 422 (but for the element count in the key of the first one of an I1 container), and the other frames are not read";
/// StoredWidth and StoredHeight against the image size.
const STORED: &str = "compared on the CPL's descriptor with its JPEG 2000 sub-descriptor, and on the Track File's descriptor with the codestream of its first frame; the other frames are not read";
/// Component order: the part a codestream shows, and what it cannot.
const ORDER: &str = "for a codestream whose components are sampled differently, component 0 is checked to be the one sampled at every pixel (Y'), on the codestream of the first frame of each Image Track File a CPL plays; the other frames are not read. Which component holds which colour when all are sampled alike (R'G'B', Y'C'BC'R 4:4:4), and whether C'B comes before C'R, cannot be told from the files: SIZ gives only bit depth and sub-sampling per component, and an MXF picture element has no JP2 channel definition box";
/// CDCI or RGBA: the part the files show, and what they cannot.
const KIND: &str = "the required items of the descriptor are checked, its J2CLayout codes against its class (J2CLayoutValue), and an RGBA descriptor over sub-sampled components on the codestream of the first frame of each Image Track File a CPL plays; the other frames are not read. Whether the pixel values of a 4:4:4 image are R'G'B' or Y'C'BC'R is not recorded in the files";
/// HT-J2K table rows checked on the CPL's sub-descriptor and the first frame.
const HT_FIRST: &str = "checked on the CPL's JPEG 2000 sub-descriptor and on the main header of the codestream of the first frame of each Image Track File the CPL plays; the other frames are not read";
const SCHEMA_DOC: &str = "concerns the schema document itself";

pub(crate) static ENTRIES: &[Entry] = &[
    // Overall
    inc(&["4.1", "", "", "", ""], Shall, "The normative provisions of ST 2067-20:2013 apply, unless specified otherwise", Spec::St2067_20, &["2013", "", "", "", ""], &["7.1"]),
    inc(&["", "4.1", "", "", ""], Shall, "The normative provisions of ST 2067-20:2016 apply, unless specified otherwise", Spec::St2067_20, &["", "2016", "", "", ""], &["6.1.2.1.8", "6.1.2.2.2", "7.1"]),
    inc(&["", "", "4.1", "4.1", "5.1"], Shall, "All provisions of ST 2067-2 apply", Spec::St2067_2, &["", "", "2020", "2020", "2020"], &[]),
    nc(&["", "", "4.2", "4.2", "5.2"], Shall, "Track Files conform to ST 379-1 (Generic Container)", GC),
    na(&["4.2", "4.2", "", "", ""], Shall, "Track Files use the shim parameter values of Table 1", SHIM),
    x(&["", "4.3", "4.4", "4.4", "5.4"], Shall, "XML elements of this standard conform to its schema"),
    na(&["", "4.3", "4.4", "4.4", "5.4"], Shall, "The prose takes precedence over the schema", DEF),
    na(&["", "4.3", "4.4", "4.4", "5.4"], Shall, "The schema root element is as the standard gives it", SCHEMA_DOC),
    // Image essence: 2014 and 2016 list what implementations support.
    na(&["5.1", "5.1", "", "", ""], Shall, "Implementations support the image characteristics of the table", READERS),
    na(&["5.2", "5.2", "", "", ""], Shall, "Implementations support the colorimetry systems of the table", READERS),
    nc(&["", "5.3", "", "", ""], Shall, "The JPEG 2000 profile and the frame size are a combination of Table 5", PROFILES_AMD7),
    // Image essence from 2020 on.
    nc(&["", "", "5.1", "5.1", "6.1"], Shall, "Image essence consists of image frames, each a rectangular pixel array", J2K),
    c(&["", "", "5.2", "5.2", "6.2.1"], Shall, "Each image frame fits a combination of characteristics of the image characteristics table", &["Resolution", "FrameRate", "FrameLayoutInterlaced", "StereoscopicInterlaced", "ColorSystem", "ComponentDepth", "HorizontalSubsampling", "ComponentRefValues"]),
    na(&["", "", "5.2.2.1", "5.2.2.1", "6.2.3.1"], Shall, "Implementations support progressive and interlaced frames", READERS),
    nm(&["", "", "5.2.2.2", "5.2.2.2", "6.2.3.2"], Shall, "A progressive frame is one complete frame, scanned left to right and top to bottom", SCAN),
    nm(&["", "", "5.2.2.3", "5.2.2.3", "6.2.3.3"], Shall, "An interlaced frame is a pair of fields, first then second", SCAN),
    nm(&["", "", "5.2.2.3", "5.2.2.3", "6.2.3.3"], Shall, "The lines of each field have twice the vertical sampling pitch of the frame", SCAN),
    nm(&["", "", "5.2.2.3", "5.2.2.3", "6.2.3.3"], Shall, "Second-field lines are displaced by one pitch and delayed by half a frame time", SCAN),
    na(&["", "", "5.2.2.4", "5.2.2.4", "6.2.3.4"], Shall, "Frame width and height are integers", INTEGER),
    nc(&["", "", "5.2.2.4", "5.2.2.4", "6.2.3.4"], Shall, "Interlaced frames have an even number of lines", J2K),
    na(&["", "", "5.2.2.5", "5.2.2.5", "6.2.3.5"], Shall, "With interlaced frames the field rate is twice the frame rate", DEF),
    na(&["", "", "5.2.2.6", "5.2.2.6", "6.2.3.6"], Shall, "Implementations support R'G'B' and Y'C'BC'R components", READERS),
    na(&["", "", "5.2.2.7", "5.2.2.7", "6.2.3.7"], Shall, "Implementations support integer component values of the pixel bit depth", READERS),
    part(&["", "", "5.2.2.8", "5.2.2.8", "6.2.3.8"], Shall, "In 4:4:4 sampling each component is sampled at every pixel", FIRST_FRAME, &["Sampling444", "RgbaDescriptorSubsampled"]),
    part(&["", "", "5.2.2.8", "5.2.2.8", "6.2.3.8"], Shall, "In 4:2:2 sampling C'B and C'R are halved horizontally, co-sited with even Y' samples", FIRST_FRAME, &["Sampling422"]),
    nm(&["", "", "5.2.2.9", "5.2.2.9", "6.2.3.9"], Shall, "The two images of a stereoscopic pair are coincident in time", STEREO_TIME),
    na(&["", "", "5.3", "5.3", "6.3"], Shall, "Implementations support the colorimetry systems of the table", READERS),
    na(&["", "", "5.4", "5.4", "6.4"], Shall, "Implementations support the quantization systems of the table", READERS),
    part(&["", "", "5.5.1", "5.5.1", "6.5.1"], Shall, "Each frame (progressive) or field (interlaced) is one codestream", FIRST_FRAME, &["FrameNotOneCodestream"]),
    part(&["", "", "5.5.2", "", ""], Shall, "The JPEG 2000 profile and the frame size are a combination of Table 6", PROFILES, &["J2KBcpResolution", "J2K2KResolution", "J2K4KResolution", "J2KProfileNotAllowed", "J2KHtNotAllowed", "CodestreamProfileNotListed", "CodestreamProfileConstraints"]),
    part(&["", "", "", "5.5.2", ""], Shall, "The JPEG 2000 profile or HT-J2K constraints and the frame size are a combination of Table 6", PROFILES, &["J2KBcpResolution", "J2K2KResolution", "J2K4KResolution", "J2KProfileNotAllowed", "CodestreamProfileNotListed", "CodestreamProfileConstraints"]),
    part(&["", "", "", "", "6.5.2"], Shall, "The JPEG 2000 profile or HT-J2K constraints and the frame size are a combination of Table 5", PROFILES, &["J2KBcpResolution", "J2K2KResolution", "J2K4KResolution", "J2K8KResolution", "J2KProfileNotAllowed", "CodestreamProfileNotListed", "CodestreamProfileConstraints"]),
    part(&["", "", "5.5.3", "5.5.3", "6.5.3"], Shall, "Codestream components are ordered as the component ordering table gives", ORDER, &["ComponentOrder"]),
    // Image Track Files from 2020 on.
    sum(&["", "", "6.1", "6.1", ""], Shall, "Image Track Files contain image essence that conforms to Clause 5", &["5"]),
    sum(&["", "", "", "", "7.1.1"], Shall, "Image Track Files contain image essence that conforms to Clause 6", &["6"]),
    part(&["", "", "6.1.1", "6.1.1", "7.1.2"], Shall, "Image Track Files conform to ST 422", ST422, &["J2KRequired", "CodestreamSubDescriptorMismatch", "WrappingNotP1", "WrappingNotI1"]),
    part(&["", "", "6.1.1", "6.1.1", "7.1.2"], Shall, "Progressive essence is wrapped in ST 422 mode P1 (frame wrapping)", WRAP, &["WrappingNotP1"]),
    part(&["", "", "6.1.1", "6.1.1", "7.1.2"], Shall, "Interlaced essence is wrapped in ST 422 mode I1 (one field per KLV element)", WRAP, &["WrappingNotI1"]),
    part(&["", "", "6.1.1", "6.1.1", "7.1.2"], Shall, "The Top-Level File Package references a CDCI descriptor (Y'C'BC'R) or an RGBA descriptor (R'G'B')", KIND, &["RequiredStoredWidth", "RequiredStoredHeight", "RequiredSampleRate", "RequiredFrameLayout", "J2CLayoutValue", "RgbaDescriptorSubsampled"]),
    // Generic Picture Essence Descriptor table (Table 8; 2026 Table 7)
    na(&["", "", "6.2.1", "6.2.1", "7.2.1.1"], Shall, "Descriptor table items marked 'shall be ignored' are ignored by readers", READERS),
    c(&["", "", "6.2.1", "6.2.1", "7.2.1.1"], ShallNot, "Descriptor table: StoredF2Offset is not present", &["StoredF2Offset"]),
    c(&["", "", "6.2.1", "6.2.1", "7.2.1.1"], Shall, "Descriptor table: SampledWidth is absent or equals StoredWidth", &["SampledWidth"]),
    c(&["", "", "6.2.1", "6.2.1", "7.2.1.1"], Shall, "Descriptor table: SampledHeight is absent or equals StoredHeight", &["SampledHeight"]),
    c(&["", "", "6.2.1", "6.2.1", "7.2.1.1"], Shall, "Descriptor table: SampledXOffset is absent or 0", &["SampledXOffset"]),
    c(&["", "", "6.2.1", "6.2.1", "7.2.1.1"], Shall, "Descriptor table: SampledYOffset is absent or 0", &["SampledYOffset"]),
    c(&["", "", "6.2.1", "", ""], Shall, "Descriptor table: DisplayF2Offset is present", &["DisplayF2Offset"]),
    c(&["", "", "", "6.2.1", "7.2.1.1"], Shall, "Descriptor table: DisplayF2Offset is present for interlaced images", &["DisplayF2Offset"]),
    c(&["", "", "", "6.2.1", "7.2.1.1"], ShouldNot, "Descriptor table: DisplayF2Offset is not present for progressive images", &["DisplayF2OffsetProgressive"]),
    c(&["", "", "6.2.1", "6.2.1", ""], ShallNot, "Descriptor table: AlphaTransparency is not present", &["AlphaTransparency"]),
    c(&["", "", "6.2.1", "6.2.1", "7.2.1.1"], Shall, "Descriptor table: TransferCharacteristic is present", &["TransferCharacteristicMissing", "RequiredTransferCharacteristic"]),
    c(&["", "", "6.2.1", "6.2.1", "7.2.1.1"], ShallNot, "Descriptor table: ImageAlignmentOffset is not present", &["ImageAlignmentOffset"]),
    c(&["", "", "6.2.1", "6.2.1", "7.2.1.1"], ShallNot, "Descriptor table: ImageStartOffset is not present", &["ImageStartOffset"]),
    c(&["", "", "6.2.1", "6.2.1", "7.2.1.1"], ShallNot, "Descriptor table: ImageEndOffset is not present", &["ImageEndOffset"]),
    c(&["", "", "6.2.1", "6.2.1", "7.2.1.1"], Shall, "Descriptor table: FieldDominance is present for interlaced and absent for progressive images", &["FieldDominance"]),
    c(&["", "", "6.2.1", "6.2.1", "7.2.1.1"], Shall, "Descriptor table: Picture Essence Coding is present", &["RequiredPictureCompression"]),
    c(&["", "", "6.2.1", "6.2.1", "7.2.1.1"], Shall, "Descriptor table: CodingEquations is present for Y'C'BC'R images", &["CodingEquationsMissing"]),
    c(&["", "", "6.2.1", "6.2.1", "7.2.1.1"], Shall, "Descriptor table: ColorPrimaries is present", &["ColorPrimariesMissing", "RequiredColorPrimaries"]),
    part(&["", "", "6.2.1.1", "6.2.1.1", "7.2.1.2"], Shall, "StoredWidth and StoredHeight follow the frame structure table (the field height for interlaced images)", STORED, &["StoredSize"]),
    nm(&["", "", "6.2.1.2", "6.2.1.2", "7.2.1.3"], Shall, "Aspect Ratio is the width to height ratio the Display Rectangle is meant to be shown at", MEANING),
    c(&["", "", "6.2.1.3", "6.2.1.3", "7.2.1.4"], Shall, "Frame Layout is 00h for progressive and 01h for interlaced images", &["FrameLayout"]),
    // Colorimetry items
    c(&["6.1.1", "6.1.1", "", "", ""], Shall, "Transfer Characteristic is the label of the COLOR system used", &["ColorSystem"]),
    c(&["6.1.2", "6.1.2", "", "", ""], Shall, "Coding Equations are the label of the COLOR system used", &["ColorSystem"]),
    c(&["6.1.3", "6.1.3", "", "", ""], Shall, "Color Primaries are the label of the COLOR system used", &["ColorSystem"]),
    c(&["", "", "6.2.2", "6.2.2", "7.2.2"], Shall, "Transfer Characteristic is the label of the COLOR system used", &["TransferCharacteristicUnknown", "ColorSystem"]),
    c(&["", "", "6.2.3", "6.2.3", "7.2.3"], Shall, "Coding Equations are the label of the COLOR system used", &["CodingEquationsUnknown", "ColorSystem"]),
    c(&["", "", "6.2.4", "6.2.4", "7.2.4"], Shall, "Color Primaries are the label of the COLOR system used", &["ColorPrimariesUnknown", "ColorSystem"]),
    part(&["", "6.1.4", "", "", ""], Shall, "Picture Essence Coding reflects the JPEG 2000 profile and operating level used", PEC_AMD7, &["PictureEssenceCoding"]),
    part(&["", "", "6.2.5", "6.2.5", "7.2.5"], Shall, "Picture Essence Coding reflects the JPEG 2000 profile and operating level used (or, from 2023, is the HT-J2K label)", PEC, &["PictureEssenceCoding", "PictureEssenceCodingRsiz"]),
    na(&["", "", "6.2.6", "6.2.6", "7.2.6"], Shall, "An empty Alternative Center Cuts item is ignored", READERS),
    // Mastering Display Color Volume metadata
    c(&["", "6.1.5", "6.2.7", "6.2.7", "7.2.7"], Shall, "With the listed COLOR systems, all or none of the mastering display items are present", &["MasteringDisplayAllOrNone"]),
    nm(&["", "6.1.5", "6.2.7", "6.2.7", "7.2.7"], Should, "The mastering display items characterise the mastering display", MASTERING),
    c(&["", "6.1.5", "6.2.7", "6.2.7", "7.2.7"], ShallNot, "Without the listed COLOR systems, no mastering display item is present", &["MasteringDisplayNotAllowed"]),
    // RGBA descriptor
    c(&["", "", "6.3.1", "6.3.1", "7.3.1"], Shall, "RGBA table: ComponentMaxRef is present", &["ComponentMaxRef"]),
    c(&["", "", "6.3.1", "6.3.1", "7.3.1"], Shall, "RGBA table: ComponentMinRef is present", &["ComponentMinRef"]),
    c(&["", "", "6.3.1", "6.3.1", "7.3.1"], ShallNot, "RGBA table: AlphaMaxRef is not present", &["AlphaMaxRef"]),
    c(&["", "", "6.3.1", "6.3.1", "7.3.1"], ShallNot, "RGBA table: AlphaMinRef is not present", &["AlphaMinRef"]),
    c(&["", "", "6.3.1", "6.3.1", "7.3.1"], Shall, "RGBA table: ScanningDirection is present and 00h", &["ScanningDirection"]),
    na(&["", "", "6.3.1", "6.3.1", "7.3.1"], Shall, "RGBA table: PixelLayout is ignored", READERS),
    c(&["", "", "6.3.1", "6.3.1", "7.3.1"], ShallNot, "RGBA table: Palette is not present", &["Palette"]),
    c(&["", "", "6.3.1", "6.3.1", "7.3.1"], ShallNot, "RGBA table: PaletteLayout is not present", &["PaletteLayout"]),
    c(&["", "6.2", "6.3.2", "6.3.2", "7.3.2"], Shall, "ComponentMaxRef and ComponentMinRef follow the table for the pixel bit depth and quantization", &["ComponentRefValues"]),
    // CDCI descriptor
    part(&["", "", "6.4.1", "6.4.1", "7.4.1"], Shall, "CDCI table: ComponentDepth is present and equals the pixel bit depth", DEPTH, &["ComponentDepth", "RequiredComponentDepth", "ComponentDepthValue"]),
    c(&["", "", "6.4.1", "6.4.1", "7.4.1"], Shall, "CDCI table: VerticalSubsampling is 01h", &["VerticalSubsampling"]),
    c(&["", "", "6.4.1", "6.4.1", "7.4.1"], Shall, "CDCI table: ColorSiting is present and 00h", &["ColorSiting"]),
    c(&["", "", "6.4.1", "6.4.1", "7.4.1"], ShallNot, "CDCI table: ReversedByteOrder is not present", &["ReversedByteOrder"]),
    c(&["", "", "6.4.1", "6.4.1", "7.4.1"], ShallNot, "CDCI table: PaddingBits is not present", &["PaddingBits"]),
    c(&["", "", "6.4.1", "6.4.1", "7.4.1"], ShallNot, "CDCI table: AlphaSampleDepth is not present", &["AlphaSampleDepth"]),
    c(&["", "", "6.4.1", "6.4.1", "7.4.1"], Shall, "CDCI table: BlackRefLevel is present", &["RefLevelMissing"]),
    c(&["", "", "6.4.1", "6.4.1", "7.4.1"], Shall, "CDCI table: WhiteRefLevel is present", &["RefLevelMissing"]),
    c(&["", "", "6.4.1", "6.4.1", "7.4.1"], Shall, "CDCI table: ColorRange is present", &["RefLevelMissing"]),
    c(&["", "", "6.4.2", "6.4.2", "7.4.2"], Shall, "HorizontalSubsampling is 01h for 4:4:4 and 02h for 4:2:2", &["HorizontalSubsampling"]),
    c(&["6.1.4", "6.3", "6.4.3", "6.4.3", "7.4.3"], Shall, "BlackRefLevel, WhiteRefLevel and ColorRange follow the table for the COLOR system and pixel bit depth", &["BlackRefLevel", "WhiteRefLevel", "ColorRange"]),
    // JPEG 2000 Picture Sub Descriptor
    c(&["", "", "6.5.1", "6.5.1", "7.5.1"], Shall, "The Top-Level File Package references a JPEG 2000 Picture Sub Descriptor", &["Jpeg2000SubDescriptorMissing", "Jpeg2000SubDescriptor"]),
    c(&["", "", "6.5.1", "6.5.1", "7.5.1"], Shall, "Sub-descriptor table: Coding Style is present", &["CodingStyle"]),
    c(&["", "", "6.5.1", "6.5.1", "7.5.1"], Shall, "Sub-descriptor table: J2CLayout is present", &["J2CLayout"]),
    c(&["", "", "", "6.5.1", "7.5.1"], Shall, "Sub-descriptor table: J2KExtendedCapabilities is present with HT-J2K coding", &["J2KExtendedCapabilities"]),
    c(&["", "", "6.5.2", "6.5.2", "7.5.2"], Shall, "J2CLayout is { 'R', x, 'G', x, 'B', x, 0, ... } or { 'Y', x, 'U', x, 'V', x, 0, ... }, x the pixel bit depth", &["J2CLayoutValue"]),
    // Composition
    c(&["7", "7.1", "7.1", "7.1", "8.1"], Shall, "ApplicationIdentification includes the value of the edition", &["ApplicationIdentification", "AppIdMismatch"]),
    c(&["", "", "7.2", "7.2", "8.2"], Shall, "Image characteristics and the JPEG 2000 encoding constraints stay the same within a composition", &["HomogeneousImageEssence"]),
    sum(&["", "", "7.3.1", "7.3.1", ""], Shall, "Image Track Files referenced by the Main Image Virtual Track conform to Clause 6", &["6"]),
    sum(&["", "", "", "", "8.3.1"], Shall, "Image Track Files referenced by the Main Image Virtual Track conform to Clause 7", &["7"]),
    c(&["", "", "7.4", "7.4", "8.3.2"], Shall, "With a non-integer number of audio samples per edit unit, Segment durations are multiples of 5 edit units", &["SegmentDurationMultiple"]),
    part(&["", "7.2", "7.5", "7.5", "8.3.3"], Shall, "With COLOR.6 or COLOR.7, ExtensionProperties holds at most one MaxCLL and one MaxFALL", ONE_EACH, &["MaxCLLMaxFALL"]),
    nc(&["", "7.2", "", "", ""], Shall, "MaxCLL and MaxFALL are calculated as CEA 861.3 Annex A specifies", MAX_CLL),
    nc(&["", "7.2", "7.5", "7.5", "8.3.3"], Shall, "MaxCLL and MaxFALL are calculated over the Active Area of the Main Image, First to Last Frame of Composition", MAX_CLL),
    nm(&["", "7.2", "7.5", "7.5", "8.3.3"], Shall, "An unknown MaxCLL or MaxFALL is absent or 0", UNKNOWN),
    na(&["", "7.2", "7.5", "7.5", "8.3.3"], Shall, "MaxCLL and MaxFALL are in units of 1 cd/m²", DEF),
    // Mastering display items (2016 Annex C, later Annex B)
    nm(&["", "C.2", "B.2", "B.2", "B.2"], Shall, "Mastering Display Primaries are the ST 2086 display primaries", MASTERING),
    c(&["", "C.2", "B.2", "B.2", "B.2"], Shall, "A ColorPrimary is two UInt16 values, x then y", &["ColorPrimaryValue"]),
    c(&["", "C.2", "B.2", "B.2", "B.2"], Shall, "ThreeColorPrimaries is exactly three ColorPrimary values", &["ThreeColorPrimariesCount"]),
    c(&["", "C.2", "B.2", "B.2", "B.2"], Should, "The three primaries are ordered: largest x, largest y, then the other", &["MasteringDisplayPrimariesOrder"]),
    nm(&["", "C.3", "B.3", "B.3", "B.3"], Shall, "Mastering Display White Point Chromaticity is the ST 2086 white point", MASTERING),
    nm(&["", "C.4", "B.4", "B.4", "B.4"], Shall, "Mastering Display Maximum Luminance is the ST 2086 maximum luminance", MASTERING),
    na(&["", "C.4", "B.4", "B.4", "B.4"], Shall, "Mastering Display Maximum Luminance is in units of 0.0001 cd/m²", DEF),
    nm(&["", "C.5", "B.5", "B.5", "B.5"], Shall, "Mastering Display Minimum Luminance is the ST 2086 minimum luminance", MASTERING),
    na(&["", "C.5", "B.5", "B.5", "B.5"], Shall, "Mastering Display Minimum Luminance is in units of 0.0001 cd/m²", DEF),
    na(&["", "D.1", "", "", ""], Shall, "P3D65 component signals are RGB tristimulus values with the primaries of Table D.1", DEF),
    // HT-J2K codestream constraints (2023 Annex I, 2026 Annex H)
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: the codestream is an HT-J2K codestream (ISO/IEC 15444-15)", "the Rsiz bit 14 of the CPL's sub-descriptor and of the first frame's codestream is checked; that the codestream conforms to ISO/IEC 15444-15 needs its packets decoded, and the other frames are not read", &["HtCodestreamConstraints"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: capabilities are those of Parts 1 and 15 only, with the Ccap15 bits of the table", HT_FIRST, &["HtCodestreamConstraints"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: one tile covers the whole image", HT_FIRST, &["HtCodestreamConstraints"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: image and tile origins are 0", HT_FIRST, &["HtCodestreamConstraints"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: sub-sampling is none, or horizontal by 2 for the colour difference components", HT_FIRST, &["HtCodestreamConstraints"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: at most four components", HT_FIRST, &["HtCodestreamConstraints"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: bit depth 7 to 15 bits, the same for all components", HT_FIRST, &["HtCodestreamConstraints"]),
    part(&["", "", "", "I", "H"], ShallNot, "HT-J2K table: no PPM marker", FIRST_FRAME, &["HtPpmPresent"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: exactly one quality layer", HT_FIRST, &["HtCodestreamConstraints"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: decomposition levels within the limit for the image size, the same for all components", HT_FIRST, &["HtCodestreamConstraints"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: code-block size within the limits, the same for all components", HT_FIRST, &["HtCodestreamConstraints"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: code-block style 0100 0000", HT_FIRST, &["HtCodestreamConstraints"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: 5-3 reversible (APP2.HT.REV) or 9-7 irreversible (APP2.HT.IRV) transform", HT_FIRST, &["HtCodestreamConstraints"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: precinct size 7 for the NLLL band, else 8", HT_FIRST, &["HtCodestreamConstraints"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: a progression order the table allows", HT_FIRST, &["HtCodestreamConstraints"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: tile-parts as the progression order requires", "the tile-parts of the first frame's codestream are counted; whether each holds one resolution or component needs the packets, PCRL (2023) is not checked, and the other frames are not read", &["HtTileParts"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: a TLM marker is present", FIRST_FRAME, &["HtTlmMissing"]),
    part(&["", "", "", "I", "H"], ShallNot, "HT-J2K table: no POC marker", FIRST_FRAME, &["HtPocPresent"]),
    part(&["", "", "", "I", "H"], Shall, "HT-J2K table: the codestream belongs to the constrained codestream sets of the table", HT_FIRST, &["HtCodestreamConstraints"]),
    part(&["", "", "", "I", ""], Shall, "HT-J2K table: MAGB_P set for parameter B as calculated per Table I.2 (REV) or I.3 (IRV)", "the MAGB_P of the first frame's codestream is compared with the table: above it is an error, below it a warning (an open interpretation question asks for the table values as maxima); an Ssiz with no table row is not checked, and the other frames are not read", &["HtParameterBAboveTable", "HtParameterBBelowTable"]),
    part(&["", "", "", "", "H"], Shall, "HT-J2K table: MAGB_P set for parameter B as Table H.2 gives (REV), at most 31 (IRV)", "the IRV limit is checked on the CPL's sub-descriptor and the first frame's codestream; the REV MAGB_P of the first frame's codestream is compared with Table H.2: above it is an error, below it a warning (an open interpretation question asks for the table values as maxima); an Ssiz with no table row is not checked, and the other frames are not read", &["HtIrvParameterBMax", "HtParameterBAboveTable", "HtParameterBBelowTable"]),
    part(&["", "", "", "", "H"], Should, "HT-J2K table: IRV parameter B at most the Table H.3 value", HT_FIRST, &["HtIrvParameterBRecommended"]),
];

pub(crate) static UNCOUNTED: &[Uncounted] = &[];
