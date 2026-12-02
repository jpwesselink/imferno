//! Requirements of SMPTE ST 2065-5:2016 (Mapping ACES Image Sequences into
//! the MXF Generic Container), the edition ST 2067-50:2018 §5.2 makes
//! apply to the Image Track Files of Application #5.
//!
//! Most descriptor constraints are checked by ST 2067-50 rules on the CPL
//! copy of the Image Track File's descriptor (ST 2067-2:2016 §6.8 requires
//! the whole File Descriptor there); those rules run on Application #5
//! compositions, the only ones that use ACES.

use super::ReqStrength::{Shall, ShallNot};
use super::ESSENCE;
use super::{c, nc, part, Entry, Uncounted};

const NOT_ALLOWED: &[&str] = &["ST2067-50/DescriptorItemNotAllowed"];
const SAMPLED: &[&str] = &["ST2067-50/SampledArea"];
const CHANNELS: &str = "the layout is checked to be one of the two; whether it matches the channels of the ACES images needs the images to be read, which imferno does not do";

pub(crate) static ENTRIES: &[Entry] = &[
    // 5 Essence Container Constraints
    part(&["5"], Shall, "The essence container conforms to ST 379-2", "the ContainerConstraintsSubDescriptor ST 379-2 requires is checked; the other ST 379-2 constraints are not", &["ST2067-50/ContainerConstraintsSubDescriptorMissing"]),
    // 6 Homogeneous Essence
    nc(&["6"], Shall, "The ACES header attributes of Table 1 are the same in every image", ESSENCE),
    part(&["6"], Shall, "Every ACES image has the same size in bytes", "checked on frame-wrapped files, where each image is one essence element; in a clip-wrapped file imferno does not split the element into images", &["ImageSizeNotConstant"]),
    // 7 Key and Value Coding
    c(&["7.1"], Shall, "The picture element key is the frame-wrapped (Table 2) or clip-wrapped (Table 3) ACES key", &["PictureElementKey"]),
    nc(&["7.2.1"], Shall, "A frame-wrapped element value is one ACES image", ESSENCE),
    nc(&["7.2.2"], Shall, "A clip-wrapped element value is one or more ACES images, one after the other", ESSENCE),
    nc(&["7.2.2"], Shall, "Each image of a clip-wrapped sequence has every part of the ACES file layout", ESSENCE),
    // 8 SMPTE Label Values
    part(&["8.1"], Shall, "The essence container label is that of Table 5 or Table 6", "checked on the CPL copy of the File Descriptor, where Application #5 allows the frame-wrapped label only; the labels of the partition packs and the Preface are not compared with it", &["ST2067-50/EssenceContainer"]),
    c(&["8.2"], Shall, "The picture essence coding label is that of Table 8 or Table 9", &["ST2067-50/PictureEssenceCoding"]),
    // 9 Application Issues
    nc(&["9.2"], Shall, "Each ACES image lies within one partition", "imferno does not locate the images of a clip-wrapped file; in a frame-wrapped file each image is one essence element, but whether it ends before the next partition is not checked"),
    // 10 Essence Descriptors
    c(&["10.1"], Shall, "The top-level file package references an RGBA Picture Essence Descriptor", &["ST2067-50/ImageDescriptorNotRgba"]),
    c(&["10.2"], ShallNot, "Table 10: no Signal Standard", NOT_ALLOWED),
    c(&["10.2"], Shall, "Table 10: Frame Layout is 00h (full frame)", &["ST2067-50/FrameLayout"]),
    c(&["10.2"], ShallNot, "Table 10: no StoredF2Offset", NOT_ALLOWED),
    c(&["10.2"], Shall, "Table 10: Sampled Width is absent or equals Stored Width", SAMPLED),
    c(&["10.2"], Shall, "Table 10: Sampled Height is absent or equals Stored Height", SAMPLED),
    c(&["10.2"], Shall, "Table 10: SampledXOffset is absent or 0", SAMPLED),
    c(&["10.2"], Shall, "Table 10: SampledYOffset is absent or 0", SAMPLED),
    c(&["10.2"], ShallNot, "Table 10: no DisplayF2Offset", NOT_ALLOWED),
    c(&["10.2"], ShallNot, "Table 10: no Active Format Descriptor", NOT_ALLOWED),
    c(&["10.2"], Shall, "Table 10: Video Line Map is present and {0, 0}", &["ST2067-50/VideoLineMap"]),
    c(&["10.2"], ShallNot, "Table 10: no Alpha Transparency", NOT_ALLOWED),
    c(&["10.2"], Shall, "Table 10: Transfer Characteristic is present", &["ST2067-50/TransferCharacteristic"]),
    c(&["10.2"], ShallNot, "Table 10: no Image Alignment Offset", NOT_ALLOWED),
    c(&["10.2"], ShallNot, "Table 10: no Image Start Offset", NOT_ALLOWED),
    c(&["10.2"], ShallNot, "Table 10: no Image End Offset", NOT_ALLOWED),
    c(&["10.2"], ShallNot, "Table 10: no FieldDominance", NOT_ALLOWED),
    c(&["10.2"], Shall, "Table 10: Picture Essence Coding is present", &["ST2067-50/PictureEssenceCoding"]),
    c(&["10.2"], ShallNot, "Table 10: no Coding Equations", NOT_ALLOWED),
    c(&["10.2"], Shall, "Table 10: Color Primaries is present", &["ST2067-50/ColorPrimaries"]),
    nc(&["10.2.1"], Shall, "Sample Rate is the edit rate of the material", "the descriptor's Sample Rate is not compared with the edit rate of the essence track"),
    nc(&["10.2.2"], Shall, "Stored Width and Height follow the ACES dataWindow (Table 11)", ESSENCE),
    nc(&["10.2.3"], Shall, "The Display items follow the ACES displayWindow and dataWindow (Table 12)", ESSENCE),
    nc(&["10.2.4"], Shall, "Aspect Ratio follows the ACES displayWindow and pixelAspectRatio (Table 13)", ESSENCE),
    c(&["10.2.5"], Shall, "Transfer Characteristic is the linear label of Table 14", &["ST2067-50/TransferCharacteristic"]),
    c(&["10.2.6"], Shall, "Color Primaries is the ACES label of Table 15", &["ST2067-50/ColorPrimaries"]),
    c(&["10.3"], ShallNot, "Table 16: no Component Max Ref", NOT_ALLOWED),
    c(&["10.3"], ShallNot, "Table 16: no Component Min Ref", NOT_ALLOWED),
    c(&["10.3"], ShallNot, "Table 16: no Alpha Max Ref", NOT_ALLOWED),
    c(&["10.3"], ShallNot, "Table 16: no Alpha Min Ref", NOT_ALLOWED),
    c(&["10.3"], Shall, "Table 16: ScanningDirection is present and 00h", &["ST2067-50/ScanningDirection"]),
    c(&["10.3"], ShallNot, "Table 16: no Palette", NOT_ALLOWED),
    c(&["10.3"], ShallNot, "Table 16: no PaletteLayout", NOT_ALLOWED),
    part(&["10.3.1"], Shall, "Images with channels B, G, R have the PixelLayout B, G, R in half float", CHANNELS, &["ST2067-50/PixelLayout"]),
    part(&["10.3.1"], Shall, "Images with channels A, B, G, R have the PixelLayout A, B, G, R in half float", CHANNELS, &["ST2067-50/PixelLayout"]),
];

pub(crate) static UNCOUNTED: &[Uncounted] = &[];
