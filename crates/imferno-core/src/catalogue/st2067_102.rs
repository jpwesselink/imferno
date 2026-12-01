//! Rule table: SMPTE ST 2067-102 (Output Profile List — Common Image Pixel
//! Color Schemes).
//!
//! The 2014 edition uses `http://www.smpte-ra.org/schemas/2067-102/2014`;
//! the 2017 and 2022 editions share `http://www.smpte-ra.org/schemas/2067-102/2017`
//! (2022 adds schemes and deprecates the two xvYCC schemes of 2017). The
//! types of 2014 and 2017 derive from the ColorEncodingType of
//! ST 2067-101:2014, those of 2022 from that of ST 2067-101:2018, so the
//! edition of a FillColor type follows from the crop macro it is in. A
//! ColorEncoding URI in the shared namespace is checked against 2022 and
//! the choice is reported.
//! Every row checked against the text of its edition.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::{Shall, Should};
use crate::diagnostics::rule::{absent, checked, AnyRule, Rule, Spec};
use crate::diagnostics::Category;

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2067-102 (OPL pixel color schemes) imferno knows.
    pub enum St2067_102Edition for Spec::St2067_102 {
        V2014 => "2014",
        V2017 => "2017",
        V2022 => "2022",
    }
}

type E = St2067_102Edition;

const RANGE: &str = "Checked on FillColor values whose xsi:type is a scheme of this edition: three integers, each within the range of the scheme's triplet type (0–255, 0–1023, 0–4095 or 0–65535). The 2017 and 2022 editions share a namespace; a type in it is taken as 2017 in a crop macro of ST 2067-101:2014 and as 2022 in one of ST 2067-101:2018, whose ColorEncodingType the types of each edition derive from.";

/// A pixel value is not a triplet within its scheme's range (§4.2).
pub static PixelValueOutOfRange: Rule<E> = Rule {
    name: "PixelValueOutOfRange",
    category: Category::Structure,
    description: "A pixel value of a Pixel Color Scheme shall be a triplet of integers within the range of the scheme's triplet type (§4.2).",
    example: Some("<FillColor xsi:type=\"cs:REC709-RGB-8-ColorEncodingType\">0 0 256</FillColor>"),
    editions: &[
        checked(E::V2014, "4.2", Shall).interpret(RANGE, None),
        checked(E::V2017, "4.2", Shall).interpret(RANGE, None),
        checked(E::V2022, "4.2", Shall).interpret(RANGE, None),
    ],
};

/// A deprecated xvYCC scheme is used (2022 §10, §11).
pub static DeprecatedColorScheme: Rule<E> = Rule {
    name: "DeprecatedColorScheme",
    category: Category::Structure,
    description: "The xvYCC-YCbCr-8 and xvYCC-YCbCr-10 schemes are deprecated and should not be used; the VideoDataRange variants cover the full range (§10; also section 11).",
    example: Some("<FillColor xsi:type=\"cs:xvYCC-YCbCr-8-ColorEncodingType\">16 128 128</FillColor>"),
    editions: &[
        absent(E::V2014),
        absent(E::V2017),
        checked(E::V2022, "10", Should),
    ],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[&PixelValueOutOfRange, &DeprecatedColorScheme];
