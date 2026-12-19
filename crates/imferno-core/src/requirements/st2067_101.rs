//! Requirements of SMPTE ST 2067-101 (Output Profile List — Common Image
//! Definitions and Macros), editions 2014 and 2018 (clause per edition,
//! in that order).
//!
//! The schema check validates each macro against the schema of its
//! edition (its Table); the OPL checks also check its elements, with a rule
//! of their own per macro.

use super::ReqStrength::{Shall, Should};
use super::{c, na, nm, nm_part, part, Entry, Uncounted};
use super::{DEF, FREE_TEXT, PROCESS, SPECS};

/// The schema rules of the Pixel Decoder (Table 2) and its OPL check.
const DECODER: &[&str] = &[
    "PixelDecoderTypeElementMissing",
    "PixelDecoderTypeUnexpectedElement",
    "PixelDecoderTypeValueInvalid",
    "PixelDecoderTypeUnexpectedAttribute",
    "PixelDecoderInputImageSequenceElementMissing",
    "PixelDecoderInputImageSequenceUnexpectedElement",
    "PixelDecoderInputImageSequenceUnexpectedAttribute",
    "PixelDecoderOutputReferenceImageSequenceUnexpectedElement",
    "PixelDecoderOutputReferenceImageSequenceUnexpectedAttribute",
    "PixelDecoderStructure",
];
/// The schema rules of the Pixel Encoder (Table 3) and its OPL check.
const ENCODER: &[&str] = &[
    "PixelEncoderTypeElementMissing",
    "PixelEncoderTypeUnexpectedElement",
    "PixelEncoderTypeValueInvalid",
    "PixelEncoderTypeUnexpectedAttribute",
    "PixelEncoderInputReferenceImageSequenceElementMissing",
    "PixelEncoderInputReferenceImageSequenceUnexpectedElement",
    "PixelEncoderInputReferenceImageSequenceUnexpectedAttribute",
    "PixelEncoderOutputImageSequenceElementMissing",
    "PixelEncoderOutputImageSequenceUnexpectedElement",
    "PixelEncoderOutputImageSequenceUnexpectedAttribute",
    "PixelEncoderStructure",
];
/// The schema rules of the Image Crop (Table 4, with the types of Table 5)
/// and its OPL check.
const CROP: &[&str] = &[
    "ImageCropMacroTypeElementMissing",
    "ImageCropMacroTypeUnexpectedElement",
    "ImageCropMacroTypeValueInvalid",
    "ImageCropMacroTypeUnexpectedAttribute",
    "ImageCropInputImageSequenceElementMissing",
    "ImageCropInputImageSequenceUnexpectedElement",
    "ImageCropInputImageSequenceValueInvalid",
    "ImageCropInputImageSequenceUnexpectedAttribute",
    "ImageCropOutputImageSequenceElementMissing",
    "ImageCropOutputImageSequenceUnexpectedElement",
    "ImageCropOutputImageSequenceUnexpectedAttribute",
    "RectanglePaddingTypeUnexpectedElement",
    "RectanglePaddingTypeValueInvalid",
    "RectanglePaddingTypeUnexpectedAttribute",
    "ImageCropStructure",
];
/// The schema rules of the Image Scale (Table 6) of the 2014 edition and
/// its OPL check.
const SCALE_2014: &[&str] = &[
    "ImageScaleMacroTypeElementMissing",
    "ImageScaleMacroTypeUnexpectedElement",
    "ImageScaleMacroTypeValueInvalid",
    "ImageScaleMacroTypeUnexpectedAttribute",
    "ImageScaleInputImageSequenceElementMissing",
    "ImageScaleInputImageSequenceUnexpectedElement",
    "ImageScaleInputImageSequenceUnexpectedAttribute",
    "ImageScaleOutputImageSequenceElementMissing",
    "ImageScaleOutputImageSequenceUnexpectedElement",
    "ImageScaleOutputImageSequenceValueInvalid",
    "ImageScaleOutputImageSequenceUnexpectedAttribute",
    "ScalingAlgorithmTypeUnexpectedElement",
    "ScalingAlgorithmTypeUnexpectedAttribute",
    "ImageScaleStructure",
];
/// The schema rules of the Image Scale (Table 6) of the 2018 edition, whose
/// input and output elements are named InputReferenceImageSequence and
/// OutputReferenceImageSequence, and its OPL check.
const SCALE_2018: &[&str] = &[
    "ImageScaleMacroTypeElementMissing",
    "ImageScaleMacroTypeUnexpectedElement",
    "ImageScaleMacroTypeValueInvalid",
    "ImageScaleMacroTypeUnexpectedAttribute",
    "ScalingAlgorithmTypeUnexpectedElement",
    "ScalingAlgorithmTypeUnexpectedAttribute",
    "ImageScaleInputReferenceImageSequenceElementMissing",
    "ImageScaleInputReferenceImageSequenceUnexpectedElement",
    "ImageScaleInputReferenceImageSequenceUnexpectedAttribute",
    "ImageScaleOutputReferenceImageSequenceElementMissing",
    "ImageScaleOutputReferenceImageSequenceUnexpectedElement",
    "ImageScaleOutputReferenceImageSequenceValueInvalid",
    "ImageScaleOutputReferenceImageSequenceUnexpectedAttribute",
    "ImageScaleStructure",
];
/// The schema rules of LanczosType (Table A.1) and the OPL check of the
/// Image Scale, which reads parameterA.
const LANCZOS: &[&str] = &[
    "LanczosTypeUnexpectedElement",
    "LanczosTypeValueInvalid",
    "LanczosTypeUnexpectedAttribute",
    "ImageScaleStructure",
];
/// An input Handle of an image macro.
const INPUT_HANDLE: &str = "that the Handle is a relative path naming something in the OPL or its CPL is checked; that what it names is an image sequence (an image Virtual Track or the output of an image macro) is not";
/// The Handle rules of ST 2067-100.
const HANDLE_RULES: &[&str] = &[
    "ST2067-100/HandleNotRelativePath",
    "ST2067-100/HandleUnresolved",
];
/// A Pixel Color Scheme of another specification.
const OTHER_SCHEME: &str = "a scheme outside ST 2067-102 is defined by another specification, not by the files, so whether a URI or type of another namespace names one cannot be decided from them";
/// The Handle of an output.
const OUTPUT: &str = "defines the Handle of the macro's output";

pub(crate) static ENTRIES: &[Entry] = &[
    // 4 XML Schema Definitions
    na(&["4", "4"], Shall, "This clause applies wherever a structure is given as a schema", DEF),
    na(&["4", "4"], Shall, "The prose takes precedence over the schema", DEF),
    na(&["4", "4"], Shall, "Changed schemas or semantics use another target namespace, and no two schemas share one", SPECS),
    // 5 Reference Image
    na(&["5", "5"], Shall, "A reference image sequence is an ordered sequence of rectangular pixel arrays", DEF),
    na(&["5", "5"], Shall, "Each pixel of a reference image is four IEEE 754 binary32 values", DEF),
    na(&["5", "5"], Should, "Mappings to the Reference Image put the color components in P1 to P3 and alpha in P4", PROCESS),
    // 6 Pixel Color Schemes
    na(&["6", "6"], Shall, "A Pixel Color Scheme specifies its URI, its mappings to and from the Reference Image and its pixel type", SPECS),
    // 7 Pixel Decoder Macro
    c(&["7.1", "7.1"], Shall, "A Pixel Decoder Macro has the type PixelDecoderType of Table 2", DECODER),
    part(&["7.1.1.1", "7.1.1.1"], Shall, "The input Handle of a Pixel Decoder is a Handle that identifies the input image sequence", INPUT_HANDLE, HANDLE_RULES),
    nm(&["7.1.1.2", "7.1.1.2"], Shall, "The input Annotation of a Pixel Decoder describes the input images", FREE_TEXT),
    nm(&["7.1.2", "7.1.2"], Shall, "The output Annotation of a Pixel Decoder describes the output images", FREE_TEXT),
    na(&["7.2", "7.2"], Shall, "A Pixel Decoder turns each input image, in order, into a reference image of the same size", PROCESS),
    na(&["7.2", "7.2"], Shall, "A Pixel Decoder maps each pixel by the Pixel Color Scheme of the input", PROCESS),
    na(&["7.3", "7.3"], Shall, "The output of a Pixel Decoder is images", OUTPUT),
    // 8 Pixel Encoder Macro
    c(&["8.1", "8.1"], Shall, "A Pixel Encoder Macro has the type PixelEncoderType of Table 3", ENCODER),
    part(&["8.1.1.1", "8.1.1.1"], Shall, "The input Handle of a Pixel Encoder is a Handle that references a sequence of Reference Images", "that the Handle is a relative path naming something in the OPL or its CPL is checked; that what it names is a sequence of Reference Images (the output of a Pixel Decoder, for example) is not", HANDLE_RULES),
    nm(&["8.1.1.2", "8.1.1.2"], Shall, "The input Annotation of a Pixel Encoder describes the input images", FREE_TEXT),
    nm(&["8.1.2.1", "8.1.2.1"], Shall, "The output Annotation of a Pixel Encoder describes the output images", FREE_TEXT),
    nm_part(&["8.1.2.2", "8.1.2.2"], Shall, "ColorEncoding is the URI of a Pixel Color Scheme", OTHER_SCHEME, &["ColorEncodingUnknown"]),
    na(&["8.2", "8.2"], Shall, "A Pixel Encoder turns each reference image, in order, into an image of the same size", PROCESS),
    na(&["8.2", "8.2"], Shall, "A Pixel Encoder maps each pixel by the scheme ColorEncoding names", PROCESS),
    na(&["8.3", "8.3"], Shall, "The output of a Pixel Encoder is images", OUTPUT),
    // 9 Image Crop Macro
    part(&["9.1", "9.1"], Shall, "An Image Crop Macro has the type ImageCropMacroType of Table 4", "a FillColor whose xsi:type is a type of another specification is checked to derive from ColorEncodingType only in builds with the patched uppsala, not in the imferno-core crate from crates.io", CROP),
    nm(&["9.2.1.1", "9.2.1.1"], Shall, "The input Annotation of an Image Crop describes the input images", FREE_TEXT),
    part(&["9.2.1.2", "9.2.1.2"], Shall, "The input Handle of an Image Crop is a Handle that references the input images", INPUT_HANDLE, HANDLE_RULES),
    nm(&["9.2.4.1", "9.2.4.1"], Shall, "The output Annotation of an Image Crop describes the output images", FREE_TEXT),
    nm_part(&["9.2.4.3", "9.2.4.3"], Shall, "FillColor corresponds to a Pixel Color Scheme", OTHER_SCHEME, &["FillColorUnknown"]),
    na(&["9.3", "9.3"], Shall, "An Image Crop turns each input image, in order, into one output image as listed", PROCESS),
    na(&["9.3", "9.3"], Shall, "An Image Crop copies the Source Rectangle unchanged to the Destination Rectangle", PROCESS),
    na(&["9.3", "9.3"], Shall, "The Source Rectangle is the ReferenceRectangle inset by Inset", DEF),
    na(&["9.3", "9.3"], Shall, "The Destination Rectangle has the size of the Source Rectangle", DEF),
    na(&["9.3", "9.3"], Shall, "The stored, sampled and display rectangles of the output are the Destination Rectangle padded by Padding", DEF),
    na(&["9.3", "9.3"], Shall, "The active rectangle of the output is the Destination Rectangle", DEF),
    na(&["9.3", "9.3"], Shall, "Output pixels outside the Destination Rectangle are set to FillColor", PROCESS),
    na(&["9.3", "9.3"], Shall, "Other characteristics of an output image are those of its input image", PROCESS),
    na(&["9.4", "9.4"], Shall, "The output of an Image Crop is images", OUTPUT),
    // 10 Image Scale Macro
    part(&["10.1", ""], Shall, "An Image Scale Macro has the type ImageScaleMacroType of Table 6", "the Algorithm is checked when it is Lanczos; one of another specification is not", SCALE_2014),
    part(&["", "10.1"], Shall, "An Image Scale Macro has the type ImageScaleMacroType of Table 6", "the Algorithm is checked when it is Lanczos; one of another specification is not", SCALE_2018),
    part(&["10.1.1.1", "10.1.1.1"], Shall, "The input Handle of an Image Scale identifies a sequence of input reference images", "that the Handle is a relative path naming something in the OPL or its CPL is checked; that what it names is reference images (such as the output of a Pixel Decoder) is not", HANDLE_RULES),
    nm(&["10.1.1.2", "10.1.1.2"], Shall, "The input Annotation of an Image Scale describes its input (reference) images", FREE_TEXT),
    nm(&["10.1.2.1", "10.1.2.1"], Shall, "The output Annotation of an Image Scale describes its output (reference) images", FREE_TEXT),
    na(&["10.1.2.4", "10.1.2.4"], Shall, "BoundaryCondition sets the pixel values outside the input image as Table 7 gives them", DEF),
    na(&["10.2", "10.2"], Shall, "An Image Scale turns each input image, in order, into one image of the output Width and Height", PROCESS),
    na(&["10.2", "10.2"], Shall, "The type of Algorithm sets the scaling algorithm", DEF),
    na(&["10.3", "10.3"], Shall, "The output of an Image Scale is images", OUTPUT),
    // Annex A Lanczos Scaling
    c(&["A", "A"], Shall, "LanczosType is as Table A.1 defines it", LANCZOS),
    na(&["A", "A"], Shall, "The Lanczos parameter a is the value of parameterA", DEF),
    na(&["A", "A"], Shall, "The output pixels are the Lanczos-weighted sums of the input pixels", PROCESS),
];

pub(crate) static UNCOUNTED: &[Uncounted] = &[];
