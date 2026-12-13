//! Requirements of W3C IMSC1 (TTML Profiles for Internet Media Subtitles
//! and Captions), editions 1.0 (Recommendation of 21 April 2016) and 1.1
//! (Recommendation of 8 November 2018), clause per edition, in that order.
//!
//! ST 2067-2:2016 §5.4.2 cites IMSC 1.0 and ST 2067-2:2020 IMSC 1.1 for
//! the timed text document of a Timed Text Track File; ST 2067-2:2013
//! cites SMPTE-TT instead. IMSC 1.0.1 and 1.2 are cited by no standard
//! imferno checks, so they are not listed.
//!
//! The IMSC rules (well-formedness, entities, the images a document
//! references, the values and units of attributes as written, the
//! vocabulary each profile leaves out, the image element, text
//! alternatives, the document's own profile signalling, progressive
//! decodability, which content is timed, computed style values, region
//! geometry, the presented regions of the intermediate synchronic
//! documents, and the Hypothetical Render Model run over them) and the
//! ST 2067-2 rules on the timed text document check what this list names.
//! Requirements on presentation and transformation processors, and the
//! Hypothetical Render Model's own definitions, are not applicable; what a document must hold
//! or leave out is a file requirement. IMSC writes its keywords in capitals
//! (RFC 2119); one row per sentence, as for the SMPTE lists. The feature
//! tables count where a row adds a SHALL or SHOULD, and each table row
//! whose disposition is prohibited is one requirement that a document does
//! not use that feature (§4 says a document holds none of its vocabulary),
//! at the clause of its table. IMSC 1.1 also prohibits every TTML2 feature
//! its table leaves out; that is one row.

use super::ReqStrength::{Shall, ShallNot, Should, ShouldNot};
use super::{c, na, nc, nm, part, sum, Entry, Uncounted};
use super::{DEF, FREE_TEXT, READERS};

/// The intermediate synchronic documents, as far as they are worked out.
const ISD: &str = "the intermediate synchronic documents are worked out from the timing of the body and of the regions, with content (text, br, under 1.1 image, under the Image Profile a div with smpte:backgroundImage) selected into the region it or its nearest ancestor names, and the presented regions from the computed tts:display, tts:visibility, tts:opacity, tts:showBackground and tts:backgroundColor of each region; reported only where it holds whatever is not read: a region with a set or animate child (or under 1.1 an animate or condition attribute), with styles that do not resolve or values that are not read, or with timing that cannot be read is never counted as presented, and content under a condition attribute, set elements and text directly in an element in no region are not counted as selected; not checked: a document whose timing is not evaluated, one with an inline region, one with more than 1024 regions";
/// The divs of a presented region, as far as they are read.
const IMAGE_DIVS: &str = "checked when the Timed Text Descriptor names the Image Profile designator: the divs a presented region holds are those above content selected into it in an intermediate synchronic document, worked out as for the presented-region rows (and with their limits); a div held at the same time as another in one region, or one without smpte:backgroundImage (under 1.1 nor an image child), is reported; a div around the image div counts as a second div, as the text reads literally";
/// The overlap of presented regions, as far as it is read.
const OVERLAP: &str = "the intermediate synchronic documents and their presented regions are worked out as for the next row, with its limits; regions that only touch along an edge are not reported, and without tts:extent on tt a pair is reported only when it overlaps for any size of the root container; the place of a region as for the row above (em and keywords other than auto not read); past 4194304 tests of a pair no overlap is reported";
/// Region geometry, as far as it is read.
const LAYOUT: &str = "the computed tts:extent and tts:origin of each region of head/layout (and under 1.1 its tts:position, which wins over tts:origin) are resolved against the root container, whatever the profile; not read: a set element that changes them for part of the time, values in em or keywords other than auto, and inline regions; lengths in px without tts:extent on tt are compared only where the result holds for any size of the root container";
/// What an application delivers alongside a document.
const DELIVERY: &str = "a requirement on what an application delivers and how it links the documents, which the application chooses; not on what a document holds";
/// Profile signalling, as far as it is read.
const SIGNAL: &str = "read when the Timed Text Descriptor names an IMSC profile designator, which is taken as the profile the document conforms to; a claim of EBU-TT-D (ebuttm:conformsToStandard) or SDP-US (a ttp:profile element) is taken as made, the document is not checked against EBU-TT-D or SDP-US";
/// Computed style values, as far as they are read.
const COMPUTED: &str = "checked when the Timed Text Descriptor names the Text Profile designator, with styles resolved by TTML1 §8.4 (1.0) or TTML2 §10.4 (1.1): referential, chained, nested and inline styling, inheritance from ancestors and from the region, initial values; not read: the styles a set element gives for part of the time, a condition attribute, content in no region of a document that has regions, and an element whose style references loop or pass the bounds (64 references, chains of 64, 4096 style elements)";
/// The computed outline, as far as it is read.
const OUTLINE: &str = "checked on each span element when the Timed Text Descriptor names the Text Profile designator, with styles resolved by TTML1 §8.4 (1.0) or TTML2 §10.4 (1.1); not read: text directly in a p (an anonymous span), the styles a set element gives for part of the time, a condition attribute, content in no region of a document that has regions, an element whose style references loop or pass the bounds (64 references, chains of 64, 4096 style elements), and lengths in px without tts:extent on tt where the result depends on the size of the root container; for a font size of two lengths the outline is reported only above a tenth of both";
/// Image sizes, as far as they are read.
const IMAGE_SIZE: &str = "checked when the Timed Text Descriptor names the Image Profile designator: the IHDR size of the PNG Ancillary Resource of each image is compared with the px tts:extent of the region its div is flowed into; not compared: a div in the default region or in a region whose extent is not in px, the styles a set element gives for part of the time, a missing or encrypted resource, and an image inside the document";
/// Text alternatives, as far as they are read.
const ALT: &str = "checked when the Timed Text Descriptor names the Image Profile designator; whether the text is a text alternative of the image is for a person to judge";
/// The Hypothetical Render Model, as far as it is run.
const HRM_RUN: &str = "the model is run over the intermediate synchronic documents (worked out as for the presented-region rows, with their limits) with the parameters of the edition, under the profile the Timed Text Descriptor names; where the text leaves a choice the reading that paints fastest is taken (glyphs told apart by character and computed font size only, white space left out, each glyph and image counted once per document, one count per element that specifies tts:backgroundColor, documents that present no region left out and repeated ones taken together, 1.1's script 'base' read as Common, GCpy 3 only for characters of imferno's own list of ranges of other scripts (no Unicode Script data is included) and 12 for the rest, lengths and image sizes that cannot be put in a share of the root container counted as 0, an image counted per axis by the smaller of its own size and its region's), so a finding fails under every reading; painting late and an overflowing glyph buffer from the first document on are errors, a later document that cannot be painted from scratch within the initial painting delay (the model run from that document: it fails only where 'any sequence' is read as a sequence starting at any document, not as the document's own sequence from its first document on) a warning; the decoded image buffer size is not checked, as no error is named for it; not run: a document with set, animate or audio elements in body, (1.1) a condition attribute, a region whose styles or timing are not read, content in no region, text whose computed font size is not known, or past its bounds (262144 content elements, 4194304 characters, 4194304 steps)";
/// Why the character sets of Annex B are not compared.
const CHARSETS: &str = "for every language the set Annex B gives includes characters of CLDR (its main and punctuation exemplar characters and the digits and symbols of its numbering systems); the CLDR sets are not included in imferno, so it cannot tell that a character is outside the set of any language, and the text is not compared";
/// The Hypothetical Render Model.
const HRM: &str = "defines the Hypothetical Render Model; what it asks of documents is the requirement that the model runs without error (1.0 §6.10, 1.1 §7.10)";
/// Compatibility with IMSC 1.0.1.
const COMPAT: &str =
    "whether compatibility with IMSC 1.0.1 processors is wanted is not recorded in the files";
/// A prohibited feature of an inline area, as far as it is read.
const INLINE: &str = "checked when the Timed Text Descriptor names the Image Profile designator, on a span element (which the profile leaves out as well); a style that reaches a span through a referenced or inherited style is not resolved";
/// #bidi, as far as it is read.
const BIDI: &str = "checked when the Timed Text Descriptor names the Image Profile designator, as tts:direction and tts:unicodeBidi; tts:writingMode with a horizontal value is #writingMode-horizontal, which the profile permits, and is not read as #bidi";
/// The TTML2 features IMSC 1.1 does not list.
const PROHIBITED_1_1: &str = "checked for ttp:clockMode, ttp:dropMode, ttp:markerMode, ttp:pixelAspectRatio, ttp:subFrameRate, a ttp:timeBase other than media, #fontSize-anamorphic (a tts:fontSize of two lengths) and #textOutline-blurred (a tts:textOutline with a blur radius); the other TTML2 features the table leaves out are not";
/// Rows of one profile, checked when the descriptor names it.
const TEXT_PROFILE: &str = "checked when the Timed Text Descriptor names the Text Profile designator; the document's own profile signalling does not choose the profile";
const IMAGE_PROFILE: &str = "checked when the Timed Text Descriptor names the Image Profile designator; the document's own profile signalling does not choose the profile";
/// #fontSize-anamorphic and #textOutline-blurred, as far as they are read.
const ANAMORPHIC: &str = "a tts:fontSize of two lengths, equal or not, is reported when the Timed Text Descriptor names the Text Profile designator; the document's own profile signalling does not choose the profile";
const BLURRED: &str = "a tts:textOutline with a blur radius, zero included, is reported when the Timed Text Descriptor names the Text Profile designator; the document's own profile signalling does not choose the profile";
/// TTML1 validity (IMSC 1.0), as far as it is checked.
const TTML1_VALID: &str = "checked against tables built from the TTML1 Second Edition text: Namespaces in XML (undeclared prefixes, qualified names, empty prefix declarations, reserved prefixes, duplicate expanded attribute names), the document element, the content model of each element of the vocabulary after the pruning of TTML1 §4 (children, order, at-most-once terms, text), attributes in a TT namespace an element does not take, and unqualified ones it does not list (a warning, as the TTML1 Third Edition prunes them; a name TTML1 does not define in a TT namespace the element takes whole is left alone), required attributes (xml:lang on tt, type on ttm:agent and ttm:name, agent on ttm:actor, the style attribute of set), the value syntax of each attribute the element defines (time expressions with their ranges, lengths, colours, keywords, parameters, IDREF syntax, ttm:role), xml:id syntax and uniqueness, and the style, region, ttm:agent and agent references with loops of chained style references; not checked: xml:lang and URI values, and the constraints TTML1 states only in its prose on processing (dur under the smpte time base in discontinuous marker mode, frame terms under the clock time base)";
/// TTML2 validity (IMSC 1.1), as far as it is checked.
const TTML2_VALID: &str = "checked against tables built from the TTML2 text: Namespaces in XML (undeclared prefixes, qualified names, empty prefix declarations, reserved prefixes, duplicate expanded attribute names), the document element, the content model of each element of the vocabulary after the pruning of TTML2 §4 (children, order, at-most-once terms, text, the choices of ttp:profile, data and ttm:item), required attributes (xml:lang on tt, type on ttm:agent and ttm:name, agent on ttm:actor, name on ttm:item, xml:id on out-of-line region, animate and set), the value syntax of each attribute the element defines (time expressions with wallclock and their ranges, lengths with rw and rh, colours, keywords, the TTML2 style attributes, parameters, IDREF syntax, ttm:role, the animate, chunk, data and font attributes), xml:id syntax and uniqueness, and the style, region, ttm:agent, agent and animate references with loops of chained style references; attributes an element does not define are pruned by TTML2 §4 and so not reported; not checked: condition expressions, xml:lang and URI values (src, type, format), the values of set and animate elements, the attributes audio, font, image, source and data need without src, extends and restricts together on ttp:feature and ttp:extension, and the constraints TTML2 states only in its prose on processing (dur under the smpte time base in discontinuous marker mode, frame terms under the clock time base)";
/// Timed content, as far as it is read.
const TIMED: &str = "the timing attributes on each content element and its ancestors are read; text nodes of white space only are not counted as text, and begin and end may come from different ancestors";

pub(crate) static ENTRIES: &[Entry] = &[
    // 4 Conformance
    sum(&["4", ""], Shall, "A conforming document meets every provision of its profile", &["6", "7", "8"]),
    sum(&["", "4"], Shall, "A conforming document meets every provision of its profile", &["6", "7", "8", "9"]),
    // A Document Instance as TTML defines it (§2: see TTML1 §2.2, TTML2
    // §2.2), whose content conformance is TTML1 / TTML2 §3.1.
    part(&["4", ""], Shall, "A document is a conforming TTML1 Document Instance: a valid abstract document instance of TTML Content (TTML1 §3.1, §4)", TTML1_VALID, &["TtmlNamespaceError", "TtmlAttributeNotAllowed", "TtmlContentModelViolation", "TtmlAttributeMissing", "TtmlAttributeValueInvalid", "TtmlIdInvalid", "TtmlReferenceInvalid"]),
    part(&["", "4"], Shall, "A document is a conforming TTML2 Document Instance: a valid abstract document instance of the TTML Content Document Type (TTML2 §3.1, §4)", TTML2_VALID, &["TtmlNamespaceError", "TtmlContentModelViolation", "TtmlAttributeMissing", "TtmlAttributeValueInvalid", "TtmlIdInvalid", "TtmlReferenceInvalid"]),
    na(&["4", "4"], Shall, "A presentation processor meets the generic processor conformance of TTML", READERS),
    na(&["4", "4"], Shall, "A presentation processor meets every provision of the profile", READERS),
    na(&["4", "4"], Shall, "A presentation processor supports every feature the profile permits", READERS),
    na(&["4", "4"], Shall, "A transformation processor meets the generic processor conformance of TTML", READERS),
    na(&["4", "4"], Shall, "A transformation processor meets every provision of the profile", READERS),
    na(&["4", "4"], Shall, "A transformation processor supports every feature the profile permits", READERS),
    // 5 Profiles
    na(&["5.1", "5.1"], Should, "Where subtitles are needed as images and as text, one document of each profile is offered", DELIVERY),
    na(&["5.1", "5.1"], Should, "The text document is tied to the image document so assistive technology can reach it", DELIVERY),
    na(&["5.4", ""], Should, "Processors resolve the profile from the signalled profile and the profile metadata of the contexts", READERS),
    na(&["5.4", ""], Should, "A processor that supports the resolved profile processes the document by it", READERS),
    na(&["5.4", ""], Should, "A processor that does not still processes the document by a profile it supports, the Text Profile first", READERS),
    na(&["", "5.4.2"], Shall, "An ebuttm:conformsToStandard naming one of the listed designators sets the override content profile", READERS),
    // Document encoding, foreign vocabulary, overflow, synchronization
    c(&["6.1", ""], Shall, "A document is encoded in UTF-8", &["ST2067-2/XmlDocumentNotUtf8"]),
    part(&["", "7.1"], Shall, "A document is well-formed XML 1.0 encoded in UTF-8", "the UTF-8 encoding, the markup, end tags, the single root element, the XML declaration and document type declaration (place, count, form), the characters, the names (XML 1.0 productions [4] to [5]), the white space between attributes, ']]>' in text, processing instruction targets and the references are checked; not checked: the declarations of the internal DTD subset beyond their entity names, the replacement text of entities (whether it is well-formed, and whether an entity refers to itself), references to unparsed entities, a standalone=\"yes\" document that refers to entities declared outside its internal subset; Namespaces in XML is not XML 1.0 itself and is checked under §4 (TtmlNamespaceError)", &["ST2067-2/XmlDocumentNotUtf8", "DocumentNotWellFormed"]),
    part(&["", "7.1"], ShouldNot, "A document holds no entity declarations and no references to entities other than the predefined ones", "entity declarations of the internal DTD subset (not those in comments or literals), general entity references in text and attribute values, and parameter entity references in the internal subset are reported; not checked: declarations in an external DTD subset, which is not carried in the Track File", &["EntityDeclaredOrReferenced"]),
    na(&["6.2", "7.2"], Should, "Transformation processors keep foreign elements and attributes where they can", READERS),
    nm(&["6.4", "7.4"], Should, "Documents are authored on the assumption that content outside its region is clipped", "an assumption of the author; content that overflows its region would show only once the text is laid out with its fonts"),
    na(&["6.6", "7.6"], Shall, "Presentation processors map a media time to the first frame at or after it", READERS),
    // Extensions
    c(&["6.7.1", "7.8.1"], Shall, "ittp:aspectRatio is two non-zero whole numbers", &["AspectRatioInvalid"]),
    na(&["6.7.1", ""], Shall, "The root container is mapped onto each frame of the related video as follows", READERS),
    na(&["6.7.1", ""], Shall, "With ittp:aspectRatio, the root container maps to a centred area of that ratio inside the frame", READERS),
    na(&["6.7.1", ""], Shall, "Without ittp:aspectRatio, the root container maps to the whole frame", READERS),
    na(&["", "7.7"], Shall, "The root container region maps to a centred area of its display aspect ratio inside each frame", READERS),
    c(&["6.7.2", "7.8.2"], Shall, "ittp:progressivelyDecodable is true or false", &["ProgressivelyDecodableInvalid"]),
    na(&["6.7.2", "7.8.2"], Shall, "An absent ittp:progressivelyDecodable counts as false", DEF),
    part(&["6.7.2", "7.8.2"], Shall, "A document marked progressively decodable is one", "no timing in head, no timing below p and no references to elements further on are checked (at most 65536 xml:id values and unresolved references kept); the order of the intermediate synchronic documents is checked as far as they are worked out (see the presented-region rows), and reported only where it fails both when \"any\" p of B is read as some and as every p of B: a p is taken as included in A only when content selected into a region is in it, every active p as included in B", &["NotProgressivelyDecodable"]),
    na(&["6.7.3", "7.8.3"], ShallNot, "With displayForcedOnlyMode true, content whose itts:forcedDisplay is false is not shown", READERS),
    c(&["6.7.3", "7.8.3"], Shall, "itts:forcedDisplay takes the value true or false", &["ForcedDisplayInvalid"]),
    na(&["6.7.3", "7.8.3"], Shall, "Presentation processors accept a displayForcedOnlyMode parameter", READERS),
    na(&["6.7.3", "7.8.3"], Shall, "An unset displayForcedOnlyMode counts as false", READERS),
    c(&["6.7.4", "7.8.4"], Shall, "ittm:altText holds text only, with xml:id, xml:lang, xml:space and foreign attributes", &["AltTextInvalid"]),
    c(&["6.7.4", "7.8.4"], Shall, "ittm:altText is a child of a metadata element", &["AltTextInvalid"]),
    c(&["", "7.8.5"], Shall, "ittp:activeArea is four percentages from 0 to 100", &["ActiveAreaInvalid"]),
    na(&["", "7.8.5"], Shall, "The origin of the active area follows from its offsets and size", DEF),
    na(&["", "7.8.5"], Shall, "Without ittp:activeArea the active area is the root container region", DEF),
    na(&["", "7.8.6"], Shall, "With itts:fillLineGap true, span backgrounds reach the edges of their line area", READERS),
    c(&["", "7.8.6"], Shall, "itts:fillLineGap takes the value true or false", &["FillLineGapInvalid"]),
    // Regions
    part(&["6.8.2", "7.12.1.2"], ShallNot, "No region reaches beyond the root container", LAYOUT, &["RegionOutsideRootContainer"]),
    part(&["6.8.2", "7.12.1.2"], ShallNot, "No two presented regions of an intermediate synchronic document overlap", OVERLAP, &["PresentedRegionsOverlap"]),
    part(&["6.8.3", "7.12.1.3"], ShallNot, "An intermediate synchronic document presents at most 4 regions", ISD, &["TooManyPresentedRegions"]),
    // Profile signalling
    part(&["6.9", ""], Should, "ttp:profile on tt names the designator of the profile the document conforms to", SIGNAL, &["ProfileSignalling"]),
    part(&["6.9", ""], ShouldNot, "The ttp:profile element is absent", SIGNAL, &["ProfileSignalling"]),
    part(&["6.9", ""], ShouldNot, "A document that also conforms to EBU-TT-D has neither a ttp:profile attribute nor element", SIGNAL, &["ProfileSignalling"]),
    part(&["6.9", ""], Should, "Such a document gives the IMSC1 designator and the EBU-TT-D URI each in an ebuttm:conformsToStandard element", SIGNAL, &["ProfileSignalling"]),
    part(&["6.9", ""], ShouldNot, "A document that also conforms to SDP-US has no ttp:profile attribute", SIGNAL, &["ProfileSignalling"]),
    c(&["6.9", ""], ShallNot, "ttp:profile and ebuttm:conformsToStandard do not claim both the Image and the Text Profile", &["ProfileSignalBothProfiles"]),
    part(&["", "7.9.1"], Should, "ttp:contentProfiles on tt names exactly one of the Text and Image Profile designators", "a ttp:contentProfiles that is present, as a list or inside all( ), is checked when the Timed Text Descriptor names an IMSC profile designator; a document without one is not reported, as the Notes of the clause leave it out of documents also meant for profiles that prohibit it or that build on TTML1, which the files do not record", &["ProfileSignalling"]),
    nc(&["", "7.9.2"], Shall, "ebuttm:conformsToStandard uses the designators of this specification to claim its profiles", "which profile a document means to claim with an ebuttm:conformsToStandard cannot be told from the value alone, so ebuttm:conformsToStandard is not read under IMSC 1.1; ProfileSignalling reads only the ttp:contentProfiles of 7.9.1"),
    // Hypothetical Render Model, style resolution
    part(&["6.10", "7.10"], Shall, "The Hypothetical Render Model runs over the document's intermediate synchronic documents without error", HRM_RUN, &["RenderModelExceeded", "RenderModelLaterStart"]),
    na(&["", "7.11"], Shall, "ebutts:linePadding and ebutts:multiRowAlign go through the TTML2 style resolution", READERS),
    // Features and Extensions (1.0 §6.11) / Constraints (1.1 §7.12)
    c(&["6.11", ""], Should, "With lengths in c units, ttp:cellResolution is on tt", &["CellResolutionMissing"]),
    c(&["6.11", "7.12.6"], Shall, "With lengths in px, tts:extent is on tt", &["ST2067-2/TimedTextImscParameterMissing"]),
    c(&["6.11", "7.12.7"], Shall, "With time expressions in frames, ttp:frameRate is on tt", &["ST2067-2/TimedTextImscParameterMissing"]),
    c(&["6.11", "7.12.8"], ShallNot, "c units appear only in ebutts:linePadding", &["CellUnitsOutsideLinePadding"]),
    c(&["6.11", "7.12.10"], Shall, "With time expressions in ticks, ttp:tickRate is on tt", &["ST2067-2/TimedTextImscParameterMissing"]),
    c(&["6.11", ""], Should, "All time expressions use one syntax, clock time or offset time", &["MixedTimeExpressions"]),
    part(&["6.11", ""], Should, "Content with text, br or a background image has begin and end on itself or an ancestor", TIMED, &["ContentNotTimed"]),
    part(&["", "7.12.13"], Should, "Content with text, br or a background image has begin, and end or dur, on itself or an ancestor", TIMED, &["ContentNotTimed"]),
    c(&["", "7.12.2"], ShallNot, "No altText named metadata item when an ittm:altText element is present", &["AltTextWithAltTextItem"]),
    nm(&["", "7.12.3"], ShouldNot, "ittm:altText is used only for compatibility with IMSC 1.0.1 processors", COMPAT),
    c(&["", "7.12.3"], ShallNot, "No ittm:altText element when an altText named metadata item is present", &["AltTextWithAltTextItem"]),
    nm(&["", "7.12.4"], ShouldNot, "ittp:aspectRatio is used only for compatibility with IMSC 1.0.1 processors", COMPAT),
    c(&["", "7.12.4"], ShallNot, "No ittp:aspectRatio when a ttp:displayAspectRatio is present", &["AspectRatioWithDisplayAspectRatio"]),
    c(&["", "7.12.5"], ShallNot, "No ttp:displayAspectRatio when an ittp:aspectRatio is present", &["AspectRatioWithDisplayAspectRatio"]),
    c(&["", "7.12.9"], ShallNot, "rh units are not used for the horizontal part of tts:extent or tts:position", &["RootContainerUnitsWrongAxis"]),
    c(&["", "7.12.9"], ShallNot, "rw units are not used for the vertical part of tts:extent or tts:position", &["RootContainerUnitsWrongAxis"]),
    // Prohibited features: one row per row of the feature tables (1.0
    // §6.11, §7.4, §8.4; 1.1 §6) whose disposition is prohibited.
    c(&["6.11", ""], ShallNot, "#clockMode is not used", &["ST2067-2/TimedTextImscProhibitedParameter"]),
    c(&["6.11", ""], ShallNot, "#clockMode-gps is not used", &["ST2067-2/TimedTextImscProhibitedParameter"]),
    c(&["6.11", ""], ShallNot, "#clockMode-local is not used", &["ST2067-2/TimedTextImscProhibitedParameter"]),
    c(&["6.11", ""], ShallNot, "#clockMode-utc is not used", &["ST2067-2/TimedTextImscProhibitedParameter"]),
    c(&["6.11", ""], ShallNot, "#dropMode is not used", &["ST2067-2/TimedTextImscProhibitedParameter"]),
    c(&["6.11", ""], ShallNot, "#dropMode-dropNTSC is not used", &["ST2067-2/TimedTextImscProhibitedParameter"]),
    c(&["6.11", ""], ShallNot, "#dropMode-dropPAL is not used", &["ST2067-2/TimedTextImscProhibitedParameter"]),
    c(&["6.11", ""], ShallNot, "#dropMode-nonDrop is not used", &["ST2067-2/TimedTextImscProhibitedParameter"]),
    c(&["6.11", ""], ShallNot, "#markerMode is not used", &["ST2067-2/TimedTextImscProhibitedParameter"]),
    c(&["6.11", ""], ShallNot, "#markerMode-continuous is not used", &["ST2067-2/TimedTextImscProhibitedParameter"]),
    c(&["6.11", ""], ShallNot, "#markerMode-discontinuous is not used", &["ST2067-2/TimedTextImscProhibitedParameter"]),
    c(&["6.11", ""], ShallNot, "#pixelAspectRatio is not used", &["ST2067-2/TimedTextImscProhibitedParameter"]),
    c(&["6.11", ""], ShallNot, "#subFrameRate is not used", &["ST2067-2/TimedTextImscProhibitedParameter"]),
    c(&["6.11", ""], ShallNot, "#timeBase-clock is not used", &["ST2067-2/TimedTextImscProhibitedParameter"]),
    c(&["6.11", ""], ShallNot, "#timeBase-smpte is not used", &["ST2067-2/TimedTextImscProhibitedParameter"]),
    c(&["6.11", ""], ShallNot, "#length-negative is not used", &["NegativeLength"]),
    part(&["7.4", ""], ShallNot, "A Text Profile document does not use #fontSize-anamorphic", ANAMORPHIC, &["AnamorphicFontSize"]),
    part(&["7.4", ""], ShallNot, "A Text Profile document does not use #textOutline-blurred", BLURRED, &["BlurredTextOutline"]),
    part(&["7.4", "6"], ShallNot, "A Text Profile document does not use the SMPTE-TT #image extension", TEXT_PROFILE, &["TextProfileImage"]),
    part(&["", "6"], ShallNot, "A Text Profile document does not use #extent-image", TEXT_PROFILE, &["TextProfileImage"]),
    part(&["", "6"], ShallNot, "A Text Profile document does not use #image", TEXT_PROFILE, &["TextProfileImage"]),
    part(&["", "6"], ShallNot, "A Text Profile document does not use #image-png", TEXT_PROFILE, &["TextProfileImage"]),
    part(&["", "6"], ShallNot, "A Text Profile document does not use #visibility-image", TEXT_PROFILE, &["TextProfileImage"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #backgroundColor-inline", INLINE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #bidi", BIDI, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #bidi-version-2", BIDI, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #color", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #direction", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #displayAlign", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #displayAlign-region", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #displayAlign-relative", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #displayAlign-version-2", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #fillLineGap", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #fontFamily", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #fontFamily-generic", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #fontFamily-non-generic", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #fontSize", IMAGE_PROFILE, &["ImageProfileProhibitedFeature", "AnamorphicFontSize"]),
    part(&["8.4", ""], ShallNot, "An Image Profile document does not use #fontSize-anamorphic", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #fontSize-isomorphic", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #fontStyle", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #fontStyle-italic", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #fontStyle-oblique", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #fontWeight", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #fontWeight-bold", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #initial", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #length-em", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #length-root-container-relative", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #lineHeight", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #nested-div", IMAGE_PROFILE, &["ImageProfileNestedDiv"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #nested-span", "a span is reported when the Timed Text Descriptor names the Image Profile designator; the document's own profile signalling is not read", &["ST2067-2/TimedTextImscImageProfileText"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #padding", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #padding-1", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #padding-2", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #padding-3", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #padding-4", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #padding-region", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #padding-version-2", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #position", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #ruby", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #ruby-full", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #rubyAlign", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #rubyAlign-minimal", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #rubyPosition", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #rubyReserve", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #shear", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #textAlign", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #textAlign-absolute", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #textAlign-relative", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #textAlign-version-2", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #textCombine", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #textDecoration", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #textDecoration-over", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #textDecoration-through", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #textDecoration-under", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #textEmphasis", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #textEmphasis-minimal", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #textOutline", IMAGE_PROFILE, &["ImageProfileProhibitedFeature", "BlurredTextOutline"]),
    part(&["8.4", ""], ShallNot, "An Image Profile document does not use #textOutline-blurred", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #textOutline-unblurred", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #textShadow", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #unicodeBidi", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "An Image Profile document does not use #unicodeBidi-version-2", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #visibility-inline", INLINE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #wrapOption", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["8.4", "6"], ShallNot, "An Image Profile document does not use #writingMode-vertical", IMAGE_PROFILE, &["ImageProfileProhibitedFeature"]),
    part(&["", "6"], ShallNot, "A document uses no TTML2 feature the table does not list", PROHIBITED_1_1, &["ST2067-2/TimedTextImscProhibitedParameter", "AnamorphicFontSize", "BlurredTextOutline"]),
    // Text Profile
    nc(&["7.2", "8.2"], Should, "Text uses characters of the character sets of Annex B", CHARSETS),
    nc(&["B", ""], Should, "For a given language, authors pick characters from the union of the sets Annex B lists for it", CHARSETS),
    na(&["7.3", "8.3"], Shall, "Processors render the code points of the reference fonts with fonts of the same metrics", READERS),
    na(&["7.4", "8.4.1"], Shall, "The initial value of tts:color is white", DEF),
    part(&["7.4", ""], Shall, "Every region has a tts:extent, in px or percentages", TEXT_PROFILE, &["RegionExtent", "CellUnitsOutsideLinePadding"]),
    part(&["", "8.4.2"], Shall, "Every region has a tts:extent, in px, percentages or root container units", TEXT_PROFILE, &["RegionExtent", "RegionExtentFromStyle", "CellUnitsOutsideLinePadding"]),
    na(&["7.4", "8.4.3"], Shall, "The default font family is used as monospaceSerif", READERS),
    na(&["7.4", "6"], Shall, "Text Profile processors implement #lineBreak-uax14", READERS),
    part(&["7.4", ""], ShouldNot, "tts:lineHeight is not set to normal", TEXT_PROFILE, &["LineHeightNormal"]),
    part(&["7.4", ""], Should, "Each p has a tts:lineHeight that is specified, not taken from the initial value", COMPUTED, &["ParagraphLineHeight"]),
    part(&["", "8.4.6"], Should, "Each p has a specified tts:lineHeight other than normal", COMPUTED, &["ParagraphLineHeight"]),
    part(&["7.4", ""], Shall, "tts:origin uses px or percentages, and no em units", TEXT_PROFILE, &["OriginUnits", "CellUnitsOutsideLinePadding"]),
    part(&["", "8.4.7"], Shall, "tts:origin uses px or percentages", TEXT_PROFILE, &["OriginUnits", "CellUnitsOutsideLinePadding"]),
    part(&["", "8.4.7"], ShallNot, "No tts:origin when a tts:position is present", TEXT_PROFILE, &["OriginWithPosition"]),
    part(&["", "8.4.8"], Shall, "tts:position uses px, percentages or root container units", TEXT_PROFILE, &["PositionUnits", "CellUnitsOutsideLinePadding"]),
    part(&["", "8.4.8"], ShallNot, "No tts:position when a tts:origin is present", TEXT_PROFILE, &["OriginWithPosition"]),
    part(&["7.4", "8.4.10"], Shall, "The computed tts:textOutline of a span is at most 10% of its computed tts:fontSize", OUTLINE, &["TextOutlineTooThick"]),
    part(&["", "8.4.4"], ShouldNot, "tts:fontFamily has no white space between its parts", TEXT_PROFILE, &["FontFamilyWhiteSpace"]),
    part(&["", "8.4.5"], ShallNot, "Negative lengths appear only in tts:disparity and tts:textShadow", TEXT_PROFILE, &["NegativeLength"]),
    part(&["", "8.4.9"], Shall, "tts:rubyAlign computes to center or spaceAround", COMPUTED, &["RubyAlignValue"]),
    part(&["", "8.4.11"], ShallNot, "tts:textShadow has at most 4 shadows", TEXT_PROFILE, &["TextShadowTooMany"]),
    na(&["7.4", "8.4.12"], Shall, "Processors apply ebutts:linePadding to p only", READERS),
    na(&["7.4", "8.4.12"], Shall, "Processors treat ebutts:linePadding as inherited", READERS),
    na(&["7.4", "8.4.13"], Shall, "Processors apply ebutts:multiRowAlign to p only", READERS),
    na(&["7.4", "8.4.13"], Shall, "Processors treat ebutts:multiRowAlign as inherited", READERS),
    // Image Profile
    part(&["8.2.2", "9.2.2"], Shall, "Each presented region holds at most one div, and that div is a presented image", IMAGE_DIVS, &["ImageProfileRegionDivs"]),
    na(&["8.2.3", "9.2.3"], ShallNot, "A div with smpte:backgroundImage does not count as empty when building intermediate synchronic documents", DEF),
    part(&["8.3", "9.4.5.1"], Shall, "A background image has the pixel size of the px tts:extent of its region", IMAGE_SIZE, &["BackgroundImageSize"]),
    part(&["8.3", "9.4.5.1"], Should, "A div with a background image has an ittm:altText that is a text alternative of the image", ALT, &["BackgroundImageAltTextMissing"]),
    part(&["8.3", ""], Shall, "smpte:backgroundImage references a PNG datastream", "each image/png Ancillary Resource of the Track File is checked (ST 2067-2 §5.4.5): the file is read whole up to 64 MiB (of a larger file only the first 64 MiB are checked: image data that does not end within them is not inflated, and the bytes after them are not read) and checked against ISO/IEC 15948: the signature, each chunk's length, type and CRC, IHDR first with valid fields, the chunk order and counts of Table 5.3, PLTE where the colour type asks for it or forbids it, no tRNS for colour types 4 and 6, IDAT present and consecutive, IEND last with nothing after it, and the image data inflated to exactly the size IHDR gives (Adam7 passes included) with a valid filter type on each scanline (image data that inflates to more than 1 GiB is not checked to its end), the field values of the ancillary chunks where PNG states them as a requirement or a limit (tRNS and bKGD sample values within the bit depth by §15.2.1; at most 16 MiB of iCCP, zTXt and iTXt data inflated per image), and, for an indexed-colour image with fewer palette entries than its bit depth can index or with a hIST chunk, each pixel's palette index after unfiltering (scanlines over 16 MiB are not unfiltered); not checked: the colour space of an embedded ICC profile, and the pixels themselves, and an image embedded in the document", &["ST2067-2/TimedTextImageNotPng"]),
    part(&["", "9.4.5.1"], Shall, "smpte:backgroundImage references an image resource as 9.3 defines it, a PNG datastream", "the Ancillary Resource of each referenced image is checked: the file is read whole up to 64 MiB (of a larger file only the first 64 MiB are checked: image data that does not end within them is not inflated, and the bytes after them are not read) and checked against ISO/IEC 15948: the signature, each chunk's length, type and CRC, IHDR first with valid fields, the chunk order and counts of Table 5.3, PLTE where the colour type asks for it or forbids it, no tRNS for colour types 4 and 6, IDAT present and consecutive, IEND last with nothing after it, and the image data inflated to exactly the size IHDR gives (Adam7 passes included) with a valid filter type on each scanline (image data that inflates to more than 1 GiB is not checked to its end), the field values of the ancillary chunks where PNG states them as a requirement or a limit (tRNS and bKGD sample values within the bit depth by §15.2.1; at most 16 MiB of iCCP, zTXt and iTXt data inflated per image), and, for an indexed-colour image with fewer palette entries than its bit depth can index or with a hIST chunk, each pixel's palette index after unfiltering (scanlines over 16 MiB are not unfiltered); not checked: the colour space of an embedded ICC profile, and the pixels themselves, and an image embedded in the document", &["ImageNotPng"]),
    part(&["8.3", "9.3"], Shall, "A pHYs chunk, where present, gives square pixels", "the pHYs chunk of the Ancillary Resource of each image referenced by smpte:backgroundImage (and, under 1.1, by the src of an image element) is read; an image embedded in the document (a fragment, or a data: URL in src) is not checked", &["ImagePixelsNotSquare"]),
    part(&["8.4", "9.4.1"], ShallNot, "No p, span or br elements", "checked when the Timed Text Descriptor names the Image Profile designator; the document's own profile signalling is not read", &["ST2067-2/TimedTextImscImageProfileText"]),
    part(&["8.4", "9.4.2"], Shall, "Every region has a tts:extent in px", IMAGE_PROFILE, &["ImageProfileRegionExtent", "CellUnitsOutsideLinePadding"]),
    part(&["", "9.4.3"], ShallNot, "Negative lengths appear only in tts:disparity", IMAGE_PROFILE, &["ImageProfileNegativeLength"]),
    part(&["", "9.4.4"], Shall, "image is used only in an image presentation context", IMAGE_PROFILE, &["ImageElementParent"]),
    part(&["", "9.4.4"], Shall, "image is a child of a div without smpte:backgroundImage", IMAGE_PROFILE, &["ImageElementParent", "BackgroundImageWithImage"]),
    part(&["", "9.4.4"], Shall, "A div has at most one image child", IMAGE_PROFILE, &["ImageElementMultiple"]),
    part(&["", "9.4.4"], Should, "A div holding an image child carries an altText named metadata item giving the image in text form", ALT, &["ImageAltTextMissing"]),
    part(&["", "9.4.4"], Shall, "image has a src that references an image resource as 9.3 defines it", "an image element without src is reported when the Timed Text Descriptor names the Image Profile designator; the Ancillary Resource a src names is checked to be a PNG datastream (as for 9.4.5.1), and its pHYs chunk to give square pixels; not checked: an image a src carries or names inside the document (a data: URL or a fragment)", &["ImageElementMissingSrc", "ImageNotPng", "ImagePixelsNotSquare"]),
    part(&["", "9.4.4"], Shall, "image has a type attribute", IMAGE_PROFILE, &["ImageElementMissingType"]),
    part(&["", "9.4.4"], Shall, "image has a tts:extent equal to its region's and to the pixel size of the image", "checked when the Timed Text Descriptor names the Image Profile designator: an image element with no tts:extent (its own or from a style it references), one that differs from the computed tts:extent of its region, and one whose extent in pixels differs from the IHDR size of the PNG Ancillary Resource its src names; not compared: extents in em or keywords, extents that cannot be put in pixels (no tts:extent on tt), the styles a set element gives for part of the time, a missing or encrypted resource, and an image inside the document", &["ImageElementExtent"]),
    part(&["", "9.4.5.1"], ShallNot, "A div with smpte:backgroundImage has no image descendant", IMAGE_PROFILE, &["BackgroundImageWithImage"]),
    part(&["8.4", "9.4.5.2"], ShallNot, "smpte:backgroundImageHorizontal and smpte:backgroundImageVertical are not used", IMAGE_PROFILE, &["BackgroundImageHorizontalVertical"]),
    part(&["8.4", "9.4.5.3"], ShallNot, "smpte:image is not used", IMAGE_PROFILE, &["SmpteImageElement"]),
    // Hypothetical Render Model (1.0 §9, 1.1 §10)
    na(&["9.2", "10.2"], Shall, "The compositor paints each intermediate synchronic document into its presentation buffer in the listed steps", HRM),
    na(&["9.2", "10.2"], Shall, "The buffer of the first document counts as cleared", HRM),
    na(&["9.2", "10.2"], Shall, "Painting starts IPD before the first document and at the previous document's time after that", HRM),
    na(&["9.2", "10.2"], Shall, "The painting time is the region drawing time plus the text and image times", HRM),
    na(&["9.2", "10.2"], Shall, "The presentation buffer goes to display at the document's presentation time", HRM),
    na(&["9.2", "10.2"], Shall, "Painting that is not done by the presentation time is an error", HRM),
    na(&["9.2", "10.2"], Shall, "IPD and BDraw take the values of the table", HRM),
    na(&["9.3", "10.3"], Shall, "The normalized drawing area is the clearing plus the painting", HRM),
    na(&["9.3", "10.3"], Shall, "PAINT sums the size of each presented region times its background count", HRM),
    na(&["9.3", "10.3"], Shall, "R_p is the set of presented regions", HRM),
    na(&["9.3", "10.3"], Shall, "NSIZE is the area of the region over that of the root container", HRM),
    na(&["9.3", "10.3"], Shall, "NBG counts the tts:backgroundColor attributes that apply to the region", HRM),
    na(&["9.3", "10.3"], Shall, "Each tts:backgroundColor costs a fill of the whole region, even a repeated one", HRM),
    na(&["9.4", "10.4"], Shall, "The compositor paints every visible pixel of the presented images", HRM),
    na(&["9.4", "10.4"], Shall, "Each image is copied from a decoded image buffer or decoded", HRM),
    na(&["9.4", "10.4"], Shall, "Two images are identical when they reference the same encoded source", HRM),
    na(&["9.4", "10.4"], Shall, "The image time is the copied area over ICpy plus the decoded pixels over IDec", HRM),
    na(&["9.4", "10.4"], Shall, "NRGA of an image is its area over that of the root container", HRM),
    na(&["9.4", "10.4"], Shall, "NSIZ of an image is its number of pixels", HRM),
    na(&["9.4", "10.4"], Shall, "The decoded image buffer is handed on at the presentation time", HRM),
    na(&["9.4", "10.4"], Shall, "Images in the decoded image buffers take up their normalized area", HRM),
    na(&["9.4", "10.4"], Shall, "The decoded image buffers hold NDIBS", HRM),
    na(&["9.4", "10.4"], Shall, "ICpy, IDec and NDIBS take the values of the table", HRM),
    na(&["9.5", "10.5"], Shall, "Each glyph is copied from a glyph buffer or rendered", HRM),
    na(&["9.5", "10.5"], Shall, "NRGA of a glyph is the square of its font size relative to the root container height", HRM),
    na(&["9.5", "10.5"], Shall, "The glyph buffer is handed on at the presentation time", HRM),
    na(&["9.5", "10.5"], Shall, "Glyphs that overfill the glyph buffer are an error", HRM),
    // WCAG
    nm(&["D", "D.1"], Should, "The text alternative of an image subtitle carries all of its essential content", FREE_TEXT),
];

pub(crate) static UNCOUNTED: &[Uncounted] = &[Uncounted {
    rule: "DocumentNotWellFormed",
    why: "IMSC 1.0 has no sentence of its own that asks for well-formed XML: §4 makes a conforming document a conforming TTML1 Document Instance, which TTML1 §3.1 asks to be a Reduced XML Infoset. The rule cites §4 for 1.0; the 1.1 row is §7.1.",
}];
