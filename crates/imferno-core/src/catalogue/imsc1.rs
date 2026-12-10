//! Rule table: W3C IMSC1 (TTML Profiles for Internet Media Subtitles and
//! Captions), editions 1.0 and 1.1.
//!
//! ST 2067-2:2016 §5.4.2 cites IMSC 1.0 (W3C Recommendation of 21 April
//! 2016), ST 2067-2:2020 IMSC 1.1 (8 November 2018); ST 2067-2:2013 cites
//! SMPTE-TT, not IMSC ([`edition_for`]). IMSC 1.0.1 and 1.2 are cited by no
//! standard imferno checks.
//!
//! The rules here are those whose clause is an IMSC clause: that the
//! document is well-formed XML, the entities it declares or uses, and the
//! format and pixel shape of the images it references. What ST 2067-2
//! §5.4.2 itself says of IMSC (some prohibited parameters, the parameters a
//! document needs for frames, ticks and pixels, no text under the Image
//! Profile) stays with the ST 2067-2 rules.

#![allow(non_upper_case_globals)]

use crate::catalogue::st2067_2::St2067_2Edition;
use crate::diagnostics::rule::Strength::{Shall, Should};
use crate::diagnostics::rule::{absent, checked, AnyRule, Rule, Spec};
use crate::diagnostics::Category;

crate::diagnostics::rule::editions! {
    /// Editions of W3C IMSC1 imferno knows.
    pub enum Imsc1Edition for Spec::Imsc1 {
        V1_0 => "1.0",
        V1_1 => "1.1",
    }
}

type E = Imsc1Edition;

/// The IMSC edition ST 2067-2 `ed` cites for the timed text document of a
/// Timed Text Track File (§5.4.2): IMSC 1.0 for 2016, IMSC 1.1 for 2020;
/// 2013 cites SMPTE-TT instead.
pub fn edition_for(ed: St2067_2Edition) -> Option<Imsc1Edition> {
    match ed {
        St2067_2Edition::V2013 => None,
        St2067_2Edition::V2016 => Some(E::V1_0),
        St2067_2Edition::V2020 => Some(E::V1_1),
    }
}

/// What the XML reader checks of a document, shared by the editions of
/// [`DocumentNotWellFormed`] and by ST 2067-2:2013 TimedTextDocumentNotWellFormed.
macro_rules! well_formed_checks {
    () => { "The document is read from the essence element of the Timed Text Track File, after its UTF-8 encoding is checked (XmlDocumentNotUtf8 of ST 2067-2 reports a document that is not UTF-8, and it is not read further). Reported: markup the XML reader cannot parse (an unclosed tag, comment, CDATA section or processing instruction, '--' inside a comment, a malformed or duplicate attribute, a '<' in an attribute value); attributes not separated by white space; an end tag that does not match its start tag or has none; elements left open at the end; no root element or more than one; anything but XML white space (space, tab, carriage return, line feed) outside the root element; ']]>' in text; a character XML does not allow; an element name, attribute name, processing instruction target, document type name or declared entity name that is not an XML name (XML 1.0 Fifth Edition productions [4] NameStartChar, [4a] NameChar and [5] Name); an XML declaration anywhere but at the very start of the document (after an optional byte order mark), which also allows only one, or one without a version, or with a version, encoding or standalone that is malformed or out of order; a processing instruction whose target is xml in any case; more than one document type declaration, one after the root element, one not written '<!DOCTYPE' followed by white space, or one with more than white space after its internal subset; a malformed reference; and a reference to an entity that is not one of the five predefined ones and is not declared in the document's internal DTD subset when nothing else could declare it (no external DTD subset and no parameter entity reference in the internal subset). Not checked: the markup declarations of the internal DTD subset beyond the names of the entities they declare; the replacement text of entities (whether it is well-formed content, and whether an entity refers to itself, directly or through others); references to unparsed entities; a standalone=\"yes\" document that refers to entities declared outside its internal subset; and Namespaces in XML (whether every prefix is declared, and whether two attributes have the same namespace and local name), which is not XML 1.0 itself. When the document is not well-formed none of the other timed text checks run, and the finding says so." };
}
pub(crate) use well_formed_checks;

macro_rules! not_well_formed_1_0 { () => { "IMSC 1.0 §4: a conforming Document Instance is a conforming TTML1 Document Instance (the Note of §4 points at TTML1 §3.1), and TTML1 §3.1 asks that the Document Instance is, or can be represented as, a Reduced XML Infoset. IMSC 1.0 §6.1 fixes the character encoding to UTF-8 and has no sentence on well-formedness of its own; a sequence of bytes that is not well-formed XML has no XML Infoset, so it is no Document Instance of a profile of IMSC 1.0. " }; }

/// The timed text document is not well-formed XML (1.0 §4, 1.1 §7.1).
pub static DocumentNotWellFormed: Rule<E> = Rule {
    name: "DocumentNotWellFormed",
    category: Category::Subtitle,
    description: "A Document Instance shall be a well-formed XML 1.0 document (IMSC 1.1 §7.1; IMSC 1.0 §4 through TTML1 §3.1): the timed text document of a Timed Text Track File cannot be read as XML, so no other check of the document could run.",
    example: Some("<p begin=\"0f\" end=\"24f\">Hello</span>"),
    editions: &[
        checked(E::V1_0, "4", Shall).interpret(
            concat!(not_well_formed_1_0!(), well_formed_checks!()),
            None,
        ),
        checked(E::V1_1, "7.1", Shall).interpret(
            concat!("IMSC 1.1 §7.1: a Document Instance is encoded as a well-formed XML 1.0 document in UTF-8. ", well_formed_checks!()),
            None,
        ),
    ],
};

/// The timed text document declares entities or references entities other
/// than the predefined ones (1.1 §7.1).
pub static EntityDeclaredOrReferenced: Rule<E> = Rule {
    name: "EntityDeclaredOrReferenced",
    category: Category::Subtitle,
    description: "A Document Instance should not contain entity declarations, nor entity references other than to the five predefined entities (IMSC 1.1 §7.1).",
    example: Some("<!DOCTYPE tt [<!ENTITY nbsp \"&#160;\">]> and &nbsp; in a paragraph"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 says nothing of entity declarations or references; TTML1 lists the predefined entities only in a non-normative appendix (M).", None),
        checked(E::V1_1, "7.1", Should).interpret("Reported once per document: an <!ENTITY declaration in the internal DTD subset of its document type declaration (comments, processing instructions and quoted literals of the subset are skipped, so a declaration commented out or inside an entity value does not count), a parameter entity reference %name; in the internal subset, and a reference &name; in text or in an attribute value whose name is not amp, lt, gt, apos or quot. Character references (&#...;) are allowed and not reported. A document type declaration without entity declarations is not reported, as the sentence does not name it. An external DTD subset is not carried in the Track File and is not read, so declarations in it are not seen.", None),
    ],
};

/// What [`ImageNotPng`] and [`ImagePixelsNotSquare`] read.
macro_rules! images { () => { "The images are those the document references with smpte:backgroundImage, and under IMSC 1.1 with the src attribute of a TTML2 image element (§9.4.4), which TTML1 and so IMSC 1.0 do not have; a fragment naming data inside the document, and a data: URL in src that carries the image itself, are not Ancillary Resources and are not read. Each is carried as the image/png Ancillary Resource whose AncillaryResourceID is the Type 5 UUID of the URI (ST 2067-2 §5.4.5), found by its EssenceStreamID among the Generic Stream partitions of the Track File. An encrypted resource, a resource whose stream is missing, and an image embedded in the document (smpte:image, which the Image Profile prohibits) are not read. A document that is not well-formed is not read, so its images are not checked." }; }

/// An image the document references is not a PNG datastream (1.1 §9.4.5.1).
pub static ImageNotPng: Rule<E> = Rule {
    name: "ImageNotPng",
    category: Category::Subtitle,
    description: "smpte:backgroundImage, and the src of an image element, shall reference an image resource that is a PNG datastream (IMSC 1.1 §9.4.5.1, and the TTML #image feature clause for the image element, with the image resources of IMSC 1.1 §9.3).",
    example: Some("smpte:backgroundImage=\"a.png\" whose Ancillary Resource starts with FF D8 FF (a JPEG)"),
    editions: &[
        absent(E::V1_0).verified().interpret("Not checked under this rule for IMSC 1.0: §8.3 also asks smpte:backgroundImage to reference a PNG datastream, but ST 2067-2:2016, the edition that cites IMSC 1.0, asks the same of every image resource (§5.4.5), and that is reported as ST2067-2 TimedTextImageNotPng, so the same image is not reported twice.", None),
        checked(E::V1_1, "9.4.5.1", Shall).interpret(
            concat!("Each image is read as far as its first 33 bytes: the PNG signature (89 50 4E 47 0D 0A 1A 0A) and an IHDR chunk with a size, bit depth, colour type, compression, filter and interlace method that PNG (Second Edition) allows. The rest of the file (its other chunks, the compressed image data and their CRCs) is not decoded. ST 2067-2:2020 dropped its own PNG sentence and leaves the format to IMSC 1.1 (a Note of §5.4.5), so this is where it is checked for 2020. ", images!()),
            None,
        ),
    ],
};

/// What [`ImagePixelsNotSquare`] reads of each image.
macro_rules! phys { () => { "The chunks of each image before its first IDAT chunk are read (at most its first 64 KiB): a pHYs chunk, whose place PNG puts before the image data, gives square pixels when its pixels per unit on the X axis equal those on the Y axis, whatever its unit. An image without a pHYs chunk has square pixels by default and is not reported. " }; }

/// An image the document references has a pHYs chunk with non-square
/// pixels (1.0 §8.3, 1.1 §9.3).
pub static ImagePixelsNotSquare: Rule<E> = Rule {
    name: "ImagePixelsNotSquare",
    category: Category::Subtitle,
    description: "If a pHYs chunk is present in the PNG datastream an image references, it shall indicate square pixels (IMSC 1.0 §8.3, IMSC 1.1 §9.3).",
    example: Some("A PNG image resource whose pHYs chunk gives 2835 pixels per metre across and 3780 down"),
    editions: &[
        checked(E::V1_0, "8.3", Shall).interpret(concat!(phys!(), images!()), None),
        checked(E::V1_1, "9.3", Shall).interpret(concat!(phys!(), images!()), None),
    ],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &DocumentNotWellFormed,
    &EntityDeclaredOrReferenced,
    &ImageNotPng,
    &ImagePixelsNotSquare,
];
