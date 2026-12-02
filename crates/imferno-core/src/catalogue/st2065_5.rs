//! Rule table: SMPTE ST 2065-5 (Mapping ACES Image Sequences into the MXF
//! Generic Container).
//!
//! ST 2067-50:2018 §5.2 requires an Image Track File of Application #5 to
//! conform to ST 2065-5 and references the 2016 edition, the one imferno
//! knows. Most of its descriptor constraints are checked on the CPL copy of
//! the descriptor as ST 2067-50 rules (`ST2067-50/DescriptorItemNotAllowed`
//! and others); the rules here are checked on the Track File itself.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::Shall;
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::Category;

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2065-5 imferno knows.
    pub enum St2065_5Edition for Spec::St2065_5 {
        V2016 => "2016",
    }
}

type E = St2065_5Edition;

/// An essence element of an ACES Track File does not have the ACES picture
/// element key of its wrapping.
pub static PictureElementKey: Rule<E> = Rule {
    name: "PictureElementKey",
    category: Category::Video,
    description: "The picture element key shall be the frame-wrapped ACES picture element key (060e2b34.01020101.0d010301.15cc12nn) or the clip-wrapped one (15cc13nn) (§7.1).",
    example: Some("A frame-wrapped ACES track file whose essence elements carry the JPEG 2000 picture element key 060e2b34.01020101.0d010301.15010801."),
    editions: &[checked(E::V2016, "7.1", Shall).interpret(
        "Checked on the first essence element of each essence partition of a Track File whose essence container label is an ACES label (060e2b34.0401010x.0d010301.0219xxxx): its key has to be the ACES picture element key of the label's wrapping (frame-wrapped 0219 01 with 15cc12nn, clip-wrapped 0219 02 with 15cc13nn; the registry version byte, cc and nn are not compared). The other elements are not read. An encrypted Track File (whose label is the encrypted Generic Container) is not checked.",
        None,
    )],
};

/// The ACES images of a frame-wrapped Track File differ in size.
pub static ImageSizeNotConstant: Rule<E> = Rule {
    name: "ImageSizeNotConstant",
    category: Category::Video,
    description: "The size in bytes of all ACES images in the essence container shall be identical (§6).",
    example: Some("A frame-wrapped ACES track file whose picture elements hold 12 441 600 bytes, except one of 12 441 504 bytes."),
    editions: &[checked(E::V2016, "6", Shall).interpret(
        "Checked on frame-wrapped Track Files (essence container label 0219 01), where each picture element holds one ACES image: the lengths of all picture elements (060e2b34.01020101.0d010301.15...) are compared, from the KLV headers of the essence partitions; the images are not read. A clip-wrapped file holds all images in one element and is not checked. Not checked when the essence partitions cannot be walked (no Random Index Pack or footer link, or more than two million essence items).",
        None,
    )],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[&PictureElementKey, &ImageSizeNotConstant];
