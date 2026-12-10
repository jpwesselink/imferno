//! Requirements of SMPTE ST 2067-20 (Application #2), editions 2013 and
//! 2016 (clause per edition, in that order).
//!
//! The two editions share their clause numbers and their requirements;
//! they differ in the ApplicationIdentification value (§7.1) and in
//! §6.1.2.4.2, which 2013 words for the "PixelLayout" item under the
//! J2CLayout heading.

use super::ReqStrength::{Shall, ShallNot};
use super::{c, inc, na, nc, nm, part, sum, Entry, Uncounted};
use super::{DEF, MEANING, READERS};
use crate::diagnostics::rule::Spec;

/// The codestream itself.
pub(crate) const J2K: &str =
    "not checked: imferno reads the main header and tile-part headers of the codestream of each frame only, and does not check this there";
/// Checked on the sub-descriptor's copy of the codestream values.
pub(crate) const J2K_COPY: &str = "checked on the values the CPL's JPEG 2000 sub-descriptor copies from the codestream; the codestream itself is not compared";
/// How the picture was scanned or captured.
pub(crate) const SCAN: &str =
    "how the picture was scanned or captured is not recorded in the files";
/// Shim parameters.
pub(crate) const SHIM: &str = "the shim parameters name constraints that other clauses state and that are counted there; the shim itself is not recorded in the files";
/// ST 422 wrapping modes.
pub(crate) const WRAP: &str = "needs the ST 422 wrapping modes of the essence container labels, which imferno does not check yet";
/// ST 379-1 Generic Container.
pub(crate) const GC: &str =
    "the Generic Container layout of the Track Files is not checked against ST 379-1";
/// Integer frame size.
pub(crate) const INTEGER: &str = "true of any pixel array the files can describe; nothing to check";
/// The CPL copy of the descriptor.
pub(crate) const CPL_COPY: &str = "checked on the CPL copy of the image descriptor, which often leaves the JPEG 2000 sub-descriptor out; the Track File header is not checked";
/// Descriptor kind against the colour components of the codestream.
pub(crate) const DESCRIPTOR_KIND: &str = "the required ST 377-1 items of the descriptor are checked; whether its kind matches the colour components of the codestream is not checked (the main header does not name them)";
/// Stereo pairs.
pub(crate) const STEREO_TIME: &str =
    "when the two images of a pair were captured is not recorded in the files";

const ED: &[&str] = &["2013", "2016"];

pub(crate) static ENTRIES: &[Entry] = &[
    // 4 Overall
    inc(&["4.1", "4.1"], Shall, "All provisions of ST 2067-2 apply", Spec::St2067_2, ED, &[]),
    nc(&["4.2", "4.2"], Shall, "Track Files conform to ST 379-1 (Generic Container)", GC),
    na(&["4.3", "4.3"], Shall, "Track Files use the shim parameter values of Table 1", SHIM),
    // 5.1 Image essence
    c(&["5.1.1", "5.1.1"], Shall, "Image essence consists of image frames, each a rectangular pixel array", &["FrameNotOneCodestream"]),
    c(&["5.1.2", "5.1.2"], Shall, "Image frames fit a combination of characteristics of Table 2", &["ImageCharacteristics"]),
    na(&["5.1.3.2.1", "5.1.3.2.1"], Shall, "Implementations support progressive and interlaced frames", READERS),
    nm(&["5.1.3.2.2", "5.1.3.2.2"], Shall, "A progressive frame is one complete frame, scanned left to right and top to bottom", SCAN),
    nm(&["5.1.3.2.3", "5.1.3.2.3"], Shall, "An interlaced frame is a pair of fields, first then second", SCAN),
    nm(&["5.1.3.2.3", "5.1.3.2.3"], Shall, "The lines of each field have twice the vertical sampling pitch of the frame", SCAN),
    nm(&["5.1.3.2.3", "5.1.3.2.3"], Shall, "Second-field lines are displaced by one pitch and delayed by half a frame time", SCAN),
    na(&["5.1.3.3", "5.1.3.3"], Shall, "Frame width and height are integers", INTEGER),
    nc(&["5.1.3.3", "5.1.3.3"], Shall, "Interlaced frames have an even number of lines", J2K),
    na(&["5.1.3.4", "5.1.3.4"], Shall, "With interlaced frames the field rate is twice the frame rate", DEF),
    na(&["5.1.3.5", "5.1.3.5"], Shall, "Implementations support R'G'B' and Y'C'BC'R components", READERS),
    na(&["5.1.3.6", "5.1.3.6"], Shall, "Implementations support integer component values of the pixel bit depth", READERS),
    na(&["5.1.3.7", "5.1.3.7"], Shall, "Implementations support the colorimetry systems of Table 3", READERS),
    na(&["5.1.3.8", "5.1.3.8"], Shall, "Implementations support the quantization systems of Table 4", READERS),
    nc(&["5.1.3.9", "5.1.3.9"], Shall, "In 4:4:4 sampling each component is sampled at every pixel", J2K),
    nc(&["5.1.3.9", "5.1.3.9"], Shall, "In 4:2:2 sampling C'B and C'R are halved horizontally, co-sited with even Y' samples", J2K),
    nm(&["5.1.3.10", "5.1.3.10"], Shall, "The two images of a stereoscopic pair are coincident in time", STEREO_TIME),
    c(&["5.1.4.1", "5.1.4.1"], Shall, "Each frame (progressive) or field (interlaced) is one codestream", &["FrameNotOneCodestream"]),
    nc(&["5.1.4.1", "5.1.4.1"], Shall, "The JPEG 2000 profile and level are one of Table 5", "not checked: the profiles are those of ISO/IEC 15444-1:2004/Amd 3, which this edition cites; its text is in the spec texts as its free twin ITU-T T.800, folded into the 11/2015 edition (Rsiz in Table A.10, the Broadcast Contribution profiles and levels in Tables A.48 to A.50). Checking it would take reading the profile and Mainlevel from the Rsiz of each codestream and comparing them with Table 5, and the codestream restrictions of Table A.48, as CodestreamProfileNotListed and CodestreamProfileConstraints of ST 2067-21 do from 2020 on; the table is read as the profiles a file is expected to use, as the ST 2067-21 tables from 2020 on"),
    nc(&["5.1.4.2", "5.1.4.2"], Shall, "Codestream components are ordered as Table 6 gives", J2K),
    // 6.1 Image Track Files
    sum(&["6.1.1", "6.1.1"], Shall, "Image Track Files contain image essence that conforms to Clause 5", &["5"]),
    part(&["6.1.2", "6.1.2"], Shall, "Image Track Files conform to ST 422", "the Picture Essence Coding is checked to be JPEG 2000, and the JPEG 2000 sub-descriptor of the Track File against the main header of the codestream of each frame; the essence container and the wrapping of the codestreams are not checked against ST 422", &["J2KRequired", "CodestreamSubDescriptorMismatch"]),
    nc(&["6.1.2", "6.1.2"], Shall, "Progressive essence is wrapped in ST 422 mode P1 (frame wrapping)", WRAP),
    nc(&["6.1.2", "6.1.2"], Shall, "Interlaced essence is wrapped in ST 422 mode I1 (one field per KLV element)", WRAP),
    nc(&["6.1.2", "6.1.2"], Shall, "The Top-Level File Package references a CDCI descriptor (Y'C'BC'R) or an RGBA descriptor (R'G'B')", DESCRIPTOR_KIND),
    // Table 7
    na(&["6.1.2.1.1", "6.1.2.1.1"], Shall, "Table 7 items marked 'shall be ignored' are ignored by readers", READERS),
    c(&["6.1.2.1.1", "6.1.2.1.1"], ShallNot, "Table 7: StoredF2Offset is not present", &["StoredF2Offset"]),
    c(&["6.1.2.1.1", "6.1.2.1.1"], Shall, "Table 7: SampledWidth is absent or equals StoredWidth", &["SampledWidth"]),
    c(&["6.1.2.1.1", "6.1.2.1.1"], Shall, "Table 7: SampledHeight is absent or equals StoredHeight", &["SampledHeight"]),
    c(&["6.1.2.1.1", "6.1.2.1.1"], Shall, "Table 7: SampledXOffset is absent or 0", &["SampledXOffset"]),
    c(&["6.1.2.1.1", "6.1.2.1.1"], Shall, "Table 7: SampledYOffset is absent or 0", &["SampledYOffset"]),
    c(&["6.1.2.1.1", "6.1.2.1.1"], Shall, "Table 7: DisplayF2Offset is present", &["DisplayF2Offset"]),
    c(&["6.1.2.1.1", "6.1.2.1.1"], ShallNot, "Table 7: AlphaTransparency is not present", &["AlphaTransparency"]),
    c(&["6.1.2.1.1", "6.1.2.1.1"], Shall, "Table 7: TransferCharacteristic is present", &["TransferCharacteristicMissing"]),
    c(&["6.1.2.1.1", "6.1.2.1.1"], ShallNot, "Table 7: ImageAlignmentOffset is not present", &["ImageAlignmentOffset"]),
    c(&["6.1.2.1.1", "6.1.2.1.1"], ShallNot, "Table 7: ImageStartOffset is not present", &["ImageStartOffset"]),
    c(&["6.1.2.1.1", "6.1.2.1.1"], ShallNot, "Table 7: ImageEndOffset is not present", &["ImageEndOffset"]),
    c(&["6.1.2.1.1", "6.1.2.1.1"], Shall, "Table 7: FieldDominance is present for interlaced and absent for progressive images", &["FieldDominance"]),
    c(&["6.1.2.1.1", "6.1.2.1.1"], Shall, "Table 7: Picture Essence Coding is present", &["RequiredPictureCompression"]),
    c(&["6.1.2.1.1", "6.1.2.1.1"], Shall, "Table 7: CodingEquations is present for Y'C'BC'R images", &["CodingEquationsMissing"]),
    c(&["6.1.2.1.1", "6.1.2.1.1"], Shall, "Table 7: ColorPrimaries is present", &["ColorPrimariesMissing"]),
    part(&["6.1.2.1.2", "6.1.2.1.2"], Shall, "StoredWidth and StoredHeight follow Table 8 (the field height for interlaced images)", J2K_COPY, &["StoredSize"]),
    nm(&["6.1.2.1.3", "6.1.2.1.3"], Shall, "Aspect Ratio is the width to height ratio the Display Rectangle is meant to be shown at", MEANING),
    c(&["6.1.2.1.4", "6.1.2.1.4"], Shall, "Frame Layout is 00h for progressive and 01h for interlaced images", &["FrameLayout"]),
    c(&["6.1.2.1.5", "6.1.2.1.5"], Shall, "Transfer Characteristic is the BT.709 label with COLOR.1, COLOR.2 and COLOR.3", &["TransferCharacteristic"]),
    c(&["6.1.2.1.6", "6.1.2.1.6"], Shall, "Coding Equations are BT.601 with COLOR.1 and COLOR.2, BT.709 with COLOR.3", &["CodingEquations"]),
    c(&["6.1.2.1.7", "6.1.2.1.7"], Shall, "Color Primaries are the label of the COLOR system used", &["ColorPrimaries"]),
    part(&["6.1.2.1.8", "6.1.2.1.8"], Shall, "Picture Essence Coding reflects the JPEG 2000 profile and level used", "a JPEG 2000 label that names no profile or level is reported; whether the label matches the codestream's Rsiz is not checked: ISO/IEC 15444-1:2004/Amd 3, which this edition cites, is in the spec texts as ITU-T T.800 (11/2015), and checking it would take mapping each Broadcast Contribution label to the profile and Mainlevel the Rsiz gives (Table A.10), as PictureEssenceCodingRsiz of ST 2067-21 does from 2020 on", &["PictureEssenceCoding"]),
    na(&["6.1.2.1.9", "6.1.2.1.9"], Shall, "An empty Alternative Center Cuts item is ignored", READERS),
    // Table 9
    c(&["6.1.2.2.1", "6.1.2.2.1"], Shall, "Table 9: ComponentMaxRef is present", &["ComponentMaxRef"]),
    c(&["6.1.2.2.1", "6.1.2.2.1"], Shall, "Table 9: ComponentMinRef is present", &["ComponentMinRef"]),
    c(&["6.1.2.2.1", "6.1.2.2.1"], ShallNot, "Table 9: AlphaMaxRef is not present", &["AlphaMaxRef"]),
    c(&["6.1.2.2.1", "6.1.2.2.1"], ShallNot, "Table 9: AlphaMinRef is not present", &["AlphaMinRef"]),
    c(&["6.1.2.2.1", "6.1.2.2.1"], Shall, "Table 9: ScanningDirection is present and 00h", &["ScanningDirection"]),
    na(&["6.1.2.2.1", "6.1.2.2.1"], Shall, "Table 9: PixelLayout is ignored", READERS),
    c(&["6.1.2.2.1", "6.1.2.2.1"], ShallNot, "Table 9: Palette is not present", &["Palette"]),
    c(&["6.1.2.2.1", "6.1.2.2.1"], ShallNot, "Table 9: PaletteLayout is not present", &["PaletteLayout"]),
    c(&["6.1.2.2.2", "6.1.2.2.2"], Shall, "ComponentMaxRef and ComponentMinRef follow Table 10", &["ComponentRefValues"]),
    // Table 11
    c(&["6.1.2.3.1", "6.1.2.3.1"], Shall, "Table 11: ComponentDepth is present and equals the pixel bit depth", &["ComponentDepth", "ComponentDepthValue"]),
    c(&["6.1.2.3.1", "6.1.2.3.1"], Shall, "Table 11: VerticalSubsampling is 01h", &["VerticalSubsampling"]),
    c(&["6.1.2.3.1", "6.1.2.3.1"], Shall, "Table 11: ColorSiting is present and 00h", &["ColorSiting"]),
    c(&["6.1.2.3.1", "6.1.2.3.1"], ShallNot, "Table 11: ReversedByteOrder is not present", &["ReversedByteOrder"]),
    c(&["6.1.2.3.1", "6.1.2.3.1"], ShallNot, "Table 11: PaddingBits is not present", &["PaddingBits"]),
    c(&["6.1.2.3.1", "6.1.2.3.1"], ShallNot, "Table 11: AlphaSampleDepth is not present", &["AlphaSampleDepth"]),
    c(&["6.1.2.3.1", "6.1.2.3.1"], Shall, "Table 11: BlackRefLevel is present", &["RefLevelMissing"]),
    c(&["6.1.2.3.1", "6.1.2.3.1"], Shall, "Table 11: WhiteRefLevel is present", &["RefLevelMissing"]),
    c(&["6.1.2.3.1", "6.1.2.3.1"], Shall, "Table 11: ColorRange is present", &["RefLevelMissing"]),
    c(&["6.1.2.3.2", "6.1.2.3.2"], Shall, "HorizontalSubsampling is 01h for 4:4:4 and 02h for 4:2:2", &["HorizontalSubsampling"]),
    c(&["6.1.2.3.3", "6.1.2.3.3"], Shall, "BlackRefLevel, WhiteRefLevel and ColorRange follow Table 12", &["BlackRefLevel", "WhiteRefLevel", "ColorRange"]),
    // 6.1.2.4 JPEG 2000 Picture Sub Descriptor
    part(&["6.1.2.4.1", "6.1.2.4.1"], Shall, "The Top-Level File Package references a JPEG 2000 Picture Sub Descriptor", CPL_COPY, &["Jpeg2000SubDescriptor"]),
    c(&["6.1.2.4.1", "6.1.2.4.1"], Shall, "Table 13: Coding Style is present", &["CodingStyle"]),
    c(&["6.1.2.4.1", "6.1.2.4.1"], Shall, "Table 13: J2CLayout is present", &["J2CLayout"]),
    nc(&["6.1.2.4.2", ""], Shall, "The 'PixelLayout' item is { 'R', x, 'G', x, 'B', x, 0, ... } or { 'Y', x, 'U', x, 'V', x, 0, ... }", "this edition puts the PixelLayout item under the J2CLayout heading, so it is unclear which item is meant; not checked"),
    c(&["", "6.1.2.4.2"], Shall, "J2CLayout is { 'R', x, 'G', x, 'B', x, 0, ... } or { 'Y', x, 'U', x, 'V', x, 0, ... }, x the pixel bit depth", &["J2CLayoutValue"]),
    // 7 Composition
    c(&["7.1", "7.1"], Shall, "ApplicationIdentification includes the value of Table 14", &["ApplicationIdentification", "AppIdMismatch"]),
    c(&["7.2.1", "7.2.1"], Shall, "Image characteristics and the JPEG 2000 profile and level stay the same within a composition", &["HomogeneousImageEssence"]),
    sum(&["7.3.1", "7.3.1"], Shall, "Image Track Files referenced by the Main Image Virtual Track conform to 6.1", &["6.1"]),
    c(&["7.4", "7.4"], Shall, "With a non-integer number of audio samples per edit unit, Segment durations are multiples of 5 edit units", &["SegmentDurationMultiple"]),
];

pub(crate) static UNCOUNTED: &[Uncounted] = &[];
