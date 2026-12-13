//! Rule table: SMPTE ST 2052-1 (Timed Text Format, SMPTE-TT).
//!
//! ST 2067-2:2013 §5.4.2 asks for the timed text of a Timed Text Track
//! File to be one SMPTE-TT document as ST 2052-1 specifies it, and its
//! normative references name the 2010 edition. ST 2067-2:2016 and :2020
//! cite IMSC instead, so these rules run for ST 2067-2:2013 only.
//!
//! Two kinds of rules are here. ST 2052-1:2010 makes SMPTE-TT a profile of
//! TTML 1.0 (W3C Recommendation of 18 November 2010; §1, and §5.8, whose
//! profile takes the TTML dfxp-full profile as its baseline), so a SMPTE-TT
//! document is a TTML 1.0 Document Instance: the `Ttml*` rules check its
//! TTML 1.0 validity, from tables built from the TTML 1.0 text
//! (`mxf::ttml_valid`). ST 2052-1:2010 has no "shall" sentence of its own
//! that asks for this; the ST 2067-2:2013 §5.4.2 requirement does, and
//! names these rules. The other rules check what ST 2052-1:2010 itself
//! asks of the extension vocabulary (smpte:data, smpte:image,
//! smpte:information, smpte:backgroundImage and its position attributes)
//! and of the profile designator (`mxf::smpte_tt`).

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::Shall;
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::Category;

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2052-1 imferno knows.
    pub enum St2052_1Edition for Spec::St2052_1 {
        V2010 => "2010",
    }
}

type E = St2052_1Edition;

/// How the TTML 1.0 validity rules read the document.
macro_rules! ttml10 {
    () => {
        "A SMPTE-TT document is a document of the SMPTE profile of TTML 1.0 (ST 2052-1:2010 §1 and §5.8), so it is a TTML 1.0 Document Instance (TTML 1.0 of 18 November 2010, §3.1 and §4), whose Reduced XML Infoset is a Valid Abstract Document Instance of DFXP Content. The vocabulary, content models and attributes of each element are those of its XML Representation in the TTML 1.0 text (§6 to §12); the schemas are not used. Before checking, an element whose name is not of the TTML 1.0 vocabulary (smpte:image, smpte:data, smpte:information, the TimedTextResourceID of ST 2067-2, any other foreign element, and a name of a TT namespace that TTML 1.0 does not define, such as a TTML2 element) is left out with all it holds, as the pruning of TTML 1.0 §4 does; nothing inside it is checked or reported here. Checked for the timed text document of each Timed Text Track File under ST 2067-2:2013 only. Each rule reports once per document, naming at most five places (line and column, and what is there) and how many there are in all. "
    };
}

/// Namespaces in XML is broken (TTML 1.0 §3.1, Appendix A).
pub static TtmlNamespaceError: Rule<E> = Rule {
    name: "TtmlNamespaceError",
    category: Category::Subtitle,
    description: "A TTML 1.0 Document Instance is a Reduced XML Infoset, whose elements and attributes have namespace names, so the document follows Namespaces in XML: every prefix is declared, names are qualified names, and no element has two attributes with the same namespace and local name (ST 2052-1:2010 through TTML 1.0 §3.1 and its Appendix A).",
    example: Some("<tt xmlns=\"http://www.w3.org/ns/ttml\" ttx:lang=\"en\"> with no xmlns:ttx"),
    editions: &[checked(E::V2010, "5.8", Shall).interpret(
        concat!(
            ttml10!(),
            "Over every element of the document, foreign ones included: an element or attribute name with a prefix that no namespace declaration in scope binds, a name that is not a qualified name (more than one colon, or an empty prefix or local part), an element name with the prefix xmlns, a prefix declaration with an empty value (xmlns:p=\"\"), and two attributes of one element whose prefixes bind the same namespace, with the same local name. A declaration that misuses the reserved prefixes xml or xmlns stops the XML reader, and ST 2067-2:2013 TimedTextDocumentNotWellFormed reports it. Not checked: whether namespace names are absolute URIs."
        ),
        None,
    )],
};

/// An attribute in a TT namespace that the element does not define
/// (TTML 1.0 §4).
pub static TtmlAttributeNotAllowed: Rule<E> = Rule {
    name: "TtmlAttributeNotAllowed",
    category: Category::Subtitle,
    description: "Each attribute of a TTML 1.0 element that is unqualified or in a TT namespace is one the element defines (ST 2052-1:2010 through TTML 1.0 §3.1 and TTML 1.0 §4).",
    example: Some("<head tts:backgroundColor=\"black\">"),
    editions: &[checked(E::V2010, "5.8", Shall)
        .severity(crate::diagnostics::Severity::Warning)
        .reason("TTML 1.0 §4 prunes before validation only the attributes whose namespace is not one of its Table 1, so an attribute in a TT namespace (and an unqualified one) that the element does not take stays and makes the document invalid. The later TTML1 Third Edition and TTML2 prune such attributes too, and the Third Edition presents that as a clarification of what was meant, so the reading is contested and it is a warning.")
        .interpret(
            concat!(
                ttml10!(),
                "The XML Representation of each TTML 1.0 element lists its unqualified attributes by name, but takes some TT namespaces whole: any TT Parameter attribute on tt, any TT Style attribute on body, div, p, span, br, style and region (and a single one on set), any TT Metadata attribute on body, div, p, span, br and metadata, and ttm:role on region. Reported: an unqualified attribute the element does not list; an attribute in a TT namespace the element does not take at all (a tts: attribute on head, one other than tts:extent on tt, a ttp: attribute on any element but tt, an attribute in the TT namespace itself or the TT Profile, Feature or Extension namespaces, which define none); and a set element with more than one tts: attribute. An attribute in a namespace the element takes whole but with a local name TTML 1.0 does not define is not reported, and its value is not checked. Attributes of the XML namespace and foreign attributes (the smpte: attributes among them) are never reported. The value of an attribute reported here is not checked."
            ),
            None,
        )],
};

/// An element holds elements or text its content model does not allow
/// (TTML 1.0 §4).
pub static TtmlContentModelViolation: Rule<E> = Rule {
    name: "TtmlContentModelViolation",
    category: Category::Subtitle,
    description: "After pruning, the document element is tt and each element of the TTML 1.0 vocabulary satisfies its content specification: which children it holds, in which order and how many, and whether it holds text (ST 2052-1:2010 through TTML 1.0 §3.1 and TTML 1.0 §4).",
    example: Some("<body><p>Hello</p></body>, a p directly in body"),
    editions: &[checked(E::V2010, "5.8", Shall).interpret(
        concat!(
            ttml10!(),
            "Reported: a document element other than tt; a child element of the vocabulary that the content model of its parent does not allow (a p directly in body, a region outside layout, a style in head), one in the wrong order (layout before styling in head, metadata after the content of a div, ttm:actor before ttm:name), or one past an at-most-once term (two head elements in tt); and text other than XML white space in an element whose content model has no #PCDATA. The element groups are those of TTML 1.0 Table 4 (Metadata.class: metadata, ttm:agent, ttm:copyright, ttm:desc, ttm:title; Animation.class: set; Block.class: div, p; Inline.class: span, br and text; Parameters.class: ttp:profile); metadata holds any element of the TT Metadata namespace."
        ),
        None,
    )],
};

/// A required attribute is missing (TTML 1.0 §4).
pub static TtmlAttributeMissing: Rule<E> = Rule {
    name: "TtmlAttributeMissing",
    category: Category::Subtitle,
    description: "The attributes TTML 1.0 requires are present: xml:lang on tt, type on ttm:agent and ttm:name, agent on ttm:actor, and a TT Style attribute on set (ST 2052-1:2010 through TTML 1.0 §3.1).",
    example: Some("<tt xmlns=\"http://www.w3.org/ns/ttml\"> without xml:lang"),
    editions: &[checked(E::V2010, "5.8", Shall).interpret(
        concat!(
            ttml10!(),
            "Reported: tt without xml:lang (TTML 1.0 §7.1.1), ttm:agent and ttm:name without type (§12.1.5, §12.1.6), ttm:actor without agent (§12.1.7), and a set element without a tts: attribute (§11.1.1 gives it a single one). An empty xml:lang is present, and is not reported."
        ),
        None,
    )],
};

/// An attribute value does not have its syntax (TTML 1.0 §4).
pub static TtmlAttributeValueInvalid: Rule<E> = Rule {
    name: "TtmlAttributeValueInvalid",
    category: Category::Subtitle,
    description: "The value of each attribute satisfies the type TTML 1.0 declares for it: time expressions, lengths, colours, keywords, ID references and parameters (ST 2052-1:2010 through TTML 1.0 §3.1 and TTML 1.0 §4).",
    example: Some("<p begin=\"1.5\" tts:color=\"#fff\">"),
    editions: &[checked(E::V2010, "5.8", Shall).interpret(
        concat!(
            ttml10!(),
            "Each attribute the element defines is checked against its TTML 1.0 value syntax, after leaving out white space at either end. Checked: begin, end and dur against the <timeExpression> grammar (§10.3.1), with minutes up to 59, seconds up to 60, and, when tt gives ttp:frameRate or ttp:subFrameRate, frames and sub-frames below them; timeContainer; the IDREF and IDREFS syntax of region, style, ttm:agent and agent; ttm:role (the listed roles and x- extensions); the enumerations of the metadata, profile and feature elements; xml:space; each ttp: parameter; and each tts: style attribute against the values of its §8.2 table: <color> (components up to 255, named colours in any case; white space may come between the tokens, \"rgb\" and \"(\" among them, as §8.2 lets linear white space come between the tokens of a style value), <length> in px, em or c or a percentage and the number of lengths each attribute takes, <alpha>, <integer>, the keyword sets, tts:textDecoration, tts:textOutline, and tts:fontFamily as TTML 1.0 writes it: a comma-separated list of <genericFamilyName>, <quotedString> (in either quote, holding any character but that quote, an empty one included, no escapes) or <string> (any characters but quotes and commas), white space around the commas taken. Not checked: xml:lang, ttp:profile and other URIs, and the constraints TTML 1.0 states only in its prose on processing."
        ),
        None,
    )],
};

/// An xml:id is not an NCName, or is used twice (TTML 1.0 §4).
pub static TtmlIdInvalid: Rule<E> = Rule {
    name: "TtmlIdInvalid",
    category: Category::Subtitle,
    description: "Each xml:id of a TTML 1.0 element is an NCName and no two elements have the same one, as the ID type of xml:id asks (ST 2052-1:2010 through TTML 1.0 §3.1).",
    example: Some("<style xml:id=\"s1\"/><style xml:id=\"s1\"/>"),
    editions: &[checked(E::V2010, "5.8", Shall).interpret(
        concat!(
            ttml10!(),
            "The xml:id of each element of the vocabulary (white space at either end left out) is checked to be an NCName, and to differ from the xml:id of every earlier element of the vocabulary; the second element is reported. The xml:id of an element left out by the pruning (smpte:image, for one) is not read here. At most 65536 xml:id values are kept; past that no duplicate is reported."
        ),
        None,
    )],
};

/// A reference names no element, or one of the wrong kind (TTML 1.0 §4).
pub static TtmlReferenceInvalid: Rule<E> = Rule {
    name: "TtmlReferenceInvalid",
    category: Category::Subtitle,
    description: "Each IDREF of a style attribute names a style element inside styling, of a region attribute a region inside layout, of ttm:agent and of the agent of ttm:actor a ttm:agent element, and chained style references do not loop (ST 2052-1:2010 through the reference rules of TTML 1.0, among them TTML 1.0 §8.4.1 and TTML 1.0 §12.2.1).",
    example: Some("<p style=\"s9\"> where no element has xml:id=\"s9\""),
    editions: &[checked(E::V2010, "5.8", Shall).interpret(
        concat!(
            ttml10!(),
            "Each IDREF of the style, region, ttm:agent and agent (of ttm:actor) attributes that an element defines is looked up among the xml:id values of the elements of the vocabulary once the whole document is read: one that names no element is reported, and one that names an element of the wrong kind or place: a style attribute must name a style element with a styling ancestor (not one nested in a region), a region attribute a region with a layout ancestor, ttm:agent and the agent of ttm:actor a ttm:agent element anywhere in the document (TTML 1.0 §12.2.1 asks only for a ttm:agent of the same document; the later editions ask for one that is significant, a child of head or of its metadata, which is not asked here). A loop of chained style references is reported once per loop. At most 65536 references and 65536 xml:id values are kept; past either, references are not reported as naming no element."
        ),
        None,
    )],
};

/// The smpte:data elements are more than one, or out of place (§5.7.2).
pub static DataPlacement: Rule<E> = Rule {
    name: "DataPlacement",
    category: Category::Subtitle,
    description: "Only a single smpte:data element is present in a SMPTE-TT document, as a child element of the TTML head element (§5.7.2; clause 5.4.1 and Table 4 carry it in a TTML metadata element).",
    example: Some("<p><smpte:data encoding=\"Base64\" datatype=\"x-a\">AAAA</smpte:data></p>"),
    editions: &[checked(E::V2010, "5.7.2.1", Shall).interpret(
        "Reported: a second smpte:data element (and each after it), and a smpte:data element whose parent is neither the TTML head element (§5.7.2) nor a TTML metadata element (§5.4.1 and Table 4: binary data is carried with a TTML metadata element and smpte:data). The two clauses give different places, so either is taken: a smpte:data in a metadata element of head, of body or of a div is not reported, though §5.7.2 read on its own wants it a direct child of head. Elements are matched by expanded name (the SMPTE-TT namespace http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt), whatever the prefix, also inside foreign elements. Checked for the timed text of Timed Text Track Files under ST 2067-2:2013 only; once per document, naming at most five places.",
        None,
    )],
};

/// A smpte:image element is not a child of a TTML metadata element
/// (§5.7.3).
pub static ImagePlacement: Rule<E> = Rule {
    name: "ImagePlacement",
    category: Category::Subtitle,
    description: "Each smpte:image element present in a SMPTE-TT document is a child element of a TTML metadata element (§5.7.3).",
    example: Some("<div><smpte:image imagetype=\"PNG\" encoding=\"Base64\">iVBORw0KGgo=</smpte:image></div>"),
    editions: &[checked(E::V2010, "5.7.3.1", Shall).interpret(
        "Reported: a smpte:image element whose parent is not a metadata element of the TTML namespace, wherever it is (in head or in body). Matched by expanded name, whatever the prefix, also inside foreign elements. Checked for the timed text of Timed Text Track Files under ST 2067-2:2013 only; once per document, naming at most five places.",
        None,
    )],
};

/// The smpte:information elements are more than one, or out of place
/// (§5.7.4).
pub static InformationPlacement: Rule<E> = Rule {
    name: "InformationPlacement",
    category: Category::Subtitle,
    description: "Only a single smpte:information element is present in a SMPTE-TT document, as a child element of the TTML head element (§5.7.4).",
    example: Some("<body><smpte:information mode=\"Preserved\"/></body>"),
    editions: &[checked(E::V2010, "5.7.4.1", Shall).interpret(
        "Reported: a second smpte:information element (and each after it), and one outside head: its parent is neither the TTML head element nor a TTML metadata element that is a child of head. §5.7.4 asks for a child of head; the same words in §5.7.2 for smpte:data meet a Table 4 that carries smpte:data in a metadata element, so the standard does not use \"child element of head\" strictly, and a smpte:information in head's metadata is not reported. Matched by expanded name, whatever the prefix. Checked for the timed text of Timed Text Track Files under ST 2067-2:2013 only; once per document, naming at most five places.",
        None,
    )],
};

/// The content or the encoding attributes of smpte:data or smpte:image are
/// wrong (§5.7.2, §5.7.3).
pub static EncodedContentInvalid: Rule<E> = Rule {
    name: "EncodedContentInvalid",
    category: Category::Subtitle,
    description: "The content of smpte:data is a text string, the binary data in the encoding its encoding attribute names (§5.7.2); smpte:image likewise holds an image as Base64 text of the type its imagetype attribute names, PNG (clauses 5.7.3.1 and 5.5.5).",
    example: Some("<smpte:image imagetype=\"PNG\" encoding=\"Base64\">not base64!</smpte:image>"),
    editions: &[checked(E::V2010, "5.7.2", Shall).interpret(
        "For smpte:data and smpte:image elements (matched by expanded name). The XML Representations of §5.7.2.1 and §5.7.3.1 are read as requirements: §2 makes all text normative unless labelled informative or a Note, and they are neither. Reported: a child element; an encoding attribute whose value is not Base64, the only encoding the XML Representations of §5.7.2.1 and §5.7.3.1 define (compared in any case, as the examples of Table 4 and Table 10 write BASE64 and §2 puts tables before formal languages); an imagetype attribute of smpte:image other than PNG (§5.7.3.1, Table 9); text that is not Base64 as RFC 4648 §4 defines it (the 64-letter alphabet, a length a multiple of four, at most two padding characters, at the end), with XML white space left out, as the example of Table 6 breaks its Base64 text over lines; and, for a smpte:image of imagetype PNG, data that does not start with the PNG signature. The content is checked only when the encoding attribute is present and says Base64; an element without encoding or imagetype is not reported, as the XML Representations do not mark them required (the informative schema of Annex C does). Character references are taken as the character they stand for. Checked for the timed text of Timed Text Track Files under ST 2067-2:2013 only; once per document, naming at most five places.",
        None,
    )],
};

/// An attribute of smpte:information has a value it does not take
/// (§5.7.4).
pub static InformationValueInvalid: Rule<E> = Rule {
    name: "InformationValueInvalid",
    category: Category::Subtitle,
    description: "The attributes of smpte:information have the values §5.7.4 gives them: mode Enhanced or Preserved, threshold a real number, origin a URI or NONE.",
    example: Some("<smpte:information mode=\"Fast\" threshold=\"one twentieth\"/>"),
    editions: &[checked(E::V2010, "5.7.4.1", Shall).interpret(
        "Reported, after leaving out white space at either end: a mode other than Enhanced or Preserved (the XML Representation of §5.7.4.1), where Enhance and Preserve are taken too, as the prose of §5.1.2 and §5.7.4 names the modes so; a threshold that is not a real number (digits with an optional sign, decimal point and exponent; the lexical space of xs:float without INF and NaN, as §5.7.4 asks for a real number); an origin that is neither NONE nor a URI reference (RFC 2396: a character a URI cannot hold, such as a space, a quote or an angle bracket, or a % not followed by two hexadecimal digits). Not checked: whether the origin names the format the document was translated from (§5.7.4), and attributes in the SMPTE-TT namespace on the element, which §5.7.4.1 allows. Checked for the timed text of Timed Text Track Files under ST 2067-2:2013 only; once per document, naming at most five places.",
        None,
    )],
};

/// smpte:backgroundImage or its position attributes have a value their
/// tables do not give (§5.5.2 to §5.5.4).
pub static BackgroundImageValueInvalid: Rule<E> = Rule {
    name: "BackgroundImageValueInvalid",
    category: Category::Subtitle,
    description: "smpte:backgroundImage takes a URI or none (§5.5.2, Table 5), smpte:backgroundImageHorizontal and smpte:backgroundImageVertical a percentage, a length or a keyword (clause 5.5.3, Table 7; clause 5.5.4, Table 8).",
    example: Some("<div smpte:backgroundImage=\"my image.png\" smpte:backgroundImageHorizontal=\"middle\">"),
    editions: &[checked(E::V2010, "5.5.2", Shall).interpret(
        "On every element, for the attributes in the SMPTE-TT namespace, after leaving out white space at either end. smpte:backgroundImage: none, a URI reference, or one inside url( ), the <uri-specification> of XSL 1.1 that Table 5 names (the examples of ST 2052-1 write a bare URI, so both are taken); reported: an empty value, or a character a URI cannot hold (RFC 2396: a space, a quote, an angle bracket and the like, or a % not followed by two hexadecimal digits). smpte:backgroundImageHorizontal: a <percentage>, a <length>, left, center, right or inherit (Table 7). smpte:backgroundImageVertical: the same values (Table 8), and also top and bottom, the keywords of XSL 1.1 §7.8.6 whose semantics §5.5.4 adopts, since Table 8 repeats the horizontal keywords. A <length> is a signed number with a TTML 1.0 unit (px, em, c), as §5.7.1 has the grammar follow TTML, or an XSL 1.1 absolute unit (cm, mm, in, pt, pc), as the semantics are those of XSL; a <percentage> a signed number and %. Not checked: on which elements the attributes are written (§5.5.2 lets any element that takes TT Style attributes carry them). Checked for the timed text of Timed Text Track Files under ST 2067-2:2013 only; once per document, naming at most five places.",
        None,
    )],
};

/// A smpte:backgroundImage fragment names no element, or one that is not
/// smpte:image (§5.5.5).
pub static BackgroundImageReference: Rule<E> = Rule {
    name: "BackgroundImageReference",
    category: Category::Subtitle,
    description: "A smpte:backgroundImage URI with a #fragment refers to an element of the same document whose id is the fragment, and that element is a smpte:image element (§5.5.5).",
    example: Some("<div smpte:backgroundImage=\"#logo\"> where no smpte:image has xml:id=\"logo\""),
    editions: &[checked(E::V2010, "5.5.5", Shall).interpret(
        "A value with a # anywhere has a #fragment, which §5.5.5 has refer to an element of the same document, also when a document part comes before it (a.png#x). Its fragment (percent-escapes left as written) is looked up among the xml:id values of every element of the document, foreign ones included, once the whole document is read. Reported: no element has that xml:id, or the element that has it is not a smpte:image element. At most 65536 xml:id values and 65536 references are kept; past either, references are not reported. Checked for the timed text of Timed Text Track Files under ST 2067-2:2013 only; once per document, naming at most five places.",
        None,
    )],
};

/// The URI of an external background image does not end in .png
/// (§5.5.5).
pub static BackgroundImageExtension: Rule<E> = Rule {
    name: "BackgroundImageExtension",
    category: Category::Subtitle,
    description: "When smpte:backgroundImage refers to an image outside the document, the filename extension in the URI matches the encoding type of the image (§5.5.5). ST 2067-2:2013 §5.4.5 has every image resource be PNG, so the extension is always .png.",
    example: Some("<div smpte:backgroundImage=\"subtitle1.jpg\">"),
    editions: &[checked(E::V2010, "5.5.5", Shall).interpret(
        "A smpte:backgroundImage value with no # in it (and not none) refers to an image outside the document; a value with a # is a reference into the document (§5.5.5, see BackgroundImageReference) and its file name is not checked. The last path segment of the URI (after a url( ) wrapper and a query are taken off) must end in .png, in any case. ST 2067-2:2013 §5.4.5 has every image resource of a Timed Text Track File be PNG with the MIME type image/png, the one type of Table 9, so every external image of a 2013 document uses that type and its URI needs the .png extension; a URI with no extension (a urn:uuid, for one) does not match. Checked for the timed text of Timed Text Track Files under ST 2067-2:2013 only; once per document, naming at most five places.",
        None,
    )],
};

/// The document does not reference the SMPTE-TT profile designator
/// (§5.8).
pub static ProfileDesignator: Rule<E> = Rule {
    name: "ProfileDesignator",
    category: Category::Subtitle,
    description: "The SMPTE-TT profile is referenced in a conforming SMPTE-TT document by the designator http://www.smpte-ra.org/schemas/2052-1/2010/profiles/smpte-tt-full, used as the TTML profile designators are (§5.8).",
    example: Some("<tt ttp:profile=\"http://www.w3.org/ns/ttml/profile/dfxp-full\">"),
    editions: &[checked(E::V2010, "5.8", Shall)
        .severity(crate::diagnostics::Severity::Warning)
        .reason("The sentence reads either as asking every conforming document to reference the profile, or as naming the designator by which the profile is referenced when it is; the next sentence says the designator may be used as TTML designators are, which fits the second reading. The reading is contested, so it is a warning.")
        .interpret(
            "Reported when the document references the designator neither in the ttp:profile attribute of tt nor in the use attribute of a ttp:profile element (the two ways TTML 1.0 §5.2 gives), after leaving out white space at either end. Checked for the timed text of Timed Text Track Files under ST 2067-2:2013 only; once per document.",
            None,
        )],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &TtmlNamespaceError,
    &TtmlAttributeNotAllowed,
    &TtmlContentModelViolation,
    &TtmlAttributeMissing,
    &TtmlAttributeValueInvalid,
    &TtmlIdInvalid,
    &TtmlReferenceInvalid,
    &DataPlacement,
    &ImagePlacement,
    &InformationPlacement,
    &EncodedContentInvalid,
    &InformationValueInvalid,
    &BackgroundImageValueInvalid,
    &BackgroundImageReference,
    &BackgroundImageExtension,
    &ProfileDesignator,
];
