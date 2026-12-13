//! Requirements of SMPTE ST 2067-50:2018 (Application #5 ACES).
//!
//! §5.1 makes ST 2067-2:2016 apply and §5.2 ST 2065-5:2016; their
//! requirements are counted under those standards.

use super::ReqStrength::{Shall, ShallNot};
use super::{c, inc, na, nc, nm, nm_part, part, sum, Entry, Uncounted};
use super::{DEF, ESSENCE, FREE_TEXT, MEANING};
use crate::diagnostics::rule::Spec;

const SHIM: &str = "sets the shim parameters of ST 2067-5 for this application; nothing in the files names the shim";
const SET_KEY: &str = "the sets of the header metadata are read through the SMPTE registers by their keys; a set with another key is not recognised as this SubDescriptor, so a wrong key is not reported";
const MASTERING: &str =
    "says which display was used for mastering; no software can verify that from the files";
const MASTERING_SYNTAX: &str = "the syntax of the item (its ST 2067-21 type and value ranges) is not checked; which display was used for mastering cannot be determined from the files";
const PIXEL_SCHEMES: &str =
    "defines a Pixel Color Scheme for Output Profile Lists; nothing in the package files to check";
const ROUNDING: &str = "a requirement on converting pixel values, not on the files";

pub(crate) static ENTRIES: &[Entry] = &[
    // 5 Overall
    inc(&["5.1"], Shall, "All of ST 2067-2 applies", Spec::St2067_2, &["2016"], &[]),
    // The ST 2065-5 descriptor constraints are checked by rules of this
    // standard, on the CPL copy of the descriptor; they count under ST
    // 2065-5.
    inc(&["5.2"], Shall, "An Image Track File conforms to ST 2065-5", Spec::St2065_5, &["2016"], &[]).checked_by(&["PictureEssenceCoding", "TransferCharacteristic", "ColorPrimaries", "DescriptorItemNotAllowed", "FrameLayout", "SampledArea", "VideoLineMap", "ScanningDirection", "PixelLayout", "ContainerConstraintsSubDescriptorMissing"]),
    na(&["5.3"], Shall, "Track Files take the shim parameter values of Table 1", SHIM),
    // 6 Image Essence
    na(&["6.1"], Shall, "Image essence consists of image frames", DEF),
    nc(&["6.1"], Shall, "All image characteristics comply with ST 2065-4", ESSENCE),
    na(&["6.3.3"], Shall, "The frame rate is given in frames per second", DEF),
    c(&["6.3.3"], Shall, "The frame rate is a rational number n/d", &["FrameRate"]),
    c(&["6.3.3"], Shall, "n and d are UInt32 values greater than zero", &["FrameRate"]),
    nm(&["6.3.6"], Shall, "The RGB values are ACES tristimulus values as ST 2065-1 maps them", MEANING),
    // 7 Target Frames
    c(&["7.2"], Shall, "A Target Frame is TIFF as Annex C defines it or PNG as Annex B defines it", &["TargetFrameFileFormat"]),
    // 8 Image Track File
    sum(&["8.1"], Shall, "An Image Track File holds image essence that conforms to Clause 6", &["6"]),
    c(&["8.2.1"], Shall, "The image essence is frame-wrapped as ST 2065-5 specifies", &["EssenceContainer"]),
    c(&["8.2.1"], Shall, "A Target Frame Index names the ACES image of each Target Frame", &["TargetFrameItemsMissing", "TargetFrameIndex"]),
    c(&["8.2.1"], Shall, "At most 500 Target Frames per Image Track File", &["TargetFrameCount"]),
    part(&["8.2.1"], Shall, "Each Target Frame is an Ancillary Resource in a Generic Stream partition of its own, wrapped as ST 429-5 specifies", "the partition of each Target Frame is checked; the ST 429-5 wrapping inside it is not", &["TargetFrameStreamMissing"]),
    c(&["8.2.1"], Shall, "Each Ancillary Resource is referenced by one Target Frame SubDescriptor", &["TargetFrameSubDescriptorCount", "TargetFrameStreamMissing"]),
    c(&["8.2.1"], Shall, "The top-level file package references an RGBA Picture Essence Descriptor", &["ImageDescriptorNotRgba"]),
    na(&["8.2.4.1"], Shall, "The ACES Picture SubDescriptor is a subclass of SubDescriptor", DEF),
    nm(&["8.2.4.1"], Shall, "The ACES mastering display items describe the mastering display", MASTERING),
    c(&["8.2.4.1"], Shall, "All or none of the four ACES mastering display items are present", &["MasteringDisplayItems"]),
    nc(&["8.2.4.2"], Shall, "The set key of the ACES Picture SubDescriptor is that of Table 4", SET_KEY),
    nm(&["8.2.4.4"], Shall, "ACES Authoring Information describes the system the essence was authored with", FREE_TEXT),
    nc(&["8.2.4.5"], Shall, "ACES Mastering Display Primaries follows the ST 2067-21 Mastering Display Primaries item", MASTERING_SYNTAX),
    nc(&["8.2.4.6"], Shall, "ACES Mastering Display White Point Chromaticity follows the ST 2067-21 item", MASTERING_SYNTAX),
    nc(&["8.2.4.7"], Shall, "ACES Mastering Display Maximum Luminance follows the ST 2067-21 item", MASTERING_SYNTAX),
    nc(&["8.2.4.8"], Shall, "ACES Mastering Display Minimum Luminance follows the ST 2067-21 item", MASTERING_SYNTAX),
    na(&["8.2.5.1"], Shall, "The Target Frame SubDescriptor is a subclass of SubDescriptor", DEF),
    c(&["8.2.5.1"], Shall, "With Target Frame resources, the descriptor references as many Target Frame SubDescriptors", &["TargetFrameSubDescriptorCount"]),
    c(&["8.2.5.1"], Shall, "One Target Frame SubDescriptor per Target Frame resource", &["TargetFrameSubDescriptorCount", "TargetFrameStreamMissing"]),
    sum(&["8.2.5.1"], Shall, "The Target Frame SubDescriptor values are as Table 7 defines them", &["8.2.5.3", "8.2.5.4", "8.2.5.5", "8.2.5.6", "8.2.5.7", "8.2.5.8", "8.2.5.9", "8.2.5.10"]),
    nc(&["8.2.5.2"], Shall, "The set key of the Target Frame SubDescriptor is that of Table 6", SET_KEY),
    c(&["8.2.5.3"], Shall, "A Target Frame SubDescriptor holds the items of Table 7", &["TargetFrameItemsMissing"]),
    part(&["8.2.5.4"], Shall, "The Ancillary Resource ID is a version 5 UUID made from the SHA-1 hash of the resource in the namespace given", "the UUID version is checked; the value is not recomputed, as the text does not say how the hash is written as the UUID name", &["TargetFrameAncillaryResourceId"]),
    c(&["8.2.5.5"], Shall, "Media Type is a type/subtype media type", &["TargetFrameMediaType"]),
    c(&["8.2.5.5"], Shall, "Media Type is one of Table 8", &["TargetFrameMediaType"]),
    nm_part(&["8.2.5.6"], Shall, "Target Frame Index is the edit unit of the frame the Target Frame belongs to", "the index is checked to fall within the essence; which frame a Target Frame shows cannot be determined from the files", &["TargetFrameIndex"]),
    nm_part(&["8.2.5.6"], Shall, "The index counts from zero at the Zero Point of the material package output timeline", "the index is checked to fall within the essence; which frame a Target Frame shows cannot be determined from the files", &["TargetFrameIndex"]),
    nm_part(&["8.2.5.7"], Shall, "Target Frame Transfer Characteristic is the label of the transfer function applied to the Target Frame", "the item is checked to be present; which function was applied cannot be determined from the files", &["TargetFrameItemsMissing"]),
    na(&["8.2.5.7"], Shall, "The Gamma 2.6 label of Table 9 means the function E' = E^(1/2.6)", DEF),
    nm_part(&["8.2.5.8"], Shall, "Target Frame Color Primaries is the label of the primaries and white point of the Target Frame", "the item is checked to be present; which primaries were used cannot be determined from the files", &["TargetFrameItemsMissing"]),
    c(&["8.2.5.9"], Shall, "ACES Picture SubDescriptor Instance ID, when present, is that of an ACES Picture SubDescriptor", &["TargetFrameAcesReference"]),
    c(&["8.2.5.10"], Shall, "Viewing Environment, when present, is a label of Table 12, 13 or 14", &["TargetFrameViewingEnvironment"]),
    // 9 Composition
    c(&["9.1"], Shall, "ApplicationIdentification includes the value of Table 15", &["ApplicationIdentification"]),
    part(&["9.2"], Shall, "The image essence characteristics of 6.2 stay the same within a composition", "compared across the CPL descriptors of the Main Image Resources; what only the ACES image headers carry is not compared", &["HomogeneousImageEssence"]),
    sum(&["9.3"], Shall, "Image Track Files of Main Image Resources conform to 8.1", &["6"]),
    c(&["9.4"], Shall, "With a non-integer number of audio samples per edit unit, each Segment holds a whole number of samples", &["SegmentDuration"]),
    // Annex A Pixel Color Schemes Definition
    na(&["A"], Shall, "The XML Schema conventions apply to the schema definitions", DEF),
    na(&["A"], Shall, "The prose takes precedence over the schema", DEF),
    na(&["A"], Shall, "The schema root element is as Table 16 gives it", PIXEL_SCHEMES),
    na(&["A"], Shall, "Table 17 defines the scheme", PIXEL_SCHEMES),
    na(&["A"], Shall, "Table 18 defines the scheme", PIXEL_SCHEMES),
    na(&["A"], Shall, "Table 19 defines the scheme", PIXEL_SCHEMES),
    na(&["A"], Shall, "An ACES-RGB-float-16 pixel is as Table 20 gives it", PIXEL_SCHEMES),
    na(&["A"], Shall, "R, G and B are rounded to the nearest binary16 value", ROUNDING),
    na(&["A"], Shall, "RGB rounding is round to nearest, ties to even", ROUNDING),
    na(&["A"], Shall, "An ACES-RGBA-float-16 pixel is as Table 21 gives it", PIXEL_SCHEMES),
    na(&["A"], Shall, "R, G, B and A are rounded to the nearest binary16 value", ROUNDING),
    na(&["A"], Shall, "RGBA rounding is round to nearest, ties to even", ROUNDING),
    // Annex B Constrained PNG File Format
    part(&["B.1"], Shall, "A PNG Target Frame is mapped as ISO 15948 specifies, with these constraints", "the file is read whole up to 64 MiB (of a larger file only the first 64 MiB are checked: image data that does not end within them is not inflated, and the bytes after them are not read) and checked against ISO/IEC 15948 (the same text as the W3C PNG Second Edition): the signature, each chunk's length, type and CRC, IHDR first with valid fields, the chunk order and counts of Table 5.3, no tRNS for colour types 4 and 6, IDAT present and consecutive, IEND last with nothing after it, and the image data inflated to exactly the size IHDR gives with a valid filter type on each scanline (image data that inflates to more than 1 GiB is not checked to its end), with the constraints of Table 22, and the field values of the ancillary chunks where PNG states them as a requirement or a limit (tRNS and bKGD sample values within the bit depth by §15.2.1; at most 16 MiB of zTXt and iTXt data inflated per image); not checked: the pixels themselves", &["TargetFrameFileFormat", "TargetFrameNotPng", "TargetFramePng"]),
    c(&["B.2"], Shall, "Table 22: IHDR bit depth is 16", &["TargetFramePng"]),
    c(&["B.2"], Shall, "Table 22: IHDR colour type is 2 or 6", &["TargetFramePng"]),
    c(&["B.2"], Shall, "Table 22: IHDR interlace method is 0", &["TargetFramePng"]),
    c(&["B.2"], ShallNot, "Table 22: no PLTE chunk", &["TargetFramePng"]),
    na(&["B.2"], Shall, "Table 22: decoders ignore a cHRM chunk", super::READERS),
    c(&["B.2"], ShallNot, "Table 22: no gAMA chunk", &["TargetFramePng"]),
    c(&["B.2"], ShallNot, "Table 22: no iCCP chunk", &["TargetFramePng"]),
    c(&["B.2"], ShallNot, "Table 22: no sRGB chunk", &["TargetFramePng"]),
    // Annex C Constrained TIFF File Format
    part(&["C.1"], Shall, "A TIFF Target Frame is a full color image as ISO 12639 §7.1 specifies, with these constraints", "the header, the first image file directory and the fields of Table 23 are read; the rest of ISO 12639 is not checked", &["TargetFrameTiffHeader", "TargetFrameTiffFields"]),
    na(&["C.1"], Shall, "This standard takes precedence over ISO 12639 where they conflict", DEF),
    c(&["C.1"], Shall, "The byte order is big-endian", &["TargetFrameTiffHeader"]),
    c(&["C.1"], Shall, "Bytes 0 and 1 are MM", &["TargetFrameTiffHeader"]),
    c(&["C.1"], Shall, "The file holds only the main image, in one subfile with one image file directory", &["TargetFrameTiffHeader"]),
    c(&["C.2"], Shall, "The image file directory holds the fields of Table 23", &["TargetFrameTiffFields"]),
    c(&["C.2"], Shall, "Fields that do not depend on the image size have the values Table 23 gives", &["TargetFrameTiffFields"]),
];

pub(crate) static UNCOUNTED: &[Uncounted] = &[];
