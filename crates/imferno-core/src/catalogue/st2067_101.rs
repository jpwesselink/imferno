//! Rule table: SMPTE ST 2067-101 (Output Profile List — Common Image
//! Definitions and Macros).
//!
//! The edition of a macro follows from its namespace: the 2014 edition uses
//! `http://www.smpte-ra.org/schemas/2067-101/2014/…`, the 2018 edition
//! `http://www.smpte-ra.org/ns/2067-101/2018/…`. The schema check validates
//! each macro against the schema of its edition (the schema rules of this
//! spec, in `catalogue::xsd_named`); the structure rules here check its
//! elements as the OPL checks read them.
//! Every row checked against the text of its edition.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::Shall;
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::Category;

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2067-101 (OPL common image macros) imferno knows.
    pub enum St2067_101Edition for Spec::St2067_101 {
        V2014 => "2014",
        V2018 => "2018",
    }
}

type E = St2067_101Edition;

const STRUCTURE: &str = "The elements of the Table as the OPL checks read them: each required element present once, the enumerated and integer values within their types; not their order. The schema check reports the same faults, and the order, as rules of the macro's schema.";

/// A Pixel Decoder Macro does not follow Table 2 (§7.1).
pub static PixelDecoderStructure: Rule<E> = Rule {
    name: "PixelDecoderStructure",
    category: Category::Structure,
    description: "A Pixel Decoder Macro shall be a Macro of type PixelDecoderType as specified in Table 2: an InputImageSequence with a Handle, and an OutputReferenceImageSequence (§7.1).",
    example: Some("A PixelDecoderType macro whose InputImageSequence has no Handle."),
    editions: &[
        checked(E::V2014, "7.1", Shall).interpret(STRUCTURE, None),
        checked(E::V2018, "7.1", Shall).interpret(STRUCTURE, None),
    ],
};

/// A Pixel Encoder Macro does not follow Table 3 (§8.1).
pub static PixelEncoderStructure: Rule<E> = Rule {
    name: "PixelEncoderStructure",
    category: Category::Structure,
    description: "A Pixel Encoder Macro shall be a Macro of type PixelEncoderType as specified in Table 3: an InputReferenceImageSequence with a Handle, and an OutputImageSequence with a ColorEncoding (§8.1).",
    example: Some("A PixelEncoderType macro whose OutputImageSequence has no ColorEncoding."),
    editions: &[
        checked(E::V2014, "8.1", Shall).interpret(ENCODER_2014, None),
        checked(E::V2018, "8.1", Shall).interpret(STRUCTURE, None),
    ],
};

const ENCODER_2014: &str = "No schema of ST 2067-101 is vendored, so the elements of the Table are checked here: each required element present once, the enumerated and integer values within their types. The order of the elements is not checked. The heading of §8.1.2 names the output element OutputReferenceImageSequence, but Table 3 (the schema) names it OutputImageSequence; the schema element name is followed.";

/// An Image Crop Macro does not follow Table 4 (§9.1).
pub static ImageCropStructure: Rule<E> = Rule {
    name: "ImageCropStructure",
    category: Category::Structure,
    description: "An Image Crop Macro shall be a Macro of type ImageCropMacroType as specified in Table 4: an InputImageSequence with a Handle, a ReferenceRectangle (Stored, Sampled, Display or Active) and an Inset, and an OutputImageSequence with a Padding and a FillColor; inset and padding values are non-negative integers (§9.1).",
    example: Some("<ReferenceRectangle>Visible</ReferenceRectangle>"),
    editions: &[
        checked(E::V2014, "9.1", Shall).interpret(STRUCTURE, None),
        checked(E::V2018, "9.1", Shall).interpret(STRUCTURE, None),
    ],
};

/// An Image Scale Macro does not follow Table 6 (§10.1).
pub static ImageScaleStructure: Rule<E> = Rule {
    name: "ImageScaleStructure",
    category: Category::Structure,
    description: "An Image Scale Macro shall be a Macro of type ImageScaleMacroType as specified in Table 6: an input sequence with a Handle, and an output sequence with a positive Height and Width, a BoundaryCondition of null or mirror, and an Algorithm of a type derived from ScalingAlgorithmType; a Lanczos parameterA is a positive integer (§10.1).",
    example: Some("<Width>0</Width>"),
    editions: &[
        checked(E::V2014, "10.1", Shall).interpret(SCALE_2014, None),
        checked(E::V2018, "10.1", Shall).interpret(SCALE_2018, None),
    ],
};

const SCALE_2014: &str = "The 2014 edition names the input and output InputImageSequence and OutputImageSequence. No schema of ST 2067-101 is vendored, so the elements of Table 6 and of the Lanczos type (Annex A) are checked here; an Algorithm of another type is not checked.";
const SCALE_2018: &str = "The 2018 edition names the input and output InputReferenceImageSequence and OutputReferenceImageSequence. No schema of ST 2067-101 is vendored, so the elements of Table 6 and of the Lanczos type (Annex A) are checked here; an Algorithm of another type is not checked.";

/// The ColorEncoding of a Pixel Encoder is a ST 2067-102 URI that names no
/// Pixel Color Scheme (§8.1.2.2).
pub static ColorEncodingUnknown: Rule<E> = Rule {
    name: "ColorEncodingUnknown",
    category: Category::Reference,
    description: "The ColorEncoding of a Pixel Encoder Macro shall be the URI of a Pixel Color Scheme (§8.1.2.2). A URI in an ST 2067-102 namespace whose fragment names no scheme of that edition is not one.",
    example: Some("<ColorEncoding>http://www.smpte-ra.org/schemas/2067-102/2014#REC2020-RGB-10</ColorEncoding> (REC2020 schemes are not in the 2014 edition)"),
    editions: &[
        checked(E::V2014, "8.1.2.2", Shall).interpret(COLOR_ENCODING, None),
        checked(E::V2018, "8.1.2.2", Shall).interpret(COLOR_ENCODING, None),
    ],
};

const COLOR_ENCODING: &str = "Only URIs in an ST 2067-102 namespace are checked; other specifications may define Pixel Color Schemes, so any other URI is reported as not validated.";

/// The FillColor of an Image Crop Macro names no Pixel Color Scheme
/// (§9.2.4.3).
pub static FillColorUnknown: Rule<E> = Rule {
    name: "FillColorUnknown",
    category: Category::Reference,
    description: "The FillColor of an Image Crop Macro shall correspond to a Pixel Color Scheme (§9.2.4.3): its xsi:type names a concrete type derived from the abstract ColorEncodingType. A FillColor without xsi:type, with a type the ST 2067-102 edition that fits this edition does not define, or with a type derived from the ColorEncodingType of the other edition of this spec, does not.",
    example: Some("<FillColor>0 0 0</FillColor>"),
    editions: &[
        checked(E::V2014, "9.2.4.3", Shall).interpret(FILL_COLOR, None),
        checked(E::V2018, "9.2.4.3", Shall).interpret(FILL_COLOR, None),
    ],
};

const FILL_COLOR: &str = "A Pixel Color Scheme's type derives from the ColorEncodingType of this edition (Clause 6, Table 1). The types of ST 2067-102:2014 and 2017 derive from that of ST 2067-101:2014, those of ST 2067-102:2022 from that of ST 2067-101:2018 (each edition's §4 schema); so in a 2014 crop a type in the namespace 2017 and 2022 share is checked against ST 2067-102:2017, in a 2018 crop against ST 2067-102:2022, and a type of ST 2067-102:2014 in a 2018 crop does not correspond to a scheme of this edition. A type of another namespace is reported as not validated.";

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &PixelDecoderStructure,
    &PixelEncoderStructure,
    &ImageCropStructure,
    &ImageScaleStructure,
    &ColorEncodingUnknown,
    &FillColorUnknown,
];
