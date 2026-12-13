//! Rule table: W3C IMSC1 (TTML Profiles for Internet Media Subtitles and
//! Captions), editions 1.0 and 1.1.
//!
//! ST 2067-2:2016 §5.4.2 cites IMSC 1.0 (W3C Recommendation of 21 April
//! 2016), ST 2067-2:2020 IMSC 1.1 (8 November 2018); ST 2067-2:2013 cites
//! SMPTE-TT, not IMSC ([`edition_for`]). IMSC 1.0.1 and 1.2 are cited by no
//! standard imferno checks.
//!
//! The rules here are those whose clause is an IMSC clause: that the
//! document is well-formed XML, the entities it declares or uses, the
//! format and pixel shape of the images it references, the values of the
//! IMSC extension attributes, the units and limits of lengths, the extent
//! of regions, the vocabulary each profile leaves out, the image element,
//! text alternatives, the document's own profile signalling, progressive
//! decodability, and which content is timed (read by `mxf::ttml_imsc`),
//! computed style values, region geometry and the size of images (worked
//! out by `mxf::ttml_style`), and the presented regions of the
//! intermediate synchronic documents (worked out by `mxf::ttml_isd`).
//! What ST 2067-2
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
    () => { "The document is read from the essence element of the Timed Text Track File, after its UTF-8 encoding is checked (XmlDocumentNotUtf8 of ST 2067-2 reports a document that is not UTF-8, and it is not read further). Reported: markup the XML reader cannot parse (an unclosed tag, comment, CDATA section or processing instruction, '--' inside a comment, a malformed or duplicate attribute, a '<' in an attribute value); attributes not separated by white space; an end tag that does not match its start tag or has none; elements left open at the end; no root element or more than one; anything but XML white space (space, tab, carriage return, line feed) outside the root element; ']]>' in text; a character XML does not allow; an element name, attribute name, processing instruction target, document type name or declared entity name that is not an XML name (XML 1.0 Fifth Edition productions [4] NameStartChar, [4a] NameChar and [5] Name); an XML declaration anywhere but at the very start of the document (after an optional byte order mark), which also allows only one, or one without a version, or with a version, encoding or standalone that is malformed or out of order; a processing instruction whose target is xml in any case; more than one document type declaration, one after the root element, one not written '<!DOCTYPE' followed by white space, or one with more than white space after its internal subset; a malformed reference; and a reference to an entity that is not one of the five predefined ones and is not declared in the document's internal DTD subset when nothing else could declare it (no external DTD subset and no parameter entity reference in the internal subset). Not checked: the markup declarations of the internal DTD subset beyond the names of the entities they declare; the replacement text of entities (whether it is well-formed content, and whether an entity refers to itself, directly or through others); references to unparsed entities; a standalone=\"yes\" document that refers to entities declared outside its internal subset; and Namespaces in XML, which is not XML 1.0 itself (under IMSC it is TtmlNamespaceError; a declaration that misuses the reserved prefixes xml or xmlns stops the reader, and under ST 2067-2:2013 it is reported here). When the document is not well-formed none of the other timed text checks run, and the finding says so." };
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
    description: "The images smpte:backgroundImage and the src of an image element point to are PNG datastreams (IMSC 1.1 §9.4.5.1, and the TTML #image feature clause for the image element, with the image resources of IMSC 1.1 §9.3).",
    example: Some("smpte:backgroundImage=\"a.png\" whose Ancillary Resource starts with FF D8 FF (a JPEG)"),
    editions: &[
        absent(E::V1_0).verified().interpret("Not checked under this rule for IMSC 1.0: §8.3 also asks smpte:backgroundImage to reference a PNG datastream, but ST 2067-2:2016, the edition that cites IMSC 1.0, asks the same of every image resource (§5.4.5), and that is reported as ST2067-2 TimedTextImageNotPng, so the same image is not reported twice.", None),
        checked(E::V1_1, "9.4.5.1", Shall).interpret(
            concat!("Each image is read whole up to 64 MiB; of a larger file only the first 64 MiB are checked: image data that does not end within them is not inflated, and the bytes after them are not read. Each image is checked against PNG (ISO/IEC 15948:2003, the same text as the W3C PNG Second Edition): the signature; each chunk's length, its type of four letters with an uppercase third letter, and its CRC; IHDR first, once, 13 bytes, with a non-zero size, a bit depth its colour type allows, compression and filter method 0 and interlace method 0 or 1; the order and counts Table 5.3 gives the critical chunks and the ancillary chunks it lists; a PLTE chunk for colour type 3 and none for colour types 0 and 4, with 1 to 256 entries and no more than the bit depth can index; no tRNS chunk for colour types 4 and 6, which carry an alpha channel; at least one IDAT chunk, all consecutive; IEND last, empty, with nothing after it; and the image data: the IDAT data together is one zlib datastream (deflate, a window of at most 32768 bytes, no preset dictionary, a matching Adler-32) that inflates to exactly the size IHDR gives, one filter type byte (0 to 4) per scanline of each reduced image. The field values of the ancillary chunks are checked where PNG states them as a requirement or a limit: tRNS, bKGD and sBIT of the size the colour type gives, with values within the bit depth and the palette (sBIT greater than zero; for the tRNS and bKGD sample values PNG states no limit of its own, and the bit depth bounds them through §15.2.1, which asks each field to hold to the relationships its chunk defines); cHRM, gAMA and pHYs values of at most 2^31 - 1; a pHYs unit of 0 or 1; an sRGB rendering intent of 0 to 3; keywords, profile names and palette names of 1 to 79 printable Latin-1 characters without leading, trailing or double spaces; compression method 0 and a whole, valid zlib datastream in iCCP, zTXt and iTXt (at most 16 MiB of them inflated per image); no null character in a text, UTF-8 in the iTXt translated keyword and text, an iTXt compression flag of 0 or 1 (its compression method is read only when the flag is 1) and a language tag of hyphen-separated words of 1 to 8 letters and digits; hIST only with PLTE, one entry per palette entry, and nonzero for each index the pixels use; sPLT sample depth 8 or 16, whole entries in decreasing order of frequency, and a name no other sPLT chunk has; and the tIME month, day, hour, minute and second within their ranges. For an indexed-colour image whose palette has fewer entries than its bit depth can index, or that has a hIST chunk, the image data is unfiltered and each pixel's palette index is checked to be within the palette (§11.2.3 calls an out-of-range index an error); scanlines over 16 MiB are not unfiltered. Not reported, as PNG recommends them rather than requiring them: an sRGB chunk together with iCCP, tEXt text outside Latin-1, control characters in iTXt text. Nor what PNG asks only of encoders and tells decoders to ignore: gAMA and cHRM values other than the sRGB ones next to an sRGB chunk (§11.3.3.5), and the compression method of uncompressed iTXt text. Not checked: the colour space of an embedded ICC profile (that needs the ICC specification) and the pixels themselves. Extra bytes after the zlib datastream, and image data that inflates past the size IHDR gives, are Errors because the IDAT data together is one zlib datastream that decompresses to exactly the filtered image. Image data that inflates to more than 1 GiB is not checked to its end. ST 2067-2:2020 dropped its own PNG sentence and leaves the format to IMSC 1.1 (a Note of §5.4.5), so this is where it is checked for 2020. ", images!()),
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
    description: "A PNG image the document references has square pixels, whenever its pHYs chunk gives a pixel shape at all (IMSC 1.0 §8.3, IMSC 1.1 §9.3).",
    example: Some("A PNG image resource whose pHYs chunk gives 2835 pixels per metre across and 3780 down"),
    editions: &[
        checked(E::V1_0, "8.3", Shall).interpret(concat!(phys!(), images!()), None),
        checked(E::V1_1, "9.3", Shall).interpret(concat!(phys!(), images!()), None),
    ],
};

// ── Attribute values and the vocabulary a document uses ─────────────────
//
// The rules below read the attributes and elements of the document as
// written: they do not resolve referential or inherited styling, and do
// not compute style values. Each reports once per document, naming at most
// five places (line and column of the element, and the attribute as
// written) and how many more there are.

/// How the rules that hold for one profile only tell the profile.
macro_rules! profile { () => { "The profile is the one the NamespaceURI of the Timed Text Descriptor names (ST 2067-2 §5.4.2): the Text Profile for http://www.w3.org/ns/ttml/profile/imsc1/text, and under IMSC 1.1 also for .../imsc1.1/text (IMSC 1.1 Annex I.6: an IMSC 1.0 Text Profile document conforms to the IMSC 1.1 Text Profile); the Image Profile for .../imsc1/image, and under IMSC 1.1 also for .../imsc1.1/image. A descriptor that names another designator (a superset profile, which ST 2067-2:2020 allows) gives no profile, and these rules are not applied; the document's own profile signalling (ttp:profile, ttp:contentProfiles, ebuttm:conformsToStandard) does not choose the profile, and where it names the other profile ProfileSignalling reports it. " }; }

/// What the length rules read.
macro_rules! lengths { () => { "Lengths are read from the attributes whose values are lengths: tts:extent, tts:origin, tts:position, tts:fontSize, tts:lineHeight, tts:padding, tts:textOutline, tts:textShadow, tts:disparity, tts:rubyReserve, tts:letterSpacing, tts:bpd, tts:ipd, tts:border, tts:backgroundExtent, tts:backgroundPosition and ebutts:linePadding, on any element (style, region, set and content elements alike). A value is split at white space, commas and semicolons (not inside parentheses, so an rgb() colour stays whole); a part is a length when it is a number (optionally signed) followed by px, em, c, %, rw or rh. " }; }

/// The SMPTE-TT namespace the SMPTE #image rules read.
macro_rules! smpte_ns { () => { "SMPTE-TT vocabulary is that of the namespace http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt, which IMSC names for the SMPTE-TT Extension (IMSC 1.0 §6.3, IMSC 1.1 §7.3) and ST 2052-1:2010 defines (Table 3). " }; }

/// ittp:aspectRatio is not two non-zero whole numbers (1.0 §6.7.1, 1.1
/// §7.8.1).
pub static AspectRatioInvalid: Rule<E> = Rule {
    name: "AspectRatioInvalid",
    category: Category::Subtitle,
    description: "An ittp:aspectRatio value is two whole numbers, numerator then denominator, and neither may be zero (IMSC 1.0 §6.7.1, IMSC 1.1 §7.8.1).",
    example: Some("<tt ittp:aspectRatio=\"16:9\">"),
    editions: &[
        checked(E::V1_0, "6.7.1", Shall).interpret("Every ittp:aspectRatio attribute is read, on any element (the syntax holds wherever the attribute is present, though only the one on tt is significant). Leading and trailing white space is ignored; the value must then be two runs of digits 0-9 separated by white space, neither all zeros. A sign, a decimal point, a colon or a third number is reported.", None),
        checked(E::V1_1, "7.8.1", Shall).interpret("Every ittp:aspectRatio attribute is read, on any element (the syntax holds wherever the attribute is present, though only the one on tt is significant). Leading and trailing white space is ignored; the value must then be two runs of digits 0-9 separated by white space, neither all zeros. A sign, a decimal point, a colon or a third number is reported.", None),
    ],
};

/// ittp:progressivelyDecodable is not true or false (1.0 §6.7.2, 1.1
/// §7.8.2).
pub static ProgressivelyDecodableInvalid: Rule<E> = Rule {
    name: "ProgressivelyDecodableInvalid",
    category: Category::Subtitle,
    description: "The only values ittp:progressivelyDecodable can take are \"true\" and \"false\" (IMSC 1.0 §6.7.2, IMSC 1.1 §7.8.2).",
    example: Some("<tt ittp:progressivelyDecodable=\"yes\">"),
    editions: &[
        checked(E::V1_0, "6.7.2", Shall).interpret("Every ittp:progressivelyDecodable attribute is read, on any element; leading and trailing white space is ignored and the comparison is case-sensitive. Whether a document marked true is progressively decodable is checked by NotProgressivelyDecodable.", None),
        checked(E::V1_1, "7.8.2", Shall).interpret("Every ittp:progressivelyDecodable attribute is read, on any element; leading and trailing white space is ignored and the comparison is case-sensitive. Whether a document marked true is progressively decodable is checked by NotProgressivelyDecodable.", None),
    ],
};

/// itts:forcedDisplay is not true or false (1.0 §6.7.3, 1.1 §7.8.3).
pub static ForcedDisplayInvalid: Rule<E> = Rule {
    name: "ForcedDisplayInvalid",
    category: Category::Subtitle,
    description: "The only values itts:forcedDisplay can take are \"true\" and \"false\" (IMSC 1.0 §6.7.3, IMSC 1.1 §7.8.3).",
    example: Some("<p itts:forcedDisplay=\"True\">"),
    editions: &[
        checked(E::V1_0, "6.7.3", Shall).interpret("Every itts:forcedDisplay attribute is read, on any element (style elements included); leading and trailing white space is ignored and the comparison is case-sensitive, so \"True\" is reported.", None),
        checked(E::V1_1, "7.8.3", Shall).interpret("Every itts:forcedDisplay attribute is read, on any element (style elements included); leading and trailing white space is ignored and the comparison is case-sensitive, so \"True\" is reported.", None),
    ],
};

/// ittp:activeArea is not four percentages from 0 to 100 (1.1 §7.8.5).
pub static ActiveAreaInvalid: Rule<E> = Rule {
    name: "ActiveAreaInvalid",
    category: Category::Subtitle,
    description: "An ittp:activeArea value is four percentages between 0% and 100%: the left and top offsets, then the width and height (IMSC 1.1 §7.8.5).",
    example: Some("<tt ittp:activeArea=\"10% 10% 120% 80%\">"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 has no ittp:activeArea; IMSC 1.0.1 added it.", None),
        checked(E::V1_1, "7.8.5", Shall).interpret("Every ittp:activeArea attribute is read, on any element. The value, split at white space, must be four parts, each a number (digits with an optional decimal point and an optional plus sign) followed by %, from 0 to 100. A minus sign is accepted on zero only (-0% is zero, as NegativeLength also treats it).", None),
    ],
};

/// itts:fillLineGap is not true or false (1.1 §7.8.6).
pub static FillLineGapInvalid: Rule<E> = Rule {
    name: "FillLineGapInvalid",
    category: Category::Subtitle,
    description: "The only values itts:fillLineGap can take are \"true\" and \"false\" (IMSC 1.1 §7.8.6).",
    example: Some("<p itts:fillLineGap=\"1\">"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 has no itts:fillLineGap; IMSC 1.1 added it.", None),
        checked(E::V1_1, "7.8.6", Shall).interpret("Every itts:fillLineGap attribute is read, on any element; leading and trailing white space is ignored and the comparison is case-sensitive.", None),
    ],
};

/// ittp:aspectRatio and ttp:displayAspectRatio both present (1.1 §7.12.4,
/// §7.12.5).
pub static AspectRatioWithDisplayAspectRatio: Rule<E> = Rule {
    name: "AspectRatioWithDisplayAspectRatio",
    category: Category::Subtitle,
    description: "A document may use ittp:aspectRatio or ttp:displayAspectRatio, but not both (IMSC 1.1 §7.12.4, which the clause after it repeats from the other side).",
    example: Some("<tt ittp:aspectRatio=\"16 9\" ttp:displayAspectRatio=\"16 9\">"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 builds on TTML1, which has no ttp:displayAspectRatio.", None),
        checked(E::V1_1, "7.12.4", Shall).interpret("Reported once per document when it holds at least one ittp:aspectRatio and at least one ttp:displayAspectRatio attribute, on any elements; §7.12.5 says the same from the other side and is not reported again.", None),
    ],
};

/// c units outside ebutts:linePadding (1.0 §6.11, 1.1 §7.12.8).
pub static CellUnitsOutsideLinePadding: Rule<E> = Rule {
    name: "CellUnitsOutsideLinePadding",
    category: Category::Subtitle,
    description: "The c (cell) unit is allowed in ebutts:linePadding only; no other length may use it (IMSC 1.0 §6.11 #length-cell, IMSC 1.1 §7.12.8).",
    example: Some("<style tts:fontSize=\"1c\"/>"),
    editions: &[
        checked(E::V1_0, "6.11", Shall).interpret(concat!(lengths!(), "Each attribute other than ebutts:linePadding with a length in c is reported. This holds for both profiles."), None),
        checked(E::V1_1, "7.12.8", Shall).interpret(concat!(lengths!(), "Each attribute other than ebutts:linePadding with a length in c is reported. This holds for both profiles."), None),
    ],
};

/// A length in c units without ttp:cellResolution on tt (1.0 §6.11,
/// should).
pub static CellResolutionMissing: Rule<E> = Rule {
    name: "CellResolutionMissing",
    category: Category::Subtitle,
    description: "A document that uses c (cell) units ought to set ttp:cellResolution on its tt element (IMSC 1.0 §6.11 #cellResolution).",
    example: Some("<style ebutts:linePadding=\"0.5c\"/> with no ttp:cellResolution on tt"),
    editions: &[
        checked(E::V1_0, "6.11", Should).interpret(concat!(lengths!(), "Reported once per document when a length in c is found (ebutts:linePadding included) and the root tt element has no ttp:cellResolution attribute."), None),
        absent(E::V1_1).verified().interpret("IMSC 1.1 keeps #cellResolution permitted with no provision of its own.", None),
    ],
};

/// A strictly negative length where the profile does not allow one (1.0
/// §6.11; 1.1 §8.4.5, Text Profile).
pub static NegativeLength: Rule<E> = Rule {
    name: "NegativeLength",
    category: Category::Subtitle,
    description: "IMSC 1.0 allows no length below zero (§6.11 #length-negative); the IMSC 1.1 Text Profile allows one in tts:disparity and tts:textShadow only (§8.4.5).",
    example: Some("<region tts:origin=\"-10% 80%\"/>"),
    editions: &[
        checked(E::V1_0, "6.11", Shall).interpret(concat!(lengths!(), "Each attribute with a length below zero is reported (a zero written with a minus sign is not), in either profile: #length-negative is in the table common to both."), None),
        checked(E::V1_1, "8.4.5", Shall).interpret(concat!(lengths!(), profile!(), "Under the Text Profile, each attribute other than tts:disparity and tts:textShadow with a length below zero is reported (a zero written with a minus sign is not). tts:shear takes a percentage that is not a length and is not read. The Image Profile has its own rule, ImageProfileNegativeLength."), None),
    ],
};

/// A strictly negative length outside tts:disparity in an Image Profile
/// document (1.1 §9.4.3).
pub static ImageProfileNegativeLength: Rule<E> = Rule {
    name: "ImageProfileNegativeLength",
    category: Category::Subtitle,
    description: "In the IMSC 1.1 Image Profile, tts:disparity is the only attribute that may take a length below zero (§9.4.3).",
    example: Some("<region tts:origin=\"-10px 900px\"/>"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 prohibits negative lengths in both profiles; that is checked by NegativeLength (§6.11).", None),
        checked(E::V1_1, "9.4.3", Shall).interpret(concat!(lengths!(), profile!(), "Under the Image Profile, each attribute other than tts:disparity with a length below zero is reported (a zero written with a minus sign is not)."), None),
    ],
};

/// tts:origin in units other than px or % (1.0 §7.4, 1.1 §8.4.7; Text
/// Profile).
pub static OriginUnits: Rule<E> = Rule {
    name: "OriginUnits",
    category: Category::Subtitle,
    description: "In the Text Profile, the lengths of tts:origin are in px or % only (IMSC 1.0 §7.4, which also rules out em by name; IMSC 1.1 §8.4.7).",
    example: Some("<region tts:origin=\"1em 2em\"/>"),
    editions: &[
        checked(E::V1_0, "7.4", Shall).interpret(concat!(lengths!(), profile!(), "Under the Text Profile, the keyword auto (the initial value) has no units and is accepted; any other tts:origin attribute with a part that is not a length in px or % is reported: em, rw, rh, or a keyword next to a length. A length in c is reported by CellUnitsOutsideLinePadding instead, so it is not reported twice."), None),
        checked(E::V1_1, "8.4.7", Shall).interpret(concat!(lengths!(), profile!(), "Under the Text Profile, the keyword auto (the initial value) has no units and is accepted; any other tts:origin attribute with a part that is not a length in px or % is reported: em, rw, rh, or a keyword next to a length. A length in c is reported by CellUnitsOutsideLinePadding instead, so it is not reported twice."), None),
    ],
};

/// tts:origin and tts:position in one document (1.1 §8.4.7, §8.4.8; Text
/// Profile).
pub static OriginWithPosition: Rule<E> = Rule {
    name: "OriginWithPosition",
    category: Category::Subtitle,
    description: "In the IMSC 1.1 Text Profile, a document may use tts:origin or tts:position, but not both (§8.4.7, which the clause after it repeats from the other side).",
    example: Some("<region tts:origin=\"10% 80%\"/> and <region tts:position=\"center bottom\"/>"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 builds on TTML1, which has no tts:position.", None),
        checked(E::V1_1, "8.4.7", Shall).interpret(concat!(profile!(), "Under the Text Profile, reported once per document when it holds at least one tts:origin and at least one tts:position attribute, on any elements; §8.4.8 says the same from the other side and is not reported again."), None),
    ],
};

/// tts:position in units other than px, % or rw/rh (1.1 §8.4.8; Text
/// Profile).
pub static PositionUnits: Rule<E> = Rule {
    name: "PositionUnits",
    category: Category::Subtitle,
    description: "In the IMSC 1.1 Text Profile, the lengths of tts:position are in px, %, rw or rh only (§8.4.8).",
    example: Some("<region tts:position=\"left 2em top 2em\"/>"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 builds on TTML1, which has no tts:position.", None),
        checked(E::V1_1, "8.4.8", Shall).interpret(concat!(lengths!(), profile!(), "Under the Text Profile, each tts:position attribute with a length in em, or a part that is neither a length nor one of the keywords left, center, right, top and bottom, is reported. A length in c is reported by CellUnitsOutsideLinePadding instead."), None),
    ],
};

/// rh on a horizontal or rw on a vertical component of tts:extent or
/// tts:position (1.1 §7.12.9).
pub static RootContainerUnitsWrongAxis: Rule<E> = Rule {
    name: "RootContainerUnitsWrongAxis",
    category: Category::Subtitle,
    description: "On tts:extent and tts:position, rw goes with widths and horizontal offsets and rh with heights and vertical offsets, never the other way round (IMSC 1.1 §7.12.9).",
    example: Some("<region tts:extent=\"80rh 10rh\"/>"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 builds on TTML1, which has no rw and rh units.", None),
        checked(E::V1_1, "7.12.9", Shall).interpret(concat!(lengths!(), "tts:extent is width then height, each part judged on its own, so a keyword in one (auto, fitContent) does not hide rh or rw in the other. In tts:position, a single length is horizontal; two parts are horizontal then vertical, unless the first is top or bottom or the second is left or right; in the three- and four-part forms an offset belongs to the edge keyword before it (left and right horizontal, top and bottom vertical). Both profiles."), None),
    ],
};

/// More than 4 shadows in tts:textShadow (1.1 §8.4.11; Text Profile).
pub static TextShadowTooMany: Rule<E> = Rule {
    name: "TextShadowTooMany",
    category: Category::Subtitle,
    description: "In the IMSC 1.1 Text Profile, a tts:textShadow lists at most 4 shadows (§8.4.11).",
    example: Some("<span tts:textShadow=\"1px 1px, 2px 2px, 3px 3px, 4px 4px, 5px 5px\">"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 builds on TTML1, which has no tts:textShadow.", None),
        checked(E::V1_1, "8.4.11", Shall).interpret(concat!(profile!(), "Under the Text Profile, the shadows of each tts:textShadow attribute are counted as its comma-separated parts (commas inside parentheses, as in rgb(), do not count); more than 4 is reported."), None),
    ],
};

/// White space between the parts of tts:fontFamily (1.1 §8.4.4; Text
/// Profile; should not).
pub static FontFamilyWhiteSpace: Rule<E> = Rule {
    name: "FontFamilyWhiteSpace",
    category: Category::Subtitle,
    description: "In the IMSC 1.1 Text Profile, the family names of tts:fontFamily ought to be separated by bare commas, with no spaces or tabs around them (§8.4.4).",
    example: Some("<style tts:fontFamily=\"Arial, proportionalSansSerif\"/>"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 has no provision on white space in tts:fontFamily.", None),
        checked(E::V1_1, "8.4.4", Should).interpret(concat!(profile!(), "The components are the comma-separated family names. Under the Text Profile, each tts:fontFamily attribute with a space or tab next to a separating comma (outside quotes) is reported. White space inside a family name (Times New Roman) is part of the name, not between components, and white space before the first or after the last name is not between components; neither is reported."), None),
    ],
};

/// A region without a tts:extent in px or % (1.0 §7.4; 1.1 §8.4.2 also
/// rw and rh; Text Profile).
pub static RegionExtent: Rule<E> = Rule {
    name: "RegionExtent",
    category: Category::Subtitle,
    description: "In the Text Profile, each region element carries its own tts:extent, in px or % (IMSC 1.0 §7.4), and under IMSC 1.1 also in rw or rh (§8.4.2). Under IMSC 1.1 an extent that reaches the region through a referenced or nested style, or from an initial element, is reported by RegionExtentFromStyle instead.",
    example: Some("<region xml:id=\"r1\" tts:origin=\"10% 80%\"/>"),
    editions: &[
        checked(E::V1_0, "7.4", Shall).interpret(concat!(lengths!(), profile!(), "Under the Text Profile, each region element of the TTML namespace (in head/layout or anywhere else) is read: reported when it has no tts:extent attribute of its own, or when a part of it is not a length in px or %, such as auto, em, rw or rh. An extent that reaches the region only through a referenced or nested style does not count: the clause puts the attribute on the region element itself. IMSC 1.2 (Annex L.2.2) later allows any way of associating the style; imferno reads that as a correction for IMSC 1.1 only (see RegionExtentFromStyle) and keeps the text of IMSC 1.0 as written. A length in c is reported by CellUnitsOutsideLinePadding instead."), None),
        checked(E::V1_1, "8.4.2", Shall).interpret(concat!(lengths!(), profile!(), "Under the Text Profile, each region element of the TTML namespace (in head/layout, or inline in the body) is read: reported when no tts:extent reaches it, by its own attribute, through a referenced or nested style or from an initial element, or when a part of the extent it gets is not a length in px, %, rw or rh, such as auto or em. A valid extent that reaches the region only through a referenced or nested style, or from an initial element, is reported by RegionExtentFromStyle instead, a warning. When the styles of a region cannot be resolved (a loop of references, a chain or a number of styles past what imferno follows), its extent is not known and it is not reported. A length in c is reported by CellUnitsOutsideLinePadding instead."), None),
    ],
};

/// A region whose tts:extent comes only through a referenced or nested
/// style (1.1 §8.4.2; Text Profile).
pub static RegionExtentFromStyle: Rule<E> = Rule {
    name: "RegionExtentFromStyle",
    category: Category::Subtitle,
    description: "In the IMSC 1.1 Text Profile, a region gets its tts:extent only through a referenced or nested style, or from an initial element, not from an attribute on the region element, as the text of §8.4.2 asks. IMSC 1.2 allows any way of associating the style (Annex L.2.2).",
    example: Some("<region xml:id=\"r1\" style=\"s1\"/> where style s1 sets tts:extent=\"80% 10%\""),
    editions: &[
        absent(E::V1_0).verified().interpret("Not checked under this rule for IMSC 1.0: §7.4 has the same text as IMSC 1.1 §8.4.2, and the later IMSC 1.2 text is not read back into IMSC 1.0, so such a region is reported by RegionExtent.", None),
        checked(E::V1_1, "8.4.2", Shall)
            .severity(crate::diagnostics::Severity::Warning)
            .reason("The clause says the tts:extent attribute shall be present on all region elements, which read literally asks for the attribute on the element. IMSC 1.2 (Annex L.2.2) allows the specified value to be set by any style association mechanism, such as nested styling, and that later text can be read as correcting IMSC 1.1 rather than changing it. The reading is contested, so it is a warning.")
            .interpret(concat!(lengths!(), profile!(), "Under the Text Profile, each region element of the TTML namespace with no tts:extent attribute of its own is read once the head has been read (a region may name a style defined after it): its specified tts:extent is worked out from the styles it references and then its nested style elements, in that order (TTML2 §10.4.4.2); when neither gives one, an initial element's tts:extent is taken. Reported when that gives an extent whose parts are all lengths in px, %, rw or rh. An extent from an initial element alone is reported here too, not by RegionExtent: TTML2 §10.4.4.2 ends by merging the initial values into the specified style set, and IMSC 1.2 (§9.5.2) notes only that the value is to be explicitly specified in the Document Instance, which an initial element does, so whether it meets §8.4.2 is as contested as a style. No extent, or one with another part (auto, em), is reported by RegionExtent. When the styles of a region cannot be resolved (a loop of references, a chain longer than imferno follows, a style past the number it keeps, more nested style elements than it reads), the extent is not known and neither rule reports the region. A length in c is reported by CellUnitsOutsideLinePadding instead."), None),
    ],
};

/// A region without a tts:extent in px (1.0 §8.4, 1.1 §9.4.2; Image
/// Profile).
pub static ImageProfileRegionExtent: Rule<E> = Rule {
    name: "ImageProfileRegionExtent",
    category: Category::Subtitle,
    description: "In the Image Profile, each region element carries its own tts:extent, in px (IMSC 1.0 §8.4 #extent-region, IMSC 1.1 §9.4.2).",
    example: Some("<region xml:id=\"r1\" tts:extent=\"80% 10%\"/>"),
    editions: &[
        checked(E::V1_0, "8.4", Shall).interpret(concat!(lengths!(), profile!(), "Under the Image Profile, each region element of the TTML namespace is read: reported when it has no tts:extent attribute of its own, or when a part of it is not a length in px. A length in c is reported by CellUnitsOutsideLinePadding instead."), None),
        checked(E::V1_1, "9.4.2", Shall).interpret(concat!(lengths!(), profile!(), "Under the Image Profile, each region element of the TTML namespace is read: reported when it has no tts:extent attribute of its own, or when a part of it is not a length in px. A length in c is reported by CellUnitsOutsideLinePadding instead."), None),
    ],
};

/// Image vocabulary in a Text Profile document (1.0 §7.4, 1.1 §6).
pub static TextProfileImage: Rule<E> = Rule {
    name: "TextProfileImage",
    category: Category::Subtitle,
    description: "A Text Profile document holds no images: none of the SMPTE-TT #image vocabulary (IMSC 1.0 §7.4, IMSC 1.1 §6), and under IMSC 1.1 no TTML image element either (#image, #image-png, #extent-image, #visibility-image; §6).",
    example: Some("<div smpte:backgroundImage=\"1.png\"> in a document whose descriptor names the Text Profile"),
    editions: &[
        checked(E::V1_0, "7.4", Shall).interpret(concat!(smpte_ns!(), profile!(), "Under the Text Profile, reported: the smpte:backgroundImage, smpte:backgroundImageHorizontal and smpte:backgroundImageVertical attributes and the smpte:image element, which make up the SMPTE-TT #image extension."), None),
        checked(E::V1_1, "6", Shall).interpret(concat!(smpte_ns!(), profile!(), "Under the Text Profile, reported: the smpte:backgroundImage, smpte:backgroundImageHorizontal and smpte:backgroundImageVertical attributes and the smpte:image element (SMPTE-TT #image), and the image element of the TTML namespace; #image-png, #extent-image and #visibility-image are uses of that element, so reporting it covers them."), None),
    ],
};

/// tts:fontSize with two different sizes (1.0 §7.4 Text Profile; 1.1 §6).
pub static AnamorphicFontSize: Rule<E> = Rule {
    name: "AnamorphicFontSize",
    category: Category::Subtitle,
    description: "A tts:fontSize of two lengths (#fontSize-anamorphic) is ruled out by the IMSC 1.0 Text Profile (§7.4) and, as its feature table leaves it out, by all of IMSC 1.1 (§6).",
    example: Some("<style tts:fontSize=\"40px 60px\"/>"),
    editions: &[
        checked(E::V1_0, "7.4", Shall).interpret(concat!(profile!(), "Under the Text Profile, each tts:fontSize attribute with two lengths is reported, also when the two are equal: TTML1 (D.1.32) defines the feature by the form of the value, two lengths, not by whether they differ. Under the Image Profile, tts:fontSize as a whole is prohibited (§8.4), which is not this rule."), None),
        checked(E::V1_1, "6", Shall).interpret("IMSC 1.1 prohibits every TTML2 feature its table does not list (§6), and #fontSize-anamorphic is not listed, in either profile. Each tts:fontSize attribute with two lengths is reported, also when the two are equal: the feature is defined by the form of the value (TTML1 D.1.32), not by whether the lengths differ.", None),
    ],
};

/// tts:textOutline with a blur radius (1.0 §7.4 Text Profile; 1.1 §6).
pub static BlurredTextOutline: Rule<E> = Rule {
    name: "BlurredTextOutline",
    category: Category::Subtitle,
    description: "A tts:textOutline with a blur radius (#textOutline-blurred) is ruled out by the IMSC 1.0 Text Profile (§7.4) and, as its feature table leaves it out, by all of IMSC 1.1 (§6).",
    example: Some("<span tts:textOutline=\"black 2px 1px\">"),
    editions: &[
        checked(E::V1_0, "7.4", Shall).interpret(concat!(profile!(), "Under the Text Profile, each tts:textOutline attribute with a second length (the blur radius) is reported, a radius of zero included: TTML1 (D.1.89) defines the feature by a blur radius being written, not by its size. Under the Image Profile, tts:textOutline as a whole is prohibited (§8.4), which is not this rule."), None),
        checked(E::V1_1, "6", Shall).interpret("IMSC 1.1 prohibits every TTML2 feature its table does not list (§6), and #textOutline-blurred is not listed, in either profile. Each tts:textOutline attribute with a second length (the blur radius) is reported, a radius of zero included: the feature is defined by a blur radius being written (TTML1 D.1.89), not by its size.", None),
    ],
};

/// A div inside a div in an Image Profile document (1.0 §8.4, 1.1 §6).
pub static ImageProfileNestedDiv: Rule<E> = Rule {
    name: "ImageProfileNestedDiv",
    category: Category::Subtitle,
    description: "An Image Profile document keeps its div elements flat: none sits inside another (#nested-div; IMSC 1.0 §8.4, IMSC 1.1 §6).",
    example: Some("<div><div smpte:backgroundImage=\"1.png\"/></div>"),
    editions: &[
        checked(E::V1_0, "8.4", Shall).interpret(concat!(profile!(), "Under the Image Profile, each div element of the TTML namespace with a div ancestor is reported."), None),
        checked(E::V1_1, "6", Shall).interpret(concat!(profile!(), "Under the Image Profile, each div element of the TTML namespace with a div ancestor is reported."), None),
    ],
};

/// smpte:backgroundImageHorizontal or smpte:backgroundImageVertical in an
/// Image Profile document (1.0 §8.4, 1.1 §9.4.5.2).
pub static BackgroundImageHorizontalVertical: Rule<E> = Rule {
    name: "BackgroundImageHorizontalVertical",
    category: Category::Subtitle,
    description: "An Image Profile document places its images without smpte:backgroundImageHorizontal or smpte:backgroundImageVertical (IMSC 1.0 §8.4, IMSC 1.1 §9.4.5.2).",
    example: Some("<div smpte:backgroundImage=\"1.png\" smpte:backgroundImageHorizontal=\"left\">"),
    editions: &[
        checked(E::V1_0, "8.4", Shall).interpret(concat!(smpte_ns!(), profile!(), "Under the Image Profile, each of the two attributes is reported, on any element. In a Text Profile document they are reported by TextProfileImage."), None),
        checked(E::V1_1, "9.4.5.2", Shall).interpret(concat!(smpte_ns!(), profile!(), "Under the Image Profile, each of the two attributes is reported, on any element. In a Text Profile document they are reported by TextProfileImage."), None),
    ],
};

/// smpte:image in an Image Profile document (1.0 §8.4, 1.1 §9.4.5.3).
pub static SmpteImageElement: Rule<E> = Rule {
    name: "SmpteImageElement",
    category: Category::Subtitle,
    description: "An Image Profile document does not embed images with the smpte:image element (IMSC 1.0 §8.4, IMSC 1.1 §9.4.5.3).",
    example: Some("<smpte:image imagetype=\"PNG\" encoding=\"Base64\" xml:id=\"img1\">iVBOR...</smpte:image>"),
    editions: &[
        checked(E::V1_0, "8.4", Shall).interpret(concat!(smpte_ns!(), profile!(), "Under the Image Profile, each smpte:image element is reported. In a Text Profile document it is reported by TextProfileImage."), None),
        checked(E::V1_1, "9.4.5.3", Shall).interpret(concat!(smpte_ns!(), profile!(), "Under the Image Profile, each smpte:image element is reported. In a Text Profile document it is reported by TextProfileImage."), None),
    ],
};

/// Clock times and offset times in one document (1.0 §6.11, should).
pub static MixedTimeExpressions: Rule<E> = Rule {
    name: "MixedTimeExpressions",
    category: Category::Subtitle,
    description: "A document ought to write all its times one way: only clock times or only offset times (IMSC 1.0 §6.11 #timing).",
    example: Some("<p begin=\"00:00:01:00\" end=\"48f\">"),
    editions: &[
        checked(E::V1_0, "6.11", Should).interpret("The time expressions are the values of the begin, end and dur attributes (no namespace) on any element. A value with a colon is a clock time; a number followed by h, m, s, ms, f or t is an offset time. Reported once per document when both kinds occur, with where each kind first occurs and how often.", None),
        absent(E::V1_1).verified().interpret("IMSC 1.1 dropped this recommendation; its #timing provision (§7.12.13) is only about which elements carry timing.", None),
    ],
};

/// Text, br or a background image with no timing on itself or an
/// ancestor (1.0 §6.11, 1.1 §7.12.13; should).
pub static ContentNotTimed: Rule<E> = Rule {
    name: "ContentNotTimed",
    category: Category::Subtitle,
    description: "Text, line breaks and background images ought to be timed by begin and end on their own element or one above it (IMSC 1.0 §6.11); IMSC 1.1 accepts dur in place of end (§7.12.13).",
    example: Some("<div><p>No timing on this line or above it</p></div>"),
    editions: &[
        checked(E::V1_0, "6.11", Should).interpret(concat!(smpte_ns!(), "The content elements are body, div, p, span and br of the TTML namespace. An element is reported when it holds text other than white space, has a br child, or carries smpte:backgroundImage, and begin or end is missing from both the element and all its ancestors (begin on one and end on another counts; dur does not stand in for end in IMSC 1.0). Each element once."), None),
        checked(E::V1_1, "7.12.13", Should).interpret(concat!(smpte_ns!(), "The content elements are body, div, p, span and br of the TTML namespace. An element is reported when it holds text other than white space, has a br child, or carries smpte:backgroundImage, and begin is missing from the element and all its ancestors, or both end and dur are (they may be on different ancestors). Each element once."), None),
    ],
};

// ── The Image Profile feature table ─────────────────────────────────────

/// What [`ImageProfileProhibitedFeature`] reads, in both editions.
macro_rules! image_features { () => { "Each attribute is read on any element (style, region, set and content elements alike) and reported with the features it uses, by the feature definitions: an attribute that is the vocabulary of a feature uses it (tts:color is #color, tts:fontFamily #fontFamily, and so on), and a value or form that a sub-feature names uses that one too (tts:fontStyle=\"italic\" is #fontStyle-italic, a tts:padding of two lengths #padding-2, a tts:fontFamily with a generic name #fontFamily-generic). tts:backgroundColor and tts:visibility use #backgroundColor-inline and #visibility-inline only on a span, which the profile also leaves out (#content); one that reaches a span through a referenced or inherited style is not resolved. A length in em is #length-em, read from the length attributes of the length rules, except the tts:extent of a region, which ImageProfileRegionExtent reports. tts:writingMode is reported for its vertical values only (tbrl, tblr, tb). Reported once per document, naming the features found. " }; }

/// Vocabulary of a prohibited Image Profile feature (1.0 §8.4, 1.1 §6).
pub static ImageProfileProhibitedFeature: Rule<E> = Rule {
    name: "ImageProfileProhibitedFeature",
    category: Category::Subtitle,
    description: "An Image Profile document uses none of the text features its feature table prohibits: no tts:color, tts:fontFamily, tts:fontSize, tts:textAlign, tts:padding and the like (IMSC 1.0 §8.4, IMSC 1.1 §6).",
    example: Some("<region xml:id=\"r1\" tts:extent=\"640px 80px\" tts:color=\"yellow\"/> in a document whose descriptor names the Image Profile"),
    editions: &[
        checked(E::V1_0, "8.4", Shall).interpret(concat!(profile!(), "Under the Image Profile, the features of the table whose disposition is prohibited: #backgroundColor-inline, #color, #direction, #displayAlign, #fontFamily (with -generic and -non-generic), #fontSize (with -anamorphic and -isomorphic), #fontStyle (with -italic and -oblique), #fontWeight (with -bold), #length-em, #lineHeight, #padding (with -1 to -4), #textAlign (with -absolute and -relative), #textDecoration (with -over, -through and -under), #textOutline (with -blurred and -unblurred), #unicodeBidi, #visibility-inline, #wrapOption and #writingMode-vertical, by their definitions in TTML1 Annex D. #nested-div and #nested-span have rules of their own (ImageProfileNestedDiv, and the p, span and br elements of ST 2067-2). ", image_features!()), None),
        checked(E::V1_1, "6", Shall).interpret(concat!(profile!(), "Under the Image Profile, the features of the table whose Image Profile disposition is prohibited: those of IMSC 1.0 (but #fontSize-anamorphic and #textOutline-blurred, which IMSC 1.1 prohibits in both profiles and AnamorphicFontSize and BlurredTextOutline report), and #bidi and #bidi-version-2 (tts:direction and tts:unicodeBidi; tts:writingMode with a horizontal value is #writingMode-horizontal, which the profile permits, so it is not read as #bidi), #displayAlign-region, -relative and -version-2, #fillLineGap (itts:fillLineGap), #initial (the initial element), #length-root-container-relative (a length in rw or rh), #padding-region and -version-2 (tts:padding on a body, div, p or span, the #padding-block and #padding-inline that TTML1 #padding lacks), #position, #ruby (tts:ruby), #rubyAlign (with -minimal) and #ruby-full (tts:rubyAlign=\"withBase\", the #rubyAlign-withBase that §6 does not list as partial support of #ruby-full), #rubyPosition, #rubyReserve, #shear, #textAlign-version-2, #textCombine, #textEmphasis (with -minimal for a value of keywords only, no colour and no quoted string), #textShadow and #unicodeBidi-version-2, by their definitions in TTML2 Annex E. ", image_features!()), None),
    ],
};

// ── Profile signalling ──────────────────────────────────────────────────

/// What [`ProfileSignalling`] reads, in both editions.
macro_rules! signalling { () => { "White space around a value is ignored. Nothing is reported when the Timed Text Descriptor names no IMSC profile designator. A signal that names the designator of the other profile than the descriptor's (Text for Image, or Image for Text) is reported: the document and its descriptor disagree, and which of them is wrong cannot be told from the files. " }; }

/// The document signals its profile other than IMSC recommends, or names
/// a different profile than its descriptor (1.0 §6.9, 1.1 §7.9.1; should).
pub static ProfileSignalling: Rule<E> = Rule {
    name: "ProfileSignalling",
    category: Category::Subtitle,
    description: "A document ought to signal the profile it conforms to: under IMSC 1.0 with ttp:profile on tt (or, for a document that is also EBU-TT-D, with ebuttm:conformsToStandard), and under IMSC 1.1 with ttp:contentProfiles naming exactly one of the Text and Image Profile designators (IMSC 1.0 §6.9, IMSC 1.1 §7.9.1).",
    example: Some("<tt ttp:profile=\"http://www.w3.org/ns/ttml/profile/imsc1/text\"> in a document whose descriptor names the Image Profile"),
    editions: &[
        checked(E::V1_0, "6.9", Should).interpret(concat!(profile!(), "The signals are the ttp:profile attribute of the tt element, the use attribute of each ttp:profile element, and the text of each ebuttm:conformsToStandard element (namespace urn:ebu:tt:metadata, its first 512 characters after leading white space), the first 32 of each kind of element. ", signalling!(), "An element that both names the other profile and is one IMSC 1.0 recommends against is shown once. IMSC 1.0 designators only (imsc1/text, imsc1/image). A document that names urn:ebu:tt:distribution:2014-01 in an ebuttm:conformsToStandard claims EBU-TT-D: it is reported when it has a ttp:profile attribute or element, or when no ebuttm:conformsToStandard names the designator of the descriptor's profile. A document with a ttp:profile element whose use is the SDP-US designator (http://www.w3.org/ns/ttml/profile/sdp-us) claims SDP-US: it is reported when it has a ttp:profile attribute. Any other document is reported when its tt element has no ttp:profile attribute, or one that names neither the descriptor's designator nor that of the other profile (that is the disagreement above), and for each ttp:profile element. Whether the document conforms to EBU-TT-D or SDP-US is not checked; the claim is taken as made."), None),
        checked(E::V1_1, "7.9.1", Should).interpret(concat!(profile!(), "The signal is the ttp:contentProfiles attribute of the tt element, the only one §7.9.1 names: a list of designators separated by white space, optionally inside all( ) (TTML2 §6.2.1). ttp:profile and ebuttm:conformsToStandard are not read under IMSC 1.1 (§7.9.2, on ebuttm:conformsToStandard, is not checked). ", signalling!(), "The IMSC 1.1 designators and, as an IMSC 1.0 document of a profile conforms to the same IMSC 1.1 profile (Annex I.6), the IMSC 1.0 ones. A ttp:contentProfiles on tt is reported unless exactly one of its values is the IMSC 1.1 designator of the descriptor's profile, or, when it names neither IMSC 1.1 designator, an IMSC 1.0 designator of that profile is among its values. A document without ttp:contentProfiles is not reported: the Notes of §7.9.1 point out that profiles such as EBU-TT-D prohibit the attribute and that TTML2 syntax is not recommended in documents also meant for TTML1-based profiles, and what else a document is meant for is not recorded in the files."), None),
    ],
};

/// The ttp:profile and ebuttm:conformsToStandard elements claim both the
/// Image and the Text Profile (1.0 §6.9).
pub static ProfileSignalBothProfiles: Rule<E> = Rule {
    name: "ProfileSignalBothProfiles",
    category: Category::Subtitle,
    description: "The ttp:profile and ebuttm:conformsToStandard elements of a document never claim both the Image and the Text Profile (IMSC 1.0 §6.9).",
    example: Some("<ebuttm:conformsToStandard>http://www.w3.org/ns/ttml/profile/imsc1/text</ebuttm:conformsToStandard> and <ebuttm:conformsToStandard>http://www.w3.org/ns/ttml/profile/imsc1/image</ebuttm:conformsToStandard>"),
    editions: &[
        checked(E::V1_0, "6.9", Shall).interpret("The use attribute of each ttp:profile element and the text of each ebuttm:conformsToStandard element (namespace urn:ebu:tt:metadata) are read, every one of them however many there are, white space around a value ignored; reported once per document when one names http://www.w3.org/ns/ttml/profile/imsc1/text and one http://www.w3.org/ns/ttml/profile/imsc1/image. The ttp:profile attribute is not counted, as the sentence names the elements; a ttp:profile attribute that disagrees with the descriptor is reported by ProfileSignalling. Read whatever profile the descriptor names.", None),
        absent(E::V1_1).verified().interpret("IMSC 1.1 §7.9 has no sentence on signalling both profiles.", None),
    ],
};

// ── Text alternatives ───────────────────────────────────────────────────

/// What [`AltTextInvalid`] reads.
macro_rules! alt_text { () => { "Each ittm:altText element (namespace http://www.w3.org/ns/ttml/profile/imsc1#metadata) is read: reported when its parent is not the metadata element of the TTML namespace, for each element inside it (its content is text only), for each attribute in no namespace (the default namespace of the syntax) or in a namespace of TTML or IMSC, and for an xml:space other than default or preserve. xml:id, xml:lang and attributes in other namespaces are accepted. " }; }

/// An ittm:altText that is not text only, has attributes it may not, or
/// is not a child of metadata (1.0 §6.7.4, 1.1 §7.8.4).
pub static AltTextInvalid: Rule<E> = Rule {
    name: "AltTextInvalid",
    category: Category::Subtitle,
    description: "An ittm:altText element holds text only, sits directly in a metadata element, and carries no attributes but xml:id, xml:lang, xml:space and attributes of foreign namespaces (IMSC 1.0 §6.7.4, IMSC 1.1 §7.8.4).",
    example: Some("<div><ittm:altText>A man runs</ittm:altText></div>"),
    editions: &[
        checked(E::V1_0, "6.7.4", Shall).interpret(concat!(alt_text!(), "The namespaces of TTML and IMSC are http://www.w3.org/ns/ttml and those that continue it with # or / (the parameter, styling and metadata namespaces, and the profile, feature and extension namespaces, the IMSC 1.0 ones among them)."), None),
        checked(E::V1_1, "7.8.4", Shall).interpret(concat!(alt_text!(), "The namespaces of TTML and IMSC are http://www.w3.org/ns/ttml and those that continue it with # or / (the parameter, styling and metadata namespaces, and the profile, feature and extension namespaces, the IMSC ones among them)."), None),
    ],
};

/// ittm:altText elements and altText named metadata items in one document
/// (1.1 §7.12.2, §7.12.3).
pub static AltTextWithAltTextItem: Rule<E> = Rule {
    name: "AltTextWithAltTextItem",
    category: Category::Subtitle,
    description: "A document gives text alternatives either with ittm:altText elements or with altText named metadata items, never both (IMSC 1.1 §7.12.2, which the clause after it repeats from the other side).",
    example: Some("<metadata><ittm:altText>A man runs</ittm:altText></metadata> and elsewhere <metadata><ttm:item name=\"altText\">A man runs</ttm:item></metadata>"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 builds on TTML1, which has no named metadata items.", None),
        checked(E::V1_1, "7.12.2", Shall).interpret("An altText named metadata item is a ttm:item element (namespace http://www.w3.org/ns/ttml#metadata) whose name attribute is altText. Reported once per document when it holds at least one such item and at least one ittm:altText element, anywhere; §7.12.3 says the same from the other side and is not reported again.", None),
    ],
};

/// A div with a background image and no text alternative (1.0 §8.3, 1.1
/// §9.4.5.1; should).
pub static BackgroundImageAltTextMissing: Rule<E> = Rule {
    name: "BackgroundImageAltTextMissing",
    category: Category::Subtitle,
    description: "In the Image Profile, a div showing an image with smpte:backgroundImage ought to hold a metadata element with an ittm:altText that gives the image as text (IMSC 1.0 §8.3, IMSC 1.1 §9.4.5.1).",
    example: Some("<div region=\"r1\" smpte:backgroundImage=\"1.png\"/>"),
    editions: &[
        checked(E::V1_0, "8.3", Should).interpret(concat!(smpte_ns!(), profile!(), "Under the Image Profile, each div of the TTML namespace with smpte:backgroundImage is reported unless one of its metadata children holds an ittm:altText child. Whether the text is a text alternative of the image is for a person to judge; an empty ittm:altText counts as present."), None),
        checked(E::V1_1, "9.4.5.1", Should).interpret(concat!(smpte_ns!(), profile!(), "Under the Image Profile, each div of the TTML namespace with smpte:backgroundImage is reported unless one of its metadata children holds an ittm:altText child or an altText named metadata item (a ttm:item whose name is altText): the clause names ittm:altText, but §7.8.4 gives the item the same meaning and §7.12.3 recommends against ittm:altText where IMSC 1.0.1 processors are not a concern, so either is accepted. Whether the text is a text alternative of the image is for a person to judge; an empty one counts as present."), None),
    ],
};

/// A div with an image element and no altText named metadata item (1.1
/// §9.4.4; should).
pub static ImageAltTextMissing: Rule<E> = Rule {
    name: "ImageAltTextMissing",
    category: Category::Subtitle,
    description: "In the IMSC 1.1 Image Profile, a div holding an image element ought to hold a metadata element with an altText named metadata item that gives the image as text (§9.4.4).",
    example: Some("<div region=\"r1\"><image src=\"1.png\" type=\"image/png\"/></div>"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 builds on TTML1, which has no image element.", None),
        checked(E::V1_1, "9.4.4", Should).interpret(concat!(profile!(), "Under the Image Profile, each div of the TTML namespace with an image child is reported unless one of its metadata children holds a ttm:item whose name is altText. Whether the text is a text alternative of the image is for a person to judge; an empty item counts as present."), None),
    ],
};

// ── The image element (IMSC 1.1) ────────────────────────────────────────

/// How the image element rules tell the element.
macro_rules! image_element { () => { "The image element is the element image of the TTML namespace (TTML2 §9.3.3); IMSC 1.0 builds on TTML1, which has none. In a Text Profile document it is reported by TextProfileImage. " }; }

/// An image element that is not a child of a div (1.1 §9.4.4).
pub static ImageElementParent: Rule<E> = Rule {
    name: "ImageElementParent",
    category: Category::Subtitle,
    description: "In the IMSC 1.1 Image Profile, an image element is presented only, as the child of a div (§9.4.4).",
    example: Some("<head><resources><image xml:id=\"i1\" src=\"1.png\" type=\"image/png\"/></resources></head>"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 builds on TTML1, which has no image element.", None),
        checked(E::V1_1, "9.4.4", Shall).interpret(concat!(image_element!(), profile!(), "Under the Image Profile, each image element whose parent is not a div of the TTML namespace is reported. This covers the image presentation context too: an image that defines an image for others to reference (in head, the image defining context of TTML2) has no div parent; an image child of a div is presented. An image child of a div with smpte:backgroundImage is reported by BackgroundImageWithImage."), None),
    ],
};

/// A div with more than one image child (1.1 §9.4.4).
pub static ImageElementMultiple: Rule<E> = Rule {
    name: "ImageElementMultiple",
    category: Category::Subtitle,
    description: "In the IMSC 1.1 Image Profile, a div holds at most one image element (§9.4.4).",
    example: Some("<div><image src=\"1.png\" type=\"image/png\"/><image src=\"2.png\" type=\"image/png\"/></div>"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 builds on TTML1, which has no image element.", None),
        checked(E::V1_1, "9.4.4", Shall).interpret(concat!(image_element!(), profile!(), "Under the Image Profile, the image children of each div of the TTML namespace are counted; each one after the first is reported."), None),
    ],
};

/// An image element without src (1.1 §9.4.4).
pub static ImageElementMissingSrc: Rule<E> = Rule {
    name: "ImageElementMissingSrc",
    category: Category::Subtitle,
    description: "In the IMSC 1.1 Image Profile, every image element has a src attribute (§9.4.4).",
    example: Some("<div><image type=\"image/png\"/></div>"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 builds on TTML1, which has no image element.", None),
        checked(E::V1_1, "9.4.4", Shall).interpret(concat!(image_element!(), profile!(), "Under the Image Profile, each image element without a src attribute (in no namespace) is reported. What a src references is checked by ImageNotPng and ImagePixelsNotSquare."), None),
    ],
};

/// An image element without type (1.1 §9.4.4).
pub static ImageElementMissingType: Rule<E> = Rule {
    name: "ImageElementMissingType",
    category: Category::Subtitle,
    description: "In the IMSC 1.1 Image Profile, every image element has a type attribute (§9.4.4).",
    example: Some("<div><image src=\"1.png\"/></div>"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 builds on TTML1, which has no image element.", None),
        checked(E::V1_1, "9.4.4", Shall).interpret(concat!(image_element!(), profile!(), "Under the Image Profile, each image element without a type attribute (in no namespace) is reported; its value is not compared with the image."), None),
    ],
};

/// An image element inside a div with smpte:backgroundImage (1.1
/// §9.4.5.1).
pub static BackgroundImageWithImage: Rule<E> = Rule {
    name: "BackgroundImageWithImage",
    category: Category::Subtitle,
    description: "In the IMSC 1.1 Image Profile, a div that shows an image with smpte:backgroundImage holds no image element at any depth (§9.4.5.1).",
    example: Some("<div smpte:backgroundImage=\"1.png\"><image src=\"2.png\" type=\"image/png\"/></div>"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 builds on TTML1, which has no image element.", None),
        checked(E::V1_1, "9.4.5.1", Shall).interpret(concat!(image_element!(), smpte_ns!(), profile!(), "Under the Image Profile, each image element with a div ancestor of the TTML namespace that has smpte:backgroundImage is reported."), None),
    ],
};

// ── Progressive decodability ────────────────────────────────────────────

/// What [`NotProgressivelyDecodable`] reads.
macro_rules! progressive { () => { "Read when the tt element has ittp:progressivelyDecodable=\"true\" (white space around it ignored; the attribute counts only on tt). Reported, each place once: a timing attribute (begin, end, dur or timeContainer, in no namespace) on an element of the TTML namespace that is head or inside head; a timing attribute on an element of the TTML namespace inside a p; and an element that refers to an element whose start tag comes later, by an xml:id reference in style, region or ttm:agent, in agent on ttm:actor, or (under IMSC 1.1) in animate, or by a #fragment in smpte:backgroundImage or (under IMSC 1.1) in the src of an image element. A reference to an id that no element has is not a forward reference and is not reported. Also reported, once: two intermediate synchronic documents A and B where A starts after B although A includes a p element that comes before every p element B includes; as \"any\" in the clause can be read as \"some\" or \"every\" p of B, it is reported only where it fails under both readings. The intermediate synchronic documents are worked out as for PresentedRegionsOverlap; a p is taken as included in A only when content selected into a region is in it, and every p that is active in B is taken as included in B, so that what is reported holds whatever is left out; the order is not checked where the intermediate synchronic documents are not worked out (see PresentedRegionsOverlap). At most 65536 xml:id values and 65536 unresolved references are kept; past that, later ones are not followed. " }; }

/// A document marked progressively decodable that is not (1.0 §6.7.2, 1.1
/// §7.8.2).
pub static NotProgressivelyDecodable: Rule<E> = Rule {
    name: "NotProgressivelyDecodable",
    category: Category::Subtitle,
    description: "A document whose tt element says ittp:progressivelyDecodable=\"true\" has no timing in head or below p, no element in it refers to one further on, and its intermediate synchronic documents start in the order of their p elements (IMSC 1.0 §6.7.2, IMSC 1.1 §7.8.2).",
    example: Some("<tt ittp:progressivelyDecodable=\"true\"> with <p style=\"s1\"> before <style xml:id=\"s1\"/>"),
    editions: &[
        checked(E::V1_0, "6.7.2", Shall).interpret(progressive!(), None),
        checked(E::V1_1, "7.8.2", Shall).interpret(progressive!(), None),
    ],
};

// ── Computed style values and region geometry ──────────────────────────
//
// The rules below resolve styles as the edition's TTML does
// (`mxf::ttml_style`): IMSC 1.0 by TTML1 §8.4, IMSC 1.1 by TTML2 §10.4.

/// How the computed-value rules resolve styles.
macro_rules! resolution { () => { "Styles are resolved as the style resolution of TTML says (TTML1 §8.4 for IMSC 1.0, TTML2 §10.4 for IMSC 1.1): the specified style set of an element is the specified style sets of the style elements of head/styling its style attribute names, in order (each of them its own references first, then its own attributes; a reference to no such element adds nothing), then for a region its nested style elements, then its own tts attributes; an inheritable property it does not specify comes from its parent, and for body from the region its content is flowed into, whose own unspecified inheritable properties take their initial values (under IMSC 1.1 the value an initial element gives, if any). The region an element is flowed into is the one its region attribute, or that of its nearest ancestor with one, names; when the document has no region elements it is the default region; an element that names another region than an ancestor does, or that is in no region while the document has regions, is not presented and is not checked. Relative values are computed against the element: percentages and em of tts:fontSize against the font size of the parent (of a region, against the cell size), one length against its height; c against the cell size, from ttp:cellResolution on tt (32 by 15 when absent); rw and rh (IMSC 1.1) against the root container. A length in px is a pixel of the root container that tts:extent on tt gives; without one, a comparison is made only where it holds whatever the size of the root container and of a pixel. Not read: the styles a set element gives for part of the time, a condition attribute, and an element whose style references loop, chain deeper than 64, number more than 64 in one attribute or reach a style past the first 4096; such an element is not checked. " }; }

/// A region that reaches outside the root container (1.0 §6.8.2, 1.1
/// §7.12.1.2).
pub static RegionOutsideRootContainer: Rule<E> = Rule {
    name: "RegionOutsideRootContainer",
    category: Category::Subtitle,
    description: "Every region lies within the root container: its origin and extent keep it inside the left, top, right and bottom edges (IMSC 1.0 §6.8.2, IMSC 1.1 §7.12.1.2).",
    example: Some("<region xml:id=\"r1\" tts:origin=\"50% 80%\" tts:extent=\"60% 10%\"/>"),
    editions: &[
        checked(E::V1_0, "6.8.2", Shall).interpret(concat!(resolution!(), "Each region element of head/layout (at most 1024) is read, in either profile: its computed tts:extent (auto is the whole root container) and tts:origin (auto is the top left corner), as lengths in px, % or c. Reported, naming the edges it crosses, when the region starts left of or above the root container or ends right of or below it. A region whose extent or origin uses em, or a value that is not two lengths, is not read."), None),
        checked(E::V1_1, "7.12.1.2", Shall).interpret(concat!(resolution!(), "Each region element of head/layout (at most 1024) is read, in either profile: its computed tts:extent (auto is the whole root container) and, as the Note of the clause says, its position: from tts:position when it has one (TTML2 §10.2.34: a percentage of the room the root container leaves beside the region, by the four-component equivalent of §10.3.33; it wins over tts:origin), else from tts:origin (auto is the top left corner), as lengths in px, %, c, rw or rh. Reported, naming the edges it crosses, when the region starts left of or above the root container or ends right of or below it. A region whose extent or position uses em or a keyword other than auto is not read; inline regions, which TTML2 has and IMSC 1.1 does not list, are not read either."), None),
    ],
};

/// tts:lineHeight="normal" (1.0 §7.4; Text Profile).
pub static LineHeightNormal: Rule<E> = Rule {
    name: "LineHeightNormal",
    category: Category::Subtitle,
    description: "In the IMSC 1.0 Text Profile, tts:lineHeight is not set to normal, as processors do not implement normal alike (§7.4, #lineHeight).",
    example: Some("<p tts:lineHeight=\"normal\">"),
    editions: &[
        checked(E::V1_0, "7.4", Should).interpret(concat!(profile!(), "Under the Text Profile, every tts:lineHeight attribute whose value is normal (white space around it ignored) is reported, on any element: style, region, set and content elements alike. A p that gets normal as the initial value, without any tts:lineHeight, is reported by ParagraphLineHeight instead."), None),
        absent(E::V1_1).verified().interpret("IMSC 1.1 §8.4.6 asks only that the specified style set of each p holds a tts:lineHeight other than normal, which ParagraphLineHeight checks; it has no sentence on the attribute as written.", None),
    ],
};

/// A p whose line height is the initial value (1.0 §7.4) or normal (1.1
/// §8.4.6); Text Profile.
pub static ParagraphLineHeight: Rule<E> = Rule {
    name: "ParagraphLineHeight",
    category: Category::Subtitle,
    description: "In the Text Profile, the line height of each p is set explicitly: not left to the initial value (IMSC 1.0 §7.4), and not normal (IMSC 1.1 §8.4.6).",
    example: Some("<p region=\"r1\">Hello</p> with no tts:lineHeight on it, its ancestors, its region or the styles they reference"),
    editions: &[
        checked(E::V1_0, "7.4", Should).interpret(concat!(resolution!(), profile!(), "Under the Text Profile, each presented p is reported whose specified style set gets tts:lineHeight by initial value fallback: when neither it, nor an ancestor up to body, nor the region it is flowed into specifies tts:lineHeight in any way (inline, by a referenced style, or for the region by a nested style). A p that specifies normal is reported by LineHeightNormal instead."), None),
        checked(E::V1_1, "8.4.6", Should).interpret(concat!(resolution!(), profile!(), "Under the Text Profile, each presented p is reported whose specified style set holds a tts:lineHeight of normal: one it, an ancestor or its region specifies, or the initial value normal when none does. An initial element that gives tts:lineHeight a value other than normal sets it for every p that does not specify one, so such a p is not reported: the clause asks for a value other than normal in the specified style set, which TTML2 §10.4.4.2 fills from the initial element."), None),
    ],
};

/// A span whose computed outline is thicker than a tenth of its computed
/// font size (1.0 §7.4, 1.1 §8.4.10; Text Profile).
pub static TextOutlineTooThick: Rule<E> = Rule {
    name: "TextOutlineTooThick",
    category: Category::Subtitle,
    description: "In the Text Profile, the computed tts:textOutline of a span is at most 10% of its computed tts:fontSize (IMSC 1.0 §7.4 #textOutline, IMSC 1.1 §8.4.10).",
    example: Some("<span tts:fontSize=\"1c\" tts:textOutline=\"black 0.2c\">"),
    editions: &[
        checked(E::V1_0, "7.4", Shall).interpret(concat!(resolution!(), profile!(), "Under the Text Profile, each presented span element is read: the thickness of its computed tts:textOutline (the first length; a percentage or em of the font size of the element that specifies it, c of the cell height, TTML1 §8.2.20; inherited as computed) against its computed tts:fontSize. Reported when the thickness is above a tenth of the font size; for a font size of two lengths, above a tenth of both. Text directly inside a p (an anonymous span) is not read, as the clause names span elements."), None),
        checked(E::V1_1, "8.4.10", Shall).interpret(concat!(resolution!(), profile!(), "Under the Text Profile, each presented span element is read: the thickness of its computed tts:textOutline (the first length; a percentage or em of the font size of the element that specifies it, c of the cell height, rw and rh of the root container, TTML2 §10.2.46; inherited as computed) against its computed tts:fontSize, with the special inheritance of TTML2 §10.2.21.1 (a ruby text container, and ruby text outside one, that sets no font size takes half that of its ruby container). Reported when the thickness is above a tenth of the font size; for a font size of two lengths, above a tenth of both. Text directly inside a p (an anonymous span) is not read, as the clause names span elements."), None),
    ],
};

/// A ruby container whose computed tts:rubyAlign is not center or
/// spaceAround (1.1 §8.4.9; Text Profile).
pub static RubyAlignValue: Rule<E> = Rule {
    name: "RubyAlignValue",
    category: Category::Subtitle,
    description: "In the IMSC 1.1 Text Profile, tts:rubyAlign computes to center or spaceAround (§8.4.9).",
    example: Some("<span tts:ruby=\"container\" tts:rubyAlign=\"start\">"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 builds on TTML1, which has no ruby.", None),
        checked(E::V1_1, "8.4.9", Shall).interpret(concat!(resolution!(), profile!(), "Under the Text Profile, each presented span whose specified style set gives tts:ruby the value container, the elements tts:rubyAlign applies to (TTML2 §10.2.36), is read: reported when its computed tts:rubyAlign, inherited from its ancestors, its region, an initial element or the initial value center, is start, end, spaceBetween or withBase. A value TTML2 does not define is not judged here."), None),
    ],
};

/// What [`BackgroundImageSize`] and [`ImageElementExtent`] compare with the
/// image.
macro_rules! image_size { () => { "The size of the image is the width and height of the IHDR chunk of the PNG file the Ancillary Resource holds (the Type 5 UUID of the URI, ST 2067-2 §5.4.5); a resource that is missing, encrypted, or has no IHDR chunk at its start is not compared. A fragment (an image inside the document) and a data: URL are not read. At most 4096 images are compared. " }; }

/// The image of smpte:backgroundImage is not the size of the px extent of
/// its region (1.0 §8.3, 1.1 §9.4.5.1; Image Profile).
pub static BackgroundImageSize: Rule<E> = Rule {
    name: "BackgroundImageSize",
    category: Category::Subtitle,
    description: "In the Image Profile, the image a div shows with smpte:backgroundImage is exactly as wide and high, in pixels, as the px tts:extent of the region the div is presented in (IMSC 1.0 §8.3, IMSC 1.1 §9.4.5.1).",
    example: Some("<region xml:id=\"r1\" tts:extent=\"640px 80px\"/> and <div region=\"r1\" smpte:backgroundImage=\"1.png\"/> where 1.png is 600 by 80 pixels"),
    editions: &[
        checked(E::V1_0, "8.3", Shall).interpret(concat!(resolution!(), smpte_ns!(), profile!(), image_size!(), "Under the Image Profile, each div of the TTML namespace with smpte:backgroundImage that is flowed into a region whose computed tts:extent is two lengths in px is read, and its image compared with that extent. A div in the default region (a document without regions), or in a region whose extent is not in px (ImageProfileRegionExtent reports that), is not compared: the clause compares with the tts:extent of the region in px."), None),
        checked(E::V1_1, "9.4.5.1", Shall).interpret(concat!(resolution!(), smpte_ns!(), profile!(), image_size!(), "Under the Image Profile, each div of the TTML namespace with smpte:backgroundImage that is flowed into a region whose computed tts:extent is two lengths in px is read, and its image compared with that extent. A div in the default region (a document without regions), or in a region whose extent is not in px (ImageProfileRegionExtent reports that), is not compared: the clause compares with the tts:extent of the region in px."), None),
    ],
};

/// An image element without tts:extent, or with one that is not that of
/// its region or the size of its image (1.1 §9.4.4; Image Profile).
pub static ImageElementExtent: Rule<E> = Rule {
    name: "ImageElementExtent",
    category: Category::Subtitle,
    description: "In the IMSC 1.1 Image Profile, every image element has a tts:extent, equal to the extent of the region it is presented in and to the size of its image in pixels (§9.4.4).",
    example: Some("<region xml:id=\"r1\" tts:extent=\"640px 80px\"/> and <div region=\"r1\"><image src=\"1.png\" type=\"image/png\" tts:extent=\"600px 80px\"/></div>"),
    editions: &[
        absent(E::V1_0).verified().interpret("IMSC 1.0 builds on TTML1, which has no image element.", None),
        checked(E::V1_1, "9.4.4", Shall).interpret(concat!(image_element!(), resolution!(), profile!(), image_size!(), "Under the Image Profile, each image element that is a child of a content element of body is read. Reported: an image element whose specified style set (its own attribute or a style it references) has no tts:extent; one whose tts:extent differs from the computed tts:extent of the region it is presented in (auto is the root container); and one whose tts:extent, resolved to pixels, differs from the size of the image its src names. An extent of keywords or em is not compared, nor one that cannot be put in pixels (no tts:extent on tt)."), None),
    ],
};

// ── Intermediate synchronic documents ──────────────────────────────────
//
// The rules below work out the intermediate synchronic documents
// (`mxf::ttml_isd`): IMSC 1.0 by TTML1 §9.3.3, IMSC 1.1 by TTML2
// §11.3.1.3.

/// How the intermediate synchronic documents are worked out.
macro_rules! isd { () => { "The intermediate synchronic documents are worked out from the timing of the body (TTML1 §10 for IMSC 1.0, TTML2 §12 for IMSC 1.1: begin, end and dur, par and seq containers, implicit durations, each element cut off at the end of its parent) and of the regions of head/layout (active from their begin, 0 when absent, to their end or the end of their dur; without either they never end); a document is taken to be shown only while body is active. Between two times at which some element or region becomes active or stops being active the document shows one intermediate synchronic document; an element active for no time is in none. Content selected into a region (TTML1 §9.3.3, TTML2 §11.3.1.3): text, a br element, under IMSC 1.1 an image element (also one without children, its source given by its src attribute: it is not empty), and under the Image Profile a div with smpte:backgroundImage (IMSC 1.0 §8.2.3, IMSC 1.1 §9.2.3), while it is active and the region is active, when it or its nearest ancestor with a region attribute names that region (an ancestor without a region attribute holds a descendant that names the region, so it is associated with it too), or the default region when the document has no regions. A presented region (IMSC 1.0 §6.8.1, IMSC 1.1 §7.12.1.1) is an active region whose computed tts:display is not none, tts:visibility not hidden and tts:opacity not 0, and that has content selected into it, or has tts:showBackground always (its initial value) and a tts:backgroundColor that is not transparent; its computed values come from its specified style set (referenced, nested and inline styles) and else, under IMSC 1.1, from an initial element, else their initial values. What cannot be decided is left out, so that a finding holds whatever the reading: a region whose styles cannot be resolved, that has a set or animate child or (IMSC 1.1) an animate or condition attribute, or whose begin, end or dur cannot be read, is never counted as presented; content under a condition attribute (IMSC 1.1), set and animate elements, and text directly in an element that is in no region are not counted as selected content. Not checked: a document whose timing is not evaluated (a time expression that cannot be read, the smpte time base in discontinuous marker mode, more than 100000 nodes or 64 levels), one with an inline region (a region element in body, TTML2 §11.3.1.2), and one with more than 1024 regions. " }; }

/// Two presented regions of an intermediate synchronic document overlap
/// (1.0 §6.8.2, 1.1 §7.12.1.2).
pub static PresentedRegionsOverlap: Rule<E> = Rule {
    name: "PresentedRegionsOverlap",
    category: Category::Subtitle,
    description: "No two regions presented at the same time share an area (IMSC 1.0 §6.8.2, IMSC 1.1 §7.12.1.2).",
    example: Some("<region xml:id=\"r1\" tts:origin=\"0% 0%\" tts:extent=\"60% 50%\" tts:backgroundColor=\"black\"/> and <region xml:id=\"r2\" tts:origin=\"40% 0%\" tts:extent=\"60% 50%\" tts:backgroundColor=\"black\"/>"),
    editions: &[
        checked(E::V1_0, "6.8.2", Shall).interpret(concat!(isd!(), resolution!(), "The place of each region is that RegionOutsideRootContainer reads (tts:origin and tts:extent, in px, % or c). Reported, each pair of regions once, when two regions presented in the same intermediate synchronic document share an area of more than zero: regions that only touch along an edge are not reported. Where the size of the root container is not known (no tts:extent on tt) a pair is reported only when the regions share an area whatever that size. At most 4194304 tests of a pair are made; past that, no overlap is reported."), None),
        checked(E::V1_1, "7.12.1.2", Shall).interpret(concat!(isd!(), resolution!(), "The place of each region is that RegionOutsideRootContainer reads (tts:position, else tts:origin, and tts:extent, in px, %, c, rw or rh), as the Note of the clause says. Reported, each pair of regions once, when two regions presented in the same intermediate synchronic document share an area of more than zero: regions that only touch along an edge are not reported. Where the size of the root container is not known (no tts:extent on tt) a pair is reported only when the regions share an area whatever that size. At most 4194304 tests of a pair are made; past that, no overlap is reported."), None),
    ],
};

/// An intermediate synchronic document presents more than 4 regions (1.0
/// §6.8.3, 1.1 §7.12.1.3).
pub static TooManyPresentedRegions: Rule<E> = Rule {
    name: "TooManyPresentedRegions",
    category: Category::Subtitle,
    description: "At most 4 regions are presented at the same time (IMSC 1.0 §6.8.3, IMSC 1.1 §7.12.1.3).",
    example: Some("five regions with tts:backgroundColor=\"black\", all active at once"),
    editions: &[
        checked(E::V1_0, "6.8.3", Shall).interpret(concat!(isd!(), "Reported for each intermediate synchronic document that presents more than 4 regions, naming them and when it starts."), None),
        checked(E::V1_1, "7.12.1.3", Shall).interpret(concat!(isd!(), "Reported for each intermediate synchronic document that presents more than 4 regions, naming them and when it starts."), None),
    ],
};

/// Image Profile: a presented region holds more than one div, or a div
/// that is not a presented image (1.0 §8.2.2, 1.1 §9.2.2).
pub static ImageProfileRegionDivs: Rule<E> = Rule {
    name: "ImageProfileRegionDivs",
    category: Category::Subtitle,
    description: "In the Image Profile, a presented region holds at most one div at a time, and that div shows an image (IMSC 1.0 §8.2.2, IMSC 1.1 §9.2.2).",
    example: Some("<div region=\"r1\" begin=\"0s\" end=\"2s\" smpte:backgroundImage=\"1.png\"/> and <div region=\"r1\" begin=\"1s\" end=\"3s\" smpte:backgroundImage=\"2.png\"/>"),
    editions: &[
        checked(E::V1_0, "8.2.2", Shall).interpret(concat!(isd!(), smpte_ns!(), profile!(), "Under the Image Profile, the divs a presented region holds in an intermediate synchronic document are the div elements of the TTML namespace, at any depth, above content selected into it (a div with smpte:backgroundImage holds itself). Reported: two divs held by one region in the same intermediate synchronic document (each div once per region), and a div held by a presented region that has no smpte:backgroundImage (a presented image, §8.2.1). A div around the div with the image is a second div the region holds, and one that shows no image: §8.2.2 limits the divs a region holds, whatever their nesting, and this is its literal reading. Past 1048576 pairs of a piece of content and a div above it, nothing is reported."), None),
        checked(E::V1_1, "9.2.2", Shall).interpret(concat!(isd!(), smpte_ns!(), image_element!(), profile!(), "Under the Image Profile, the divs a presented region holds in an intermediate synchronic document are the div elements of the TTML namespace, at any depth, above content selected into it (a div with smpte:backgroundImage holds itself, and an image element is content). Reported: two divs held by one region in the same intermediate synchronic document (each div once per region), and a div held by a presented region that has neither smpte:backgroundImage nor an image element child (a presented image, §9.2.1). A div around the div with the image is a second div the region holds, and one that shows no image: §9.2.2 limits the divs a region holds, whatever their nesting, and this is its literal reading. An image element is content also when it has no children. Past 1048576 pairs of a piece of content and a div above it, nothing is reported."), None),
    ],
};

// ── Hypothetical Render Model ──────────────────────────────────────────
//
// The Hypothetical Render Model runs over the intermediate synchronic
// documents (`mxf::ttml_hrm`, its per-character rates in
// `mxf::ttml_hrm_rates`).

/// How the Hypothetical Render Model is run.
macro_rules! hrm { () => { "The Hypothetical Render Model (IMSC 1.0 §9, IMSC 1.1 §10) is run over the intermediate synchronic documents, worked out as for PresentedRegionsOverlap, with the parameters of the edition: an initial painting delay of 1 s, BDraw 12 per second, GCpy 12 (a character whose Unicode Script is Latin, Greek, Cyrillic, Hebrew or Common, IMSC 1.1's 'base' read as Common) or 3, Ren 0.6 (a character of the CJK Unified Ideographs block, U+4E00 to U+9FFF) or 1.2, a glyph buffer of 1, ICpy 6 and IDec 2^20 pixels per second. Painting a document takes S/BDraw (S: the root container cleared, but for the first document, and for each presented region its area NSIZE times NBG, the number of elements that specify tts:backgroundColor among the region element and the div, p, span and br elements flowed into it), plus for each glyph NRGA (the square of its computed font size as a share of the root container height) over Ren when rendered, over GCpy when copied from the glyph buffer of the document before, plus for each image its pixels over IDec when decoded, its area NRGA over ICpy when copied from the document before; it starts when the document before is presented (the first: 1 s before it is presented) and must end by the time the document is presented. Where the text leaves a choice, the one that paints fastest is taken, so that what is reported fails under every reading: glyphs are told apart by character and computed font size only (other differences in style count as the same glyph), white space characters are left out, a glyph or image counts once per document however often it is drawn, an element that specifies tts:backgroundColor counts once, GCpy is 3 only for a character imferno is sure belongs to another script (imferno carries no Unicode Script data: it uses its own list of code point ranges, the letters of the Arabic, Syriac, Thaana, NKo, Samaritan, Mandaic, Armenian, Indic, Thai, Lao, Tibetan, Myanmar, Georgian, Ethiopic, Cherokee, Canadian Aboriginal, Khmer, Mongolian, Hangul, kana, Bopomofo, Yi and CJK ideograph blocks, without the punctuation and signs scripts share) and 12 for any other, a document that presents no region is left out and one with the same glyphs and images as the one before is taken with it, the first document is reported only when it also fails after an empty one that starts at 0, and a length or image size that cannot be put in a share of the root container (px without tts:extent on tt, an image resource that is missing or not read) counts as 0. The image size is the IHDR size of the PNG Ancillary Resource the URI names, or per axis the size of its region where that is smaller and known in pixels. Run only under the profile the Timed Text Descriptor names, and only where every input is known: not run on a document with a set, animate or audio element in body, (IMSC 1.1) a condition attribute, a region whose styles or timing are not read, content that is in no region, text whose computed font size is not known, more than 262144 content elements or 4194304 characters of text, or past 4194304 steps of the model; nor where the intermediate synchronic documents are not worked out. " }; }

/// The Hypothetical Render Model cannot paint an intermediate synchronic
/// document in time from the first one on, or its glyph buffer overflows
/// (1.0 §6.10, 1.1 §7.10).
pub static RenderModelExceeded: Rule<E> = Rule {
    name: "RenderModelExceeded",
    category: Category::Subtitle,
    description: "The Hypothetical Render Model runs over the document without error: each intermediate synchronic document is painted before it is presented, and the glyphs of each fit the glyph buffer (IMSC 1.0 §6.10, IMSC 1.1 §7.10).",
    example: Some("<p begin=\"0s\" end=\"2s\" tts:fontSize=\"300%\">Forty different letters, digits and signs at three times the size</p>"),
    editions: &[
        checked(E::V1_0, "6.10", Shall).interpret(concat!(hrm!(), "Reported, from the first intermediate synchronic document on: a document whose painting does not end by the time it is presented, and one whose distinct glyphs take more than the glyph buffer of 1. The size of the decoded image buffer is not checked: §9.4 gives it but names no error when it is exceeded."), None),
        checked(E::V1_1, "7.10", Shall).interpret(concat!(hrm!(), "IMSC 1.1 adds tts:textShadow to the style properties that tell glyphs apart; as glyphs are told apart by character and font size only, it changes nothing here. Reported, from the first intermediate synchronic document on: a document whose painting does not end by the time it is presented, and one whose distinct glyphs take more than the glyph buffer of 1. The size of the decoded image buffer is not checked: §10.4 gives it but names no error when it is exceeded."), None),
    ],
};

/// An intermediate synchronic document takes longer than the initial
/// painting delay to paint from scratch, so the model fails on a sequence
/// that starts there (1.0 §6.10, 1.1 §7.10).
pub static RenderModelLaterStart: Rule<E> = Rule {
    name: "RenderModelLaterStart",
    category: Category::Subtitle,
    description: "Each intermediate synchronic document can be painted from scratch within the initial painting delay of 1 s, as the Hypothetical Render Model applies to any sequence of consecutive intermediate synchronic documents, also one that starts there (IMSC 1.0 §6.10, IMSC 1.1 §7.10).",
    example: Some("a second subtitle that adds twelve spans with tts:backgroundColor to a first one, painted from scratch in more than 1 s"),
    editions: &[
        checked(E::V1_0, "6.10", Shall).severity(crate::diagnostics::Severity::Warning).reason("§6.10 asks that the model runs over any sequence of consecutive intermediate synchronic documents without error. \"Any sequence\" reads two ways: any sequence, starting at any intermediate synchronic document, so that a later document must also paint from scratch within the initial painting delay; or the sequence the document itself presents, from its first intermediate synchronic document on. This fails only under the first reading, so it is a warning.").interpret(concat!(hrm!(), "Reported: an intermediate synchronic document, after the first, that paints in time in the sequence from the first document on (else RenderModelExceeded reports it) but takes longer than the initial painting delay of 1 s when painted as the first of a sequence: no clearing, every glyph rendered and every image decoded."), None),
        checked(E::V1_1, "7.10", Shall).severity(crate::diagnostics::Severity::Warning).reason("§7.10 asks that the model runs over any sequence of consecutive intermediate synchronic documents without error. \"Any sequence\" reads two ways: any sequence, starting at any intermediate synchronic document, so that a later document must also paint from scratch within the initial painting delay; or the sequence the document itself presents, from its first intermediate synchronic document on. This fails only under the first reading, so it is a warning.").interpret(concat!(hrm!(), "Reported: an intermediate synchronic document, after the first, that paints in time in the sequence from the first document on (else RenderModelExceeded reports it) but takes longer than the initial painting delay of 1 s when painted as the first of a sequence: no clearing, every glyph rendered and every image decoded."), None),
    ],
};

// ── TTML validity (1.0 §4, 1.1 §4) ──────────────────────────────────────
//
// IMSC 1.0 §4 and IMSC 1.1 §4 define a Document Instance by TTML (§2.2 of
// TTML1 and TTML2), whose §3.1 asks that the document is a valid abstract
// document instance of the TTML Content document type (§4), after pruning
// the elements whose names are not of the vocabulary (with all they hold),
// white space in elements that are empty, and attributes in no TT
// namespace; TTML2 also prunes the attributes in a TT namespace that the
// element does not define. The tables are built from the text of each
// edition: TTML1 Second Edition (24 September 2013), which IMSC 1.0 cites,
// and TTML2 (8 November 2018), which IMSC 1.1 cites. Neither edition makes
// its schemas normative for validity, and they are not used. Each rule
// reports once per document, naming at most five places (line and column
// of the element, and what is there) and how many there are in all.

/// How the editions of the TTML validity rules read the document.
macro_rules! ttml_valid { () => { "IMSC 1.0 asks for a TTML1 Document Instance (TTML1 Second Edition, 24 September 2013, the edition IMSC 1.0 cites; TTML1 §3.1 and §4); IMSC 1.1 for a TTML2 one (TTML2 of 8 November 2018; TTML2 §3.1 and §4). The vocabulary, content models and attributes of each element are those of the XML Representation of the element in that edition's text (TTML1 §6 to §12, TTML2 §6 to §14); the schemas are not used. Before checking, an element whose name is not of the edition's vocabulary (foreign elements such as ittm:altText and smpte:image, and names of a TT namespace that the edition does not define, such as a TTML2 element in a TTML1 document) is left out with all it holds, as the pruning of §4 does; nothing inside it is checked or reported. " }; }

/// What [`TtmlNamespaceError`] reads.
macro_rules! ns_checks { () => { "Over every element of the document, foreign ones included: an element or attribute name with a prefix that no namespace declaration in scope binds, a name that is not a qualified name (more than one colon, or an empty prefix or local part), an element name with the prefix xmlns, a prefix declaration with an empty value (xmlns:p=\"\", which Namespaces in XML 1.0 does not allow), and two attributes of one element whose prefixes differ but bind the same namespace, with the same local name. A declaration that binds the prefix xml to another namespace, binds xmlns, or binds another prefix to the namespaces of xml or xmlns stops the XML reader; it is reported under this rule, as the reader stopped, so none of the other checks of the document run. Not checked: whether namespace names are absolute URIs. " }; }

/// What [`TtmlContentModelViolation`] reads.
macro_rules! content_checks { () => { "Reported: a document element other than tt; a child element of the vocabulary that the content model of its parent does not allow (a p directly in body, a region outside layout, a style in head, metadata after the content of a div), one in the wrong order (layout before styling in head, ttm:actor before ttm:name in ttm:agent), or one past an at-most-once term (two head elements in tt, two styling elements in head); and text other than XML white space in an element whose content model has no #PCDATA (white space alone is never reported, and in elements with #PCDATA text may come anywhere, as in mixed content). " }; }

/// What [`TtmlAttributeValueInvalid`] reads.
macro_rules! value_checks { () => { "Each attribute the element defines is checked against the value syntax the edition gives it, after leaving out white space at either end (which the grammars do not allow, but the XML Schema types of most of these attributes collapse). Attributes the element does not define are not checked here. Checked: begin, end and dur (and under TTML2 clipBegin and clipEnd) against the time expression grammar, with minutes up to 59, seconds up to 60, and, when tt gives ttp:frameRate or ttp:subFrameRate, frames and sub-frames below them; timeContainer; the IDREF and IDREFS syntax of region, style, ttm:agent and agent (NCNames); ttm:role (the listed roles and x- extensions); the enumerations of the metadata, profile and feature elements; xml:space; each ttp: parameter (enumerations, whole numbers above zero, two non-zero whole numbers); and each tts: style attribute: <color> (with white space allowed around the components of rgb( ) and rgba( ), components up to 255, and named colours in any case), <length> and the counts of lengths each attribute takes, <alpha> (an xsd:float), <integer>, font family lists (with white space allowed around the commas), the keyword sets, tts:textDecoration and tts:textOutline. Not checked: xml:lang, ttp:profile and other URIs, and the values that TTML1 Second Edition writes without white space but its Third Edition clarifies may have it, which are taken in both editions. " }; }

/// What [`TtmlIdInvalid`] reads.
macro_rules! id_checks { () => { "The xml:id of each element of the vocabulary (white space at either end left out) is checked to be an NCName (an XML Name without a colon), and to differ from the xml:id of every earlier element of the vocabulary; the second element is reported. The xml:id of an element left out by the pruning (ittm:altText, for one) is not read. At most 65536 xml:id values are kept; past that no duplicate is reported." }; }

/// What [`TtmlReferenceInvalid`] reads.
macro_rules! refs { () => { "Each IDREF of the style, region, ttm:agent and agent (of ttm:actor) attributes that an element defines is looked up among the xml:id values of the elements of the vocabulary, once the whole document is read, so a reference forward is resolved: an IDREF that names no element is reported, and one that names an element of the wrong kind or place: a style attribute must name a style element with a styling ancestor (not one nested in a region), a region attribute a region with a layout ancestor, ttm:agent and the agent of ttm:actor a ttm:agent that is a child of head or of a metadata child of head. A loop of chained style references (style elements inside styling whose style attributes lead back to themselves) is reported once per loop, at a style element on it. The recommendation that the same IDREF in a style or ttm:agent attribute has another one between its repeats is not checked. At most 65536 references and 65536 xml:id values are kept; past either, references are not reported as naming no element." }; }

/// Namespaces in XML is broken (1.0 §4, 1.1 §4).
pub static TtmlNamespaceError: Rule<E> = Rule {
    name: "TtmlNamespaceError",
    category: Category::Subtitle,
    description: "A Document Instance is a Reduced XML Infoset, whose elements and attributes have namespace names, so the document follows Namespaces in XML 1.0: every prefix is declared, names are qualified names, and no element has two attributes with the same namespace and local name (IMSC 1.0 §4 through TTML1 §3.1 and Appendix A, IMSC 1.1 §4 through TTML2 §3.1 and Appendix A).",
    example: Some("<tt xmlns=\"http://www.w3.org/ns/ttml\" ttx:lang=\"en\"> with no xmlns:ttx"),
    editions: &[
        checked(E::V1_0, "4", Shall).interpret(concat!(ns_checks!(), "The XML 1.0 well-formedness of the document is DocumentNotWellFormed."), None),
        checked(E::V1_1, "4", Shall).interpret(concat!(ns_checks!(), "The XML 1.0 well-formedness of the document is DocumentNotWellFormed (IMSC 1.1 §7.1)."), None),
    ],
};

/// An attribute in a TT namespace that the element does not define (1.0
/// §4).
pub static TtmlAttributeNotAllowed: Rule<E> = Rule {
    name: "TtmlAttributeNotAllowed",
    category: Category::Subtitle,
    description: "Each attribute of a TTML1 element that is unqualified or in a TT namespace is one the element defines (IMSC 1.0 §4 through TTML1 §3.1 and §4).",
    example: Some("<head tts:backgroundColor=\"black\">"),
    editions: &[
        checked(E::V1_0, "4", Shall).severity(crate::diagnostics::Severity::Warning).reason("TTML1 Second Edition, which IMSC 1.0 cites, prunes before validation only the attributes whose namespace is not one of its Table 1, so an attribute in a TT namespace (and an unqualified one) that the element does not take stays and makes the document invalid. The TTML1 Third Edition and TTML2 prune such attributes too, which the Third Edition presents as a clarification, so it is a warning.").interpret(concat!(ttml_valid!(), "The XML Representation of each TTML1 element lists its unqualified attributes by name, but takes some TT namespaces whole: any TT Parameter attribute on tt, any TT Style attribute on body, div, p, span, br, style and region (and a single one on set), any TT Metadata attribute on body, div, p, span, br and metadata. Reported: an unqualified attribute the element does not list (begin on style); an attribute in a TT namespace the element does not take at all: a tts: attribute on head, styling, layout or metadata, one other than tts:extent on tt, a ttp: attribute on any element but tt, a ttm: attribute other than ttm:role on region or on any element that takes no TT Metadata attribute, an attribute in the TT namespace itself or the TT Profile, Feature or Extension namespaces (which define no attributes); and a set element with more than one tts: attribute (TTML1 §11.1.1). An attribute in a namespace the element takes whole but with a local name TTML1 does not define (a tts: name of a later edition on p, a ttp: name of a later edition on tt) is not reported, and its value is not checked. Attributes of the XML namespace other than those an element lists (xml:base on most elements) are left alone, as the XML namespace is not one of Table 1. Foreign attributes are never reported. The value of an attribute reported here is not checked."), None),
        absent(E::V1_1).verified().interpret("TTML2 §4 prunes an attribute in a TT namespace that the element does not define before assessing validity, so such an attribute does not make a TTML2 document invalid, and IMSC 1.1 does not report it. Its value is not checked either.", None),
    ],
};

/// An element holds elements or text its content model does not allow
/// (1.0 §4, 1.1 §4).
pub static TtmlContentModelViolation: Rule<E> = Rule {
    name: "TtmlContentModelViolation",
    category: Category::Subtitle,
    description: "After pruning, the document element is tt and each element of the TTML vocabulary satisfies its content specification: which children it holds, in which order and how many, and whether it holds text (IMSC 1.0 §4 through TTML1 §3.1 and §4, IMSC 1.1 §4 through TTML2 §3.1 and §4).",
    example: Some("<body><p>Hello</p></body>, a p directly in body"),
    editions: &[
        checked(E::V1_0, "4", Shall).interpret(concat!(ttml_valid!(), content_checks!(), "The TTML1 element groups are those of Table 4 (Metadata.class: metadata, ttm:agent, ttm:copyright, ttm:desc, ttm:title; Animation.class: set; Block.class: div, p; Inline.class: span, br and text; Parameters.class: ttp:profile). metadata holds any element of the TT Metadata namespace."), None),
        checked(E::V1_1, "4", Shall).interpret(concat!(ttml_valid!(), content_checks!(), "The TTML2 element groups are those of Table 5-4 (Metadata.class adds ttm:item; Animation.class: animate, set; Embedded.class: audio, image; Layout.class: region, inline in div and p). Also reported: a ttp:profile with both ttp:features or ttp:extensions and ttp:profile children; a data element with both chunk and source children, with text and child elements, or with metadata but no chunk or source; a ttm:item with both text and ttm:item children."), None),
    ],
};

/// A required attribute is missing (1.0 §4, 1.1 §4).
pub static TtmlAttributeMissing: Rule<E> = Rule {
    name: "TtmlAttributeMissing",
    category: Category::Subtitle,
    description: "The attributes TTML requires are present: xml:lang on tt, type on ttm:agent and ttm:name, agent on ttm:actor, and the others each edition names (IMSC 1.0 §4 through TTML1 §3.1, IMSC 1.1 §4 through TTML2 §3.1).",
    example: Some("<tt xmlns=\"http://www.w3.org/ns/ttml\"> without xml:lang"),
    editions: &[
        checked(E::V1_0, "4", Shall).interpret(concat!(ttml_valid!(), "Reported: tt without xml:lang (TTML1 §7.1.1), ttm:agent and ttm:name without type (§12.1.5, §12.1.6), ttm:actor without agent (§12.1.7), and a set element without a tts: attribute (§11.1.1 gives it a single one). An empty xml:lang is present, and is not reported."), None),
        checked(E::V1_1, "4", Shall).interpret(concat!(ttml_valid!(), "Reported: tt without xml:lang (TTML2 §8.1.1), ttm:agent and ttm:name without type (§14.1.3, §14.1.7), ttm:actor without agent (§14.1.2), ttm:item without name (§14.1.6), and a region that is a child of layout, or an animate or set that is a child of animation (out-of-line), without xml:id (§11.1.2, §13.1.1, §13.1.3). Not checked: the attributes audio, font, image, source and data need when they have no src (§9)."), None),
    ],
};

/// An attribute value does not have its syntax (1.0 §4, 1.1 §4).
pub static TtmlAttributeValueInvalid: Rule<E> = Rule {
    name: "TtmlAttributeValueInvalid",
    category: Category::Subtitle,
    description: "The value of each attribute satisfies the type the edition declares for it: time expressions, lengths, colours, keywords, ID references and parameters (IMSC 1.0 §4 through TTML1 §3.1 and §4, IMSC 1.1 §4 through TTML2 §3.1 and §4).",
    example: Some("<p begin=\"1.5\" tts:color=\"#fff\">"),
    editions: &[
        checked(E::V1_0, "4", Shall).interpret(concat!(ttml_valid!(), value_checks!(), "Under TTML1 a length has the units px, em and c or is a percentage, and rw and rh are not lengths; wallclock time expressions are TTML2 only; a quoted font family name holds at least one character."), None),
        checked(E::V1_1, "4", Shall).interpret(concat!(ttml_valid!(), value_checks!(), "Under TTML2 a length may also be in rw or rh, a time expression may be wallclock( ), and also checked: the TTML2 style attributes (<extent> and <measure>, <position>, <border>, <font-variant>, <ruby-reserve>, <text-emphasis>, <text-shadow>, <percentage>, <non-negative-number> and the keyword sets), tta:gain, tta:pan, tta:pitch, tta:speak, the profile attributes on tt, animate, chunk, data and font attributes (calcMode, fill, keySplines, keyTimes, repeatCount, encoding, length, range, style, weight). A quoted font family name may be empty, a quoted string in tts:textEmphasis may hold white space, and the length of chunk and data may have a plus sign (xsd:nonNegativeInteger). Not checked: the values of a set or animate element, which are animation values; condition; src, type and format; backgroundImage beyond being non-empty."), None),
    ],
};

/// An xml:id is not an NCName, or is used twice (1.0 §4, 1.1 §4).
pub static TtmlIdInvalid: Rule<E> = Rule {
    name: "TtmlIdInvalid",
    category: Category::Subtitle,
    description: "Each xml:id is an NCName and no two elements have the same one, as the ID type of xml:id asks (IMSC 1.0 §4 through TTML1 §3.1, IMSC 1.1 §4 through TTML2 §3.1).",
    example: Some("<style xml:id=\"s1\"/><style xml:id=\"s1\"/>"),
    editions: &[
        checked(E::V1_0, "4", Shall).interpret(concat!(ttml_valid!(), id_checks!()), None),
        checked(E::V1_1, "4", Shall).interpret(concat!(ttml_valid!(), id_checks!()), None),
    ],
};

/// A reference names no element, or one of the wrong kind (1.0 §4, 1.1
/// §4).
pub static TtmlReferenceInvalid: Rule<E> = Rule {
    name: "TtmlReferenceInvalid",
    category: Category::Subtitle,
    description: "Each IDREF of a style attribute names a style element inside styling, of a region attribute a region inside layout, of ttm:agent and of the agent of ttm:actor a ttm:agent in head, and chained style references do not loop (IMSC 1.0 §4 through TTML1 §3.1, IMSC 1.1 §4 through TTML2 §3.1, which also has the animate attribute).",
    example: Some("<p style=\"s9\"> where no element has xml:id=\"s9\""),
    editions: &[
        checked(E::V1_0, "4", Shall).interpret(concat!(ttml_valid!(), refs!()), None),
        checked(E::V1_1, "4", Shall).interpret(concat!(ttml_valid!(), refs!(), " Under TTML2 also: each IDREF of an animate attribute names an animate or set element inside animation, and none comes twice in one animate attribute (§13.2.1)."), None),
    ],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &DocumentNotWellFormed,
    &EntityDeclaredOrReferenced,
    &ImageNotPng,
    &ImagePixelsNotSquare,
    &AspectRatioInvalid,
    &ProgressivelyDecodableInvalid,
    &ForcedDisplayInvalid,
    &ActiveAreaInvalid,
    &FillLineGapInvalid,
    &AspectRatioWithDisplayAspectRatio,
    &CellUnitsOutsideLinePadding,
    &CellResolutionMissing,
    &NegativeLength,
    &ImageProfileNegativeLength,
    &OriginUnits,
    &OriginWithPosition,
    &PositionUnits,
    &RootContainerUnitsWrongAxis,
    &TextShadowTooMany,
    &FontFamilyWhiteSpace,
    &RegionExtent,
    &RegionExtentFromStyle,
    &ImageProfileRegionExtent,
    &TextProfileImage,
    &AnamorphicFontSize,
    &BlurredTextOutline,
    &ImageProfileNestedDiv,
    &BackgroundImageHorizontalVertical,
    &SmpteImageElement,
    &MixedTimeExpressions,
    &ContentNotTimed,
    &ImageProfileProhibitedFeature,
    &ProfileSignalling,
    &ProfileSignalBothProfiles,
    &AltTextInvalid,
    &AltTextWithAltTextItem,
    &BackgroundImageAltTextMissing,
    &ImageAltTextMissing,
    &ImageElementParent,
    &ImageElementMultiple,
    &ImageElementMissingSrc,
    &ImageElementMissingType,
    &BackgroundImageWithImage,
    &NotProgressivelyDecodable,
    &RegionOutsideRootContainer,
    &LineHeightNormal,
    &ParagraphLineHeight,
    &TextOutlineTooThick,
    &RubyAlignValue,
    &BackgroundImageSize,
    &ImageElementExtent,
    &PresentedRegionsOverlap,
    &TooManyPresentedRegions,
    &ImageProfileRegionDivs,
    &RenderModelExceeded,
    &RenderModelLaterStart,
    &TtmlNamespaceError,
    &TtmlAttributeNotAllowed,
    &TtmlContentModelViolation,
    &TtmlAttributeMissing,
    &TtmlAttributeValueInvalid,
    &TtmlIdInvalid,
    &TtmlReferenceInvalid,
];
