//! Requirements of SMPTE ST 2067-102 (Output Profile List — Common Image
//! Pixel Color Schemes), editions 2014, 2017 and 2022 (clause per edition,
//! in that order).
//!
//! A scheme keeps its clause number across the editions that define it:
//! Clauses 5-8 in all three, 9-32 from 2017, 33-53 in 2022.

use super::ReqStrength::{Shall, ShouldNot};
use super::{c, na, nm, part, Entry, Uncounted};
use super::{DEF, MEANING};

/// What the range check leaves out.
const RANGE: &str = "checked on the FillColor of an Image Crop Macro (ST 2067-101) whose xsi:type is a scheme of this edition; a value of such a type in another element, such as in a macro of another specification, is not checked";
/// A scheme's definition.
const SCHEME: &str = "defines the scheme: its name, URI, mappings and pixel type; a value of its pixel type is counted under 4.2, a ColorEncoding URI naming it under ST 2067-101";

pub(crate) static ENTRIES: &[Entry] = &[
    // 4 General
    na(
        &["4.1", "4.1", "4.1"],
        Shall,
        "This clause applies wherever a structure is given as a schema",
        DEF,
    ),
    na(
        &["4.1", "4.1", "4.1"],
        Shall,
        "The prose takes precedence over the schema",
        DEF,
    ),
    na(
        &["4.1", "4.1", "4.1"],
        Shall,
        "The schema root element is as Table 1 gives it",
        "concerns the schema document itself",
    ),
    part(
        &["4.2.1", "4.2.1", "4.2.1"],
        Shall,
        "An Integer1024TripletType value is three integers from 0 to 1023",
        RANGE,
        &["PixelValueOutOfRange"],
    ),
    part(
        &["4.2.2", "4.2.2", "4.2.2"],
        Shall,
        "An Integer256TripletType value is three integers from 0 to 255",
        RANGE,
        &["PixelValueOutOfRange"],
    ),
    part(
        &["", "4.2.3", "4.2.3"],
        Shall,
        "An Integer4096TripletType value is three integers from 0 to 4095",
        RANGE,
        &["PixelValueOutOfRange"],
    ),
    part(
        &["", "4.2.4", "4.2.4"],
        Shall,
        "An Integer65536TripletType value is three integers from 0 to 65535",
        RANGE,
        &["PixelValueOutOfRange"],
    ),
    na(
        &["4.3.1", "4.3.1", "4.3.1"],
        Shall,
        "floor(x) is the largest integer not above x",
        DEF,
    ),
    na(
        &["4.3.2", "4.3.2", "4.3.2"],
        Shall,
        "clamp(a, b, x) limits x to the range a to b",
        DEF,
    ),
    // 5-53 the schemes
    na(
        &["5", "5", "5"],
        Shall,
        "REC709-RGB-8 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["5", "5", "5"],
        Shall,
        "The triplet of REC709-RGB-8 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["6", "6", "6"],
        Shall,
        "REC709-RGB-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["6", "6", "6"],
        Shall,
        "The triplet of REC709-RGB-10 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["7", "7", "7"],
        Shall,
        "REC709-Full-RGB-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["7", "7", "7"],
        Shall,
        "The triplet of REC709-Full-RGB-10 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["8", "8", "8"],
        Shall,
        "REC709-YCbCr-8 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["8", "8", "8"],
        Shall,
        "The triplet of REC709-YCbCr-8 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "9", "9"],
        Shall,
        "REC709-YCbCr-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "9", "9"],
        Shall,
        "The triplet of REC709-YCbCr-10 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "10", "10"],
        Shall,
        "xvYCC-YCbCr-8 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "10", "10"],
        Shall,
        "The triplet of xvYCC-YCbCr-8 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "11", "11"],
        Shall,
        "xvYCC-YCbCr-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "11", "11"],
        Shall,
        "The triplet of xvYCC-YCbCr-10 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "12", "12"],
        Shall,
        "REC2020-YCbCr-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "12", "12"],
        Shall,
        "The triplet of REC2020-YCbCr-10 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "13", "13"],
        Shall,
        "REC2020-YCbCr-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "13", "13"],
        Shall,
        "The triplet of REC2020-YCbCr-12 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "14", "14"],
        Shall,
        "REC2020-RGB-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "14", "14"],
        Shall,
        "The triplet of REC2020-RGB-10 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "15", "15"],
        Shall,
        "REC2020-RGB-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "15", "15"],
        Shall,
        "The triplet of REC2020-RGB-12 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "16", "16"],
        Shall,
        "REC2020-Full-RGB-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "16", "16"],
        Shall,
        "The triplet of REC2020-Full-RGB-10 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "17", "17"],
        Shall,
        "REC2020-Full-RGB-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "17", "17"],
        Shall,
        "The triplet of REC2020-Full-RGB-12 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "18", "18"],
        Shall,
        "COLOR6-RGB-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "18", "18"],
        Shall,
        "The triplet of COLOR6-RGB-10 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "19", "19"],
        Shall,
        "COLOR6-Full-RGB-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "19", "19"],
        Shall,
        "The triplet of COLOR6-Full-RGB-10 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "20", "20"],
        Shall,
        "COLOR6-RGB-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "20", "20"],
        Shall,
        "The triplet of COLOR6-RGB-12 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "21", "21"],
        Shall,
        "COLOR6-Full-RGB-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "21", "21"],
        Shall,
        "The triplet of COLOR6-Full-RGB-12 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "22", "22"],
        Shall,
        "COLOR6-RGB-16 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "22", "22"],
        Shall,
        "The triplet of COLOR6-RGB-16 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "23", "23"],
        Shall,
        "COLOR6-Full-RGB-16 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "23", "23"],
        Shall,
        "The triplet of COLOR6-Full-RGB-16 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "24", "24"],
        Shall,
        "COLOR7-YCbCr-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "24", "24"],
        Shall,
        "The triplet of COLOR7-YCbCr-10 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "25", "25"],
        Shall,
        "COLOR7-YCbCr-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "25", "25"],
        Shall,
        "The triplet of COLOR7-YCbCr-12 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "26", "26"],
        Shall,
        "COLOR7-YCbCr-16 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "26", "26"],
        Shall,
        "The triplet of COLOR7-YCbCr-16 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "27", "27"],
        Shall,
        "COLOR7-RGB-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "27", "27"],
        Shall,
        "The triplet of COLOR7-RGB-10 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "28", "28"],
        Shall,
        "COLOR7-Full-RGB-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "28", "28"],
        Shall,
        "The triplet of COLOR7-Full-RGB-10 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "29", "29"],
        Shall,
        "COLOR7-RGB-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "29", "29"],
        Shall,
        "The triplet of COLOR7-RGB-12 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "30", "30"],
        Shall,
        "COLOR7-Full-RGB-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "30", "30"],
        Shall,
        "The triplet of COLOR7-Full-RGB-12 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "31", "31"],
        Shall,
        "COLOR7-RGB-16 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "31", "31"],
        Shall,
        "The triplet of COLOR7-RGB-16 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "32", "32"],
        Shall,
        "COLOR7-Full-RGB-16 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "32", "32"],
        Shall,
        "The triplet of COLOR7-Full-RGB-16 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "", "33"],
        Shall,
        "REC709-YCbCr-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "33"],
        Shall,
        "The triplet of REC709-YCbCr-12 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "", "34"],
        Shall,
        "REC709-RGB-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "34"],
        Shall,
        "The triplet of REC709-RGB-12 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "", "35"],
        Shall,
        "REC709-Full-RGB-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "35"],
        Shall,
        "The triplet of REC709-Full-RGB-12 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "", "36"],
        Shall,
        "REC709-YCbCr-16 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "36"],
        Shall,
        "The triplet of REC709-YCbCr-16 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "", "37"],
        Shall,
        "REC709-RGB-16 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "37"],
        Shall,
        "The triplet of REC709-RGB-16 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "", "38"],
        Shall,
        "REC709-Full-RGB-16 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "38"],
        Shall,
        "The triplet of REC709-Full-RGB-16 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "", "39"],
        Shall,
        "COLOR8-VideoDataRange-YCbCr-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "39"],
        Shall,
        "The triplet of COLOR8-VideoDataRange-YCbCr-10 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "", "40"],
        Shall,
        "COLOR8-VideoDataRange-YCbCr-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "40"],
        Shall,
        "The triplet of COLOR8-VideoDataRange-YCbCr-12 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "", "41"],
        Shall,
        "COLOR8-VideoDataRange-RGB-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "41"],
        Shall,
        "The triplet of COLOR8-VideoDataRange-RGB-10 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "", "42"],
        Shall,
        "COLOR8-VideoDataRange-RGB-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "42"],
        Shall,
        "The triplet of COLOR8-VideoDataRange-RGB-12 holds R', G' and B' in that order",
        MEANING,
    ),
    na(
        &["", "", "43"],
        Shall,
        "REC709-VideoDataRange-YCbCr-8 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "43"],
        Shall,
        "The triplet of REC709-VideoDataRange-YCbCr-8 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "", "44"],
        Shall,
        "REC709-VideoDataRange-YCbCr-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "44"],
        Shall,
        "The triplet of REC709-VideoDataRange-YCbCr-10 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "", "45"],
        Shall,
        "REC709-VideoDataRange-YCbCr-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "45"],
        Shall,
        "The triplet of REC709-VideoDataRange-YCbCr-12 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "", "46"],
        Shall,
        "REC709-VideoDataRange-YCbCr-16 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "46"],
        Shall,
        "The triplet of REC709-VideoDataRange-YCbCr-16 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "", "47"],
        Shall,
        "xvYCC-VideoDataRange-YCbCr-8 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "47"],
        Shall,
        "The triplet of xvYCC-VideoDataRange-YCbCr-8 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "", "48"],
        Shall,
        "xvYCC-VideoDataRange-YCbCr-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "48"],
        Shall,
        "The triplet of xvYCC-VideoDataRange-YCbCr-10 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "", "49"],
        Shall,
        "REC2020-VideoDataRange-YCbCr-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "49"],
        Shall,
        "The triplet of REC2020-VideoDataRange-YCbCr-10 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "", "50"],
        Shall,
        "REC2020-VideoDataRange-YCbCr-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "50"],
        Shall,
        "The triplet of REC2020-VideoDataRange-YCbCr-12 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "", "51"],
        Shall,
        "COLOR7-VideoDataRange-YCbCr-10 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "51"],
        Shall,
        "The triplet of COLOR7-VideoDataRange-YCbCr-10 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "", "52"],
        Shall,
        "COLOR7-VideoDataRange-YCbCr-12 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "52"],
        Shall,
        "The triplet of COLOR7-VideoDataRange-YCbCr-12 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    na(
        &["", "", "53"],
        Shall,
        "COLOR7-VideoDataRange-YCbCr-16 is the scheme its table defines",
        SCHEME,
    ),
    nm(
        &["", "", "53"],
        Shall,
        "The triplet of COLOR7-VideoDataRange-YCbCr-16 holds Y', C'B and C'R in that order",
        MEANING,
    ),
    // 2022: the two xvYCC schemes of 2017 are deprecated
    c(
        &["", "", "10"],
        ShouldNot,
        "xvYCC-YCbCr-8 is not used: it is deprecated",
        &["DeprecatedColorScheme"],
    ),
    c(
        &["", "", "11"],
        ShouldNot,
        "xvYCC-YCbCr-10 is not used: it is deprecated",
        &["DeprecatedColorScheme"],
    ),
];

/// The schema rules of the Pixel Color Schemes.
const SCHEMA_RULE: &str = "a named rule of the schema of the Pixel Color Schemes; each scheme clause gives its pixel type without a sentence that makes a document conform to the schema (the value range of the pixel types is counted under 4.2)";

pub(crate) static UNCOUNTED: &[Uncounted] = &[
    Uncounted {
        rule: "REC709RGB8ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709RGB8ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709RGB8ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709RGB10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709RGB10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709RGB10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709FullRGB10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709FullRGB10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709FullRGB10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709YCrCb8ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709YCrCb8ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709YCrCb8ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709YCbCr8ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709YCbCr8ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709YCbCr8ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709YCbCr10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709YCbCr10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709YCbCr10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "xvYCCYCbCr8ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "xvYCCYCbCr8ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "xvYCCYCbCr8ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "xvYCCYCbCr10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "xvYCCYCbCr10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "xvYCCYCbCr10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020YCbCr10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020YCbCr10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020YCbCr10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020YCbCr12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020YCbCr12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020YCbCr12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020RGB10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020RGB10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020RGB10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020RGB12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020RGB12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020RGB12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020FullRGB10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020FullRGB10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020FullRGB10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020FullRGB12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020FullRGB12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020FullRGB12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6RGB10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6RGB10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6RGB10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6FullRGB10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6FullRGB10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6FullRGB10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6RGB12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6RGB12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6RGB12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6FullRGB12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6FullRGB12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6FullRGB12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6RGB16ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6RGB16ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6RGB16ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6FullRGB16ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6FullRGB16ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR6FullRGB16ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7YCbCr10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7YCbCr10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7YCbCr10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7YCbCr12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7YCbCr12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7YCbCr12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7YCbCr16ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7YCbCr16ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7YCbCr16ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7RGB10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7RGB10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7RGB10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7FullRGB10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7FullRGB10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7FullRGB10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7RGB12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7RGB12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7RGB12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7FullRGB12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7FullRGB12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7FullRGB12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7RGB16ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7RGB16ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7RGB16ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7FullRGB16ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7FullRGB16ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7FullRGB16ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709YCbCr12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709YCbCr12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709YCbCr12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709RGB12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709RGB12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709RGB12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709FullRGB12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709FullRGB12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709FullRGB12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709YCbCr16ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709YCbCr16ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709YCbCr16ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709RGB16ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709RGB16ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709RGB16ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709FullRGB16ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709FullRGB16ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709FullRGB16ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR8VideoDataRangeYCbCr10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR8VideoDataRangeYCbCr10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR8VideoDataRangeYCbCr10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR8VideoDataRangeYCbCr12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR8VideoDataRangeYCbCr12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR8VideoDataRangeYCbCr12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR8VideoDataRangeRGB10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR8VideoDataRangeRGB10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR8VideoDataRangeRGB10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR8VideoDataRangeRGB12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR8VideoDataRangeRGB12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR8VideoDataRangeRGB12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709VideoDataRangeYCbCr8ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709VideoDataRangeYCbCr8ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709VideoDataRangeYCbCr8ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709VideoDataRangeYCbCr10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709VideoDataRangeYCbCr10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709VideoDataRangeYCbCr10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709VideoDataRangeYCbCr12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709VideoDataRangeYCbCr12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709VideoDataRangeYCbCr12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709VideoDataRangeYCbCr16ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709VideoDataRangeYCbCr16ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC709VideoDataRangeYCbCr16ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "xvYCCVideoDataRangeYCbCr8ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "xvYCCVideoDataRangeYCbCr8ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "xvYCCVideoDataRangeYCbCr8ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "xvYCCVideoDataRangeYCbCr10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "xvYCCVideoDataRangeYCbCr10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "xvYCCVideoDataRangeYCbCr10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020VideoDataRangeYCbCr10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020VideoDataRangeYCbCr10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020VideoDataRangeYCbCr10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020VideoDataRangeYCbCr12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020VideoDataRangeYCbCr12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "REC2020VideoDataRangeYCbCr12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7VideoDataRangeYCbCr10ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7VideoDataRangeYCbCr10ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7VideoDataRangeYCbCr10ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7VideoDataRangeYCbCr12ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7VideoDataRangeYCbCr12ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7VideoDataRangeYCbCr12ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7VideoDataRangeYCbCr16ColorEncodingTypeUnexpectedElement",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7VideoDataRangeYCbCr16ColorEncodingTypeValueInvalid",
        why: SCHEMA_RULE,
    },
    Uncounted {
        rule: "COLOR7VideoDataRangeYCbCr16ColorEncodingTypeUnexpectedAttribute",
        why: SCHEMA_RULE,
    },
];
