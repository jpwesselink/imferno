//! Requirements of SMPTE ST 2052-1 (Timed Text Format, SMPTE-TT), edition
//! 2010, which ST 2067-2:2013 cites for the timed text of a Timed Text
//! Track File (§5.4.2). ST 2067-2:2016 and :2020 cite IMSC instead.
//!
//! Most of the standard is about translating legacy caption formats and
//! about what presentation and transformation processors do; those
//! sentences are not applicable to the files, or, where they say what a
//! translated document must hold, cannot be checked without the legacy data
//! it came from. What a document must hold of the SMPTE-TT vocabulary
//! (smpte:data, smpte:image, smpte:information, smpte:backgroundImage) and
//! of the profile designator is checked by the rules of this standard.
//!
//! ST 2052-1:2010 has no sentence of its own that asks a document to be a
//! valid TTML 1.0 Document Instance: its §1 and §5.8 make SMPTE-TT a
//! profile of TTML 1.0, and ST 2067-2:2013 §5.4.2 asks for a SMPTE-TT
//! document. The TTML 1.0 validity rules of this standard are named by
//! that ST 2067-2 requirement and listed here as uncounted. The m608 and
//! m708 vocabularies belong to SMPTE RP 2052-10 and RP 2052-11 and the 2013
//! edition of ST 2052-1, not to this edition, so they have no rows.

use super::ReqStrength::{Shall, Should};
use super::{c, na, nc, nm, nm_part, part, Entry, Uncounted};
use super::{DEF, FREE_TEXT, MEANING, PROCESS, READERS, SPECS};

/// What a translated document holds depends on the legacy data.
const LEGACY: &str = "whether a document was translated from a legacy format, from which one, and what that format held is not delivered with the document, so what the translation must preserve or record cannot be checked";
/// The encoded text of smpte:data, as far as it is read.
const ENCODED: &str = "a child element, an encoding other than Base64 and text that is not Base64 are reported; the text of an element without an encoding attribute is not read, as the XML Representation does not mark the attribute required";
/// Values of the background image attributes, as far as they are read.
const BACKGROUND: &str = "the value is checked against the values the table gives (BackgroundImageValueInvalid); that the style applies to div only is for presentation processors";

pub(crate) static ENTRIES: &[Entry] = &[
    // 5.1 Translation Modes
    nm(&["5.1.2"], Shall, "The translation mode is recorded in the smpte:information element", LEGACY),
    nm(&["5.1.2"], Shall, "A translated document uses one translation mode exclusively", LEGACY),
    na(&["5.1.2.1"], Shall, "Preserve mode converts all legacy data so the rendering is as close to the original as the formats allow", PROCESS),
    nm(&["5.1.2.1"], Shall, "In Preserve mode, a feature of the original that no SMPTE-TT feature captures is indicated with smpte:information in the header", LEGACY),
    na(&["5.1.2.1"], Shall, "The translation goes on preserving as much as possible of the rest of the document", PROCESS),
    na(&["5.1.2.2"], Shall, "Enhance mode uses SMPTE-TT to convey the semantic information of the legacy data", PROCESS),
    nm(&["5.1.2.2"], Shall, "In Enhance mode, content in one style in the legacy data is translated to one common style", LEGACY),
    // 5.2 Default Styles
    na(&["5.2"], Shall, "The initial style values of Table 1 (tts:color white) apply when style inheritance is computed", READERS),
    na(&["5.2"], Shall, "A document with no region is presented with the initial values of Table 2", READERS),
    // 5.4 Tunneling Transport
    part(&["5.4.1"], Shall, "Binary data is converted to a text format that XML can hold", ENCODED, &["EncodedContentInvalid"]),
    part(&["5.4.1"], Shall, "Binary data is carried with a TTML metadata element and the smpte:data element, as Table 4 shows", "a smpte:data element outside a metadata element and outside head is reported; one directly in head is taken, as §5.7.2 puts it there; binary data carried in other foreign elements is not recognised as such", &["DataPlacement"]),
    // 5.5 Pre-rendered Backgrounds
    na(&["5.5.2"], Shall, "smpte:backgroundImage specifies the style property of the background image of an area", DEF),
    part(&["5.5.2"], Shall, "smpte:backgroundImage applies as a style only to div (Table 5), with a <uri-specification> or none as its value", BACKGROUND, &["BackgroundImageValueInvalid"]),
    na(&["5.5.2"], Shall, "The background image style follows the semantics of XSL 1.1 §7.8.3", READERS),
    na(&["5.5.3"], Shall, "smpte:backgroundImageHorizontal specifies the style property of the horizontal position of the background image", DEF),
    part(&["5.5.3"], Shall, "smpte:backgroundImageHorizontal applies as a style only to div (Table 7), with a percentage, a length, left, center, right or inherit as its value", BACKGROUND, &["BackgroundImageValueInvalid"]),
    na(&["5.5.4"], Shall, "smpte:backgroundImageVertical specifies the style property of the vertical position of the background image", DEF),
    part(&["5.5.4"], Shall, "smpte:backgroundImageVertical applies as a style only to div (Table 8), with the values Table 8 gives", "the value is checked against the values of Table 8 and the top and bottom of XSL 1.1, since Table 8 repeats the horizontal keywords (BackgroundImageValueInvalid); that the style applies to div only is for presentation processors", &["BackgroundImageValueInvalid"]),
    c(&["5.5.5"], Shall, "A smpte:backgroundImage URI with a #fragment refers to an element of the same document with that id", &["BackgroundImageReference"]),
    c(&["5.5.5"], Shall, "The element a fragment refers to is a smpte:image element", &["BackgroundImageReference"]),
    na(&["5.5.5"], Shall, "The data in that smpte:image element is treated as an encoded image in the format the element defines", READERS),
    na(&["5.5.5"], Shall, "When referencing or decoding the image fails, tts:backgroundColor is used", READERS),
    nm_part(&["5.5.5"], Shall, "A URI without a fragment refers to an external image resource", "how a URI maps to a resource is left to the container; under ST 2067-2 each image is an Ancillary Resource of the Track File, which ST 2067-2 checks", &["ST2067-2/TimedTextImageResourceMissing"]),
    nm(&["5.5.5"], Shall, "The reference resolves to an image of the pre-rendered content of the area", MEANING),
    c(&["5.5.5"], Shall, "The filename extension of an external image URI matches the image type, .png for PNG (Table 9)", &["BackgroundImageExtension"]),
    na(&["5.5.5"], Shall, "Presentation processors support the image formats of Table 9", READERS),
    na(&["5.5.6"], Shall, "The image is rendered as the XSL background-image trait", READERS),
    na(&["5.5.6"], Shall, "The minimum height and width of the area are the intrinsic size of the image", READERS),
    na(&["5.5.6"], Should, "The foreground colour for additional marks is transparent", READERS),
    na(&["5.5.6"], Shall, "background-repeat is taken to be no-repeat", READERS),
    na(&["5.5.6"], Shall, "The image is not scaled, and the background colour shows around it", READERS),
    nc(&["5.5.6"], Should, "Authors size the div to match the pre-rendered image", "not compared: the size of the region a div with smpte:backgroundImage is flowed into is not read against the size of its image under SMPTE-TT"),
    // 5.6 Font resolution
    na(&["5.6"], Shall, "A system delivering SMPTE-TT defines how font family names map to font resources", SPECS),
    // 5.7 SMPTE Metadata XML Vocabulary
    nm(&["5.7.2"], Shall, "smpte:data records the binary data of the input format the document was made from", FREE_TEXT),
    part(&["5.7.2"], Shall, "The content of smpte:data is text: the binary data in the encoding its encoding attribute names", ENCODED, &["EncodedContentInvalid"]),
    nc(&["5.7.2.1"], Shall, "A private data type has a datatype value with the prefix x-", "not checked: the datatype values the mapping RPs define are not listed in imferno, so a value without x- cannot be told from a defined one"),
    part(&["5.7.2.1"], Shall, "A document has only one smpte:data element, a child of head", "a second smpte:data and one outside head and outside any metadata element are reported; one in a metadata element (of head or of body) is taken, as §5.4.1 and Table 4 put it there", &["DataPlacement"]),
    na(&["5.7.2.1"], Shall, "The presentation semantics of smpte:data are the reconstitution of the legacy format", READERS),
    na(&["5.7.2.1"], Shall, "Transformation engines keep smpte:data only when they keep the presentation semantics, and remove it otherwise", PROCESS),
    nm(&["5.7.3"], Shall, "smpte:image records a pre-rendered image whose text or font is not available", MEANING),
    c(&["5.7.3.1"], Shall, "Each smpte:image element is a child of a TTML metadata element", &["ImagePlacement"]),
    part(&["5.7.3.1"], Shall, "The content of smpte:image is a PNG image (imagetype PNG) as Base64 text (encoding Base64), as its XML Representation gives", "the XML Representation is normative (§2); an imagetype other than PNG, an encoding other than Base64, a child element, text that is not Base64 and PNG data that does not start with the PNG signature are reported; the rest of the PNG data is not decoded, and the text of an element without an encoding attribute is not read, as the XML Representation does not mark the attributes required", &["EncodedContentInvalid"]),
    na(&["5.7.3.1"], Shall, "The presentation semantics of smpte:image are those of §5.5.2", READERS),
    nm(&["5.7.4"], Shall, "smpte:information records the details of the conversion, among them the data type translated from", FREE_TEXT),
    part(&["5.7.4.1"], Shall, "A document has only one smpte:information element, a child of head", "a second smpte:information and one outside head are reported; one in a metadata element of head is taken, as §5.7.2 and Table 4 do not use \"child element of head\" strictly", &["InformationPlacement"]),
    na(&["5.7.4.1"], Shall, "Transformation engines keep smpte:information only when they keep the presentation semantics, and remove it otherwise", PROCESS),
    na(&["5.7.4.1"], Shall, "The default of origin is NONE", DEF),
    nm_part(&["5.7.4.1"], Shall, "origin is NONE only for a document not translated from prior data, and a specific value otherwise", "that the value is NONE or a URI is checked; whether the document was translated is not recorded elsewhere", &["InformationValueInvalid"]),
    nm_part(&["5.7.4.1"], Shall, "mode says whether the translation is Preserve or Enhance", "the value is checked to be Enhanced or Preserved (Enhance and Preserve taken too); whether it says how the document was translated is not recorded elsewhere", &["InformationValueInvalid"]),
    nm_part(&["5.7.4.1"], Shall, "threshold is a real number, the duration used to suppress temporary states in the translation", "the value is checked to be a real number; whether it is the threshold the translation used is not recorded elsewhere", &["InformationValueInvalid"]),
    na(&["5.7.4.1"], Shall, "The default threshold is 1/20th of a second", DEF),
    // 5.8 SMPTE-TT Features from TTML
    c(&["5.8"], Shall, "A conforming document references the SMPTE-TT profile by its designator", &["ProfileDesignator"]),
    // 5.9 SMPTE-TT Specific Features
    na(&["5.9.1"], Shall, "A SMPTE-TT transformation processor supports #data", READERS),
    na(&["5.9.1"], Shall, "A SMPTE-TT presentation processor supports #data", READERS),
    na(&["5.9.2"], Shall, "A SMPTE-TT transformation processor supports #image", READERS),
    na(&["5.9.2"], Shall, "A SMPTE-TT presentation processor supports #image", READERS),
    na(&["5.9.3"], Shall, "A SMPTE-TT transformation processor supports #information", READERS),
    na(&["5.9.3"], Shall, "A SMPTE-TT presentation processor supports #information", READERS),
];

/// The TTML 1.0 validity rules.
const TTML10: &str = "ST 2052-1:2010 has no sentence of its own that asks for a valid TTML 1.0 Document Instance: its §1 and §5.8 make SMPTE-TT a profile of TTML 1.0, and ST 2067-2:2013 §5.4.2 asks for a SMPTE-TT document. That ST 2067-2 requirement names the rule; it cites §5.8, where the profile takes TTML's dfxp-full profile as its baseline.";

/// Rules that check what an edition states without a "shall".
pub(crate) static UNCOUNTED: &[Uncounted] = &[
    Uncounted {
        rule: "TtmlNamespaceError",
        why: TTML10,
    },
    Uncounted {
        rule: "TtmlAttributeNotAllowed",
        why: TTML10,
    },
    Uncounted {
        rule: "TtmlContentModelViolation",
        why: TTML10,
    },
    Uncounted {
        rule: "TtmlAttributeMissing",
        why: TTML10,
    },
    Uncounted {
        rule: "TtmlAttributeValueInvalid",
        why: TTML10,
    },
    Uncounted {
        rule: "TtmlIdInvalid",
        why: TTML10,
    },
    Uncounted {
        rule: "TtmlReferenceInvalid",
        why: TTML10,
    },
];
